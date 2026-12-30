//! Source positions and error messages.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn to(self, o: Span) -> Span {
        Span { start: self.start.min(o.start), end: self.end.max(o.end) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagnostic {
    pub severity: Severity,
    pub span: Span,
    pub message: String,
    /// Extra lines, such as the counterexample of a failed proof.
    pub notes: Vec<String>,
    pub help: Option<String>,
    /// Only because a `size` was split too coarsely. A finer proof may succeed.
    pub too_coarse: bool,
}

impl Diagnostic {
    pub fn error(span: Span, message: impl Into<String>) -> Self {
        Self { severity: Severity::Error, span, message: message.into(), notes: vec![], help: None, too_coarse: false }
    }
    pub fn warning(span: Span, message: impl Into<String>) -> Self {
        Self { severity: Severity::Warning, ..Self::error(span, message) }
    }
    pub fn note(mut self, n: impl Into<String>) -> Self {
        self.notes.push(n.into());
        self
    }
    pub fn help(mut self, h: impl Into<String>) -> Self {
        self.help = Some(h.into());
        self
    }

    /// Renders the message with the source line it points at.
    pub fn render(&self, file: &str, src: &str) -> String {
        let (line, col) = line_col(src, self.span.start);
        let text = src.lines().nth(line).unwrap_or("");
        let kind = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let on_line = src.get(self.span.start..self.span.end).unwrap_or("");
        let width = on_line.lines().next().unwrap_or("").chars().count().max(1);
        let gutter = " ".repeat((line + 1).to_string().len());
        let mut out = format!(
            "{kind}: {}\n{gutter}--> {file}:{}:{}\n{gutter} |\n{} | {text}\n{gutter} | {}{}\n",
            self.message,
            line + 1,
            col + 1,
            line + 1,
            " ".repeat(col),
            "^".repeat(width),
        );
        for n in &self.notes {
            out.push_str(&format!("{gutter} = {n}\n"));
        }
        if let Some(h) = &self.help {
            out.push_str(&format!("{gutter} = help: {h}\n"));
        }
        out
    }
}

/// Zero-based line and column (in characters) of a byte offset.
pub fn line_col(src: &str, offset: usize) -> (usize, usize) {
    let mut offset = offset.min(src.len());
    while !src.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &src[..offset];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[start..].chars().count())
}

/// The closest name to a misspelled one, if any is close enough to suggest.
pub fn closest<'a>(name: &str, options: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    options
        .map(|o| (distance(name, o), o))
        .filter(|(d, o)| *d <= 1 + (o.chars().count() + 1) / 4)
        .min_by_key(|(d, _)| *d)
        .map(|(_, o)| o)
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (diag + usize::from(ca != *cb)).min(row[j] + 1).min(row[j + 1] + 1);
            diag = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}
