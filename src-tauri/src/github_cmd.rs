//! NEXUS GitHub Sub-Command System (Phase 2A)
//!
//! This module is a sub-architecture under the central orchestrator. It owns
//! ALL GitHub operations that previously went through the Worker's regex-based
//! `handleGitHubWrite()`. Instead of regex soup, every operation is a typed
//! variant of `GitHubCommand`; most of them are one entry in `GitHubCommand::call`.
//!
//! Architecture:
//!
//! ```text
//!   Orchestrator
//!     └── Subsystem::GitHub
//!           └── github_cmd::process()
//!                 ├── parse_github_command()  → GitHubCommand enum
//!                 ├── validate()              → scope/permission check
//!                 ├── pre_check()             → conflict detection
//!                 ├── is_destructive()?       → confirmation flow
//!                 └── execute()               → octocrab API call
//! ```
//!
//! Token: fetched from the Worker via `GET /oauth/github-token` (authenticated with this
//! device's credentials, see `worker_auth`)
//! and cached in memory for the session. The client_secret never leaves
//! the Worker.
//!
//! Why octocrab: 16.8M downloads, actively maintained, typed semantic API
//! + low-level HTTP fallback for endpoints not yet covered.

use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

// ─── Token Management ──────────────────────────────────────────────────

/// Cached GitHub token. Fetched from the Worker on first use, refreshed
/// when expired. Stored in memory only — never written to disk.
static GITHUB_TOKEN: once_cell::sync::Lazy<Arc<RwLock<Option<CachedToken>>>> =
    once_cell::sync::Lazy::new(|| Arc::new(RwLock::new(None)));

struct CachedToken {
    token: String,
    /// When the token expires (unix timestamp). 0 = no expiry (classic OAuth).
    expires_at: f64,
}

impl CachedToken {
    /// Is the token still valid (or classic with no expiry)?
    fn is_valid(&self) -> bool {
        if self.expires_at == 0.0 {
            return true;
        }
        let now = chrono::Utc::now().timestamp() as f64;
        // Refresh 5 minutes before expiry
        now < self.expires_at - 300.0
    }
}

/// Fetch the GitHub token from the Worker's `/oauth/github-token` endpoint.
/// The Worker handles refresh logic internally — we just get a valid token.
pub async fn fetch_token_from_worker(
    worker_url: &str,
    _user_id: &str,
) -> Result<String, String> {
    // Authenticated with this device's credentials; the Worker derives the owner from
    // them, so no user_id goes on the wire.
    let url = format!("{}/oauth/github-token", worker_url.trim_end_matches('/'));
    tracing::info!("github_cmd: fetching token from worker: {}", url);

    let resp = crate::worker_auth::authed_get(&url, Duration::from_secs(10)).await?;

    if resp.status() == 404 {
        return Err("GitHub not connected. Please connect GitHub in the NEXUS setup.".into());
    }
    if resp.status() == 401 || resp.status() == 403 || resp.status() == 503 {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(crate::worker_auth::describe_denial(status, &body));
    }
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("token fetch error {status}: {body}"));
    }

    let data: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("token json: {e}"))?;

    let token = data["token"]
        .as_str()
        .ok_or("token field missing in worker response")?
        .to_string();

    Ok(token)
}

/// Get a valid GitHub token, resolving via local auth_vault, GitHub CLI (`gh`),
/// environment variables, or Worker OAuth.
/// Uses the cached token if it's still valid.
pub async fn get_github_token(worker_url: &str, user_id: &str) -> Result<String, String> {
    // Check cache first
    {
        let guard = GITHUB_TOKEN.read().await;
        if let Some(ref cached) = *guard {
            if cached.is_valid() {
                return Ok(cached.token.clone());
            }
        }
    }

    // Resolve token: auth vault -> gh CLI (`gh auth token`) -> GITHUB_TOKEN env -> worker
    let server_opt = if worker_url.is_empty() { None } else { Some(worker_url) };
    let user_opt = if user_id.is_empty() { None } else { Some(user_id) };
    let token = crate::github_data::resolve_token(server_opt, user_opt).await?;
    let now = chrono::Utc::now().timestamp() as f64;

    // Cache it in memory for 1 hour
    {
        let mut guard = GITHUB_TOKEN.write().await;
        *guard = Some(CachedToken {
            token: token.clone(),
            expires_at: now + 3600.0, // 1 hour
        });
    }

    Ok(token)
}

/// Clear the cached token (e.g., when GitHub is disconnected).
pub async fn clear_github_token() {
    let mut guard = GITHUB_TOKEN.write().await;
    *guard = None;
}

/// Build an octocrab client authenticated with the user's GitHub token.
async fn build_octocrab_client(worker_url: &str, user_id: &str) -> Result<octocrab::Octocrab, String> {
    let token = get_github_token(worker_url, user_id).await?;
    octocrab::Octocrab::builder()
        .personal_token(token)
        .build()
        .map_err(|e| format!("octocrab client: {e}"))
}

// ─── Command Enum ──────────────────────────────────────────────────────

/// Merge method for PR merges.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MergeMethod {
    Merge,
    Squash,
    Rebase,
}

impl Default for MergeMethod {
    fn default() -> Self {
        MergeMethod::Squash
    }
}

/// Permission level for collaborators.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CollaboratorPermission {
    Pull,
    Triage,
    Push,
    Maintain,
    Admin,
}

impl Default for CollaboratorPermission {
    fn default() -> Self {
        CollaboratorPermission::Push
    }
}

/// Organization role for members.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OrgRole {
    Member,
    Admin,
}

impl Default for OrgRole {
    fn default() -> Self {
        OrgRole::Member
    }
}

/// The structured GitHub command. Every GitHub operation the user can
/// perform is a variant of this enum. The orchestrator routes to
/// `Subsystem::GitHub` and calls `github_cmd::execute_command()`.
///
/// This is the idiomatic Rust command pattern: a closed set of variants
/// with exhaustive matching, serializable for logging/replay, and each
/// carrying exactly the data it needs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "command")]
#[serde(rename_all = "snake_case")]
pub enum GitHubCommand {
    // ─── PR Operations (Phase 2A-1: 5 core commands) ───────────────
    /// Merge a PR. Destructive — requires confirmation.
    /// Pre-checks mergeable_state; if "dirty", returns conflict info.
    MergePr {
        repo: String, // "owner/repo"
        pr_number: u64,
        #[serde(default)]
        method: MergeMethod,
    },
    /// Approve a PR (submit a review with APPROVE event).
    ApprovePr {
        repo: String,
        pr_number: u64,
    },
    /// Close a PR. Destructive — requires confirmation.
    ClosePr {
        repo: String,
        pr_number: u64,
    },
    /// List open PRs in a repo.
    ListPrs {
        repo: String,
        #[serde(default = "default_pr_state")]
        state: String, // "open", "closed", "all"
    },
    /// Get details of a specific PR.
    GetPr {
        repo: String,
        pr_number: u64,
    },
    /// Find an open PR by number across all repositories the user has access to.
    FindPr {
        pr_number: u64,
    },

    // ─── PR Operations (Phase 2A-3: 5 more commands) ───────────────
    /// Create a new PR. Others see it, so it asks.
    CreatePr {
        repo: String,
        title: String,
        head: String,  // source branch
        base: String,  // target branch
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        draft: bool,
    },
    /// Update the PR branch with the latest changes from the base branch.
    /// Triggers GitHub's "Update branch" operation; asks first.
    UpdateBranch {
        repo: String,
        pr_number: u64,
    },
    /// Revert a merged PR by creating a new PR that reverts the changes.
    /// Destructive (in the sense that it reverses merged work) — requires confirmation.
    RevertPr {
        repo: String,
        pr_number: u64,
        #[serde(default)]
        title: Option<String>,
    },
    /// List the files changed in a PR.
    ListPrFiles {
        repo: String,
        pr_number: u64,
    },
    /// Comment on a PR. Others see it, so it asks.
    CommentPr {
        repo: String,
        pr_number: u64,
        body: String,
    },

    // ─── Collaborator + Organization Operations (Phase 2A-4) ───────
    /// Add a user as a collaborator to a repo. Destructive (modifies permissions).
    AddCollaborator {
        repo: String,
        username: String,
        #[serde(default)]
        permission: CollaboratorPermission,
    },
    /// Remove a collaborator from a repo. Destructive.
    RemoveCollaborator {
        repo: String,
        username: String,
    },
    /// List collaborators on a repo.
    ListCollaborators {
        repo: String,
    },
    /// Add a member to an organization. Destructive (modifies org membership).
    AddOrgMember {
        org: String,
        username: String,
        #[serde(default)]
        role: OrgRole,
    },
    /// Remove a member from an organization. Destructive.
    RemoveOrgMember {
        org: String,
        username: String,
    },
    /// List members of an organization.
    ListOrgMembers {
        org: String,
    },
    /// Convert an org member to an outside collaborator. Destructive.
    ConvertToOutsideCollaborator {
        org: String,
        username: String,
    },
    /// List outside collaborators of an organization.
    ListOutsideCollaborators {
        org: String,
    },

    // ─── Branch Operations (Phase 2A-5) ────────────────────────────
    /// Set branch protection rules. Destructive (modifies protection settings).
    SetBranchProtection {
        repo: String,
        branch: String,
        /// Required status checks (empty = none required)
        #[serde(default)]
        required_status_checks: Vec<String>,
        /// Require PR reviews before merge
        #[serde(default)]
        require_pr_reviews: bool,
        /// Required number of approving reviews
        #[serde(default)]
        required_review_count: u8,
        /// Enforce admins (apply rules to admins too)
        #[serde(default)]
        enforce_admins: bool,
    },
    /// Delete a branch. Destructive.
    DeleteBranch {
        repo: String,
        branch: String,
    },
    /// List branches in a repo.
    ListBranches {
        repo: String,
    },

    // ─── Release Operations (Phase 2A-5) ───────────────────────────
    /// Create a release. Not destructive (creates new).
    CreateRelease {
        repo: String,
        tag: String,
        name: String,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
        #[serde(default)]
        target_commitish: Option<String>,
    },
    /// List releases in a repo.
    ListReleases {
        repo: String,
    },
    /// Delete a release. Destructive.
    DeleteRelease {
        repo: String,
        release_id: u64,
    },

    // ─── Workflow Operations (Phase 2A-5) ──────────────────────────
    /// List GitHub Actions workflows in a repo.
    ListWorkflows {
        repo: String,
    },
    /// List workflow runs for a repo (optionally filtered by workflow file).
    ListWorkflowRuns {
        repo: String,
        #[serde(default)]
        workflow_file: Option<String>, // e.g. "ci.yml"
    },
    /// Rerun a failed workflow run. Asks first: it uses paid minutes.
    RerunWorkflow {
        repo: String,
        run_id: u64,
    },
    /// Cancel a running workflow. Destructive (stops in-progress work).
    CancelWorkflow {
        repo: String,
        run_id: u64,
    },
}

fn default_pr_state() -> String {
    "open".to_string()
}

// ─── Result Types ──────────────────────────────────────────────────────

/// The result of executing a GitHub command. This is what gets spoken
/// to the user and/or displayed in the frontend.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
#[serde(rename_all = "snake_case")]
pub enum GitHubResult {
    /// Simple text result — spoken to the user.
    Text {
        text: String,
    },
    /// Structured PR list — rendered in the sidebar as cards with
    /// Merge and Analyse buttons. Not spoken via TTS (visual-only).
    PrList {
        repo: String,
        state: String,
        prs: Vec<PrSummary>,
    },
    /// Destructive operation needs confirmation.
    /// The orchestrator should ask the user to confirm, then re-execute
    /// with `confirmed: true`.
    NeedsConfirmation {
        prompt: String,
        command: GitHubCommand,
    },
    /// Merge conflict detected — don't attempt the merge.
    /// The frontend should display the conflict details with copy-paste options.
    MergeConflict {
        pr_number: u64,
        repo: String,
        conflict_files: Vec<ConflictFile>,
        message: String,
    },
    /// Several of the owner's projects fit the name: nothing was done, the owner says which one (`offer::ProjectPick`).
    WhichProject {
        question: String,
        command: GitHubCommand,
        /// Full names, in the order they are read out.
        choices: Vec<String>,
    },
    /// Error from the GitHub API or local validation.
    Error {
        message: String,
        /// GitHub API status code (if applicable)
        status: Option<u16>,
        /// Whether this is a token/permission error (user should reconnect)
        is_auth_error: bool,
    },
}

/// A summary of a single PR for list display in the sidebar.
#[derive(Debug, Clone, Serialize)]
pub struct PrSummary {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub repo: String,
    pub state: String,
    /// ISO 8601 timestamp of PR creation
    pub created_at: String,
    /// Whether the PR is mergeable (null = unknown, true/false = GitHub's answer)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mergeable: Option<bool>,
}

impl PrSummary {
    fn new(pr: &octocrab::models::pulls::PullRequest, repo: &str, asked_state: &str) -> Self {
        PrSummary {
            number: pr.number,
            title: pr.title.clone().unwrap_or_else(|| "(no title)".to_string()),
            author: pr.user.as_ref().map_or_else(|| "unknown".to_string(), |u| u.login.clone()),
            repo: repo.to_string(),
            state: match pr.state {
                Some(octocrab::models::IssueState::Open) => "open".to_string(),
                Some(octocrab::models::IssueState::Closed) => "closed".to_string(),
                _ => asked_state.to_string(),
            },
            created_at: pr.created_at.map(|d| d.to_rfc3339()).unwrap_or_default(),
            mergeable: None,
        }
    }
}

/// The newest pull requests of one repository. `state`: "open", "closed" or "all".
async fn pull_requests_of(client: &octocrab::Octocrab, repo: &str, state: &str) -> Result<Vec<PrSummary>, octocrab::Error> {
    use octocrab::params::State;
    let (owner, name) = split_repo(repo);
    let wanted = match state.to_lowercase().as_str() {
        "closed" => State::Closed,
        "all" => State::All,
        _ => State::Open,
    };
    let page = client.pulls(owner, name).list().state(wanted).per_page(20).send().await?;
    Ok(page.items.iter().map(|pr| PrSummary::new(pr, repo, state)).collect())
}

/// A file with merge conflicts.
#[derive(Debug, Clone, Serialize)]
pub struct ConflictFile {
    pub filename: String,
    /// Number of conflict blocks in this file.
    pub conflict_count: usize,
    /// The conflict blocks with HEAD and branch versions.
    pub blocks: Vec<ConflictBlock>,
}

/// A single conflict block (<<<<<<< ======= >>>>>>>).
#[derive(Debug, Clone, Serialize)]
pub struct ConflictBlock {
    /// Line number where the conflict starts.
    pub start_line: usize,
    /// Content from the HEAD (base) branch.
    pub head_content: String,
    /// Content from the feature branch.
    pub branch_content: String,
}

// ─── What a command asks and does ──────────────────────────────────────

impl GitHubCommand {
    /// Does this command change something others see? `needs_yes::github` decides, for every command.
    pub fn is_destructive(&self) -> bool {
        crate::needs_yes::github(self)
    }

    /// The question before a command that changes something. None for the others.
    fn confirmation_prompt(&self) -> Option<String> {
        match self {
            GitHubCommand::MergePr { repo, pr_number, method } => Some(format!(
                "Are you sure you want to {} merge PR #{} in {}? Say yes to confirm.",
                match method {
                    MergeMethod::Merge => "merge",
                    MergeMethod::Squash => "squash",
                    MergeMethod::Rebase => "rebase",
                },
                pr_number,
                repo
            )),
            GitHubCommand::ClosePr { repo, pr_number } => Some(format!(
                "Are you sure you want to close PR #{} in {}? Say yes to confirm.",
                pr_number, repo
            )),
            GitHubCommand::RevertPr { repo, pr_number, .. } => Some(format!(
                "Are you sure you want to revert PR #{} in {}? This will create a new PR that undoes the changes. Say yes to confirm.",
                pr_number, repo
            )),
            GitHubCommand::AddCollaborator { repo, username, permission } => Some(format!(
                "Are you sure you want to add {} as a collaborator to {} with {} permission? Say yes to confirm.",
                username, repo, serde_json::to_string(permission).unwrap_or_default().trim_matches('"')
            )),
            GitHubCommand::RemoveCollaborator { repo, username } => Some(format!(
                "Are you sure you want to remove {} as a collaborator from {}? Say yes to confirm.",
                username, repo
            )),
            GitHubCommand::AddOrgMember { org, username, role } => Some(format!(
                "Are you sure you want to add {} to the {} organization as {}? Say yes to confirm.",
                username, org, serde_json::to_string(role).unwrap_or_default().trim_matches('"')
            )),
            GitHubCommand::RemoveOrgMember { org, username } => Some(format!(
                "Are you sure you want to remove {} from the {} organization? Say yes to confirm.",
                username, org
            )),
            GitHubCommand::ConvertToOutsideCollaborator { org, username } => Some(format!(
                "Are you sure you want to convert {} to an outside collaborator in {}? Say yes to confirm.",
                username, org
            )),
            GitHubCommand::SetBranchProtection { repo, branch, .. } => Some(format!(
                "Are you sure you want to set branch protection on {} in {}? Say yes to confirm.",
                branch, repo
            )),
            GitHubCommand::DeleteBranch { repo, branch } => Some(format!(
                "Are you sure you want to delete branch {} in {}? This cannot be undone. Say yes to confirm.",
                branch, repo
            )),
            GitHubCommand::DeleteRelease { repo, release_id } => Some(format!(
                "Are you sure you want to delete release {} in {}? Say yes to confirm.",
                release_id, repo
            )),
            GitHubCommand::CancelWorkflow { repo, run_id } => Some(format!(
                "Are you sure you want to cancel workflow run {} in {}? Say yes to confirm.",
                run_id, repo
            )),
            GitHubCommand::ApprovePr { repo, pr_number } => Some(format!("Approve PR #{pr_number} in {repo}? Say yes to confirm.")),
            GitHubCommand::CommentPr { repo, pr_number, body } => {
                let body: String = body.chars().take(120).collect();
                Some(format!("Comment on PR #{pr_number} in {repo}: \"{body}\"? Say yes to confirm."))
            }
            GitHubCommand::CreatePr { repo, head, base, .. } => {
                Some(format!("Open a pull request in {repo} from {head} into {base}? Say yes to confirm."))
            }
            GitHubCommand::UpdateBranch { repo, pr_number } => {
                Some(format!("Update the branch of PR #{pr_number} in {repo}? Say yes to confirm."))
            }
            GitHubCommand::CreateRelease { repo, tag, .. } => Some(format!("Publish release {tag} in {repo}? Say yes to confirm.")),
            GitHubCommand::RerunWorkflow { repo, run_id } => {
                Some(format!("Run workflow {run_id} in {repo} again? Say yes to confirm."))
            }
            _ => None,
        }
    }

    /// Before a merge: would it conflict? `Err` carries what to say instead.
    async fn pre_check(&self, client: &octocrab::Octocrab) -> Result<(), GitHubResult> {
        let GitHubCommand::MergePr { repo, pr_number, .. } = self else { return Ok(()) };
        let (owner, repo_name) = split_repo(repo);
        let pr = client.pulls(owner, repo_name).get(*pr_number).await.map_err(|e| GitHubResult::Error {
            message: format!("Failed to fetch PR for conflict check: {e}"),
            status: None,
            is_auth_error: false,
        })?;
        let dirty = matches!(pr.mergeable_state, Some(octocrab::models::pulls::MergeableState::Dirty));
        if pr.mergeable.unwrap_or(false) && !dirty {
            return Ok(());
        }
        let message = format!("PR #{pr_number} has merge conflicts and cannot be merged automatically.");
        Err(merge_conflict(client, repo, *pr_number, message).await)
    }

    /// The work itself, against the GitHub API.
    async fn execute(&self, client: &octocrab::Octocrab) -> GitHubResult {
        match self {
            GitHubCommand::MergePr { repo, pr_number, method } => execute_merge_pr(client, repo, *pr_number, method).await,
            GitHubCommand::ListPrs { repo, state } => execute_list_prs(client, repo, state).await,
            GitHubCommand::GetPr { repo, pr_number } => execute_get_pr(client, repo, *pr_number).await,
            GitHubCommand::CreatePr { repo, title, head, base, body, draft } => {
                execute_create_pr(client, repo, title, head, base, body.as_deref(), *draft).await
            }
            GitHubCommand::RevertPr { repo, pr_number, title } => {
                execute_revert_pr(client, repo, *pr_number, title.as_deref()).await
            }
            GitHubCommand::FindPr { pr_number } => execute_find_pr(client, *pr_number).await,
            simple => match simple.call() {
                Some(call) => call.send(client).await,
                None => GitHubResult::Error { message: "I can't do that on GitHub, sir.".into(), status: None, is_auth_error: false },
            },
        }
    }
}

// ─── Command Implementations ───────────────────────────────────────────

/// Split "owner/repo" into ("owner", "repo").
/// If the string doesn't contain "/", returns ("", full_string).
fn split_repo(repo: &str) -> (&str, &str) {
    match repo.split_once('/') {
        Some((owner, name)) => (owner, name),
        None => ("", repo),
    }
}

/// Map an octocrab error to a GitHubResult::Error.
fn map_octocrab_error(e: octocrab::Error, context: &str) -> GitHubResult {
    let (status, is_auth) = match &e {
        octocrab::Error::GitHub { source, .. } => {
            let code = source.status_code.as_u16();
            let is_auth = code == 401 || code == 403;
            (Some(code), is_auth)
        }
        octocrab::Error::Hyper { .. } => (None, false),
        _ => (None, false),
    };

    let message = if is_auth {
        format!("Your GitHub token has expired or lacks permissions. Please reconnect GitHub in the NEXUS setup to {}.", context)
    } else {
        format!("Error trying to {}: {}", context, e)
    };

    GitHubResult::Error {
        message,
        status,
        is_auth_error: is_auth,
    }
}

// ─── Commands that are one request ─────────────────────────────────────

/// One request to GitHub and the words for it.
struct Call {
    method: Method,
    path: String,
    body: Option<Value>,
    /// "Error trying to {trying}: ...".
    trying: String,
    /// What is said about GitHub's answer.
    say: Box<dyn Fn(&Value) -> String + Send + Sync>,
}

impl Call {
    fn new(method: Method, path: String, body: Option<Value>, trying: String, say: String) -> Self {
        Call { method, path, body, trying, say: Box::new(move |_| say.clone()) }
    }

    /// A question for a list: numbered lines under `title`, or `empty` when there is nothing. `line` gives one entry's text.
    fn list(path: String, trying: String, title: String, empty: String, line: fn(&Value) -> String) -> Self {
        Self::list_in(path, trying, |reply| reply, usize::MAX, title, empty, line)
    }

    /// The same for a list that is a part of the answer, or long: `most` entries are read out.
    fn list_in(
        path: String,
        trying: String,
        part: fn(&Value) -> &Value,
        most: usize,
        title: String,
        empty: String,
        line: fn(&Value) -> String,
    ) -> Self {
        let say = move |reply: &Value| match part(reply).as_array() {
            Some(items) if !items.is_empty() => {
                let lines: Vec<String> =
                    items.iter().take(most).enumerate().map(|(i, item)| format!("{}. {}", i + 1, line(item))).collect();
                format!("{}:\n{}", title.replace("{count}", &items.len().to_string()), lines.join("\n"))
            }
            _ => empty.clone(),
        };
        Call { method: Method::GET, path, body: None, trying, say: Box::new(say) }
    }

    async fn send(self, client: &octocrab::Octocrab) -> GitHubResult {
        match request(client, self.method, &self.path, self.body.as_ref()).await {
            Ok(reply) => GitHubResult::Text { text: (self.say)(&reply) },
            Err(e) => map_octocrab_error(e, &self.trying),
        }
    }
}

/// One request; `Null` when GitHub answers without a body, as it does after a delete. (octocrab's own typed calls
/// report that as an error, although the work was done.)
async fn request(client: &octocrab::Octocrab, method: Method, path: &str, body: Option<&Value>) -> Result<Value, octocrab::Error> {
    let response = match method {
        Method::GET => client._get(path).await?,
        Method::POST => client._post(path, body).await?,
        Method::PUT => client._put(path, body).await?,
        Method::PATCH => client._patch(path, body).await?,
        _ => client._delete(path, body).await?,
    };
    let response = octocrab::map_github_error(response).await?;
    let empty = response.status().as_u16() == 204 || response.headers().get("content-length").is_some_and(|n| n == "0");
    if empty {
        return Ok(Value::Null);
    }
    <Value as octocrab::FromResponse>::from_response(response).await
}

/// `value[key]` as text, or `other`.
fn text<'a>(value: &'a Value, key: &str, other: &'a str) -> &'a str {
    value[key].as_str().unwrap_or(other)
}

fn yes(value: &Value, key: &str) -> bool {
    value[key].as_bool().unwrap_or(false)
}

fn login(user: &Value) -> String {
    text(user, "login", "(unknown)").to_string()
}

fn login_and_permission(user: &Value) -> String {
    let permission = ["admin", "push", "pull"].into_iter().find(|p| yes(&user["permissions"], p)).unwrap_or("unknown");
    format!("{} ({permission})", login(user))
}

fn changed_file(file: &Value) -> String {
    let lines = |key: &str| file[key].as_u64().unwrap_or(0);
    let (name, status) = (text(file, "filename", "(unknown)"), text(file, "status", "modified"));
    format!("{name} ({status}): +{} -{}", lines("additions"), lines("deletions"))
}

fn branch(branch: &Value) -> String {
    format!("{}{}", text(branch, "name", "(unknown)"), if yes(branch, "protected") { " (protected)" } else { "" })
}

fn release(release: &Value) -> String {
    let tag = text(release, "tag_name", "");
    let name = text(release, "name", text(release, "tag_name", "(unknown)"));
    let kind = if yes(release, "prerelease") { " [prerelease]" } else if yes(release, "draft") { " [draft]" } else { "" };
    format!("{name} (tag: {tag}){kind}")
}

fn workflow(workflow: &Value) -> String {
    let (name, path) = (text(workflow, "name", "(unknown)"), text(workflow, "path", ""));
    format!("{name} ({path}) — {}", text(workflow, "state", "unknown"))
}

fn workflow_run(run: &Value) -> String {
    let (status, conclusion) = (text(run, "status", "unknown"), text(run, "conclusion", "—"));
    let (title, branch) = (text(run, "display_title", "(no title)"), text(run, "head_branch", "?"));
    format!("#{} [{status} / {conclusion}] {title} ({branch})", run["id"].as_u64().unwrap_or(0))
}

/// The name a setting has in the API ("maintain", "admin").
fn api_name(setting: &impl Serialize) -> String {
    serde_json::to_value(setting).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

impl GitHubCommand {
    /// The commands that are one request with one sentence about it. `None` for those that need more steps.
    fn call(&self) -> Option<Call> {
        use GitHubCommand as C;
        Some(match self {
            C::ApprovePr { repo, pr_number: n } => Call::new(
                Method::POST,
                format!("/repos/{repo}/pulls/{n}/reviews"),
                Some(json!({ "event": "APPROVE" })),
                format!("approve PR #{n}"),
                format!("PR #{n} in {repo} has been approved, sir."),
            ),
            C::ClosePr { repo, pr_number: n } => Call::new(
                Method::PATCH,
                format!("/repos/{repo}/pulls/{n}"),
                Some(json!({ "state": "closed" })),
                format!("close PR #{n}"),
                format!("PR #{n} in {repo} has been closed, sir."),
            ),
            C::UpdateBranch { repo, pr_number: n } => Call::new(
                Method::PUT,
                format!("/repos/{repo}/pulls/{n}/update-branch"),
                None,
                format!("update branch for PR #{n}"),
                format!("Updated branch for PR #{n} in {repo} with the latest changes from the base branch, sir."),
            ),
            C::ListPrFiles { repo, pr_number: n } => Call::list(
                format!("/repos/{repo}/pulls/{n}/files"),
                format!("list files for PR #{n}"),
                format!("PR #{n} in {repo} changes {{count}} files"),
                format!("PR #{n} in {repo} has no changed files."),
                changed_file,
            ),
            // PRs are issues in GitHub's API — comments go to the issues endpoint
            C::CommentPr { repo, pr_number: n, body } => Call::new(
                Method::POST,
                format!("/repos/{repo}/issues/{n}/comments"),
                Some(json!({ "body": body })),
                format!("comment on PR #{n}"),
                format!("Comment added to PR #{n} in {repo}, sir."),
            ),
            C::AddCollaborator { repo, username, permission } => {
                let permission = api_name(permission);
                Call::new(
                    Method::PUT,
                    format!("/repos/{repo}/collaborators/{username}"),
                    Some(json!({ "permission": permission })),
                    format!("add collaborator {username} to {repo}"),
                    format!("Added {username} as a collaborator to {repo} with {permission} permission, sir. An invitation has been sent."),
                )
            }
            C::RemoveCollaborator { repo, username } => Call::new(
                Method::DELETE,
                format!("/repos/{repo}/collaborators/{username}"),
                None,
                format!("remove collaborator {username} from {repo}"),
                format!("Removed {username} as a collaborator from {repo}, sir."),
            ),
            C::ListCollaborators { repo } => Call::list(
                format!("/repos/{repo}/collaborators"),
                format!("list collaborators of {repo}"),
                format!("Collaborators of {repo}"),
                format!("{repo} has no collaborators."),
                login_and_permission,
            ),
            C::AddOrgMember { org, username, role } => {
                let role = api_name(role);
                let invited = format!("Invitation sent to {username} to join {org} as {role}. They must accept the invitation.");
                let added = format!("Added {username} to {org} as {role}, sir.");
                Call {
                    method: Method::PUT,
                    path: format!("/orgs/{org}/memberships/{username}"),
                    body: Some(json!({ "role": role })),
                    trying: format!("add {username} to org {org}"),
                    say: Box::new(move |reply| if text(reply, "state", "") == "pending" { invited.clone() } else { added.clone() }),
                }
            }
            C::RemoveOrgMember { org, username } => Call::new(
                Method::DELETE,
                format!("/orgs/{org}/memberships/{username}"),
                None,
                format!("remove {username} from org {org}"),
                format!("Removed {username} from the {org} organization, sir."),
            ),
            C::ListOrgMembers { org } => Call::list(
                format!("/orgs/{org}/members"),
                format!("list members of org {org}"),
                format!("Members of {org}"),
                format!("{org} has no members."),
                login,
            ),
            C::ConvertToOutsideCollaborator { org, username } => Call::new(
                Method::PUT,
                format!("/orgs/{org}/outside_collaborators/{username}"),
                None,
                format!("convert {username} to outside collaborator in {org}"),
                format!("Converted {username} to an outside collaborator in {org}, sir."),
            ),
            C::ListOutsideCollaborators { org } => Call::list(
                format!("/orgs/{org}/outside_collaborators"),
                format!("list outside collaborators of {org}"),
                format!("Outside collaborators of {org}"),
                format!("{org} has no outside collaborators."),
                login,
            ),
            C::SetBranchProtection {
                repo,
                branch,
                required_status_checks: checks,
                require_pr_reviews,
                required_review_count: count,
                enforce_admins,
            } => {
                let reviews = require_pr_reviews.then(|| {
                    json!({
                        "required_approving_review_count": count,
                        "dismiss_stale_reviews": true,
                        "require_code_owner_reviews": false,
                    })
                });
                let wanted = if *require_pr_reviews { count.to_string() } else { "none".into() };
                let named = if checks.is_empty() { "none".into() } else { checks.join(", ") };
                Call::new(
                    Method::PUT,
                    format!("/repos/{repo}/branches/{branch}/protection"),
                    Some(json!({
                        "required_status_checks": { "strict": true, "contexts": checks },
                        "enforce_admins": enforce_admins,
                        "restrictions": null,
                        "required_pull_request_reviews": reviews,
                    })),
                    format!("set branch protection on {branch} in {repo}"),
                    format!("Branch protection set for {branch} in {repo}, sir. Reviews required: {wanted}, Status checks: {named}."),
                )
            }
            C::DeleteBranch { repo, branch } => Call::new(
                Method::DELETE,
                format!("/repos/{repo}/git/refs/heads/{branch}"),
                None,
                format!("delete branch {branch} in {repo}"),
                format!("Deleted branch {branch} in {repo}, sir."),
            ),
            C::ListBranches { repo } => Call::list(
                format!("/repos/{repo}/branches"),
                format!("list branches in {repo}"),
                format!("Branches in {repo}"),
                format!("{repo} has no branches."),
                branch,
            ),
            C::CreateRelease { repo, tag, name, body, draft, prerelease, target_commitish } => {
                let mut wanted = json!({
                    "tag_name": tag,
                    "name": name,
                    "body": body.as_deref().unwrap_or(""),
                    "draft": draft,
                    "prerelease": prerelease,
                });
                if let Some(target) = target_commitish {
                    wanted["target_commitish"] = json!(target);
                }
                let created = format!("Created release {name} in {repo}. ");
                Call {
                    method: Method::POST,
                    path: format!("/repos/{repo}/releases"),
                    body: Some(wanted),
                    trying: format!("create release {name} in {repo}"),
                    say: Box::new(move |reply| match text(reply, "html_url", "") {
                        "" => created.clone(),
                        url => format!("{created}View at: {url}"),
                    }),
                }
            }
            C::ListReleases { repo } => Call::list_in(
                format!("/repos/{repo}/releases"),
                format!("list releases in {repo}"),
                |reply| reply,
                10,
                format!("Releases in {repo}"),
                format!("{repo} has no releases."),
                release,
            ),
            C::DeleteRelease { repo, release_id: id } => Call::new(
                Method::DELETE,
                format!("/repos/{repo}/releases/{id}"),
                None,
                format!("delete release {id} in {repo}"),
                format!("Deleted release {id} in {repo}, sir."),
            ),
            C::ListWorkflows { repo } => Call::list_in(
                format!("/repos/{repo}/actions/workflows"),
                format!("list workflows in {repo}"),
                |reply| &reply["workflows"],
                usize::MAX,
                format!("Workflows in {repo}"),
                format!("{repo} has no GitHub Actions workflows."),
                workflow,
            ),
            C::ListWorkflowRuns { repo, workflow_file } => Call::list_in(
                match workflow_file {
                    Some(file) => format!("/repos/{repo}/actions/workflows/{file}/runs"),
                    None => format!("/repos/{repo}/actions/runs"),
                },
                format!("list workflow runs in {repo}"),
                |reply| &reply["workflow_runs"],
                10,
                format!("Recent workflow runs in {repo}"),
                format!("No workflow runs found in {repo}."),
                workflow_run,
            ),
            C::RerunWorkflow { repo, run_id } => Call::new(
                Method::POST,
                format!("/repos/{repo}/actions/runs/{run_id}/rerun"),
                None,
                format!("rerun workflow {run_id} in {repo}"),
                format!("Rerun workflow {run_id} in {repo}, sir."),
            ),
            C::CancelWorkflow { repo, run_id } => Call::new(
                Method::POST,
                format!("/repos/{repo}/actions/runs/{run_id}/cancel"),
                None,
                format!("cancel workflow {run_id} in {repo}"),
                format!("Cancelled workflow {run_id} in {repo}, sir."),
            ),
            _ => return None,
        })
    }
}

// ─── Merge PR ──────────────────────────────────────────────────────────

async fn merge_conflict(client: &octocrab::Octocrab, repo: &str, pr_number: u64, message: String) -> GitHubResult {
    let conflict_files = fetch_conflict_details(client, repo, pr_number).await;
    GitHubResult::MergeConflict { pr_number, repo: repo.to_string(), conflict_files, message }
}

async fn execute_merge_pr(client: &octocrab::Octocrab, repo: &str, pr_number: u64, method: &MergeMethod) -> GitHubResult {
    let (owner, repo_name) = split_repo(repo);
    // The pull request's own title becomes the commit title.
    let title = match client.pulls(owner, repo_name).get(pr_number).await {
        Ok(pr) => pr.title.unwrap_or_else(|| format!("Merge PR #{pr_number}")),
        Err(e) => return map_octocrab_error(e, &format!("fetch PR #{pr_number} for merge")),
    };
    let method = api_name(method);
    let body = json!({ "commit_title": title, "merge_method": method });
    match request(client, Method::PUT, &format!("/repos/{repo}/pulls/{pr_number}/merge"), Some(&body)).await {
        Ok(_) => GitHubResult::Text { text: format!("PR #{pr_number} has been {method} merged into {repo}, sir.") },
        // 405: a conflict. `pre_check` should have caught it.
        Err(octocrab::Error::GitHub { source, .. }) if source.status_code.as_u16() == 405 => {
            let message = format!("PR #{pr_number} has merge conflicts and cannot be merged.");
            merge_conflict(client, repo, pr_number, message).await
        }
        Err(e) => map_octocrab_error(e, &format!("merge PR #{pr_number}")),
    }
}

// ─── List PRs ──────────────────────────────────────────────────────────

/// Fetch ALL PRs across every repository the authenticated user has access to.
///
/// This covers repos where the user is:
///   - Owner (their own repos)
///   - Collaborator (invited to someone else's repo)
///   - Organization member (repos owned by orgs the user belongs to)
///
/// Uses a two-step approach:
///   1. List all repos via `GET /user/repos?affiliation=owner,collaborator,organization_member`
///   2. Fetch PRs from each repo in parallel via `GET /repos/{owner}/{repo}/pulls`
///   3. Aggregate, sort by created_at desc, cap at 100
///
/// This replaces the old `author:{username}` search which only found PRs the
/// user *created*. The new approach finds ALL PRs in ALL repos the user has
/// access to — including PRs opened by teammates, contributors, etc.
async fn execute_list_prs_account_wide(
    client: &octocrab::Octocrab,
    state: &str,
) -> GitHubResult {
    // 1. Get the authenticated user's login (for logging)
    let current_user = match client.current().user().await {
        Ok(u) => u,
        Err(e) => return map_octocrab_error(e, "fetch current user for account-wide PR list"),
    };
    let username = &current_user.login;
    tracing::info!("[github_cmd] account-wide PR list for user '{}', state='{}'", username, state);

    // 2. List ALL repos the user has access to (owner + collaborator + org member)
    let repo_page = match client
        .current()
        .list_repos_for_authenticated_user()
        .affiliation("owner,collaborator,organization_member")
        .per_page(100)
        .send()
        .await
    {
        Ok(page) => page,
        Err(e) => return map_octocrab_error(e, "list repos for account-wide PR list"),
    };

    // The first page only: 100 repos, to avoid excessive API calls.
    let repo_list: Vec<String> =
        repo_page.items.iter().filter_map(|repo| Some(format!("{}/{}", repo.owner.as_ref()?.login, repo.name))).collect();

    let repo_count = repo_list.len();
    tracing::info!("[github_cmd] account-wide PR list: fetching from {} repos", repo_count);

    if repo_list.is_empty() {
        return GitHubResult::Text {
            text: "You don't have any accessible repositories, sir.".to_string(),
        };
    }

    // 3. Fetch PRs from each repo in parallel (capped concurrency to avoid
    //    hitting GitHub's rate limit). We use tokio JoinSet with chunks of 10.
    let mut all_prs: Vec<PrSummary> = Vec::new();
    const CONCURRENCY: usize = 10;

    for chunk in repo_list.chunks(CONCURRENCY) {
        let mut set = tokio::task::JoinSet::new();
        for repo in chunk {
            let (client, repo, state) = (client.clone(), repo.clone(), state.to_string());
            set.spawn(async move {
                pull_requests_of(&client, &repo, &state).await.unwrap_or_else(|e| {
                    tracing::warn!("[github_cmd] failed to fetch PRs from {repo}: {e}");
                    Vec::new()
                })
            });
        }
        while let Some(res) = set.join_next().await {
            if let Ok(prs) = res {
                all_prs.extend(prs);
            }
        }
    }

    if all_prs.is_empty() {
        return GitHubResult::Text {
            text: format!("You have no {} pull requests across your {} repositories.", state, repo_count),
        };
    }

    // 5. Sort by created_at descending (latest first)
    all_prs.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    // 6. Cap at 100 PRs to keep the sidebar manageable
    all_prs.truncate(100);

    let count = all_prs.len();
    tracing::info!("[github_cmd] account-wide PR list: {} PRs from {} repos for user '{}'", count, repo_count, username);

    GitHubResult::PrList {
        repo: "all repositories".to_string(),
        state: state.to_string(),
        prs: all_prs,
    }
}

enum FindPrOutcome {
    Hit(PrSummary),
    RateLimitOrAccess,
    None,
}

/// Find an open PR with the given number across all repositories the user has access to.
async fn execute_find_pr(
    client: &octocrab::Octocrab,
    pr_number: u64,
) -> GitHubResult {
    /// One question to GitHub per project, twenty at a time; more would take too long to wait for.
    const MOST_PROJECTS: usize = 200;
    let entries = crate::github_repo_index::entries().await;
    let mut candidate_repos: Vec<crate::github_repo_index::RepoEntry> = entries
        .into_iter()
        .filter(|e| e.open_issues > 0)
        .collect();
    candidate_repos.sort_by(|a, b| b.open_issues.cmp(&a.open_issues));
    let not_checked = candidate_repos.len().saturating_sub(MOST_PROJECTS);
    candidate_repos.truncate(MOST_PROJECTS);

    let mut all_prs: Vec<PrSummary> = Vec::new();
    let mut had_rate_limit_or_access = false;
    const CONCURRENCY: usize = 20;

    for chunk in candidate_repos.chunks(CONCURRENCY) {
        let mut set = tokio::task::JoinSet::new();
        for entry in chunk {
            let client = client.clone();
            let owner = entry.owner.clone();
            let name = entry.name.clone();
            let full_name = entry.full_name.clone();
            set.spawn(async move {
                match client.pulls(&owner, &name).get(pr_number).await {
                    Ok(pr) if matches!(pr.state, Some(octocrab::models::IssueState::Open)) => {
                        FindPrOutcome::Hit(PrSummary::new(&pr, &full_name, "open"))
                    }
                    Ok(_) => FindPrOutcome::None,
                    Err(octocrab::Error::GitHub { source, .. }) if matches!(source.status_code.as_u16(), 403 | 429) => {
                        FindPrOutcome::RateLimitOrAccess
                    }
                    Err(_) => FindPrOutcome::None,
                }
            });
        }
        while let Some(res) = set.join_next().await {
            if let Ok(outcome) = res {
                match outcome {
                    FindPrOutcome::Hit(summary) => all_prs.push(summary),
                    FindPrOutcome::RateLimitOrAccess => had_rate_limit_or_access = true,
                    FindPrOutcome::None => {}
                }
            }
        }
    }

    if all_prs.is_empty() && had_rate_limit_or_access {
        return GitHubResult::Error {
            message: "GitHub rate limit or access problem, sir.".to_string(),
            status: Some(429),
            is_auth_error: false,
        };
    }

    if all_prs.is_empty() && not_checked > 0 {
        return GitHubResult::Text {
            text: format!("PR {pr_number} isn't open in your {MOST_PROJECTS} busiest projects, sir. I did not check the other {not_checked}. Which project is it in?"),
        };
    }

    GitHubResult::PrList {
        repo: format!("PR #{}", pr_number),
        state: "open".to_string(),
        prs: all_prs,
    }
}

/// Produce a speakable summary of repositories containing open PR `pr_number`.
pub fn find_pr_summary(pr_number: u64, prs: &[PrSummary]) -> String {
    fn repo_name(r: &str) -> &str {
        r.split_once('/').map(|(_, name)| name).unwrap_or(r)
    }
    match prs {
        [] => format!("No open PR {} in your repositories, sir.", pr_number),
        [one] => format!("PR {} is open in {}", pr_number, repo_name(&one.repo)),
        [a, b] => format!(
            "PR {} is open in {} and {}",
            pr_number,
            repo_name(&a.repo),
            repo_name(&b.repo)
        ),
        [a, b, rest @ ..] => format!(
            "PR {} is open in {}, {} and {} more",
            pr_number,
            repo_name(&a.repo),
            repo_name(&b.repo),
            rest.len()
        ),
    }
}

/// Resolve or qualify a repository string against repository resolution.
///
/// If `repo` already contains '/', it passes through as `Ok(vec![repo.to_string()])`.
/// If `repo` is empty, it returns `Ok(vec![String::new()])`.
/// Otherwise, maps `Resolution`:
/// - `One(e)` -> `Ok(vec![e.full_name])`
/// - `Many(v)` -> `Ok(v.into_iter().take(5).map(|e| e.full_name).collect())`
/// - `None` -> `Err("I couldn't find a repository called {repo}, sir.")`
pub fn qualify_repo(
    repo: &str,
    resolution: crate::github_repo_index::Resolution,
) -> Result<Vec<String>, String> {
    if repo.is_empty() {
        return Ok(vec![String::new()]);
    }
    if repo.contains('/') {
        return Ok(vec![repo.to_string()]);
    }

    match resolution {
        crate::github_repo_index::Resolution::One(e) => Ok(vec![e.full_name]),
        crate::github_repo_index::Resolution::Many(v) => {
            let list: Vec<String> = v.into_iter().take(5).map(|e| e.full_name).collect();
            if list.is_empty() {
                Err(format!("I couldn't find a repository called {}, sir.", repo))
            } else {
                Ok(list)
            }
        }
        crate::github_repo_index::Resolution::None => {
            Err(format!("I couldn't find a repository called {}, sir.", repo))
        }
    }
}

async fn execute_list_prs(
    client: &octocrab::Octocrab,
    repo: &str,
    state: &str,
) -> GitHubResult {
    // If no repo is specified, fetch ALL PRs across the user's entire account
    // using the GitHub Search API. This handles "Open PR list" without a repo.
    if repo.is_empty() {
        return execute_list_prs_account_wide(client, state).await;
    }

    let target_repos = if !repo.contains('/') {
        let res = crate::github_repo_index::resolve_name(repo).await;
        match qualify_repo(repo, res) {
            Ok(repos) => repos,
            Err(msg) => {
                return GitHubResult::Error {
                    message: msg,
                    status: Some(404),
                    is_auth_error: false,
                };
            }
        }
    } else {
        vec![repo.to_string()]
    };

    let mut all_summaries: Vec<PrSummary> = Vec::new();
    for target in &target_repos {
        match pull_requests_of(client, target, state).await {
            Ok(prs) => all_summaries.extend(prs),
            Err(e) if target_repos.len() == 1 => return map_octocrab_error(e, &format!("list PRs in {target}")),
            Err(_) => {}
        }
    }

    if all_summaries.is_empty() {
        return GitHubResult::Text {
            text: format!("There are no {} pull requests in {}.", state, repo),
        };
    }

    // Sort by created_at descending (latest first)
    all_summaries.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    GitHubResult::PrList {
        repo: if target_repos.len() == 1 {
            target_repos[0].clone()
        } else {
            repo.to_string()
        },
        state: state.to_string(),
        prs: all_summaries,
    }
}

// ─── Get PR ────────────────────────────────────────────────────────────

async fn execute_get_pr(
    client: &octocrab::Octocrab,
    repo: &str,
    pr_number: u64,
) -> GitHubResult {
    let (owner, repo_name) = split_repo(repo);

    let pr = match client.pulls(owner, repo_name).get(pr_number).await {
        Ok(pr) => pr,
        Err(e) => return map_octocrab_error(e, &format!("fetch PR #{}", pr_number)),
    };

    let mergeable_state = format!("{:?}", pr.mergeable_state.unwrap_or(octocrab::models::pulls::MergeableState::Unknown));
    let author = pr
        .user
        .as_ref()
        .map(|u| u.login.as_str())
        .unwrap_or("unknown");
    let state_str = match pr.state {
        Some(octocrab::models::IssueState::Open) => "open",
        Some(octocrab::models::IssueState::Closed) => "closed",
        Some(_) => "unknown",
        None => "unknown",
    };

    GitHubResult::Text {
        text: format!(
            "PR #{}: {}\nState: {}\nAuthor: {}\nMergeable: {}\nChanges: +{} -{} across {} files\n\n{}",
            pr.number,
            pr.title.as_deref().unwrap_or("(no title)"),
            state_str,
            author,
            mergeable_state,
            pr.additions.unwrap_or(0),
            pr.deletions.unwrap_or(0),
            pr.changed_files.unwrap_or(0),
            pr.body.as_deref().unwrap_or("(no description)").chars().take(500).collect::<String>()
        ),
    }
}

// ─── Create PR ─────────────────────────────────────────────────────────

async fn execute_create_pr(
    client: &octocrab::Octocrab,
    repo: &str,
    title: &str,
    head: &str,
    base: &str,
    body: Option<&str>,
    draft: bool,
) -> GitHubResult {
    let (owner, repo_name) = split_repo(repo);

    let result = client
        .pulls(owner, repo_name)
        .create(title, head, base)
        .body(body.unwrap_or(""))
        .draft(draft)
        .send()
        .await;

    match result {
        Ok(pr) => GitHubResult::Text {
            text: format!(
                "Created PR #{}: {} in {}. {}{}",
                pr.number,
                pr.title.as_deref().unwrap_or(title),
                repo,
                if draft { "(draft) " } else { "" },
                pr.html_url
                    .as_ref()
                    .map(|u| format!("View at: {}", u))
                    .unwrap_or_default()
            ),
        },
        Err(e) => map_octocrab_error(e, &format!("create PR in {}", repo)),
    }
}

// ─── Revert PR ─────────────────────────────────────────────────────────

async fn execute_revert_pr(client: &octocrab::Octocrab, repo: &str, pr_number: u64, custom_title: Option<&str>) -> GitHubResult {
    let (owner, repo_name) = split_repo(repo);
    let pr = match client.pulls(owner, repo_name).get(pr_number).await {
        Ok(pr) => pr,
        Err(e) => return map_octocrab_error(e, &format!("fetch PR #{pr_number} for revert")),
    };
    let Some(merge_commit_sha) = pr.merge_commit_sha else {
        return GitHubResult::Error {
            message: format!("PR #{pr_number} has not been merged yet — cannot revert an unmerged PR."),
            status: None,
            is_auth_error: false,
        };
    };
    let title = custom_title.map_or_else(|| format!("Revert \"{}\"", pr.title.as_deref().unwrap_or("PR")), str::to_string);
    let body = json!({ "title": title, "body": format!("This reverts PR #{pr_number}."), "commit_sha": merge_commit_sha });
    match request(client, Method::POST, &format!("/repos/{repo}/pulls/{pr_number}/revert"), Some(&body)).await {
        Ok(reply) => GitHubResult::Text {
            text: format!(
                "Created revert PR #{} for PR #{pr_number} in {repo}. View at: {}",
                reply["number"].as_u64().unwrap_or(0),
                text(&reply, "html_url", "")
            ),
        },
        Err(e) => map_octocrab_error(e, &format!("revert PR #{pr_number}")),
    }
}

// ─── Conflict Detection ────────────────────────────────────────────────

/// Fetch conflict details for a PR. This retrieves the files changed
/// in the PR and identifies which ones have conflict markers.
async fn fetch_conflict_details(
    client: &octocrab::Octocrab,
    repo: &str,
    pr_number: u64,
) -> Vec<ConflictFile> {
    let files = match request(client, Method::GET, &format!("/repos/{repo}/pulls/{pr_number}/files"), None).await {
        Ok(v) => v.as_array().cloned().unwrap_or_default(),
        Err(e) => {
            tracing::warn!("github_cmd: failed to fetch PR files for conflict details: {}", e);
            return Vec::new();
        }
    };

    let mut conflict_files = Vec::new();

    for file in files {
        let filename = file["filename"]
            .as_str()
            .unwrap_or("(unknown)")
            .to_string();

        // Check if the file has merge conflict markers in the patch
        let patch = file["patch"].as_str().unwrap_or("");

        // Conflict markers in a diff patch appear as:
        // +<<<<<<< HEAD
        // +=======
        // +>>>>>>> branch
        let has_conflicts = patch.contains("<<<<<<<") && patch.contains(">>>>>>>");

        if has_conflicts {
            let blocks = extract_conflict_blocks_from_patch(patch);
            conflict_files.push(ConflictFile {
                filename,
                conflict_count: blocks.len(),
                blocks,
            });
        }
    }

    conflict_files
}

/// Extract conflict blocks from a git patch string.
/// Conflict markers in patches appear as added lines starting with
/// +<<<<<<<, +=======, +>>>>>>>.
fn extract_conflict_blocks_from_patch(patch: &str) -> Vec<ConflictBlock> {
    let mut blocks = Vec::new();
    let mut current_head = String::new();
    let mut current_branch = String::new();
    let mut in_head = false;
    let mut in_branch = false;
    let mut start_line = 0;
    let mut line_num = 0;

    for line in patch.lines() {
        line_num += 1;

        // Strip the leading "+" for added lines in a patch
        let content = if line.starts_with('+') {
            &line[1..]
        } else if line.starts_with('-') {
            continue;
        } else {
            continue;
        };

        if content.starts_with("<<<<<<<") {
            in_head = true;
            in_branch = false;
            start_line = line_num;
            current_head.clear();
            current_branch.clear();
        } else if content.starts_with("=======") {
            in_head = false;
            in_branch = true;
        } else if content.starts_with(">>>>>>>") {
            in_head = false;
            in_branch = false;
            blocks.push(ConflictBlock {
                start_line,
                head_content: current_head.trim().to_string(),
                branch_content: current_branch.trim().to_string(),
            });
            current_head.clear();
            current_branch.clear();
        } else if in_head {
            current_head.push_str(content);
            current_head.push('\n');
        } else if in_branch {
            current_branch.push_str(content);
            current_branch.push('\n');
        }
    }

    blocks
}

// ─── Public API: execute_command ───────────────────────────────────────

/// The `repo` field of a command that has one.
macro_rules! repo_field {
    ($command:expr) => {
        match $command {
            GitHubCommand::MergePr { repo, .. }
            | GitHubCommand::ApprovePr { repo, .. }
            | GitHubCommand::ClosePr { repo, .. }
            | GitHubCommand::ListPrs { repo, .. }
            | GitHubCommand::GetPr { repo, .. }
            | GitHubCommand::CreatePr { repo, .. }
            | GitHubCommand::UpdateBranch { repo, .. }
            | GitHubCommand::RevertPr { repo, .. }
            | GitHubCommand::ListPrFiles { repo, .. }
            | GitHubCommand::CommentPr { repo, .. }
            | GitHubCommand::AddCollaborator { repo, .. }
            | GitHubCommand::RemoveCollaborator { repo, .. }
            | GitHubCommand::ListCollaborators { repo, .. }
            | GitHubCommand::SetBranchProtection { repo, .. }
            | GitHubCommand::DeleteBranch { repo, .. }
            | GitHubCommand::ListBranches { repo, .. }
            | GitHubCommand::CreateRelease { repo, .. }
            | GitHubCommand::ListReleases { repo, .. }
            | GitHubCommand::DeleteRelease { repo, .. }
            | GitHubCommand::ListWorkflows { repo, .. }
            | GitHubCommand::ListWorkflowRuns { repo, .. }
            | GitHubCommand::RerunWorkflow { repo, .. }
            | GitHubCommand::CancelWorkflow { repo, .. } => Some(repo),
            _ => None,
        }
    };
}

pub(crate) fn command_repo(cmd: &GitHubCommand) -> Option<&str> {
    repo_field!(cmd).map(String::as_str)
}

pub(crate) fn with_resolved_repo(cmd: &GitHubCommand, resolved: String) -> GitHubCommand {
    let mut c = cmd.clone();
    if let Some(repo) = repo_field!(&mut c) {
        *repo = resolved;
    }
    c
}

/// Execute a GitHub command. This is the main entry point called by
/// the orchestrator when routing to `Subsystem::GitHub`.
///
/// Steps:
///   1. Build octocrab client (fetches token from Worker)
///   2. Run pre-check (e.g., conflict detection for merge)
///   3. If destructive and not confirmed → return NeedsConfirmation
///   4. Execute the command
///   5. Return the result
pub async fn execute_command(
    worker_url: &str,
    user_id: &str,
    command: &GitHubCommand,
    confirmed: bool,
) -> GitHubResult {
    // Resolve bare repository names (without '/') if present.
    // ListPrs handles multiple matches internally; for other single-repo commands,
    // resolve to a single repo or return an informative error.
    let resolved_cmd;
    let cmd_ref = if let Some(bare_repo) = command_repo(command) {
        if !bare_repo.is_empty()
            && !bare_repo.contains('/')
            && !matches!(command, GitHubCommand::ListPrs { .. })
        {
            match crate::github_repo_index::resolve_name(bare_repo).await {
                crate::github_repo_index::Resolution::One(e) => {
                    resolved_cmd = with_resolved_repo(command, e.full_name);
                    &resolved_cmd
                }
                crate::github_repo_index::Resolution::Many(v) => {
                    let choices: Vec<String> = v.into_iter().map(|e| e.full_name).collect();
                    return GitHubResult::WhichProject {
                        question: crate::github_repo_index::which_one(bare_repo, &choices),
                        command: command.clone(),
                        choices,
                    };
                }
                crate::github_repo_index::Resolution::None => {
                    return GitHubResult::Error {
                        message: format!("I couldn't find a repository called {}, sir.", bare_repo),
                        status: Some(404),
                        is_auth_error: false,
                    };
                }
            }
        } else {
            command
        }
    } else {
        command
    };

    // Build the octocrab client
    let client = match build_octocrab_client(worker_url, user_id).await {
        Ok(c) => c,
        Err(e) => {
            return GitHubResult::Error {
                message: e,
                status: None,
                is_auth_error: true,
            }
        }
    };

    // Pre-check (e.g., conflict detection for merge)
    if let Err(conflict_result) = cmd_ref.pre_check(&client).await {
        return conflict_result;
    }

    // If destructive and not confirmed, ask for confirmation
    if cmd_ref.is_destructive() && !confirmed {
        // no question written for it is no reason to go ahead
        let prompt = cmd_ref.confirmation_prompt().unwrap_or_else(|| "This changes something on GitHub. Say yes to confirm.".into());
        return GitHubResult::NeedsConfirmation {
            prompt,
            command: cmd_ref.clone(),
        };
    }

    // Execute
    cmd_ref.execute(&client).await
}

// ─── Tests ─────────────────────────────────────────────────────────────

#[cfg(test)]
#[path = "github_cmd_wire_test.rs"]
mod wire_test;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_repo() {
        assert_eq!(split_repo("owner/repo"), ("owner", "repo"));
        assert_eq!(split_repo("Engine-NEXUS/NEXUS-Agent"), ("Engine-NEXUS", "NEXUS-Agent"));
        assert_eq!(split_repo("single"), ("", "single"));
    }

    #[test]
    fn test_find_pr_summary() {
        let make_pr = |repo: &str| PrSummary {
            number: 34,
            title: "Fix bug".into(),
            author: "alice".into(),
            repo: repo.into(),
            state: "open".into(),
            created_at: "2026-10-25T12:00:00Z".into(),
            mergeable: None,
        };

        // 0 hits
        assert_eq!(
            find_pr_summary(34, &[]),
            "No open PR 34 in your repositories, sir."
        );

        // 1 hit
        let prs1 = vec![make_pr("asha/zync")];
        assert_eq!(
            find_pr_summary(34, &prs1),
            "PR 34 is open in zync"
        );

        // 2 hits
        let prs2 = vec![make_pr("asha/zync"), make_pr("asha/ledger-ai")];
        assert_eq!(
            find_pr_summary(34, &prs2),
            "PR 34 is open in zync and ledger-ai"
        );

        // 3 hits
        let prs3 = vec![
            make_pr("asha/zync"),
            make_pr("asha/ledger-ai"),
            make_pr("acme/servx"),
        ];
        assert_eq!(
            find_pr_summary(34, &prs3),
            "PR 34 is open in zync, ledger-ai and 1 more"
        );

        // 5 hits
        let prs5 = vec![
            make_pr("asha/zync"),
            make_pr("asha/ledger-ai"),
            make_pr("acme/servx"),
            make_pr("acme/nexus"),
            make_pr("acme/web"),
        ];
        assert_eq!(
            find_pr_summary(34, &prs5),
            "PR 34 is open in zync, ledger-ai and 3 more"
        );
    }

    #[test]
    fn test_qualify_repo_already_qualified() {
        let res = qualify_repo("owner/repo", crate::github_repo_index::Resolution::None);
        assert_eq!(res, Ok(vec!["owner/repo".to_string()]));
    }

    #[test]
    fn test_qualify_repo_empty() {
        let res = qualify_repo("", crate::github_repo_index::Resolution::None);
        assert_eq!(res, Ok(vec![String::new()]));
    }

    #[test]
    fn test_qualify_repo_one() {
        let entry = crate::github_repo_index::RepoEntry {
            full_name: "acme/zync".into(),
            owner: "acme".into(),
            name: "zync".into(),
            owner_type: "Organization".into(),
            open_issues: 3,
        };
        let res = qualify_repo("zync", crate::github_repo_index::Resolution::One(entry));
        assert_eq!(res, Ok(vec!["acme/zync".to_string()]));
    }

    #[test]
    fn test_qualify_repo_many() {
        let e1 = crate::github_repo_index::RepoEntry {
            full_name: "asha/zync".into(),
            owner: "asha".into(),
            name: "zync".into(),
            owner_type: "User".into(),
            open_issues: 1,
        };
        let e2 = crate::github_repo_index::RepoEntry {
            full_name: "acme/zync".into(),
            owner: "acme".into(),
            name: "zync".into(),
            owner_type: "Organization".into(),
            open_issues: 5,
        };
        let res = qualify_repo("zync", crate::github_repo_index::Resolution::Many(vec![e1, e2]));
        assert_eq!(res, Ok(vec!["asha/zync".to_string(), "acme/zync".to_string()]));
    }

    #[test]
    fn test_qualify_repo_none() {
        let res = qualify_repo("zync", crate::github_repo_index::Resolution::None);
        assert!(res.is_err());
        assert_eq!(res.unwrap_err(), "I couldn't find a repository called zync, sir.");
    }

    #[test]
    fn test_merge_method_default() {
        assert_eq!(MergeMethod::default(), MergeMethod::Squash);
    }

    #[test]
    fn test_collaborator_permission_default() {
        assert_eq!(CollaboratorPermission::default(), CollaboratorPermission::Push);
    }

    #[test]
    fn test_org_role_default() {
        assert_eq!(OrgRole::default(), OrgRole::Member);
    }

    #[test]
    fn test_command_is_destructive() {
        assert!(GitHubCommand::MergePr {
            repo: "owner/repo".into(),
            pr_number: 1,
            method: MergeMethod::Squash,
        }
        .is_destructive());

        assert!(GitHubCommand::ClosePr {
            repo: "owner/repo".into(),
            pr_number: 1,
        }
        .is_destructive());

        // others see it: it asks since change 295
        assert!(GitHubCommand::ApprovePr {
            repo: "owner/repo".into(),
            pr_number: 1,
        }
        .is_destructive());

        assert!(!GitHubCommand::ListPrs {
            repo: "owner/repo".into(),
            state: "open".into(),
        }
        .is_destructive());

        assert!(!GitHubCommand::GetPr {
            repo: "owner/repo".into(),
            pr_number: 1,
        }
        .is_destructive());
    }

    #[test]
    fn test_confirmation_prompt_merge() {
        let cmd = GitHubCommand::MergePr {
            repo: "Engine-NEXUS/NEXUS-Agent".into(),
            pr_number: 25,
            method: MergeMethod::Squash,
        };
        let prompt = cmd.confirmation_prompt().unwrap();
        assert!(prompt.contains("PR #25"));
        assert!(prompt.contains("Engine-NEXUS/NEXUS-Agent"));
        assert!(prompt.contains("squash"));
    }

    #[test]
    fn test_confirmation_prompt_close() {
        let cmd = GitHubCommand::ClosePr {
            repo: "owner/repo".into(),
            pr_number: 42,
        };
        let prompt = cmd.confirmation_prompt().unwrap();
        assert!(prompt.contains("PR #42"));
        assert!(prompt.contains("close"));
    }

    #[test]
    fn test_confirmation_prompt_none_for_non_destructive() {
        let cmd = GitHubCommand::ApprovePr {
            repo: "owner/repo".into(),
            pr_number: 1,
        };
        assert!(cmd.confirmation_prompt().unwrap().contains("PR #1"));

        let cmd = GitHubCommand::ListPrs {
            repo: "owner/repo".into(),
            state: "open".into(),
        };
        assert!(cmd.confirmation_prompt().is_none());
    }

    #[test]
    fn test_command_serialization() {
        let cmd = GitHubCommand::MergePr {
            repo: "owner/repo".into(),
            pr_number: 42,
            method: MergeMethod::Rebase,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"merge_pr\""));
        assert!(json.contains("\"repo\":\"owner/repo\""));
        assert!(json.contains("\"pr_number\":42"));
        assert!(json.contains("\"method\":\"rebase\""));

        // Deserialize back
        let deserialized: GitHubCommand = serde_json::from_str(&json).unwrap();
        match deserialized {
            GitHubCommand::MergePr {
                repo,
                pr_number,
                method,
            } => {
                assert_eq!(repo, "owner/repo");
                assert_eq!(pr_number, 42);
                assert_eq!(method, MergeMethod::Rebase);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_extract_conflict_blocks_from_patch() {
        let patch = r#"+<<<<<<< HEAD
+fn auth() -> Result<Token> {
+    token::generate()
+}
+=======
+fn auth() -> Result<Token> {
+    oauth::exchange(code)
+}
+>>>>>>> feature-branch
"#;
        let blocks = extract_conflict_blocks_from_patch(patch);
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].head_content.contains("token::generate"));
        assert!(blocks[0].branch_content.contains("oauth::exchange"));
    }

    #[test]
    fn test_extract_conflict_blocks_multiple() {
        let patch = r#"+<<<<<<< HEAD
+let x = 1;
+=======
+let x = 2;
+>>>>>>> branch
+some other line
+<<<<<<< HEAD
+let y = 3;
+=======
+let y = 4;
+>>>>>>> branch
"#;
        let blocks = extract_conflict_blocks_from_patch(patch);
        assert_eq!(blocks.len(), 2);
        assert!(blocks[0].head_content.contains("x = 1"));
        assert!(blocks[1].head_content.contains("y = 3"));
    }

    #[test]
    fn test_extract_conflict_blocks_no_conflicts() {
        let patch = "+let x = 1;\n+let y = 2;\n";
        let blocks = extract_conflict_blocks_from_patch(patch);
        assert!(blocks.is_empty());
    }

    #[test]
    fn test_github_result_serialization() {
        let result = GitHubResult::Text {
            text: "PR merged".into(),
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("\"type\":\"text\""));
        assert!(json.contains("\"text\":\"PR merged\""));
    }

    #[test]
    fn test_github_result_needs_confirmation_serialization() {
        let cmd = GitHubCommand::MergePr {
            repo: "owner/repo".into(),
            pr_number: 1,
            method: MergeMethod::Squash,
        };
        let result = GitHubResult::NeedsConfirmation {
            prompt: "Are you sure?".into(),
            command: cmd,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("\"type\":\"needs_confirmation\""));
        assert!(json.contains("\"prompt\":\"Are you sure?\""));
        assert!(json.contains("\"command\":\"merge_pr\""));
    }

    #[test]
    fn test_github_result_merge_conflict_serialization() {
        let result = GitHubResult::MergeConflict {
            pr_number: 25,
            repo: "owner/repo".into(),
            conflict_files: vec![ConflictFile {
                filename: "src/main.rs".into(),
                conflict_count: 1,
                blocks: vec![ConflictBlock {
                    start_line: 10,
                    head_content: "let x = 1;".into(),
                    branch_content: "let x = 2;".into(),
                }],
            }],
            message: "Has conflicts".into(),
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("\"type\":\"merge_conflict\""));
        assert!(json.contains("\"pr_number\":25"));
        assert!(json.contains("\"filename\":\"src/main.rs\""));
        assert!(json.contains("\"head_content\":\"let x = 1;\""));
    }

    #[test]
    fn test_cached_token_validity() {
        let now = chrono::Utc::now().timestamp() as f64;

        // Classic token (no expiry) — always valid
        let classic = CachedToken {
            token: "abc".into(),
            expires_at: 0.0,
        };
        assert!(classic.is_valid());

        // Token that expires in 1 hour — valid
        let valid = CachedToken {
            token: "abc".into(),
            expires_at: now + 3600.0,
        };
        assert!(valid.is_valid());

        // Token that expired 10 minutes ago — invalid
        let expired = CachedToken {
            token: "abc".into(),
            expires_at: now - 600.0,
        };
        assert!(!expired.is_valid());

        // Token that expires in 3 minutes — invalid (we refresh 5 min before)
        let soon_expire = CachedToken {
            token: "abc".into(),
            expires_at: now + 180.0,
        };
        assert!(!soon_expire.is_valid());
    }

    #[test]
    fn test_default_pr_state() {
        assert_eq!(default_pr_state(), "open");
    }

    #[test]
    fn test_github_result_error_serialization() {
        let result = GitHubResult::Error {
            message: "Token expired".into(),
            status: Some(401),
            is_auth_error: true,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("\"type\":\"error\""));
        assert!(json.contains("\"status\":401"));
        assert!(json.contains("\"is_auth_error\":true"));
    }

    #[test]
    fn test_confirmation_prompt_includes_method() {
        let cmd = GitHubCommand::MergePr {
            repo: "owner/repo".into(),
            pr_number: 10,
            method: MergeMethod::Merge,
        };
        let prompt = cmd.confirmation_prompt().unwrap();
        assert!(prompt.contains("merge merge"));
    }

    #[test]
    fn test_confirmation_prompt_rebase() {
        let cmd = GitHubCommand::MergePr {
            repo: "owner/repo".into(),
            pr_number: 10,
            method: MergeMethod::Rebase,
        };
        let prompt = cmd.confirmation_prompt().unwrap();
        assert!(prompt.contains("rebase merge"));
    }

    #[test]
    fn test_conflict_file_serialization() {
        let file = ConflictFile {
            filename: "src/main.rs".into(),
            conflict_count: 2,
            blocks: vec![
                ConflictBlock {
                    start_line: 10,
                    head_content: "let x = 1;".into(),
                    branch_content: "let x = 2;".into(),
                },
                ConflictBlock {
                    start_line: 50,
                    head_content: "fn foo() {}".into(),
                    branch_content: "fn bar() {}".into(),
                },
            ],
        };
        let json = serde_json::to_string(&file).unwrap();
        assert!(json.contains("\"filename\":\"src/main.rs\""));
        assert!(json.contains("\"conflict_count\":2"));
        assert!(json.contains("\"start_line\":50"));
    }

    #[test]
    fn test_merge_method_serde() {
        let m = MergeMethod::Squash;
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(json, "\"squash\"");

        let m: MergeMethod = serde_json::from_str("\"rebase\"").unwrap();
        assert_eq!(m, MergeMethod::Rebase);
    }

    #[test]
    fn test_collaborator_permission_serde() {
        let p = CollaboratorPermission::Admin;
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(json, "\"admin\"");

        let p: CollaboratorPermission = serde_json::from_str("\"pull\"").unwrap();
        assert_eq!(p, CollaboratorPermission::Pull);
    }

    #[test]
    fn test_org_role_serde() {
        let r = OrgRole::Admin;
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(json, "\"admin\"");

        let r: OrgRole = serde_json::from_str("\"member\"").unwrap();
        assert_eq!(r, OrgRole::Member);
    }

    #[test]
    fn test_create_pr_asks_first() {
        let cmd = GitHubCommand::CreatePr {
            repo: "owner/repo".into(),
            title: "New feature".into(),
            head: "feature".into(),
            base: "main".into(),
            body: None,
            draft: false,
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().is_some());
    }

    #[test]
    fn test_revert_pr_is_destructive() {
        let cmd = GitHubCommand::RevertPr {
            repo: "owner/repo".into(),
            pr_number: 42,
            title: None,
        };
        assert!(cmd.is_destructive());
        let prompt = cmd.confirmation_prompt().unwrap();
        assert!(prompt.contains("revert"));
        assert!(prompt.contains("PR #42"));
    }

    #[test]
    fn test_update_branch_asks_first() {
        let cmd = GitHubCommand::UpdateBranch {
            repo: "owner/repo".into(),
            pr_number: 1,
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().is_some());
    }

    #[test]
    fn test_list_pr_files_is_not_destructive() {
        let cmd = GitHubCommand::ListPrFiles {
            repo: "owner/repo".into(),
            pr_number: 1,
        };
        assert!(!cmd.is_destructive());
    }

    #[test]
    fn test_comment_pr_asks_first() {
        let cmd = GitHubCommand::CommentPr {
            repo: "owner/repo".into(),
            pr_number: 1,
            body: "Nice work".into(),
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().is_some());
    }

    #[test]
    fn test_create_pr_serialization() {
        let cmd = GitHubCommand::CreatePr {
            repo: "owner/repo".into(),
            title: "Add feature X".into(),
            head: "feature-x".into(),
            base: "main".into(),
            body: Some("This adds X".into()),
            draft: true,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"create_pr\""));
        assert!(json.contains("\"title\":\"Add feature X\""));
        assert!(json.contains("\"head\":\"feature-x\""));
        assert!(json.contains("\"base\":\"main\""));
        assert!(json.contains("\"draft\":true"));

        let de: GitHubCommand = serde_json::from_str(&json).unwrap();
        match de {
            GitHubCommand::CreatePr {
                title, draft, ..
            } => {
                assert_eq!(title, "Add feature X");
                assert!(draft);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_revert_pr_serialization() {
        let cmd = GitHubCommand::RevertPr {
            repo: "owner/repo".into(),
            pr_number: 99,
            title: Some("Custom revert title".into()),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"revert_pr\""));
        assert!(json.contains("\"pr_number\":99"));
        assert!(json.contains("\"title\":\"Custom revert title\""));
    }

    #[test]
    fn test_comment_pr_serialization() {
        let cmd = GitHubCommand::CommentPr {
            repo: "owner/repo".into(),
            pr_number: 5,
            body: "LGTM".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"comment_pr\""));
        assert!(json.contains("\"body\":\"LGTM\""));
    }

    #[test]
    fn test_update_branch_serialization() {
        let cmd = GitHubCommand::UpdateBranch {
            repo: "owner/repo".into(),
            pr_number: 7,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"update_branch\""));
        assert!(json.contains("\"pr_number\":7"));
    }

    #[test]
    fn test_list_pr_files_serialization() {
        let cmd = GitHubCommand::ListPrFiles {
            repo: "owner/repo".into(),
            pr_number: 3,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"list_pr_files\""));
    }

    // ─── Phase 2A-4: Collaborator + Org tests ──────────────────────

    #[test]
    fn test_add_collaborator_is_destructive() {
        let cmd = GitHubCommand::AddCollaborator {
            repo: "owner/repo".into(),
            username: "newuser".into(),
            permission: CollaboratorPermission::Push,
        };
        assert!(cmd.is_destructive());
        let prompt = cmd.confirmation_prompt().unwrap();
        assert!(prompt.contains("newuser"));
        assert!(prompt.contains("push"));
    }

    #[test]
    fn test_remove_collaborator_is_destructive() {
        let cmd = GitHubCommand::RemoveCollaborator {
            repo: "owner/repo".into(),
            username: "olduser".into(),
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().unwrap().contains("remove"));
    }

    #[test]
    fn test_list_collaborators_is_not_destructive() {
        let cmd = GitHubCommand::ListCollaborators {
            repo: "owner/repo".into(),
        };
        assert!(!cmd.is_destructive());
        assert!(cmd.confirmation_prompt().is_none());
    }

    #[test]
    fn test_add_org_member_is_destructive() {
        let cmd = GitHubCommand::AddOrgMember {
            org: "myorg".into(),
            username: "newmember".into(),
            role: OrgRole::Member,
        };
        assert!(cmd.is_destructive());
        let prompt = cmd.confirmation_prompt().unwrap();
        assert!(prompt.contains("newmember"));
        assert!(prompt.contains("myorg"));
        assert!(prompt.contains("member"));
    }

    #[test]
    fn test_remove_org_member_is_destructive() {
        let cmd = GitHubCommand::RemoveOrgMember {
            org: "myorg".into(),
            username: "oldmember".into(),
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().unwrap().contains("remove"));
    }

    #[test]
    fn test_list_org_members_is_not_destructive() {
        let cmd = GitHubCommand::ListOrgMembers { org: "myorg".into() };
        assert!(!cmd.is_destructive());
    }

    #[test]
    fn test_convert_to_outside_collaborator_is_destructive() {
        let cmd = GitHubCommand::ConvertToOutsideCollaborator {
            org: "myorg".into(),
            username: "someone".into(),
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().unwrap().contains("outside collaborator"));
    }

    #[test]
    fn test_list_outside_collaborators_is_not_destructive() {
        let cmd = GitHubCommand::ListOutsideCollaborators { org: "myorg".into() };
        assert!(!cmd.is_destructive());
    }

    #[test]
    fn test_add_collaborator_serialization() {
        let cmd = GitHubCommand::AddCollaborator {
            repo: "owner/repo".into(),
            username: "user1".into(),
            permission: CollaboratorPermission::Admin,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"add_collaborator\""));
        assert!(json.contains("\"username\":\"user1\""));
        assert!(json.contains("\"permission\":\"admin\""));
    }

    #[test]
    fn test_remove_collaborator_serialization() {
        let cmd = GitHubCommand::RemoveCollaborator {
            repo: "owner/repo".into(),
            username: "user1".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"remove_collaborator\""));
    }

    #[test]
    fn test_add_org_member_serialization() {
        let cmd = GitHubCommand::AddOrgMember {
            org: "myorg".into(),
            username: "user1".into(),
            role: OrgRole::Admin,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"add_org_member\""));
        assert!(json.contains("\"org\":\"myorg\""));
        assert!(json.contains("\"role\":\"admin\""));
    }

    #[test]
    fn test_remove_org_member_serialization() {
        let cmd = GitHubCommand::RemoveOrgMember {
            org: "myorg".into(),
            username: "user1".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"remove_org_member\""));
    }

    #[test]
    fn test_convert_to_outside_collaborator_serialization() {
        let cmd = GitHubCommand::ConvertToOutsideCollaborator {
            org: "myorg".into(),
            username: "user1".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"convert_to_outside_collaborator\""));
    }

    // ─── Phase 2A-5: Branch + Release + Workflow tests ─────────────

    #[test]
    fn test_set_branch_protection_is_destructive() {
        let cmd = GitHubCommand::SetBranchProtection {
            repo: "owner/repo".into(),
            branch: "main".into(),
            required_status_checks: vec!["ci".into()],
            require_pr_reviews: true,
            required_review_count: 2,
            enforce_admins: true,
        };
        assert!(cmd.is_destructive());
        let prompt = cmd.confirmation_prompt().unwrap();
        assert!(prompt.contains("main"));
        assert!(prompt.contains("owner/repo"));
    }

    #[test]
    fn test_delete_branch_is_destructive() {
        let cmd = GitHubCommand::DeleteBranch {
            repo: "owner/repo".into(),
            branch: "feature".into(),
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().unwrap().contains("delete"));
    }

    #[test]
    fn test_list_branches_not_destructive() {
        let cmd = GitHubCommand::ListBranches {
            repo: "owner/repo".into(),
        };
        assert!(!cmd.is_destructive());
    }

    #[test]
    fn test_create_release_asks_first() {
        let cmd = GitHubCommand::CreateRelease {
            repo: "owner/repo".into(),
            tag: "v1.0".into(),
            name: "Release 1.0".into(),
            body: None,
            draft: false,
            prerelease: false,
            target_commitish: None,
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().is_some());
    }

    #[test]
    fn test_delete_release_is_destructive() {
        let cmd = GitHubCommand::DeleteRelease {
            repo: "owner/repo".into(),
            release_id: 123,
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().unwrap().contains("123"));
    }

    #[test]
    fn test_list_workflows_not_destructive() {
        let cmd = GitHubCommand::ListWorkflows {
            repo: "owner/repo".into(),
        };
        assert!(!cmd.is_destructive());
    }

    #[test]
    fn test_list_workflow_runs_not_destructive() {
        let cmd = GitHubCommand::ListWorkflowRuns {
            repo: "owner/repo".into(),
            workflow_file: Some("ci.yml".into()),
        };
        assert!(!cmd.is_destructive());
    }

    #[test]
    fn test_rerun_workflow_asks_first() {
        let cmd = GitHubCommand::RerunWorkflow {
            repo: "owner/repo".into(),
            run_id: 999,
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().is_some());
    }

    #[test]
    fn test_cancel_workflow_is_destructive() {
        let cmd = GitHubCommand::CancelWorkflow {
            repo: "owner/repo".into(),
            run_id: 999,
        };
        assert!(cmd.is_destructive());
        assert!(cmd.confirmation_prompt().unwrap().contains("cancel"));
    }

    #[test]
    fn test_set_branch_protection_serialization() {
        let cmd = GitHubCommand::SetBranchProtection {
            repo: "owner/repo".into(),
            branch: "main".into(),
            required_status_checks: vec!["ci".into(), "lint".into()],
            require_pr_reviews: true,
            required_review_count: 1,
            enforce_admins: false,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"set_branch_protection\""));
        assert!(json.contains("\"branch\":\"main\""));
        assert!(json.contains("\"require_pr_reviews\":true"));
    }

    #[test]
    fn test_delete_branch_serialization() {
        let cmd = GitHubCommand::DeleteBranch {
            repo: "owner/repo".into(),
            branch: "old".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"delete_branch\""));
    }

    #[test]
    fn test_create_release_serialization() {
        let cmd = GitHubCommand::CreateRelease {
            repo: "owner/repo".into(),
            tag: "v2.0".into(),
            name: "Release 2.0".into(),
            body: Some("Changes".into()),
            draft: true,
            prerelease: false,
            target_commitish: Some("main".into()),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"create_release\""));
        assert!(json.contains("\"tag\":\"v2.0\""));
        assert!(json.contains("\"draft\":true"));
    }

    #[test]
    fn test_cancel_workflow_serialization() {
        let cmd = GitHubCommand::CancelWorkflow {
            repo: "owner/repo".into(),
            run_id: 42,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"command\":\"cancel_workflow\""));
        assert!(json.contains("\"run_id\":42"));
    }
}

/// A destructive command spoken with a bare repo name ("merge PR 5 in zinc") is resolved to owner/repo BEFORE the
/// confirmation prompt is built, so the user always hears the full name that will really be acted on, even when the
/// name was matched loosely (prefix or edit distance). Audit 2026-11-24.
#[cfg(test)]
mod confirmation_names_the_resolved_repo_tests {
    use super::*;

    #[test]
    fn the_prompt_reads_back_the_full_owner_and_repo_after_a_loose_match() {
        for bare in ["zinc", "zyn", "zync"] {
            let spoken = GitHubCommand::MergePr { repo: bare.into(), pr_number: 5, method: MergeMethod::Squash };
            let resolved = with_resolved_repo(&spoken, "Engine-NEXUS/zync".to_string());
            let prompt = resolved.confirmation_prompt().expect("merge is destructive and has a prompt");
            assert!(prompt.contains("Engine-NEXUS/zync"), "{bare}: the prompt names what will be merged: {prompt}");
            assert!(!prompt.contains(&format!(" in {bare}?")) || bare == "zync", "{bare}: not the loosely heard word");
        }
        for cmd in [
            GitHubCommand::ClosePr { repo: "zinc".into(), pr_number: 2 },
            GitHubCommand::RevertPr { repo: "zinc".into(), pr_number: 2, title: None },
        ] {
            let p = with_resolved_repo(&cmd, "Engine-NEXUS/zync".to_string()).confirmation_prompt().unwrap();
            assert!(p.contains("Engine-NEXUS/zync"), "{p}");
        }
    }

    #[test]
    fn execute_command_resolves_before_it_builds_the_prompt() {
        let src = include_str!("github_cmd.rs");
        let body = src.split("pub async fn execute_command(").nth(1).unwrap().split("// ─── Tests").next().unwrap();
        let resolve = body.find("resolve_name(bare_repo)").expect("resolves bare names");
        let prompt = body.find("confirmation_prompt()").expect("builds the prompt");
        assert!(resolve < prompt, "resolution comes first");
    }
}
