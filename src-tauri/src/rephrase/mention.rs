//! Sentences that have a command word in them and ask for nothing. Some grammars take any words as a name, so "whatsapp was
//! down for two hours" opened a chat with "was down for two hours". Asked last, about the feature a grammar chose. Pure.

use crate::intent_parser::ParsedIntent;

use super::shape;

/// Verbs that tell what happened or how something is.
const TELLS: &[&str] = &[
    "is", "was", "were", "are", "has", "had", "sat", "sits", "came", "comes", "took", "takes", "went", "goes", "fell", "falls", "opened", "closed", "broke", "breaks", "crashed", "stopped", "started", "said", "says", "told", "looked", "looks", "saw", "made", "makes", "got", "gave", "gives", "left",
    "remembered", "forgot", "noticed", "lost", "died", "kept", "felt", "feels", "ran", "runs", "grew", "moved", "scared", "seems", "sounds", "works", "worked", "helped", "helps", "used", "uses", "sent", "bought", "ate", "loved", "liked", "hated", "wrote", "played", "plays", "changed", "costs", "cost", "happened", "happens", "met", "lives", "lived", "hired", "ended", "blows", "began", "burned", "burnt", "flooded", "charges", "charged", "sells", "sold", "serves",
];
/// With one of these in it a sentence may be a question or an order after all ("the airport is how far", "i am hungry, find ...").
const ASKS: &[&str] = &[
    "what", "where", "which", "who", "how", "when", "why", "whose", "any", "find", "show", "suggest", "tell", "give", "need", "want", "search", "open", "take", "looking", "get", "please", "can", "could", "need", "kitna", "kahan", "remind",
];

fn tells(w: &[&str]) -> bool {
    let first = w.first().copied().unwrap_or("");
    !shape::is_verb(first) && !matches!(first, "is" | "are" | "has" | "was" | "did" | "does" | "do") && !w.iter().any(|x| ASKS.contains(x)) && w.iter().skip(1).any(|x| TELLS.contains(x))
}

/// What "don't ..." may still do: end something, or take something back.
fn takes_back(feature: &ParsedIntent) -> bool {
    use crate::voice_reminders::Cmd;
    match feature {
        ParsedIntent::VoiceReminders { cmd } => matches!(cmd, Cmd::Cancel { .. } | Cmd::AlarmOff { .. }),
        ParsedIntent::OpenApp { .. } | ParsedIntent::CloseApp { .. } | ParsedIntent::NluResult { .. } | ParsedIntent::EnterGhostControl | ParsedIntent::EnterHandMode | ParsedIntent::StartDictation => false,
        ParsedIntent::CalendarAdd { .. } | ParsedIntent::SendWhatsAppMessage { .. } | ParsedIntent::WhatsappChat { .. } | ParsedIntent::PlayMusic { .. } | ParsedIntent::Search { .. } | ParsedIntent::FileAction { .. } | ParsedIntent::GitHubCommand { .. } => false,
        ParsedIntent::Directions { .. } | ParsedIntent::PlacesSearch { .. } | ParsedIntent::CodingAgentTask { .. } | ParsedIntent::AnalyseRepo { .. } => false,
        _ => true,
    }
}

/// `t` is bare; `refused`: it begins with "don't" and an order.
pub(super) fn only(t: &str, feature: &ParsedIntent, refused: bool) -> bool {
    use crate::voice_reminders::Cmd;
    if refused && !takes_back(feature) {
        return true;
    }
    let w: Vec<&str> = t.split(' ').collect();
    let has = |x: &str| w.contains(&x);
    // "what did you think of the calendar on the wall", "why is the stop near the temple so important"
    let opinion = has("think") && has("did") || w[0] == "why" && has("so");
    match feature {
        ParsedIntent::CalendarAgenda { .. } | ParsedIntent::PlacesSearch { .. } if opinion => true,
        ParsedIntent::OpenApp { target } => {
            // "open source software is ...", "we need to open a bank account"
            let first = target.split(' ').next().unwrap_or("");
            tells(&w) && !super::is_app(target) || target.contains(" it is ") || !super::is_app(target) && (matches!(first, "of" | "for" | "is" | "was") || w.iter().skip(2).any(|x| matches!(*x, "is" | "are" | "was" | "were")) && !w.iter().any(|x| matches!(*x, "that" | "which" | "called" | "file" | "app" | "what" | "where" | "how"))) || t == "open source" || matches!(target.as_str(), "kids" | "children" | "topic" | "subject" | "matter") || t.starts_with("open source ") || matches!(first, "a" | "an") && !super::is_app(target[first.len()..].trim()) && !["file", "document", "folder", "app", "window", "tab"].iter().any(|x| has(x))
        }
        ParsedIntent::WhatsappChat { contact } => tells(&w) || contact.split(' ').next().is_some_and(|x| matches!(x, "in" | "on" | "of" | "at" | "from" | "is" | "are")) || contact.split(' ').next().is_some_and(|x| TELLS.contains(&x)),
        ParsedIntent::SendWhatsAppMessage { contact, message } => {
            // "text books are heavy", "whatsapp messages are encrypted" tell something about them; "text ravi are you coming" asks him
            let m: Vec<&str> = message.trim().split(' ').collect();
            let about = matches!(m[0].to_lowercase().as_str(), "is" | "are" | "was" | "were" | "has" | "had") && !m.get(1).is_some_and(|x| matches!(*x, "you" | "it" | "he" | "she" | "they" | "we" | "the" | "there" | "my" | "your" | "everything" | "everyone" | "this" | "that" | "i"));
            if about && !["that", "saying", "ko", "ki", "to"].iter().any(|x| has(x)) {
                return true;
            }
            // no message is ever made out of "send an email to ..."
            contact.split(' ').count() > 4 || contact.split(' ').any(|x| matches!(x, "email" | "mail" | "e-mail" | "gmail" | "letter" | "people" | "everyone" | "copilot" | "kiro" | "whatsapp"))
        }
        // "google maps took us to the wrong place"
        ParsedIntent::Search { .. } => tells(&w) && w[0] == "google",
        // "see the recycle bin near the gate is full"
        ParsedIntent::PlacesSearch { near, .. } => tells(&w) || matches!(w[0], "we" | "he" | "she" | "they" | "i" | "my" | "his" | "her" | "our") && !w.iter().any(|x| ASKS.contains(x)) || near.as_deref().is_some_and(|n| tells(&n.split(' ').collect::<Vec<_>>())) && !w.iter().any(|x| ASKS.contains(x)),
        ParsedIntent::GitHubCommand { .. } => tells(&w) && matches!(w[0], "a" | "an" | "he" | "she" | "they" | "we" | "my" | "his" | "her" | "the" | "branches" | "releases" | "issues") && !has("pr"),
        ParsedIntent::Directions { destination, .. } => tells(&w) || destination.split(' ').any(|x| matches!(x, "moon" | "sun" | "mars" | "jupiter" | "heaven" | "hell" | "stars" | "galaxy")),
        ParsedIntent::CalendarAgenda { .. } => {
            let before = w.iter().position(|x| *x == "calendar").and_then(|i| i.checked_sub(1)).map(|i| w[i]);
            has("difference") || has("between") || before.is_some_and(|b| matches!(b, "hindu" | "gregorian" | "lunar" | "islamic" | "a" | "academic" | "school" | "wall" | "advent" | "desk" | "sporting"))
        }
        ParsedIntent::VoiceReminders { cmd: Cmd::Remind { .. } } => tells(&w) && has("reminder") && !has("me") && !has("i"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use crate::intent_parser::parse_deterministic;

    #[test]
    fn a_mention_is_no_command() {
        for said in [
            "whatsapp was down for two hours yesterday", "the bus stop is near my house", "mom sat near the window in the train", "open source software is interesting to me", "the reminder came too late", "google maps took us to the wrong place",
            "what is the difference between the gregorian and the hindu calendar", "how far is the moon", "i used cursor for the whole project", "don't start ghost mode", "don't add anything to my calendar", "don't open chrome", "honestly what did you think of the calendar on the wall", "why is the stop near the temple so important to you", "so a student remembered the stop near the temple", "send an email to harpreet saying the meeting is moved to four",
        ] {
            assert!(parse_deterministic(said).is_none(), "{said}: {:?}", parse_deterministic(said).map(|r| r.intent));
        }
    }
}
