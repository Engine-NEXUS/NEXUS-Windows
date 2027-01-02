//! NEXUS — GitHub Repo Index and Owner-less Resolution (Feature 161)
//!
//! Provides fast in-memory resolution of bare repository names to full
//! `owner/repo` identifiers. Normalises sound aliases (zinc -> zync),
//! matches by prefix and edit distance, resolves ambiguity across owners,
//! and maintains a cached index of user and organization repositories.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Cached repository entry.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RepoEntry {
    pub full_name: String,
    pub owner: String,
    pub name: String,
    pub owner_type: String,
    pub open_issues: u32,
}

/// Result of resolving a repository name or query.
#[derive(Clone, Debug, PartialEq)]
pub enum Resolution {
    One(RepoEntry),
    Many(Vec<RepoEntry>),
    None,
}

/// Cache TTL: 10 minutes.
const CACHE_TTL: Duration = Duration::from_secs(600);

/// The owner's projects, and when GitHub was last asked (`None`: read from the disk, so GitHub still has to be asked).
static CACHE: Mutex<Option<(Option<Instant>, Vec<RepoEntry>)>> = Mutex::new(None);

/// The list as it was last read from GitHub, so the names are known right after a start.
const SAVED: &str = "github_projects.json";

use crate::repo_names::clean as clean_token;

/// Pure resolution of a SPOKEN name against an explicit slice of repository entries.
pub fn resolve_in(entries: &[RepoEntry], query: &str) -> Resolution {
    resolve(entries, query, crate::repo_names::matches_heard)
}

fn resolve(entries: &[RepoEntry], query: &str, matches: fn(&[&str], &str) -> Vec<usize>) -> Resolution {
    let trimmed = query.trim();
    if trimmed.is_empty() || entries.is_empty() {
        return Resolution::None;
    }

    let canon = crate::intent_parser::canonical_repo_name(trimmed);

    // If the query contains '/', match full_name exactly (case-insensitive) -> One/None.
    if trimmed.contains('/') || canon.contains('/') {
        let matches: Vec<RepoEntry> = entries
            .iter()
            .filter(|e| {
                e.full_name.eq_ignore_ascii_case(&canon)
                    || e.full_name.eq_ignore_ascii_case(trimmed)
            })
            .cloned()
            .collect();

        if matches.is_empty() {
            return Resolution::None;
        }
        return rank_and_resolve(matches);
    }

    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    // a name of the owner's that speech-to-text is known to write as another word: only when that project really is theirs
    let mut found = matches(&names, trimmed);
    if !found.iter().any(|&i| clean_token(names[i]) == clean_token(trimmed)) && canon != trimmed {
        let heard = matches(&names, &canon);
        if heard.iter().any(|&i| clean_token(names[i]) == clean_token(&canon)) {
            found = heard;
        }
    }
    rank_and_resolve(found.into_iter().map(|i| entries[i].clone()).collect())
}

/// Is `owner/repo` (read off a page, a window title or an email) really one of the user's repositories?
#[derive(Clone, Debug, PartialEq)]
pub enum Identity {
    /// Exactly this owner/repo is in the user's GitHub.
    Verified(RepoEntry),
    /// Not as written, but one repository of the user's is clearly what was meant (a misspelled owner or name).
    Corrected(RepoEntry),
    /// Several of the user's repositories fit; the user has to say which.
    Ambiguous(Vec<RepoEntry>),
    /// Nothing in the user's GitHub looks like it.
    NotFound,
    /// There is no repository list to check against (no token, no cache): the name cannot be vouched for.
    Unverifiable,
}

fn owner_close(a: &str, b: &str) -> bool {
    let (a, b) = (clean_token(a), clean_token(b));
    !a.is_empty() && (a == b || (a.len() >= 4 && crate::intent_parser::levenshtein(&a, &b) <= 2))
}

/// Pure: check a name taken from the screen against the user's repositories.
pub fn verify_repo_identity(entries: &[RepoEntry], owner: &str, repo: &str) -> Identity {
    if entries.is_empty() {
        return Identity::Unverifiable;
    }
    let (owner, repo) = (owner.trim(), repo.trim());
    if let Some(e) = entries.iter().find(|e| e.owner.eq_ignore_ascii_case(owner) && e.name.eq_ignore_ascii_case(repo)) {
        return Identity::Verified(e.clone());
    }
    // read off a picture, "I" is often "1" and "O" is "0" (in speech a number is a number, so only here)
    let letters = |name: &str| resolve(entries, name, crate::repo_names::matches);
    let read = match letters(repo) {
        Resolution::None => letters(&repo.replace('1', "i").replace('0', "o")),
        found => found,
    };
    match read {
        Resolution::One(e) => Identity::Corrected(e),
        Resolution::Many(v) => {
            // the owner written on screen settles which of several same-named repositories was meant
            let by_owner: Vec<RepoEntry> = v.iter().filter(|e| owner_close(&e.owner, owner)).cloned().collect();
            match by_owner.as_slice() {
                [one] => Identity::Corrected(one.clone()),
                [] => Identity::Ambiguous(v),
                _ => Identity::Ambiguous(by_owner),
            }
        }
        Resolution::None => Identity::NotFound,
    }
}

/// The spoken sentence for an identity that is not a plain match; `None` when the repo can simply be used.
pub fn identity_notice(written: &str, id: &Identity) -> Option<String> {
    match id {
        Identity::Verified(_) => None,
        Identity::Corrected(e) => Some(format!("The screen says {written}; your GitHub has {}, so I'm using that, sir.", e.full_name)),
        Identity::Ambiguous(v) => {
            let owners: Vec<&str> = v.iter().take(3).map(|e| e.owner.as_str()).collect();
            Some(format!("I found {written} under {}, sir. Which one?", owners.join(" and ")))
        }
        Identity::NotFound => Some(format!("I see {written} on the screen, sir, but it isn't in your GitHub, so I won't guess about it.")),
        Identity::Unverifiable => {
            Some(format!("I see {written} on the screen, sir, but I can't check it against your GitHub right now, so I won't guess about it."))
        }
    }
}

/// The user's repositories for a check: the live list, else the cached one. Empty = cannot verify.
pub async fn entries_for_check() -> Vec<RepoEntry> {
    let live = entries().await;
    if !live.is_empty() {
        return live;
    }
    // `entries` already reads the disk cache through `peek`; asking again keeps the intent explicit and cheap.
    match peek("") {
        Some(_) => entries().await,
        None => Vec::new(),
    }
}

/// Deduplicate matches by `full_name`, rank them, and return `One` or `Many`.
fn rank_and_resolve(matches: Vec<RepoEntry>) -> Resolution {
    let mut deduped: Vec<RepoEntry> = Vec::new();
    for e in matches {
        if !deduped
            .iter()
            .any(|d| d.full_name.eq_ignore_ascii_case(&e.full_name))
        {
            deduped.push(e);
        }
    }

    if deduped.is_empty() {
        return Resolution::None;
    }
    if deduped.len() == 1 {
        return Resolution::One(deduped.remove(0));
    }

    // Sort: repos the user owns come first, then by open_issues descending.
    deduped.sort_by(|a, b| {
        let a_is_user = a.owner_type.eq_ignore_ascii_case("user")
            || a.owner_type.eq_ignore_ascii_case("owner");
        let b_is_user = b.owner_type.eq_ignore_ascii_case("user")
            || b.owner_type.eq_ignore_ascii_case("owner");
        match (a_is_user, b_is_user) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => b
                .open_issues
                .cmp(&a.open_issues)
                .then_with(|| a.full_name.cmp(&b.full_name)),
        }
    });

    Resolution::Many(deduped)
}

/// Synchronous peek into the list: memory first, then the disk.
pub fn peek(query: &str) -> Option<Resolution> {
    load_saved();
    CACHE.lock().ok()?.as_ref().map(|(_, entries)| resolve_in(entries, query))
}

/// The names of the owner's projects, as far as they are loaded.
pub fn cached_names() -> Vec<String> {
    load_saved();
    let Ok(guard) = CACHE.lock() else { return Vec::new() };
    let mut names: Vec<String> = guard.iter().flat_map(|(_, entries)| entries.iter().map(|e| e.name.clone())).collect();
    names.sort();
    names.dedup();
    names
}

/// Nothing in memory yet: take the list from the disk, or the shorter one the GitHub page keeps.
fn load_saved() {
    let Ok(mut guard) = CACHE.lock() else { return };
    // the tests never see the owner's own list
    if guard.is_some() || cfg!(test) {
        return;
    }
    let Some(dir) = crate::app_dirs::nexus_data_dir() else { return };
    let read = |file: &str| std::fs::read_to_string(dir.join(file)).ok();
    let entries: Vec<RepoEntry> = read(SAVED).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| {
        let page = read("github_dashboard_cache.json").and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default();
        page["repos"].as_array().map(|repos| repos.iter().filter_map(|r| entry(r, "owner_login", "owner_type")).collect()).unwrap_or_default()
    });
    if !entries.is_empty() {
        *guard = Some((None, entries));
    }
}

/// Only these projects exist from now on; the list on the disk is not read (`load_saved` keeps what is in memory).
pub(crate) fn use_made_up(names: &[&str]) {
    let made_up = |name: &&str| RepoEntry { full_name: format!("x/{name}"), owner: "x".into(), name: name.to_string(), owner_type: "User".into(), open_issues: 0 };
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some((Some(Instant::now()), names.iter().map(made_up).collect()));
    }
}

/// GitHub was disconnected: its project names go too.
pub fn forget() {
    if let Ok(mut guard) = CACHE.lock() {
        *guard = None;
    }
    if let Some(dir) = crate::app_dirs::nexus_data_dir().filter(|_| !cfg!(test)) {
        let _ = std::fs::remove_file(dir.join(SAVED));
    }
}

/// One project out of GitHub's answer; `owner` and `kind` are JSON pointers or plain keys.
fn entry(r: &serde_json::Value, owner: &str, kind: &str) -> Option<RepoEntry> {
    let text = |k: &str| if k.starts_with('/') { r.pointer(k) } else { r.get(k) }.and_then(|v| v.as_str()).unwrap_or("").to_string();
    let e = RepoEntry {
        full_name: text("full_name"),
        owner: text(owner),
        name: text("name"),
        owner_type: Some(text(kind)).filter(|k| !k.is_empty()).unwrap_or_else(|| "User".into()),
        open_issues: r["open_issues_count"].as_u64().unwrap_or(0) as u32,
    };
    (!e.full_name.is_empty() && !e.name.is_empty()).then_some(e)
}

/// How many pages GitHub's `Link` header says there are.
fn last_page(link: Option<&str>) -> usize {
    link.and_then(|l| l.split(',').find(|part| part.contains("rel=\"last\"")))
        .and_then(|part| part.split(['?', '&', '>']).find_map(|q| q.strip_prefix("page=")))
        .and_then(|n| n.parse().ok())
        .unwrap_or(1)
}

/// Every page of a GitHub list, however many there are, five at a time. An error on any page is an error: half a list would
/// hide projects without a word.
async fn all_pages(client: &reqwest::Client, token: &str, url: &str) -> Result<Vec<serde_json::Value>, String> {
    let page = |n: usize| {
        let request = client
            .get(format!("{url}{}per_page=100&page={n}", if url.contains('?') { '&' } else { '?' }))
            .header("User-Agent", "nexus-assistant")
            .header("Accept", "application/vnd.github+json")
            .bearer_auth(token);
        async move {
            let resp = request.send().await.map_err(|e| e.without_url().to_string())?;
            if !resp.status().is_success() {
                return Err(format!("GitHub answered {} on page {n}", resp.status()));
            }
            let last = last_page(resp.headers().get("link").and_then(|l| l.to_str().ok()));
            Ok::<_, String>((last, resp.json::<Vec<serde_json::Value>>().await.map_err(|e| e.without_url().to_string())?))
        }
    };
    let (last, mut all) = page(1).await?;
    for from in (2..=last).step_by(5) {
        for got in futures_util::future::join_all((from..=last.min(from + 4)).map(page)).await {
            all.extend(got?.1);
        }
    }
    Ok(all)
}

/// Read all of the owner's projects from GitHub: their own, shared ones, and those of their organisations.
async fn refresh_cache() -> Result<Vec<RepoEntry>, String> {
    let token = crate::github_data::resolve_token(None, None).await?;
    let client = reqwest::Client::builder().timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?;
    read_projects(&client, &token, "https://api.github.com").await
}

async fn read_projects(client: &reqwest::Client, token: &str, api: &str) -> Result<Vec<RepoEntry>, String> {
    let mine = format!("{api}/user/repos?affiliation=owner,collaborator,organization_member");
    let mut found = all_pages(client, token, &mine).await?;
    // an organisation may refuse this token: the rest of the list is still right
    let orgs = all_pages(client, token, &format!("{api}/user/orgs")).await.unwrap_or_default();
    for some in orgs.chunks(5) {
        let lists = some.iter().filter_map(|o| o["login"].as_str()).map(|org| async move {
            all_pages(client, token, &format!("{api}/orgs/{org}/repos")).await.unwrap_or_else(|e| {
                println!("[GITHUB-INDEX] one organisation could not be read: {e}");
                Vec::new()
            })
        });
        found.extend(futures_util::future::join_all(lists).await.into_iter().flatten());
    }
    let mut seen = std::collections::HashSet::new();
    Ok(found.iter().filter_map(|r| entry(r, "/owner/login", "/owner/type")).filter(|e| seen.insert(e.full_name.to_lowercase())).collect())
}

fn is_stale() -> bool {
    CACHE.lock().ok().and_then(|g| g.as_ref().and_then(|(asked, _)| *asked)).is_none_or(|t| t.elapsed() > CACHE_TTL)
}

/// Ask GitHub again when the list is old. When that fails, the list there is stays.
pub async fn refresh_cache_if_stale() {
    static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    if !is_stale() {
        return;
    }
    let _turn = ONE_AT_A_TIME.lock().await;
    if !is_stale() {
        return;
    }
    match refresh_cache().await {
        Ok(fresh) if !fresh.is_empty() => {
            println!("[GITHUB-INDEX] {} projects read", fresh.len());
            if let (Some(dir), Ok(text)) = (crate::app_dirs::nexus_data_dir(), serde_json::to_string(&fresh)) {
                let _ = std::fs::write(dir.join(SAVED), text);
            }
            if let Ok(mut guard) = CACHE.lock() {
                *guard = Some((Some(Instant::now()), fresh));
            }
            tokio::task::spawn_blocking(crate::repo_names::get_ready);
        }
        Ok(_) => {}
        Err(e) => println!("[GITHUB-INDEX] the project list could not be read: {e}"),
    }
}

/// Find a project by name. One that is in the list is used at once; GitHub is then asked for news in the background.
pub async fn resolve_name(query: &str) -> Resolution {
    if let Some(Resolution::One(e)) = peek(query) {
        if clean_token(&e.name) == clean_token(query) {
            tauri::async_runtime::spawn(refresh_cache_if_stale());
            return Resolution::One(e);
        }
    }
    refresh_cache_if_stale().await;
    peek(query).unwrap_or(Resolution::None)
}

/// Return all cached repository entries, refreshing the cache if stale.
pub async fn entries() -> Vec<RepoEntry> {
    refresh_cache_if_stale().await;
    load_saved();
    CACHE.lock().ok().and_then(|g| g.as_ref().map(|(_, entries)| entries.clone())).unwrap_or_default()
}

/// "I found zync under asha and acme, sir. Which one?" / "7 projects fit aws, sir: aws-cdk, aws-cli, aws-sam and 4 more.
/// Which one?" `choices` are full names; the answer is read by `repo_names::pick`.
pub fn which_one(said: &str, choices: &[String]) -> String {
    let parts: Vec<(&str, &str)> = choices.iter().map(|c| c.split_once('/').unwrap_or(("", c.as_str()))).collect();
    let same_name = parts.iter().all(|(_, n)| n.eq_ignore_ascii_case(parts[0].1));
    let mut shown: Vec<String> = parts
        .iter()
        .map(|(owner, name)| match parts.iter().filter(|(_, n)| n.eq_ignore_ascii_case(name)).count() {
            _ if same_name => owner.to_string(),
            1 => name.to_string(),
            _ => format!("{name} of {owner}"),
        })
        .collect();
    if shown.len() > 4 {
        let more = shown.len() - 3;
        shown.truncate(3);
        shown.push(format!("{more} more"));
    }
    let last = shown.pop().unwrap_or_default();
    let list = if shown.is_empty() { last } else { format!("{} and {last}", shown.join(", ")) };
    if same_name {
        format!("I found {} under {list}, sir. Which one?", parts[0].1)
    } else {
        format!("{} projects fit {said}, sir: {list}. Which one?", choices.len())
    }
}

/// Seed the in-memory cache for unit tests.
#[cfg(test)]
pub fn seed_cache_for_test(entries: Vec<RepoEntry>) {
    if let Ok(mut guard) = CACHE.lock() {
        if let Some((_, ref mut existing)) = *guard {
            existing.extend(entries);
        } else {
            *guard = Some((Some(Instant::now()), entries));
        }
    }
}

/// Clear the in-memory cache for unit tests.
#[cfg(test)]
pub fn clear_cache_for_test() {
    if let Ok(mut guard) = CACHE.lock() {
        *guard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small GitHub: `mine` own projects, one organisation with `org`, and an error on page `bad` of the own ones.
    async fn fake_github(mine: usize, org: usize, bad: usize) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let base = address.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let base = base.clone();
                tokio::spawn(async move {
                    let mut buffer = vec![0u8; 4096];
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    let path = String::from_utf8_lossy(&buffer[..n]).split_whitespace().nth(1).unwrap_or("").to_string();
                    let page: usize = path.rsplit("&page=").next().unwrap().parse().unwrap_or(1);
                    let (owner, total) = if path.starts_with("/orgs/acme") { ("acme", org) } else { ("me", mine) };
                    let body = if path.starts_with("/user/orgs") {
                        "[{\"login\":\"acme\"}]".to_string()
                    } else {
                        let of = |i: usize| serde_json::json!({ "name": format!("p{i}"), "full_name": format!("{owner}/p{i}"), "owner": { "login": owner, "type": "User" }, "open_issues_count": 1 });
                        serde_json::to_string(&((page - 1) * 100..total.min(page * 100)).map(of).collect::<Vec<_>>()).unwrap()
                    };
                    let last = if path.starts_with("/user/orgs") { 1 } else { total.div_ceil(100) };
                    let link = format!("Link: <{base}/x?per_page=100&page=2>; rel=\"next\", <{base}/x?per_page=100&page={last}>; rel=\"last\"\r\n");
                    let status = if owner == "me" && page == bad { "502 Bad Gateway" } else { "200 OK" };
                    let head = format!("HTTP/1.1 {status}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n", if last > 1 { link.as_str() } else { "" }, body.len());
                    let _ = socket.write_all(format!("{head}{body}").as_bytes()).await;
                });
            }
        });
        address
    }

    #[tokio::test]
    async fn every_project_is_read_however_many_there_are() {
        let client = reqwest::Client::new();
        for (mine, org) in [(3, 0), (300, 0), (301, 250), (1250, 777)] {
            let got = read_projects(&client, "t", &fake_github(mine, org, 0).await).await.unwrap();
            assert_eq!(got.len(), mine + org, "{mine} own and {org} of an organisation");
        }
        // half a list is no list: the one from before stays
        assert!(read_projects(&client, "t", &fake_github(300, 0, 2).await).await.is_err());
    }

    fn sample_entries() -> Vec<RepoEntry> {
        vec![
            RepoEntry {
                full_name: "asha/zync".into(),
                owner: "asha".into(),
                name: "zync".into(),
                owner_type: "User".into(),
                open_issues: 3,
            },
            RepoEntry {
                full_name: "acme/zync".into(),
                owner: "acme".into(),
                name: "zync".into(),
                owner_type: "Organization".into(),
                open_issues: 12,
            },
            RepoEntry {
                full_name: "asha/ultron".into(),
                owner: "asha".into(),
                name: "ultron".into(),
                owner_type: "User".into(),
                open_issues: 5,
            },
            RepoEntry {
                full_name: "asha/ledger-ai".into(),
                owner: "asha".into(),
                name: "ledger-ai".into(),
                owner_type: "User".into(),
                open_issues: 1,
            },
            RepoEntry {
                full_name: "asha/servx".into(),
                owner: "asha".into(),
                name: "servx".into(),
                owner_type: "User".into(),
                open_issues: 0,
            },
        ]
    }

    /// "NexusWin_v2.app" as it is said: nexus win v 2 app.
    fn spoken(name: &str) -> Vec<String> {
        let mut words: Vec<String> = vec![String::new()];
        let chars: Vec<char> = name.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            let before = i.checked_sub(1).map(|j| chars[j]);
            let breaks = before.is_some_and(|p| {
                (p.is_lowercase() && c.is_uppercase())
                    || (p.is_alphabetic() && c.is_ascii_digit())
                    || (p.is_ascii_digit() && c.is_alphabetic())
                    || (p.is_uppercase() && c.is_uppercase() && chars.get(i + 1).is_some_and(|n| n.is_lowercase()))
            });
            if !c.is_alphanumeric() || breaks {
                words.push(String::new());
            }
            if c.is_alphanumeric() {
                words.last_mut().unwrap().push(c.to_ascii_lowercase());
            }
        }
        words.retain(|w| !w.is_empty());
        words
    }

    /// One wrong letter in the longest word, as speech-to-text makes them.
    fn slip(words: &[String]) -> Option<String> {
        let (at, word) = words.iter().enumerate().max_by_key(|(_, w)| w.len()).filter(|(_, w)| w.len() >= 5)?;
        let swap = |c: char| Some(match c { 'a' => 'e', 'e' => 'i', 'i' => 'e', 'o' => 'u', 'u' => 'o', 'k' => 'c', 'c' => 'k', 's' => 'z', 'z' => 's', 'v' => 'w', 'w' => 'v', _ => return None });
        let mid = word.len() / 2;
        let i = (mid..word.len()).chain((1..mid).rev()).find(|&i| swap(word.as_bytes()[i] as char).is_some())?;
        let heard = format!("{}{}{}", &word[..i], swap(word.as_bytes()[i] as char).unwrap(), &word[i + 1..]);
        Some(words.iter().enumerate().map(|(j, w)| if j == at { heard.clone() } else { w.clone() }).collect::<Vec<_>>().join(" "))
    }

    /// Speaks the sentences of `SAY_FILE` (number TAB voice TAB sentence) into `SAY_DIR`, for a hearing test.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "a measurement; needs SAY_FILE and the network"]
    async fn speak_sentences() {
        let (file, dir) = (std::env::var("SAY_FILE").unwrap(), std::env::var("SAY_DIR").unwrap());
        let gate = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
        let mut all = tokio::task::JoinSet::new();
        for line in std::fs::read_to_string(file).unwrap().lines() {
            let mut cells = line.split('\t').map(str::to_string);
            let (n, voice, said) = (cells.next().unwrap(), cells.next().unwrap(), cells.next().unwrap());
            let (gate, out) = (gate.clone(), std::path::Path::new(&dir).join(format!("{n}.mp3")));
            all.spawn(async move {
                let _one = gate.acquire_owned().await;
                for _ in 0..3 {
                    if let Ok(mp3) = crate::tts_edge::synthesize_to_mp3(&said, &voice).await {
                        std::fs::write(&out, mp3).unwrap();
                        return;
                    }
                }
                println!("not spoken: {said}");
            });
        }
        while all.join_next().await.is_some() {}
    }

    /// What became of the heard sentences: `HEARD_FILE` (group TAB owner/name TAB heard), `OWNED_FILE` (group TAB owner/name).
    #[test]
    #[ignore = "a measurement; needs HEARD_FILE and OWNED_FILE"]
    fn heard_names() {
        let read = |k: &str| std::fs::read_to_string(std::env::var(k).unwrap()).unwrap();
        let mut owned: std::collections::BTreeMap<String, Vec<RepoEntry>> = Default::default();
        for l in read("OWNED_FILE").lines() {
            let (group, full) = l.split_once('\t').unwrap();
            let (owner, name) = full.split_once('/').unwrap();
            owned.entry(group.into()).or_default().push(RepoEntry { full_name: full.into(), owner: owner.into(), name: name.into(), owner_type: "User".into(), open_issues: 0 });
        }
        println!();
        for l in read("HEARD_FILE").lines() {
            let cells: Vec<&str> = l.split('\t').collect();
            let entries = &owned[cells[0]];
            *CACHE.lock().unwrap() = Some((Some(Instant::now()), entries.clone()));
            let got = crate::intent_parser::parse_deterministic(cells[2]).map(|p| serde_json::to_value(&p.intent).unwrap());
            let repo = got.as_ref().and_then(|v| v["command"]["repo"].as_str()).map(str::to_string);
            let want = clean_token(cells[1].split_once('/').unwrap().1);
            let (outcome, picked) = match repo.as_deref().map(|r| resolve_in(entries, r)) {
                None => ("not understood", String::new()),
                Some(Resolution::None) => ("not found", repo.unwrap()),
                Some(Resolution::One(e)) => (if clean_token(&e.name) == want { "right" } else { "WRONG" }, e.name),
                Some(Resolution::Many(v)) => (if v.iter().any(|e| clean_token(&e.name) == want) { "asks" } else { "WRONG" }, format!("{} names", v.len())),
            };
            println!("H\t{}\t{outcome}\t{}\t{}\t{picked}", cells[0], cells[1], cells[2]);
        }
    }

    /// Real public names from everywhere, said in several ways in ten commands. The list is not in the repository:
    /// `NAMES_FILE` (group TAB owner/name), `NAMES_GROUP`, `NAMES_OWNED` (projects one owner has), `NAMES_COUNT`.
    #[test]
    #[ignore = "a measurement; needs NAMES_FILE"]
    fn names_from_everywhere() {
        const SAY: &[&str] = &[
            "approve pull request 5 in {}", "close pr 5 in {}", "list open prs in {}", "list branches in {}", "comment on pr 5 in {} looks good to me",
            "update branch for pr 5 in {}", "rerun workflow 12 in {}", "analyse pr 5 in {}", "list releases in {}", "merge pr 5 in {}",
        ];
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        let (group, owned, count) = (var("NAMES_GROUP"), var("NAMES_OWNED").parse::<usize>().unwrap(), var("NAMES_COUNT").parse::<usize>().unwrap());
        let file = std::fs::read_to_string(var("NAMES_FILE")).unwrap();
        let mut all: Vec<&str> = file.lines().filter_map(|l| l.split_once('\t')).filter(|(g, _)| *g == group).map(|(_, n)| n).collect();
        // a fixed shuffle: the same names every run
        all.sort_by_key(|n| n.bytes().fold(7u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)));
        let mut tally: std::collections::BTreeMap<(&str, &str), usize> = Default::default();
        let mut shown: std::collections::BTreeMap<(&str, &str), Vec<String>> = Default::default();
        let mut times = Vec::new();
        for (round, chunk) in all.chunks(owned).take_while(|c| c.len() == owned).enumerate() {
            if round * owned >= count { break; }
            let entries: Vec<RepoEntry> = chunk.iter().map(|full| {
                let (owner, name) = full.split_once('/').unwrap();
                RepoEntry { full_name: full.to_string(), owner: owner.into(), name: name.into(), owner_type: "User".into(), open_issues: 0 }
            }).collect();
            *CACHE.lock().unwrap() = Some((Some(Instant::now()), entries.clone()));
            for (i, e) in entries.iter().enumerate().take(count) {
                let words = spoken(&e.name);
                if words.is_empty() { continue; }
                let said = words.join(" ");
                // a project of somebody else's: nothing may be found
                let other = all.get((round + 1) * owned + i).map(|f| spoken(f.split_once('/').unwrap().1).join(" "));
                let number = |w: &String| match w.as_str() { "1" => "one", "2" => "two", "3" => "three", "4" => "four", "5" => "five", _ => w }.to_string();
                let has_number = words.iter().any(|w| ["1", "2", "3", "4", "5"].contains(&w.as_str()));
                let forms = [
                    ("dash said aloud", (e.name.matches('-').count() == words.len() - 1 && words.len() > 1).then(|| words.join(" dash "))),
                    ("number as a word", has_number.then(|| words.iter().map(number).collect::<Vec<_>>().join(" "))),
                    ("somebody else's", other.filter(|o| !entries.iter().any(|x| clean_token(&x.name).starts_with(&clean_token(o))))),
                    ("words", Some(said.clone())), ("the .. repo", Some(format!("the {said} repo"))), ("one word", (words.len() > 1).then(|| words.concat())),
                    ("one wrong letter", slip(&words)), ("first two words", (words.len() > 2).then(|| words[..2].join(" "))),
                ];
                for (f, (form, name)) in forms.into_iter().enumerate() {
                    let Some(name) = name else { continue };
                    let say = SAY[(i + f * 3 + round) % SAY.len()];
                    let sentence = say.replace("{}", &name);
                    let t = Instant::now();
                    let got = crate::intent_parser::parse_deterministic(&sentence).map(|p| serde_json::to_value(&p.intent).unwrap());
                    let command = got.as_ref().map(|v| if v["command"].is_object() { v["command"].clone() } else { v.clone() });
                    let repo = command.as_ref().and_then(|c| c["repo"].as_str()).map(str::to_string);
                    let found = repo.as_deref().map(|r| resolve_in(&entries, r));
                    times.push(t.elapsed().as_micros());
                    let same = |x: &RepoEntry| clean_token(&x.name) == clean_token(&e.name);
                    let outcome = if form == "somebody else's" {
                        match &found {
                            None => "4 not understood",
                            Some(Resolution::None) => "0 right",
                            Some(_) => "5 WRONG project",
                        }
                    } else { match &found {
                        None => "4 not understood",
                        Some(Resolution::None) => "3 not found",
                        Some(Resolution::One(x)) if same(x) => {
                            let body = command.as_ref().and_then(|c| c["body"].as_str()).unwrap_or("looks good to me");
                            if body == "looks good to me" { "0 right" } else { "5 WRONG text" }
                        }
                        Some(Resolution::One(x)) if form == "first two words" && clean_token(&x.name).starts_with(&clean_token(&name)) => "0 right",
                        Some(Resolution::One(_)) => "5 WRONG project",
                        Some(Resolution::Many(v)) if v.iter().all(same) => "0 right",
                        Some(Resolution::Many(v)) if form == "first two words" && v.iter().any(same) => "1 asks, rightly",
                        Some(Resolution::Many(v)) if v.iter().any(same) => "2 asks needlessly",
                        Some(Resolution::Many(_)) => "5 WRONG choice",
                    } };
                    *tally.entry((form, outcome)).or_default() += 1;
                    let list = shown.entry((form, outcome)).or_default();
                    if outcome > "1" && list.len() < 6 {
                        let picked = match &found { Some(Resolution::One(x)) => x.name.clone(), Some(Resolution::Many(v)) => format!("{} names", v.len()), _ => String::new() };
                        list.push(format!("{sentence:?} ({}) -> {:?} {picked}", e.name, repo.unwrap_or_default()));
                    }
                }
            }
        }
        times.sort_unstable();
        println!();
        for ((form, outcome), n) in &tally { println!("T\t{group}\t{owned}\t{form}\t{outcome}\t{n}"); }
        println!("TIME\t{group}\t{owned}\tmedian {} us\tslowest {} us", times[times.len() / 2], times[times.len() - 1]);
        for ((form, outcome), list) in &shown { for l in list { println!("E\t{outcome}\t{form}\t{l}"); } }
    }

    #[test]
    fn test_exact_match() {
        let entries = sample_entries();
        let res = resolve_in(&entries, "ultron");
        match res {
            Resolution::One(e) => {
                assert_eq!(e.full_name, "asha/ultron");
            }
            other => panic!("expected One(asha/ultron), got {:?}", other),
        }
    }

    #[test]
    fn test_sound_alias() {
        let entries = sample_entries();
        // zinc -> zync via sound alias table
        let res = resolve_in(&entries, "zinc");
        match res {
            Resolution::Many(v) => {
                assert_eq!(v.len(), 2);
                assert_eq!(v[0].full_name, "asha/zync"); // User repo first
            }
            other => panic!("expected Many for zync across owners, got {:?}", other),
        }
    }

    #[test]
    fn test_prefix_match() {
        let entries = sample_entries();
        // "ult" has length 3 and matches ultron
        let res = resolve_in(&entries, "ult");
        match res {
            Resolution::One(e) => assert_eq!(e.full_name, "asha/ultron"),
            other => panic!("expected One(asha/ultron), got {:?}", other),
        }
    }

    #[test]
    fn test_edit_distance() {
        let entries = sample_entries();
        // "ultrn" is edit distance 1 from "ultron" (length 5 <= 5)
        let res = resolve_in(&entries, "ultrn");
        match res {
            Resolution::One(e) => assert_eq!(e.full_name, "asha/ultron"),
            other => panic!("expected One(asha/ultron), got {:?}", other),
        }
    }

    #[test]
    fn test_no_substring_for_short_queries() {
        let entries = sample_entries();
        // "ync" is length 3, not a prefix of "zync", and short queries must not match substring
        let res = resolve_in(&entries, "ync");
        assert_eq!(res, Resolution::None);
    }

    #[test]
    fn test_ambiguity_across_owners() {
        let entries = sample_entries();
        let res = resolve_in(&entries, "zync");
        match res {
            Resolution::Many(v) => {
                assert_eq!(v.len(), 2);
                // User owner must be first despite fewer open issues (3 vs 12)
                assert_eq!(v[0].owner, "asha");
                assert_eq!(v[0].owner_type, "User");
                assert_eq!(v[1].owner, "acme");
                assert_eq!(v[1].owner_type, "Organization");
            }
            other => panic!("expected Many(2), got {:?}", other),
        }
    }

    #[test]
    fn test_owner_repo_form() {
        let entries = sample_entries();
        let res = resolve_in(&entries, "acme/zync");
        match res {
            Resolution::One(e) => assert_eq!(e.full_name, "acme/zync"),
            other => panic!("expected One(acme/zync), got {:?}", other),
        }

        let res_missing = resolve_in(&entries, "nonexistent/repo");
        assert_eq!(res_missing, Resolution::None);
    }

    #[test]
    fn test_empty_list_none() {
        let res = resolve_in(&[], "zync");
        assert_eq!(res, Resolution::None);
    }

    #[test]
    fn test_dedupe_same_full_name() {
        let duplicate_entries = vec![
            RepoEntry {
                full_name: "acme/zync".into(),
                owner: "acme".into(),
                name: "zync".into(),
                owner_type: "Organization".into(),
                open_issues: 12,
            },
            RepoEntry {
                full_name: "acme/zync".into(),
                owner: "acme".into(),
                name: "zync".into(),
                owner_type: "Organization".into(),
                open_issues: 12,
            },
        ];
        let res = resolve_in(&duplicate_entries, "acme/zync");
        match res {
            Resolution::One(e) => assert_eq!(e.full_name, "acme/zync"),
            other => panic!("expected One(acme/zync), got {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_entries_returns_cached_repos() {
        clear_cache_for_test();
        seed_cache_for_test(sample_entries());
        let e = entries().await;
        assert_eq!(e.len(), 5);
        assert_eq!(e[0].full_name, "asha/zync");
        clear_cache_for_test();
    }

    fn entry(owner: &str, name: &str) -> RepoEntry {
        RepoEntry { full_name: format!("{owner}/{name}"), owner: owner.into(), name: name.into(), owner_type: "Organization".into(), open_issues: 0 }
    }

    fn mine() -> Vec<RepoEntry> {
        vec![
            entry("Leddger-AI", "LedgerAI"),
            entry("Leddger-AI", "MAIN-Server"),
            entry("Servx-lab", "ServX"),
            entry("Servx-lab", "Servx-Backend"),
            entry("AshaRao", "COGNI"),
            entry("AshaRao", "Portfolio"),
            entry("Other-Org", "Portfolio"),
        ]
    }

    #[test]
    fn a_name_that_is_in_the_users_github_is_verified() {
        match verify_repo_identity(&mine(), "leddger-ai", "ledgerai") {
            Identity::Verified(e) => assert_eq!(e.full_name, "Leddger-AI/LedgerAI"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_misspelled_name_is_corrected_to_the_real_one_and_said_aloud() {
        let id = verify_repo_identity(&mine(), "Leddger-AI", "LedgerA1");
        let Identity::Corrected(e) = &id else { panic!("{id:?}") };
        assert_eq!(e.full_name, "Leddger-AI/LedgerAI");
        let said = identity_notice("Leddger-AI/LedgerA1", &id).unwrap();
        assert!(said.contains("your GitHub has Leddger-AI/LedgerAI"), "{said}");
    }

    #[test]
    fn the_owner_on_screen_settles_which_same_named_repo_was_meant() {
        let id = verify_repo_identity(&mine(), "AshaRao", "portfolio-site");
        // not an exact repo of that owner and not close to a name: nothing to guess
        assert_eq!(id, Identity::NotFound);
        let id = verify_repo_identity(&mine(), "Other-Org", "Portfolio");
        assert!(matches!(id, Identity::Verified(ref e) if e.full_name == "Other-Org/Portfolio"), "{id:?}");
        let id = verify_repo_identity(&mine(), "asha-rao", "Portfolio");
        assert!(matches!(id, Identity::Corrected(ref e) if e.owner == "AshaRao"), "{id:?}");
    }

    #[test]
    fn two_equally_good_matches_are_a_question_not_a_guess() {
        let id = verify_repo_identity(&mine(), "Nobody", "Portfolio");
        let Identity::Ambiguous(v) = &id else { panic!("{id:?}") };
        assert_eq!(v.len(), 2);
        assert!(identity_notice("Nobody/Portfolio", &id).unwrap().ends_with("Which one?"));
    }

    #[test]
    fn a_name_that_is_not_in_the_users_github_is_refused_not_guessed() {
        let id = verify_repo_identity(&mine(), "Acme", "totally-unrelated-thing");
        assert_eq!(id, Identity::NotFound);
        assert!(identity_notice("Acme/totally-unrelated-thing", &id).unwrap().contains("isn't in your GitHub"));
    }

    #[test]
    fn with_no_repository_list_nothing_can_be_vouched_for() {
        let id = verify_repo_identity(&[], "Leddger-AI", "LedgerAI");
        assert_eq!(id, Identity::Unverifiable);
        assert!(identity_notice("Leddger-AI/LedgerAI", &id).unwrap().contains("can't check it"));
    }
}
