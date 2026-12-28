//! GitHub requests in any word order: "nexus ke open prs dikhao", "did the nexus build pass", "in nexus merge pr 12". Every
//! word but the name of the repository has to be on a list here, and the name has to stand where a name stands. Pure.

use super::{is_name, short_git};
use crate::rephrase::shape;

const OF: &[&str] = &["in", "of", "on", "for", "from", "at", "inside", "to", "into", "does", "ke", "ka", "ki", "mein", "ko", "have", "has"];
const SMALL: &[&str] = &[
    "the", "a", "an", "my", "our", "is", "are", "there", "any", "all", "me", "us", "i", "we", "you", "do", "does", "did", "have", "has", "been", "be", "to", "in", "of", "on", "for", "from", "at", "inside", "into", "want", "need", "can", "should", "let", "and", "it", "please", "now", "yet", "right", "github", "git", "repo", "project",
    "repository", "ke", "ka", "ki", "mein", "ko", "hai", "hain", "karo", "kar", "do", "kardo", "karna", "hua", "raha", "just", "once", "this", "that", "these", "would", "like", "so",
];
const SHOW: &[&str] = &[
    "show", "list", "get", "give", "tell", "check", "see", "view", "open", "display", "fetch", "find", "read", "pull", "bring", "up", "what", "what's", "which", "how", "many", "much", "if", "whether", "about", "know", "names", "number", "count", "dikhao", "batao", "kitne", "kitni", "kya", "kaun", "kholo", "look", "when", "was", "were", "'s",
];
const LISTED: &[&str] = &["new", "pending", "active", "latest", "current", "unmerged", "recent", "waiting", "last", "newest", "opened", "raised", "merged", "left", "still", "total", "exist", "existing", "available", "different", "out"];
const RAN: &[&str] = &[
    "pass", "passed", "passing", "green", "failing", "fail", "failed", "red", "ok", "okay", "done", "finished", "running", "successful", "succeed", "succeeded", "status", "state", "run", "runs", "result", "results", "going", "doing", "looking", "working", "broken", "fine", "complete", "completed", "good", "clean", "through", "gone", "went", "ho", "gaya", "chal", "history",
];
const BUILDS: &[&str] = &["build", "builds", "ci", "test", "tests", "check", "checks", "pipeline", "pipelines", "workflow", "workflows", "actions", "action", "deployment", "deployments"];

struct Git<'a> {
    w: Vec<&'a str>,
    /// The words of the repository's name, if one was said.
    name: Option<String>,
}

impl Git<'_> {
    fn has(&self, l: &[&str]) -> bool {
        self.w.iter().any(|x| l.contains(x))
    }
    fn at(&self) -> String {
        self.name.as_ref().map(|n| format!(" in {n}")).unwrap_or_default()
    }
    fn begins(&self, l: &[&str]) -> bool {
        self.w.iter().find(|x| !matches!(**x, "so" | "just" | "please")).is_some_and(|x| l.contains(x))
    }
}

/// The sentence in words that are all on `lists`, but for one run of at most three: the repository. `noun`: the word it may
/// stand before ("the nexus prs").
fn split<'a>(t: &'a str, lists: &[&[&str]], noun: &[&str]) -> Option<Git<'a>> {
    let w: Vec<&str> = t.split(' ').collect();
    let known = |x: &str| SMALL.contains(&x) || noun.contains(&x) || lists.iter().any(|l| l.contains(&x)) || x.parse::<u32>().is_ok();
    let odd: Vec<usize> = (0..w.len()).filter(|i| !known(w[*i])).collect();
    let (Some(&a), Some(&b)) = (odd.first(), odd.last()) else {
        return Some(Git { w, name: None });
    };
    if b - a >= 3 || odd.len() != b - a + 1 {
        return None;
    }
    let before = a.checked_sub(1).map(|i| w[i]);
    let before = if matches!(before, Some("the" | "my" | "our")) { a.checked_sub(2).map(|i| w[i]).or(Some("the")) } else { before };
    let after = &w[b + 1..];
    let after = if matches!(after.first(), Some(&("repo" | "project" | "repository"))) { &after[1..] } else { after };
    let led = before.is_some_and(|x| OF.contains(&x));
    // "nexus prs", "nexus open prs", "nexus mein kitne prs"
    let leads = after.iter().take(3).any(|x| noun.contains(x)) && after.iter().take_while(|x| !noun.contains(x)).all(|x| LISTED.contains(x) || matches!(*x, "open" | "github" | "git" | "ke" | "ka" | "ki" | "mein" | "kitne" | "kitni" | "ko")) || matches!(after.first(), Some(&("ke" | "ka" | "ki" | "mein")));
    let name = w[a..=b].join(" ");
    if !(led || leads) || !is_name(&name, 3) || matches!(name.as_str(), "today" | "review" | "current" | "code" | "blood" | "unit") {
        return None;
    }
    // "in nexus did the build pass" begins with "did"
    let front = if w[..a].iter().all(|x| OF.contains(x) || *x == "the") && a <= 2 { &w[..0] } else { &w[..a] };
    let after = if matches!(after.first(), Some(&("ke" | "ka" | "ki" | "mein" | "ko"))) { &after[1..] } else { after };
    let rest = [front, after].concat();
    Some(Git { w: rest, name: Some(name.replace(' ', "-")) })
}

pub(super) fn known(said: &str) -> Option<String> {
    let t = short_git(said).replace("'s ", " 's ").replace(" into main", "").replace(" into master", "").replace(" into the main branch", "");
    one_pr(&t).or_else(|| listed(&t))
}

/// Something about one pull request, named by its number.
fn one_pr(t: &str) -> Option<String> {
    let n = t.split(' ').zip(t.split(' ').skip(1)).find_map(|(p, n)| (p == "pr").then(|| n.parse::<u32>().ok()).flatten())?;
    if t.split(' ').filter(|x| x.parse::<u32>().is_ok()).count() != 1 {
        return None;
    }
    const MERGE: &[&str] = &["merge", "land", "ship"];
    const AROUND: &[&str] = &["squash", "rebase", "go", "ahead", "accept", "approve", "complete", "by", "get", "looks", "good", "fine", "ready", "ok", "okay", "great", "looking", "me", "then"];
    const YES: &[&str] = &["approve", "accept", "approval", "sign", "off", "thumbs", "up", "mark", "as", "give"];
    const NO: &[&str] = &["close", "reject", "shut", "decline", "discard", "without", "merging", "not", "needed", "required", "band", "down", "longer", "no"];
    const LOOK: &[&str] = &[
        "review", "explain", "about", "changed", "change", "changes", "diff", "happening", "good", "ready", "safe", "merge", "problem", "problems", "issue", "issues", "bugs", "bug", "wrong", "find", "status", "summary", "summarize", "analyse", "examine", "inspect", "gist", "overview", "details", "detail", "walk", "through", "go", "over", "take", "have", "look", "looks",
        "quick", "code", "scan", "with", "approved", "merged", "ok", "okay", "fine", "going", "on", "contain", "contains", "mean", "describe", "description",
    ];
    // what is said about it, with the endings of an order: "should be merged", "i want it approved"
    let wished = ["want", "need", "get", "have", "should", "be", "let", "mark", "as"].iter().any(|x| t.split(' ').any(|w| w == *x));
    let ordered = t.split(' ').map(|x| if wished && x != "open" { shape::from_done(x).filter(|v| matches!(*v, "merge" | "approve" | "close" | "accept" | "reject")).unwrap_or(x) } else { x }).collect::<Vec<_>>().join(" ").replace("by merging", "merge");
    let act = |lists: &[&[&str]], verbs: &[&str], out: &str| -> Option<String> {
        let g = split(&ordered, lists, &["pr"])?;
        let asks = g.begins(&["is", "are", "can", "should", "do", "does", "did", "has", "was", "will", "we", "you"]) && !(g.begins(&["do"]) && g.w.get(1).is_some_and(|x| *x == "the" || verbs.contains(x)));
        // "i merge pr 12" tells, "i want to merge pr 12" asks
        let me = g.begins(&["i"]) && !g.has(&["want", "need", "approve", "accept", "would"]);
        (g.has(verbs) && !asks && !me && !(g.has(&["not"]) && !g.has(&["needed", "required"]))).then(|| format!("{out} pr {n}{}", g.at()))
    };
    if let Some(m) = act(&[MERGE, AROUND], MERGE, "merge") {
        return Some(m);
    }
    if let Some(c) = act(&[NO], &["close", "reject", "shut", "decline", "discard", "band"], "close") {
        return Some(c);
    }
    let yes = act(&[YES, AROUND], &["approve", "accept", "approval", "sign", "thumbs"], "approve");
    if yes.is_some() {
        return yes;
    }
    let g = split(t, &[SHOW, LOOK], &["pr"])?;
    let asks = g.has(SHOW) || g.has(&["review", "explain", "summary", "summarize", "analyse", "examine", "inspect", "look", "status", "gist", "overview", "details", "scan", "describe", "diff", "any", "walk", "through"]) || g.begins(&["is", "can", "are", "does", "has", "should"]);
    let tells = g.begins(&["i", "we"]) && !g.has(&["want", "need", "like"]) || g.begins(&["pr"]) && g.has(&["is", "looks", "was"]);
    // a bare "merge" may not be read as "look at it"
    let orders = g.begins(&["merge"]);
    (asks && !tells && !orders).then(|| format!("analyse pr {n}{}", g.at()))
}

/// The open requests, branches, releases or builds of a repository that was named.
fn listed(t: &str) -> Option<String> {
    let has = |l: &[&str]| t.split(' ').any(|x| l.contains(&x));
    let asked = |g: &Git| {
        let tells = g.begins(&["i", "we", "you"]) && !g.has(&["want", "need", "like"]) || g.begins(&["the", "that", "this", "my", "our"]) && g.has(&["is", "are", "was", "were", "has", "have"]) || g.has(&["was", "were"]) && !g.has(&["when", "what", "which", "how"]);
        let orders = g.begins(&["run", "let"]) && !(g.begins(&["let"]) && g.has(&["me", "us"]));
        !tells && !orders && !g.has(&["should"])
    };
    if has(&["prs"]) || has(&["pr"]) && has(&["any", "open", "pending"]) {
        let g = split(t, &[SHOW, LISTED], &["prs", "pr"])?;
        return g.name.as_ref().filter(|_| asked(&g)).map(|r| format!("show the open prs in {r}"));
    }
    for (noun, out) in [(&["branches", "branch"][..], "list branches"), (&["releases", "release"][..], "list releases")] {
        if has(noun) {
            let g = split(t, &[SHOW, LISTED], noun)?;
            let one = !has(&noun[..1]) && !g.has(&["latest", "last", "newest", "new", "any", "recent"]);
            // "when was butta bomma released" is about a song, "when was the last release of zync" about a repository
            let dated = has(&["when"]) && !has(&["in", "of", "for", "from", "repo", "repository"]);
            // "check the latest branch of zync" is about that branch, not the list
            let newest = noun[1] == "branch" && !has(&noun[..1]) && g.has(&["latest", "last", "newest", "recent"]);
            return g.name.as_ref().filter(|_| asked(&g) && !one && !dated).map(|r| if newest { format!("check the latest branch of {r}") } else { format!("{out} in {r}") });
        }
    }
    if has(BUILDS) {
        let g = split(t, &[SHOW, LISTED, RAN], BUILDS)?;
        let sure = g.has(&["build", "builds", "ci", "workflow", "workflows", "pipeline", "actions"]) || g.has(&["tests", "checks", "deployment"]) && g.has(RAN);
        let short = g.w.len() <= 5;
        let looks = g.has(SHOW) || g.begins(&["is", "are", "did", "has", "have", "any", "does"]) || short && g.has(&["status", "runs", "latest", "last", "results", "result", "history"]);
        return g.name.as_ref().filter(|_| asked(&g) && sure && looks).map(|r| format!("list workflow runs in {r}"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::known;

    #[test]
    fn a_repository_in_any_place_of_the_sentence() {
        for (said, means) in [
            ("nexus ke open prs dikhao", "show the open prs in nexus"),
            ("in nexus how many prs are open", "show the open prs in nexus"),
            ("does nexus have any open prs", "show the open prs in nexus"),
            ("in the nexus repo list the branches", "list branches in nexus"),
            ("latest nexus release", "list releases in nexus"),
            ("did the nexus build pass", "list workflow runs in nexus"),
            ("in nexus merge pr 12", "merge pr 12 in nexus"),
            ("approve and merge pr 12", "merge pr 12"),
            ("mark pr 12 as approved", "approve pr 12"),
            ("close pr 12 without merging", "close pr 12"),
            ("is pr 12 good to merge", "analyse pr 12"),
            ("tell me what changed in pr 12", "analyse pr 12"),
        ] {
            assert_eq!(known(said).as_deref(), Some(means), "{said}");
        }
        for said in [
            "i merged pr 12 yesterday", "pr 12 was merged", "do not merge pr 12", "who will merge pr 12", "the nexus build is green", "we have three branches in pune", "did my blood tests come", "the bank has many branches in goa", "run the tests in nexus", "after pr 12 we merge the rest",
            "why was pr 12 closed", "they merge pr 12 tomorrow",
        ] {
            assert!(!known(said).is_some_and(|k| !k.starts_with("analyse")), "{said}: {:?}", known(said));
        }
    }
}
