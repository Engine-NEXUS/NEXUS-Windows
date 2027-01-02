//! The parser for the test programs in this folder. A bare name counts as a project only when it is in the user's list,
//! so each program brings a made-up one: the real list of whoever runs the tests must neither help nor be read
//! (docs/changes/317). Call the parser only through here.

use nexus_lib::intent_parser::{self, ParseResult};

pub fn parse_deterministic(input: &str) -> Option<ParseResult> {
    static LIST: std::sync::Once = std::sync::Once::new();
    LIST.call_once(|| intent_parser::use_made_up_projects(&["zync", "servx"]));
    intent_parser::parse_deterministic(input)
}
