//! The syntax tree, before names and units are resolved.

use crate::diag::Span;
use crate::rational::Rat;
use crate::units::Dim;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Number(Rat, Dim, Span),
    Ref(Name),
    /// `last x`, the value one tick earlier. In a part, `x` can turn out to be a number.
    Last(Box<Expr>, Span),
    /// `size(a at 0deg + b at 120deg)`, how strong waves are together.
    Size(Vec<Wave>, Span),
    Neg(Box<Expr>, Span),
    Bin(Box<Expr>, char, Box<Expr>),
}

/// `strength at from..to`. Without `at`, the phase is not known.
#[derive(Clone, Debug)]
pub struct Wave {
    pub strength: Expr,
    pub at: Option<(Expr, Option<Expr>)>,
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::Number(_, _, s) | Expr::Neg(_, s) | Expr::Last(_, s) | Expr::Size(_, s) => *s,
            Expr::Ref(n) => n.span,
            Expr::Bin(a, _, b) => a.span().to(b.span()),
        }
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let group = |e: &Expr, needed: bool| if needed { format!("({e})") } else { e.to_string() };
        let is_sum = |e: &Expr| matches!(e, Expr::Bin(_, '+' | '-', _));
        let is_bin = |e: &Expr| matches!(e, Expr::Bin(..));
        match self {
            Expr::Number(v, d, _) => f.write_str(&d.show(*v)),
            Expr::Ref(n) => f.write_str(&n.text),
            Expr::Last(e, _) => write!(f, "last {e}"),
            Expr::Size(waves, _) => {
                f.write_str("size(")?;
                for (i, w) in waves.iter().enumerate() {
                    write!(f, "{}{}", if i > 0 { " + " } else { "" }, group(&w.strength, is_sum(&w.strength)))?;
                    match &w.at {
                        None => {}
                        Some((at, None)) => write!(f, " at {at}")?,
                        Some((from, Some(to))) => write!(f, " at {from}..{to}")?,
                    }
                }
                f.write_str(")")
            }
            Expr::Neg(e, _) => write!(f, "-{}", group(e, is_bin(e))),
            Expr::Bin(a, op @ ('+' | '-'), b) => write!(f, "{a} {op} {}", group(b, is_sum(b))),
            Expr::Bin(a, op, b) => write!(f, "{} {op} {}", group(a, is_sum(a)), group(b, is_bin(b))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelOp {
    Ge,
    Gt,
    Le,
    Lt,
    Eq,
}

#[derive(Clone, Debug)]
pub struct Compare {
    pub left: Expr,
    pub op: RelOp,
    pub right: Expr,
    /// How to show it, if that is not what the file says at this place.
    pub text: Option<String>,
}

impl Compare {
    pub fn span(&self) -> Span {
        self.left.span().to(self.right.span())
    }
}

impl fmt::Display for Compare {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let op = match self.op {
            RelOp::Ge => ">=",
            RelOp::Gt => ">",
            RelOp::Le => "<=",
            RelOp::Lt => "<",
            RelOp::Eq => "==",
        };
        write!(f, "{} {op} {}", self.left, self.right)
    }
}

#[derive(Clone, Debug)]
pub struct Range {
    pub lo: Expr,
    pub hi: Expr,
}

#[derive(Clone, Debug)]
pub enum Trigger {
    Compare(Compare),
    /// `signal is sensed with "phrase"`
    Cue { signal: Name, phrase: String, span: Span },
}

#[derive(Clone, Debug)]
pub struct Intend {
    pub manner: Option<Name>,
    pub action: Name,
    pub args: Option<Vec<Expr>>,
    /// The argument that says `about`, and where the word is.
    pub about: Option<(usize, Span)>,
}

#[derive(Clone, Debug)]
pub struct When {
    pub triggers: Vec<Trigger>,
    pub intends: Vec<Intend>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectOp {
    Set,
    Add,
    Sub,
}

#[derive(Clone, Debug)]
pub struct Effect {
    pub target: Name,
    pub op: EffectOp,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: Name,
    pub ty: Name,
    pub range: Range,
}

#[derive(Clone, Debug)]
pub struct Assert {
    pub claim: Compare,
    pub when: Vec<Compare>,
}

#[derive(Clone, Debug)]
pub enum Item {
    State(Name),
    Intent(Name),
    Tick(Expr),
    Confidence(Expr),
    /// `error` is what stands after `give or take`, and `late` what stands after `late`.
    Sense { name: Name, ty: Name, range: Range, error: Option<Expr>, late: Option<Expr>, drift: Vec<Drift> },
    Var { name: Name, ty: Name, range: Option<Range>, init: Expr },
    Start(Vec<Compare>),
    /// Also required by every action that does not change what it is about.
    Guard(Vec<Compare>),
    /// Copies a part into the agent.
    Use { path: Name, args: Vec<(Name, Expr)> },
    Action {
        reflex: bool,
        name: Name,
        params: Vec<Param>,
        intent: Option<Name>,
        requires: Vec<Compare>,
        /// The names before every `is sensed` in the `requires`.
        sensed: Vec<Name>,
        effects: Vec<Effect>,
    },
    /// Reflexes, in the order in which they get their turn.
    Fallback(Vec<Name>),
    Perceive { name: Name, rules: Vec<When> },
    Symbol { name: Name, trials: Option<u64>, rules: Vec<When>, span: Span },
    Invariant { name: Name, asserts: Vec<Assert> },
    Goal { name: Name, prefers: Vec<Compare> },
    /// What is assumed about how sensed quantities belong together.
    Relation { name: Name, assumes: Vec<Assert> },
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub name: Name,
    pub items: Vec<(Item, Span)>,
    /// Position of the closing brace.
    pub close: Span,
}

/// Items that several agents can use, with parameters.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: Name,
    pub params: Vec<PartParam>,
    pub items: Vec<(Item, Span)>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct PartParam {
    pub name: Name,
    /// A quantity type, or `name`.
    pub ty: Name,
    pub default: Option<Expr>,
}

#[derive(Clone, Debug)]
pub struct Const {
    pub name: Name,
    pub ty: Option<Name>,
    pub value: Expr,
}

/// Several agents that act at the same time.
#[derive(Clone, Debug)]
pub struct Team {
    pub name: Name,
    /// The name of each member, and of its agent.
    pub members: Vec<(Name, Name)>,
    pub links: Vec<Link>,
    pub start: Vec<Compare>,
    pub invariants: Vec<(Name, Vec<Assert>)>,
}

/// `drift 5cm` or `drift up 5cm down 1cm`. A direction that is not named has no limit.
#[derive(Clone, Debug)]
pub struct Drift {
    pub up: Option<Expr>,
    pub down: Option<Expr>,
    /// The limit applies only where all of these were true at the beginning of the tick.
    pub when: Vec<Compare>,
    pub span: Span,
}

/// `link left.gap = right.gap drift 0.1m`
#[derive(Clone, Debug)]
pub struct Link {
    pub ends: Vec<Name>,
    pub drift: Option<Drift>,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct File {
    pub consts: Vec<Const>,
    pub parts: Vec<Part>,
    pub agents: Vec<Agent>,
    pub teams: Vec<Team>,
}
