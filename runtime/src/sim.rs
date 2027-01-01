use crate::executor::{clamp, neighbours, tighter, within};
use muni_compiler::linear::Var;
use muni_compiler::linear::Atom;
use muni_compiler::model::{Agent, Assert, Drift, Kind, Limit};
use muni_compiler::proof::starting_point;
use muni_compiler::Rat;
use muni_interfaces::{Command, World};
use std::collections::VecDeque;

/// How the simulated world moves on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disturbance {
    None,
    Random,
    /// Always pushes toward breaking the invariants, as hard as the declared
    /// drift allows.
    Worst,
}

/// A world that behaves exactly as an agent declares: actions have their stated
/// effect, and everything else stays within `drift` and keeps the relations. If a reading
/// can be off, the world shows something else than what is there.
#[derive(Clone, Debug)]
pub struct SimWorld {
    senses: Vec<Sense>,
    relations: Vec<Assert>,
    disturbance: Disturbance,
    rng: u64,
}

#[derive(Clone, Debug)]
struct Sense {
    name: String,
    /// Its index in the agent.
    index: usize,
    /// What is there.
    value: Rat,
    /// What the sensor shows, and how far that can be off.
    shown: Rat,
    error: Rat,
    /// How old what it shows is on average, in ticks, and what was there at the end of
    /// every tick, the newest first.
    late: Rat,
    past: VecDeque<Rat>,
    range: (Rat, Rat),
    drift: Option<Drift>,
    limits: Vec<Limit>,
    /// The direction that is bad for the invariants: -1, 0 or 1.
    bad: i64,
}

impl SimWorld {
    /// Starts from values that satisfy the agent's start conditions.
    pub fn new(agent: &Agent, disturbance: Disturbance, seed: u64) -> Option<SimWorld> {
        let (start, off) = starting_point(agent)?;
        let mut senses = vec![];
        for (i, q) in agent.quantities.iter().enumerate() {
            let (Kind::Sense { drift }, Some(range)) = (&q.kind, q.range) else { continue };
            let push: i64 = (agent.asserts.iter())
                .filter_map(|a| a.claim.atom.expr.terms.get(&Var::Now(i)))
                .map(|k| if k.is_pos() { -1 } else { 1 })
                .sum();
            let limits = q.limits.clone();
            let (value, shown) = (start[i], start[i].add(off[i])?);
            let (name, error, bad) = (q.name.clone(), q.error, push.signum());
            let (late, past) = (q.late.unwrap_or(Rat::ZERO), VecDeque::from([value]));
            senses.push(Sense { name, index: i, value, shown, error, late, past, range, drift: *drift, limits, bad });
        }
        // Spread the seed's bits, and never start the generator at zero.
        let rng = seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        Some(SimWorld { senses, relations: agent.relations.clone(), disturbance, rng })
    }

    /// What is there, and not what its sensor shows. `None` if there is no such quantity.
    pub fn real(&self, name: &str) -> Option<Rat> {
        self.senses.iter().find(|s| s.name == name).map(|s| s.value)
    }

    /// Overrides a sensed value, and lets its sensor show it. False if there is no such quantity.
    pub fn set(&mut self, name: &str, value: Rat) -> bool {
        let found = self.senses.iter_mut().find(|s| s.name == name);
        found.map(|s| (s.value, s.shown, s.past) = (value, value, VecDeque::from([value]))).is_some()
    }

    /// A number from -100 to 100.
    fn percent(&mut self) -> i64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        ((self.rng >> 16) % 201) as i64 - 100
    }
}

/// Instruments have a last digit. Without one, an effect such as `x += (a - x) / 10`
/// would need more digits every tick. Picks a value with nine decimals next to `v`
/// that is still between `lo` and `hi`, or `v` itself if there is none.
fn measured(v: Rat, lo: Rat, hi: Rat) -> Rat {
    neighbours(v).into_iter().flatten().find(|r| within(*r, (lo, hi))).unwrap_or(v)
}

impl World for SimWorld {
    fn sense(&mut self, quantity: &str) -> Option<Rat> {
        self.senses.iter().find(|s| s.name == quantity).map(|s| s.shown)
    }

    fn act(&mut self, command: &Command) {
        // How far each would go, from -1 to 1 of what is allowed.
        let mut pushes = vec![];
        for i in 0..self.senses.len() {
            let random = self.percent();
            pushes.push(match (self.disturbance, self.senses[i].bad) {
                (Disturbance::None, _) => 0,
                (Disturbance::Worst, bad) if bad != 0 => bad * 100,
                _ => random,
            });
        }
        let now: Vec<Rat> = self.senses.iter().map(|s| s.value).collect();
        let next = |pushes: &[i64]| -> Vec<Rat> {
            self.senses.iter().zip(pushes).map(|(s, push)| self.moved(s, *push, command, &now)).collect()
        };
        let mut values = next(&pushes);
        if !self.related(&values) {
            // Everything together breaks a relation. Without any drift none is broken,
            // which was proved, so start there and let each go as far as it can.
            let still = vec![STILL; pushes.len()];
            values = next(&still);
            let mut so_far = still;
            for i in 0..pushes.len() {
                for push in [pushes[i], pushes[i] / 2, pushes[i] / 8] {
                    let before = std::mem::replace(&mut so_far[i], push);
                    let tried = next(&so_far);
                    if self.related(&tried) {
                        values = tried;
                        break;
                    }
                    so_far[i] = before;
                }
            }
        }
        for (s, v) in self.senses.iter_mut().zip(values) {
            s.value = v;
            s.past.push_front(v);
            s.past.truncate(PAST);
        }
        for i in 0..self.senses.len() {
            self.show(i);
        }
    }
}

/// How many ticks a late sensor can look back.
const PAST: usize = 60;

/// A push for a quantity that stays where it is, even if it could jump.
const STILL: i64 = i64::MAX;

impl SimWorld {
    /// Decides what a sensor shows next. The worst one makes things look better than they
    /// are, and every now and then the opposite, so that it also jumps as far as it can.
    fn show(&mut self, i: usize) {
        let seen = self.seen(i).unwrap_or(self.senses[i].value);
        if self.senses[i].error.is_zero() {
            self.senses[i].shown = seen;
            return;
        }
        let random = self.percent();
        let s = &self.senses[i];
        let share = match (self.disturbance, s.bad) {
            (Disturbance::None, _) => 0,
            (Disturbance::Worst, 0) => random.signum() * 100,
            (Disturbance::Worst, bad) if random > -80 => -bad * 100,
            (Disturbance::Worst, bad) => bad * 100,
            (Disturbance::Random, _) => random,
        };
        let off = Rat::new(share as i128, 100).and_then(|p| s.error.mul(p));
        let shown = off.and_then(|o| clamp(seen.add(o)?, s.range)).unwrap_or(seen);
        // Shorter numbers, but never further off than it may be.
        let most = seen.sub(s.error).zip(seen.add(s.error));
        self.senses[i].shown = most.map_or(shown, |(lo, hi)| {
            neighbours(shown).into_iter().flatten().find(|r| within(*r, (lo, hi)) && within(*r, s.range)).unwrap_or(shown)
        });
    }

    /// What a late sensor follows: a mixture of two earlier moments that are `late` ticks
    /// old on average. The worst one picks those that hide the most.
    fn seen(&mut self, i: usize) -> Option<Rat> {
        if self.senses[i].late.is_zero() {
            return Some(self.senses[i].value);
        }
        let (random, other) = (self.percent().unsigned_abs() as usize, self.percent().unsigned_abs() as usize);
        let s = &self.senses[i];
        // Something can change right at the beginning of a tick, so what is there at the end
        // of the one before is the same as a moment that is hardly older than this one.
        let was = |age: usize| s.past.get(age + 1).or(s.past.back()).copied();
        let young = usize::try_from(s.late.numer().div_euclid(s.late.denom())).unwrap_or(PAST);
        if young >= PAST {
            return s.past.back().copied();
        }
        let mix = |a: usize, b: usize| -> Option<Rat> {
            let (from, to) = (Rat::int(a as i64), Rat::int(b as i64));
            let share = s.late.sub(from)?.div(to.sub(from)?)?;
            let (a, b) = (was(a)?, was(b)?);
            let v = a.add(b.sub(a)?.mul(share)?)?;
            // With a little more of what is there now it is a mixture too.
            let below = v.checked_cmp(s.value)?.is_lt();
            Some(if below { measured(v, v, s.value) } else { measured(v, s.value, v) })
        };
        let old = young + 1 + s.past.len();
        match (self.disturbance, s.bad) {
            (Disturbance::None, _) => mix(young, young + 1),
            (Disturbance::Worst, bad) if bad != 0 && random < 80 => {
                let pairs = (0..=young).flat_map(|a| (young + 1..old).map(move |b| (a, b)));
                let mut worst = s.value;
                for v in pairs.filter_map(|(a, b)| mix(a, b)) {
                    let order = v.checked_cmp(worst)?;
                    if if bad > 0 { order.is_lt() } else { order.is_gt() } {
                        worst = v;
                    }
                }
                Some(worst)
            }
            _ => mix(random % (young + 1), young + 1 + other % (old - young)),
        }
    }

    /// Whether this is true of what is there. `None` if it is about anything else, such
    /// as a `var` that another member of a team owns.
    fn truth(&self, a: &Atom, values: &[Rat]) -> Option<bool> {
        let place = |v: &Var| self.senses.iter().position(|s| *v == Var::Now(s.index));
        if a.expr.terms.keys().any(|v| place(v).is_none()) {
            return None;
        }
        a.holds(|v| place(&v).map_or(Rat::ZERO, |i| values[i]))
    }

    /// Whether every relation is known to be true.
    fn related(&self, values: &[Rat]) -> bool {
        self.relations.iter().all(|r| {
            self.truth(&r.claim.atom, values) == Some(true)
                || r.when.iter().any(|w| self.truth(&w.atom, values) == Some(false))
        })
    }

    /// Where a quantity is after a command and a push of so many percent.
    fn moved(&self, s: &Sense, push: i64, command: &Command, now: &[Rat]) -> Rat {
        let share = Rat::new(if push == STILL { 0 } else { push as i128 }, 100).unwrap_or(Rat::ZERO);
        let effect = command.expected.iter().find(|e| e.0 == s.name).map_or(Rat::ZERO, |e| e.1);
        // The runtime did not know exactly what is there, but the world does.
        let effect = (command.varies.iter().filter(|v| v.quantity == s.name))
            .try_fold(effect, |sum, v| {
                let real = self.senses.iter().position(|o| o.name == v.with).map(|i| now[i])?;
                sum.add(real.sub(v.expected_at)?.mul(v.by)?)
            })
            .unwrap_or(effect);
        let next = match s.drift {
            Some(mut d) => (|| {
                // A limit counts unless it is known that it does not apply.
                for l in &s.limits {
                    if l.when.iter().all(|w| self.truth(&w.atom, now) != Some(false)) {
                        d = Drift { up: tighter(d.up, l.drift.up)?, down: tighter(d.down, l.drift.down)? };
                    }
                }
                let moved = s.value.add(effect)?;
                // Without a limit it can go as far as the range does.
                let (lo, hi) = s.range;
                let up = d.up.map_or_else(|| hi.sub(clamp(moved, s.range)?), Some)?;
                let down = d.down.map_or_else(|| clamp(moved, s.range)?.sub(lo), Some)?;
                let most = if push < 0 { down } else { up };
                let next = moved.add(most.mul(share)?)?;
                if push == STILL {
                    return Some(next);
                }
                Some(measured(next, moved.sub(down)?, moved.add(up)?))
            })(),
            // It can jump, so land anywhere in the range.
            None if self.disturbance == Disturbance::None || push == STILL => Some(s.value),
            None => (|| {
                let (lo, hi) = s.range;
                lo.add(hi.sub(lo)?.mul(share.add(Rat::ONE)?.div(Rat::int(2))?)?)
            })(),
        };
        next.and_then(|v| clamp(v, s.range)).unwrap_or(s.value)
    }
}
