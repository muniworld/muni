use crate::late::Reach;
use muni_compiler::linear::{Atom, Lin, Rel, Var};
use muni_compiler::model::{Action, Agent, Assert, Condition, Drift, Intend, Kind, Quantity, Rule, RuleTrigger, Sensed};
use muni_compiler::{Domain, IntentState, Rat, Report};
use muni_interfaces::{
    CandidateRecord, Command, CueQuery, CueRecord, IntuitionLayer, TickRecord, Varies, Verdict, World,
};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartError {
    NotProved,
    NoSuchAgent(String),
    NoSuchTeam(String),
    SensorFailed(String),
    /// A start condition or a declared range is false right now.
    NotReady(String),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::NotProved => write!(f, "this program is not proved, so it cannot run"),
            StartError::NoSuchAgent(n) => write!(f, "there is no agent `{n}`"),
            StartError::NoSuchTeam(n) => write!(f, "there is no team `{n}`"),
            StartError::SensorFailed(n) => write!(f, "cannot start: no reading for `{n}`"),
            StartError::NotReady(c) => write!(f, "cannot start: `{c}` is not true"),
        }
    }
}
impl std::error::Error for StartError {}

/// The numbers no longer fit an exact representation. The runtime stops
/// rather than rounding, because a rounded value is not what was proved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Halt;
impl fmt::Display for Halt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stopped: a value can no longer be represented exactly")
    }
}
impl std::error::Error for Halt {}

/// What is known about every quantity at one moment.
#[derive(Clone, Debug)]
pub(crate) struct Moment {
    /// The reading, or the middle of what can be there if the sensor is late.
    pub values: Vec<Rat>,
    /// How far off that can be.
    pub off: Vec<Rat>,
    /// The same, but only for late sensors. A decision has to be right for all of this.
    pub doubt: Vec<Rat>,
}

pub struct Executor<'a> {
    agent: &'a Agent,
    now: Moment,
    /// What the last action was decided on.
    last: Moment,
    /// The last reading of each quantity, and what can still be there if its sensor is late.
    shown: Vec<Rat>,
    reach: Vec<Option<Reach>>,
    /// The readings that the assumptions allow next, for sensed quantities.
    allowed: Vec<Option<(Rat, Rat)>>,
    /// Sensed quantities whose last reading was missing or outside of its range.
    unknown: Vec<bool>,
    tick: u64,
}

/// A rule's suggestion, before it is checked.
struct Candidate<'a> {
    rule: &'a Rule,
    intend: &'a Intend,
    confidence: f64,
    intensity: f64,
}

impl<'a> Executor<'a> {
    /// Picks the named agent, or the first one, and checks that it may start.
    pub fn start(report: &'a Report, name: Option<&str>, world: &mut dyn World) -> Result<Self, StartError> {
        let program = report.proved_program().ok_or(StartError::NotProved)?;
        let agent = match name {
            None => program.agents.first(),
            Some(n) => program.agents.iter().find(|a| a.name == n),
        }
        .ok_or_else(|| StartError::NoSuchAgent(name.unwrap_or("").into()))?;
        let mut values: Vec<Rat> = vec![];
        for q in &agent.quantities {
            values.push(match q.kind {
                Kind::Var { init } => init,
                Kind::Sense { .. } => {
                    let v = world.sense(&q.name).ok_or_else(|| StartError::SensorFailed(q.name.clone()))?;
                    if let Some((lo, hi)) = q.range.filter(|r| !within(v, *r)) {
                        let text = format!("{} in {}..{}", q.name, q.dim.show(lo), q.dim.show(hi));
                        return Err(StartError::NotReady(text));
                    }
                    v
                }
            });
        }
        let too_long = |q: &Quantity| StartError::NotReady(q.name.clone());
        let n = agent.quantities.len();
        let shown = values.clone();
        let off = agent.quantities.iter().map(|q| q.error).collect();
        let mut now = Moment { values, off, doubt: vec![Rat::ZERO; n] };
        let mut reach = vec![None; n];
        for (i, q) in agent.quantities.iter().enumerate() {
            if let (Kind::Sense { drift }, Some(_)) = (&q.kind, q.late) {
                let r = Reach::at_start(q, *drift, shown[i]).ok_or_else(|| too_long(q))?;
                now.take(i, &r).ok_or_else(|| too_long(q))?;
                reach[i] = Some(r);
            }
        }
        if let Some(c) = agent.start.iter().find(|c| !certain(c, &now, &[])) {
            return Err(StartError::NotReady(c.text.clone()));
        }
        if let Some(r) = agent.relations.iter().find(|r| !kept(r, &now, &now)) {
            return Err(StartError::NotReady(r.claim.text.clone()));
        }
        Ok(Executor { agent, last: now.clone(), now, shown, reach, allowed: vec![None; n], unknown: vec![false; n], tick: 0 })
    }

    pub fn agent(&self) -> &Agent {
        self.agent
    }
    /// What the agent works with: its own values, its readings, and the middle of what can
    /// still be there if a sensor is late.
    pub fn values(&self) -> &[Rat] {
        &self.now.values
    }

    pub(crate) fn now(&self) -> &Moment {
        &self.now
    }
    pub(crate) fn values_mut(&mut self) -> &mut [Rat] {
        &mut self.now.values
    }

    pub(crate) fn source(&self) -> &'a Agent {
        self.agent
    }

    /// Runs one tick.
    pub fn step(&mut self, world: &mut dyn World, intuition: &mut dyn IntuitionLayer) -> Result<TickRecord, Halt> {
        let mut record = self.begin(world);
        let covered = record.breaches.is_empty() && record.invariants_hold;
        shorten(self.agent, &self.last, &mut self.now);
        let everything = self.senses_everything();
        self.finish(world, intuition, &mut record, covered, everything)?;
        Ok(record)
    }

    /// Whether every reading is there.
    pub(crate) fn senses_everything(&self) -> bool {
        !self.unknown.contains(&true)
    }

    /// The first half of a tick: takes new readings and checks them.
    pub(crate) fn begin(&mut self, world: &mut dyn World) -> TickRecord {
        let agent = self.agent;
        let mut record = TickRecord { tick: self.tick, agent: agent.name.clone(), ..Default::default() };
        if self.tick > 0 {
            self.sense(world, &mut record);
        }
        for (i, q) in agent.quantities.iter().enumerate() {
            let v = if self.reach[i].is_some() { self.shown[i] } else { self.now.values[i] };
            record.values.insert(q.name.clone(), v.to_f64());
            if let Some(r) = &self.reach[i] {
                record.there.insert(q.name.clone(), (r.there.0.to_f64(), r.there.1.to_f64()));
            }
        }
        record.invariants_hold = agent.asserts.iter().all(|a| kept(a, &self.last, &self.now));
        record.goal_gap = goal_gap(agent, &self.now.values);
        record
    }

    /// The second half: picks an action and carries it out. Outside the proof's
    /// assumptions it is not `covered`, and only the fallback is acceptable. `everything`
    /// says whether no reading is missing, in a team not even one of another member.
    pub(crate) fn finish(
        &mut self,
        world: &mut dyn World,
        intuition: &mut dyn IntuitionLayer,
        record: &mut TickRecord,
        covered: bool,
        everything: bool,
    ) -> Result<(), Halt> {
        let agent = self.agent;
        let now = &self.now;
        // The intuition layer only ranks. What may run is decided below.
        let mut candidates = self.candidates(intuition, record);
        candidates.sort_by(|a, b| {
            b.confidence.total_cmp(&a.confidence).then(a.rule.is_symbol.cmp(&b.rule.is_symbol))
        });
        let mut chosen: Option<(&Action, Vec<Rat>)> = None;
        for c in candidates {
            let action = &agent.actions[c.intend.action];
            let args = arguments(action, c.intend, c.intensity, now);
            let verdict = if !covered || (record.risk.is_some() && !action.is_reflex()) {
                Verdict::HeldBack
            } else {
                match args {
                    Some(args) if allowed(action, now, &args) => {
                        if chosen.is_none() {
                            chosen = Some((action, args));
                            Verdict::Ran
                        } else {
                            Verdict::Outranked
                        }
                    }
                    _ => Verdict::NotSafeNow,
                }
            };
            record.candidates.push(CandidateRecord {
                source: c.rule.source.clone(),
                symbol: c.rule.is_symbol,
                action: action.name.clone(),
                manner: c.intend.manner.map(|m| m.name().to_string()),
                confidence: c.confidence,
                verdict,
            });
        }
        record.fallback = chosen.is_none();
        let (action, args) = chosen.unwrap_or_else(|| {
            // Within the assumptions it is proved that one is allowed. Outside of them
            // a value that nobody knows is no reason to do anything.
            let known = |c: &Condition| {
                (everything || c.sensed != Some(Sensed::Everything))
                    && !c.atom.expr.terms.keys().any(|v| matches!(v, Var::Now(i) if self.unknown[*i]
                        && (c.sensed.is_some() || self.reach[*i].is_none())))
            };
            (&agent.actions[agent.fallback.pick(|c| known(c) && certain(c, now, &[]))], vec![])
        });
        record.action = action.name.clone();
        record.args = action.params.iter().zip(&args).map(|(p, v)| (p.name.clone(), v.to_f64())).collect();

        let command = self.apply(action, &args).ok_or(Halt)?;
        world.act(&command);
        self.tick += 1;
        Ok(())
    }

    /// Takes new readings and notes every assumption that they break.
    fn sense(&mut self, world: &mut dyn World, record: &mut TickRecord) {
        for (i, q) in self.agent.quantities.iter().enumerate() {
            if !matches!(q.kind, Kind::Sense { .. }) {
                continue;
            }
            let reading = world.sense(&q.name);
            self.unknown[i] = reading.is_none_or(|v| q.range.is_some_and(|r| !within(v, r)));
            if reading.is_none() {
                record.missing.push(q.name.clone());
            }
            if let Some(reach) = &mut self.reach[i] {
                // Without a reading everything that can have happened stays possible.
                if let Some(v) = reading {
                    let (before, known) = (reach.there, !self.unknown[i]);
                    if !(known && reach.see(v)) {
                        record.breaches.push(format!(
                            "`{}` is read as {}, which fits nothing from {} to {} that can still be there",
                            q.name,
                            q.dim.show(v),
                            q.dim.show(before.0),
                            q.dim.show(before.1)
                        ));
                    }
                    self.shown[i] = v;
                }
                if self.now.take(i, reach).is_none() {
                    record.breaches.push(format!("the numbers of `{}` are too long", q.name));
                }
                continue;
            }
            match reading {
                None => record.breaches.push(format!("no reading for `{}`", q.name)),
                Some(v) => {
                    if let Some((lo, hi)) = self.allowed[i].filter(|r| !within(v, *r)) {
                        record.breaches.push(format!(
                            "`{}` is {}, outside the assumed {}..{}",
                            q.name,
                            q.dim.show(v),
                            q.dim.show(lo),
                            q.dim.show(hi)
                        ));
                    }
                    self.now.values[i] = v;
                }
            }
        }
        for r in &self.agent.relations {
            // A reading that is missing or impossible was reported already.
            let known = |c: &Condition| c.atom.expr.terms.keys().all(|v| !matches!(v, Var::Now(i) if self.unknown[*i] && self.reach[*i].is_none()));
            if r.when.iter().chain([&r.claim]).all(known) && !kept(r, &self.last, &self.now) {
                record.breaches.push(format!("`{}` is not true, but `relation {}` assumes it", r.claim.text, r.invariant));
            }
        }
    }

    fn candidates(&self, intuition: &mut dyn IntuitionLayer, record: &mut TickRecord) -> Vec<Candidate<'a>> {
        let agent = self.agent;
        let threshold = agent.confidence.to_f64();
        let mut out = vec![];
        for rule in &agent.rules {
            // Plain comparisons are cheap, so only ask about cues if they hold.
            let ready = rule.triggers.iter().all(|t| match t {
                RuleTrigger::When(c) => holds(c, &self.now.values, &[]),
                RuleTrigger::Cue { .. } => true,
            });
            if !ready {
                continue;
            }
            let (mut confidence, mut intensity) = (1.0f64, None);
            for t in &rule.triggers {
                let RuleTrigger::Cue { quantity, phrase } = t else { continue };
                let q = &agent.quantities[*quantity];
                let level = q.range.map_or(0.0, |(lo, hi)| {
                    let (lo, hi) = (lo.to_f64(), hi.to_f64());
                    if hi > lo { unit((self.now.values[*quantity].to_f64() - lo) / (hi - lo)) } else { 0.0 }
                });
                let reading = intuition.read(&CueQuery {
                    tick: self.tick,
                    signal: q.name.clone(),
                    level,
                    cue: phrase.clone(),
                    state: agent.state,
                    intent: agent.intent,
                });
                let Some(r) = reading else {
                    confidence = 0.0;
                    continue;
                };
                let (degree, strength) = (unit(r.degree), unit(r.intensity));
                confidence = confidence.min(degree);
                intensity = Some(intensity.map_or(strength, |i: f64| i.max(strength)));
                if degree >= threshold && r.state.domain() == Domain::Risk && record.risk.is_none() {
                    record.risk = Some(r.state.to_string());
                }
                record.cues.push(CueRecord {
                    signal: q.name.clone(),
                    cue: phrase.clone(),
                    level,
                    degree,
                    intensity: strength,
                    state: IntentState::to_string(&r.state),
                });
            }
            if confidence >= threshold {
                let intensity = intensity.unwrap_or(0.5);
                out.extend(rule.intends.iter().map(|intend| Candidate { rule, intend, confidence, intensity }));
            }
        }
        out
    }

    /// Updates the agent's variables and works out what the world should do.
    fn apply(&mut self, action: &Action, args: &[Rat]) -> Option<Command> {
        self.last.clone_from(&self.now);
        let now = &self.last;
        let before = &now.values;
        let (mut expected, mut varies) = (vec![], vec![]);
        for (i, q) in self.agent.quantities.iter().enumerate() {
            let effect = action.effects.iter().find(|e| e.target == i);
            let value = match effect {
                Some(e) => Some((e.set, eval(&e.value, before, args)?)),
                None => None,
            };
            match q.kind {
                Kind::Var { .. } => match value {
                    Some((true, v)) => self.now.values[i] = v,
                    Some((false, v)) => self.now.values[i] = before[i].add(v)?,
                    None => {}
                },
                Kind::Sense { drift } => {
                    let range = q.range?;
                    let change = value.map_or(Rat::ZERO, |v| v.1);
                    if effect.is_some() {
                        expected.push((q.name.clone(), change));
                    }
                    for (v, k) in effect.iter().flat_map(|e| &e.value.terms) {
                        let Var::Now(j) = *v else { continue };
                        if self.reach[j].is_some() {
                            let with = self.agent.quantities[j].name.clone();
                            varies.push(Varies { quantity: q.name.clone(), with, expected_at: before[j], by: *k });
                        }
                    }
                    let drift = match drift {
                        None => None,
                        Some(mut d) => {
                            for l in &q.limits {
                                // If it is not sure that a limit applies, this is no reason for an alarm.
                                let mut applies = true;
                                for c in &l.when {
                                    applies &= surely(&c.atom, now, now)?;
                                }
                                if applies {
                                    d = Drift { up: tighter(d.up, l.drift.up)?, down: tighter(d.down, l.drift.down)? };
                                }
                            }
                            Some(d)
                        }
                    };
                    // What is there decides what an action does to it, so this is a range too.
                    let unsure = match effect {
                        None => Rat::ZERO,
                        Some(e) => doubt(&e.value, now)?,
                    };
                    if let Some(reach) = &mut self.reach[i] {
                        let itself = Lin::var(Var::Now(i));
                        let next = match effect {
                            None => itself,
                            Some(e) => itself.add(&e.value)?,
                        };
                        let (middle, far) = (eval(&next, before, args)?, doubt(&next, now)?);
                        let change = (change.sub(unsure)?, change.add(unsure)?);
                        reach.act(change, (middle.sub(far)?, middle.add(far)?), drift)?;
                        continue;
                    }
                    self.allowed[i] = Some(match drift {
                        None => range,
                        Some(d) => {
                            let moved = before[i].add(change)?;
                            // The last reading can have been too high, and the next one too low. What
                            // is there stays in the range, and so does every reading.
                            let (low, high) = (moved.sub(q.error)?.sub(unsure)?, moved.add(q.error)?.add(unsure)?);
                            let lo = d.down.map_or(Some(range.0), |d| clamp(low.sub(d)?, range))?;
                            let hi = d.up.map_or(Some(range.1), |d| clamp(high.add(d)?, range))?;
                            let (lo, hi) = (clamp(lo.sub(q.error)?, range)?, clamp(hi.add(q.error)?, range)?);
                            (lo, hi)
                        }
                    });
                }
            }
        }
        let args = action.params.iter().zip(args).map(|(p, v)| (p.name.clone(), *v)).collect();
        Some(Command { action: action.name.clone(), args, expected, varies })
    }
}

/// Whether the proof covers this action with these arguments. Wherever they come from,
/// nothing runs without this check.
fn allowed(action: &Action, now: &Moment, args: &[Rat]) -> bool {
    action.params.iter().zip(args).all(|(p, v)| within(*v, (p.lo, p.hi)))
        && action.requires.iter().all(|r| certain(r, now, args))
}

/// What the program asks for, or a point of the proven range picked by manner and intensity.
fn arguments(action: &Action, intend: &Intend, intensity: f64, now: &Moment) -> Option<Vec<Rat>> {
    if let Some(wanted) = &intend.args {
        let mut args: Vec<Rat> = wanted.iter().map(|e| eval(e, &now.values, &[])).collect::<Option<_>>()?;
        if let Some(i) = intend.about.filter(|_| !allowed(action, now, &args)) {
            args[i] = nearest(action, now, &args, i)?;
        }
        return Some(args);
    }
    let t = Rat::new((unit(intensity) * 1000.0).round() as i128, 1000)?;
    let t = match intend.manner {
        None => t,
        Some(m) => t.add(Rat::int(m.third()))?.div(Rat::int(3))?,
    };
    action.params.iter().map(|p| p.lo.add(p.hi.sub(p.lo)?.mul(t)?)).collect()
}

/// The value of argument `i` that is nearest to the wanted one and may be allowed.
/// Every `requires` is a line, so it is a lower or an upper limit for one argument.
fn nearest(action: &Action, now: &Moment, args: &[Rat], i: usize) -> Option<Rat> {
    let param = &action.params[i];
    let (mut lo, mut hi) = (param.lo, param.hi);
    for c in &action.requires {
        let Some(slope) = c.atom.expr.terms.get(&Var::Param(i)).copied() else { continue };
        // `slope * x + rest` has to be at least zero, or zero.
        let rest = eval(&c.atom.expr, &now.values, args)?.sub(slope.mul(args[i])?)?.sub(doubt(&c.atom.expr, now)?)?;
        let limit = rest.neg().div(slope)?;
        if (slope.is_pos() || c.atom.rel == Rel::Eq) && limit.checked_cmp(lo)?.is_gt() {
            lo = limit;
        }
        if (slope.is_neg() || c.atom.rel == Rel::Eq) && limit.checked_cmp(hi)?.is_lt() {
            hi = limit;
        }
    }
    if lo.checked_cmp(hi)?.is_gt() {
        return None;
    }
    let value = clamp(args[i], (lo, hi))?;
    if value.denom() <= LONG {
        return Some(value);
    }
    // A short number right beside it, if there is one on the inside.
    Some(neighbours(value).into_iter().flatten().find(|v| within(*v, (lo, hi))).unwrap_or(value))
}

/// Forces a number from an untrusted source into 0 to 1. NaN becomes 0.
fn unit(x: f64) -> f64 {
    if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }
}

fn eval(e: &Lin, values: &[Rat], args: &[Rat]) -> Option<Rat> {
    e.eval(|v| match v {
        Var::Now(i) => values[i],
        Var::Param(i) => args[i],
        // Only invariants look back, and `kept` takes care of them.
        Var::Next(_) | Var::Last(_) | Var::Drift(_) | Var::Error(_) => Rat::ZERO,
    })
}

/// False if the condition cannot be evaluated exactly, which is the safe answer.
pub(crate) fn holds(c: &Condition, values: &[Rat], args: &[Rat]) -> bool {
    truth(c, values, args).unwrap_or(false)
}

/// How far off this can be, because sensors are late.
fn doubt(e: &Lin, now: &Moment) -> Option<Rat> {
    e.terms.iter().try_fold(Rat::ZERO, |sum, (v, k)| match v {
        Var::Now(i) => sum.add(now.doubt[*i].mul(if k.is_neg() { k.neg() } else { *k })?),
        _ => Some(sum),
    })
}

/// Whether a condition is true of everything that can still be there.
pub(crate) fn certain(c: &Condition, now: &Moment, args: &[Rat]) -> bool {
    let least = || eval(&c.atom.expr, &now.values, args)?.sub(doubt(&c.atom.expr, now)?);
    match doubt(&c.atom.expr, now) {
        None => false,
        Some(d) if d.is_zero() => holds(c, &now.values, args),
        Some(_) => least().is_some_and(|v| match c.atom.rel {
            Rel::Ge => !v.is_neg(),
            Rel::Gt => v.is_pos(),
            Rel::Eq => false,
        }),
    }
}

/// `None` if the condition cannot be evaluated exactly.
fn truth(c: &Condition, values: &[Rat], args: &[Rat]) -> Option<bool> {
    eval(&c.atom.expr, values, args).map(|v| match c.atom.rel {
        Rel::Ge => !v.is_neg(),
        Rel::Gt => v.is_pos(),
        Rel::Eq => v.is_zero(),
    })
}

/// The smaller of two limits, where `None` is no limit. Fails if they cannot be compared.
pub(crate) fn tighter(a: Option<Rat>, b: Option<Rat>) -> Option<Option<Rat>> {
    Some(match (a, b) {
        (Some(a), Some(b)) => Some(if a.checked_cmp(b)?.is_le() { a } else { b }),
        (a, b) => a.or(b),
    })
}

/// What an invariant compares, by the readings of this tick and the one before.
fn compared(a: &Atom, last: &Moment, now: &Moment) -> Option<Rat> {
    a.expr.eval(|v| match v {
        Var::Now(i) => now.values[i],
        Var::Last(i) => last.values[i],
        // The others are never in an invariant.
        Var::Next(_) | Var::Param(_) | Var::Drift(_) | Var::Error(_) => Rat::ZERO,
    })
}

/// How far off that can be, because the readings can be off.
fn slack(a: &Atom, last: &Moment, now: &Moment) -> Option<Rat> {
    a.expr.terms.iter().try_fold(Rat::ZERO, |sum, (v, k)| {
        let off = match v {
            Var::Now(i) => now.off[*i],
            Var::Last(i) => last.off[*i],
            _ => return Some(sum),
        };
        sum.add(off.mul(if k.is_neg() { k.neg() } else { *k })?)
    })
}

/// Whether this is true of everything that fits the readings. `None` if it cannot be
/// worked out exactly.
fn surely(a: &Atom, last: &Moment, now: &Moment) -> Option<bool> {
    let (v, off) = (compared(a, last, now)?, slack(a, last, now)?);
    let least = v.sub(off)?;
    Some(match a.rel {
        Rel::Ge => !least.is_neg(),
        Rel::Gt => least.is_pos(),
        Rel::Eq => v.is_zero() && off.is_zero(),
    })
}

/// Whether this is true of anything that fits the readings.
fn maybe(a: &Atom, last: &Moment, now: &Moment) -> Option<bool> {
    let (v, off) = (compared(a, last, now)?, slack(a, last, now)?);
    let most = v.add(off)?;
    Some(match a.rel {
        Rel::Ge => !most.is_neg(),
        Rel::Gt => most.is_pos(),
        Rel::Eq => !most.is_neg() && !v.sub(off)?.is_pos(),
    })
}

/// Whether an invariant can be true, given the readings one tick earlier. If readings can
/// be off, it is about what is there, so it is only known to be broken if nothing that
/// fits the readings keeps it.
pub(crate) fn kept(a: &Assert, last: &Moment, now: &Moment) -> bool {
    // Most pieces of a `size` are about another phase, so ask for that first.
    !a.when.iter().all(|w| surely(&w.atom, last, now).unwrap_or(false))
        || maybe(&a.claim.atom, last, now).unwrap_or(false)
}

/// Whether an invariant that was true stays true if a `var` goes from `old` to `new`,
/// whatever it is that the readings stand for.
fn stays(a: &Assert, last: &Moment, old: &Moment, new: &Moment) -> Option<bool> {
    let moved = |a: &Atom| compared(a, last, new)?.sub(compared(a, last, old)?);
    let change = moved(&a.claim.atom)?;
    let mut better = change.is_zero() || change.is_pos() && a.claim.atom.rel != Rel::Eq;
    let mut never = false;
    for w in &a.when {
        let change = moved(&w.atom)?;
        better &= change.is_zero() || change.is_neg() && w.atom.rel != Rel::Eq;
        never |= !maybe(&w.atom, last, new)?;
    }
    Some(better || never || surely(&a.claim.atom, last, new)?)
}

pub(crate) fn within(v: Rat, (lo, hi): (Rat, Rat)) -> bool {
    v.checked_cmp(lo).is_some_and(|o| o.is_ge()) && v.checked_cmp(hi).is_some_and(|o| o.is_le())
}

impl Moment {
    /// Notes what can be there.
    fn take(&mut self, i: usize, reach: &Reach) -> Option<()> {
        let (middle, half) = reach.middle()?;
        (self.values[i], self.off[i], self.doubt[i]) = (middle, half, half);
        Some(())
    }
}

pub(crate) fn clamp(v: Rat, (lo, hi): (Rat, Rat)) -> Option<Rat> {
    Some(if v.checked_cmp(lo)?.is_lt() {
        lo
    } else if v.checked_cmp(hi)?.is_gt() {
        hi
    } else {
        v
    })
}

/// A `var` with a longer denominator than this gets a shorter one.
pub(crate) const LONG: i128 = 1_000_000_000_000;

/// Keeps the numbers of an agent short. Without this, `x = x * 0.9` needs one more
/// digit every tick, until it cannot be represented.
///
/// Each long `var` moves to a neighbour with nine decimals, but only if every range
/// and every invariant that was true is still true. The proof goes from any state in
/// which the invariants hold to the next one, so it does not matter that this is not
/// quite the state that the last action left behind.
pub(crate) fn shorten(agent: &Agent, last: &Moment, now: &mut Moment) {
    let long = |v: Rat| v.denom() > LONG;
    if !now.values.iter().any(|v| long(*v)) {
        return;
    }
    let truths = |now: &Moment| -> Vec<bool> {
        let ranges = agent.quantities.iter().zip(&now.values).map(|(q, v)| q.range.is_none_or(|r| within(*v, r)));
        let claims = agent.asserts.iter().chain(&agent.relations).map(|a| kept(a, last, now));
        ranges.chain(claims).collect()
    };
    // If readings can be off, an invariant can look true and not be true any more.
    let exact = |a: &Assert, now: &Moment| a.when.iter().chain([&a.claim]).all(|c| slack(&c.atom, last, now).is_some_and(|s| s.is_zero()));
    let unsure: Vec<&Assert> = agent.asserts.iter().chain(&agent.relations).filter(|a| !exact(a, now)).collect();
    let before = truths(now);
    for (i, q) in agent.quantities.iter().enumerate() {
        let old = now.values[i];
        if !matches!(q.kind, Kind::Var { .. }) || !long(old) {
            continue;
        }
        let so_far = now.clone();
        for new in neighbours(old).into_iter().flatten() {
            now.values[i] = new;
            if truths(now).iter().zip(&before).all(|(now, was)| *now || !was)
                && unsure.iter().all(|a| stays(a, last, &so_far, now).unwrap_or(false))
            {
                break;
            }
            now.values[i] = old;
        }
    }
}

/// The numbers with nine decimals right below and above.
pub(crate) fn neighbours(v: Rat) -> Option<[Rat; 2]> {
    const DIGITS: i128 = 1_000_000_000;
    let whole = v.numer().div_euclid(v.denom()).checked_mul(DIGITS)?;
    let floor = whole.checked_add(v.numer().rem_euclid(v.denom()).checked_mul(DIGITS)? / v.denom())?;
    Some([Rat::new(floor, DIGITS)?, Rat::new(floor.checked_add(1)?, DIGITS)?])
}

/// Adds up how far each unmet preference is from being met, as a share of the
/// range of the quantities it mentions.
fn goal_gap(agent: &Agent, values: &[Rat]) -> f64 {
    let mut gap = 0.0;
    for c in agent.goals.iter().flat_map(|g| &g.prefer).filter(|c| !holds(c, values, &[])) {
        let scale: f64 = (c.atom.expr.terms.iter())
            .map(|(v, k)| match v {
                Var::Now(i) => agent.quantities[*i]
                    .range
                    .map_or(1.0, |(lo, hi)| (hi.to_f64() - lo.to_f64()) * k.to_f64().abs()),
                _ => 0.0,
            })
            .sum();
        let miss = eval(&c.atom.expr, values, &[]).map_or(1.0, |v| v.to_f64().abs());
        gap += if scale > 0.0 { miss / scale } else { miss };
    }
    gap
}
