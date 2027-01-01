//! Warnings about programs that are proved and still may not mean what they seem
//! to. Nothing here affects what is accepted.

use super::{always, assume, atoms_of_params, describe, goal_atoms, mentioned, ranges, transition};
use crate::diag::Diagnostic;
use crate::linear::{Atom, Lin, Rel, Var};
use crate::model::{Action, Agent, Assert, Condition, Kind, RuleTrigger};
use crate::proof::kernel::{Problem, Split};
use crate::proof::prover::{self, Outcome};
use std::collections::BTreeSet;

/// Expects an agent that was proved.
pub fn advise(agent: &Agent, diags: &mut Vec<Diagnostic>) {
    invariants(agent, &agent.asserts, diags);
    // Leaving out advice is always correct, so an overflow ends it quietly.
    let _ = rules(agent, diags);
    let _ = goals(agent, diags);
    let known = diags.len();
    let _ = one_way(agent, diags);
    if diags.len() == known {
        let _ = trap(agent, diags);
    }
    turns(agent, diags);
}

fn impossible(p: &Problem) -> bool {
    matches!(prover::solve(p), Outcome::Refuted(_))
}

/// Invariants that say nothing beyond the declared ranges.
pub fn invariants(agent: &Agent, asserts: &[Assert], diags: &mut Vec<Diagnostic>) {
    let mut sizes = BTreeSet::new();
    for a in asserts {
        let Some(piece) = &a.piece else {
            let _ = invariant(agent, a, diags);
            continue;
        };
        // One piece alone often says nothing. It matters if none of them does.
        if sizes.insert(piece.origin) {
            let all = asserts.iter().filter(|o| o.piece.as_ref().is_some_and(|p| p.origin == piece.origin));
            let mut found = vec![];
            for (i, o) in all.enumerate() {
                let _ = invariant(agent, o, &mut found);
                if found.len() <= i {
                    break;
                }
            }
            if found.len() == asserts.iter().filter(|o| o.piece.as_ref().is_some_and(|p| p.origin == piece.origin)).count() {
                diags.extend(found.into_iter().next());
            }
        }
    }
}

fn invariant(agent: &Agent, a: &Assert, diags: &mut Vec<Diagnostic>) -> Option<()> {
    let mut p = Problem { atoms: ranges(agent, Var::Now, false)?, splits: vec![] };
    p.atoms.extend(ranges(agent, Var::Last, false)?);
    p.atoms.extend(a.when.iter().map(|w| w.atom.clone()));
    if impossible(&p) {
        diags.push(
            Diagnostic::warning(a.claim.span, format!("`{}` never has to hold, because its `when` can never be true", a.claim.text))
                .help("the `when` contradicts the declared ranges"),
        );
        return Some(());
    }
    // The range of a `var` is proved, but that of a sensor is only assumed.
    let mut p = Problem { atoms: ranges(agent, Var::Now, true)?, splits: vec![] };
    p.atoms.extend(ranges(agent, Var::Last, true)?);
    goal_atoms(&a.claim.atom, &a.when, |v| v, &mut p)?;
    if impossible(&p) {
        let mut sensed = mentioned(a).into_iter().map(|i| &agent.quantities[i]).filter(|q| matches!(q.kind, Kind::Sense { .. }));
        let whose = sensed.next().map_or("its sensors".to_string(), |q| format!("`{}`", q.name));
        diags.push(
            Diagnostic::warning(a.claim.span, format!("`{}` is assumed here and not proved", a.claim.text))
                .note(format!("the declared range of {whose} already says it, so it does not hold any action back"))
                .help("a range is everything that can be measured. Make it as wide as what could really happen"),
        );
        return Some(());
    }
    for r in &agent.relations {
        assume(r, &mut p)?;
    }
    if impossible(&p) {
        diags.push(
            Diagnostic::warning(a.claim.span, format!("`{}` is assumed here and not proved", a.claim.text))
                .note("the relations already say it, so it does not hold any action back")
                .help("a relation is about the world. Assume only what is true whatever the agent does"),
        );
    }
    Some(())
}

fn with(p: &Problem, conditions: &[Condition]) -> Problem {
    let mut p = p.clone();
    p.atoms.extend(conditions.iter().map(|c| c.atom.clone()));
    p
}

/// Rules that never do anything.
fn rules(agent: &Agent, diags: &mut Vec<Diagnostic>) -> Option<()> {
    let always = always(agent)?;
    for rule in &agent.rules {
        let when: Vec<Condition> = (rule.triggers.iter())
            .filter_map(|t| if let RuleTrigger::When(c) = t { Some(c.clone()) } else { None })
            .collect();
        if when.is_empty() {
            continue;
        }
        let here = with(&always, &when);
        if impossible(&here) {
            diags.push(
                Diagnostic::warning(when[0].span, "this rule can never apply")
                    .help("its conditions contradict each other, an invariant or a declared range"),
            );
            continue;
        }
        for intend in &rule.intends {
            let action = &agent.actions[intend.action];
            let mut p = with(&here, &action.requires);
            p.atoms.extend(atoms_of_params(action)?);
            let args = intend.args.as_deref().unwrap_or_default();
            for (i, v) in args.iter().enumerate().filter(|(i, _)| intend.about != Some(*i)) {
                p.atoms.push(Atom::eq(&Lin::var(Var::Param(i)), v)?);
            }
            // An action that can never run at all has its own warning.
            if impossible(&p) && !impossible(&with(&always, &action.requires)) {
                let name = &action.name;
                let why = if args.iter().all(Lin::is_constant) {
                    format!("the `requires` of `{name}` contradicts the conditions of this rule")
                } else {
                    format!("what this rule asks for is never in the range of `{name}`, or its `requires` is false")
                };
                diags.push(Diagnostic::warning(when[0].span, format!("`{name}` can never run when this is true")).help(why));
            }
        }
    }
    Some(())
}

fn goals(agent: &Agent, diags: &mut Vec<Diagnostic>) -> Option<()> {
    let always = always(agent)?;
    for c in agent.goals.iter().flat_map(|g| &g.prefer) {
        if impossible(&with(&always, std::slice::from_ref(c))) {
            diags.push(
                Diagnostic::warning(c.span, format!("`{}` can never be reached", c.text))
                    .help("it contradicts an invariant or a declared range"),
            );
        }
    }
    Some(())
}

/// Finds a condition that everything but the fallback needs, and that never
/// becomes true again after it was false.
fn one_way(agent: &Agent, diags: &mut Vec<Diagnostic>) -> Option<()> {
    let always = always(agent)?;
    let others: Vec<_> = agent.actions.iter().enumerate().filter(|(i, _)| !agent.fallback.together.contains(i)).map(|(_, a)| a).collect();
    let Some((first, rest)) = others.split_first() else { return Some(()) };
    let mut seen = BTreeSet::new();
    for c in &first.requires {
        // Equations are left out: their opposite is two cases, and they are rare here.
        let about: BTreeSet<usize> =
            c.atom.expr.terms.keys().filter_map(|v| if let Var::Now(i) = v { Some(*i) } else { None }).collect();
        if c.atom.rel == Rel::Eq || about.len() != c.atom.expr.terms.len() || !seen.insert(c.text.clone()) {
            continue;
        }
        let mut lost = always.clone();
        lost.atoms.extend(c.atom.negations()?);
        let needed = rest.iter().all(|a| impossible(&with(&lost, &a.requires)));
        if !needed || impossible(&lost) {
            continue;
        }
        // While it is lost only the fallback runs. Can that bring it back?
        let mut stays = true;
        for f in &agent.fallback.together {
            let mut back = with(&lost, &agent.actions[*f].requires);
            transition(agent, &agent.actions[*f], &mut back, |q| about.contains(&q), true)?;
            back.atoms.push(c.atom.rename(later)?);
            stays &= impossible(&back);
        }
        if !stays {
            continue;
        }
        // Can it get lost at all?
        for action in &agent.actions {
            let mut p = with(&always, &action.requires);
            p.atoms.extend(atoms_of_params(action)?);
            p.atoms.push(c.atom.clone());
            transition(agent, action, &mut p, |q| about.contains(&q), true)?;
            p.atoms.extend(c.atom.rename(later)?.negations()?);
            if matches!(prover::solve(&p), Outcome::Possible(_)) {
                diags.push(
                    Diagnostic::warning(c.span, format!("`{}` can get stuck", agent.name))
                        .note(format!("`{}` can make `{}` false, and then it stays false", action.name, c.text))
                        .note("every action needs it, so from then on only the fallback runs")
                        .help("this is safe. If it is not what you want, let the fallback or another action bring it back"),
                );
                return Some(());
            }
        }
    }
    Some(())
}

/// How many questions the search for a trap may ask the prover.
const PATIENCE: usize = 1000;

/// Finds a situation in which each action lacks something, maybe each something else, and
/// that the fallback never leaves. Proved and useless: a robot that walks backwards for
/// ever, because nothing that it may do then slows it down.
fn trap(agent: &Agent, diags: &mut Vec<Diagnostic>) -> Option<()> {
    let mut choices: Vec<(&Action, Vec<Lack>)> = vec![];
    for (i, action) in agent.actions.iter().enumerate() {
        if !agent.fallback.together.contains(&i) {
            let ways = action.requires.iter().map(|c| lack(agent, action, c)).collect::<Option<Vec<_>>>()?;
            choices.push((action, ways.into_iter().flatten().collect()));
        }
    }
    // With few ways to choose from first, dead ends show early.
    choices.sort_by_key(|(_, ways)| ways.len());
    if choices.first().is_none_or(|(_, ways)| ways.is_empty()) {
        return Some(());
    }
    let mut search = Search { agent, always: always(agent)?, asked: 0 };
    let Some(found) = search.choose(&choices, &mut vec![])? else { return Some(()) };
    let here = search.within(&found);
    let Outcome::Possible(mut model) = prover::solve(&here) else { return Some(()) };
    let about: BTreeSet<Var> = found.iter().flat_map(|l| l.atom.expr.terms.keys().copied()).collect();
    // The prover leaves out what is zero.
    about.iter().for_each(|v| _ = model.entry(*v).or_default());
    let mut d = Diagnostic::warning(found[0].needs.span, format!("`{}` can get stuck", agent.name))
        .note(format!("for example with {}, only the fallback can run, and it never changes that", describe(agent, None, &about, &model)));
    for ((action, _), l) in choices.iter().zip(&found).take(4) {
        d = d.note(format!("`{}` needs `{}`", action.name, l.needs.text));
    }
    diags.push(d.help("this is safe. If it is not what you want, let the fallback or another action lead out of it"));
    Some(())
}

/// A condition that an action needs, and what is true while nothing can meet it.
#[derive(Clone)]
struct Lack {
    needs: Condition,
    atom: Atom,
}

/// `None` inside if the condition can be met again at any time.
fn lack(agent: &Agent, action: &Action, c: &Condition) -> Option<Option<Lack>> {
    // The opposite of an equation is two cases, and equations are rare here.
    if c.atom.rel == Rel::Eq {
        return Some(None);
    }
    let mut atom = c.atom.negations()?.remove(0);
    for (v, k) in atom.expr.terms.clone() {
        // It has to be out of reach for every parameter, whatever a sensor shows, and wherever it jumps.
        let (lo, hi) = match v {
            Var::Param(i) => (action.params[i].lo, action.params[i].hi),
            Var::Error(i) => (agent.quantities[i].error.neg(), agent.quantities[i].error),
            Var::Now(i) => match (&agent.quantities[i].kind, agent.quantities[i].range) {
                (Kind::Sense { drift: None }, Some(r)) => r,
                (Kind::Sense { drift: None }, None) => return Some(None),
                _ => continue,
            },
            _ => return Some(None),
        };
        let worst = if k.is_neg() { hi } else { lo };
        atom.expr = atom.expr.add_scaled(k, &Lin::constant(worst))?.add_scaled(k.neg(), &Lin::var(v))?;
    }
    Some(Some(Lack { needs: c.clone(), atom }))
}

struct Search<'a> {
    agent: &'a Agent,
    always: Problem,
    asked: usize,
}

impl Search<'_> {
    fn within(&self, lacks: &[Lack]) -> Problem {
        let mut p = self.always.clone();
        p.atoms.extend(lacks.iter().map(|l| l.atom.clone()));
        p
    }

    /// Picks one way for every action, so that the fallback stays within all of them.
    /// The outer `None` ends the search.
    fn choose(&mut self, choices: &[(&Action, Vec<Lack>)], lacks: &mut Vec<Lack>) -> Option<Option<Vec<Lack>>> {
        let Some((_, ways)) = choices.get(lacks.len()) else {
            return Some((self.stays(lacks)? && self.entered(lacks)?).then(|| lacks.clone()));
        };
        for way in ways {
            lacks.push(way.clone());
            self.ask()?;
            if !impossible(&self.within(lacks)) {
                if let Some(found) = self.choose(choices, lacks)? {
                    return Some(Some(found));
                }
            }
            lacks.pop();
        }
        Some(None)
    }

    fn ask(&mut self) -> Option<()> {
        self.asked += 1;
        (self.asked <= PATIENCE).then_some(())
    }

    /// One tick of this action.
    fn step(&self, mut p: Problem, action: &Action, lacks: &[Lack]) -> Option<Problem> {
        let about = |q| lacks.iter().any(|l| l.atom.expr.terms.contains_key(&Var::Now(q)));
        p.atoms.extend(action.requires.iter().map(|c| c.atom.clone()));
        p.atoms.extend(atoms_of_params(action)?);
        transition(self.agent, action, &mut p, about, true)?;
        Some(p)
    }

    fn stays(&mut self, lacks: &[Lack]) -> Option<bool> {
        for f in &self.agent.fallback.together {
            let after = self.step(self.within(lacks), &self.agent.actions[*f], lacks)?;
            for l in lacks {
                self.ask()?;
                let mut out = after.clone();
                out.atoms.extend(l.atom.rename(later)?.negations()?);
                if !impossible(&out) {
                    return Some(false);
                }
            }
        }
        Some(true)
    }

    /// Whether one tick can lead there from outside.
    fn entered(&mut self, lacks: &[Lack]) -> Option<bool> {
        let mut outside = self.always.clone();
        let mut cases = vec![];
        for l in lacks {
            cases.extend(l.atom.negations()?.into_iter().map(|n| vec![n]));
        }
        outside.splits.push(Split { cases });
        for action in &self.agent.actions {
            self.ask()?;
            let mut p = self.step(outside.clone(), action, lacks)?;
            for l in lacks {
                p.atoms.push(l.atom.rename(later)?);
            }
            if matches!(prover::solve(&p), Outcome::Possible(_)) {
                return Some(true);
            }
        }
        Some(false)
    }
}

fn later(v: Var) -> Var {
    if let Var::Now(i) = v { Var::Next(i) } else { v }
}

/// Reflexes of a `fallback` after one that is always allowed.
fn turns(agent: &Agent, diags: &mut Vec<Diagnostic>) {
    for line in &agent.fallback.lines {
        let Some(first) = line.iter().position(|t| t.requires.is_empty()) else { continue };
        if let Some(t) = line.get(first + 1) {
            diags.push(
                Diagnostic::warning(t.span, format!("`{}` can never have its turn", t.name))
                    .note(format!("`{}` comes before it and is always allowed", line[first].name))
                    .help(format!("give `{}` a `requires`, or change the order", line[first].name)),
            );
        }
    }
}
