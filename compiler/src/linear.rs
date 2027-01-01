//! Linear expressions over exact numbers, and comparisons between them.

use crate::rational::Rat;
use std::collections::BTreeMap;

/// A symbol in a proof about one agent. The numbers index the agent's
/// quantities or the action's parameters.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Var {
    /// A quantity before the action.
    Now(usize),
    /// A quantity after the action.
    Next(usize),
    /// A quantity one tick earlier, in an invariant.
    Last(usize),
    /// A parameter of the action.
    Param(usize),
    /// What the environment adds to a sensed quantity during one tick.
    Drift(usize),
    /// How much more a sensor shows than what is there, before the action.
    Error(usize),
}

/// `sum(coefficient * variable) + constant`. Zero coefficients are not stored.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Lin {
    pub terms: BTreeMap<Var, Rat>,
    pub constant: Rat,
}

impl Default for Rat {
    fn default() -> Self {
        Rat::ZERO
    }
}

impl Lin {
    pub fn constant(c: Rat) -> Lin {
        Lin { terms: BTreeMap::new(), constant: c }
    }
    pub fn var(v: Var) -> Lin {
        Lin { terms: BTreeMap::from([(v, Rat::ONE)]), constant: Rat::ZERO }
    }
    pub fn is_constant(&self) -> bool {
        self.terms.is_empty()
    }
    /// `self + k * other`
    pub fn add_scaled(&self, k: Rat, other: &Lin) -> Option<Lin> {
        let mut out = self.clone();
        for (v, c) in &other.terms {
            let old = out.terms.get(v).copied().unwrap_or(Rat::ZERO);
            let new = old.add(c.mul(k)?)?;
            if new.is_zero() {
                out.terms.remove(v);
            } else {
                out.terms.insert(*v, new);
            }
        }
        out.constant = out.constant.add(other.constant.mul(k)?)?;
        Some(out)
    }
    pub fn add(&self, other: &Lin) -> Option<Lin> {
        self.add_scaled(Rat::ONE, other)
    }
    pub fn sub(&self, other: &Lin) -> Option<Lin> {
        self.add_scaled(Rat::int(-1), other)
    }
    pub fn scale(&self, k: Rat) -> Option<Lin> {
        Lin::default().add_scaled(k, self)
    }
    /// If two variables get the same name, their coefficients add up.
    pub fn rename(&self, f: impl Fn(Var) -> Var) -> Option<Lin> {
        self.terms.iter().try_fold(Lin::constant(self.constant), |sum, (v, c)| sum.add_scaled(*c, &Lin::var(f(*v))))
    }
    pub fn eval(&self, value: impl Fn(Var) -> Rat) -> Option<Rat> {
        self.terms.iter().try_fold(self.constant, |acc, (v, c)| acc.add(c.mul(value(*v))?))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rel {
    /// `expr >= 0`
    Ge,
    /// `expr > 0`
    Gt,
    /// `expr == 0`
    Eq,
}

/// A linear expression compared with zero.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Atom {
    pub expr: Lin,
    pub rel: Rel,
}

impl Atom {
    pub fn new(expr: Lin, rel: Rel) -> Atom {
        Atom { expr, rel }
    }
    /// `a >= b`
    pub fn ge(a: &Lin, b: &Lin) -> Option<Atom> {
        Some(Atom::new(a.sub(b)?, Rel::Ge))
    }
    /// `a == b`
    pub fn eq(a: &Lin, b: &Lin) -> Option<Atom> {
        Some(Atom::new(a.sub(b)?, Rel::Eq))
    }
    /// The cases in which this comparison is false.
    pub fn negations(&self) -> Option<Vec<Atom>> {
        let minus = self.expr.scale(Rat::int(-1))?;
        Some(match self.rel {
            Rel::Ge => vec![Atom::new(minus, Rel::Gt)],
            Rel::Gt => vec![Atom::new(minus, Rel::Ge)],
            Rel::Eq => vec![Atom::new(self.expr.clone(), Rel::Gt), Atom::new(minus, Rel::Gt)],
        })
    }
    pub fn holds(&self, value: impl Fn(Var) -> Rat) -> Option<bool> {
        let v = self.expr.eval(value)?;
        Some(match self.rel {
            Rel::Ge => !v.is_neg(),
            Rel::Gt => v.is_pos(),
            Rel::Eq => v.is_zero(),
        })
    }
    pub fn rename(&self, f: impl Fn(Var) -> Var) -> Option<Atom> {
        Some(Atom { expr: self.expr.rename(f)?, rel: self.rel })
    }
}
