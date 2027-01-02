//! Every GitHub command against a server on this machine: what it sends and what it says back, line by line, compared
//! with `tests/fixtures/github-commands.txt` (docs/changes/326). After a wanted change, run the test with
//! `NEXUS_WRITE_FIXTURES=1` and read the difference.

use super::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/github-commands.txt");

fn user(login: &str) -> Value {
    let u = "https://example.com/u";
    json!({ "login": login, "id": 1, "node_id": "n", "avatar_url": u, "gravatar_id": "", "url": u, "html_url": u,
        "followers_url": u, "following_url": u, "gists_url": u, "starred_url": u, "subscriptions_url": u,
        "organizations_url": u, "repos_url": u, "events_url": u, "received_events_url": u, "type": "User",
        "site_admin": false, "permissions": { "push": true, "pull": true } })
}

fn pull(title: &str, merged: bool) -> Value {
    json!({ "url": "https://example.com/p", "id": 9, "number": 7, "title": title, "state": "open", "body": "What it does.",
        "user": user("ann"), "head": { "ref": "fix", "sha": "a1" }, "base": { "ref": "main", "sha": "b2" },
        "mergeable": true, "mergeable_state": "clean", "merge_commit_sha": if merged { json!("c3") } else { Value::Null },
        "additions": 3, "deletions": 1, "changed_files": 2, "created_at": "2026-12-01T10:00:00Z",
        "html_url": "https://example.com/pull/7" })
}

/// The reply of a GitHub that works. `full`: there is something to list.
fn reply(method: &str, path: &str, full: bool) -> (u16, String) {
    let list = |items: Value| if full { items } else { json!([]) };
    let value = match (method, path.trim_start_matches("/repos/o/r")) {
        // GitHub answers these without a body
        ("DELETE", _) => return (204, String::new()),
        ("PUT", p) if p.contains("outside_collaborators") => return (204, String::new()),
        ("PUT", p) if p.contains("memberships") => json!({ "state": if full { "pending" } else { "active" } }),
        ("GET", "/pulls/7") => pull("Fix the door", full),
        ("GET", "/pulls/7/files") => list(json!([
            { "filename": "a.rs", "status": "added", "additions": 3, "deletions": 0 }, { "filename": "b.rs" }])),
        ("GET", p) if p.starts_with("/pulls") => {
            let mut one = pull("Fix the door", true);
            one["state"] = json!(if p.contains("state=closed") { "closed" } else { "open" });
            list(json!([one]))
        }
        ("GET", "/collaborators") => list(json!([user("ann"), { "login": "bob", "permissions": { "admin": true } }, {}])),
        ("GET", "/branches") => list(json!([{ "name": "main", "protected": true }, { "name": "fix" }])),
        ("GET", "/releases") => list(json!([{ "name": "One", "tag_name": "v1", "prerelease": true }, { "tag_name": "v0", "draft": true }])),
        ("GET", "/actions/workflows") => json!({ "workflows": list(json!([{ "name": "CI", "path": "ci.yml", "state": "active" }])) }),
        ("GET", p) if p.ends_with("/runs") => json!({ "workflow_runs": list(json!([
            { "id": 5, "status": "completed", "conclusion": "success", "head_branch": "main", "display_title": "Fix" }, { "id": 6 }])) }),
        ("GET", p) if p.starts_with("/orgs") => list(json!([user("ann"), {}])),
        ("POST", "/pulls") => pull("New door", false),
        ("POST", "/pulls/7/revert") => json!({ "number": 8, "html_url": "https://example.com/pull/8" }),
        ("POST", "/releases") if full => json!({ "html_url": "https://example.com/r" }),
        _ => json!({}),
    };
    (200, value.to_string())
}

/// A GitHub on this machine. Returns its address and the list of what it was asked.
async fn github(world: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut raw = Vec::new();
            let mut part = [0u8; 4096];
            let (head, body) = loop {
                let n = stream.read(&mut part).await.unwrap_or(0);
                raw.extend_from_slice(&part[..n]);
                let text = String::from_utf8_lossy(&raw).to_string();
                let Some((head, body)) = text.split_once("\r\n\r\n") else {
                    if n == 0 { break (text, String::new()) } else { continue }
                };
                let length = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length: ")?.parse::<usize>().ok());
                if n == 0 || body.len() >= length.unwrap_or(0) {
                    break (head.to_string(), body.to_string());
                }
            };
            let mut first = head.split_whitespace();
            let (method, path) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("").to_string());
            log.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{method} {path} {body}").trim_end().to_string());
            let (status, text) = match world {
                "not found" => (404, json!({ "message": "Not Found" }).to_string()),
                "no access" => (401, json!({ "message": "Bad credentials" }).to_string()),
                "conflict" if path.ends_with("/merge") => (405, json!({ "message": "Not mergeable" }).to_string()),
                "conflict" if path.ends_with("/files") => {
                    (200, json!([{ "filename": "a.rs", "patch": "+<<<<<<< HEAD\n+old\n+=======\n+new\n+>>>>>>> fix" }]).to_string())
                }
                _ => reply(&method, &path, world != "nothing there"),
            };
            let head = format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", text.len());
            let _ = stream.write_all(format!("{head}{text}").as_bytes()).await;
        }
    });
    (address, asked)
}

/// One of each, with the fields a real one would have. `FindPr` asks the saved project list, so it is not here.
fn commands() -> Vec<GitHubCommand> {
    let all = json!([
        { "command": "merge_pr", "repo": "o/r", "pr_number": 7 },
        { "command": "merge_pr", "repo": "o/r", "pr_number": 7, "method": "rebase" },
        { "command": "approve_pr", "repo": "o/r", "pr_number": 7 },
        { "command": "close_pr", "repo": "o/r", "pr_number": 7 },
        { "command": "list_prs", "repo": "o/r", "state": "open" },
        { "command": "list_prs", "repo": "o/r", "state": "closed" },
        { "command": "get_pr", "repo": "o/r", "pr_number": 7 },
        { "command": "create_pr", "repo": "o/r", "title": "New door", "head": "fix", "base": "main", "draft": true },
        { "command": "create_pr", "repo": "o/r", "title": "New door", "head": "fix", "base": "main", "body": "Why" },
        { "command": "update_branch", "repo": "o/r", "pr_number": 7 },
        { "command": "revert_pr", "repo": "o/r", "pr_number": 7 },
        { "command": "revert_pr", "repo": "o/r", "pr_number": 7, "title": "Undo the door" },
        { "command": "list_pr_files", "repo": "o/r", "pr_number": 7 },
        { "command": "comment_pr", "repo": "o/r", "pr_number": 7, "body": "Nice" },
        { "command": "add_collaborator", "repo": "o/r", "username": "bob" },
        { "command": "add_collaborator", "repo": "o/r", "username": "bob", "permission": "maintain" },
        { "command": "remove_collaborator", "repo": "o/r", "username": "bob" },
        { "command": "list_collaborators", "repo": "o/r" },
        { "command": "add_org_member", "org": "acme", "username": "bob" },
        { "command": "add_org_member", "org": "acme", "username": "bob", "role": "admin" },
        { "command": "remove_org_member", "org": "acme", "username": "bob" },
        { "command": "list_org_members", "org": "acme" },
        { "command": "convert_to_outside_collaborator", "org": "acme", "username": "bob" },
        { "command": "list_outside_collaborators", "org": "acme" },
        { "command": "set_branch_protection", "repo": "o/r", "branch": "main" },
        { "command": "set_branch_protection", "repo": "o/r", "branch": "main", "required_status_checks": ["ci", "lint"],
          "require_pr_reviews": true, "required_review_count": 2, "enforce_admins": true },
        { "command": "delete_branch", "repo": "o/r", "branch": "fix" },
        { "command": "list_branches", "repo": "o/r" },
        { "command": "create_release", "repo": "o/r", "tag": "v1", "name": "One" },
        { "command": "create_release", "repo": "o/r", "tag": "v1", "name": "One", "body": "Notes", "draft": true,
          "prerelease": true, "target_commitish": "main" },
        { "command": "list_releases", "repo": "o/r" },
        { "command": "delete_release", "repo": "o/r", "release_id": 4 },
        { "command": "list_workflows", "repo": "o/r" },
        { "command": "list_workflow_runs", "repo": "o/r" },
        { "command": "list_workflow_runs", "repo": "o/r", "workflow_file": "ci.yml" },
        { "command": "rerun_workflow", "repo": "o/r", "run_id": 5 },
        { "command": "cancel_workflow", "repo": "o/r", "run_id": 5 },
    ]);
    serde_json::from_value(all).unwrap()
}

#[tokio::test]
async fn every_command_sends_and_says_what_it_did_before() {
    let mut out = String::new();
    for world in ["full", "nothing there", "not found", "no access", "conflict"] {
        let (address, asked) = github(world).await;
        let client = octocrab::Octocrab::builder().personal_token("t".to_string()).base_uri(address).unwrap().build().unwrap();
        for command in commands() {
            if world == "conflict" && !matches!(command, GitHubCommand::MergePr { .. }) {
                continue;
            }
            let result = command.execute(&client).await;
            out += &format!("[{world}] {}\n", serde_json::to_string(&command).unwrap());
            for line in asked.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
                out += &format!("  > {line}\n");
            }
            out += &format!("  < {}\n", serde_json::to_string(&result).unwrap());
        }
    }
    if std::env::var_os("NEXUS_WRITE_FIXTURES").is_some() {
        std::fs::write(FIXTURE, &out).unwrap();
    }
    let saved = std::fs::read_to_string(FIXTURE).unwrap().replace("\r\n", "\n");
    for (now, before) in out.lines().zip(saved.lines()) {
        assert_eq!(now, before);
    }
    assert_eq!(out.lines().count(), saved.lines().count());
}
