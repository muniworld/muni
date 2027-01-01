//! Several agents that act at the same time, seen as one.
//!
//! A team gives its members names, says which of their quantities are really the
//! same thing, and adds invariants over all of them. This module turns it into
//! one large agent, the joint agent, which the proof core and a simulator can use.

use crate::ast;
use crate::diag::{closest, Diagnostic, Span};
use crate::linear::Var;
use crate::model::{duplicate, expect_dim, overflow, Action, Agent, Assert, Condition, Cx, Drift, Effect, Fallback, Kind, Limit, Param, Quantity, R};
use crate::rational::Rat;
use crate::units::{self, Dim, RATIO};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Team {
    pub name: String,
    pub members: Vec<Member>,
    pub links: Vec<Link>,
    /// The invariants of the team, over the quantities of `joint`.
    pub asserts: Vec<Assert>,
    /// All members as one agent. It has the actions of each member, named as in
    /// `left.charge`, but never runs by itself: a tick is one action of every member.
    pub joint: Agent,
}

#[derive(Clone, Debug)]
pub struct Member {
    pub name: String,
    /// Index of the agent in the program.
    pub agent: usize,
    /// For each quantity of the agent, its index in the joint agent.
    pub places: Vec<usize>,
    /// Index of its first action in the joint agent. The others follow.
    pub first_action: usize,
}

/// Quantities of several members that are the same thing.
#[derive(Clone, Debug)]
pub struct Link {
    /// Index in the joint agent.
    pub joint: usize,
    /// Members and the quantities by which they know it.
    pub ends: Vec<(usize, usize)>,
    pub span: Span,
}

impl Team {
    /// The members whose actions can change a quantity of the joint agent.
    pub fn movers(&self, agents: &[Agent], joint: usize) -> Vec<usize> {
        let changes = |m: &Member| {
            agents[m.agent].actions.iter().flat_map(|a| &a.effects).any(|e| m.places[e.target] == joint)
        };
        (0..self.members.len()).filter(|m| changes(&self.members[*m])).collect()
    }

    /// What happens when each of some members runs one of its actions at the same time.
    pub fn together(&self, actions: &[usize]) -> Option<Action> {
        let first = &self.joint.actions[*actions.first()?];
        let mut out = Action { name: String::new(), params: vec![], requires: vec![], effects: vec![], ..first.clone() };
        for a in actions.iter().map(|a| &self.joint.actions[*a]) {
            let offset = out.params.len();
            let shift = |v| match v {
                Var::Param(i) => Var::Param(i + offset),
                other => other,
            };
            if offset > 0 || !out.name.is_empty() {
                out.name.push_str(" + ");
            }
            out.name.push_str(&a.name);
            out.params.extend(a.params.iter().cloned());
            for c in &a.requires {
                out.requires.push(c.rename(shift)?);
            }
            for e in &a.effects {
                let value = e.value.rename(shift)?;
                match out.effects.iter_mut().find(|o| o.target == e.target) {
                    // Only sensed quantities are shared, and their effects add up.
                    Some(o) => o.value = o.value.add(&value)?,
                    None => out.effects.push(Effect { value, ..e.clone() }),
                }
            }
        }
        Some(out)
    }
}

/// Where a member's quantity ended up.
fn find_end(name: &ast::Name, members: &[Member], agents: &[Agent]) -> R<(usize, usize)> {
    let known = || members.iter().map(|m| m.name.as_str());
    let (member, quantity) = name.text.split_once('.').ok_or_else(|| {
        Diagnostic::error(name.span, format!("`{}` does not say whose quantity this is", name.text))
            .help("write the member first, as in `left.speed`")
    })?;
    let m = members.iter().position(|m| m.name == member).ok_or_else(|| {
        let d = Diagnostic::error(name.span, format!("this team has no member `{member}`"));
        match closest(member, known()) {
            Some(c) => d.help(format!("did you mean `{c}`?")),
            None => d.help(format!("its members are: {}", known().collect::<Vec<_>>().join(", "))),
        }
    })?;
    let agent = &agents[members[m].agent];
    let q = agent.quantities.iter().position(|q| q.name == quantity).ok_or_else(|| {
        let d = Diagnostic::error(name.span, format!("`{}` has no quantity `{quantity}`", agent.name));
        match closest(quantity, agent.quantities.iter().map(|q| q.name.as_str())) {
            Some(c) => d.help(format!("did you mean `{member}.{c}`?")),
            None => d,
        }
    })?;
    Ok((m, q))
}

/// What the ends of one `link` have in common.
fn join(l: &ast::Link, ends: &[(usize, usize)], members: &[Member], agents: &[Agent], drift: Option<Drift>) -> R<Quantity> {
    let of = |(m, q): (usize, usize)| &agents[members[m].agent].quantities[q];
    let error = |i: usize, text: String| Diagnostic::error(l.ends[i].span, text);
    for (i, e) in ends.iter().enumerate() {
        expect_dim(of(*e).dim, of(ends[0]).dim, l.ends[i].span)?;
        if ends[..i].iter().any(|o| o.0 == e.0) {
            return Err(error(i, format!("`{}` is linked to itself", members[e.0].name)));
        }
    }
    let owners: Vec<usize> = (0..ends.len()).filter(|i| matches!(of(ends[*i]).kind, Kind::Var { .. })).collect();
    let owner = owners.first().copied().unwrap_or(0);
    let mut out = of(ends[owner]).clone();
    out.name = l.ends[owner].text.clone();
    out.span = l.span;
    // What a member assumes about it is proved, and does not limit the others.
    out.limits = vec![];
    if owners.is_empty() {
        let help = "write what happens without the members, as in `drift 0.1m`, or `drift 0m` if nothing does";
        let drift = drift.ok_or_else(|| Diagnostic::error(l.span, "how far can this move by itself in one tick?").help(help))?;
        for (i, e) in ends.iter().enumerate() {
            if of(*e).range != out.range {
                return Err(error(i, format!("`{}` and `{}` have different ranges", l.ends[i].text, l.ends[0].text)));
            }
            if of(*e).error != out.error {
                return Err(error(i, format!("`{}` and `{}` can be off by different amounts", l.ends[i].text, l.ends[0].text))
                    .help("there is one reading for all of them, so write the same `give or take` in each agent"));
            }
            if of(*e).late != out.late {
                return Err(error(i, format!("`{}` and `{}` are not equally late", l.ends[i].text, l.ends[0].text))
                    .help("there is one reading for all of them, so write the same `late` in each agent"));
            }
        }
        out.kind = Kind::Sense { drift: Some(drift) };
        return Ok(out);
    }
    if owners.len() > 1 {
        return Err(error(owners[1], "only one member can own a linked `var`".into())
            .help("let the others `sense` it instead"));
    }
    if drift.is_some() {
        return Err(Diagnostic::error(l.span, format!("only `{}` changes this, so it has no `drift`", out.name)));
    }
    let inside = |inner: (Rat, Rat), outer: (Rat, Rat)| {
        let le = |a: Rat, b: Rat| a.checked_cmp(b).is_some_and(|o| o.is_le());
        le(outer.0, inner.0) && le(inner.1, outer.1)
    };
    for (i, e) in ends.iter().enumerate().filter(|(i, _)| *i != owner) {
        let agent = &agents[members[e.0].agent];
        if agent.actions.iter().any(|a| a.effects.iter().any(|f| f.target == e.1)) {
            return Err(error(i, format!("`{}` changes this, but it belongs to `{}`", members[e.0].name, out.name)));
        }
        if !of(*e).range.is_some_and(|outer| out.range.is_some_and(|inner| inside(inner, outer))) {
            return Err(error(i, format!("`{}` can leave the range of `{}`", out.name, l.ends[i].text))
                .help("give the `var` a range that lies within the range of every `sense` it is linked to"));
        }
    }
    Ok(out)
}

pub(crate) fn resolve(src: &str, t: &ast::Team, agents: &[Agent], consts: &BTreeMap<String, (Rat, Dim)>, fineness: usize) -> R<Team> {
    let mut members: Vec<Member> = vec![];
    for (name, agent) in &t.members {
        if members.iter().any(|m| m.name == name.text) {
            return Err(duplicate(name));
        }
        let index = agents.iter().position(|a| a.name == agent.text).ok_or_else(|| {
            let d = Diagnostic::error(agent.span, format!("there is no agent `{}`", agent.text));
            match closest(&agent.text, agents.iter().map(|a| a.name.as_str())) {
                Some(c) => d.help(format!("did you mean `{c}`?")),
                None => d,
            }
        })?;
        members.push(Member { name: name.text.clone(), agent: index, places: vec![], first_action: 0 });
    }
    let Some(lead) = members.first().map(|m| &agents[m.agent]) else {
        return Err(Diagnostic::error(t.name.span, "a team needs members, as in `agent left: Charger`"));
    };
    for (m, (name, _)) in members.iter().zip(&t.members) {
        if agents[m.agent].tick != lead.tick {
            return Err(Diagnostic::error(name.span, "all members of a team need the same `tick`"));
        }
    }

    let time = units::type_named("time").unwrap_or(RATIO);
    let mut cx = Cx { src, consts: consts.clone(), quantities: vec![], params: vec![], aliases: BTreeMap::new(), fineness };
    if let Some(tick) = lead.tick {
        cx.consts.insert("tick".into(), (tick, time));
    }

    // Linked quantities come first, and then everything that only one member knows.
    let mut links: Vec<Link> = vec![];
    for l in &t.links {
        let ends = l.ends.iter().map(|e| find_end(e, &members, agents)).collect::<R<Vec<_>>>()?;
        if let Some(i) = ends.iter().position(|e| links.iter().any(|k| k.ends.contains(e))) {
            return Err(Diagnostic::error(l.ends[i].span, format!("`{}` is linked twice", l.ends[i].text))
                .help("one `link` can join more than two, as in `link a.x = b.x = c.x`"));
        }
        let dim = agents[members[ends[0].0].agent].quantities[ends[0].1].dim;
        let drift = l.drift.as_ref().map(|d| cx.drift(d, dim)).transpose()?;
        let joined = join(l, &ends, &members, agents, drift)?;
        for e in &l.ends {
            cx.aliases.insert(e.text.clone(), joined.name.clone());
        }
        links.push(Link { joint: cx.quantities.len(), ends, span: l.span });
        cx.quantities.push(joined);
    }
    let mut joint = Agent {
        name: t.name.text.clone(),
        quantities: vec![],
        start: vec![],
        actions: vec![],
        fallback: Fallback::default(),
        rules: vec![],
        asserts: vec![],
        relations: vec![],
        goals: vec![],
        span: t.name.span,
        ..lead.clone()
    };
    for (m, member) in members.iter_mut().enumerate() {
        let agent = &agents[member.agent];
        let own = |name: &str| format!("{}.{name}", member.name);
        for (q, quantity) in agent.quantities.iter().enumerate() {
            let linked = links.iter().find(|l| l.ends.contains(&(m, q))).map(|l| l.joint);
            member.places.push(linked.unwrap_or(cx.quantities.len()));
            if linked.is_none() {
                cx.quantities.push(Quantity { name: own(&quantity.name), ..quantity.clone() });
            }
        }
        let place = |v| match v {
            Var::Now(i) => Var::Now(member.places[i]),
            Var::Last(i) => Var::Last(member.places[i]),
            other => other,
        };
        let too_large = || overflow(t.name.span);
        let placed = |c: &Condition| c.rename(place).ok_or_else(too_large);
        let all = |cs: &[Condition]| cs.iter().map(placed).collect::<R<Vec<_>>>();
        joint.start.extend(all(&agent.start)?);
        for a in &agent.asserts {
            let piece = match &a.piece {
                Some(p) => Some(Box::new(p.rename(place).ok_or_else(too_large)?)),
                None => None,
            };
            joint.asserts.push(Assert { invariant: own(&a.invariant), claim: placed(&a.claim)?, when: all(&a.when)?, piece });
        }
        for a in &agent.relations {
            joint.relations.push(Assert { invariant: own(&a.invariant), claim: placed(&a.claim)?, when: all(&a.when)?, piece: None });
        }
        for (q, quantity) in agent.quantities.iter().enumerate() {
            if !links.iter().any(|l| l.ends.contains(&(m, q))) {
                cx.quantities[member.places[q]].limits =
                    quantity.limits.iter().map(|l| Ok(Limit { drift: l.drift, when: all(&l.when)? })).collect::<R<_>>()?;
            }
        }
        member.first_action = joint.actions.len();
        for a in &agent.actions {
            joint.actions.push(Action {
                name: own(&a.name),
                params: a.params.iter().map(|p| Param { name: own(&p.name), ..p.clone() }).collect(),
                requires: all(&a.requires)?,
                effects: (a.effects.iter())
                    .map(|e| {
                        let value = e.value.rename(place).ok_or_else(too_large)?;
                        Ok(Effect { target: member.places[e.target], set: e.set, value })
                    })
                    .collect::<R<_>>()?,
                ..a.clone()
            });
        }
    }

    joint.start.extend(cx.conditions(&t.start)?);
    let mut asserts = vec![];
    for (i, (name, claims)) in t.invariants.iter().enumerate() {
        if t.invariants[..i].iter().any(|o| o.0.text == name.text) {
            return Err(duplicate(name));
        }
        for x in claims {
            asserts.extend(cx.asserted(&name.text, x)?);
        }
    }
    joint.asserts.extend(asserts.iter().cloned());
    joint.quantities = cx.quantities;
    if joint.actions.len() > 1000 {
        return Err(overflow(t.name.span));
    }
    Ok(Team { name: t.name.text.clone(), members, links, asserts, joint })
}
