//! "Work out 365 times 24" in a calculator: which buttons that takes, and what has to stand in the display. NEXUS knows the
//! answer itself, so a display that shows something else is never called done.

use super::sentence::Token;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sum {
    a: String,
    op: char,
    b: String,
    pub result: f64,
}

/// The result is always finite.
impl Eq for Sum {}

impl Sum {
    /// "15 percent of 2400" is worked out as 0.15 times 2400.
    pub(crate) fn percent(&self) -> String {
        self.a.parse::<f64>().map(|a| plain(a * 100.0)).unwrap_or_default()
    }
}

fn number(t: &Token) -> Option<String> {
    let plain = t.text.replace(',', "");
    let digits = !plain.is_empty() && plain.len() <= 12 && plain.chars().all(|c| c.is_ascii_digit() || c == '.') && plain.starts_with(|c: char| c.is_ascii_digit()) && !plain.ends_with('.');
    (digits && plain.parse::<f64>().is_ok()).then_some(plain)
}

/// "365 times 24", "multiply 48 by 12", "subtract 5 from 20". `None` for everything that is more than that.
pub(crate) fn read(clause: &[Token]) -> Option<Sum> {
    let (verb, mut rest) = clause.split_first()?;
    if verb.is(&["work"]) {
        rest = rest.strip_prefix(&[Token::word("out")][..])?;
    }
    let asked = verb.is(&["work", "calculate", "find", "type", "enter", "do"]);
    // "15 percent of 2400"
    if let ([p, percent, of, rest @ ..], true) = (rest, asked) {
        if let ([b], true) = (rest, percent.is(&["percent", "%"]) && of.is(&["of"])) {
            let (p, b) = (number(p)?.parse::<f64>().ok()?, number(b)?);
            let whole = b.parse::<f64>().ok()?;
            return Some(Sum { a: plain(p / 100.0), op: '*', b, result: p / 100.0 * whole });
        }
    }
    let (a, op, b) = match rest {
        [a, op, b] if asked => (a, op.text.as_str(), b),
        [a, op, by, b] if asked && op.is(&["multiplied", "divided"]) && by.is(&["by"]) => (a, op.text.as_str(), b),
        [a, by, b] if verb.is(&["multiply", "divide"]) && by.is(&["by"]) => (a, verb.low.as_str(), b),
        [a, and, b] if verb.is(&["add"]) && and.is(&["and", "to"]) => (a, "plus", b),
        [b, from, a] if verb.is(&["subtract"]) && from.is(&["from"]) => (a, "minus", b),
        _ => return None,
    };
    let op = match op.to_lowercase().as_str() {
        "times" | "x" | "*" | "×" | "multiply" | "multiplied" => '*',
        "plus" | "+" => '+',
        "minus" | "-" => '-',
        "by" | "over" | "/" | "÷" | "divide" | "divided" => '/',
        _ => return None,
    };
    let (a, b) = (number(a)?, number(b)?);
    let (x, y): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
    let result = match op {
        '*' => x * y,
        '+' => x + y,
        '-' => x - y,
        _ => x / y,
    };
    result.is_finite().then_some(Sum { a, op, b, result })
}

/// No more places than a calculator shows.
fn plain(v: f64) -> String {
    format!("{v:.10}").trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Sum {
    pub(crate) fn describe(&self) -> String {
        format!("{} {} {} is {}", self.a, self.op, self.b, self.answer())
    }

    pub(crate) fn answer(&self) -> String {
        plain(self.result)
    }

    /// "Display is 8,760"
    pub(crate) fn stands_in(&self, shown: &str) -> bool {
        shown.split_whitespace().filter_map(|w| w.trim_end_matches('.').replace(',', "").replace('\u{2212}', "-").parse::<f64>().ok()).any(|v| (v - self.result).abs() <= self.result.abs() * 1e-9)
    }

    /// The names of the buttons, one after another. Each has several, by program.
    pub(crate) fn buttons(&self) -> Vec<&'static [&'static str]> {
        let digit = |c: char| -> &'static [&'static str] {
            match c {
                '0' => &["zero", "0"],
                '1' => &["one", "1"],
                '2' => &["two", "2"],
                '3' => &["three", "3"],
                '4' => &["four", "4"],
                '5' => &["five", "5"],
                '6' => &["six", "6"],
                '7' => &["seven", "7"],
                '8' => &["eight", "8"],
                '9' => &["nine", "9"],
                _ => &["decimal separator", "decimal", "point", "."],
            }
        };
        let op: &'static [&'static str] = match self.op {
            '*' => &["multiply by", "multiply", "times", "×", "*"],
            '+' => &["plus", "add", "+"],
            '-' => &["minus", "subtract", "-"],
            _ => &["divide by", "divide", "÷", "/"],
        };
        let mut all: Vec<&'static [&'static str]> = self.a.chars().map(digit).collect();
        all.push(op);
        all.extend(self.b.chars().map(digit));
        all.push(&["equals", "equal", "="]);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task_loop::sentence::tokens;

    #[test]
    fn sums_are_read_and_worked_out() {
        for (said, answer) in [
            ("work out 365 times 24", "8760"),
            ("multiply 48 by 12", "576"),
            ("divide 7 by 2", "3.5"),
            ("calculate 1,200 plus 35", "1235"),
            ("subtract 5 from 20", "15"),
            ("calculate 10 divided by 4", "2.5"),
            ("work out 15 percent of 2400", "360"),
            ("calculate 7 percent of 250", "17.5"),
        ] {
            assert_eq!(read(&tokens(said)).map(|s| s.answer()).as_deref(), Some(answer), "{said}");
        }
        for other in ["work out a plan", "divide 7 by 0", "add milk and bread", "multiply 4 by 5 and 6", "calculate my tax"] {
            assert_eq!(read(&tokens(other)), None, "{other}");
        }
        let s = read(&tokens("work out 365 times 24")).unwrap();
        assert!(s.stands_in("Display is 8,760") && !s.stands_in("Display is 876") && !s.stands_in("365 × 24="));
        assert_eq!(s.buttons().len(), 7);
    }
}
