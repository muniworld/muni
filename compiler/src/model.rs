//! A checked program: names resolved, units converted, expressions linear.

use crate::ast::{self, EffectOp, Item, Name, RelOp, Trigger};
use crate::diag::{closest, Diagnostic, Span};
use crate::intent::{Domain, IntentState, Manner};
use crate::linear::{Atom, Lin, Rel, Var};
use crate::parts;
use crate::rational::Rat;
use crate::team::{self, Team};
use crate::units::{self, Dim, RATIO};
use crate::waves::{self, Phase, Piece, Wave};
use std::collections::{BTreeMap, HashSet};

/// Each way in which several `fallback` lines can run together is proved on its own.
const MAX_FALLBACKS: usize = 100;

#[derive(Clone, Debug)]
pub struct Program {
    pub agents: Vec<Agent>,
    pub teams: Vec<Team>,
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub name: String,
    pub state: IntentState,
    pub intent: IntentState,
    /// A cue must match at least this well, from 0 to 1.
    pub confidence: Rat,
    /// The length of a tick in seconds, if the program says so.
    pub tick: Option<Rat>,
    pub quantities: Vec<Quantity>,
    pub start: Vec<Condition>,
    pub actions: Vec<Action>,
    pub fallback: Fallback,
    pub rules: Vec<Rule>,
    pub asserts: Vec<Assert>,
    /// What is assumed about how sensed quantities belong together.
    pub relations: Vec<Assert>,
    pub goals: Vec<Goal>,
    pub span: Span,
    /// Position of the closing brace, where new items can be added.
    pub close: Span,
}

/// What runs when nothing else may.
#[derive(Clone, Debug, Default)]
pub struct Fallback {
    /// One for each `fallback` line, with its reflexes in order. Each line picks one.
    pub lines: Vec<Vec<Turn>>,
    /// The action for every pick of one reflex per line. The last line changes fastest.
    pub together: Vec<usize>,
}

/// A reflex in the order of a `fallback`.
#[derive(Clone, Debug)]
pub struct Turn {
    pub reflex: usize,
    pub name: String,
    /// Without guards, because the fallback is not guarded.
    pub requires: Vec<Condition>,
    pub span: Span,
}

impl Fallback {
    /// The action to run. In each line this is the first reflex for which every
    /// condition is `true`, or else the last one.
    pub fn pick(&self, is_true: impl Fn(&Condition) -> bool) -> usize {
        let at = self.lines.iter().fold(0, |at, line| {
            let turn = line.iter().position(|t| t.requires.iter().all(&is_true));
            at * line.len() + turn.unwrap_or(line.len() - 1)
        });
        self.together[at]
    }
}

#[derive(Clone, Debug)]
pub struct Quantity {
    pub name: String,
    pub dim: Dim,
    pub kind: Kind,
    pub range: Option<(Rat, Rat)>,
    /// How far a reading can be off, in either direction. Zero for a `var`.
    pub error: Rat,
    /// How old what a sensor shows is on average, in ticks. `None` if it follows at once.
    pub late: Option<Rat>,
    /// More limits on the drift, each only in some situations.
    pub limits: Vec<Limit>,
    pub span: Span,
}

impl Quantity {
    /// How far below and above the first reading it can be, if the sensor is late. Before
    /// the agent starts only the drift moves it.
    pub fn at_rest(&self) -> Option<(Rat, Rat)> {
        let (Some(late), Some((lo, hi)), Kind::Sense { drift }) = (self.late, self.range, &self.kind) else {
            return Some((Rat::ZERO, Rat::ZERO));
        };
        let wide = hi.sub(lo)?;
        let far = |d: Option<Rat>| match d {
            _ if late.is_zero() => Some(self.error),
            Some(d) => d.mul(late.add(Rat::ONE)?)?.add(self.error),
            None => Some(wide),
        };
        let d = drift.unwrap_or(Drift { up: None, down: None });
        Some((far(d.down)?, far(d.up)?))
    }
}

/// A drift that applies only where all conditions were true at the beginning of the tick.
#[derive(Clone, Debug)]
pub struct Limit {
    pub drift: Drift,
    pub when: Vec<Condition>,
}

/// How far a quantity can move by itself in one tick. `None` means any distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drift {
    pub up: Option<Rat>,
    pub down: Option<Rat>,
}

#[derive(Clone, Debug)]
pub enum Kind {
    /// Read from the world. Without `drift` it can jump anywhere in its range.
    Sense { drift: Option<Drift> },
    /// Owned by the agent.
    Var { init: Rat },
}

#[derive(Clone, Debug)]
pub struct Condition {
    pub atom: Atom,
    pub text: String,
    pub span: Span,
    /// Set if it asks whether a reading is there. The atom is then true for every reading.
    pub sensed: Option<Sensed>,
}

/// What an `is sensed` is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensed {
    /// The quantity in the atom.
    This,
    /// Every reading, also those of the rest of a team.
    Everything,
}

impl Condition {
    pub fn rename(&self, f: impl Fn(Var) -> Var) -> Option<Condition> {
        Some(Condition { atom: self.atom.rename(f)?, text: self.text.clone(), span: self.span, sensed: self.sensed })
    }
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub dim: Dim,
    pub lo: Rat,
    pub hi: Rat,
}

#[derive(Clone, Debug)]
pub struct Action {
    pub name: String,
    pub intent: IntentState,
    pub params: Vec<Param>,
    pub requires: Vec<Condition>,
    pub effects: Vec<Effect>,
    pub span: Span,
}

impl Action {
    pub fn is_reflex(&self) -> bool {
        self.intent.domain() == Domain::Reflex
    }
}

/// All effects of an action read the values from before it.
#[derive(Clone, Debug)]
pub struct Effect {
    pub target: usize,
    /// Replaces the value if true, otherwise is added to it.
    pub set: bool,
    pub value: Lin,
}

#[derive(Clone, Debug)]
pub struct Rule {
    /// The `perceive` block or symbol that contains it.
    pub source: String,
    pub is_symbol: bool,
    pub triggers: Vec<RuleTrigger>,
    pub intends: Vec<Intend>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum RuleTrigger {
    When(Condition),
    Cue { quantity: usize, phrase: String },
}

#[derive(Clone, Debug)]
pub struct Intend {
    pub manner: Option<Manner>,
    pub action: usize,
    /// What the program asks for, or `None` if the intuition layer picks it.
    pub args: Option<Vec<Lin>>,
    /// The argument that may be the nearest allowed value instead.
    pub about: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Assert {
    pub invariant: String,
    pub claim: Condition,
    pub when: Vec<Condition>,
    /// Set if this is one of the claims about a `size`.
    pub piece: Option<Box<Piece>>,
}

#[derive(Clone, Debug)]
pub struct Goal {
    pub name: String,
    pub prefer: Vec<Condition>,
}

/// The text of a comparison. Its span leaves out parentheses at the ends, as in `(a - b) / 2 <= c`.
fn source_of(src: &str, span: Span) -> String {
    let (mut start, mut end) = (span.start, span.end);
    let count = |start: usize, end: usize, c: char| src[start..end].matches(c).count();
    while count(start, end, ')') > count(start, end, '(') {
        let Some(at) = src[..start].rfind('(') else { break };
        start = at;
    }
    while count(start, end, '(') > count(start, end, ')') {
        let Some(at) = src[end..].find(')') else { break };
        end += at + 1;
    }
    src[start..end].to_string()
}

/// A value with its dimension while an expression is being resolved.
struct Typed {
    lin: Lin,
    dim: Dim,
}

pub(crate) type R<T> = Result<T, Diagnostic>;

/// How `size` is split: how wide the sectors of a changing phase are, how far apart the
/// directions are then, and how far apart they are if all phases are known. In degrees.
pub(crate) const FINENESS: [(i64, i64, i64); 4] = [(30, 30, 20), (10, 15, 10), (5, 10, 5), (2, 5, 2)];

pub fn resolve(src: &str, file: &ast::File, fineness: usize) -> Result<Program, Vec<Diagnostic>> {
    let mut errors = vec![];
    let mut cx = Cx { src, consts: BTreeMap::new(), quantities: vec![], params: vec![], aliases: BTreeMap::new(), fineness };
    for c in &file.consts {
        if let Err(e) = cx.add_const(c) {
            errors.push(e);
        }
    }
    for (i, p) in file.parts.iter().enumerate() {
        if file.parts[..i].iter().any(|q| q.name.text == p.name.text) {
            errors.push(duplicate(&p.name));
        }
    }
    let mut agents: Vec<Agent> = vec![];
    for a in &file.agents {
        if agents.iter().any(|b| b.name == a.name.text) {
            errors.push(duplicate(&a.name));
        }
        // `tick` belongs to one agent, so each starts from the file's constants.
        let mut local = Cx { src, consts: cx.consts.clone(), quantities: vec![], params: vec![], aliases: BTreeMap::new(), fineness };
        let mut found = vec![];
        match local.agent(a, &file.parts, &mut found) {
            Ok(agent) => agents.push(agent),
            Err(e) => found.push(e),
        }
        parts::say_where(&mut found, a, &file.parts);
        errors.append(&mut found);
    }
    let mut teams: Vec<Team> = vec![];
    if errors.is_empty() {
        for t in &file.teams {
            if agents.iter().any(|a| a.name == t.name.text) || teams.iter().any(|o| o.name == t.name.text) {
                errors.push(duplicate(&t.name));
            }
            match team::resolve(src, t, &agents, &cx.consts, fineness) {
                Ok(team) => teams.push(team),
                Err(e) => errors.push(e),
            }
        }
    }
    if errors.is_empty() {
        Ok(Program { agents, teams })
    } else {
        Err(errors)
    }
}

pub(crate) struct Cx<'a> {
    pub src: &'a str,
    pub consts: BTreeMap<String, (Rat, Dim)>,
    pub quantities: Vec<Quantity>,
    pub params: Vec<Param>,
    /// Other names of quantities.
    pub aliases: BTreeMap<String, String>,
    /// An index into `FINENESS`.
    pub fineness: usize,
}

pub(crate) fn overflow(span: Span) -> Diagnostic {
    Diagnostic::error(span, "the numbers here are too large or too precise to handle exactly")
}
pub(crate) fn duplicate(n: &Name) -> Diagnostic {
    Diagnostic::error(n.span, format!("`{}` is defined twice", n.text))
}

impl Cx<'_> {
    fn add_const(&mut self, c: &ast::Const) -> R<()> {
        let (v, dim) = self.constant(&c.value)?;
        if let Some(ty) = &c.ty {
            expect_dim(dim, self.ty(ty)?, c.value.span())?;
        }
        if c.name.text == "tick" {
            return Err(Diagnostic::error(c.name.span, "`tick` is set inside an agent, as in `tick: 100ms`"));
        }
        match self.consts.insert(c.name.text.clone(), (v, dim)) {
            None => Ok(()),
            Some(_) => Err(duplicate(&c.name)),
        }
    }

    fn ty(&self, n: &Name) -> R<Dim> {
        units::type_named(&n.text).ok_or_else(|| {
            let d = Diagnostic::error(n.span, format!("unknown type `{}`", n.text));
            let of_unit = units::unit(&n.text).and_then(|(_, dim)| units::type_names().find(|t| units::type_named(t) == Some(dim)));
            if let Some(t) = of_unit {
                return d.help(format!("`{}` is a unit. Its type is `{t}`", n.text));
            }
            match closest(&n.text, units::type_names()) {
                Some(c) => d.help(format!("did you mean `{c}`?")),
                None => d.help(format!("the types are: {}", units::type_names().collect::<Vec<_>>().join(", "))),
            }
        })
    }

    fn find_quantity(&self, n: &Name) -> R<usize> {
        let name = self.aliases.get(&n.text).unwrap_or(&n.text);
        self.quantities.iter().position(|q| q.name == *name).ok_or_else(|| self.unknown(n))
    }
    fn unknown(&self, n: &Name) -> Diagnostic {
        let names = (self.quantities.iter().map(|q| q.name.as_str()))
            .chain(self.params.iter().map(|p| p.name.as_str()))
            .chain(self.consts.keys().map(String::as_str));
        let d = Diagnostic::error(n.span, format!("unknown name `{}`", n.text));
        match closest(&n.text, names) {
            _ if units::unit(&n.text).is_some() => d.help(format!(
                "`{0}` is a unit, and a unit belongs to a number, as in `1{0}`. To divide by it, write `/ 1{0}`", n.text
            )),
            _ if n.text == "tick" => d.help("say how long a tick is, as in `tick: 100ms`"),
            Some(c) => d.help(format!("did you mean `{c}`?")),
            None => d.help("declare it with `sense`, `var` or `const` first"),
        }
    }

    fn expr(&self, e: &ast::Expr) -> R<Typed> {
        let span = e.span();
        Ok(match e {
            ast::Expr::Number(v, dim, _) => Typed { lin: Lin::constant(*v), dim: *dim },
            ast::Expr::Ref(n) => {
                if let Some(i) = self.params.iter().position(|p| p.name == n.text) {
                    Typed { lin: Lin::var(Var::Param(i)), dim: self.params[i].dim }
                } else if let Some((v, dim)) = self.consts.get(&n.text) {
                    Typed { lin: Lin::constant(*v), dim: *dim }
                } else {
                    let i = self.find_quantity(n)?;
                    Typed { lin: Lin::var(Var::Now(i)), dim: self.quantities[i].dim }
                }
            }
            ast::Expr::Last(e, _) => {
                let t = self.expr(e)?;
                let Some(Var::Now(i)) = t.lin.terms.keys().next().copied() else {
                    return Err(Diagnostic::error(span, format!("`{e}` never changes, so it has no earlier value")));
                };
                Typed { lin: Lin::var(Var::Last(i)), dim: t.dim }
            }
            ast::Expr::Size(..) => {
                return Err(Diagnostic::error(span, "`size` has to stand alone")
                    .help("write it as in `assert size(a at 0deg + b at 120deg) <= 10A`"));
            }
            ast::Expr::Neg(e, _) => {
                let t = self.expr(e)?;
                Typed { lin: t.lin.scale(Rat::int(-1)).ok_or_else(|| overflow(span))?, dim: t.dim }
            }
            ast::Expr::Bin(a, op, b) => {
                let (l, r) = (self.expr(a)?, self.expr(b)?);
                match op {
                    '+' | '-' => {
                        expect_dim(r.dim, l.dim, b.span())?;
                        let sign = Rat::int(if *op == '+' { 1 } else { -1 });
                        let lin = l.lin.add_scaled(sign, &r.lin).ok_or_else(|| overflow(span))?;
                        Typed { lin, dim: l.dim }
                    }
                    '*' => {
                        let (k, x) = if l.lin.is_constant() {
                            (l.lin.constant, &r.lin)
                        } else if r.lin.is_constant() {
                            (r.lin.constant, &l.lin)
                        } else {
                            return Err(Diagnostic::error(span, "cannot multiply two changing values")
                                .help("one side must be a constant, which keeps every proof fast and exact"));
                        };
                        let lin = x.scale(k).ok_or_else(|| overflow(span))?;
                        Typed { lin, dim: l.dim.mul(r.dim).ok_or_else(|| overflow(span))? }
                    }
                    _ => {
                        if !r.lin.is_constant() {
                            return Err(Diagnostic::error(b.span(), "can only divide by a constant"));
                        }
                        if r.lin.constant.is_zero() {
                            return Err(Diagnostic::error(b.span(), "division by zero"));
                        }
                        let k = Rat::ONE.div(r.lin.constant).ok_or_else(|| overflow(span))?;
                        let lin = l.lin.scale(k).ok_or_else(|| overflow(span))?;
                        Typed { lin, dim: l.dim.div(r.dim).ok_or_else(|| overflow(span))? }
                    }
                }
            }
        })
    }

    fn constant(&self, e: &ast::Expr) -> R<(Rat, Dim)> {
        let t = self.expr(e)?;
        if t.lin.is_constant() {
            Ok((t.lin.constant, t.dim))
        } else {
            Err(Diagnostic::error(e.span(), "this must be a constant"))
        }
    }
    pub(crate) fn drift(&self, d: &ast::Drift, dim: Dim) -> R<Drift> {
        let size = |e: &Option<ast::Expr>| match e {
            None => Ok(None),
            Some(e) => match self.constant_of(e, dim)? {
                v if v.is_neg() => Err(Diagnostic::error(e.span(), "`drift` is a size, so it cannot be negative")
                    .help("name the direction instead, as in `drift down 5cm`")),
                v => Ok(Some(v)),
            },
        };
        Ok(Drift { up: size(&d.up)?, down: size(&d.down)? })
    }
    pub fn constant_of(&self, e: &ast::Expr, dim: Dim) -> R<Rat> {
        let (v, d) = self.constant(e)?;
        expect_dim(d, dim, e.span())?;
        Ok(v)
    }
    fn range(&self, r: &ast::Range, dim: Dim) -> R<(Rat, Rat)> {
        let (lo, hi) = (self.constant_of(&r.lo, dim)?, self.constant_of(&r.hi, dim)?);
        let span = r.lo.span().to(r.hi.span());
        if lo.checked_cmp(hi).ok_or_else(|| overflow(span))?.is_gt() {
            return Err(Diagnostic::error(span, "this range is empty: its start is above its end"));
        }
        Ok((lo, hi))
    }

    pub fn condition(&self, c: &ast::Compare) -> R<Condition> {
        let (l, r) = (self.expr(&c.left)?, self.expr(&c.right)?);
        expect_dim(r.dim, l.dim, c.right.span())?;
        let span = c.span();
        let (a, b, rel) = match c.op {
            RelOp::Ge => (&l, &r, Rel::Ge),
            RelOp::Gt => (&l, &r, Rel::Gt),
            RelOp::Le => (&r, &l, Rel::Ge),
            RelOp::Lt => (&r, &l, Rel::Gt),
            RelOp::Eq => (&l, &r, Rel::Eq),
        };
        let expr = a.lin.sub(&b.lin).ok_or_else(|| overflow(span))?;
        let text = c.text.clone().unwrap_or_else(|| source_of(self.src, span));
        Ok(Condition { atom: Atom::new(expr, rel), text, span, sensed: None })
    }
    /// `gap is sensed`. It is the same as a comparison with the lower end of the range:
    /// true for every possible reading, and not true without one.
    fn sensed(&self, n: &Name) -> R<Condition> {
        let text = format!("{} is sensed", n.text);
        if n.text == "everything" && !self.quantities.iter().any(|q| q.name == n.text) {
            return Ok(Condition { atom: Atom::new(Lin::default(), Rel::Ge), text, span: n.span, sensed: Some(Sensed::Everything) });
        }
        let i = self.find_quantity(n)?;
        let (Kind::Sense { .. }, Some((lo, _))) = (&self.quantities[i].kind, self.quantities[i].range) else {
            return Err(Diagnostic::error(n.span, format!("`{}` is a `var`, so its value is always there", n.text))
                .help("only a `sense` can be missing"));
        };
        let atom = Atom::ge(&Lin::var(Var::Now(i)), &Lin::constant(lo)).ok_or_else(|| overflow(n.span))?;
        Ok(Condition { atom, text, span: n.span, sensed: Some(Sensed::This) })
    }
    pub fn conditions(&self, cs: &[ast::Compare]) -> R<Vec<Condition>> {
        cs.iter().map(|c| self.condition(c)).collect()
    }

    /// An `assert`, which is several claims if it is about a `size`.
    pub fn asserted(&self, invariant: &str, a: &ast::Assert) -> R<Vec<Assert>> {
        let when = self.conditions(&a.when)?;
        let one = |claim, when, piece| Assert { invariant: invariant.to_string(), claim, when, piece };
        let ast::Expr::Size(waves, span) = &a.claim.left else {
            return Ok(vec![one(self.condition(&a.claim)?, when, None)]);
        };
        let rel = match a.claim.op {
            RelOp::Le => Rel::Ge,
            RelOp::Lt => Rel::Gt,
            _ => {
                return Err(Diagnostic::error(a.claim.span(), "only an upper limit can be proved for a `size`")
                    .help("write it as in `assert size(a at 0deg + b at 120deg) <= 10A`"));
            }
        };
        let limit = self.expr(&a.claim.right)?;
        let mut found: Vec<Wave> = vec![];
        for w in waves {
            let strength = self.expr(&w.strength)?;
            expect_dim(strength.dim, limit.dim, w.strength.span())?;
            let lowest = self.bounds(&strength.lin).ok_or_else(|| {
                Diagnostic::error(w.strength.span(), "how strong this wave is needs a range").help("write it as in `var x: current in 0A..16A = 0A`")
            })?;
            if lowest.0.is_neg() {
                return Err(Diagnostic::error(w.strength.span(), "the strength of a wave cannot be negative")
                    .help("give it a range from 0. An opposite wave is one at 180deg"));
            }
            let phase = match &w.at {
                None => None,
                Some((from, to)) => {
                    let angle = units::type_named("angle").unwrap_or(RATIO);
                    let at = self.expr(from)?;
                    expect_dim(at.dim, angle, from.span())?;
                    let width = match to {
                        None => Rat::ZERO,
                        Some(to) => {
                            let to = self.expr(to)?;
                            expect_dim(to.dim, angle, w.strength.span())?;
                            let width = to.lin.sub(&at.lin).filter(Lin::is_constant).map(|l| l.constant);
                            width.filter(|w| !w.is_neg()).ok_or_else(|| {
                                Diagnostic::error(from.span(), "this range of phases is empty, or its width changes")
                                    .help("write it as in `at 110deg..130deg`")
                            })?
                        }
                    };
                    Some(Phase { at: at.lin, lo: Rat::ZERO, hi: width })
                }
            };
            found.push(Wave { strength: strength.lin, phase });
        }
        let text = a.claim.text.clone().unwrap_or_else(|| source_of(self.src, a.claim.span()));
        let pieces = self.pieces(found, &limit.lin, *span)?;
        Ok((pieces.into_iter())
            .map(|(expr, mut sector, piece)| {
                sector.extend(when.iter().cloned());
                one(Condition { atom: Atom::new(expr, rel), text: text.clone(), span: a.claim.span(), sensed: None }, sector, Some(Box::new(piece)))
            })
            .collect())
    }

    /// The smallest and largest value of an expression, as far as the ranges say.
    fn bounds(&self, e: &Lin) -> Option<(Rat, Rat)> {
        e.terms.iter().try_fold((e.constant, e.constant), |(lo, hi), (v, k)| {
            let (Var::Now(i) | Var::Last(i)) = v else { return None };
            let (a, b) = self.quantities[*i].range?;
            let (a, b) = if k.is_neg() { (b, a) } else { (a, b) };
            Some((lo.add(k.mul(a)?)?, hi.add(k.mul(b)?)?))
        })
    }

    /// Splits a `size` into claims that are each linear: an expression that must not be
    /// negative, and the conditions under which it is about the current phase.
    fn pieces(&self, waves: Vec<Wave>, limit: &Lin, span: Span) -> R<Vec<(Lin, Vec<Condition>, Piece)>> {
        let too_large = || overflow(span);
        // Only differences count. So one phase that changes can be the reference for the others.
        let changing = |p: &Phase, by: &Lin| p.at.sub(by).map(|mut l| {
            l.constant = Rat::ZERO;
            l
        });
        let known: Vec<&Phase> = waves.iter().filter_map(|w| w.phase.as_ref()).collect();
        let mut best: Option<(Lin, Vec<Lin>)> = None;
        for reference in known.iter().map(|p| p.at.clone()) {
            let mut moving: Vec<Lin> = vec![];
            for p in &known {
                let l = changing(p, &reference).ok_or_else(too_large)?;
                if !l.is_constant() && !moving.contains(&l) {
                    moving.push(l);
                }
            }
            if best.as_ref().is_none_or(|b| moving.len() < b.1.len()) {
                best = Some((reference, moving));
            }
        }
        let (reference, moving) = best.unwrap_or_default();
        if moving.len() > 1 {
            return Err(Diagnostic::error(span, "more than two of these phases change independently of each other")
                .help("write one `size` for each two waves, or give some of them a range such as `at 110deg..130deg`"));
        }
        let moving = moving.into_iter().next();
        let (width, near, still) = FINENESS[self.fineness];
        let apart = Rat::int(if moving.is_some() { near } else { still });
        // The sectors of the phase that changes. There is one if none does.
        let mut sectors = vec![(Rat::ZERO, Rat::ZERO)];
        if let Some(m) = &moving {
            let (lo, hi) = self.bounds(m).ok_or_else(|| Diagnostic::error(span, "a phase that changes needs a range"))?;
            sectors.clear();
            let mut from = lo;
            loop {
                let to = from.add(Rat::int(width)).ok_or_else(too_large)?;
                let last = to.checked_cmp(hi).ok_or_else(too_large)?.is_ge();
                sectors.push((from, if last { hi } else { to }));
                if last {
                    break;
                }
                if sectors.len() > 2000 {
                    return Err(Diagnostic::error(span, "this phase has too large a range").help("one turn is 360deg"));
                }
                from = to;
            }
        }
        let mut out = vec![];
        for (sector, (from, to)) in sectors.iter().enumerate() {
            let mut when = vec![];
            if let Some(m) = &moving {
                for atom in [Atom::ge(m, &Lin::constant(*from)), Atom::ge(&Lin::constant(*to), m)] {
                    when.push(Condition { atom: atom.ok_or_else(too_large)?, text: String::new(), span, sensed: None });
                }
            }
            let claims = self.directed(&waves, limit, &reference, moving.as_ref(), (*from, *to), apart).ok_or_else(too_large)?;
            for (toward, expr) in claims {
                let piece = Piece {
                    origin: span.start,
                    sector,
                    toward,
                    apart,
                    waves: waves.clone(),
                    limit: limit.clone(),
                    can_refine: self.fineness + 1 < FINENESS.len(),
                };
                out.push((expr, when.clone(), piece));
            }
        }
        Ok(out)
    }

    /// The claims for one sector, each with its direction.
    fn directed(
        &self,
        waves: &[Wave],
        limit: &Lin,
        reference: &Lin,
        moving: Option<&Lin>,
        (from, to): (Rat, Rat),
        apart: Rat,
    ) -> Option<Vec<(Rat, Lin)>> {
        let mut phases = vec![];
        for w in waves {
            let Some(p) = &w.phase else {
                phases.push(None);
                continue;
            };
            let mut at = p.at.sub(reference)?;
            let moves = moving.is_some() && !at.is_constant();
            if moves {
                at = at.sub(moving?)?;
            }
            let (lo, hi) = (at.constant.add(p.lo)?, at.constant.add(p.hi)?);
            phases.push(Some(if moves { (lo.add(from)?, hi.add(to)?) } else { (lo, hi) }));
        }
        let known: Vec<(Rat, Rat)> = phases.iter().copied().flatten().collect();
        let (directions, half) = waves::directions(waves::reach(&known)?, apart)?;
        let mut out = vec![];
        for u in directions {
            let mut sum = limit.scale(waves::least(half)?)?;
            for (w, phase) in waves.iter().zip(&phases) {
                let share = match phase {
                    None => Rat::ONE,
                    Some((lo, hi)) => waves::most(lo.sub(u)?, hi.sub(u)?)?,
                };
                sum = sum.add_scaled(share.neg(), &w.strength)?;
            }
            out.push((u, sum));
        }
        Some(out)
    }

    fn agent(&mut self, a: &ast::Agent, parts: &[ast::Part], errors: &mut Vec<Diagnostic>) -> R<Agent> {
        // Settings and quantities first, so that items can appear in any order.
        let (mut state, mut intent, mut confidence) = (None, None, None);
        let mut fallbacks: Vec<&Vec<Name>> = vec![];
        for (item, _) in &a.items {
            if let Item::Tick(e) = item {
                let v = self.constant_of(e, units::type_named("time").unwrap_or(RATIO))?;
                if !v.is_pos() {
                    return Err(Diagnostic::error(e.span(), "a tick must be longer than zero"));
                }
                if self.consts.insert("tick".into(), (v, units::type_named("time").unwrap_or(RATIO))).is_some() {
                    return Err(Diagnostic::error(e.span(), "`tick` is defined twice"));
                }
            }
        }
        let items = parts::expand(a, parts, |e| self.constant(e))?;
        for (item, span) in &items {
            let mut declare = || -> R<()> {
                let twice = |set: bool, what: &str| {
                    if set { Err(Diagnostic::error(*span, format!("`{what}` is defined twice"))) } else { Ok(()) }
                };
                match item {
                    Item::State(n) => {
                        twice(state.is_some(), "state")?;
                        state = Some(intent_in(n, Domain::Observed, "an agent's state is what it perceives")?);
                    }
                    Item::Intent(n) => {
                        twice(intent.is_some(), "intent")?;
                        intent = Some(intent_in(n, Domain::Aligned, "an agent's intent must be constructive")?);
                    }
                    Item::Confidence(e) => {
                        twice(confidence.is_some(), "confidence")?;
                        let v = self.constant_of(e, RATIO)?;
                        if v.is_neg() || Rat::ONE.sub(v).is_none_or(Rat::is_neg) {
                            return Err(Diagnostic::error(e.span(), "confidence must be between 0 and 1"));
                        }
                        confidence = Some(v);
                    }
                    Item::Fallback(names) => {
                        for (i, n) in names.iter().enumerate() {
                            if fallbacks.iter().copied().flatten().chain(&names[..i]).any(|f| f.text == n.text) {
                                return Err(duplicate(n));
                            }
                        }
                        fallbacks.push(names);
                    }
                    Item::Sense { name, ty, range, error, late, drift } => {
                        let dim = self.ty(ty)?;
                        let range = Some(self.range(range, dim)?);
                        // Several limits without a condition all apply, so the tightest counts.
                        let mut always: Option<Drift> = None;
                        for d in drift {
                            let limit = if d.when.is_empty() { self.drift(d, dim)? } else { Drift { up: None, down: None } };
                            let so_far = always.unwrap_or(Drift { up: None, down: None });
                            let least = |a: Option<Rat>, b: Option<Rat>| match (a, b) {
                                (Some(a), Some(b)) => a.checked_cmp(b).map(|o| Some(if o.is_le() { a } else { b })),
                                (a, b) => Some(a.or(b)),
                            };
                            always = Some(Drift {
                                up: least(so_far.up, limit.up).ok_or_else(|| overflow(d.span))?,
                                down: least(so_far.down, limit.down).ok_or_else(|| overflow(d.span))?,
                            });
                        }
                        let error = match error {
                            None => Rat::ZERO,
                            Some(e) => self.constant_of(e, dim).and_then(|v| match v.is_neg() {
                                true => Err(Diagnostic::error(e.span(), "how far a reading can be off is a size, so it cannot be negative")),
                                false => Ok(v),
                            })?,
                        };
                        self.add_quantity(name, dim, Kind::Sense { drift: always }, range, error)?;
                        let late = late.as_ref().map(|l| self.age(l)).transpose()?;
                        if let Some(q) = self.quantities.last_mut() {
                            q.late = late;
                        }
                    }
                    Item::Var { name, ty, range, init } => {
                        let dim = self.ty(ty)?;
                        let range = range.as_ref().map(|r| self.range(r, dim)).transpose()?;
                        let init = self.constant_of(init, dim)?;
                        self.add_quantity(name, dim, Kind::Var { init }, range, Rat::ZERO)?;
                    }
                    _ => {}
                }
                Ok(())
            };
            if let Err(e) = declare() {
                errors.push(e);
            }
        }
        // The caller adds the last one behind the others.
        if let Some(last) = errors.pop() {
            return Err(last);
        }
        // A limit can ask about a quantity that is declared later.
        for (item, _) in &items {
            let Item::Sense { name, drift, .. } = item else { continue };
            let i = self.find_quantity(name)?;
            for d in drift.iter().filter(|d| !d.when.is_empty()) {
                let when = self.conditions(&d.when)?;
                self.only_sensed(&when, "what limits a `drift` must be sensed")?;
                let drift = self.drift(d, self.quantities[i].dim)?;
                self.quantities[i].limits.push(Limit { drift, when });
            }
        }
        let missing = |what: &str, help: &str| {
            Diagnostic::error(a.name.span, format!("agent `{}` has no `{what}`", a.name.text)).help(help)
        };
        let state = state.ok_or_else(|| missing("state", "add for example `state: observed.seeing`"))?;
        let intent = intent.ok_or_else(|| missing("intent", "add for example `intent: aligned.careful`"))?;

        let mut actions: Vec<Action> = vec![];
        for (item, span) in &items {
            if let Item::Action { reflex, name, params, intent: own, requires, sensed, effects } = item {
                if actions.iter().any(|x| x.name == name.text) {
                    errors.push(duplicate(name));
                }
                let r = self.action(*reflex, name, params, own.as_ref(), (requires, sensed), effects, intent, *span);
                self.params.clear();
                match r {
                    Ok(x) => actions.push(x),
                    Err(e) => errors.push(e),
                }
            }
        }
        if let Some(last) = errors.pop() {
            // Later messages would mostly repeat the ones above.
            return Err(last);
        }

        if fallbacks.is_empty() {
            return Err(missing(
                "fallback",
                "name a reflex that is safe in every allowed situation, as in `fallback retreat`, or several, as in `fallback heat else cool else wait`",
            ));
        }
        let fallback = self.fallback(&fallbacks, &mut actions)?;
        self.add_guards(&items, &fallback, &mut actions)?;

        let mut out = Agent {
            name: a.name.text.clone(),
            state,
            intent,
            confidence: confidence.unwrap_or(Rat::ONE.div(Rat::int(2)).unwrap_or(Rat::ONE)),
            tick: self.consts.get("tick").map(|c| c.0),
            quantities: vec![],
            start: vec![],
            actions,
            fallback,
            rules: vec![],
            asserts: vec![],
            relations: vec![],
            goals: vec![],
            span: a.name.span,
            close: a.close,
        };
        let mut names = HashSet::new();
        for (item, _) in &items {
            if let Err(e) = self.late_item(item, &mut out, &mut names) {
                errors.push(e);
            }
        }
        out.quantities = std::mem::take(&mut self.quantities);
        Ok(out)
    }

    /// Finds the reflexes of every `fallback` line. If there are several lines, they
    /// run together, as more reflexes that no rule can name, so that every part can
    /// bring its own.
    fn fallback(&self, lines: &[&Vec<Name>], actions: &mut Vec<Action>) -> R<Fallback> {
        let mut out = Fallback::default();
        for names in lines {
            let mut line = vec![];
            for n in *names {
                let reflex = find_action(actions, n)?;
                let f = &actions[reflex];
                if !f.is_reflex() {
                    return Err(Diagnostic::error(n.span, format!("`{}` cannot be the fallback", f.name))
                        .help("no intuition layer has a say in the fallback, so it must be a `reflex`"));
                }
                line.push(Turn { reflex, name: f.name.clone(), requires: f.requires.clone(), span: n.span });
            }
            if let Some(t) = line.last() {
                if let Some(c) = t.requires.iter().find(|c| c.sensed.is_some()) {
                    return Err(Diagnostic::error(t.span, format!("`{}` needs `{}`, and nothing says what happens otherwise", t.name, c.text))
                        .help("the last reflex of a `fallback` also runs when its `requires` is false. Add one behind it, as in `else wait`"));
                }
            }
            for (a, b) in out.lines.iter().flatten().flat_map(|a| line.iter().map(move |b| (a, b))) {
                let (x, y) = (&actions[a.reflex], &actions[b.reflex]);
                if let Some(e) = y.effects.iter().find(|e| x.effects.iter().any(|o| o.target == e.target)) {
                    let what = &self.quantities[e.target].name;
                    return Err(Diagnostic::error(b.span, format!("the fallbacks `{}` and `{}` both change `{what}`", a.name, b.name))
                        .help("they run together, so write one reflex that does the right thing for both"));
                }
            }
            out.lines.push(line);
        }
        let choices = out.lines.iter().try_fold(1usize, |n, l| n.checked_mul(l.len()));
        if choices.is_none_or(|n| n > MAX_FALLBACKS) {
            return Err(Diagnostic::error(lines[0][0].span, format!("these fallbacks can run together in more than {MAX_FALLBACKS} ways"))
                .help("write fewer of them, or name fewer reflexes in each"));
        }
        if let [line] = &out.lines[..] {
            out.together = line.iter().map(|t| t.reflex).collect();
            return Ok(out);
        }
        let mut joined: Vec<Action> = vec![];
        for line in &out.lines {
            let next = line.iter().map(|t| actions[t.reflex].clone());
            if joined.is_empty() {
                joined = next.collect();
                continue;
            }
            let next: Vec<Action> = next.collect();
            joined = (joined.iter())
                .flat_map(|a| next.iter().map(move |b| (a, b)))
                .map(|(a, b)| {
                    let mut a = a.clone();
                    a.name = format!("{} and {}", a.name, b.name);
                    a.requires.extend(b.requires.iter().cloned());
                    a.effects.extend(b.effects.iter().cloned());
                    a
                })
                .collect();
        }
        out.together = (actions.len()..actions.len() + joined.len()).collect();
        actions.append(&mut joined);
        Ok(out)
    }

    /// Adds each guard to the actions that leave alone what it is about.
    fn add_guards(&self, items: &[(Item, Span)], fallback: &Fallback, actions: &mut [Action]) -> R<()> {
        for (item, _) in items {
            let Item::Guard(conditions) = item else { continue };
            for c in self.conditions(conditions)? {
                let about = |i: usize| c.atom.expr.terms.contains_key(&Var::Now(i));
                if c.atom.expr.is_constant() {
                    return Err(Diagnostic::error(c.span, "a guard must be about something that can change"));
                }
                for (i, a) in actions.iter_mut().enumerate() {
                    if !fallback.together.contains(&i) && !a.effects.iter().any(|e| about(e.target)) {
                        a.requires.push(c.clone());
                    }
                }
            }
        }
        Ok(())
    }

    fn late_item(&self, item: &Item, out: &mut Agent, names: &mut HashSet<String>) -> R<()> {
        if let Item::Perceive { name, .. }
        | Item::Symbol { name, .. }
        | Item::Invariant { name, .. }
        | Item::Relation { name, .. }
        | Item::Goal { name, .. } = item
        {
            if !names.insert(name.text.clone()) {
                return Err(duplicate(name));
            }
        }
        match item {
            Item::Start(c) => out.start.extend(self.conditions(c)?),
            Item::Perceive { name, rules } | Item::Symbol { name, rules, .. } => {
                for r in rules {
                    let is_symbol = matches!(item, Item::Symbol { .. });
                    out.rules.push(self.rule(r, &name.text, is_symbol, &out.actions)?);
                }
            }
            Item::Invariant { name, asserts } => {
                for x in asserts {
                    out.asserts.extend(self.asserted(&name.text, x)?);
                }
            }
            Item::Relation { name, assumes } => {
                for x in assumes {
                    let (claim, when) = (self.condition(&x.claim)?, self.conditions(&x.when)?);
                    self.only_sensed(when.iter().chain([&claim]), "a `relation` is about sensed quantities")?;
                    out.relations.push(Assert { invariant: name.text.clone(), claim, when, piece: None });
                }
            }
            Item::Goal { name, prefers } => {
                out.goals.push(Goal { name: name.text.clone(), prefer: self.conditions(prefers)? });
            }
            _ => {}
        }
        Ok(())
    }

    /// A `var` is up to the agent, so nothing about it is simply assumed.
    fn only_sensed<'c>(&self, cs: impl IntoIterator<Item = &'c Condition>, why: &str) -> R<()> {
        for c in cs {
            let var = c.atom.expr.terms.keys().find_map(|v| match v {
                Var::Now(i) if matches!(self.quantities[*i].kind, Kind::Var { .. }) => Some(&self.quantities[*i].name),
                _ => None,
            });
            if let Some(name) = var {
                return Err(Diagnostic::error(c.span, format!("{why}, and `{name}` is a `var`"))
                    .help("what the agent does with a `var` can be proved, so write an `invariant` about it"));
            }
        }
        Ok(())
    }

    fn add_quantity(&mut self, n: &Name, dim: Dim, kind: Kind, range: Option<(Rat, Rat)>, error: Rat) -> R<()> {
        if self.quantities.iter().any(|q| q.name == n.text) || self.consts.contains_key(&n.text) {
            return Err(duplicate(n));
        }
        self.quantities.push(Quantity { name: n.text.clone(), dim, kind, range, error, late: None, limits: vec![], span: n.span });
        Ok(())
    }

    /// How late a sensor is, in ticks.
    fn age(&self, late: &ast::Expr) -> R<Rat> {
        let (span, time) = (late.span(), units::type_named("time").unwrap_or(RATIO));
        let age = self.constant_of(late, time)?;
        if age.is_neg() {
            return Err(Diagnostic::error(span, "how late a sensor is cannot be negative"));
        }
        if age.is_zero() {
            return Ok(age);
        }
        let Some((tick, _)) = self.consts.get("tick") else {
            return Err(Diagnostic::error(span, "nothing says how many ticks this is").help("say how long a tick is, as in `tick: 100ms`"));
        };
        age.div(*tick).ok_or_else(|| overflow(span))
    }

    #[allow(clippy::too_many_arguments)]
    fn action(
        &mut self,
        reflex: bool,
        name: &Name,
        params: &[ast::Param],
        own: Option<&Name>,
        (requires, sensed): (&[ast::Compare], &[Name]),
        effects: &[ast::Effect],
        default: IntentState,
        span: Span,
    ) -> R<Action> {
        let intent = match (reflex, own) {
            (true, Some(n)) => intent_in(n, Domain::Reflex, "a `reflex` needs a reflex state")?,
            (true, None) => IntentState::parse("reflex.hold").unwrap_or(default),
            (false, Some(n)) => intent_in(n, Domain::Aligned, "an `action` must have a constructive intent")?,
            (false, None) => default,
        };
        if reflex && !params.is_empty() {
            return Err(Diagnostic::error(name.span, "a `reflex` cannot have parameters")
                .help("a reflex leaves nothing to choose; use `action` if the amount can vary"));
        }
        for p in params {
            let known = self.params.iter().any(|q| q.name == p.name.text)
                || self.consts.contains_key(&p.name.text)
                || self.quantities.iter().any(|q| q.name == p.name.text);
            if known {
                return Err(duplicate(&p.name));
            }
            let dim = self.ty(&p.ty)?;
            let (lo, hi) = self.range(&p.range, dim)?;
            self.params.push(Param { name: p.name.text.clone(), dim, lo, hi });
        }
        let mut requires = self.conditions(requires)?;
        for n in sensed {
            requires.push(self.sensed(n)?);
        }
        let mut out: Vec<Effect> = vec![];
        for e in effects {
            let target = self.find_quantity(&e.target)?;
            if out.iter().any(|o| o.target == target) {
                return Err(Diagnostic::error(e.target.span, format!("`{}` is changed twice", e.target.text)));
            }
            let q = &self.quantities[target];
            match (&q.kind, e.op) {
                (Kind::Sense { .. }, EffectOp::Set) => {
                    return Err(Diagnostic::error(e.target.span, "a sensed quantity cannot be set directly")
                        .help("describe how the action moves it with `+=` or `-=`"));
                }
                (Kind::Sense { drift: None }, _) => {
                    return Err(Diagnostic::error(e.target.span, "this quantity can jump, so an effect on it means nothing")
                        .help(format!("say how far `{}` can move on its own in one tick with `drift`", q.name)));
                }
                _ => {}
            }
            let v = self.expr(&e.value)?;
            expect_dim(v.dim, q.dim, e.value.span())?;
            let sign = Rat::int(if e.op == EffectOp::Sub { -1 } else { 1 });
            let value = v.lin.scale(sign).ok_or_else(|| overflow(e.value.span()))?;
            // What the world does depends on what is there. What the agent does cannot.
            let late = value.terms.keys().find_map(|v| match v {
                Var::Now(i) => Some(&self.quantities[*i]).filter(|q| q.late.is_some()),
                _ => None,
            });
            if let (Some(late), Kind::Var { .. }) = (late, &self.quantities[target].kind) {
                return Err(Diagnostic::error(e.value.span(), format!("`{}` is late, so nobody knows which number this is", late.name))
                    .help("make the amount a parameter, as in `action run(power: power in 0W..700W) requires ...`, and ask for it with `intend run(about ...)`"));
            }
            out.push(Effect { target, set: e.op == EffectOp::Set, value });
        }
        Ok(Action { name: name.text.clone(), intent, params: self.params.clone(), requires, effects: out, span })
    }

    fn rule(&self, w: &ast::When, source: &str, is_symbol: bool, actions: &[Action]) -> R<Rule> {
        let mut triggers = vec![];
        for t in &w.triggers {
            triggers.push(match t {
                Trigger::Compare(c) => RuleTrigger::When(self.condition(c)?),
                Trigger::Cue { signal, phrase, span } => {
                    let quantity = self.find_quantity(signal)?;
                    if !matches!(self.quantities[quantity].kind, Kind::Sense { .. }) {
                        return Err(Diagnostic::error(signal.span, "only a `sense` quantity can be sensed with a cue"));
                    }
                    if phrase.trim().is_empty() {
                        return Err(Diagnostic::error(*span, "this cue is empty"));
                    }
                    RuleTrigger::Cue { quantity, phrase: phrase.clone() }
                }
            });
        }
        let mut intends = vec![];
        for i in &w.intends {
            let manner = match &i.manner {
                None => None,
                Some(n) => Some(Manner::parse(&n.text).ok_or_else(|| {
                    let names: Vec<_> = Manner::ALL.iter().map(|m| m.name()).collect();
                    Diagnostic::error(n.span, format!("unknown manner `{}`", n.text))
                        .help(format!("the manners are: {}", names.join(", ")))
                })?),
            };
            let index = find_action(actions, &i.action)?;
            let action = &actions[index];
            let args = match &i.args {
                None => None,
                Some(args) => {
                    if manner.is_some() {
                        return Err(Diagnostic::error(i.action.span, "give either a manner or exact amounts, not both")
                            .help(format!("write `{}()` with the manner, or leave the manner out", i.action.text)));
                    }
                    if args.len() != action.params.len() {
                        return Err(Diagnostic::error(
                            i.action.span,
                            format!("`{}` takes {} amounts, not {}", action.name, action.params.len(), args.len()),
                        ));
                    }
                    let mut out = vec![];
                    for (at, (e, p)) in args.iter().zip(&action.params).enumerate() {
                        let t = self.expr(e)?;
                        expect_dim(t.dim, p.dim, e.span())?;
                        out.push(t.lin.clone());
                        // Anything else is known only when it runs.
                        if !t.lin.is_constant() || i.about.is_some_and(|a| a.0 == at) {
                            continue;
                        }
                        let v = t.lin.constant;
                        let below = v.checked_cmp(p.lo).ok_or_else(|| overflow(e.span()))?.is_lt();
                        let above = v.checked_cmp(p.hi).ok_or_else(|| overflow(e.span()))?.is_gt();
                        if below || above {
                            return Err(Diagnostic::error(
                                e.span(),
                                format!("`{}` must be in {}..{}", p.name, p.dim.show(p.lo), p.dim.show(p.hi)),
                            )
                            .help(format!("`{}` takes the nearest value that is allowed", about(e))));
                        }
                    }
                    if let Some((at, span)) = i.about {
                        let strict = |c: &&Condition| c.atom.rel == Rel::Gt && c.atom.expr.terms.contains_key(&Var::Param(at));
                        if let Some(c) = action.requires.iter().find(strict) {
                            return Err(Diagnostic::error(span, format!("`{}` has no nearest value that is allowed", c.text))
                                .help(format!("write `<=` or `>=` in the `requires` of `{}`", action.name)));
                        }
                    }
                    Some(out)
                }
            };
            intends.push(Intend { manner, action: index, args, about: i.about.map(|a| a.0) });
        }
        Ok(Rule { source: source.into(), is_symbol, triggers, intends, span: w.span })
    }
}

/// How to ask for the nearest allowed value. `about -1m` would be a subtraction.
fn about(e: &ast::Expr) -> String {
    match e {
        ast::Expr::Number(..) | ast::Expr::Ref(_) => format!("about {e}"),
        _ => format!("about ({e})"),
    }
}

fn find_action(actions: &[Action], n: &Name) -> R<usize> {
    actions.iter().position(|a| a.name == n.text).ok_or_else(|| {
        let d = Diagnostic::error(n.span, format!("unknown action `{}`", n.text));
        match closest(&n.text, actions.iter().map(|a| a.name.as_str())) {
            Some(c) => d.help(format!("did you mean `{c}`?")),
            None => d.help("declare it with `action` or `reflex` first"),
        }
    })
}

pub(crate) fn expect_dim(found: Dim, wanted: Dim, span: Span) -> R<()> {
    if found == wanted {
        Ok(())
    } else {
        let d = Diagnostic::error(span, format!("expected {wanted}, found {found}"));
        Err(match wanted.suffix() {
            "" => d,
            unit if found == RATIO => d.help(format!("a number without a unit is a `ratio`. For a {wanted} write it with one, as in `1{unit}`")),
            _ => d,
        })
    }
}

fn intent_in(n: &Name, domain: Domain, why: &str) -> R<IntentState> {
    let Some(i) = IntentState::parse(&n.text) else {
        let names: Vec<String> = IntentState::all().map(|i| i.to_string()).collect();
        let d = Diagnostic::error(n.span, format!("unknown intent state `{}`", n.text));
        return Err(match closest(&n.text, names.iter().map(String::as_str)) {
            Some(c) => d.help(format!("did you mean `{c}`?")),
            None => d.help("run `muni intents` to list them all"),
        });
    };
    if i.domain() == domain {
        Ok(i)
    } else {
        Err(Diagnostic::error(n.span, format!("{why}, so it must start with `{}.`", domain.name())))
    }
}
