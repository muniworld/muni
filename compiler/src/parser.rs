use crate::ast::*;
use crate::diag::{closest, Diagnostic, Span};
use crate::lexer::{lex, Tok};
use crate::units::RATIO;

type R<T> = Result<T, Diagnostic>;

const ITEMS: &[&str] = &[
    "state", "intent", "tick", "confidence", "sense", "var", "start", "action", "reflex",
    "fallback", "perceive", "symbol", "invariant", "goal", "guard", "use", "relation",
];
/// Items that belong to an agent and not to a part of it.
const AGENT_ONLY: &[&str] = &["state", "intent", "tick", "confidence", "symbol", "use"];
/// Words that cannot be used as the first part of a name.
const RESERVED: &[&str] = &[
    "agent", "const", "state", "intent", "confidence", "sense", "var", "start", "action", "reflex",
    "fallback", "perceive", "symbol", "invariant", "goal", "when", "intend", "assert", "prefer",
    "requires", "and", "is", "in", "drift", "from", "guard", "part", "use",
];
/// Bounds recursion, so that hostile input cannot overflow the stack.
const MAX_DEPTH: usize = 64;
/// Bounds how many operators can be chained, for the same reason.
const MAX_CHAIN: usize = 100;

pub fn parse(src: &str) -> R<File> {
    let mut p = Parser { toks: lex(src)?, pos: 0, depth: 0, in_assert: false };
    let mut file = File::default();
    loop {
        if p.at_word("const") {
            p.bump();
            let name = p.simple_name("a name for the constant")?;
            let ty = if p.eat(":") { Some(p.simple_name("a type")?) } else { None };
            p.expect("=")?;
            file.consts.push(Const { name, ty, value: p.expr()? });
        } else if p.at_word("agent") {
            p.bump();
            file.agents.push(p.agent()?);
        } else if p.at_word("part") {
            let start = p.bump().1;
            let part = p.part(start)?;
            file.parts.push(part);
        } else if p.at_word("team") {
            p.bump();
            file.teams.push(p.team()?);
        } else if *p.peek() == Tok::Eof {
            return Ok(file);
        } else {
            return Err(p.unexpected("`agent`, `team`, `part` or `const`"));
        }
    }
}

/// Whether a name can start with this word.
fn is_free_name(t: &Tok) -> bool {
    matches!(t, Tok::Ident(w) if !RESERVED.contains(&w.as_str()))
}

struct Parser {
    toks: Vec<(Tok, Span)>,
    pos: usize,
    depth: usize,
    /// Only invariants look back. Anywhere else `last` is a name like any other.
    in_assert: bool,
}

impl Parser {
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
        d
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
            return Err(self.unexpected(wanted).help("this word is reserved, so pick another name"));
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
    fn intent_state(&mut self) -> R<Name> {
        let a = self.word("an intent such as `aligned.careful`")?;
        self.expect(".")?;
        let b = self.word("a state name")?;
        Ok(Name { text: format!("{}.{}", a.text, b.text), span: a.span.to(b.span) })
    }

    /// `up` and `down` are only special here, and only in front of a size. They stay
    /// free as names, so `drift up` still means a constant that is called `up`.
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
            _ => return Err(self.unexpected("a comparison such as `>=`")),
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
    fn range(&mut self) -> R<Range> {
        let lo = self.expr()?;
        self.expect("..")?;
        Ok(Range { lo, hi: self.expr()? })
    }

    fn agent(&mut self) -> R<Agent> {
        let name = self.simple_name("a name for the agent")?;
        self.expect("{")?;
        let mut items = vec![];
        while !self.at("}") {
            let start = self.span();
            let item = self.item()?;
            items.push((item, start.to(self.prev_span())));
        }
        let close = self.expect("}")?;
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
        let mut items = vec![];
        while !self.at("}") {
            let start = self.span();
            if let Some(w) = AGENT_ONLY.iter().find(|w| self.at_word(w)) {
                return Err(Diagnostic::error(start, format!("a part cannot contain `{w}`"))
                    .help("write it in the agent that uses the part"));
            }
            let item = self.item()?;
            items.push((item, start.to(self.prev_span())));
        }
        let end = self.expect("}")?;
        Ok(Part { name, params, items, span: start.to(end) })
    }

    fn item(&mut self) -> R<Item> {
        let start = self.span();
        let Tok::Ident(word) = self.peek().clone() else {
            return Err(self.unexpected("an agent item or `}`"));
        };
        if !ITEMS.contains(&word.as_str()) {
            let d = self.unexpected("an agent item");
            return Err(match closest(&word, ITEMS.iter().copied()) {
                Some(c) => d.help(format!("did you mean `{c}`?")),
                None => d.help(format!("an agent can contain: {}", ITEMS.join(", "))),
            });
        }
        self.bump();
        Ok(match word.as_str() {
            "state" | "intent" => {
                self.expect(":")?;
                let n = self.intent_state()?;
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
                let name = self.quantity()?;
                self.expect(":")?;
                let ty = self.simple_name("a type such as `length`")?;
                self.expect_word("in")?;
                let range = self.range()?;
                let mut drift = vec![];
                while let Some(d) = self.drift()? {
                    drift.push(d);
                }
                Item::Sense { name, ty, range, drift }
            }
            "var" => {
                let name = self.quantity()?;
                self.expect(":")?;
                let ty = self.simple_name("a type such as `length`")?;
                let range = if self.eat_word("in") { Some(self.range()?) } else { None };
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
                let intent = if self.eat(":") { Some(self.intent_state()?) } else { None };
                let requires = if self.eat_word("requires") { self.compares()? } else { vec![] };
                self.expect("{")?;
                let mut effects = vec![];
                while !self.at("}") {
                    let target = self.quantity()?;
                    let op = match self.peek() {
                        Tok::Sym("=") => EffectOp::Set,
                        Tok::Sym("+=") => EffectOp::Add,
                        Tok::Sym("-=") => EffectOp::Sub,
                        _ => return Err(self.unexpected("`=`, `+=` or `-=`")),
                    };
                    self.bump();
                    effects.push(Effect { target, op, value: self.expr()? });
                }
                self.expect("}")?;
                Item::Action { reflex: word == "reflex", name, params, intent, requires, effects }
            }
            "fallback" => {
                let mut names = vec![self.simple_name("the name of a reflex")?];
                // No item starts with `else`, so it does not have to be reserved.
                while self.eat_word("else") {
                    names.push(self.simple_name("the name of a reflex")?);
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
        let args = if self.eat("(") {
            let mut v = vec![];
            while !self.at(")") {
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
        Ok(Intend { manner, action, args })
    }
}
