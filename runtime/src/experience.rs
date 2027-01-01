//! Piles up what was done and what came of it. No decision ever reads this.

use muni_compiler::model::{Agent, Program};
use muni_compiler::Rat;
use muni_interfaces::{Act, Did, Experience, Origin, Outcome, Situation, Suggestion, TeamRecord, TickRecord};
use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

/// Into how many steps a range is divided, if nobody says otherwise.
const STEPS: u32 = 20;

/// The experiences of an agent or a team.
///
/// Readings are hardly ever equal to the last digit, so each value is rounded to a step of
/// its range. Moments are counted together only if the situation, the act and the result
/// are the same. If an assumption or an invariant was broken, the line keeps the exact
/// values and stands alone.
#[derive(Clone, Debug)]
pub struct Experiences {
    from: Origin,
    name: String,
    /// The lowest value and the step of each quantity that has a range.
    values: BTreeMap<String, Grid>,
    /// The same for the amounts of each action, as in `walk.pace`.
    args: BTreeMap<String, Grid>,
    lines: Vec<Line>,
    /// Where each experience that can happen again stands.
    places: BTreeMap<String, usize>,
    before: Option<Moment>,
}

#[derive(Clone, Copy, Debug)]
struct Grid {
    lo: f64,
    step: f64,
}

#[derive(Clone, Debug)]
enum Line {
    Known(Box<Experience>),
    /// Something else that was in the file, which is kept as it was.
    Other(String),
}

/// One tick, of which nobody knows yet what came of it.
#[derive(Clone, Debug)]
struct Moment {
    situation: Situation,
    suggestion: Vec<Suggestion>,
    did: Did,
    noticed: Vec<String>,
    goal_gap: f64,
    kept: bool,
}

impl Grid {
    fn new(range: (Rat, Rat), error: Rat, steps: u32) -> Grid {
        let (lo, hi) = (range.0.to_f64(), range.1.to_f64());
        // Nobody can tell readings apart that are closer than their error.
        Grid { lo, step: ((hi - lo) / f64::from(steps)).max(error.to_f64()) }
    }
    fn round(self, v: f64) -> f64 {
        if self.step <= 0.0 { v } else { short(self.lo + ((v - self.lo) / self.step).round() * self.step) }
    }
}

/// Without the last digits, which only come from calculating with `f64`.
fn short(v: f64) -> f64 {
    let v = (v * 1e9).round() / 1e9;
    // There is no negative zero.
    v + 0.0
}

impl Experiences {
    /// For the agent or team with this name. `None` if the program has neither.
    pub fn new(program: &Program, name: &str, from: Origin) -> Option<Experiences> {
        Experiences::with_steps(program, name, from, STEPS)
    }

    /// Like `new`, but divides every range into this many steps. More steps keep more
    /// apart, so a file grows faster and each experience is counted less often.
    pub fn with_steps(program: &Program, name: &str, from: Origin, steps: u32) -> Option<Experiences> {
        let mut out = Experiences {
            from,
            name: name.to_string(),
            values: BTreeMap::new(),
            args: BTreeMap::new(),
            lines: vec![],
            places: BTreeMap::new(),
            before: None,
        };
        if let Some(team) = program.teams.iter().find(|t| t.name == name) {
            for m in &team.members {
                out.measure(&program.agents[m.agent], &format!("{}.", m.name), steps.max(1));
            }
        } else {
            out.measure(program.agents.iter().find(|a| a.name == name)?, "", steps.max(1));
        }
        Some(out)
    }

    fn measure(&mut self, agent: &Agent, whose: &str, steps: u32) {
        for q in &agent.quantities {
            if let Some(range) = q.range {
                self.values.insert(format!("{whose}{}", q.name), Grid::new(range, q.error, steps));
            }
        }
        for a in &agent.actions {
            for p in &a.params {
                self.args.insert(format!("{whose}{}.{}", a.name, p.name), Grid::new((p.lo, p.hi), Rat::ZERO, steps));
            }
        }
    }

    /// Adds the lines of a file that was written before, so that experience grows from run
    /// to run. Lines that are no experiences are kept.
    pub fn read(&mut self, file: impl BufRead) -> io::Result<()> {
        for line in file.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str(&line) {
                Ok(e) => self.add(e),
                Err(_) => self.lines.push(Line::Other(line)),
            }
        }
        Ok(())
    }

    /// Writes one line for each experience.
    pub fn write(&self, mut file: impl Write) -> io::Result<()> {
        for line in &self.lines {
            match line {
                Line::Known(e) => writeln!(file, "{}", serde_json::to_string(e)?)?,
                Line::Other(text) => writeln!(file, "{text}")?,
            }
        }
        file.flush()
    }

    pub fn all(&self) -> impl Iterator<Item = &Experience> {
        self.lines.iter().filter_map(|l| if let Line::Known(e) = l { Some(&**e) } else { None })
    }

    /// The next tick belongs to another run, so it is not what came of the last one.
    pub fn new_run(&mut self) {
        self.before = None;
    }

    /// Takes the next tick of an agent.
    pub fn see(&mut self, r: &TickRecord) {
        self.next(Moment {
            situation: situation(r, "").collect(),
            suggestion: suggestions(r, "").collect(),
            did: Did::One(act(r)),
            noticed: r.breaches.clone(),
            goal_gap: r.goal_gap,
            kept: r.invariants_hold,
        });
    }

    /// Takes the next tick of a team.
    pub fn see_team(&mut self, r: &TeamRecord) {
        let all = || r.members.iter().map(|(name, m)| (format!("{name}."), m));
        self.next(Moment {
            situation: all().flat_map(|(whose, m)| situation(m, &whose).collect::<Vec<_>>()).collect(),
            suggestion: all().flat_map(|(whose, m)| suggestions(m, &whose).collect::<Vec<_>>()).collect(),
            did: Did::Each(r.members.iter().map(|(name, m)| (name.clone(), act(m))).collect()),
            noticed: r.members.iter().flat_map(|(name, m)| m.breaches.iter().map(move |b| format!("{name}: {b}"))).collect(),
            goal_gap: r.members.values().map(|m| m.goal_gap).sum(),
            kept: r.invariants_hold && r.members.values().all(|m| m.invariants_hold),
        });
    }

    fn next(&mut self, mut now: Moment) {
        if !now.kept {
            now.noticed.push("an invariant is not true".into());
        }
        let Some(was) = self.before.replace(now.clone()) else { return };
        let mut e = Experience {
            from: self.from,
            agent: self.name.clone(),
            situation: was.situation,
            suggestion: was.suggestion,
            did: was.did,
            noticed: was.noticed,
            result: Outcome { situation: now.situation, noticed: now.noticed, goal_gap: now.goal_gap, kept: now.kept },
            times: 1,
        };
        if !alone(&e) {
            self.round(&mut e);
        }
        self.add(e);
    }

    fn add(&mut self, e: Experience) {
        if alone(&e) {
            self.lines.push(Line::Known(Box::new(e)));
            return;
        }
        // Everything but the count.
        let Ok(key) = serde_json::to_string(&Experience { times: 0, ..e.clone() }) else { return };
        match self.places.get(&key).map(|i| &mut self.lines[*i]) {
            Some(Line::Known(known)) => known.times = known.times.saturating_add(e.times),
            _ => {
                self.places.insert(key, self.lines.len());
                self.lines.push(Line::Known(Box::new(e)));
            }
        }
    }

    fn round(&self, e: &mut Experience) {
        for (name, v) in e.situation.iter_mut().chain(&mut e.result.situation) {
            if let (Some(v), Some(g)) = (v, self.values.get(name)) {
                *v = g.round(*v);
            }
        }
        let amounts = |whose: &str, a: &mut Act| {
            for (name, v) in &mut a.args {
                if let Some(g) = self.args.get(&format!("{whose}{}.{name}", a.action)) {
                    *v = g.round(*v);
                }
            }
        };
        match &mut e.did {
            Did::One(a) => amounts("", a),
            Did::Each(all) => all.iter_mut().for_each(|(name, a)| amounts(&format!("{name}."), a)),
        }
        // Zero means that the goals were met, so nothing else may become zero.
        let gap = e.result.goal_gap * f64::from(STEPS);
        e.result.goal_gap = short(gap.ceil() / f64::from(STEPS));
    }
}

/// Whether something was broken. Such a moment never disappears in a large number.
fn alone(e: &Experience) -> bool {
    !e.noticed.is_empty() || !e.result.noticed.is_empty() || !e.result.kept
}

fn situation<'r>(r: &'r TickRecord, whose: &'r str) -> impl Iterator<Item = (String, Option<f64>)> + 'r {
    r.values.iter().map(move |(name, v)| (format!("{whose}{name}"), (!r.missing.contains(name)).then_some(*v)))
}

fn suggestions<'r>(r: &'r TickRecord, whose: &'r str) -> impl Iterator<Item = Suggestion> + 'r {
    r.candidates.iter().map(move |c| Suggestion { action: format!("{whose}{}", c.action), verdict: c.verdict })
}

fn act(r: &TickRecord) -> Act {
    Act { action: r.action.clone(), args: r.args.clone(), fallback: r.fallback }
}
