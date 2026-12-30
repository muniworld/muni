//! The size of a sum of waves, as comparisons that the proof core can use.
//!
//! Waves of the same frequency add up like arrows: each has a strength, and a
//! direction that is its phase. How long the sum is depends on squares, which a
//! linear proof cannot express. But if an arrow points at most `d` away from a
//! direction `u`, its length is at most its part along `u` divided by `cos(d)`. So it
//! is enough to look along a few directions, one near every way the sum can point.
//!
//! Everything here is trusted. Cosines are rounded to the side that makes a claim
//! harder to prove.

use crate::linear::{Lin, Var};
use crate::rational::Rat;

/// One wave of a `size`, for the message about a counterexample.
#[derive(Clone, Debug)]
pub struct Wave {
    pub strength: Lin,
    /// `None` if the phase is not known.
    pub phase: Option<Phase>,
}

/// `at` plus anything from `lo` to `hi`, in degrees.
#[derive(Clone, Debug)]
pub struct Phase {
    pub at: Lin,
    pub lo: Rat,
    pub hi: Rat,
}

/// One of the claims that together say how large a sum of waves can get.
#[derive(Clone, Debug)]
pub struct Piece {
    /// All pieces of one `size` have the same.
    pub origin: usize,
    /// Which part of a changing phase this is about.
    pub sector: usize,
    /// The direction in degrees, and how far apart they are.
    pub toward: Rat,
    pub apart: Rat,
    pub waves: Vec<Wave>,
    pub limit: Lin,
    /// Whether finer pieces could still prove more.
    pub can_refine: bool,
}

impl Piece {
    /// Whether this one says something similar, so that it can help to prove the other.
    pub fn is_near(&self, other: &Piece) -> bool {
        self.origin == other.origin && self.sector.abs_diff(other.sector) <= 1 && {
            let turn = (self.toward.to_f64() - other.toward.to_f64()).rem_euclid(360.0);
            turn.min(360.0 - turn) <= self.apart.to_f64() * 1.01
        }
    }

    pub fn rename(&self, f: impl Fn(Var) -> Var + Copy) -> Option<Piece> {
        let mut out = self.clone();
        for w in &mut out.waves {
            w.strength = w.strength.rename(f)?;
            if let Some(p) = &mut w.phase {
                p.at = p.at.rename(f)?;
            }
        }
        out.limit = out.limit.rename(f)?;
        Some(out)
    }

    /// How large the sum can be with these values, and its limit. Only for messages,
    /// and to decide if finer pieces are worth a try.
    pub fn measure(&self, value: impl Fn(Var) -> Rat + Copy) -> Option<(f64, f64)> {
        let mut arrows = vec![];
        for w in &self.waves {
            let strength = w.strength.eval(value)?.to_f64();
            let phase = match &w.phase {
                None => None,
                Some(p) => {
                    let at = p.at.eval(value)?.to_f64();
                    Some((at + p.lo.to_f64(), at + p.hi.to_f64()))
                }
            };
            arrows.push((strength, phase));
        }
        let along = |u: f64| -> f64 {
            let part = |(lo, hi): (f64, f64)| {
                if ((hi - u) / 360.0).floor() * 360.0 >= lo - u {
                    return 1.0;
                }
                (lo - u).to_radians().cos().max((hi - u).to_radians().cos())
            };
            arrows.iter().map(|(a, p)| a * p.map_or(1.0, part)).sum()
        };
        Some(((0..720).map(|u| along(u as f64 / 2.0)).fold(0.0, f64::max), self.limit.eval(value)?.to_f64()))
    }
}

/// Part of a circle: where it starts, from 0 to 360, and how long it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub from: Rat,
    pub length: Rat,
}

const FULL: i64 = 360;

/// Between 0 and 360.
fn turned(degrees: Rat) -> Option<Rat> {
    let turns = degrees.numer().div_euclid(degrees.denom().checked_mul(FULL as i128)?);
    degrees.sub(Rat::new(turns.checked_mul(FULL as i128)?, 1)?)
}

/// The directions in which a sum of waves can point, if each phase is in one of these
/// ranges and no strength is negative.
pub fn reach(phases: &[(Rat, Rat)]) -> Option<Arc> {
    let full = Arc { from: Rat::ZERO, length: Rat::int(FULL) };
    let mut arcs = vec![];
    for (lo, hi) in phases {
        arcs.push((turned(*lo)?, hi.sub(*lo)?));
    }
    if arcs.is_empty() {
        return Some(Arc { from: Rat::ZERO, length: Rat::ZERO });
    }
    arcs.sort_by(|a, b| a.0.checked_cmp(b.0).unwrap_or(std::cmp::Ordering::Equal));
    // The sum lies opposite a gap, if that is at least half of the circle. Otherwise the
    // waves can pull in any direction. Going round twice finds what reaches past 360.
    let mut end = arcs[0].0;
    for (turn, (from, length)) in [0, FULL].iter().flat_map(|t| arcs.iter().map(move |a| (*t, *a))) {
        let from = from.add(Rat::int(turn))?;
        let gap = from.sub(end)?;
        if turn > 0 && gap.checked_cmp(Rat::int(FULL / 2))?.is_ge() {
            return Some(Arc { from: turned(from)?, length: Rat::int(FULL).sub(gap)? });
        }
        let own = from.add(length)?;
        if own.checked_cmp(end)?.is_gt() {
            end = own;
        }
    }
    Some(full)
}

/// Directions at most `apart` from each other that cover an arc, so that each point of it
/// is at most the second result away from one of them.
pub fn directions(arc: Arc, apart: Rat) -> Option<(Vec<Rat>, Rat)> {
    let count = arc.length.div(apart)?;
    let count = (count.numer().checked_add(count.denom() - 1)?.div_euclid(count.denom())).max(1);
    let half = arc.length.div(Rat::new(count.checked_mul(2)?, 1)?)?;
    let mut out = vec![];
    for i in 0..count {
        out.push(turned(arc.from.add(half.mul(Rat::new(2 * i + 1, 1)?)?)?)?);
    }
    Some((out, half))
}

/// At least the largest cosine between `lo` and `hi` degrees.
pub fn most(lo: Rat, hi: Rat) -> Option<Rat> {
    let start = turned(lo)?;
    let end = start.add(hi.sub(lo)?)?;
    if start.is_zero() || end.checked_cmp(Rat::int(FULL))?.is_ge() {
        return Some(Rat::ONE);
    }
    let (a, b) = (cosine(start, true)?, cosine(end, true)?);
    Some(if a.checked_cmp(b)?.is_ge() { a } else { b })
}

/// At most the cosine of this many degrees.
pub fn least(degrees: Rat) -> Option<Rat> {
    cosine(degrees, false)
}

/// Cosines have this many parts.
const PARTS: i128 = 1_000_000;

/// The cosine rounded up or down.
fn cosine(degrees: Rat, up: bool) -> Option<Rat> {
    // Fold it into 0 to 180, and then into 0 to 90 with a sign.
    let mut d = turned(degrees)?;
    if d.checked_cmp(Rat::int(180))?.is_gt() {
        d = Rat::int(FULL).sub(d)?;
    }
    // These are the only whole or fractional degrees whose cosine is a fraction.
    for (at, num, den) in [(0, 1, 1), (60, 1, 2), (90, 0, 1), (120, -1, 2), (180, -1, 1)] {
        if d == Rat::int(at) {
            return Rat::new(num, den);
        }
    }
    let x = series(d.to_f64());
    // The series is right to at least twelve digits, which this leaves room for.
    let scaled = x * PARTS as f64;
    let rounded = if up { (scaled + 1e-3).ceil() } else { (scaled - 1e-3).floor() };
    Rat::new((rounded as i128).clamp(-PARTS, PARTS), PARTS)
}

/// The cosine of 0 to 180 degrees. It uses only operations that give the same result
/// on every computer, so that a program is accepted on all of them or on none.
fn series(degrees: f64) -> f64 {
    let (d, sign) = if degrees > 90.0 { (180.0 - degrees, -1.0) } else { (degrees, 1.0) };
    let x = d * (std::f64::consts::PI / 180.0);
    let (mut term, mut sum) = (1.0, 1.0);
    for k in 1..15 {
        let n = (2 * k) as f64;
        term *= -x * x / (n * (n - 1.0));
        sum += term;
    }
    sign * sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosines_are_rounded_to_the_safe_side() {
        for tenths in 0..7200i128 {
            let d = Rat::new(tenths, 10).unwrap();
            let exact = (tenths as f64 / 10.0).to_radians().cos();
            let (up, down) = (cosine(d, true).unwrap().to_f64(), cosine(d, false).unwrap().to_f64());
            assert!(up >= exact - 1e-15 && down <= exact + 1e-15 && up - down < 2.1e-6, "{tenths}: {down} {exact} {up}");
        }
    }

    /// Every sum points where `reach` says, near one of the directions.
    #[test]
    fn directions_cover_every_sum() {
        let mut seed = 5u64;
        let mut below = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) % n
        };
        let (mut narrow, mut full) = (0, 0);
        for _ in 0..20_000 {
            let ranges: Vec<(i64, i64)> = (0..1 + below(4))
                .map(|_| {
                    let lo = below(1000) as i64 - 400;
                    (lo, lo + [0, 0, 10, 60, 200, 400][below(6) as usize])
                })
                .collect();
            let exact: Vec<_> = ranges.iter().map(|(a, b)| (Rat::int(*a), Rat::int(*b))).collect();
            let arc = reach(&exact).unwrap();
            if arc.length == Rat::int(360) { full += 1 } else { narrow += 1 }
            let (directions, half) = directions(arc, Rat::int([1, 7, 30][below(3) as usize])).unwrap();
            let (mut x, mut y) = (0.0, 0.0);
            for (lo, hi) in &ranges {
                let phase = (*lo as f64 + (hi - lo) as f64 * below(1001) as f64 / 1000.0).to_radians();
                let strength = below(4) as f64;
                (x, y) = (x + strength * phase.cos(), y + strength * phase.sin());
            }
            if x.hypot(y) < 1e-6 {
                continue;
            }
            let points = y.atan2(x).to_degrees();
            let near = directions.iter().any(|u| {
                let turn = (points - u.to_f64()).rem_euclid(360.0);
                turn.min(360.0 - turn) <= half.to_f64() + 1e-6
            });
            assert!(near, "{ranges:?} points to {points}, not near {arc:?}");
        }
        assert!(narrow > 1000 && full > 1000, "unbalanced: {narrow} {full}");
    }

    #[test]
    fn the_largest_cosine_of_a_range_is_found() {
        for lo in (-720..720).step_by(7) {
            for length in [0, 1, 45, 90, 179, 200, 360, 500] {
                let found = most(Rat::int(lo), Rat::int(lo + length)).unwrap().to_f64();
                let exact = (0..=length).map(|i| ((lo + i) as f64).to_radians().cos()).fold(-1.0, f64::max);
                assert!(found >= exact - 1e-12 && found <= exact + 2e-6, "{lo} {length}: {found} {exact}");
            }
        }
    }
}
