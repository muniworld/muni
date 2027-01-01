//! Sensors that are late, silent or stuck. Promises are checked on what is really there.

use muni_compiler::{check, IntentState, Rat};
use muni_interfaces::{Command, CueQuery, IntuitionLayer, Reading, TickRecord, World};
use muni_runtime::{Disturbance, Executor, ReferenceLayer, SimWorld, StartError, TeamExecutor};

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn from(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

/// Wants anything, as strongly as it can.
struct Greedy(Dice);
impl IntuitionLayer for Greedy {
    fn name(&self) -> String {
        "greedy".into()
    }
    fn read(&mut self, _: &CueQuery) -> Option<Reading> {
        let (degree, intensity) = (self.0.from(0, 10) as f64 / 10.0, [0.0, 0.5, 1.0][self.0.from(0, 2) as usize]);
        Some(Reading { degree, intensity, state: IntentState::parse("aligned.focused")? })
    }
}

/// Everything is counted in millionths here, and nothing is shared with the runtime.
const K: i64 = 1_000_000;

/// A world whose two sensors show a mixture of earlier moments.
struct Slow {
    /// What is there now and what was there before, the newest first.
    real: [Vec<i64>; 2],
    shown: [Option<i64>; 2],
    /// In ticks and quarters of a tick.
    late: [(i64, i64); 2],
    off: [i64; 2],
    /// Up and down.
    drift: [[i64; 2]; 2],
    steps: Steps,
    mode: u64,
    silent: bool,
    dice: Dice,
}

#[derive(Clone, Copy)]
struct Steps {
    rise: i64,
    sink: i64,
}

impl Slow {
    fn show(&mut self) {
        for q in 0..2 {
            let (whole, quarters) = self.late[q];
            let past = &self.real[q];
            let now = past[0];
            // A change can come at the very beginning of a tick, so a moment that is just older
            // than `age` ticks can still be like the end of the tick before.
            let was = |age: i64| past[(age as usize + 1).min(past.len() - 1)];
            let mix = |a: i64, b: i64| {
                let (young, old) = (was(a), was(b));
                // A little too little of the old one is still not too late.
                young + ((old - young) as i128 * (4 * (whole - a) + quarters) as i128 / (4 * (b - a)) as i128) as i64
            };
            let oldest = past.len() as i64 + 1;
            let seen = if (whole, quarters) == (0, 0) {
                now
            } else {
                match self.mode % 4 {
                    0 => mix(whole, whole + 1),
                    1 => {
                        let (a, b) = (self.dice.from(0, whole), self.dice.from(whole + 1, whole + 1 + oldest));
                        mix(a, b)
                    }
                    side => {
                        let all = (0..=whole).flat_map(|a| (whole + 1..=whole + 1 + oldest).map(move |b| (a, b)));
                        let all = all.map(|(a, b)| mix(a, b));
                        if side == 2 { all.max().unwrap() } else { all.min().unwrap() }
                    }
                }
            };
            let most = self.off[q] * K;
            let off = match self.mode % 3 {
                0 => most,
                1 => -most,
                _ => self.dice.from(-most, most),
            };
            let silent = self.silent && self.dice.from(0, 3) == 0;
            self.shown[q] = (!silent).then(|| (seen + off).clamp(0, 40 * K));
        }
    }
}

impl World for Slow {
    fn sense(&mut self, q: &str) -> Option<Rat> {
        self.shown[(q == "y") as usize].and_then(|v| Rat::new(v as i128, K as i128))
    }
    fn act(&mut self, c: &Command) {
        let [x, y] = [self.real[0][0], self.real[1][0]];
        let by = c.args.first().map_or(0, |a| (a.1.to_f64() * K as f64).round() as i64);
        // Worked out from the program, and not from what the runtime expects.
        let (dx, dy) = match c.action.as_str() {
            "home" => ((20 * K - x) / 4, (20 * K - y) / 4),
            "up" => (self.steps.rise * K, 0),
            "forward" => (by, by),
            "toward" => ((y - x) / 2, 0),
            "drop" => (-self.steps.sink * K, 0),
            other => panic!("{other}"),
        };
        for (q, d) in [dx, dy].into_iter().enumerate() {
            // One less, because what is above was rounded.
            let [up, down] = self.drift[q].map(|d| (d * K - 1).max(0));
            let push = match self.mode / 4 {
                0 => up,
                1 => -down,
                2 => [up, -down][(self.real[q].len() / 5) % 2],
                _ => self.dice.from(-down, up),
            };
            let next = (self.real[q][0] + d + push).clamp(0, 40 * K);
            self.real[q].insert(0, next);
        }
        self.show();
    }
}

/// Random programs, and worlds that know nothing of how the runtime works it out. What is
/// there has to stay within what the runtime thinks possible, and the promises have to hold.
#[test]
fn promises_hold_for_what_is_there_however_late_the_sensors_are() {
    let mut dice = Dice(41);
    let (mut accepted, mut rejected, mut ran, mut fell_back) = ([0; 4], 0, 0, 0);
    for round in 0..240 {
        let kind = round % 4;
        let mut n = |lo, hi| dice.from(lo, hi);
        let (late, off) = ([(n(0, 4), n(0, 3)), (n(0, 2), n(0, 3))], [n(0, 2), n(0, 1)]);
        let drift = [[n(1, 2), n(1, 2)], [n(1, 2), n(1, 2)]];
        let (rise, sink, push) = (n(0, 4), n(0, 4), n(1, 4));
        let (least, most, far) = (n(2, 9), n(31, 38), n(20, 26));
        // What is just enough, or a little more or less.
        let mut about = |v: i64| v + n(-1, 4).max(0) - i64::from(n(0, 9) == 0);
        let claim = match kind {
            0 => format!("x >= {least}"),
            1 => format!("x <= {most}"),
            2 => format!("x - y <= {far}"),
            _ => format!("x - last x <= {}", about(5 + drift[0][0])),
        };
        let (top, low) = (most - drift[0][0], least + drift[0][1]);
        let (high, low) = (top - about(0), about(low));
        let apart = far - drift[0][0] - drift[1][1];
        let src = format!(
            "agent R {{
               state: observed.steady intent: aligned.careful tick: 1s
               sense x: ratio in 0..40 give or take {} late {}ms drift up {} down {}
               sense y: ratio in 0..40 give or take {} late {}ms drift up {} down {}
               start when x >= 10 and x <= 30 and x - y <= 15
               reflex home {{ x += (20 - x) / 4 y += (20 - y) / 4 }}
               reflex up requires x <= {} and x - y <= {} {{ x += {rise} }}
               action forward(by: ratio in -{push}..{push}) requires x + by <= {high} and x + by >= {low} and x - y <= {apart} {{ x += by y += by }}
               action toward requires y - x <= 10 and (x + y) / 2 <= {high} and (x + y) / 2 >= {low} {{ x += (y - x) / 2 }}
               action drop requires x - {sink} >= {low} {{ x -= {sink} }}
               fallback up else home
               perceive all {{
                 when x is sensed with \"a\" {{ intend forward }}
                 when x is sensed with \"b\" {{ intend toward intend drop }}
                 when x >= {} {{ intend forward(about ({push})) }}
               }}
               invariant safe {{ assert {claim} }}
             }}",
            off[0], late[0].0 * 1000 + late[0].1 * 250, drift[0][0], drift[0][1],
            off[1], late[1].0 * 1000 + late[1].1 * 250, drift[1][0], drift[1][1],
            high - rise, apart - rise, about(15),
        );
        let report = check(&src);
        assert!(report.program.is_some(), "the template is broken: {:?}\n{src}", report.diagnostics);
        if !report.is_proved() {
            rejected += 1;
            continue;
        }
        accepted[kind] += 1;
        for mode in 0..32 {
            let real = [vec![20 * K], vec![20 * K]];
            let steps = Steps { rise, sink };
            let (mode, silent) = (mode % 16, mode >= 16);
            let shown = [Some(20 * K); 2];
            let mut world = Slow { real, shown, late, off, drift, steps, mode, silent, dice: Dice(mode + 7) };
            let Ok(mut ex) = Executor::start(&report, None, &mut world) else { continue };
            for _ in 0..40 {
                let real = [world.real[0][0], world.real[1][0]];
                let before = world.real[0].get(1).copied().unwrap_or(real[0]);
                let r = ex.step(&mut world, &mut Greedy(Dice(mode))).unwrap();
                assert!(r.invariants_hold && r.breaches.is_empty(), "a false alarm: {r:?}\n{src}");
                for (q, v) in ["x", "y"].iter().zip(real) {
                    let (lo, hi) = r.there[*q];
                    let v = v as f64 / K as f64;
                    assert!(lo - 1e-9 <= v && v <= hi + 1e-9, "{q} is {v} and not in {lo}..{hi}: {r:?}\n{src}");
                }
                let [x, y] = real;
                let kept = match kind {
                    0 => x >= least * K,
                    1 => x <= most * K,
                    2 => x - y <= far * K,
                    _ => x - before <= claim.rsplit(' ').next().unwrap().parse::<i64>().unwrap() * K,
                };
                assert!(kept, "{claim} is broken with {real:?}: {r:?}\n{src}");
                (ran, fell_back) = (ran + i32::from(!r.fallback), fell_back + i32::from(r.fallback));
            }
        }
        for d in [Disturbance::Worst, Disturbance::Random, Disturbance::None] {
            let agent = &report.proved_program().unwrap().agents[0];
            let mut world = SimWorld::new(agent, d, round as u64).unwrap();
            // A room that is too narrow for what nobody knows is no mistake.
            let Ok(mut ex) = Executor::start(&report, None, &mut world) else { continue };
            for _ in 0..40 {
                let real = ["x", "y"].map(|q| world.real(q).unwrap().to_f64());
                let r = ex.step(&mut world, &mut Greedy(Dice(round as u64))).unwrap();
                assert!(r.invariants_hold && r.breaches.is_empty(), "a false alarm: {r:?}\n{src}");
                for (q, v) in ["x", "y"].iter().zip(real) {
                    let (lo, hi) = r.there[*q];
                    assert!(lo - 1e-9 <= v && v <= hi + 1e-9, "{q} is {v} and not in {lo}..{hi}: {r:?}\n{src}");
                }
            }
        }
    }
    println!("{accepted:?} accepted, {rejected} rejected, {ran} chosen, {fell_back} fallbacks");
    assert!(accepted.iter().all(|a| *a > 15) && rejected > 30 && ran > 20_000, "unbalanced: {accepted:?} {rejected} {ran} {fell_back}");
}

/// Shows what it is told to.
struct Script(Vec<Option<&'static str>>, usize, Vec<Command>);
impl World for Script {
    fn sense(&mut self, _: &str) -> Option<Rat> {
        self.0.get(self.1).copied().flatten().and_then(Rat::parse_decimal)
    }
    fn act(&mut self, c: &Command) {
        self.1 += 1;
        self.2.push(c.clone());
    }
}

fn robot(sensor: &str) -> String {
    format!(
        "agent R {{
           state: observed.steady intent: aligned.careful tick: 100ms
           sense gap: length in 0m..5m {sensor} drift 3cm
           start when gap >= 1m
           reflex back_off {{ gap += 10cm }}
           reflex wait requires gap is sensed and gap >= 53cm {{}}
           fallback wait else back_off
           action walk(v: speed in -1m/s..1m/s) requires gap - v * tick >= 53cm {{ gap -= v * tick }}
           perceive person {{ when gap >= 60cm {{ intend walk(about ((gap - 60cm) / tick)) }} }}
           invariant far {{ assert gap >= 50cm }}
         }}"
    )
}

fn run(src: &str, readings: Vec<Option<&'static str>>) -> Vec<TickRecord> {
    let report = check(src);
    let n = readings.len();
    let mut world = Script(readings, 0, vec![]);
    let mut ex = Executor::start(&report, None, &mut world).unwrap();
    (0..n).map(|_| ex.step(&mut world, &mut ReferenceLayer).unwrap()).collect()
}

fn there(r: &TickRecord) -> [i64; 2] {
    [r.there["gap"].0, r.there["gap"].1].map(|v| (v * 1000.0).round() as i64)
}

/// What was worked out by hand.
#[test]
fn what_can_be_there_follows_from_the_age_of_a_reading() {
    // At the start: 2 cm, and 3 cm in each of the 3 ticks and in this one.
    let src = robot("give or take 2cm late 300ms");
    let silent = run(&src, vec![Some("2"), None, None, Some("2")]);
    assert_eq!(there(&silent[0]), [1860, 2140]);
    // It walks 10 cm closer in every tick, and may be 3 cm further off each time.
    assert_eq!(silent[0].args["v"], 1.0);
    assert_eq!(there(&silent[1]), [1730, 2070]);
    assert_eq!(there(&silent[2]), [1600, 2000]);
    assert!(silent.iter().all(|r| r.breaches.is_empty() && !r.fallback), "{silent:#?}");
    assert_eq!(silent[1].missing, ["gap"]);
    assert_eq!(silent[1].values["gap"], 2.0);
    // Now 2 m is shown, which is at most 2 cm wrong. Since 3 ticks ago, or a little more, it
    // came closer by at most 3 * 10 + 4 * 3 cm. The highest value is the one from before.
    assert_eq!(there(&silent[3]), [1560, 1930]);

    // A sensor that follows at once is as before, except that it can be silent.
    let (late, plain) = (robot("give or take 2cm late 0s"), robot(""));
    assert_eq!(there(&run(&late, vec![Some("2"), Some("1.9")])[1]), [1880, 1920]);
    assert!(check(&plain).is_proved());
    assert!(run(&plain, vec![Some("2")])[0].there.is_empty());
}

#[test]
fn a_reading_that_fits_nothing_is_reported() {
    let src = robot("give or take 2cm late 100ms");
    let r = run(&src, vec![Some("2"), Some("1.95"), Some("3"), Some("3"), Some("9"), Some("3")]);
    let broken: Vec<bool> = r.iter().map(|r| !r.breaches.is_empty()).collect();
    assert_eq!(broken, [false, false, true, false, true, false], "{r:#?}");
    assert!(r[2].breaches[0].contains("which fits nothing from"), "{:?}", r[2].breaches);
    assert!(r[2].fallback);
    // From then on the new one counts.
    let [lo, hi] = there(&r[2]);
    assert!(lo < 3000 && hi > 3000 && lo > 2700, "{lo} {hi}");
    // A sensor that stands still while the robot walks up to it is found out in the end.
    let stuck = run(&robot("give or take 2cm late 300ms"), vec![Some("3"); 40]);
    assert!(stuck.iter().any(|r| !r.breaches.is_empty()), "{stuck:#?}");
}

/// The longer nothing comes, the less is allowed.
#[test]
fn an_agent_gets_more_careful_while_it_sees_nothing() {
    let src = robot("give or take 2cm late 0s");
    let mut readings = vec![Some("1.05")];
    readings.extend([None; 60]);
    let r = run(&src, readings);
    let walked: Vec<f64> = r.iter().map(|r| r.args.get("v").copied().unwrap_or(f64::NAN)).collect();
    assert!(walked[0] > 0.3, "{walked:?}");
    assert!(r.iter().all(|r| r.invariants_hold && r.breaches.is_empty()), "{r:#?}");
    // At the fifth it can be anywhere from 51 to 79 cm, so the nearest allowed speed is backwards.
    assert_eq!((r[4].action.as_str(), there(&r[4])), ("walk", [510, 790]));
    assert!((walked[4] + 0.2).abs() < 1e-9, "{walked:?}");
    // Nobody knows whether it may wait, and `is sensed` is false, so it backs off.
    assert!(r[1..].iter().all(|r| r.action != "wait"));
    // However close the person came meanwhile, by 3 cm in each tick.
    let mut nearest = 1.03;
    for r in &r {
        assert!(nearest >= 0.5 - 1e-9, "{nearest} at {r:?}");
        nearest += if r.action == "back_off" { 0.1 } else { -r.args["v"] * 0.1 } - 0.03;
    }
}

#[test]
fn an_agent_only_starts_if_everything_possible_is_allowed() {
    let start = |sensor: &str, shown: &'static str| {
        let report = check(&robot(sensor));
        let started = Executor::start(&report, None, &mut Script(vec![Some(shown)], 0, vec![])).map(|_| ());
        started
    };
    assert_eq!(start("late 300ms", "1.12"), Ok(()));
    assert_eq!(start("late 300ms", "1.11"), Err(StartError::NotReady("gap >= 1m".into())));
    // If nothing limits how it gets closer, nobody knows anything at the start.
    let src = robot("late 300ms").replace("drift 3cm", "drift up 3cm").replace("assert gap >= 50cm", "assert gap <= 6m");
    let report = check(&src);
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    assert!(Executor::start(&report, None, &mut Script(vec![Some("4")], 0, vec![])).is_err());
}

/// The simulator finds a place to start from, and the worst late sensor does no harm.
#[test]
fn the_worst_late_sensor_does_no_harm() {
    for (sensor, often) in [("give or take 2cm late 300ms", true), ("late 9.4s", false)] {
        let report = check(&robot(sensor));
        let agent = &report.proved_program().unwrap().agents[0];
        for d in [Disturbance::Worst, Disturbance::Random, Disturbance::None] {
            let mut world = SimWorld::new(agent, d, 3).unwrap();
            let mut ex = Executor::start(&report, None, &mut world).unwrap();
            let mut nearest = f64::MAX;
            for _ in 0..400 {
                let r = ex.step(&mut world, &mut ReferenceLayer).unwrap();
                nearest = nearest.min(world.real("gap").unwrap().to_f64());
                assert!(r.breaches.is_empty() && r.invariants_hold, "{r:?}");
            }
            assert!(nearest >= 0.5, "{nearest}");
            assert!(!often || nearest < 0.75, "{nearest} is too shy");
        }
    }
}

/// Two robots carry something and share one late sensor. Each knows only its own acts and
/// how much the other one may do.
#[test]
fn a_team_can_share_a_late_sensor() {
    let src = "
      agent Robot {
        state: observed.steady intent: aligned.careful tick: 100ms
        sense gap: length in 0m..5m give or take 1cm late 250ms drift up 13cm down 8cm
        start when gap >= 1.5m
        reflex back_off { gap += 10cm }
        fallback back_off
        action walk(v: speed in -50cm/s..50cm/s) requires gap - v * tick >= 58cm { gap -= v * tick }
        perceive person { when gap >= 1m { intend walk(50cm/s) } }
        invariant far { assert gap >= 50cm }
      }
      team Pair {
        agent a: Robot
        agent b: Robot
        link a.gap = b.gap drift 3cm
        invariant far { assert a.gap >= 50cm }
      }";
    let report = check(src);
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    let program = report.proved_program().unwrap();
    for d in [Disturbance::Worst, Disturbance::Random] {
        let mut world = SimWorld::new(&program.teams[0].joint, d, 5).unwrap();
        let mut ex = TeamExecutor::start(&report, None, &mut world).unwrap();
        let mut walked = 0;
        for _ in 0..300 {
            let real = world.real("a.gap").unwrap().to_f64();
            let r = ex.step(&mut world, &mut ReferenceLayer).unwrap();
            assert!(real >= 0.5 && r.invariants_hold, "{real} {r:?}");
            for m in r.members.values() {
                let (lo, hi) = m.there["gap"];
                assert!(m.breaches.is_empty() && m.invariants_hold && lo - 1e-9 <= real && real <= hi + 1e-9, "{real} {m:?}");
                walked += i32::from(m.action == "walk");
            }
        }
        assert!(walked > 20, "{walked}");
    }
}

/// At the end of its range a quantity stays where it is, whatever pushes it.
#[test]
fn the_end_of_a_range_is_no_surprise() {
    let src = robot("late 250ms");
    let report = check(&src.replace("fallback wait else back_off", "fallback back_off").replace("when gap >= 60cm { intend walk(about ((gap - 60cm) / tick)) }", "when gap >= 4.9m { intend walk(1m/s) }"));
    let agent = &report.proved_program().unwrap().agents[0];
    for d in [Disturbance::Worst, Disturbance::Random] {
        for seed in 0..20 {
            let mut world = SimWorld::new(agent, d, seed).unwrap();
            let mut ex = Executor::start(&report, None, &mut world).unwrap();
            let mut highest = 0.0f64;
            for _ in 0..200 {
                let real = world.real("gap").unwrap().to_f64();
                let r = ex.step(&mut world, &mut ReferenceLayer).unwrap();
                let (lo, hi) = r.there["gap"];
                assert!(r.breaches.is_empty() && lo - 1e-9 <= real && real <= hi + 1e-9, "{real}: {r:?}");
                highest = highest.max(real);
            }
            assert!(highest > 4.9, "{highest}");
        }
    }
}
