//! Proofs about agents that act at the same time.
//!
//! Each member was proved alone, on the assumption that the others change what it
//! senses by no more than its `drift`. Here that assumption is proved for every
//! linked quantity, and the invariants of the team for every combination of actions.

use super::{advice, assume, at_start, atoms_of_params, drifting, goal, mentioned, one_tick_later, ranges, start_problem, too_large, transition, Claim, Problem, Proof};
use crate::diag::{Diagnostic, Severity};
use crate::linear::{Atom, Lin, Var};
use crate::model::{Action, Agent, Assert, Kind};
use crate::proof::prover::{self, Outcome};
use crate::team::Team;
use std::collections::BTreeSet;

/// More would take too long. Splitting a team into smaller ones helps.
const MAX_COMBINATIONS: usize = 5000;

/// Expects that every member was proved. Returns the proofs that succeeded, and
/// adds a message for each that failed.
pub fn prove_team(team: &Team, agents: &[Agent], diags: &mut Vec<Diagnostic>) -> Vec<Proof> {
    let mut proofs = vec![];
    if prove_all(team, agents, diags, &mut proofs).is_none() {
        diags.push(too_large(team.joint.span));
    }
    proofs
}

fn prove_all(team: &Team, agents: &[Agent], diags: &mut Vec<Diagnostic>, proofs: &mut Vec<Proof>) -> Option<()> {
    let joint = &team.joint;
    let start = start_problem(joint)?;
    if matches!(prover::solve(&start), Outcome::Refuted(_)) {
        diags.push(
            Diagnostic::error(joint.span, "this team can never start: the start conditions of its members contradict each other")
                .help("a linked `sense` begins with the value of the `var` that it is linked to"),
        );
        return Some(());
    }
    for a in &team.asserts {
        let claim = Claim { text: &a.claim.text, span: a.claim.span, action: None, help: None };
        goal(joint, &start, &a.claim.atom, &a.when, at_start, claim, diags, proofs)?;
    }

    let mut now = Problem { atoms: ranges(joint, Var::Now, false)?, splits: vec![] };
    for a in &joint.asserts {
        assume(a, &mut now)?;
    }
    let mut left = MAX_COMBINATIONS;
    assumptions(team, agents, &now, &mut left, diags, proofs)?;
    for a in &team.asserts {
        invariant(team, agents, a, &now, &mut left, diags, proofs)?;
    }
    if !diags.iter().any(|d| d.severity == Severity::Error) {
        advice::invariants(joint, &team.asserts, diags);
    }
    Some(())
}

/// What is known when these actions run at the same time.
fn running(now: &Problem, action: &Action) -> Option<Problem> {
    let mut p = now.clone();
    p.atoms.extend(action.requires.iter().map(|c| c.atom.clone()));
    p.atoms.extend(atoms_of_params(action)?);
    Some(p)
}

fn invariant(
    team: &Team,
    agents: &[Agent],
    a: &Assert,
    now: &Problem,
    left: &mut usize,
    diags: &mut Vec<Diagnostic>,
    proofs: &mut Vec<Proof>,
) -> Option<()> {
    // Only what the claim is about can make it false.
    let about = mentioned(a);
    let movers: BTreeSet<usize> = about.iter().flat_map(|q| team.movers(agents, *q)).collect();
    // Without movers the environment can still change it, during any action.
    let movers = if movers.is_empty() { vec![0] } else { movers.into_iter().collect() };
    for choice in combinations(team, agents, &movers, left)? {
        let action = team.together(&choice)?;
        let mut step = running(now, &action)?;
        transition(&team.joint, &action, &mut step, |q| about.contains(&q))?;
        let help = (movers.len() > 1).then(|| {
            "all of them can act in the same tick, so each must leave room for what the others do".to_string()
        });
        let claim = Claim { text: &a.claim.text, span: a.claim.span, action: Some(&action), help };
        goal(&team.joint, &step, &a.claim.atom, &a.when, one_tick_later, claim, diags, proofs)?;
    }
    Some(())
}

/// What one member assumes about a linked quantity must be true of the others.
fn assumptions(
    team: &Team,
    agents: &[Agent],
    now: &Problem,
    left: &mut usize,
    diags: &mut Vec<Diagnostic>,
    proofs: &mut Vec<Proof>,
) -> Option<()> {
    for link in &team.links {
        let shared = &team.joint.quantities[link.joint];
        let movers = team.movers(agents, link.joint);
        for (m, q) in &link.ends {
            let member = &team.members[*m];
            let agent = &agents[member.agent];
            let seen = &agent.quantities[*q];
            // Without `drift` a member expects any change.
            let Kind::Sense { drift: Some(allowed) } = seen.kind else { continue };
            let others: Vec<usize> = movers.iter().copied().filter(|o| o != m).collect();
            for choice in combinations(team, agents, &others, left)? {
                let action = team.together(&choice);
                let mut p = match &action {
                    Some(a) => running(now, a)?,
                    None => now.clone(),
                };
                let effect = action.iter().flat_map(|a| &a.effects).find(|e| e.target == link.joint);
                let mut change = match effect {
                    None => Lin::default(),
                    Some(e) if e.set => e.value.sub(&Lin::var(Var::Now(link.joint)))?,
                    Some(e) => e.value.clone(),
                };
                if let Kind::Sense { drift: Some(own) } = shared.kind {
                    change = change.add(&drifting(link.joint, own, &mut p)?)?;
                }
                let mut claims = vec![];
                if let Some(up) = allowed.up {
                    let text = format!("{} rises by at most {}", shared.name, shared.dim.show(up));
                    claims.push((Atom::ge(&Lin::constant(up), &change)?, text));
                }
                if let Some(down) = allowed.down {
                    let text = format!("{} falls by at most {}", shared.name, shared.dim.show(down));
                    claims.push((Atom::ge(&change.add(&Lin::constant(down))?, &Lin::default())?, text));
                }
                for (atom, text) in claims {
                    let help = format!(
                        "`{}` relies on this: give `{}` a larger `drift` in `{}`, or let the others change it less",
                        member.name, seen.name, agent.name
                    );
                    let claim = Claim { text: &text, span: link.span, action: action.as_ref(), help: Some(help) };
                    goal(&team.joint, &p, &atom, &[], |v| v, claim, diags, proofs)?;
                }
            }
        }
    }
    Some(())
}

/// Every way in which these members can each pick one action, as indices into the
/// actions of the joint agent. `None` if there are too many.
fn combinations(team: &Team, agents: &[Agent], members: &[usize], left: &mut usize) -> Option<Vec<Vec<usize>>> {
    let mut out = vec![vec![]];
    for m in members {
        let member = &team.members[*m];
        let actions = member.first_action..member.first_action + agents[member.agent].actions.len();
        if out.len().checked_mul(actions.len())? > *left {
            return None;
        }
        out = out.iter().flat_map(|c| actions.clone().map(|a| [c.as_slice(), &[a]].concat())).collect();
    }
    *left -= out.len();
    Some(out)
}
