//! Copies parts into the agents that use them.
//!
//! This happens before names are resolved and before anything is proved, so a part
//! can never do more than the same lines written into the agent by hand.

use crate::ast::*;
use crate::diag::{closest, Diagnostic, Span};
use crate::library;
use crate::rational::Rat;
use crate::units::{self, Dim};
use std::collections::BTreeMap;

type R<T> = Result<T, Diagnostic>;

/// The type of a parameter that stands for someone or something, as in
/// `distance(self, other)`.
pub const NAME: &str = "name";

/// What the parameters of one use stand for.
struct Values {
    numbers: BTreeMap<String, (Rat, Dim)>,
    names: BTreeMap<String, String>,
    /// Where messages point, for parts whose source is not in the file.
    at: Option<Span>,
}

/// The items of an agent, with every `use` replaced by the items of its part.
/// `constant` evaluates a constant of the file.
pub fn expand(agent: &Agent, file: &[Part], constant: impl Fn(&Expr) -> R<(Rat, Dim)>) -> R<Vec<(Item, Span)>> {
    let mut out = vec![];
    for (item, span) in &agent.items {
        let Item::Use { path, args } = item else {
            out.push((item.clone(), *span));
            continue;
        };
        let (part, at) = find(path, file)?;
        let values = bind(&part, args, path, at.then_some(*span), &constant)?;
        for (item, span) in &part.items {
            if let Item::Action { params, .. } = item {
                if let Some(p) = params.iter().find(|p| part.params.iter().any(|q| q.name.text == p.name.text)) {
                    return Err(Diagnostic::error(values.span(p.name.span), format!("`{}` is defined twice", p.name.text)));
                }
            }
            out.push((values.item(item), values.span(*span)));
        }
    }
    Ok(out)
}

/// Adds which part a message is about, since it may point at a `use` or at a part
/// that several agents use.
pub fn say_where(diags: &mut [Diagnostic], agent: &Agent, file: &[Part]) {
    for d in diags {
        let inside = |s: Span| s.start <= d.span.start && d.span.end <= s.end;
        let used = agent.items.iter().find_map(|(item, span)| match item {
            Item::Use { path, .. } if d.span == *span => Some(format!("this is inside `{}`", path.text)),
            _ => None,
        });
        let part = || file.iter().find(|p| inside(p.span));
        let note = used.or_else(|| part().map(|p| format!("`{}` as used by `{}`", p.name.text, agent.name.text)));
        d.notes.extend(note);
    }
}

/// Returns the part, and whether it is from the standard library.
fn find(path: &Name, file: &[Part]) -> R<(Part, bool)> {
    let unknown = |options: Vec<String>| {
        let d = Diagnostic::error(path.span, format!("unknown part `{}`", path.text));
        match closest(&path.text, options.iter().map(String::as_str)) {
            Some(c) => d.help(format!("did you mean `{c}`?")),
            None => d.help("define it with `part`, or use one of the standard library, such as `std.space.keep_distance`"),
        }
    };
    let all = || library::entries().into_iter().map(|e| e.path).chain(file.iter().map(|p| p.name.text.clone())).collect();
    if let Some((module, name)) = path.text.strip_prefix("std.").and_then(|p| p.split_once('.')) {
        let part = library::module(module).and_then(|m| m.into_iter().find(|p| p.name.text == name));
        return part.map(|p| (p, true)).ok_or_else(|| unknown(all()));
    }
    let part = file.iter().find(|p| p.name.text == path.text).cloned();
    part.map(|p| (p, false)).ok_or_else(|| unknown(all()))
}

fn bind(
    part: &Part,
    args: &[(Name, Expr)],
    path: &Name,
    at: Option<Span>,
    constant: &impl Fn(&Expr) -> R<(Rat, Dim)>,
) -> R<Values> {
    let mut values = Values { numbers: BTreeMap::new(), names: BTreeMap::new(), at };
    for (i, (n, _)) in args.iter().enumerate() {
        if args[..i].iter().any(|a| a.0.text == n.text) {
            return Err(Diagnostic::error(n.span, format!("`{}` is given twice", n.text)));
        }
        if !part.params.iter().any(|p| p.name.text == n.text) {
            let d = Diagnostic::error(n.span, format!("`{}` has no `{}`", path.text, n.text));
            let names: Vec<&str> = part.params.iter().map(|p| p.name.text.as_str()).collect();
            return Err(match closest(&n.text, names.iter().copied()) {
                Some(c) => d.help(format!("did you mean `{c}`?")),
                None => d.help(format!("it has: {}", names.join(", "))),
            });
        }
    }
    for p in &part.params {
        let name = &p.name.text;
        let given = args.iter().find(|a| a.0.text == *name).map(|a| &a.1);
        if p.ty.text == NAME {
            match given {
                Some(Expr::Ref(n)) if !n.text.contains('(') => {
                    values.names.insert(name.clone(), n.text.clone());
                }
                Some(e) => {
                    return Err(Diagnostic::error(e.span(), format!("`{name}` must be a name, as in `{name} = human`")));
                }
                None => return Err(missing(path, name, "human")),
            }
            continue;
        }
        let dim = units::type_named(&p.ty.text)
            .ok_or_else(|| Diagnostic::error(values.span(p.ty.span), format!("unknown type `{}`", p.ty.text)))?;
        let e = match (given, &p.default) {
            (Some(e), _) => e.clone(),
            // A default can use the parameters before it.
            (None, Some(e)) => values.expr(e),
            (None, None) => return Err(missing(path, name, "...")),
        };
        let (v, found) = constant(&e)?;
        if found != dim {
            return Err(Diagnostic::error(e.span(), format!("expected {dim}, found {found}")));
        }
        values.numbers.insert(name.clone(), (v, dim));
    }
    Ok(values)
}

fn missing(path: &Name, name: &str, example: &str) -> Diagnostic {
    Diagnostic::error(path.span, format!("`{}` needs `{name}`", path.text))
        .help(format!("add it, as in `use {}({name} = {example})`", path.text))
}

impl Values {
    fn span(&self, s: Span) -> Span {
        self.at.unwrap_or(s)
    }
    /// A name that is not a quantity, such as that of an action.
    fn plain(&self, n: &Name) -> Name {
        Name { text: n.text.clone(), span: self.span(n.span) }
    }
    /// `distance(self, other)` becomes `distance(self, human)`.
    fn quantity(&self, n: &Name) -> Name {
        let mut text = String::new();
        let mut word = String::new();
        for c in n.text.chars().chain(['\0']) {
            if c.is_ascii_alphanumeric() || c == '_' {
                word.push(c);
                continue;
            }
            text.push_str(self.names.get(&word).unwrap_or(&word));
            word.clear();
            if c != '\0' {
                text.push(c);
            }
        }
        Name { text, span: self.span(n.span) }
    }
    fn expr(&self, e: &Expr) -> Expr {
        match e {
            Expr::Number(v, d, s) => Expr::Number(*v, *d, self.span(*s)),
            Expr::Ref(n) => match self.numbers.get(&n.text) {
                Some((v, d)) => Expr::Number(*v, *d, self.span(n.span)),
                None => Expr::Ref(self.quantity(n)),
            },
            Expr::Last(e, s) => Expr::Last(Box::new(self.expr(e)), self.span(*s)),
            Expr::Size(waves, s) => {
                let wave = |w: &Wave| Wave {
                    strength: self.expr(&w.strength),
                    at: w.at.as_ref().map(|(from, to)| (self.expr(from), to.as_ref().map(|e| self.expr(e)))),
                };
                Expr::Size(waves.iter().map(wave).collect(), self.span(*s))
            }
            Expr::Neg(e, s) => Expr::Neg(Box::new(self.expr(e)), self.span(*s)),
            Expr::Bin(a, op, b) => Expr::Bin(Box::new(self.expr(a)), *op, Box::new(self.expr(b))),
        }
    }
    fn exprs(&self, e: &Option<Expr>) -> Option<Expr> {
        e.as_ref().map(|e| self.expr(e))
    }
    fn compare(&self, c: &Compare) -> Compare {
        let mut c = Compare { left: self.expr(&c.left), op: c.op, right: self.expr(&c.right), text: None };
        // The source shows parameters, and messages should show their values.
        c.text = Some(c.to_string());
        c
    }
    fn compares(&self, cs: &[Compare]) -> Vec<Compare> {
        cs.iter().map(|c| self.compare(c)).collect()
    }
    fn range(&self, r: &Range) -> Range {
        Range { lo: self.expr(&r.lo), hi: self.expr(&r.hi) }
    }
    fn rule(&self, w: &When) -> When {
        let trigger = |t: &Trigger| match t {
            Trigger::Compare(c) => Trigger::Compare(self.compare(c)),
            Trigger::Cue { signal, phrase, span } => {
                Trigger::Cue { signal: self.quantity(signal), phrase: phrase.clone(), span: self.span(*span) }
            }
        };
        let intend = |i: &Intend| Intend {
            manner: i.manner.as_ref().map(|n| self.plain(n)),
            action: self.plain(&i.action),
            args: i.args.as_ref().map(|a| a.iter().map(|e| self.expr(e)).collect()),
            about: i.about.map(|(n, span)| (n, self.span(span))),
        };
        When {
            triggers: w.triggers.iter().map(trigger).collect(),
            intends: w.intends.iter().map(intend).collect(),
            span: self.span(w.span),
        }
    }
    fn item(&self, item: &Item) -> Item {
        match item {
            Item::Sense { name, ty, range, error, late, drift } => Item::Sense {
                name: self.quantity(name),
                ty: self.plain(ty),
                range: self.range(range),
                error: self.exprs(error),
                late: self.exprs(late),
                drift: (drift.iter())
                    .map(|d| Drift { up: self.exprs(&d.up), down: self.exprs(&d.down), when: self.compares(&d.when), span: d.span })
                    .collect(),
            },
            Item::Var { name, ty, range, init } => Item::Var {
                name: self.quantity(name),
                ty: self.plain(ty),
                range: range.as_ref().map(|r| self.range(r)),
                init: self.expr(init),
            },
            Item::Start(c) => Item::Start(self.compares(c)),
            Item::Guard(c) => Item::Guard(self.compares(c)),
            Item::Action { reflex, name, params, intent, requires, sensed, effects } => Item::Action {
                reflex: *reflex,
                name: self.plain(name),
                params: (params.iter())
                    .map(|p| Param { name: self.plain(&p.name), ty: self.plain(&p.ty), range: self.range(&p.range) })
                    .collect(),
                intent: intent.as_ref().map(|n| self.plain(n)),
                requires: self.compares(requires),
                sensed: sensed.iter().map(|n| self.quantity(n)).collect(),
                effects: (effects.iter())
                    .map(|e| Effect { target: self.quantity(&e.target), op: e.op, value: self.expr(&e.value) })
                    .collect(),
            },
            Item::Fallback(names) => Item::Fallback(names.iter().map(|n| self.plain(n)).collect()),
            Item::Perceive { name, rules } => {
                Item::Perceive { name: self.plain(name), rules: rules.iter().map(|r| self.rule(r)).collect() }
            }
            Item::Invariant { name, asserts } => Item::Invariant {
                name: self.plain(name),
                asserts: (asserts.iter())
                    .map(|a| Assert { claim: self.compare(&a.claim), when: self.compares(&a.when) })
                    .collect(),
            },
            Item::Relation { name, assumes } => Item::Relation {
                name: self.plain(name),
                assumes: (assumes.iter())
                    .map(|a| Assert { claim: self.compare(&a.claim), when: self.compares(&a.when) })
                    .collect(),
            },
            Item::Goal { name, prefers } => Item::Goal { name: self.plain(name), prefers: self.compares(prefers) },
            // The parser does not allow these in a part.
            Item::State(_) | Item::Intent(_) | Item::Tick(_) | Item::Confidence(_) | Item::Symbol { .. } | Item::Use { .. } => {
                item.clone()
            }
        }
    }
}
