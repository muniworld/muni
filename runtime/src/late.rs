//! What can still be there, if a sensor is late.
//!
//! The runtime knows what the agent did and how far things move by themselves. So it
//! knows how far the quantity can have moved since any earlier moment, and a reading that
//! is late is a mixture of earlier moments.

use crate::executor::{clamp, neighbours, LONG};
use muni_compiler::model::{Drift, Quantity};
use muni_compiler::Rat;

/// More corners than this are seldom needed, and then the oldest ones are merged.
const CORNERS: usize = 32;

/// Everything that can still be there.
#[derive(Clone, Debug)]
pub(crate) struct Reach {
    /// The lowest and the highest value.
    pub there: (Rat, Rat),
    range: (Rat, Rat),
    error: Rat,
    /// The average age of what the sensor shows, in ticks.
    late: Rat,
    up: Moves,
    down: Moves,
}

/// The most that a quantity can have moved in one direction since an earlier moment. Each
/// corner is an age and a distance. Between them the distance is at most on the straight
/// line, and so is that of every mixture of moments with this average age.
///
/// These are whole numbers, so that they stay short: ages in millionths of a tick, rounded
/// down, and distances in parts of the range, rounded up. Both are on the careful side.
#[derive(Clone, Debug)]
struct Moves {
    corners: Vec<(i128, i128)>,
    /// How wide the range is. Nothing can move further.
    most: Rat,
}

const TICK: i128 = 1_000_000;
const WIDE: i128 = 100_000_000;
/// Where a line may end. Nothing moves so far, so it only keeps the numbers short.
const END: i128 = 1000 * WIDE;

fn max(a: Rat, b: Rat) -> Option<Rat> {
    Some(if a.checked_cmp(b)?.is_ge() { a } else { b })
}
fn min(a: Rat, b: Rat) -> Option<Rat> {
    Some(if a.checked_cmp(b)?.is_le() { a } else { b })
}
/// A number with fewer digits that is not smaller, if this one is long.
fn round_up(v: Rat) -> Option<Rat> {
    if v.denom() > LONG { Some(neighbours(v)?[1]) } else { Some(v) }
}
fn round_down(v: Rat) -> Option<Rat> {
    if v.denom() > LONG { Some(neighbours(v)?[0]) } else { Some(v) }
}

/// `a * b / c`, rounded up. Only for `c` above zero.
fn share(a: i128, b: i128, c: i128) -> Option<i128> {
    Some(-a.checked_mul(b)?.checked_neg()?.div_euclid(c))
}

impl Moves {
    /// Before the agent starts it has done nothing, so only the drift counts.
    fn at_rest(drift: Option<Rat>, most: Rat) -> Option<Moves> {
        let mut out = Moves { corners: vec![], most };
        let parts = match drift {
            None => None,
            Some(d) => Some(out.parts(d)?),
        };
        match parts {
            Some(0) => {}
            // The same in every tick before, until it is more than the range.
            Some(d) if d < WIDE => out.corners = vec![(0, d), (WIDE / d * TICK, d + WIDE / d * d)],
            _ => out.corners = vec![(0, WIDE)],
        }
        Some(out)
    }

    /// A distance in parts of the range, rounded up.
    fn parts(&self, v: Rat) -> Option<i128> {
        if self.most.is_zero() {
            return Some(0);
        }
        let v = v.div(self.most)?;
        // More than everything is as good as everything.
        if v.checked_cmp(Rat::int(-1))?.is_le() {
            return Some(-WIDE);
        }
        if v.checked_cmp(Rat::ONE)?.is_ge() {
            return Some(WIDE);
        }
        share(v.numer(), WIDE, v.denom())
    }

    /// One more tick, in which it moves by at most `net`, and on the way by at most `peak`.
    fn tick(&mut self, net: Rat, peak: Rat) -> Option<()> {
        let (net, peak) = (self.parts(net)?, self.parts(peak)?);
        // The tick before began where the second of these is.
        let mut all = vec![(0, peak), (TICK, net)];
        for (age, far) in &self.corners {
            let (age, far) = (age.checked_add(TICK)?, far + net);
            if far > END {
                // The line to it ends where nothing can move further.
                let &(young, near) = all.last()?;
                all.push((young + (age - young).checked_mul(END - near)?.div_euclid(far - near), END));
                break;
            }
            all.push((age, far));
        }
        self.corners.clear();
        for corner in all {
            self.push(corner)?;
        }
        while self.corners.len() > CORNERS {
            // As far as the older one, and as young as the other: this is never too little.
            let (_, far) = self.corners.pop()?;
            let (age, _) = self.corners.pop()?;
            self.push((age, far))?;
        }
        Some(())
    }

    /// Adds the oldest one. Only corners matter that lie above the line between their neighbours.
    fn push(&mut self, (age, far): (i128, i128)) -> Option<()> {
        let kept = &mut self.corners;
        if far <= kept.last().map_or(0, |k| k.1) {
            return Some(());
        }
        while let Some(&(b_age, b_far)) = kept.last() {
            let (a_age, a_far) = if kept.len() > 1 { kept[kept.len() - 2] } else { (0, 0) };
            // The first corner can be a step at age zero, which always counts.
            if b_age == 0 || (b_far - a_far).checked_mul(age - b_age)? > (far - b_far).checked_mul(b_age - a_age)? {
                break;
            }
            kept.pop();
        }
        kept.push((age, far));
        Some(())
    }

    /// How far it can have moved since what a sensor shows that is so late on average.
    fn since(&self, late: Rat) -> Option<Rat> {
        if late.is_zero() {
            return Some(Rat::ZERO);
        }
        let late = share(late.numer(), TICK, late.denom())?;
        let mut young = (0, 0);
        for &(age, far) in &self.corners {
            if age > late {
                young.1 += share(far - young.1, late - young.0, age - young.0)?;
                break;
            }
            young = (age, far);
        }
        self.most.mul(Rat::new(young.1.min(WIDE), WIDE)?)
    }
}

impl Reach {
    /// What can be there when an agent starts. `None` if the numbers are too long.
    pub fn at_start(q: &Quantity, drift: Option<Drift>, shown: Rat) -> Option<Reach> {
        let (range, late) = (q.range?, q.late?);
        let most = range.1.sub(range.0)?;
        let d = drift.unwrap_or(Drift { up: None, down: None });
        let (up, down) = (Moves::at_rest(d.up, most)?, Moves::at_rest(d.down, most)?);
        let mut out = Reach { there: range, range, error: q.error, late, up, down };
        out.there = out.fits(shown)?;
        Some(out)
    }

    /// Everything that fits this reading alone.
    fn fits(&self, shown: Rat) -> Option<(Rat, Rat)> {
        let lo = shown.sub(self.error)?.sub(self.down.since(self.late)?)?;
        let hi = shown.add(self.error)?.add(self.up.since(self.late)?)?;
        Some((clamp(round_down(lo)?, self.range)?, clamp(round_up(hi)?, self.range)?))
    }

    /// After an action that changes it by `least` to `most` and would lead to `next`,
    /// without the drift.
    pub fn act(&mut self, (least, most): (Rat, Rat), next: (Rat, Rat), drift: Option<Drift>) -> Option<()> {
        let wide = self.up.most;
        let d = drift.unwrap_or(Drift { up: None, down: None });
        let positive = |v: Rat| max(v, Rat::ZERO);
        let (up, down) = (d.up.unwrap_or(wide), d.down.unwrap_or(wide));
        // At the end of its range it stays there instead of moving on. That needs no care: no
        // moment before was further out, so the younger corners already say enough.
        let (rise, fall) = (most.add(up)?, down.sub(least)?);
        self.up.tick(rise, up.add(positive(most)?)?)?;
        self.down.tick(fall, down.add(positive(least.neg())?)?)?;
        let lo = d.down.map_or(Some(self.range.0), |d| clamp(round_down(next.0.sub(d)?)?, self.range))?;
        let hi = d.up.map_or(Some(self.range.1), |d| clamp(round_up(next.1.add(d)?)?, self.range))?;
        self.there = (lo, hi);
        Some(())
    }

    /// Takes away what does not fit a reading. False if nothing is left. Then something
    /// is not as declared, and only this reading counts.
    pub fn see(&mut self, shown: Rat) -> bool {
        let Some(fits) = self.fits(shown) else { return true };
        let both = max(self.there.0, fits.0).zip(min(self.there.1, fits.1));
        let Some((lo, hi)) = both else { return true };
        let some = lo.checked_cmp(hi).is_some_and(|o| o.is_le());
        self.there = if some { (lo, hi) } else { fits };
        some
    }

    /// The middle, and how far the ends are from it.
    pub fn middle(&self) -> Option<(Rat, Rat)> {
        let half = self.there.1.sub(self.there.0)?.div(Rat::int(2))?;
        Some((self.there.0.add(half)?, half))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The furthest mixture of two moments, by trying all of them. This is what the corners are for.
    fn tried(moves: &[(i64, i64)], late: f64, wide: f64) -> f64 {
        let (mut far, mut points) = (0.0, vec![(0.0, 0.0)]);
        for (i, (net, peak)) in moves.iter().rev().enumerate() {
            points.push((i as f64, far + *peak as f64));
            far += *net as f64;
            points.push((i as f64 + 1.0, far));
        }
        // Before the start it was at rest.
        points.push((1e9, far));
        let mut best = 0.0f64;
        for a in points.iter().filter(|p| p.0 <= late) {
            best = best.max(a.1);
            for b in points.iter().filter(|p| p.0 > late) {
                best = best.max(a.1 + (b.1 - a.1) * (late - a.0) / (b.0 - a.0));
            }
        }
        best.min(wide)
    }

    #[test]
    fn corners_say_how_far_it_can_have_moved() {
        let mut seed = 7u64;
        let mut random = |n: i64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as i64 % n
        };
        for kind in 0..40 {
            // The last kind gets faster all the time, so that every tick is a corner.
            let faster = kind % 4 == 3;
            let wide = if faster { 10_000 } else { 1000 };
            let mut m = Moves::at_rest(Some(Rat::ZERO), Rat::int(wide)).unwrap();
            let mut moves = vec![];
            for tick in 0..90 {
                let net = if faster { tick } else { random(21) - 10 - kind % 4 };
                let peak = net.max(0) + random(3);
                moves.push((net, peak));
                m.tick(Rat::int(net), Rat::int(peak)).unwrap();
                for late in [1, 5, 12, 50, 200, 320] {
                    let (found, real) = (m.since(Rat::new(late, 4).unwrap()).unwrap().to_f64(), tried(&moves, late as f64 / 4.0, wide as f64));
                    assert!(found >= real - 1e-9, "{kind} {tick} {late}: {found} is less than {real}");
                    assert!(moves.len() > CORNERS || found <= real + 1e-3, "{kind} {tick} {late}: {found} is more than {real}");
                }
            }
        }
    }
}
