use crate::diag::{closest, Diagnostic, Span};
use crate::parser::MAX_ERRORS;
use crate::rational::Rat;
use crate::units::{self, Dim};

#[derive(Clone, PartialEq, Debug)]
pub enum Tok {
    Ident(String),
    Number(Rat, Dim),
    Str(String),
    Sym(&'static str),
    Eof,
}

impl Tok {
    pub fn describe(&self) -> String {
        match self {
            Tok::Ident(s) => format!("`{s}`"),
            Tok::Number(..) => "a number".into(),
            Tok::Str(_) => "a text".into(),
            Tok::Sym(s) => format!("`{s}`"),
            Tok::Eof => "the end of the file".into(),
        }
    }
}

// Longer symbols first.
const SYMBOLS: &[&str] = &[
    "..", "+=", "-=", "==", ">=", "<=", "{", "}", "(", ")", ":", ",", ".", "+", "-", "*", "/", "=",
    ">", "<",
];

pub fn lex(src: &str) -> Result<Vec<(Tok, Span)>, Vec<Diagnostic>> {
    let bytes = src.as_bytes();
    let run = |mut i: usize| {
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        i
    };
    let mut out = Vec::new();
    // Each kind of mistake is shown once. A file often has the same one on many lines.
    let mut errors: Vec<Diagnostic> = vec![];
    let mut wrong = |d: Diagnostic| {
        if errors.len() < MAX_ERRORS && !errors.iter().any(|e| e.message == d.message) {
            errors.push(d);
        }
    };
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if src[i..].starts_with("//") {
            i = src[i..].find('\n').map_or(bytes.len(), |n| i + n);
            continue;
        }
        if c.is_ascii_digit() {
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            // `0..1` is a range, so a dot only belongs to the number before a digit.
            if bytes.get(i) == Some(&b'.') && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let span = Span { start, end: i };
            let value = Rat::parse_decimal(&src[start..i]).unwrap_or_else(|| {
                wrong(Diagnostic::error(span, "this number is too large or too precise"));
                Rat::ZERO
            });
            let unit_start = i;
            i = if bytes.get(i) == Some(&b'%') { i + 1 } else { run(i) };
            // `1m/s` is one unit, but `1m/x` is a division.
            if i > unit_start && bytes.get(i) == Some(&b'/') {
                let end = run(i + 1);
                if end > i + 1 && units::unit(&src[unit_start..end]).is_some() {
                    i = end;
                }
            }
            let (value, dim) = if i == unit_start {
                (value, units::RATIO)
            } else {
                let name = &src[unit_start..i];
                let span = Span { start: unit_start, end: i };
                match units::unit(name) {
                    Some((scale, dim)) => match value.mul(scale) {
                        Some(v) => (v, dim),
                        None => {
                            wrong(Diagnostic::error(span, "this number is too large"));
                            (Rat::ZERO, dim)
                        }
                    },
                    None => {
                        let d = Diagnostic::error(span, format!("unknown unit `{name}`"));
                        wrong(match closest(name, units::unit_names()) {
                            Some(c) => d.help(format!("did you mean `{c}`?")),
                            None => d.help("leave the unit out to count things: a number without one is a `ratio`"),
                        });
                        (value, units::RATIO)
                    }
                }
            };
            out.push((Tok::Number(value, dim), Span { start, end: i }));
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            i = run(i);
            out.push((Tok::Ident(src[start..i].to_string()), Span { start, end: i }));
            continue;
        }
        if c == b'"' {
            let rest = &src[i + 1..];
            let end = rest.find(['"', '\n']);
            match end {
                Some(n) if rest.as_bytes()[n] == b'"' => {
                    i += n + 2;
                    out.push((Tok::Str(rest[..n].to_string()), Span { start, end: i }));
                    continue;
                }
                _ => {
                    let end = end.map_or(src.len(), |n| i + 1 + n);
                    wrong(Diagnostic::error(Span { start, end }, "this text has no closing quote"));
                    i = end;
                    continue;
                }
            }
        }
        if let Some(s) = SYMBOLS.iter().find(|s| src[i..].starts_with(**s)) {
            i += s.len();
            out.push((Tok::Sym(s), Span { start, end: i }));
            continue;
        }
        let ch = src[i..].chars().next().unwrap_or('?');
        let span = Span { start, end: start + ch.len_utf8() };
        let d = Diagnostic::error(span, format!("unexpected character `{ch}`"));
        wrong(match ch {
            '!' => d.help("there is no `!`. Write the opposite comparison, such as `<` for `>=`"),
            '&' => d.help("join conditions with the word `and`"),
            '|' => d.help("there is no `or`. Write one `action`, `reflex`, `when` or `assert` for each case"),
            ';' => d.help("nothing ends with a `;`"),
            '°' => d.help("write the unit in plain letters, as in `20degC`"),
            _ => d,
        });
        i = span.end;
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    out.push((Tok::Eof, Span { start: src.len(), end: src.len() }));
    Ok(out)
}
