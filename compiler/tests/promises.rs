//! What RFC 0004 promises to programs and engines. If one of these fails, the
//! change is one that others can notice, so read the RFC before changing the test.

use muni_compiler::library::MODULES;
use muni_compiler::{parser, IntentState};

const LANGUAGE: &str = include_str!("../../spec/language.md");
const LIBRARY: &str = include_str!("../../spec/standard-library.md");
const GUIDE: &str = include_str!("../../spec/writing-muni.md");
const CHANGES: &str = include_str!("../../CHANGELOG.md");

#[test]
fn the_list_of_intent_states_is_the_one_in_the_specification() {
    let (_, section) = LANGUAGE.split_once("## Intent states").unwrap();
    let section = section.split("\n## ").next().unwrap();
    let written: Vec<&str> = section.lines().filter(|l| l.starts_with("| `")).collect();
    let real: Vec<String> = IntentState::all().map(|i| format!("| `{i}` | {} |", i.meaning())).collect();
    assert_eq!(written, real);
}

#[test]
fn the_parameters_of_the_library_are_the_ones_in_the_specification() {
    let (_, section) = LIBRARY.split_once("## Parameters").unwrap();
    for (module, src) in MODULES {
        for p in parser::parse(src).unwrap().parts {
            let start = format!("| `{}` | ", p.name.text);
            let row = section.lines().find(|l| l.starts_with(&start)).unwrap_or_else(|| panic!("std.{module}: {start}"));
            let row = row[start.len()..].trim_end_matches(" |");
            // Defaults are written as in the source: `nearest: length = 0.8m`.
            let real: Vec<String> = (p.params.iter())
                .map(|x| match &x.default {
                    None => format!("`{}`", x.name.text),
                    Some(d) => format!("`{}` {}", x.name.text, &src[d.span().start..d.span().end]),
                })
                .collect();
            assert_eq!(row, real.join(", "));
        }
    }
}

/// Agents that are shown in the manual have to work.
#[test]
fn the_agents_in_the_manual_are_proved() {
    let mut found = 0;
    let rfc = include_str!("../../rfcs/0003-parts-and-the-standard-library.md");
    for text in [LANGUAGE, LIBRARY, GUIDE, rfc, include_str!("../../README.md"), include_str!("../../site/about.md"), include_str!("../../site/ko.md")] {
        for block in text.split("```muni\n").skip(1).filter_map(|b| b.split("```").next()) {
            if block.contains("agent ") {
                // The team in the manual uses the agent of an example.
                let garage = include_str!("../../examples/garage.muni");
                let charger = garage.split("\nteam ").next().unwrap_or_default();
                let block = &if block.starts_with("team ") { format!("{charger}\n{block}") } else { block.to_string() };
                let r = muni_compiler::check(block);
                let why: String = r.diagnostics.iter().map(|d| d.render("manual", block)).collect();
                assert!(r.is_proved(), "{why}");
                found += 1;
            }
        }
    }
    assert!(found >= 5, "only {found} agents were found");
}

/// Coding AIs rely on this table. If a message became clearer, change the table too.
#[test]
fn the_common_mistakes_in_the_guide_give_the_messages_shown_there() {
    let program = GUIDE.split("```muni\n").nth(1).unwrap().split("```").next().unwrap();
    let (_, section) = GUIDE.split_once("## Common mistakes").unwrap();
    let rows = section.split("\n## ").next().unwrap().lines().filter(|l| l.starts_with("| `"));
    let mut found = 0;
    for row in rows {
        let cells: Vec<&str> = row.split(" | ").map(|c| c.trim_start_matches("| ").trim_matches('`').trim()).collect();
        let [wrong, right, message, _] = cells[..] else { panic!("{row}") };
        // Trimming takes the backtick at the end of a message with it.
        let message = message.trim_matches('`');
        assert!(program.contains(right), "the program does not contain {right}");
        let r = muni_compiler::check(&program.replacen(right, wrong, 1));
        let said: Vec<&str> = r.diagnostics.iter().map(|d| d.message.as_str()).collect();
        assert!(!r.is_proved() && said.iter().any(|m| m.trim_matches('`') == message || m.contains(message)), "{wrong}: {said:?}");
        found += 1;
    }
    assert!(found >= 20, "only {found} mistakes were found");
}

#[test]
fn this_version_is_in_the_change_log() {
    assert!(CHANGES.contains(concat!("\n## ", env!("CARGO_PKG_VERSION"), "\n")));
}
