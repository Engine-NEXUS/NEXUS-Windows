//! The owner's own words, given to the speech recogniser with every command (research 11, step 1).
//!
//! Whisper is asked for English, so a Hindi or Telugu name comes out as English words ("Kesariya" → "case area").
//! On the owner's own clip, the same audio with "Kesariya" in a bare word list came out "Play Kesariya."
//! (docs/research/voice-accuracy/11). The list holds: NEXUS's own words, the artists in the owner's Spotify library,
//! the songs NEXUS has played for the owner (most played and most recent first), and the most-used apps. It is sent as
//! a **bare list** (an instruction sentence was written back on silence; a bare list measured clean, change 202),
//! stays under Groq's prompt limit, and lives on the PC in `<app data>/vocabulary.json`.

use std::sync::Mutex;

/// Always in the list.
const CORE: &[&str] = &["NEXUS", "Spotify", "YouTube", "WhatsApp", "Claude", "Antigravity", "ghost mode"];
/// Groq refuses a prompt over 896 characters; Whisper reads about 224 tokens. Stay well under both.
const MAX_CHARS: usize = 600;
/// Names kept on file.
const KEEP: usize = 300;
/// Library entries that are not names worth biasing towards.
const NOT_NAMES: &[&str] = &["liked songs", "your episodes", "hindi", "telugu", "malayalam", "tamil", "english", "punjabi"];

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Entry {
    /// The name as it should be spelled.
    pub w: String,
    /// How often it was played or said.
    pub n: u32,
    /// Unix seconds of the last time.
    pub t: u64,
}

static ENTRIES: Mutex<Option<Vec<Entry>>> = Mutex::new(None);
static PROMPT: Mutex<Option<(String, &'static str)>> = Mutex::new(None);

fn path() -> Option<std::path::PathBuf> {
    crate::app_dirs::nexus_data_dir().map(|d| d.join("vocabulary.json"))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn with_entries<T>(f: impl FnOnce(&mut Vec<Entry>) -> T) -> T {
    let mut g = ENTRIES.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        let loaded = path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Vec<Entry>>(&s).ok())
            .unwrap_or_default();
        *g = Some(loaded);
    }
    f(g.as_mut().unwrap())
}

fn save(entries: &[Entry]) {
    let Some(p) = path() else { return };
    if let Ok(json) = serde_json::to_string(entries) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

/// A song or artist name in the form worth biasing towards: "Kesariya (From \"Brahmastra\")" → "Kesariya",
/// "Arijit Singh - Tum Hi Ho" → keeps the title part, "Heeriye (feat. Arijit Singh)" → "Heeriye". `None` for
/// generic library entries and anything with digits or odd characters. Pure.
pub(crate) fn clean_name(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    for cut in [" (", " [", " - ", " • ", " feat", " ft.", " | "] {
        if let Some(i) = s.find(cut) {
            s = &s[..i];
        }
    }
    let s = s.trim().trim_matches(|c: char| !c.is_alphanumeric());
    if s.chars().count() < 3 || s.chars().count() > 40 {
        return None;
    }
    if !s.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '\'' || c == '.') {
        return None;
    }
    if NOT_NAMES.contains(&s.to_lowercase().as_str()) {
        return None;
    }
    Some(s.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn upsert(entries: &mut Vec<Entry>, name: String, bump: u32) {
    let t = now();
    if let Some(e) = entries.iter_mut().find(|e| e.w.eq_ignore_ascii_case(&name)) {
        e.n = e.n.saturating_add(bump);
        e.t = t;
    } else {
        entries.push(Entry { w: name, n: bump, t });
    }
}

fn prune(entries: &mut Vec<Entry>) {
    entries.sort_by(|a, b| b.n.cmp(&a.n).then(b.t.cmp(&a.t)));
    entries.truncate(KEEP);
}

/// A song NEXUS just played for the owner.
pub(crate) fn note_played(title: &str) {
    let Some(name) = clean_name(title) else { return };
    with_entries(|e| {
        upsert(e, name, 1);
        prune(e);
        save(e);
    });
}

/// Names from the owner's Spotify library (artists, playlists): known, but not yet played through NEXUS.
pub(crate) fn note_library(names: &[String]) {
    let clean: Vec<String> = names.iter().filter_map(|n| clean_name(n)).collect();
    if clean.is_empty() {
        return;
    }
    with_entries(|e| {
        let before = e.len();
        for name in clean {
            if !e.iter().any(|x| x.w.eq_ignore_ascii_case(&name)) {
                e.push(Entry { w: name, n: 0, t: now() });
            }
        }
        if e.len() != before {
            prune(e);
            save(e);
        }
    });
}

/// Every known name, best first (core words, then the owner's names by use, then the most-used apps).
pub(crate) fn names() -> Vec<String> {
    let mut out: Vec<String> = CORE.iter().map(|s| s.to_string()).collect();
    with_entries(|e| {
        let mut sorted = e.clone();
        sorted.sort_by(|a, b| b.n.cmp(&a.n).then(b.t.cmp(&a.t)));
        out.extend(sorted.into_iter().map(|x| x.w));
    });
    out.extend(crate::app_registry::hint_names(8));
    let mut seen = std::collections::HashSet::new();
    out.retain(|w| seen.insert(w.to_lowercase()));
    out
}

/// The bare list as sent: "NEXUS, Spotify, Kesariya, Arijit Singh." within `MAX_CHARS`. Pure.
pub(crate) fn prompt_text(names: &[String]) -> Option<String> {
    let mut out = String::new();
    for n in names {
        let add = if out.is_empty() { n.len() } else { n.len() + 2 };
        if out.len() + add + 1 > MAX_CHARS {
            break;
        }
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(n);
    }
    if out.is_empty() {
        None
    } else {
        out.push('.');
        Some(out)
    }
}

/// The prompt for command turns, or `None` when switched off (`NEXUS_NO_VOCABULARY=1`). Leaked once per distinct
/// text (it changes only when a new name is learned) so callers get `&'static str` like the other prompts.
pub(crate) fn prompt() -> Option<&'static str> {
    if std::env::var("NEXUS_NO_VOCABULARY").is_ok_and(|v| v == "1") {
        return None;
    }
    let text = prompt_text(&names())?;
    let mut g = PROMPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, p)) = g.as_ref() {
        if *t == text {
            return Some(p);
        }
    }
    let leaked: &'static str = Box::leak(text.clone().into_boxed_str());
    *g = Some((text, leaked));
    Some(leaked)
}

/// Did the recogniser write the list back instead of hearing speech? Three or more comma-separated items that are
/// almost all known names: nobody says a command like that. Pure over the given names.
pub(crate) fn is_list_echo_of(text: &str, known: &[String]) -> bool {
    let items: Vec<String> = text
        .split(',')
        .map(|s| s.trim().trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if items.len() < 3 {
        return false;
    }
    let known: std::collections::HashSet<String> = known.iter().map(|k| k.to_lowercase()).collect();
    let hits = items.iter().filter(|i| known.contains(*i)).count();
    hits * 10 >= items.len() * 8
}

pub(crate) fn is_list_echo(text: &str) -> bool {
    is_list_echo_of(text, &names())
}

/// The known name that SOUNDS like one of these heard names (within the sound matcher's own limits: close enough and
/// clearly ahead of any other name). Pure over the given names.
pub(crate) fn closest_known_in(heard: &[String], known: &[String]) -> Option<String> {
    let index = crate::sound_match::PhoneticIndex::new(known.iter().map(|k| (k.clone(), k.to_lowercase())));
    heard.iter().find_map(|h| {
        let joined: String = h.split_whitespace().collect();
        index.nearest(h).or_else(|| index.nearest(&joined)).map(|hit| hit.label)
    })
}

pub(crate) fn closest_known(heard: &[String]) -> Option<String> {
    closest_known_in(heard, &names())
}

/// How far a heard name may be from a saved one, and how much further the next person must be (docs/changes/306). Tight on
/// purpose: from 0.18 on "Geetha" became a saved "Jaya", as often as a name was put right.
const SAVED_FAR: f32 = 0.12;
const SAVED_CLEARER: f32 = 0.1;

/// Indian names have more than one spelling in English letters: Karthik and Kartik, Pooja and Puja. Pure.
fn one_spelling(name: &str) -> String {
    let mut s = plain_spelling(name);
    for (two, one) in [("th", "t"), ("dh", "d"), ("bh", "b"), ("gh", "g"), ("kh", "k"), ("w", "v")] {
        s = s.replace(two, one);
    }
    let mut out = String::new();
    for c in s.chars().filter(|c| c.is_alphanumeric()) {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    out
}

/// The saved contact whose name sounds like the heard one ("Surish" → "Suresh"). `None` when a saved name has the
/// heard words as they are, when nothing sounds alike, or when two people do. Pure.
pub(crate) fn saved_name(heard: &str, saved: &[String]) -> Option<String> {
    let words = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let said = words(heard);
    // "my brother", "the family group", a number: not a name to look for
    if said.is_empty() || said.len() > 3 || matches!(said[0].as_str(), "my" | "the" | "a") || heard.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    if saved.iter().any(|n| words(n).iter().any(|w| said.contains(w))) || crate::live::commands::wa_open::name_candidates(heard, &[]).len() > 1 {
        return None;
    }
    // The full name leads to one person, the first name to everybody who has it: the lookup behind this asks which.
    let names: Vec<String> = saved.iter().flat_map(|n| [n.to_lowercase(), words(n).into_iter().next().unwrap_or_default()]).filter(|n| !n.is_empty()).collect();
    let plain = one_spelling(heard);
    if let Some(same) = names.iter().find(|n| one_spelling(n) == plain) {
        return Some(same.clone());
    }
    crate::sound_match::PhoneticIndex::new(names.into_iter().map(|n| (n.clone(), n))).nearest_with(&said.join(" "), SAVED_FAR, SAVED_CLEARER).map(|h| h.label)
}

/// A command that names a contact, with the saved name in place of the one that was heard. Nothing is sent by this: a
/// message is read back with the name first.
pub(crate) fn with_saved_name(intent: &mut crate::intent_parser::ParsedIntent, saved: impl FnOnce() -> Vec<String>) {
    use crate::intent_parser::ParsedIntent::{SendWhatsAppMessage, WhatsappChat, WhatsappRead};
    if let SendWhatsAppMessage { contact, .. } | WhatsappChat { contact } | WhatsappRead { name: Some(contact) } = intent {
        if let Some(name) = saved_name(contact, &saved()) {
            tracing::info!("vocabulary: a saved contact sounds like the heard name");
            *contact = name;
        }
    }
}

/// The owner's contacts: the imported book, and the people of the WhatsApp memory.
pub(crate) fn contacts(dir: &std::path::Path) -> Vec<String> {
    let mut out: Vec<String> = crate::contacts_book::load(dir).into_keys().collect();
    out.extend(crate::memcore::with_store(dir, crate::memcore::people::load_all).unwrap_or_default().into_iter().map(|p| p.name));
    out.retain(|n| n.chars().any(char::is_alphabetic));
    out.sort();
    out.dedup();
    out
}

/// A searchable spelling of a romanized name: words joined, long vowels shortened ("ke sariyaa" → "kesariya",
/// "husn" → "husn"). Pure.
pub(crate) fn plain_spelling(name: &str) -> String {
    let joined: String = name.split_whitespace().collect::<String>().to_lowercase();
    joined.replace("aa", "a").replace("ee", "i").replace("oo", "u")
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_heard_contact_becomes_the_saved_one_that_sounds_like_it() {
        let saved: Vec<String> = ["Gurpreet Singh", "Neha", "Suresh Das", "Jaya", "Karthik Rao", "Karthik Iyer", "Manoj", "Mom", "Ravi", "Rahul"].iter().map(|s| s.to_string()).collect();
        let name = |heard: &str| saved_name(heard, &saved);
        assert_eq!(name("surish").as_deref(), Some("suresh"));
        assert_eq!(name("jayaa").as_deref(), Some("jaya"));
        assert_eq!(name("kartik").as_deref(), Some("karthik"), "two people have it: the lookup behind this asks which");
        for as_it_is in ["neha", "geetha", "rohit", "Gurpreet Singh", "mummy", "my brother", "priya", "the family group", "98765"] {
            assert_eq!(name(as_it_is), None, "{as_it_is}");
        }
        let mut chat = crate::intent_parser::ParsedIntent::WhatsappChat { contact: "surish".into() };
        with_saved_name(&mut chat, || saved.clone());
        assert!(matches!(chat, crate::intent_parser::ParsedIntent::WhatsappChat { contact } if contact == "suresh"));
    }

    #[test]
    fn a_reheard_name_finds_the_known_name_that_sounds_like_it() {
        let known: Vec<String> = ["NEXUS", "Spotify", "Kesariya", "Husn", "Arijit Singh", "Tum Hi Ho"].iter().map(|s| s.to_string()).collect();
        let heard = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(closest_known_in(&heard(&["ke sariyaa"]), &known).as_deref(), Some("Kesariya"));
        assert_eq!(closest_known_in(&heard(&["ke saryaa"]), &known).as_deref(), Some("Kesariya"));
        assert_eq!(closest_known_in(&heard(&["husn"]), &known).as_deref(), Some("Husn"));
        assert_eq!(closest_known_in(&heard(&["bohemian rhapsody"]), &known), None, "unknown stays unknown");
        assert_eq!(plain_spelling("ke sariyaa"), "kesariya");
        assert_eq!(plain_spelling("ke saryaa"), "kesarya");
        assert_eq!(plain_spelling("husn"), "husn");
    }


    use super::*;

    #[test]
    fn song_and_artist_names_are_cleaned_and_generic_entries_dropped() {
        assert_eq!(clean_name("Kesariya (From \"Brahmastra\")").as_deref(), Some("Kesariya"));
        assert_eq!(clean_name("Heeriye (feat. Arijit Singh)").as_deref(), Some("Heeriye"));
        assert_eq!(clean_name("Raataan Lambiyan (From \"Shershaah\")").as_deref(), Some("Raataan Lambiyan"));
        assert_eq!(clean_name("Arijit Singh").as_deref(), Some("Arijit Singh"));
        assert_eq!(clean_name("Liked Songs"), None);
        assert_eq!(clean_name("Hindi"), None);
        assert_eq!(clean_name("Hindi(emotional)"), None, "a playlist label with brackets glued on is not a name");
        assert_eq!(clean_name("Case 53: The East Area Rapist"), None, "digits");
        assert_eq!(clean_name("ab"), None);
    }

    #[test]
    fn the_prompt_is_a_bare_list_under_the_limit() {
        let names: Vec<String> = ["NEXUS", "Kesariya", "Arijit Singh"].iter().map(|s| s.to_string()).collect();
        assert_eq!(prompt_text(&names).as_deref(), Some("NEXUS, Kesariya, Arijit Singh."));
        let many: Vec<String> = (0..400).map(|i| format!("Name{}", "x".repeat(i % 7 + 3))).collect();
        let p = prompt_text(&many).unwrap();
        assert!(p.len() <= MAX_CHARS && p.len() < 896, "{}", p.len());
        assert!(!p.to_lowercase().contains("transcribe"), "never an instruction");
        assert_eq!(prompt_text(&[]), None);
    }

    #[test]
    fn a_written_back_list_is_recognised_but_real_commands_are_not() {
        let known: Vec<String> = ["NEXUS", "Spotify", "YouTube", "Kesariya", "Arijit Singh", "Husn"].iter().map(|s| s.to_string()).collect();
        assert!(is_list_echo_of("NEXUS, Spotify, YouTube, Kesariya.", &known));
        assert!(is_list_echo_of("Kesariya, Arijit Singh, Husn", &known));
        assert!(!is_list_echo_of("play Kesariya on Spotify", &known));
        assert!(!is_list_echo_of("play Kesariya, then Husn", &known));
        assert!(!is_list_echo_of("open Chrome, WhatsApp, and Notepad please", &known));
    }

    #[test]
    fn playing_counts_and_orders_names() {
        let mut e = vec![];
        upsert(&mut e, "Husn".into(), 1);
        upsert(&mut e, "Kesariya".into(), 1);
        upsert(&mut e, "kesariya".into(), 1);
        prune(&mut e);
        assert_eq!(e[0].w, "Kesariya");
        assert_eq!(e[0].n, 2);
        assert_eq!(e.len(), 2);
    }
}
