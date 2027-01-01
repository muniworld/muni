use crate::ast::*;
use crate::diag::{closest, Diagnostic, Span};
use crate::intent::{Domain, IntentState};
use crate::lexer::{lex, Tok};
use crate::units::{self, RATIO};

type R<T> = Result<T, Diagnostic>;

const ITEMS: &[&str] = &[
    "state", "intent", "tick", "confidence", "sense", "var", "start", "action", "reflex",
    "fallback", "perceive", "symbol", "invariant", "goal", "guard", "use", "relation",
];
const TOP: &[&str] = &["const", "agent", "part", "team"];
const TOP_WANTED: &str = "`agent`, `team`, `part` or `const`";
/// Items that belong to an agent and not to a part of it.
const AGENT_ONLY: &[&str] = &["state", "intent", "tick", "confidence", "symbol", "use"];
/// Words that cannot be used as the first part of a name.
const RESERVED: &[&str] = &[
    "agent", "const", "state", "intent", "confidence", "sense", "var", "start", "action", "reflex",
    "fallback", "perceive", "symbol", "invariant", "goal", "when", "intend", "assert", "prefer",
    "requires", "and", "is", "in", "drift", "from", "guard", "part", "use",
];
const COMPARISON: &str = "a comparison such as `>=`";
/// Bounds recursion, so that hostile input cannot overflow the stack.
const MAX_DEPTH: usize = 64;
/// Bounds how many operators can be chained, for the same reason.
const MAX_CHAIN: usize = 100;
/// More messages than this at once help nobody.
pub(crate) const MAX_ERRORS: usize = 8;

/// Parses a file. After a mistake it goes on with the next item, so that one run shows
/// the mistakes of several items.
pub fn parse(src: &str) -> Result<File, Vec<Diagnostic>> {
    let mut p = Parser { src, toks: lex(src)?, pos: 0, depth: 0, in_assert: false, errors: vec![] };
    let mut file = File::default();
    while *p.peek() != Tok::Eof {
        let start = p.pos;
        if let Err(e) = p.top(&mut file) {
            p.errors.push(e);
            p.skip_from(start, TOP);
        }
        if p.errors.len() >= MAX_ERRORS {
            break;
        }
    }
    p.errors.truncate(MAX_ERRORS);
    if p.errors.is_empty() { Ok(file) } else { Err(p.errors) }
}

fn example(domain: Domain) -> &'static str {
    match domain {
        Domain::Observed => "observed.assessing",
        Domain::Reflex => "reflex.hold",
        _ => "aligned.careful",
    }
}
/// `observed.seeing, observed.hearing` and so on.
fn states(domain: Domain) -> String {
    let all = IntentState::all().filter(|s| s.domain() == domain);
    all.map(|s| s.to_string()).collect::<Vec<_>>().join(", ")
}

/// Whether a name can start with this word.
fn is_free_name(t: &Tok) -> bool {
    matches!(t, Tok::Ident(w) if !RESERVED.contains(&w.as_str()))
}

struct Parser<'a> {
    src: &'a str,
    toks: Vec<(Tok, Span)>,
    pos: usize,
    depth: usize,
    /// Only invariants look back. Anywhere else `last` is a name like any other.
    in_assert: bool,
    errors: Vec<Diagnostic>,
}

impl Parser<'_> {
    /// One `const`, `agent`, `part` or `team`.
    fn top(&mut self, file: &mut File) -> R<()> {
        if self.eat_word("const") {
            let name = self.simple_name("a name for the constant")?;
            let ty = if self.eat(":") { Some(self.simple_name("a type")?) } else { None };
            self.expect("=")?;
            let value = self.expr()?;
            if self.at("..") {
                return Err(self.unexpected(TOP_WANTED)
                    .help("a constant is one value. Write two constants, and the range where it is used"));
            }
            file.consts.push(Const { name, ty, value });
        } else if self.eat_word("agent") {
            file.agents.push(self.agent()?);
        } else if self.at_word("part") {
            let start = self.bump().1;
            let part = self.part(start)?;
            file.parts.push(part);
        } else if self.eat_word("team") {
            file.teams.push(self.team()?);
        } else {
            let d = self.unexpected(TOP_WANTED);
            let inside = matches!(self.peek(), Tok::Ident(w) if ITEMS.contains(&w.as_str()));
            return Err(if inside && d.help.is_none() {
                d.help("this belongs inside `agent Name { ... }`. Look for a missing `agent`, or for a `}` that comes too early")
            } else {
                d
            });
        }
        Ok(())
    }

    /// The column of a token that is the first on its line.
    fn first_on_line(&self, at: usize) -> Option<usize> {
        let start = self.toks[at].1.start;
        let from = if at == 0 { 0 } else { self.toks[at - 1].1.end };
        let line = self.src[from..start].rfind('\n').map(|i| from + i + 1);
        line.or((at == 0).then_some(0)).map(|line| start - line)
    }
    /// Goes on after a mistake in the item that began at `start`: with the next line that is
    /// not further in than the item and that begins with one of `words`, or with a `}` that
    /// is further out.
    fn skip_from(&mut self, start: usize, words: &[&str]) {
        (self.depth, self.in_assert) = (0, false);
        let column = (0..=start).rev().find_map(|i| self.first_on_line(i)).unwrap_or(0);
        self.pos = self.pos.max(start + 1).min(self.toks.len() - 1);
        while *self.peek() != Tok::Eof {
            if let Some(c) = self.first_on_line(self.pos) {
                let is_item = matches!(self.peek(), Tok::Ident(w) if words.contains(&w.as_str()));
                if c <= column && is_item || c < column && self.at("}") {
                    return;
                }
            }
            self.bump();
        }
    }
    /// The items up to a `}`.
    fn items(&mut self, one: fn(&mut Self) -> R<Item>) -> R<Vec<(Item, Span)>> {
        let mut items = vec![];
        let before = self.errors.len();
        while !self.at("}") {
            let (start, from) = (self.span(), self.pos);
            match one(self) {
                Ok(item) => items.push((item, start.to(self.prev_span()))),
                Err(e) => {
                    self.errors.push(e);
                    if *self.peek() == Tok::Eof || self.errors.len() >= MAX_ERRORS {
                        self.pos = self.toks.len() - 1;
                        return Ok(items);
                    }
                    self.skip_from(from, ITEMS);
                }
            }
            // The missing `}` at the end would be a result of the mistake above.
            if *self.peek() == Tok::Eof && self.errors.len() > before {
                return Ok(items);
            }
        }
        Ok(items)
    }
    /// The `}` of an agent or a part. After a mistake the file may have ended.
    fn close(&mut self) -> R<Span> {
        if *self.peek() == Tok::Eof && !self.errors.is_empty() { Ok(self.span()) } else { self.expect("}") }
    }

    fn peek(&self) -> &Tok {
        &self.toks[self.pos].0
    }
    fn span(&self) -> Span {
        self.toks[self.pos].1
    }
    fn prev_span(&self) -> Span {
        self.toks[self.pos.saturating_sub(1)].1
    }
    fn bump(&mut self) -> (Tok, Span) {
        let t = self.toks[self.pos].clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        t
    }
    fn at(&self, sym: &str) -> bool {
        matches!(self.peek(), Tok::Sym(s) if *s == sym)
    }
    fn at_word(&self, w: &str) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s == w)
    }
    fn eat(&mut self, sym: &str) -> bool {
        let hit = self.at(sym);
        if hit {
            self.bump();
        }
        hit
    }
    fn eat_word(&mut self, w: &str) -> bool {
        let hit = self.at_word(w);
        if hit {
            self.bump();
        }
        hit
    }
    fn unexpected(&self, wanted: &str) -> Diagnostic {
        let d = Diagnostic::error(self.span(), format!("expected {wanted}, found {}", self.peek().describe()));
        let after_last = self.pos > 0 && matches!(&self.toks[self.pos - 1].0, Tok::Ident(w) if w == "last");
        if after_last && is_free_name(self.peek()) {
            return d.help("`last` goes back one tick, and it can only be used in an `invariant`");
        }
        match self.hint(wanted) {
            Some(h) => d.help(h),
            None => d,
        }
    }
    /// What people and models who know other languages often mean here.
    fn hint(&self, wanted: &str) -> Option<String> {
        let prev = &self.toks[self.pos.saturating_sub(1)].0;
        let compares = wanted == COMPARISON;
        Some(match self.peek() {
            Tok::Ident(w) if matches!(prev, Tok::Number(_, RATIO)) && units::unit(w).is_some() => {
                format!("a unit follows its number without a space, as in `1{w}`")
            }
            Tok::Ident(w) if w == "or" => {
                "there is no `or`. Write one `action`, `reflex`, `when` or `assert` for each case".into()
            }
            Tok::Ident(w) if w == "not" => "there is no `not`. Write the opposite comparison, such as `<` for `>=`".into(),
            Tok::Ident(w) if w == "is" && compares => {
                "`is sensed with \"...\"` is only for a `when` in `perceive`. Here compare numbers, as in `gap >= 2m`. If a reading is missing, the last fallback runs by itself".into()
            }
            Tok::Sym("=") if compares => "`==` compares. `=` only sets a `var` in an action".into(),
            Tok::Ident(w) if w == "requires" && wanted == "`{`" => "say `requires` once, and join its conditions with `and`".into(),
            Tok::Ident(w) if w == "requires" && wanted == "a quantity" => "`requires` comes before the `{`".into(),
            Tok::Ident(w) if w == "missing" => "if a reading is missing, the last fallback runs by itself".into(),
            Tok::Ident(w) if w == "intent" && wanted == "`intend`" => "the word is `intend`".into(),
            Tok::Ident(w) if w == "and" && wanted == "`intend`" => "write one `intend` after the other, without `and`".into(),
            Tok::Ident(w) if w == "and" && wanted == "`assert`" => "write one `assert` for each claim".into(),
            Tok::Sym(">=" | "<=" | ">" | "<" | "==") if wanted == "`assert`" => "compare two sides at a time, with one `assert` for each".into(),
            _ if compares && matches!(prev, Tok::Ident(w) if w == "true") => {
                "leave the condition out if it is always true".into()
            }
            _ if compares => "a condition has two sides, as in `gap >= 2m`".into(),
            Tok::Sym(">=" | "<=" | ">" | "<" | "==") if wanted == "`)`" => {
                "parentheses are only for arithmetic. Write conditions without them, and join them with `and`".into()
            }
            _ => return None,
        })
    }
    fn expect(&mut self, sym: &str) -> R<Span> {
        if self.at(sym) {
            Ok(self.bump().1)
        } else {
            Err(self.unexpected(&format!("`{sym}`")))
        }
    }
    fn expect_word(&mut self, w: &str) -> R<()> {
        if self.eat_word(w) {
            Ok(())
        } else {
            Err(self.unexpected(&format!("`{w}`")))
        }
    }

    fn word(&mut self, wanted: &str) -> R<Name> {
        match self.peek() {
            Tok::Ident(_) => {
                let (Tok::Ident(text), span) = self.bump() else { unreachable!() };
                Ok(Name { text, span })
            }
            _ => Err(self.unexpected(wanted)),
        }
    }
    fn simple_name(&mut self, wanted: &str) -> R<Name> {
        if matches!(self.peek(), Tok::Ident(s) if RESERVED.contains(&s.as_str())) {
            let d = self.unexpected(wanted);
            return Err(if d.help.is_some() { d } else { d.help("this word is reserved, so pick another name") });
        }
        self.word(wanted)
    }
    /// `human.stress`
    fn path(&mut self, wanted: &str) -> R<Name> {
        let mut n = self.simple_name(wanted)?;
        while self.eat(".") {
            let part = self.word("a name after `.`")?;
            n.text = format!("{}.{}", n.text, part.text);
            n.span = n.span.to(part.span);
        }
        Ok(n)
    }
    /// A quantity: `human.stress` or `distance(self, human)`.
    fn quantity(&mut self) -> R<Name> {
        let mut n = self.path("a quantity")?;
        let function = ["abs", "min", "max"].contains(&n.text.as_str());
        if function && self.at("(") && !self.names_follow() {
            return Err(Diagnostic::error(n.span, format!("there is no function `{}`", n.text))
                .help("write one comparison for each side, as in `assert x <= 5m` and `assert x >= -5m`"));
        }
        if self.eat("(") {
            let mut parts = vec![];
            while !self.at(")") {
                parts.push(self.path("a name")?.text);
                if !self.eat(",") {
                    break;
                }
            }
            let end = self.expect(")")?;
            n.text = format!("{}({})", n.text, parts.join(", "));
            n.span = n.span.to(end);
        }
        Ok(n)
    }
    /// `aligned.careful`. `reflex` is also a keyword, so this accepts any word.
    fn intent_state(&mut self, domain: Domain) -> R<Name> {
        let a = self.word("an intent such as `aligned.careful`")?;
        if !self.at(".") {
            let known = IntentState::all().find(|s| s.name() == a.text);
            let d = Diagnostic::error(a.span, format!("expected two parts such as `{}`, found `{}`", example(domain), a.text));
            return Err(match known {
                Some(s) => d.help(format!("write `{s}`")),
                None => d.help(format!("write one of: {}", states(domain))),
            });
        }
        self.expect(".")?;
        let b = self.word("a state name")?;
        Ok(Name { text: format!("{}.{}", a.text, b.text), span: a.span.to(b.span) })
    }

    /// `up` and `down` are only special here, and only in front of a size. They stay
    /// free as names, so `drift up` still means a constant that is called `up`.
    /// How far a reading can be off, as in `give or take 2cm`.
    fn give_or_take(&mut self) -> R<Option<Expr>> {
        if !self.eat_word("give") {
            return Ok(None);
        }
        self.expect_word("or")?;
        self.expect_word("take")?;
        Ok(Some(self.expr()?))
    }
    fn drift(&mut self) -> R<Option<Drift>> {
        let start = self.span();
        if !self.eat_word("drift") {
            return Ok(None);
        }
        let (mut up, mut down) = (None, None);
        while self.at_direction() {
            let is_up = self.at_word("up");
            let span = self.span();
            self.bump();
            let side = if is_up { &mut up } else { &mut down };
            if side.is_some() {
                return Err(Diagnostic::error(span, format!("`{}` is said twice", if is_up { "up" } else { "down" })));
            }
            *side = Some(self.expr()?);
        }
        if up.is_none() && down.is_none() {
            let both = self.expr()?;
            (up, down) = (Some(both.clone()), Some(both));
        }
        let when = if self.eat_word("when") { self.compares()? } else { vec![] };
        let ended = match self.peek() {
            Tok::Ident(w) => w == "and" || w == "per",
            Tok::Number(..) => true,
            _ => false,
        };
        if ended {
            return Err(self.unexpected("an agent item")
                .help("write a drift as `drift 5cm`, `drift up 5cm` or `drift up 5cm down 2cm`"));
        }
        Ok(Some(Drift { up, down, when, span: start.to(self.prev_span()) }))
    }
    fn at_direction(&self) -> bool {
        let after = |n: usize| self.toks.get(self.pos + n).map(|t| &t.0);
        (self.at_word("up") || self.at_word("down"))
            && match after(1) {
                Some(Tok::Number(..)) => true,
                Some(Tok::Sym(s)) => *s == "(",
                // The next line can begin with a word that is not reserved.
                Some(Tok::Ident(w)) if w == "tick" => !matches!(after(2), Some(Tok::Sym(":"))),
                Some(Tok::Ident(w)) if w == "relation" => !after(2).is_some_and(is_free_name),
                Some(Tok::Ident(w)) => w != "link" && !RESERVED.contains(&w.as_str()),
                _ => false,
            }
    }

    fn expr(&mut self) -> R<Expr> {
        let mut e = self.term()?;
        let mut chained = 0;
        while self.at("+") || self.at("-") {
            chained = self.chain(chained)?;
            let op = if self.eat("+") { '+' } else { self.bump(); '-' };
            e = Expr::Bin(Box::new(e), op, Box::new(self.term()?));
        }
        Ok(e)
    }
    fn term(&mut self) -> R<Expr> {
        let mut e = self.factor()?;
        let mut chained = 0;
        while self.at("*") || self.at("/") {
            chained = self.chain(chained)?;
            let op = if self.eat("*") { '*' } else { self.bump(); '/' };
            e = Expr::Bin(Box::new(e), op, Box::new(self.factor()?));
        }
        Ok(e)
    }
    fn chain(&self, n: usize) -> R<usize> {
        if n < MAX_CHAIN {
            Ok(n + 1)
        } else {
            Err(Diagnostic::error(self.span(), "this expression is too long"))
        }
    }
    fn factor(&mut self) -> R<Expr> {
        if self.depth >= MAX_DEPTH {
            return Err(Diagnostic::error(self.span(), "this expression is nested too deeply"));
        }
        self.depth += 1;
        let r = self.factor_inner();
        self.depth -= 1;
        r
    }
    fn factor_inner(&mut self) -> R<Expr> {
        let start = self.span();
        if let Tok::Number(v, d) = *self.peek() {
            self.bump();
            return Ok(Expr::Number(v, d, start));
        }
        if self.eat("-") {
            let e = self.factor()?;
            let span = start.to(e.span());
            return Ok(Expr::Neg(Box::new(e), span));
        }
        if self.eat("(") {
            let e = self.expr()?;
            self.expect(")")?;
            return Ok(e);
        }
        if self.in_assert && self.at_word("last") && self.toks.get(self.pos + 1).is_some_and(|t| is_free_name(&t.0)) {
            self.bump();
            let name = self.quantity()?;
            let span = start.to(name.span);
            return Ok(Expr::Last(Box::new(Expr::Ref(name)), span));
        }
        if self.in_assert && self.at_waves() {
            return self.waves();
        }
        if matches!(self.peek(), Tok::Ident(_)) {
            return Ok(Expr::Ref(self.quantity()?));
        }
        Err(self.unexpected("a value"))
    }

    /// Whether only names stand in the parentheses that begin after this token, as in
    /// `distance(self, human)`.
    fn names_follow(&self) -> bool {
        let inside = self.toks[self.pos + 1..].iter().map(|t| &t.0).take_while(|t| **t != Tok::Sym(")"));
        inside.take(MAX_CHAIN).all(|t| matches!(t, Tok::Ident(_) | Tok::Sym("." | ",")))
    }

    /// `size(a, b)` is a name like `distance(self, human)`. Anything else in the
    /// parentheses was an error before `size` had a meaning.
    fn at_waves(&self) -> bool {
        if !self.at_word("size") || !matches!(self.toks.get(self.pos + 1), Some((Tok::Sym("("), _))) {
            return false;
        }
        let mut was_name = false;
        for (t, _) in &self.toks[self.pos + 2..] {
            match t {
                Tok::Sym(")") => return false,
                Tok::Sym("." | ",") => was_name = false,
                Tok::Ident(_) if !was_name => was_name = true,
                _ => return true,
            }
        }
        false
    }
    fn waves(&mut self) -> R<Expr> {
        let start = self.bump().1;
        self.expect("(")?;
        let mut waves = vec![];
        loop {
            let strength = self.term()?;
            let at = if self.eat_word("at") {
                let from = self.expr_until_wave()?;
                let to = if self.eat("..") { Some(self.expr_until_wave()?) } else { None };
                Some((from, to))
            } else {
                None
            };
            waves.push(Wave { strength, at });
            if waves.len() > MAX_CHAIN {
                return Err(Diagnostic::error(self.span(), "this expression is too long"));
            }
            if !self.eat("+") {
                break;
            }
        }
        let end = self.expect(")")?;
        Ok(Expr::Size(waves, start.to(end)))
    }
    /// A phase. After a `+` comes the next wave, so a sum needs parentheses.
    fn expr_until_wave(&mut self) -> R<Expr> {
        self.term()
    }

    fn compare(&mut self) -> R<Compare> {
        let left = self.expr()?;
        self.compare_rest(left)
    }
    fn compare_rest(&mut self, left: Expr) -> R<Compare> {
        let op = match self.peek() {
            Tok::Sym(">=") => RelOp::Ge,
            Tok::Sym(">") => RelOp::Gt,
            Tok::Sym("<=") => RelOp::Le,
            Tok::Sym("<") => RelOp::Lt,
            Tok::Sym("==") => RelOp::Eq,
            _ if self.asks_for_a_reading() => {
                return Err(self.unexpected(COMPARISON)
                    .help("`is sensed` can only stand in the `requires` of a `reflex`. Everything else waits while a reading is missing"));
            }
            _ => return Err(self.unexpected(COMPARISON)),
        };
        self.bump();
        Ok(Compare { left, op, right: self.expr()?, text: None })
    }
    fn compares(&mut self) -> R<Vec<Compare>> {
        let mut v = vec![self.compare()?];
        while self.eat_word("and") {
            v.push(self.compare()?);
        }
        Ok(v)
    }
    /// Comparisons, and the names before each `is sensed`.
    fn requires(&mut self, reflex: bool) -> R<(Vec<Compare>, Vec<Name>)> {
        let (mut compares, mut sensed) = (vec![], vec![]);
        loop {
            let left = self.expr()?;
            if self.asks_for_a_reading() {
                let Expr::Ref(name) = left else {
                    return Err(Diagnostic::error(left.span(), "expected the name of a sensed quantity")
                        .help("ask about one reading at a time, as in `gap is sensed and speed is sensed`"));
                };
                if !reflex {
                    return Err(self.unexpected(COMPARISON)
                        .help("only a `reflex` can ask that. An `action` never runs while a reading is missing"));
                }
                self.bump();
                self.bump();
                sensed.push(name);
            } else {
                compares.push(self.compare_rest(left)?);
            }
            if !self.eat_word("and") {
                return Ok((compares, sensed));
            }
        }
    }
    fn asks_for_a_reading(&self) -> bool {
        let follows = |n: usize, word: &str| matches!(self.toks.get(self.pos + n), Some((Tok::Ident(w), _)) if w == word);
        // `is sensed with "..."` is a cue.
        self.at_word("is") && follows(1, "sensed") && !follows(2, "with")
    }
    fn range(&mut self) -> R<Range> {
        let lo = self.expr()?;
        self.expect("..")?;
        Ok(Range { lo, hi: self.expr()? })
    }

    fn agent(&mut self) -> R<Agent> {
        let name = self.simple_name("a name for the agent")?;
        self.expect("{")?;
        let items = self.items(Self::item)?;
        let close = self.close()?;
        Ok(Agent { name, items, close })
    }

    fn team(&mut self) -> R<Team> {
        let name = self.simple_name("a name for the team")?;
        let mut team = Team { name, members: vec![], links: vec![], start: vec![], invariants: vec![] };
        self.expect("{")?;
        while !self.eat("}") {
            let start = self.span();
            if self.eat_word("agent") {
                let name = self.simple_name("a name for this member")?;
                self.expect(":")?;
                team.members.push((name, self.simple_name("the name of an agent")?));
            } else if self.eat_word("link") {
                let mut ends = vec![self.quantity()?];
                self.expect("=")?;
                ends.push(self.quantity()?);
                while self.eat("=") {
                    ends.push(self.quantity()?);
                }
                let drift = self.drift()?;
                if let Some(c) = drift.as_ref().and_then(|d| d.when.first()) {
                    return Err(Diagnostic::error(c.span(), "the `drift` of a `link` cannot depend on the situation"));
                }
                team.links.push(Link { ends, drift, span: start.to(self.prev_span()) });
            } else if self.at_word("start") || self.at_word("invariant") {
                match self.item()? {
                    Item::Start(c) => team.start.extend(c),
                    Item::Invariant { name, asserts } => team.invariants.push((name, asserts)),
                    _ => {}
                }
            } else {
                return Err(self.unexpected("`agent`, `link`, `start`, `invariant` or `}`"));
            }
        }
        Ok(team)
    }

    fn part(&mut self, start: Span) -> R<Part> {
        let name = self.simple_name("a name for the part")?;
        let mut params: Vec<PartParam> = vec![];
        if self.eat("(") {
            while !self.at(")") {
                let name = self.simple_name("a parameter name")?;
                if name.text == "tick" || params.iter().any(|p| p.name.text == name.text) {
                    return Err(Diagnostic::error(name.span, format!("`{}` is defined twice", name.text)));
                }
                self.expect(":")?;
                let ty = self.simple_name("a type such as `length`, or `name`")?;
                let default = if self.eat("=") { Some(self.expr()?) } else { None };
                params.push(PartParam { name, ty, default });
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(")")?;
        }
        self.expect("{")?;
        let items = self.items(Self::part_item)?;
        let end = self.close()?;
        Ok(Part { name, params, items, span: start.to(end) })
    }

    fn part_item(&mut self) -> R<Item> {
        if let Some(w) = AGENT_ONLY.iter().find(|w| self.at_word(w)) {
            return Err(Diagnostic::error(self.span(), format!("a part cannot contain `{w}`"))
                .help("write it in the agent that uses the part"));
        }
        self.item()
    }
    /// How to declare this, with the type of the first number that follows.
    fn declaration(&self, word: &str, name: &str) -> String {
        let dim = self.toks[self.pos..].iter().take(4).find_map(|(t, _)| match t {
            Tok::Number(_, dim) => Some(*dim),
            _ => None,
        });
        let first = if word == "var" { " = 0m" } else { "" };
        match units::type_names().find(|t| dim.is_some() && units::type_named(t) == dim) {
            Some(t) => format!("say what it measures, as in `{word} {name}: {t} in ...`"),
            None => format!("say what it measures, as in `{word} {name}: length in 0m..5m{first}`"),
        }
    }
    /// The name in a `sense` or a `var`.
    fn declared(&mut self, word: &str) -> R<Name> {
        let first = self.peek().clone();
        let bracket = matches!(self.toks.get(self.pos + 1), Some((Tok::Sym("("), _)));
        self.quantity().map_err(|e| match first {
            Tok::Ident(name) if bracket => e.help(self.declaration(word, &name)),
            _ => e,
        })
    }
    fn quantity_type(&mut self, word: &str, name: &Name) -> R<Name> {
        if !self.at(":") {
            return Err(self.unexpected("`:`").help(self.declaration(word, &name.text)));
        }
        self.expect(":")?;
        self.simple_name("a type such as `length`")
    }
    fn item(&mut self) -> R<Item> {
        let start = self.span();
        let Tok::Ident(word) = self.peek().clone() else {
            return Err(self.unexpected("an agent item or `}`"));
        };
        if !ITEMS.contains(&word.as_str()) {
            let d = self.unexpected("an agent item");
            if d.help.is_some() {
                return Err(d);
            }
            return Err(match closest(&word, ITEMS.iter().copied()) {
                Some(c) => d.help(format!("did you mean `{c}`?")),
                None => d.help(format!("an agent can contain: {}", ITEMS.join(", "))),
            });
        }
        self.bump();
        Ok(match word.as_str() {
            "state" | "intent" => {
                self.expect(":")?;
                let n = self.intent_state(if word == "state" { Domain::Observed } else { Domain::Aligned })?;
                if word == "state" { Item::State(n) } else { Item::Intent(n) }
            }
            "tick" => {
                self.expect(":")?;
                Item::Tick(self.expr()?)
            }
            "confidence" => {
                self.expect(":")?;
                Item::Confidence(self.expr()?)
            }
            "sense" => {
                let name = self.declared(&word)?;
                let ty = self.quantity_type(&word, &name)?;
                self.expect_word("in")?;
                let range = self.range()?;
                let error = self.give_or_take()?;
                let late = if self.eat_word("late") { Some(self.expr()?) } else { None };
                let mut drift = vec![];
                while let Some(d) = self.drift()? {
                    drift.push(d);
                }
                if self.at_word("give") {
                    return Err(self.unexpected("an agent item or `}`").help(match error {
                        None if late.is_some() && drift.is_empty() => "write how far a reading can be off before how late it is, as in `give or take 2cm late 300ms`",
                        None => "write how far a reading can be off before the `drift`, as in `give or take 2cm drift 3cm`",
                        Some(_) => "how far a reading can be off is said once",
                    }));
                }
                if self.at_word("late") {
                    return Err(self.unexpected("an agent item or `}`").help(match late {
                        None => "write how long a sensor takes before the `drift`, as in `late 300ms drift 3cm`",
                        Some(_) => "how late a sensor is is said once",
                    }));
                }
                if self.at("=") {
                    return Err(self.unexpected("an agent item or `}`")
                        .help("a `sense` is measured, so it has no first value. Write `start when` for what is true at the beginning"));
                }
                Item::Sense { name, ty, range, error, late, drift }
            }
            "var" => {
                let name = self.declared(&word)?;
                let ty = self.quantity_type(&word, &name)?;
                let range = if self.eat_word("in") { Some(self.range()?) } else { None };
                if self.at_word("drift") {
                    return Err(self.unexpected("`=`").help("only a `sense` has a `drift`. A `var` changes only when an action changes it"));
                }
                if !self.at("=") {
                    return Err(self.unexpected("`=`").help("a `var` needs a first value at the end, as in `= 0`"));
                }
                self.expect("=")?;
                Item::Var { name, ty, range, init: self.expr()? }
            }
            "start" => {
                self.expect_word("when")?;
                Item::Start(self.compares()?)
            }
            "guard" => Item::Guard(self.compares()?),
            "use" => {
                let path = self.path("a part such as `std.space.keep_distance`")?;
                let mut args = vec![];
                if self.eat("(") {
                    while !self.at(")") {
                        let name = self.simple_name("the name of a parameter")?;
                        self.expect("=")?;
                        args.push((name, self.expr()?));
                        if !self.eat(",") {
                            break;
                        }
                    }
                    self.expect(")")?;
                }
                Item::Use { path, args }
            }
            "action" | "reflex" => {
                let name = self.simple_name("a name for the action")?;
                let mut params = vec![];
                if self.eat("(") {
                    while !self.at(")") {
                        let name = self.simple_name("a parameter name")?;
                        self.expect(":")?;
                        let ty = self.simple_name("a type such as `length`")?;
                        self.expect_word("in")?;
                        params.push(Param { name, ty, range: self.range()? });
                        if !self.eat(",") {
                            break;
                        }
                    }
                    self.expect(")")?;
                }
                let intent = if self.eat(":") {
                    Some(self.intent_state(if word == "reflex" { Domain::Reflex } else { Domain::Aligned })?)
                } else { None };
                let (requires, sensed) = if self.eat_word("requires") { self.requires(word == "reflex")? } else { (vec![], vec![]) };
                if self.at_word("else") {
                    return Err(self.unexpected("`{`").help("what runs next is listed in one `fallback`, as in `fallback retreat else wait`"));
                }
                self.expect("{")?;
                let mut effects = vec![];
                while !self.at("}") {
                    let called = matches!(self.toks.get(self.pos + 1), Some((Tok::Sym("("), _)));
                    let only_changes = "an action changes quantities, as in `speed -= 1m/s`. It cannot call another action";
                    let target = self.quantity().map_err(|e| if called { e.help(only_changes) } else { e })?;
                    let op = match self.peek() {
                        Tok::Sym("=") => EffectOp::Set,
                        Tok::Sym("+=") => EffectOp::Add,
                        Tok::Sym("-=") => EffectOp::Sub,
                        _ => {
                            let d = self.unexpected("`=`, `+=` or `-=`");
                            return Err(if called { d.help(only_changes) } else { d });
                        }
                    };
                    self.bump();
                    effects.push(Effect { target, op, value: self.expr()? });
                }
                self.expect("}")?;
                Item::Action { reflex: word == "reflex", name, params, intent, requires, sensed, effects }
            }
            "fallback" => {
                let mut names = vec![self.simple_name("the name of a reflex")?];
                // No item starts with `else`, so it does not have to be reserved.
                while self.eat_word("else") {
                    names.push(self.simple_name("the name of a reflex")?);
                }
                if self.at("(") {
                    return Err(self.unexpected("an agent item or `}`")
                        .help("a `fallback` only names reflexes, without parentheses, as in `fallback retreat else wait`"));
                }
                Item::Fallback(names)
            }
            "perceive" => {
                let name = self.simple_name("a name for this block")?;
                Item::Perceive { name, rules: self.rules()? }
            }
            "symbol" => {
                let name = self.simple_name("a name for the symbol")?;
                let trials = if self.eat_word("from") {
                    let n = match *self.peek() {
                        Tok::Number(v, RATIO) if v.denom() == 1 => u64::try_from(v.numer()).ok(),
                        _ => None,
                    };
                    let n = n.ok_or_else(|| self.unexpected("a whole number of trials"))?;
                    self.bump();
                    self.expect_word("trials")?;
                    Some(n)
                } else {
                    None
                };
                let rules = self.rules()?;
                Item::Symbol { name, trials, rules, span: start.to(self.prev_span()) }
            }
            "invariant" => {
                let name = self.simple_name("a name for the invariant")?;
                self.expect("{")?;
                let mut asserts = vec![];
                while !self.at("}") {
                    self.expect_word("assert")?;
                    self.in_assert = true;
                    let claim = self.compare()?;
                    let when = if self.eat_word("when") { self.compares()? } else { vec![] };
                    self.in_assert = false;
                    asserts.push(Assert { claim, when });
                }
                self.expect("}")?;
                Item::Invariant { name, asserts }
            }
            "relation" => {
                let name = self.simple_name("a name for the relation")?;
                self.expect("{")?;
                let mut assumes = vec![];
                while !self.at("}") {
                    if self.at_word("assert") {
                        return Err(self.unexpected("`assume`")
                            .help("a `relation` is assumed about the world. What the agent promises belongs in an `invariant`"));
                    }
                    self.expect_word("assume")?;
                    let claim = self.compare()?;
                    let when = if self.eat_word("when") { self.compares()? } else { vec![] };
                    assumes.push(Assert { claim, when });
                }
                self.expect("}")?;
                Item::Relation { name, assumes }
            }
            _ => {
                let name = self.simple_name("a name for the goal")?;
                self.expect("{")?;
                let mut prefers = vec![];
                while !self.at("}") {
                    self.expect_word("prefer")?;
                    prefers.push(self.compare()?);
                }
                self.expect("}")?;
                Item::Goal { name, prefers }
            }
        })
    }

    fn rules(&mut self) -> R<Vec<When>> {
        self.expect("{")?;
        let mut rules = vec![];
        while !self.at("}") {
            let start = self.span();
            self.expect_word("when")?;
            let mut triggers = vec![self.trigger()?];
            while self.eat_word("and") {
                triggers.push(self.trigger()?);
            }
            self.expect("{")?;
            let mut intends = vec![];
            while !self.at("}") {
                self.expect_word("intend")?;
                intends.push(self.intend()?);
            }
            let end = self.expect("}")?;
            rules.push(When { triggers, intends, span: start.to(end) });
        }
        self.expect("}")?;
        Ok(rules)
    }

    fn trigger(&mut self) -> R<Trigger> {
        let left = self.expr()?;
        if !self.at_word("is") {
            return Ok(Trigger::Compare(self.compare_rest(left)?));
        }
        let span = left.span();
        let Expr::Ref(signal) = left else {
            return Err(Diagnostic::error(span, "only a single sensed quantity can be `sensed with` a cue"));
        };
        self.bump();
        self.expect_word("sensed")?;
        self.expect_word("with")?;
        let Tok::Str(phrase) = self.peek().clone() else {
            return Err(self.unexpected("a cue in quotes"));
        };
        let end = self.bump().1;
        Ok(Trigger::Cue { signal, phrase, span: span.to(end) })
    }

    fn intend(&mut self) -> R<Intend> {
        let first = self.simple_name("an action to intend")?;
        let (manner, action) = if self.eat(".") {
            (Some(first), self.simple_name("an action to intend")?)
        } else {
            (None, first)
        };
        let mut about = None;
        let args = if self.eat("(") {
            let mut v = vec![];
            while !self.at(")") {
                if self.at_about() {
                    let span = self.bump().1;
                    if about.is_some() {
                        return Err(Diagnostic::error(span, "only one amount can be `about` a value")
                            .help("say exactly what the others are, so that it is clear which one gives way"));
                    }
                    about = Some((v.len(), span));
                }
                v.push(self.expr()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(")")?;
            // `yield_space()` leaves the amount to the intuition layer.
            if v.is_empty() { None } else { Some(v) }
        } else {
            None
        };
        Ok(Intend { manner, action, args, about })
    }
    /// `about` is only special in front of a value. It stays free as a name, so
    /// `about - 1m` still means a constant that is called `about`.
    fn at_about(&self) -> bool {
        let next = self.toks.get(self.pos + 1).map(|t| &t.0);
        self.at_word("about") && matches!(next, Some(Tok::Number(..) | Tok::Sym("(") | Tok::Ident(_)))
    }
}
