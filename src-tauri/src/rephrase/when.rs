//! Lengths and clock times as people say them ("half past six", "after half an hour", "six in the morning"), as the
//! grammars of the reminders and the calendar want them ("at 6:30", "in 30 minutes", "at 6 am"). Pure.

/// "12", "twelve", "forty five" at the start of `w`, and how many words that was.
pub(super) fn number(w: &[&str]) -> Option<(u32, usize)> {
    const ONES: [&str; 20] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
        "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    let first = *w.first()?;
    if let Ok(n) = first.parse::<u32>() {
        return Some((n, 1));
    }
    let at = |list: &[&str], word: &str| list.iter().position(|o| *o == word).and_then(|n| u32::try_from(n).ok());
    if let Some(n) = at(&ONES, first) {
        return Some(if n == 1 && w.get(1) == Some(&"hundred") { (100, 2) } else { (n, 1) });
    }
    // spoken Hindi: "paanch minute"; "do" and "ek" stay words of their own
    const HINDI: [(&str, u32); 14] = [("teen", 3), ("chaar", 4), ("paanch", 5), ("panch", 5), ("chhe", 6), ("saat", 7), ("aath", 8), ("das", 10), ("dus", 10), ("pandrah", 15), ("bees", 20), ("pachees", 25), ("tees", 30), ("chalis", 40)];
    if let Some((_, n)) = HINDI.iter().find(|(h, _)| *h == first).filter(|_| w.len() > 1) {
        return Some((*n, 1));
    }
    let (first, joined) = first.split_once('-').map_or((first, None), |(a, b)| (a, Some(b)));
    let tens = (at(&TENS, first)? + 2) * 10;
    let one = |word: &str| at(&ONES, word).filter(|n| (1..10).contains(n));
    if let Some(one) = joined {
        return one_after(tens, at(&ONES, one));
    }
    match w.get(1).and_then(|x| one(x)) {
        Some(n) => Some((tens + n, 2)),
        None => Some((tens, 1)),
    }
}

fn one_after(tens: u32, one: Option<u32>) -> Option<(u32, usize)> {
    one.filter(|n| (1..10).contains(n)).map(|n| (tens + n, 1))
}

/// "ten minutes", "half an hour", "an hour and a half", "1 hour 20 minutes": seconds, and the words used.
pub(super) fn length(w: &[&str]) -> Option<(u32, usize)> {
    let unit = |x: Option<&&str>| match x.copied().unwrap_or("") {
        "second" | "seconds" | "sec" | "secs" => Some(1),
        "minute" | "minutes" | "min" | "mins" => Some(60),
        "hour" | "hours" | "hr" | "hrs" => Some(3600),
        _ => None,
    };
    let (mut secs, mut used) = match w {
        ["half", "an" | "a", "hour", ..] => (1800, 3),
        ["half", "hour", ..] => (1800, 2),
        ["quarter", "of", "an", "hour", ..] => (900, 4),
        ["one" | "1", "and", "a" | "one", "half", "hour" | "hours", ..] => (5400, 5),
        [n, "and", "a" | "one", "half", rest @ ..] if number(&[*n]).is_some() && unit(rest.first()).is_some_and(|u| u >= 60) => {
            let (n, u) = (number(&[*n])?.0, unit(rest.first())?);
            (n.checked_mul(u)? + u / 2, 5)
        }
        ["a" | "an", "couple", "of", rest @ ..] => (unit(rest.first())? * 2, 4),
        ["a" | "an", rest @ ..] => (unit(rest.first())?, 2),
        _ => {
            let (n, used) = number(w)?;
            // "10m" is one word
            (n.checked_mul(unit(w.get(used))?)?, used + 1)
        }
    };
    // "2 and a half minutes", "one and a half hours"
    match &w[used..] {
        ["and", "a", "half", ..] if secs == 3600 => (secs, used) = (5400, used + 3),
        ["and", rest @ ..] | rest => {
            let joined = usize::from(w.get(used) == Some(&"and"));
            if let Some((n, k)) = number(rest) {
                if let Some(u) = unit(rest.get(k)).filter(|u| *u < 3600 && secs >= 3600) {
                    (secs, used) = (secs + n * u, used + joined + k + 1);
                }
            }
        }
    }
    (secs > 0 && secs <= 7 * 24 * 3600).then_some((secs, used))
}

/// A length the timer and reminder grammars read: "90 seconds", "15 minutes".
pub(super) fn spoken_length(secs: u32) -> String {
    let (n, unit) = if secs % 60 == 0 { (secs / 60, "minute") } else { (secs, "second") };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// A clock time at the start of `w` ("6:30 pm", "half past six", "five thirty in the morning", "noon"), written with
/// digits, and the words used. A bare number is no clock time unless `sure` ("at 5", "after seven").
pub(super) fn clock(w: &[&str], sure: bool) -> Option<(String, usize)> {
    match w {
        ["noon", ..] => return Some(("12 pm".into(), 1)),
        ["midnight", ..] => return Some(("12 am".into(), 1)),
        _ => {}
    }
    let hour_ok = |h: u32| (1..=12).contains(&h);
    let mut certain = sure;
    // half past six, quarter to seven, ten past five
    let (h, m, used) = match w {
        ["half", "past", rest @ ..] => (number(rest).filter(|(h, _)| hour_ok(*h))?.0, 30, 3),
        ["quarter", "past", rest @ ..] => (number(rest).filter(|(h, _)| hour_ok(*h))?.0, 15, 3),
        ["quarter", "to", rest @ ..] => (before(number(rest).filter(|(h, _)| hour_ok(*h))?.0), 45, 3),
        _ => {
            let first = *w.first()?;
            if let Some((n, "am" | "pm" | "a.m" | "p.m")) = first.split_at_checked(first.len().saturating_sub(2)).filter(|(n, _)| !n.is_empty()) {
                // "5pm", "5:30am"
                return n.replace(':', "").parse::<u32>().is_ok().then(|| (format!("{n} {}", &first[n.len()..]), 1));
            }
            if let Some((h, m)) = first.split_once(':').or_else(|| first.split_once('.')) {
                let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok().filter(|_| m.len() == 2)?);
                if h > 23 || m > 59 {
                    return None;
                }
                certain = true;
                (h, m, 1)
            } else {
                let (h, k) = number(w).filter(|(h, _)| hour_ok(*h))?;
                match number(&w[k..]) {
                    // "five thirty", "7 15"
                    Some((m, j)) if (10..60).contains(&m) => {
                        certain |= first.parse::<u32>().is_err() && m % 5 == 0;
                        (h, m, k + j)
                    }
                    _ => (h, 0, k),
                }
            }
        }
    };
    certain |= matches!(w.first(), Some(&("half" | "quarter")));
    let mut used = used;
    if matches!(w.get(used), Some(&("o'clock" | "oclock" | "baje"))) {
        certain = true;
        used += 1;
    }
    let mut part = "";
    match &w[used..] {
        ["am" | "a.m", ..] => (part, used) = (" am", used + 1),
        ["pm" | "p.m", ..] => (part, used) = (" pm", used + 1),
        ["in", "the", "morning", ..] => (part, used) = (" am", used + 3),
        ["in", "the", "afternoon" | "evening", ..] => (part, used) = (" pm", used + 3),
        ["at", "night", ..] => (part, used) = (if (1..5).contains(&h) { " am" } else { " pm" }, used + 2),
        _ => {}
    }
    if !(certain || !part.is_empty()) || (h > 12 && !part.is_empty()) {
        return None;
    }
    let time = if m == 0 && h <= 12 { h.to_string() } else { format!("{h}:{m:02}") };
    Some((format!("{time}{part}"), used))
}

fn before(h: u32) -> u32 {
    if h == 1 { 12 } else { h - 1 }
}

pub(super) const WEEKDAYS: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// What a sentence says about the time, and its other words.
#[derive(Debug, Default, PartialEq)]
pub(super) struct When<'a> {
    /// "in 30 minutes"
    pub(super) wait: Option<u32>,
    /// "6:30 pm"
    pub(super) clock: Option<String>,
    /// "today", "tomorrow", "tonight", "friday"
    pub(super) day: Option<&'a str>,
    /// a part of the day without a clock time: "in the evening"
    pub(super) part: Option<&'static str>,
    pub(super) rest: Vec<&'a str>,
}

impl When<'_> {
    pub(super) fn any(&self) -> bool {
        self.wait.is_some() || self.clock.is_some() || self.day.is_some() || self.part.is_some()
    }

    /// "tomorrow at 9 am", "in 30 minutes", "tomorrow in the evening": what goes behind "remind me to ...".
    pub(super) fn said(&self) -> String {
        if let Some(secs) = self.wait {
            return format!("in {}", spoken_length(secs));
        }
        let mut out = match self.day {
            Some(d) if WEEKDAYS.contains(&d) => format!("on {d}"),
            Some(d) => d.to_string(),
            None => String::new(),
        };
        if let Some(c) = &self.clock {
            out += &format!(" at {c}");
        } else if let Some(p) = self.part {
            out += &format!(" in the {p}");
        }
        out.trim().to_string()
    }
}

/// "subah 6 baje", "5 baje ka": the time with "am" or "pm" where the word for the part of the day says it.
fn baje(t: &[&str]) -> Option<(String, usize)> {
    let half = match t[0] {
        "subah" | "savere" => " am",
        "shaam" | "sham" | "dopahar" | "raat" => " pm",
        _ => "",
    };
    let mut k = usize::from(!half.is_empty());
    k += usize::from(k == 1 && matches!(t.get(k), Some(&("ko" | "ke" | "me" | "mein"))));
    let (hour, used) = clock(&t[k..], true).filter(|(_, used)| t[k + used - 1] == "baje")?;
    let small = usize::from(matches!(t.get(k + used), Some(&("ka" | "ki" | "ke" | "ko" | "pe" | "par"))));
    Some((format!("{hour}{half}"), k + used + small))
}

/// Take the time out of a sentence, wherever it stands. The first of each kind counts; a second one leaves the sentence
/// alone (None), because then it is not clear which one was meant.
pub(super) fn split<'a>(w: &[&'a str]) -> Option<When<'a>> {
    let mut out = When::default();
    let mut i = 0;
    while i < w.len() {
        let t = &w[i..];
        // "exactly at 5", "only at 5"
        let wait = match t {
            ["in" | "after" | "within", rest @ ..] => {
                let skip = usize::from(matches!(rest.first(), Some(&("about" | "around" | "just"))));
                length(&rest[skip..]).map(|(s, k)| (s, k + 1 + skip))
            }
            _ => length(t).filter(|(_, k)| matches!(t.get(*k), Some(&("later" | "from")))).map(|(s, k)| (s, if t.get(k + 1) == Some(&"now") { k + 2 } else { k + 1 })),
        };
        if let Some((secs, k)) = wait {
            if out.wait.replace(secs).is_some() {
                return None;
            }
            i += k;
            continue;
        }
        // "subah 6 baje ka", "shaam ko 5 baje": six in the morning, five in the evening
        if let Some((half, k)) = baje(t) {
            if out.clock.replace(half).is_some() {
                return None;
            }
            i += k;
            continue;
        }
        let lead = usize::from(matches!(t[0], "at" | "by" | "around" | "before" | "for" | "on"));
        if let Some((c, k)) = clock(&t[lead..], lead == 1 && t[0] != "for" && t[0] != "on").filter(|(_, k)| !counts_something(&t[lead + k..])) {
            if out.clock.replace(c).is_some() {
                return None;
            }
            i += lead + k;
            i += usize::from(matches!(w.get(i), Some(&("sharp" | "exactly" | "exact"))));
            continue;
        }
        let day = match t {
            ["for" | "on" | "by", d @ ("today" | "tomorrow" | "tonight"), ..] => Some((*d, 2)),
            [d @ ("today" | "tomorrow" | "tonight"), ..] => Some((*d, 1)),
            ["for" | "on" | "this" | "coming" | "next" | "by", d, ..] if WEEKDAYS.contains(d) => Some((*d, 2)),
            [d, ..] if WEEKDAYS.contains(d) => Some((*d, 1)),
            // "kal subah 9 baje"
            ["kal", ..] if w.contains(&"baje") => Some(("tomorrow", 1)),
            ["aaj", ..] if w.contains(&"baje") => Some(("today", 1)),
            _ => None,
        };
        if let Some((d, k)) = day {
            if out.day.is_some_and(|had| had != d) {
                return None;
            }
            out.day = Some(d);
            i += k;
            continue;
        }
        let part = match t {
            ["in" | "by" | "for", "the", p, ..] => day_part(p).map(|p| (p, 3)),
            ["this", p, ..] => day_part(p).map(|p| (p, 2)),
            [p, ..] if out.day.is_some() && i > 0 && w[i - 1] == out.day.unwrap_or("") => day_part(p).map(|p| (p, 1)),
            _ => None,
        };
        if let Some((p, k)) = part {
            out.part = Some(p);
            i += k;
            continue;
        }
        out.rest.push(w[i]);
        i += 1;
    }
    // "at seven in the evening", "tomorrow morning at 8": the part of the day belongs to the clock time
    if let (Some(c), Some(p)) = (&out.clock, out.part) {
        if !c.contains('m') {
            out.clock = Some(format!("{c} {}", if p == "morning" { "am" } else { "pm" }));
        }
        out.part = None;
    }
    if out.day == Some("tonight") && out.clock.as_ref().is_some_and(|c| !c.contains('m')) {
        out.clock = out.clock.map(|c| format!("{c} pm"));
    }
    (!(out.wait.is_some() && out.clock.is_some())).then_some(out)
}

fn day_part(w: &str) -> Option<&'static str> {
    ["morning", "afternoon", "evening", "night"].into_iter().find(|p| *p == w)
}

/// "at 5 places", "7 up": a number that counts something is no clock time.
fn counts_something(after: &[&str]) -> bool {
    matches!(after.first(), Some(&("percent" | "people" | "times" | "places" | "places," | "rupees" | "items" | "minutes" | "minute" | "hours" | "hour" | "seconds" | "days" | "kg" | "km")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<&str> {
        s.split(' ').collect()
    }

    #[test]
    fn clock_times_are_written_with_digits() {
        for (said, want) in [
            ("half past six", "6:30"), ("quarter to seven", "6:45"), ("quarter to one", "12:45"), ("seven pm", "7 pm"), ("five thirty in the morning", "5:30 am"),
            ("5:30 am", "5:30 am"), ("5pm", "5 pm"), ("8 o'clock", "8"), ("two thirty pm", "2:30 pm"), ("noon", "12 pm"), ("six in the evening", "6 pm"), ("7 15 am", "7:15 am"),
        ] {
            assert_eq!(clock(&w(said), false).map(|c| c.0).as_deref(), Some(want), "{said}");
        }
        for none in ["5", "seven", "five places", "13 pm", "monday", "25:10"] {
            assert_eq!(clock(&w(none), false), None, "{none}");
        }
        assert_eq!(clock(&w("5"), true).map(|c| c.0).as_deref(), Some("5"));
    }

    #[test]
    fn lengths() {
        for (said, secs) in [
            ("ten minutes", 600), ("half an hour", 1800), ("an hour", 3600), ("one hour and a half", 5400), ("1 hour 20 minutes", 4800), ("twenty five mins", 1500), ("90 seconds", 90),
        ] {
            assert_eq!(length(&w(said)), Some((secs, w(said).len())), "{said}");
        }
        assert_eq!(length(&w("ten people")), None);
        assert_eq!(spoken_length(90), "90 seconds");
        assert_eq!(spoken_length(3600), "60 minutes");
    }

    #[test]
    fn the_time_is_found_anywhere_and_only_once() {
        let t = split(&w("tomorrow at 9 am call the client")).unwrap();
        assert_eq!((t.said().as_str(), t.rest.join(" ").as_str()), ("tomorrow at 9 am", "call the client"));
        let t = split(&w("call mom after half an hour")).unwrap();
        assert_eq!((t.said().as_str(), t.rest.join(" ").as_str()), ("in 30 minutes", "call mom"));
        let t = split(&w("pay rent at seven in the evening")).unwrap();
        assert_eq!(t.said(), "at 7 pm");
        let t = split(&w("book 5 tickets tonight at 9")).unwrap();
        assert_eq!((t.said().as_str(), t.rest.join(" ").as_str()), ("tonight at 9 pm", "book 5 tickets"));
        assert_eq!(split(&w("call at 5 pm or at 6 pm")), None);
    }
}
