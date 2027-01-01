//! Turns an agent into proof obligations and discharges them.
//!
//! The argument is induction over ticks. If the invariants hold when the agent
//! starts, and every action keeps them whenever it is allowed to run, then they
//! hold at every tick, no matter which allowed action is picked each time. That
//! is why the intuition layer that picks them needs no trust.

mod advice;
pub mod kernel;
pub mod prover;
mod team;

pub use team::prove_team;

use crate::diag::{Diagnostic, Severity, Span};
use crate::linear::{Atom, Lin, Var};
use crate::model::{Action, Agent, Assert, Condition, Drift, Kind, Limit, RuleTrigger, Turn};
use crate::rational::Rat;
use crate::waves::Piece;
use kernel::{Certificate, Problem, Split};
use prover::Outcome;
use std::collections::{BTreeMap, BTreeSet};

/// Something that was proved, with the certificate the kernel accepted.
#[derive(Clone, Debug)]
pub struct Proof {
    /// What was proved, in plain words.
    pub claim: String,
    pub problem: Problem,
    pub certificate: Certificate,
}

/// What an obligation is about, for messages.
struct Claim<'a> {
    text: &'a str,
    span: Span,
    /// `None` for the start of the agent.
    action: Option<&'a Action>,
    /// What to do if it cannot be proved, if there is something better to say.
    help: Option<String>,
    /// Set if it is one of the claims about a `size`.
    piece: Option<&'a Piece>,
}

/// Returns the proofs that succeeded, and adds a message for each that failed.
pub fn prove(agent: &Agent, diags: &mut Vec<Diagnostic>) -> Vec<Proof> {
    let mut proofs = vec![];
    let mut found = vec![];
    let Some(agent) = &as_read(agent) else {
        diags.push(too_large(agent.span));
        return proofs;
    };
    if prove_all(agent, &mut found, &mut proofs).is_none() {
        found.push(too_large(agent.span));
    }
    if !found.iter().any(|d| d.severity == Severity::Error) {
        advice::advise(agent, &mut found);
    }
    diags.append(&mut found);
    proofs
}

/// What is there and what a sensor shows are two things. In a program one name stands for
/// both: whatever the agent decides or works out uses the reading, and every promise and
/// every assumption is about what is there. In a proof `Now` is what is there, so this
/// writes `Now + Error` wherever the program means the reading.
///
/// With `late` there is no such difference: a condition only counts as true if it is true
/// of everything that can still be there, and so also of what is there.
fn as_read(agent: &Agent) -> Option<Agent> {
    let mut out = agent.clone();
    out.quantities.iter_mut().filter(|q| q.late.is_some()).for_each(|q| q.error = Rat::ZERO);
    let agent = &out.clone();
    if agent.quantities.iter().all(|q| q.error.is_zero()) {
        return Some(out);
    }
    let read = |e: &mut Lin| -> Option<()> {
        for (v, k) in e.terms.clone() {
            if let Var::Now(i) = v {
                if !agent.quantities[i].error.is_zero() {
                    *e = e.add_scaled(k, &Lin::var(Var::Error(i)))?;
                }
            }
        }
        Some(())
    };
    let decisions = (out.start.iter_mut())
        .chain(out.fallback.lines.iter_mut().flatten().flat_map(|t| &mut t.requires))
        .chain(out.goals.iter_mut().flat_map(|g| &mut g.prefer));
    for c in decisions {
        read(&mut c.atom.expr)?;
    }
    for a in &mut out.actions {
        a.requires.iter_mut().try_for_each(|c| read(&mut c.atom.expr))?;
        a.effects.iter_mut().try_for_each(|e| read(&mut e.value))?;
    }
    for r in &mut out.rules {
        for t in &mut r.triggers {
            if let RuleTrigger::When(c) = t {
                read(&mut c.atom.expr)?;
            }
        }
        r.intends.iter_mut().flat_map(|i| &mut i.args).flatten().try_for_each(read)?;
    }
    Some(out)
}

/// How far each reading can be off. It is never outside of the range either.
fn errors(agent: &Agent) -> Option<Vec<Atom>> {
    let mut out = vec![];
    for (i, q) in agent.quantities.iter().enumerate().filter(|(_, q)| !q.error.is_zero()) {
        let off = Lin::var(Var::Error(i));
        out.push(Atom::ge(&off, &Lin::constant(q.error.neg()))?);
        out.push(Atom::ge(&Lin::constant(q.error), &off)?);
        if let Some((lo, hi)) = q.range {
            let shown = Lin::var(Var::Now(i)).add(&off)?;
            out.push(Atom::ge(&shown, &Lin::constant(lo))?);
            out.push(Atom::ge(&Lin::constant(hi), &shown)?);
        }
    }
    Some(out)
}

fn too_large(span: Span) -> Diagnostic {
    Diagnostic::error(span, "not proved: this proof is too large or its numbers are too precise")
}

fn prove_all(agent: &Agent, diags: &mut Vec<Diagnostic>, proofs: &mut Vec<Proof>) -> Option<()> {
    let start = start_problem(agent)?;
    if matches!(prover::solve(&start), Outcome::Refuted(_)) {
        let span = agent.start.first().map_or(agent.span, |c| c.span);
        diags.push(Diagnostic::error(span, match agent.relations.is_empty() {
            true => "this agent can never start: its start conditions contradict each other",
            false => "this agent can never start: its start conditions and relations contradict each other",
        }));
        return Some(());
    }
    let mut told = Told::default();
    for a in agent.asserts.iter() {
        if told.skips(a, diags) {
            continue;
        }
        let claim = Claim { text: &a.claim.text, span: a.claim.span, action: None, help: None, piece: a.piece.as_deref() };
        goal(agent, &start, &a.claim.atom, &a.when, at_start, claim, diags, proofs)?;
    }
    for (_, text, span, atom) in var_ranges(agent, Var::Now)? {
        goal(agent, &start, &atom, &[], |v| v, Claim { text: &text, span, action: None, help: None, piece: None }, diags, proofs)?;
    }

    for line in &agent.fallback.lines {
        fallback_fits(agent, line, diags, proofs)?;
    }

    // Each action: the invariants hold before it, and must hold after it.
    for (index, action) in agent.actions.iter().enumerate() {
        let mut step = always(agent)?;
        step.atoms.extend(action.requires.iter().map(|c| c.atom.clone()));
        step.atoms.extend(atoms_of_params(action)?);
        // One of several fallbacks can be meant for broken assumptions only.
        let f = &agent.fallback;
        let one_of_several = f.together.len() > 1
            && (f.together.contains(&index) || f.lines.iter().flatten().any(|t| t.reflex == index));
        if !one_of_several && matches!(prover::solve(&step), Outcome::Refuted(_)) {
            diags.push(
                Diagnostic::warning(action.span, format!("`{}` can never run", action.name))
                    .help("its `requires` contradicts the invariants or the declared ranges"),
            );
        }
        relations_stay_possible(agent, action, &step, &agent.relations, diags, proofs)?;
        let mut told = Told::default();
        for (i, a) in agent.asserts.iter().enumerate() {
            if told.skips(a, diags) {
                continue;
            }
            let mut after = step.clone();
            assume_near(&agent.asserts, i, &mut after)?;
            next_moment(agent, action, &mut after, &related(agent, mentioned(a)))?;
            let claim = Claim { text: &a.claim.text, span: a.claim.span, action: Some(action), help: None, piece: a.piece.as_deref() };
            goal(agent, &after, &a.claim.atom, &a.when, one_tick_later, claim, diags, proofs)?;
        }
        for (i, text, span, atom) in var_ranges(agent, Var::Next)? {
            let mut after = step.clone();
            transition(agent, action, &mut after, |q| q == i, true)?;
            let claim = Claim { text: &text, span, action: Some(action), help: None, piece: None };
            goal(agent, &after, &atom, &[], |v| v, claim, diags, proofs)?;
        }
    }
    Some(())
}

/// Proves that in every allowed situation the `requires` of at least one of these
/// reflexes is true, by refuting that all of them are false.
fn fallback_fits(agent: &Agent, line: &[Turn], diags: &mut Vec<Diagnostic>, proofs: &mut Vec<Proof>) -> Option<()> {
    if line.iter().any(|t| t.requires.is_empty()) {
        return Some(());
    }
    let mut p = always(agent)?;
    // Where nobody knows exactly what is there, maybe nobody knows that one of them is
    // allowed. Then the last one runs.
    let unclear = |t: &Turn| {
        let late = |v: &Var| matches!(v, Var::Now(i) if agent.quantities[*i].late.is_some());
        t.requires.iter().any(|c| c.sensed.is_none() && c.atom.expr.terms.keys().any(late))
    };
    let vague = line.iter().any(unclear);
    for (_, turn) in line.iter().enumerate().filter(|(i, t)| *i == line.len() - 1 || !unclear(t)) {
        // One false condition is enough to keep a reflex from running.
        let mut cases = vec![];
        for c in &turn.requires {
            cases.extend(c.atom.negations()?.into_iter().map(|n| vec![n]));
        }
        p.splits.push(Split { cases });
    }
    let names: Vec<String> = line.iter().map(|t| format!("`{}`", t.name)).collect();
    let (names, span) = (names.join(", "), line[0].span.to(line[line.len() - 1].span));
    match prover::solve(&p) {
        Outcome::Refuted(certificate) => match kernel::check(&p, &certificate) {
            Ok(()) => proofs.push(Proof {
                claim: format!("a fallback is allowed in every situation: {names}"),
                problem: p,
                certificate,
            }),
            Err(why) => diags.push(rejected_by_kernel(span, &why)),
        },
        Outcome::Possible(mut model) => {
            let about: BTreeSet<Var> = line.iter().flat_map(|t| &t.requires).flat_map(|c| c.atom.expr.terms.keys().copied()).collect();
            // The prover leaves out what is zero.
            about.iter().for_each(|v| _ = model.entry(*v).or_insert(Rat::ZERO));
            diags.push(
                Diagnostic::error(span, "there are situations in which no fallback is allowed")
                    .note(format!("counterexample: {}", describe(agent, None, &about, &model)))
                    .help(if vague { "a sensor is late, so nobody may know which of them is allowed, and then the last one runs. Name one at the end that is allowed in every situation" } else { "name another reflex that is allowed then, as in `fallback heat else cool else wait`, or add an invariant that excludes this" }),
            );
        }
        Outcome::GaveUp => diags.push(too_large(span)),
    }
    Some(())
}

/// What is true at any moment, if everything is as declared.
fn always(agent: &Agent) -> Option<Problem> {
    let mut p = Problem { atoms: ranges(agent, Var::Now, false)?, splits: vec![] };
    p.atoms.extend(errors(agent)?);
    // The pieces of a `size` are many, and seldom help with anything but each other.
    for a in agent.asserts.iter().chain(&agent.relations).filter(|a| a.piece.is_none()) {
        assume(a, &mut p)?;
    }
    Some(p)
}

/// If the claim with this index is a piece of a `size`, adds those that say something
/// similar. The pieces of one `size` follow each other, sector by sector.
fn assume_near(asserts: &[Assert], index: usize, p: &mut Problem) -> Option<()> {
    let Some(own) = &asserts[index].piece else { return Some(()) };
    let close = |a: &&Assert| a.piece.as_ref().is_some_and(|o| o.origin == own.origin && o.sector.abs_diff(own.sector) <= 1);
    let (before, after) = asserts.split_at(index);
    for other in before.iter().rev().take_while(close).chain(after.iter().take_while(close)) {
        if other.piece.as_ref().is_some_and(|o| o.is_near(own)) {
            assume(other, p)?;
        }
    }
    Some(())
}

/// What was already said about the pieces of a `size`. One message is enough for all.
#[derive(Default)]
struct Told {
    messages: usize,
    last: Option<usize>,
    done: BTreeSet<usize>,
}

impl Told {
    /// Whether this claim needs no proof, because the program is rejected anyway.
    fn skips(&mut self, a: &Assert, diags: &[Diagnostic]) -> bool {
        if diags.iter().any(|d| d.too_coarse) {
            return true;
        }
        let errors = diags.iter().filter(|d| d.severity == Severity::Error).count();
        if let (Some(last), true) = (self.last, errors > self.messages) {
            self.done.insert(last);
        }
        self.messages = errors;
        self.last = a.piece.as_ref().map(|p| p.origin);
        self.last.is_some_and(|o| self.done.contains(&o))
    }
}

/// These quantities, and all that relations connect with them.
fn related(agent: &Agent, mut about: BTreeSet<usize>) -> BTreeSet<usize> {
    let groups: Vec<BTreeSet<usize>> = agent.relations.iter().map(mentioned).collect();
    loop {
        let before = about.len();
        for g in &groups {
            if !g.is_disjoint(&about) {
                about.extend(g);
            }
        }
        if about.len() == before {
            return about;
        }
    }
}

/// Describes these quantities after the action, and the relations between them. The
/// action has to include everything that anybody does to them.
fn next_moment(agent: &Agent, action: &Action, p: &mut Problem, about: &BTreeSet<usize>) -> Option<()> {
    transition(agent, action, p, |q| about.contains(&q), true)?;
    for r in agent.relations.iter().filter(|r| mentioned(r).is_subset(about)) {
        let later = |c: &Condition| c.rename(one_tick_later);
        let later = Assert { claim: later(&r.claim)?, when: r.when.iter().map(later).collect::<Option<_>>()?, ..r.clone() };
        assume(&later, p)?;
    }
    Some(())
}

/// Assumptions that no world can meet would prove anything. So after every action
/// there has to be a next moment that meets the relations: the one in which nothing
/// moves by itself. It is always within the drift, whatever that is.
fn relations_stay_possible(
    agent: &Agent,
    action: &Action,
    step: &Problem,
    relations: &[Assert],
    diags: &mut Vec<Diagnostic>,
    proofs: &mut Vec<Proof>,
) -> Option<()> {
    for r in relations {
        let about = mentioned(r);
        let mut after = step.clone();
        transition(agent, action, &mut after, |q| about.contains(&q), false)?;
        let help = "a relation is assumed, so no action may contradict it. Let the action change both sides, or make the relation wider";
        let text = format!("{}` from `relation {}", r.claim.text, r.invariant);
        let claim = Claim { text: &text, span: r.claim.span, action: Some(action), help: Some(help.into()), piece: None };
        goal(agent, &after, &r.claim.atom, &r.when, one_tick_later, claim, diags, proofs)?;
    }
    Some(())
}

fn rejected_by_kernel(span: Span, why: &impl std::fmt::Debug) -> Diagnostic {
    Diagnostic::error(span, format!("internal error: the kernel rejected a proof ({why:?}), so this is not proved"))
}

/// What is known about the parameters of an action.
fn atoms_of_params(action: &Action) -> Option<Vec<Atom>> {
    let mut out = vec![];
    for (i, p) in action.params.iter().enumerate() {
        let v = Lin::var(Var::Param(i));
        out.push(Atom::ge(&v, &Lin::constant(p.lo))?);
        out.push(Atom::ge(&Lin::constant(p.hi), &v)?);
    }
    Some(out)
}

/// The quantities that an invariant is about.
fn mentioned(a: &Assert) -> BTreeSet<usize> {
    (a.when.iter().chain([&a.claim]))
        .flat_map(|c| c.atom.expr.terms.keys())
        .filter_map(|v| if let Var::Now(i) = v { Some(*i) } else { None })
        .collect()
}

/// What is known at the start: sensed values are in range and satisfy the
/// `start` conditions, and variables have their initial values.
fn start_problem(agent: &Agent) -> Option<Problem> {
    let mut p = Problem { atoms: ranges(agent, Var::Now, true)?, splits: vec![] };
    p.atoms.extend(errors(agent)?);
    for (i, q) in agent.quantities.iter().enumerate() {
        if let Kind::Var { init } = q.kind {
            p.atoms.push(Atom::eq(&Lin::var(Var::Now(i)), &Lin::constant(init))?);
        }
    }
    p.atoms.extend(agent.start.iter().map(|c| c.atom.clone()));
    for r in &agent.relations {
        assume(r, &mut p)?;
    }
    Some(p)
}

/// What is known about ranges. A variable's range is an obligation, so at the
/// start it must not be assumed.
fn ranges(agent: &Agent, var: fn(usize) -> Var, senses_only: bool) -> Option<Vec<Atom>> {
    let mut out = vec![];
    for (i, q) in agent.quantities.iter().enumerate() {
        if let (Some((lo, hi)), false) = (q.range, senses_only && matches!(q.kind, Kind::Var { .. })) {
            out.push(Atom::ge(&Lin::var(var(i)), &Lin::constant(lo))?);
            out.push(Atom::ge(&Lin::constant(hi), &Lin::var(var(i)))?);
        }
    }
    Some(out)
}

fn var_ranges(agent: &Agent, var: fn(usize) -> Var) -> Option<Vec<(usize, String, Span, Atom)>> {
    let mut out = vec![];
    for (i, q) in agent.quantities.iter().enumerate() {
        if let (Some((lo, hi)), Kind::Var { .. }) = (q.range, &q.kind) {
            let v = Lin::var(var(i));
            let low = Atom::ge(&v, &Lin::constant(lo))?;
            let high = Atom::ge(&Lin::constant(hi), &v)?;
            out.push((i, format!("{} >= {}", q.name, q.dim.show(lo)), q.span, low));
            out.push((i, format!("{} <= {}", q.name, q.dim.show(hi)), q.span, high));
        }
    }
    Some(out)
}

/// At the beginning nothing was different before.
fn at_start(v: Var) -> Var {
    match v {
        Var::Last(i) => Var::Now(i),
        other => other,
    }
}

/// What an invariant says after an action, whose problem calls the values before it `Now`.
fn one_tick_later(v: Var) -> Var {
    match v {
        Var::Now(i) => Var::Next(i),
        Var::Last(i) => Var::Now(i),
        other => other,
    }
}

/// Adds `claim when conditions` to what is known. What it says about an earlier tick
/// does not help with the next one, and leaving it out is always correct.
fn assume(a: &Assert, p: &mut Problem) -> Option<()> {
    let looks_back = |c: &Condition| c.atom.expr.terms.keys().any(|v| matches!(v, Var::Last(_)));
    if a.when.iter().chain([&a.claim]).any(looks_back) {
        return Some(());
    }
    if a.when.is_empty() {
        p.atoms.push(a.claim.atom.clone());
        return Some(());
    }
    let mut cases = vec![vec![a.claim.atom.clone()]];
    for w in &a.when {
        cases.extend(w.atom.negations()?.into_iter().map(|n| vec![n]));
    }
    p.splits.push(Split { cases });
    Some(())
}

/// Describes every value after the action. A sensor that reaches the end of its
/// range stays there, which gives three cases. Leaving out a quantity that nobody
/// asks about is always correct: less is known then. Without `drifts`, this is the one
/// moment in which nothing moves by itself.
fn transition(agent: &Agent, action: &Action, p: &mut Problem, about: impl Fn(usize) -> bool, drifts: bool) -> Option<()> {
    for (i, q) in agent.quantities.iter().enumerate().filter(|(i, _)| about(*i)) {
        let (now, next) = (Lin::var(Var::Now(i)), Lin::var(Var::Next(i)));
        let effect = action.effects.iter().find(|e| e.target == i);
        let moved = match effect {
            None => now,
            Some(e) if e.set => e.value.clone(),
            Some(e) => now.add(&e.value)?,
        };
        let (drift, range) = match (&q.kind, q.range) {
            (Kind::Var { .. }, _) | (Kind::Sense { .. }, None) => {
                p.atoms.push(Atom::eq(&next, &moved)?);
                continue;
            }
            (Kind::Sense { .. }, Some(r)) if !drifts => (Some(Drift { up: Some(Rat::ZERO), down: Some(Rat::ZERO) }), r),
            (Kind::Sense { drift }, Some(r)) => (*drift, r),
        };
        let (lo, hi) = (Lin::constant(range.0), Lin::constant(range.1));
        let Some(d) = drift else {
            p.atoms.push(Atom::ge(&next, &lo)?);
            p.atoms.push(Atom::ge(&hi, &next)?);
            continue;
        };
        let raw = moved.add(&drifting(i, d, p)?)?;
        if drifts {
            limited(i, &q.limits, p)?;
        }
        p.splits.push(Split {
            cases: vec![
                vec![Atom::eq(&next, &raw)?, Atom::ge(&raw, &lo)?, Atom::ge(&hi, &raw)?],
                vec![Atom::eq(&next, &lo)?, Atom::ge(&lo, &raw)?],
                vec![Atom::eq(&next, &hi)?, Atom::ge(&raw, &hi)?],
            ],
        });
    }
    Some(())
}

/// How far a quantity moves by itself. Nothing is known about a direction without a limit.
fn drifting(i: usize, d: Drift, p: &mut Problem) -> Option<Lin> {
    if d.up.is_some_and(|d| d.is_zero()) && d.down.is_some_and(|d| d.is_zero()) {
        return Some(Lin::default());
    }
    let v = Lin::var(Var::Drift(i));
    p.atoms.extend(within(&v, d)?);
    Some(v)
}

/// What a limit says about a drift.
fn within(v: &Lin, d: Drift) -> Option<Vec<Atom>> {
    let mut out = vec![];
    if let Some(down) = d.down {
        out.push(Atom::ge(v, &Lin::constant(down.neg()))?);
    }
    if let Some(up) = d.up {
        out.push(Atom::ge(&Lin::constant(up), v)?);
    }
    Some(out)
}

/// Adds the limits that depend on the situation before the action: each one holds, or
/// one of its conditions was false.
fn limited(i: usize, limits: &[Limit], p: &mut Problem) -> Option<()> {
    let v = Lin::var(Var::Drift(i));
    for l in limits {
        let mut cases = vec![within(&v, l.drift)?];
        for w in &l.when {
            cases.extend(w.atom.negations()?.into_iter().map(|n| vec![n]));
        }
        p.splits.push(Split { cases });
    }
    Some(())
}

/// Adds the opposite of `claim when conditions`.
fn goal_atoms(claim: &Atom, when: &[Condition], rename: impl Fn(Var) -> Var, p: &mut Problem) -> Option<()> {
    for w in when {
        p.atoms.push(w.atom.rename(&rename)?);
    }
    let mut opposite = claim.rename(&rename)?.negations()?;
    if opposite.len() == 1 {
        p.atoms.append(&mut opposite);
    } else {
        p.splits.push(Split { cases: opposite.into_iter().map(|a| vec![a]).collect() });
    }
    Some(())
}

/// Proves one claim by refuting its opposite.
#[allow(clippy::too_many_arguments)]
fn goal(
    agent: &Agent,
    known: &Problem,
    claim_atom: &Atom,
    when: &[Condition],
    rename: impl Fn(Var) -> Var,
    claim: Claim,
    diags: &mut Vec<Diagnostic>,
    proofs: &mut Vec<Proof>,
) -> Option<()> {
    let mut p = known.clone();
    goal_atoms(claim_atom, when, &rename, &mut p)?;
    let place = match claim.action {
        None => "when the agent starts".to_string(),
        Some(a) => format!("after `{}`", a.name),
    };
    match prover::solve(&p) {
        Outcome::Refuted(certificate) => match kernel::check(&p, &certificate) {
            Ok(()) => proofs.push(Proof {
                claim: format!("`{}` holds {place}", claim.text),
                problem: p,
                certificate,
            }),
            Err(why) => diags.push(rejected_by_kernel(claim.span, &why)),
        },
        Outcome::Possible(model) => {
            let mut relevant = relevant(&p);
            // The phases are not in the claim itself, because it is about one direction.
            for phase in claim.piece.iter().flat_map(|piece| &piece.waves).filter_map(|w| w.phase.as_ref()) {
                relevant.extend(phase.at.terms.keys().map(|v| rename(*v)));
            }
            let size = claim.piece.and_then(|piece| {
                piece.measure(|v| model.get(&rename(v)).copied().unwrap_or(Rat::ZERO)).map(|m| (piece, m))
            });
            if let Some((piece, (size, limit))) = size.filter(|(_, (size, limit))| size <= limit) {
                // Nothing is wrong with this one, so the pieces were not fine enough.
                let mut d = Diagnostic::error(claim.span, format!("cannot prove that `{}` holds {place}", claim.text))
                    .note(format!("here the size comes to {:.1}% of its limit, which is too close to be sure. Elsewhere it may be more", size / limit * 100.0))
                    .help("leave more room, or make the range of the phase narrower");
                d.too_coarse = piece.can_refine;
                diags.push(d);
                return Some(());
            }
            let help = no_limit(agent, &relevant, &model).or(claim.help).unwrap_or_else(|| match claim.action {
                None => "add what must be true at the beginning, as in `start when ...`".to_string(),
                Some(a) if a.requires.is_empty() && !a.is_reflex() => {
                    format!("add `requires ...` to `{}` so that it only runs when this is safe", a.name)
                }
                Some(a) => format!("tighten `{}`, or the ranges and drift it relies on", a.name),
            });
            diags.push(
                Diagnostic::error(claim.span, format!("cannot prove that `{}` holds {place}", claim.text))
                    .note(match size {
                        None => format!("counterexample: {}", describe(agent, claim.action, &relevant, &model)),
                        Some((_, (size, limit))) => format!(
                            "counterexample: {}. Together that is {:.0}% of the limit",
                            describe(agent, claim.action, &relevant, &model),
                            size / limit * 100.0
                        ),
                    })
                    .help(help),
            );
        }
        Outcome::GaveUp => diags.push(too_large(claim.span)),
    }
    Some(())
}

/// What to say if something went wrong in a direction that its `drift` leaves out.
fn no_limit(agent: &Agent, relevant: &BTreeSet<Var>, model: &BTreeMap<Var, Rat>) -> Option<String> {
    model.iter().filter(|(v, _)| relevant.contains(v)).find_map(|(v, value)| {
        let Var::Drift(i) = *v else { return None };
        let q = &agent.quantities[i];
        let Kind::Sense { drift: Some(d) } = q.kind else { return None };
        let (verb, word) = match value.is_neg() {
            true if d.down.is_none() => ("fall", "down"),
            false if d.up.is_none() && !value.is_zero() => ("rise", "up"),
            _ => return None,
        };
        Some(format!("nothing limits how far `{}` can {verb} in one tick. If something does, add `{word} ...` to its `drift`", q.name))
    })
}

/// Lists the values of a counterexample that matter.
fn describe(agent: &Agent, action: Option<&Action>, relevant: &BTreeSet<Var>, model: &BTreeMap<Var, Rat>) -> String {
    let mut parts = vec![];
    for (v, value) in model.iter().filter(|(v, _)| relevant.contains(v)) {
        parts.push(match *v {
            Var::Now(i) => format!("{} = {}", agent.quantities[i].name, agent.quantities[i].dim.show(*value)),
            Var::Next(i) => {
                format!("{} becomes {}", agent.quantities[i].name, agent.quantities[i].dim.show(*value))
            }
            Var::Param(i) => match action {
                Some(a) => format!("{} = {}", a.params[i].name, a.params[i].dim.show(*value)),
                None => continue,
            },
            Var::Last(_) => continue,
            Var::Drift(i) => {
                format!("{} drifts by {}", agent.quantities[i].name, agent.quantities[i].dim.show(*value))
            }
            Var::Error(i) => {
                let there = model.get(&Var::Now(i)).copied().unwrap_or(Rat::ZERO);
                let Some(shown) = there.add(*value) else { continue };
                format!("{} is read as {}", agent.quantities[i].name, agent.quantities[i].dim.show(shown))
            }
        });
    }
    // `Next` sorts between `Now` and `Param`, but reads best at the end.
    parts.sort_by_key(|s| s.contains(" becomes "));
    parts.join(", ")
}

/// Variables connected to the failed claim, which is the last thing added.
fn relevant(p: &Problem) -> BTreeSet<Var> {
    let last = p.atoms.last().into_iter().chain(p.splits.last().into_iter().flat_map(|s| s.cases.iter().flatten()));
    let mut seen: BTreeSet<Var> = match p.atoms.last() {
        Some(a) if !a.expr.is_constant() => a.expr.terms.keys().copied().collect(),
        _ => last.flat_map(|a| a.expr.terms.keys().copied()).collect(),
    };
    // The claim is false for any value, so show the conditions.
    if seen.is_empty() {
        seen = p.atoms.iter().flat_map(|a| a.expr.terms.keys().copied()).collect();
    }
    loop {
        let before = seen.len();
        let groups = (p.atoms.iter().map(std::slice::from_ref))
            .chain(p.splits.iter().flat_map(|s| s.cases.iter().map(Vec::as_slice)));
        for g in groups {
            for a in g {
                if a.expr.terms.keys().any(|v| seen.contains(v)) {
                    seen.extend(a.expr.terms.keys().copied());
                }
            }
        }
        if seen.len() == before {
            return seen;
        }
    }
}

/// Values for every quantity that satisfy the start conditions, if there are any, and how
/// far the reading of each is off then. That is zero wherever possible.
pub fn starting_point(agent: &Agent) -> Option<(Vec<Rat>, Vec<Rat>)> {
    let first = agent;
    let agent = &as_read(agent)?;
    let wrong = start_problem(agent)?;
    let mut exact = wrong.clone();
    for (i, _) in agent.quantities.iter().enumerate().filter(|(_, q)| !q.error.is_zero()) {
        exact.atoms.push(Atom::eq(&Lin::var(Var::Error(i)), &Lin::default())?);
    }
    // An agent only starts if everything that can be there is fine, so leave room for that.
    let mut roomy = exact.clone();
    for c in &agent.start {
        let mut expr = c.atom.expr.clone();
        for (v, k) in &c.atom.expr.terms {
            let Var::Now(i) = *v else { continue };
            let (down, up) = first.quantities[i].at_rest()?;
            expr = expr.add(&Lin::constant(if k.is_neg() { k.mul(up)? } else { k.neg().mul(down)? }))?;
        }
        roomy.atoms.push(Atom::new(expr, c.atom.rel));
    }
    [roomy, exact, wrong].iter().find_map(|p| {
        let Outcome::Possible(m) = prover::solve(p) else { return None };
        let all = |var: fn(usize) -> Var| (0..agent.quantities.len()).map(|i| m.get(&var(i)).copied().unwrap_or(Rat::ZERO)).collect();
        Some((all(Var::Now), all(Var::Error)))
    })
}
