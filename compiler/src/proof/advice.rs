//! Warnings about programs that are proved and still may not mean what they seem
//! to. Nothing here affects what is accepted.

use super::{always, assume, atoms_of_params, goal_atoms, mentioned, ranges, transition};
use crate::diag::Diagnostic;
use crate::linear::{Atom, Lin, Rel, Var};
use crate::model::{Agent, Assert, Condition, Kind, RuleTrigger};
use crate::proof::kernel::Problem;
use crate::proof::prover::{self, Outcome};
use std::collections::BTreeSet;

/// Expects an agent that was proved.
pub fn advise(agent: &Agent, diags: &mut Vec<Diagnostic>) {
    invariants(agent, &agent.asserts, diags);
    // Leaving out advice is always correct, so an overflow ends it quietly.
    let _ = rules(agent, diags);
    let _ = goals(agent, diags);
    let _ = one_way(agent, diags);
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
            match &intend.args {
                None => p.atoms.extend(atoms_of_params(action)?),
                Some(args) => {
                    for (i, v) in args.iter().enumerate() {
                        p.atoms.push(Atom::eq(&Lin::var(Var::Param(i)), &Lin::constant(*v))?);
                    }
                }
            }
            // An action that can never run at all has its own warning.
            if impossible(&p) && !impossible(&with(&always, &action.requires)) {
                diags.push(
                    Diagnostic::warning(when[0].span, format!("`{}` can never run when this is true", action.name))
                        .help(format!("the `requires` of `{}` contradicts the conditions of this rule", action.name)),
                );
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
        let after = |v| if let Var::Now(i) = v { Var::Next(i) } else { v };
        // While it is lost only the fallback runs. Can that bring it back?
        let mut stays = true;
        for f in &agent.fallback.together {
            let mut back = with(&lost, &agent.actions[*f].requires);
            transition(agent, &agent.actions[*f], &mut back, |q| about.contains(&q), true)?;
            back.atoms.push(c.atom.rename(after)?);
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
            p.atoms.extend(c.atom.rename(after)?.negations()?);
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
