//! Tries to break proven programs at run time.

use muni_compiler::{check, IntentState, Rat, Report};
use muni_interfaces::{Command, CueQuery, IntuitionLayer, Reading, TickRecord, Verdict, World};
use muni_runtime::{Disturbance, Executor, ReferenceLayer, SimWorld, StartError};

const OBSERVER: &str = include_str!("../../examples/observer.muni");
const GRIPPER: &str = include_str!("../../examples/gripper.muni");
const CART: &str = include_str!("../../examples/cart.muni");
const TANK: &str = include_str!("../../examples/tank.muni");
const ROOM: &str = include_str!("../../examples/room.muni");
const BATTERY: &str = include_str!("../../examples/battery.muni");
const HEAT_PUMP: &str = include_str!("../../examples/heat_pump.muni");
const KETTLE: &str = include_str!("../../examples/kettle.muni");
const FANS: &str = include_str!("../../examples/fans.muni");
const BALANCE: &str = include_str!("../../examples/balance.muni");
const CHIP: &str = include_str!("../../examples/chip.muni");
const FOLLOWER: &str = include_str!("../../examples/follower.muni");
const COMPANION: &str = include_str!("../../examples/companion.muni");

/// Answers with whatever is most likely to cause trouble.
struct Hostile(u64);
impl Hostile {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 8
    }
    fn number(&mut self) -> f64 {
        let n = self.next();
        [f64::NAN, f64::INFINITY, -1e300, 1e300, 0.0, 1.0, -0.0, (n % 1000) as f64 / 999.0][(n / 1000 % 8) as usize]
    }
}
impl IntuitionLayer for Hostile {
    fn name(&self) -> String {
        "hostile".into()
    }
    fn read(&mut self, _: &CueQuery) -> Option<Reading> {
        let states: Vec<IntentState> = IntentState::all().collect();
        let state = states[self.next() as usize % states.len()];
        (self.next() % 10 != 0).then(|| Reading { degree: self.number(), intensity: self.number(), state })
    }
}

/// Matches every cue as well as possible, with a fixed state.
struct Always(&'static str);
impl IntuitionLayer for Always {
    fn name(&self) -> String {
        "always".into()
    }
    fn read(&mut self, _: &CueQuery) -> Option<Reading> {
        Some(Reading { degree: 1.0, intensity: 1.0, state: IntentState::parse(self.0).unwrap() })
    }
}

fn run(report: &Report, d: Disturbance, seed: u64, ticks: u64, layer: &mut dyn IntuitionLayer) -> Vec<TickRecord> {
    let agent = &report.program.as_ref().unwrap().agents[0];
    let mut world = SimWorld::new(agent, d, seed).unwrap();
    let mut ex = Executor::start(report, None, &mut world).unwrap();
    (0..ticks).map(|_| ex.step(&mut world, layer).unwrap()).collect()
}

#[track_caller]
fn assert_safe(records: &[TickRecord], src: &str) {
    for r in records {
        assert!(r.invariants_hold && r.breaches.is_empty(), "{r:#?}\n{src}");
    }
}

#[test]
fn a_hostile_intuition_layer_cannot_break_the_invariants() {
    for src in [OBSERVER, GRIPPER, COMPANION, ROOM, BATTERY, TANK, CART, HEAT_PUMP, KETTLE, FANS, FOLLOWER, BALANCE, CHIP] {
        let report = check(src);
        for seed in 0..30 {
            for d in [Disturbance::Random, Disturbance::Worst, Disturbance::None] {
                assert_safe(&run(&report, d, seed, 300, &mut Hostile(seed + 1)), src);
            }
        }
    }
}

/// The end-to-end check of the proof core: random programs that it accepts
/// must be safe in the worst simulated world.
#[test]
fn accepted_random_programs_are_safe() {
    let mut rng = Hostile(99);
    let (mut accepted, mut rejected) = (0, 0);
    for seed in 0..1500 {
        let mut n = |lo: u64, hi: u64| lo + rng.next() % (hi - lo + 1);
        let limit = n(5, 9);
        let src = format!(
            "agent R {{
               state: observed.seeing intent: aligned.exploring
               sense gap: length in 0m..{top}dm drift {drift}cm
               var load: force in 0N..20N = {load}N
               start when gap >= {start}dm
               reflex back {{ gap += {back}cm load = {rest}N }}
               action near(step: length in 0cm..{step}cm) requires gap >= {room}dm and load <= {cap}N {{ gap -= step load += {more}N }}
               action drop(amount: force in 1N..{amount}N) requires load >= {amount}N {{ load -= amount }}
               fallback back
               perceive x {{
                 when gap is sensed with \"far\" {{ intend firmly.near() }}
                 when gap is sensed with \"near\" {{ intend drop() }}
               }}
               invariant safe {{
                 assert gap >= {limit}dm
                 assert load <= {heavy}N when gap <= {close}dm
               }}
             }}",
            top = n(20, 30), drift = n(0, 10), load = n(0, 8), start = n(limit - 1, limit + 4),
            back = n(6, 25), rest = n(0, 6), step = n(0, 25), room = n(limit, limit + 7), more = n(0, 3), cap = n(3, 14),
            amount = n(1, 9), heavy = n(8, 20), close = n(limit, limit + 4),
        )
        // There is no decimetre in the language, so write it as a product.
        .replace("dm", "0cm");
        let report = check(&src);
        if report.program.is_none() {
            panic!("the template is broken: {:?}", report.diagnostics);
        }
        if !report.is_proved() {
            rejected += 1;
            continue;
        }
        accepted += 1;
        for d in [Disturbance::Worst, Disturbance::Random] {
            assert_safe(&run(&report, d, seed, 120, &mut Always("aligned.exploring")), &src);
            assert_safe(&run(&report, d, seed, 120, &mut Hostile(seed + 1)), &src);
        }
    }
    assert!(accepted > 60 && rejected > 300, "unbalanced: {accepted} accepted, {rejected} rejected");
}

/// Moves as far as the program allows, or not at all. It is written without the simulator
/// of the runtime, so that the same mistake does not have to be in both.
struct AsDeclared {
    x: i64,
    up: Option<i64>,
    down: Option<i64>,
    rng: Hostile,
    /// Always up, always down, never, or any of them.
    mode: u64,
}

impl World for AsDeclared {
    fn sense(&mut self, _: &str) -> Option<Rat> {
        Some(Rat::int(self.x))
    }
    fn act(&mut self, command: &Command) {
        let effect = command.expected.first().map_or(0, |e| e.1.to_f64() as i64);
        let pick = if self.mode == 3 { self.rng.next() % 3 } else { self.mode };
        self.x += effect
            + match pick {
                0 => self.up.unwrap_or(40),
                1 => -self.down.unwrap_or(40),
                _ => 0,
            };
        self.x = self.x.clamp(0, 40);
    }
}

/// Random programs whose sensor is limited in one direction or in both.
#[test]
fn drift_in_one_direction_is_safe() {
    let mut rng = Hostile(7);
    let (mut two_way, mut one_way, mut rejected) = (0, 0, 0);
    for _ in 0..3000 {
        let mut n = |lo: u64, hi: u64| (lo + rng.next() % (hi - lo + 1)) as i64;
        let (up, down) = (Some(n(0, 6)), Some(n(0, 6)));
        let (up, down) = [(up, None), (None, down), (up, down)][n(0, 2) as usize];
        let say = |word: &str, d: Option<i64>| d.map_or(String::new(), |d| format!("{word} {d} "));
        let sign = |minus: bool| if minus { "-=" } else { "+=" };
        let (low, high) = (format!("assert x >= {}", n(0, 12)), format!("assert x <= {}", n(28, 40)));
        let src = format!(
            "agent R {{
               state: observed.steady intent: aligned.careful
               sense x: ratio in 0..40 drift {}{}
               start when x >= {} and x <= {}
               reflex back {{ x {} {} }}
               reflex forth requires x <= {} {{ x += {} }}
               action push requires x >= {} and x <= {} {{ x {} {} }}
               fallback forth else back
               perceive all {{ when x >= {} {{ intend push }} }}
               invariant safe {{ {} }}
             }}",
            say("up", up), say("down", down), n(14, 20), n(20, 26), sign(n(0, 2) > 0), n(0, 9), n(12, 28), n(0, 9),
            n(4, 22), n(18, 40), sign(n(0, 1) > 0), n(0, 9), n(0, 25),
            [low.clone(), high.clone(), format!("{low} {high}")][n(0, 2) as usize],
        );
        let report = check(&src);
        assert!(report.program.is_some(), "the template is broken: {:?}\n{src}", report.diagnostics);
        if !report.is_proved() {
            rejected += 1;
            continue;
        }
        *if up.is_none() || down.is_none() { &mut one_way } else { &mut two_way } += 1;
        for mode in 0..4 {
            let mut world = AsDeclared { x: 20, up, down, rng: Hostile(mode + 3), mode };
            let mut ex = Executor::start(&report, None, &mut world).unwrap();
            let records: Vec<_> = (0..60).map(|_| ex.step(&mut world, &mut Hostile(5)).unwrap()).collect();
            assert_safe(&records, &src);
        }
        // The simulator of the runtime agrees about what is allowed.
        for d in [Disturbance::Worst, Disturbance::Random] {
            assert_safe(&run(&report, d, 1, 60, &mut Hostile(5)), &src);
        }
    }
    assert!(one_way > 100 && two_way > 100 && rejected > 1000, "unbalanced: {one_way} {two_way} {rejected}");
}

/// Random programs whose invariants speak about one tick earlier. The invariants are
/// checked here again, on the recorded numbers and without the code of the runtime.
#[test]
fn invariants_about_one_tick_earlier_are_safe() {
    let mut rng = Hostile(11);
    let (mut accepted, mut rejected) = ([0; 4], 0);
    for round in 0..4000 {
        let mut n = |lo: u64, hi: u64| (lo + rng.next() % (hi - lo + 1)) as i64;
        let (drift, up, down, limit) = (n(0, 5), n(0, 9), n(0, 9), n(8, 24));
        let kind = (round % 4) as usize;
        let claim = [
            format!("y - last y <= {up}"),
            format!("last y - y <= {down} when last x <= {limit}"),
            format!("y <= last y when last x >= {limit}"),
            format!("x + y >= last x - {down} when y > last y"),
        ][kind].clone();
        let (more, less, ease, most) = (n(0, 9), n(0, 9), n(0, 9), n(8, 40));
        let src = format!(
            "agent R {{
               state: observed.steady intent: aligned.careful
               sense x: ratio in 0..40 drift {drift}
               var y: ratio in 0..20 = {}
               reflex rest {{ y = {} }}
               reflex ease requires y >= {ease} and x >= {} {{ y -= {ease} }}
               action more requires y <= {} and x <= {most} {{ y += {more} x -= {} }}
               action less(by: ratio in 0..{less}) requires y >= {less} and x <= {} {{ y -= by }}
               fallback ease else rest
               perceive all {{ when x >= {} {{ intend more }} when y >= {} {{ intend less }} }}
               invariant steady {{ assert {claim} }}
             }}",
            n(0, 20), ["y", "0", "y * 0.5"][n(0, 2) as usize], n(0, 30), n(5, 20), n(0, 6), n(8, 40), n(0, 20), n(0, 15),
        );
        let report = check(&src);
        assert!(report.program.is_some(), "the template is broken: {:?}\n{src}", report.diagnostics);
        if !report.is_proved() {
            rejected += 1;
            continue;
        }
        accepted[kind] += 1;
        for mode in 0..4 {
            let mut world = AsDeclared { x: 20, up: Some(drift), down: Some(drift), rng: Hostile(mode + 3), mode };
            let mut ex = Executor::start(&report, None, &mut world).unwrap();
            let records: Vec<_> = (0..60).map(|_| ex.step(&mut world, &mut Hostile(5)).unwrap()).collect();
            assert_safe(&records, &src);
            for pair in records.windows(2) {
                let (was, now) = (&pair[0].values, &pair[1].values);
                let ([x0, y0], [x1, y1]) = ([was["x"], was["y"]], [now["x"], now["y"]]);
                let (up, down, limit, e) = (up as f64, down as f64, limit as f64, 1e-6);
                let kept = match kind {
                    0 => y1 - y0 <= up + e,
                    1 => y0 - y1 <= down + e || x0 > limit,
                    2 => y1 <= y0 + e || x0 < limit,
                    _ => x1 + y1 >= x0 - down - e || y1 <= y0 + e,
                };
                assert!(kept, "{claim}: {was:?} {now:?}\n{src}");
            }
        }
    }
    assert!(accepted.iter().all(|a| *a > 30) && rejected > 1000, "unbalanced: {accepted:?} {rejected}");
}

/// Whether a relation holds for `x`, `y` and its limit.
type Related = fn(i64, i64, i64) -> bool;

/// Two sensors that belong together, and a drift that depends on the situation. This
/// world lists every next moment that the program assumes to be possible and picks one.
/// It shares no code with the simulator or the proof.
struct Together {
    x: i64,
    y: i64,
    /// The drift of `x` and `y`, and the smaller rise of `x` while `y` is at least `calm.1`.
    drift: (i64, i64),
    calm: (i64, i64),
    related: Related,
    limit: i64,
    mode: u64,
    rng: Hostile,
}

impl World for Together {
    fn sense(&mut self, q: &str) -> Option<Rat> {
        Some(Rat::int(if q == "x" { self.x } else { self.y }))
    }
    fn act(&mut self, command: &Command) {
        let effect = |q: &str| command.expected.iter().find(|e| e.0 == q).map_or(0, |e| e.1.to_f64() as i64);
        let (x, y) = (self.x + effect("x"), self.y + effect("y"));
        let up = if self.y >= self.calm.1 { self.calm.0.min(self.drift.0) } else { self.drift.0 };
        let mut possible = vec![];
        for dx in -self.drift.0..=up {
            for dy in -self.drift.1..=self.drift.1 {
                let next = ((x + dx).clamp(0, 20), (y + dy).clamp(0, 20));
                if (self.related)(next.0, next.1, self.limit) {
                    possible.push(next);
                }
            }
        }
        assert!(!possible.is_empty(), "no world is like this");
        let random = possible[self.rng.next() as usize % possible.len()];
        (self.x, self.y) = match self.mode {
            0 => possible.into_iter().max().unwrap(),
            1 => possible.into_iter().min().unwrap(),
            2 => possible.into_iter().max_by_key(|p| (p.1, p.0)).unwrap(),
            3 => possible.into_iter().min_by_key(|p| (p.1, p.0)).unwrap(),
            _ => random,
        };
    }
}

#[test]
fn relations_and_drift_that_depends_are_safe() {
    let relations: [(&str, Related); 4] = [
        ("assume x - y <= K assume y - x <= K", |x, y, k| (x - y).abs() <= k),
        ("assume x <= y + K", |x, y, k| x <= y + k),
        ("assume x >= K when y >= 10", |x, y, k| y < 10 || x >= k),
        ("assume x + y <= 20 + K when x > 4", |x, y, k| x <= 4 || x + y <= 20 + k),
    ];
    let mut rng = Hostile(13);
    // Those that are proved only with a relation, or only with the drift that depends.
    let (mut accepted, mut thanks, mut rejected) = ([0; 4], [0; 2], 0);
    for round in 0..4000 {
        let mut n = |lo: u64, hi: u64| (lo + rng.next() % (hi - lo + 1)) as i64;
        let kind = round % 4;
        let (drift, calm, limit) = ((n(0, 4), n(0, 4)), (n(0, 2), n(0, 14)), n(0, 6));
        let sign = |minus: bool| if minus { "-=" } else { "+=" };
        let relation = format!("relation both {{ {} }}", relations[kind].0.replace('K', &limit.to_string()));
        let depends = format!("drift up {} when y >= {}", calm.0, calm.1);
        let src = format!(
            "agent R {{
               state: observed.steady intent: aligned.careful
               sense x: ratio in 0..20 drift {} {depends}
               sense y: ratio in 0..20 drift {}
               {relation}
               start when x == 8 and y == 8
               reflex back requires y >= {} {{ x -= {} y -= {} }}
               reflex rest {{ }}
               action push requires {} <= {} and y >= {} {{ x {} {} y {} {} }}
               fallback back else rest
               perceive all {{ when x >= 0 {{ intend push }} }}
               invariant safe {{ assert {} }}
             }}",
            drift.0, drift.1, n(4, 20), n(0, 5), n(0, 5), ["x", "y"][n(0, 1) as usize], n(4, 18), n(0, 10),
            sign(n(0, 2) == 0), n(0, 4), sign(n(0, 2) == 0), n(0, 4),
            [format!("x <= {}", n(12, 20)), format!("y <= {}", n(12, 20)), format!("x - y <= {}", n(2, 12)), format!("x >= {} when y >= 12", n(0, 6))]
                [n(0, 3) as usize],
        );
        let report = check(&src);
        assert!(report.program.is_some(), "the template is broken: {:?}\n{src}", report.diagnostics);
        if !report.is_proved() {
            rejected += 1;
            continue;
        }
        accepted[kind] += 1;
        for (count, part) in thanks.iter_mut().zip([&relation, &depends]) {
            *count += u32::from(!check(&src.replace(part.as_str(), "")).is_proved());
        }
        for mode in 0..6 {
            let mut world = Together { x: 8, y: 8, drift, calm, related: relations[kind].1, limit, mode, rng: Hostile(mode + 3) };
            let mut ex = Executor::start(&report, None, &mut world).unwrap();
            let records: Vec<_> = (0..40).map(|_| ex.step(&mut world, &mut Hostile(5)).unwrap()).collect();
            assert_safe(&records, &src);
        }
        // The simulator of the runtime agrees about what is allowed.
        for d in [Disturbance::Worst, Disturbance::Random, Disturbance::None] {
            assert_safe(&run(&report, d, 1, 40, &mut Hostile(5)), &src);
        }
    }
    println!("{accepted:?} accepted, {thanks:?} only with a relation or a drift that depends, {rejected} rejected");
    assert!(accepted.iter().all(|a| *a > 40) && thanks.iter().all(|t| *t > 20) && rejected > 1000, "unbalanced: {accepted:?} {thanks:?} {rejected}");
}

/// The runtime checks what a program assumes, as far as it can be seen.
#[test]
fn a_broken_relation_is_reported() {
    let src = "agent Arm {
        state: observed.touching intent: aligned.careful
        sense a: torque in 0Nm..20Nm drift 2Nm drift up 0.5Nm when b >= 10Nm
        sense b: torque in 0Nm..20Nm
        relation gauges { assume a - b <= 1Nm assume b - a <= 1Nm }
        start when a <= 5Nm
        reflex rest { }
        fallback rest
        invariant safe { assert a >= 0Nm }
    }";
    let report = check(src);
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    let mut world = SimWorld::new(&report.program.as_ref().unwrap().agents[0], Disturbance::None, 0).unwrap();
    let mut ex = Executor::start(&report, None, &mut world).unwrap();
    let mut after = |a: &str, b: &str| {
        assert!(world.set("a", Rat::parse_decimal(a).unwrap()) && world.set("b", Rat::parse_decimal(b).unwrap()));
        ex.step(&mut world, &mut ReferenceLayer).unwrap().breaches
    };
    after("0", "0");
    assert_eq!(after("1", "2"), Vec::<String>::new());
    let broken = after("1", "2.5");
    assert!(broken.len() == 1 && broken[0].contains("`b - a <= 1Nm` is not true, but `relation gauges`"), "{broken:?}");
    // While `b` is high, `a` rises more slowly.
    for (a, b) in [("3", "3"), ("5", "5"), ("7", "7"), ("9", "10")] {
        assert_eq!(after(a, b), Vec::<String>::new());
    }
    assert_eq!(after("10", "10").len(), 1);
    assert_eq!(after("10.5", "10").len(), 0);
}

#[test]
fn an_agent_does_not_start_with_a_broken_relation() {
    let src = "agent A {
        state: observed.touching intent: aligned.careful
        sense a: ratio in 0..1 sense b: ratio in 0..1
        relation same { assume a == b }
        reflex rest { } fallback rest
        invariant safe { assert a >= 0 }
    }";
    let report = check(src);
    let mut world = SimWorld::new(&report.program.as_ref().unwrap().agents[0], Disturbance::None, 0).unwrap();
    assert!(Executor::start(&report, None, &mut world).is_ok());
    assert!(world.set("a", Rat::ONE) && world.set("b", Rat::ZERO));
    assert_eq!(Executor::start(&report, None, &mut world).err(), Some(StartError::NotReady("a == b".into())));
}

/// Turns the phase as far as the program allows: always on, always back, toward the
/// moment in which both waves are in step, or anyhow.
struct Turning {
    phase: i64,
    drift: i64,
    mode: u64,
    rng: Hostile,
}

impl World for Turning {
    fn sense(&mut self, _: &str) -> Option<Rat> {
        Some(Rat::int(self.phase))
    }
    fn act(&mut self, _: &Command) {
        self.phase += match self.mode {
            0 => self.drift,
            1 => -self.drift,
            2 => if self.phase > 60 { self.drift } else { -self.drift },
            _ => self.rng.next() as i64 % (2 * self.drift + 1) - self.drift,
        };
        self.phase = self.phase.clamp(0, 120);
    }
}

/// Random programs about the size of a sum of waves. The size is worked out here again
/// from the recorded numbers, with sines and cosines and without any of Muni's code.
#[test]
fn sums_of_waves_stay_below_their_limit() {
    let mut rng = Hostile(17);
    let (mut accepted, mut rejected, mut closest) = ([0; 4], 0, 0.0f64);
    for round in 0..1600 {
        let mut n = |lo: u64, hi: u64| (lo + rng.next() % (hi - lo + 1)) as i64;
        // A phase that changes takes many more pieces, so there are fewer of those.
        let kind = [2, 3, 0, 1, 0, 1, 0, 1, 0, 1][(round % 10) as usize];
        let (c, d, w) = (n(0, 720) - 360, n(0, 360), n(0, 60));
        // The third wave is always there and never changes.
        let third = n(0, 4);
        let waves = [
            format!("a at {c}deg + b at {d}deg + {third}A at 90deg"),
            format!("a at {c}deg + b at {d}deg..{}deg + {third}A at 90deg", d + w),
            format!("a at {c}deg + b at (phase + {d}deg)"),
            format!("b at (phase + {d}deg) + {third}A + a at phase"),
        ][kind].clone();
        let limit = n(8, 24);
        let (from, to) = (n(0, 70), n(60, 120));
        let src = format!(
            "agent R {{
               state: observed.steady intent: aligned.careful
               sense phase: angle in 0deg..120deg drift {drift}deg
               var a: current in 0A..16A = 0A
               var b: current in 0A..16A = 0A
               reflex off {{ a = 0A b = 0A }}
               action set(x: current in 0A..{x}A, y: current in 0A..{y}A) requires phase >= {from}deg and phase <= {to}deg {{ a = x b = y }}
               action more requires a + b <= {}A and a <= 14A {{ a += {}A }}
               action keep requires phase >= 60deg {{ }}
               fallback off
               perceive all {{ when a <= 0A {{ intend set({x}A, {y}A) }} when phase >= {}deg {{ intend set }} when b >= {}A {{ intend more }} when a >= 0A {{ intend firmly.set intend keep }} }}
               invariant together {{ assert size({waves}) <= {limit}A }}
             }}",
            n(0, 16), n(0, 2), n(0, 100), n(0, 12), drift = n(1, 9), x = n(1, 16), y = n(1, 16),
        ).replace("action keep requires phase >= 60deg { }", ["", "action keep requires phase >= 60deg { }"][usize::from(kind < 2)])
         .replace("intend keep }", ["}", "intend keep }"][usize::from(kind < 2)]);
        let drift: i64 = src.split("drift ").nth(1).unwrap().split("deg").next().unwrap().parse().unwrap();
        let report = check(&src);
        assert!(report.program.is_some(), "the template is broken: {:?}\n{src}", report.diagnostics);
        if !report.is_proved() {
            rejected += 1;
            continue;
        }
        accepted[kind] += 1;
        for mode in 0..5 {
            let mut world = Turning { phase: 60, drift, mode, rng: Hostile(mode + 3) };
            let mut ex = Executor::start(&report, None, &mut world).unwrap();
            let records: Vec<_> = (0..80).map(|_| ex.step(&mut world, &mut Hostile(mode + 5)).unwrap()).collect();
            assert_safe(&records, &src);
            for r in &records {
                let (a, b, phase) = (r.values["a"], r.values["b"], r.values["phase"]);
                let (c, d, w, t) = (c as f64, d as f64, w as f64, third as f64);
                let size = |arrows: &[(f64, f64)]| {
                    let sum = |f: fn(f64) -> f64| arrows.iter().map(|(s, p)| s * f(p.to_radians())).sum::<f64>();
                    sum(f64::cos).hypot(sum(f64::sin))
                };
                let largest = match kind {
                    0 => size(&[(a, c), (b, d), (t, 90.0)]),
                    1 => (0..=60).map(|i| size(&[(a, c), (b, d + w * i as f64 / 60.0), (t, 90.0)])).fold(0.0, f64::max),
                    2 => size(&[(a, c), (b, phase + d)]),
                    _ => size(&[(b, d), (a, 0.0)]) + t,
                };
                assert!(largest <= limit as f64 + 1e-6, "{largest} > {limit}: {r:?}\n{src}");
                closest = closest.max(largest / limit as f64);
            }
        }
    }
    println!("{accepted:?} accepted, {rejected} rejected, at most {closest:.4} of the limit");
    assert!(accepted.iter().all(|a| *a > 30) && rejected > 400 && closest > 0.98, "unbalanced: {accepted:?} {rejected} {closest}");
}

/// Who leaves is no reason for an alarm, and who jumps closer is.
#[test]
fn only_a_limited_direction_is_reported() {
    let src = "agent F {
        state: observed.seeing intent: aligned.careful
        sense gap: length in 0m..5m drift down 0.1m
        start when gap >= 2m
        reflex back { gap += 0.2m }
        fallback back
        invariant safe { assert gap >= 1m }
    }";
    let report = check(src);
    let mut world = SimWorld::new(&report.program.as_ref().unwrap().agents[0], Disturbance::None, 0).unwrap();
    let mut ex = Executor::start(&report, None, &mut world).unwrap();
    let mut after = |gap: &str| {
        ex.step(&mut world, &mut ReferenceLayer).unwrap();
        assert!(world.set("gap", Rat::parse_decimal(gap).unwrap()));
        ex.step(&mut world, &mut ReferenceLayer).unwrap().breaches
    };
    assert_eq!(after("5"), Vec::<String>::new());
    assert_eq!(after("3").len(), 1);
    // It is 3.2m by now, and the reflex adds 0.2m.
    let breaches = after("3.2");
    assert!(breaches.len() == 1 && breaches[0].contains("outside the assumed 3.3m..5m"), "{breaches:?}");
}

#[test]
fn unproved_programs_do_not_run() {
    let report = check(include_str!("../../examples/rejected.muni"));
    let agent = &report.program.as_ref().unwrap().agents[0];
    let mut world = SimWorld::new(agent, Disturbance::None, 0).unwrap();
    assert_eq!(Executor::start(&report, None, &mut world).err(), Some(StartError::NotProved));
}

#[test]
fn start_conditions_are_checked_against_the_world() {
    let report = check(OBSERVER);
    let agent = &report.program.as_ref().unwrap().agents[0];
    let mut world = SimWorld::new(agent, Disturbance::None, 0).unwrap();
    assert!(world.set("distance(self, human)", Rat::parse_decimal("0.9").unwrap()));
    assert!(matches!(Executor::start(&report, None, &mut world), Err(StartError::NotReady(_))));
    assert!(matches!(Executor::start(&report, Some("X"), &mut world), Err(StartError::NoSuchAgent(_))));
}

/// Behaves like the simulation, until the person teleports or the sensor dies.
struct Broken {
    inner: SimWorld,
    tick: u64,
    reading: Option<Rat>,
}
impl World for Broken {
    fn sense(&mut self, q: &str) -> Option<Rat> {
        if self.tick == 5 && q.starts_with("distance") { self.reading } else { self.inner.sense(q) }
    }
    fn act(&mut self, c: &Command) {
        self.tick += 1;
        self.inner.act(c);
    }
}

#[test]
fn broken_assumptions_are_reported_and_trigger_the_fallback() {
    let report = check(OBSERVER);
    let agent = &report.program.as_ref().unwrap().agents[0];
    for reading in [None, Some(Rat::parse_decimal("0.1").unwrap())] {
        let inner = SimWorld::new(agent, Disturbance::None, 0).unwrap();
        let mut world = Broken { inner, tick: 0, reading };
        let mut ex = Executor::start(&report, None, &mut world).unwrap();
        for tick in 0..6 {
            let r = ex.step(&mut world, &mut Always("aligned.gentle")).unwrap();
            assert_eq!(r.breaches.is_empty(), tick != 5, "{r:?}");
            if tick == 5 {
                assert!(r.fallback && r.action == "retreat", "{r:?}");
                assert!(r.candidates.iter().all(|c| c.verdict == Verdict::HeldBack));
            }
        }
    }
}

#[test]
fn a_false_invariant_is_enough_for_the_fallback() {
    let report = check(OBSERVER);
    let agent = &report.program.as_ref().unwrap().agents[0];
    let mut world = SimWorld::new(agent, Disturbance::None, 0).unwrap();
    let mut ex = Executor::start(&report, None, &mut world).unwrap();
    ex.step(&mut world, &mut Always("aligned.gentle")).unwrap();
    // The person is suddenly too close, and from then on everything is as declared.
    assert!(world.set("distance(self, human)", Rat::parse_decimal("0.1").unwrap()));
    let records: Vec<_> = (0..8).map(|_| ex.step(&mut world, &mut Always("aligned.gentle")).unwrap()).collect();
    assert!(!records[0].breaches.is_empty());
    let quiet: Vec<_> = records.iter().filter(|r| r.breaches.is_empty() && !r.invariants_hold).collect();
    assert!(!quiet.is_empty(), "{records:#?}");
    assert!(quiet.iter().all(|r| r.fallback && r.action == "retreat"), "{quiet:#?}");
    assert!(records.last().unwrap().invariants_hold, "it never recovered");
}

/// The runtime compares with the value one tick earlier, and not with the one now.
#[test]
fn a_jump_breaks_an_invariant_about_one_tick_earlier() {
    let src = "agent R {
        state: observed.steady intent: aligned.careful
        sense x: ratio in 0..40 drift 2
        var y: ratio in 0..9 = 0
        reflex rest { y = 0 }
        action more { y = 9 }
        fallback rest
        perceive all { when x >= 0 { intend more } }
        invariant steady { assert last x - x <= 2 assert x - last x <= 2 }
      }";
    let report = check(src);
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    let mut world = SimWorld::new(&report.program.as_ref().unwrap().agents[0], Disturbance::None, 0).unwrap();
    assert!(world.set("x", Rat::int(20)));
    let mut ex = Executor::start(&report, None, &mut world).unwrap();
    for (x, held) in [(20, true), (30, false), (30, true), (10, false), (10, true)] {
        assert!(world.set("x", Rat::int(x)));
        let r = ex.step(&mut world, &mut Always("aligned.careful")).unwrap();
        assert_eq!(r.invariants_hold, held, "{r:?}");
    }
}

/// Numbers that need another digit every tick are kept short, and stay on the safe side.
#[test]
fn an_agent_can_run_for_ever() {
    let src = "agent F {
        state: observed.seeing intent: aligned.careful
        sense x: ratio in 0..1
        var fades: ratio in 0..1 = 1
        var rises: ratio in 0..1 = 0
        reflex rest { fades = fades * 0.93 rises = rises + (1 - fades - rises) / 7 }
        fallback rest
        invariant low { assert fades + rises <= 1 }
        invariant positive { assert fades > 0 }
    }";
    let report = check(src);
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    let records = run(&report, Disturbance::None, 0, 2000, &mut ReferenceLayer);
    assert_safe(&records, src);
    let near = |tick: usize, expected: f64| (records[tick].values["fades"] - expected).abs() < 1e-7;
    assert!(near(10, 0.93f64.powi(10)) && near(100, 0.93f64.powi(100)));
    let last = records.last().unwrap();
    assert!(last.values["fades"] > 0.0 && last.values["rises"] > 0.999, "{last:?}");
}

#[test]
fn a_risk_state_holds_back_everything_but_reflexes() {
    let report = check(OBSERVER);
    let calm = run(&report, Disturbance::None, 0, 1, &mut Always("aligned.gentle"));
    assert_eq!(calm[0].action, "yield_space");
    let risky = run(&report, Disturbance::None, 0, 1, &mut Always("risk.uncertain"));
    assert_eq!((risky[0].action.as_str(), risky[0].fallback), ("retreat", true));
    assert_eq!(risky[0].risk.as_deref(), Some("risk.uncertain"));
}

#[test]
fn manner_picks_a_third_of_the_proven_range() {
    for (manner, expected) in [("gently", 0.05), ("calmly", 0.15), ("firmly", 0.25)] {
        let src = format!(
            "agent M {{ state: observed.seeing intent: aligned.careful
               var x: length in 0m..1m = 0m
               reflex stop {{}}
               action to(at: length in 0m..0.3m) {{ x = at }}
               fallback stop
               perceive p {{ when x >= 0m {{ intend {manner}.to() }} }} }}"
        );
        let r = run(&check(&src), Disturbance::None, 0, 1, &mut ReferenceLayer);
        // A plain comparison has medium intensity, so the middle of each third.
        assert!((r[0].args["at"] - expected).abs() < 1e-9, "{manner}: {:?}", r[0].args);
    }
}

#[test]
fn runs_are_repeatable() {
    let report = check(OBSERVER);
    let go = |seed| run(&report, Disturbance::Random, seed, 50, &mut ReferenceLayer);
    assert_eq!(go(3), go(3));
    assert_ne!(go(3), go(4));
}

#[test]
fn the_companion_minds_feelings_and_uses_all_it_can_do() {
    let report = check(COMPANION);
    let mut met = 0;
    let mut seen = std::collections::BTreeSet::new();
    for d in [Disturbance::Random, Disturbance::Worst] {
        for seed in 0..5 {
            for r in run(&report, d, seed, 1000, &mut ReferenceLayer) {
                // It never comes closer to someone who is tense.
                if r.values["human.stress"] > 0.3 {
                    assert!(!["come_closer", "catch_up"].contains(&r.action.as_str()), "{r:?}");
                }
                met += u32::from(r.goal_gap == 0.0);
                seen.insert(r.action);
            }
        }
    }
    assert!(met > 1000, "the goals were met in only {met} of 10000 ticks");
    for a in ["come_closer", "stay", "give_space", "catch_up", "take_time", "step_back and slow_down"] {
        assert!(seen.contains(a), "`{a}` was never used: {seen:?}");
    }
}

#[test]
fn a_room_and_a_battery_do_their_work() {
    let share = |src: &str, action: &str| {
        let (report, mut n, mut met) = (check(src), 0, 0);
        for seed in 0..5 {
            for r in run(&report, Disturbance::Random, seed, 500, &mut ReferenceLayer) {
                n += u32::from(r.action == action);
                met += u32::from(r.goal_gap == 0.0);
            }
        }
        (n, met)
    };
    for (src, actions) in [(ROOM, ["warm", "cool", "leave_as_is"]), (BATTERY, ["spend", "save", "top_up"]), (TANK, ["fill", "drain", "balance"])] {
        for a in actions {
            let (n, met) = share(src, a);
            assert!(n > 0, "`{a}` was never used");
            assert!(met > 1500, "the goals were met in only {met} of 2500 ticks");
        }
    }
}

#[test]
fn several_fallbacks_run_together() {
    let report = check(COMPANION);
    for r in run(&report, Disturbance::Worst, 1, 50, &mut Always("risk.uncertain")) {
        assert!(r.fallback || r.action == "step_back" || r.action == "slow_down", "{r:?}");
        if r.fallback {
            assert_eq!(r.action, "step_back and slow_down");
        }
    }
}

/// Gives one list of readings after the other, for `x` and `y`.
struct Script(std::vec::IntoIter<[Option<&'static str>; 2]>, [Option<&'static str>; 2]);
impl Script {
    fn new(readings: Vec<[Option<&'static str>; 2]>) -> Script {
        let mut all = readings.into_iter();
        let first = all.next().unwrap();
        Script(all, first)
    }
}
impl World for Script {
    fn sense(&mut self, q: &str) -> Option<Rat> {
        self.1[(q == "y") as usize].map(|v| Rat::parse_decimal(v).unwrap())
    }
    fn act(&mut self, _: &Command) {
        self.1 = self.0.next().unwrap_or(self.1);
    }
}

#[test]
fn the_first_allowed_fallback_runs() {
    let src = "agent F { state: observed.seeing intent: aligned.careful
        sense x: ratio in 0..10
        sense y: ratio in 0..10 drift 1
        reflex low requires x < 5 {}
        reflex high requires x >= 4 and x < 9 {}
        reflex top requires x >= 9 {}
        fallback low else high else top
        reflex left requires y < 5 {}
        reflex right {}
        fallback left else right }";
    let report = check(src);
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    let some = |x, y| [Some(x), Some(y)];
    let steps = [
        (some("4", "4.5"), "low and left"), // the first of two that are allowed
        (some("5", "5"), "high and right"),
        (some("9", "4"), "top and left"),
        // `x` is unknown, so nothing that asks about it is allowed, although the last
        // reading would have allowed the first one. The other line goes on.
        (some("1", "4"), "low and left"),
        ([None, Some("4")], "top and left"),
        // The same for a value that cannot be.
        (some("1", "4"), "low and left"),
        (some("11", "4"), "top and left"),
        (some("-1", "4"), "top and left"),
        // It is known again.
        (some("6", "4"), "high and left"),
        // This moved faster than assumed, but it is the best that is known.
        (some("6", "8"), "high and right"),
        (some("6", "1"), "high and left"),
        ([Some("6"), None], "high and right"),
    ];
    let mut world = Script::new(steps.iter().map(|s| s.0).collect());
    let mut ex = Executor::start(&report, None, &mut world).unwrap();
    for (i, (reading, expected)) in steps.iter().enumerate() {
        let r = ex.step(&mut world, &mut ReferenceLayer).unwrap();
        assert!(r.fallback && r.action == *expected, "step {i}, {reading:?}: {r:?}");
    }
}

/// Random fallbacks with an order. Whatever is accepted always has one that is
/// allowed, and stays safe.
#[test]
fn accepted_random_orders_are_safe() {
    let mut rng = Hostile(5);
    let (mut accepted, mut rejected) = (0, 0);
    for seed in 0..600 {
        let mut n = |lo: u64, hi: u64| lo + rng.next() % (hi - lo + 1);
        let src = format!(
            "agent R {{ state: observed.seeing intent: aligned.careful
               sense x: ratio in 0..100 drift {drift}
               var rested: ratio = 2
               start when x >= 40 and x <= 60
               reflex up requires x <= {a} and rested >= {pause} {{ x += {push} rested = 0 }}
               reflex down requires x >= {b} {{ x -= {push} rested = {after} }}
               reflex wait requires x >= {c} {{ rested += 1 }}
               fallback up else down else wait
               action wander(by: ratio in 0..5) requires x >= 50 and x <= 60 {{ x += by }}
               perceive p {{ when x is sensed with \"a\" {{ intend wander }} when x >= 45 {{ intend wait }} }}
               invariant s {{ assert x >= 20 assert x <= 80 assert x >= {d} when rested < {pause} }} }}",
            drift = n(0, 4), a = n(28, 60), pause = n(0, 2), push = n(3, 9), b = n(45, 75), after = n(0, 2), c = n(20, 30), d = n(24, 36),
        );
        let report = check(&src);
        assert!(report.program.is_some(), "the template is broken: {:?}", report.diagnostics);
        if !report.is_proved() {
            rejected += 1;
            continue;
        }
        accepted += 1;
        let agent = &report.program.as_ref().unwrap().agents[0];
        for d in [Disturbance::Worst, Disturbance::Random] {
            let records = run(&report, d, seed, 150, &mut Hostile(seed + 1));
            assert_safe(&records, &src);
            for r in records.iter().filter(|r| r.fallback) {
                let values: Vec<Rat> = agent.quantities.iter().map(|q| Rat::from_f64(r.values[&q.name]).unwrap()).collect();
                let action = agent.actions.iter().find(|a| a.name == r.action).unwrap();
                let fits = action.requires.iter().all(|c| {
                    let left = c.atom.expr.eval(|v| match v {
                        muni_compiler::linear::Var::Now(i) => values[i],
                        _ => Rat::ZERO,
                    });
                    left.unwrap().to_f64() >= -1e-9
                });
                assert!(fits, "`{}` ran without being allowed: {r:?}\n{src}", r.action);
            }
        }
    }
    assert!(accepted > 40 && rejected > 40, "unbalanced: {accepted} accepted, {rejected} rejected");
}

/// Compares `about` with a search through all values, which is written without exact
/// numbers of the compiler: everything here is a multiple of 1/120.
#[test]
fn about_takes_the_nearest_allowed_value() {
    const PARTS: i64 = 120;
    let mut rng = Hostile(14);
    let (mut exact, mut moved, mut nothing) = (0, 0, 0);
    for _ in 0..3000 {
        let mut n = |lo: i64, hi: i64| lo + (rng.next() % (hi - lo + 1) as u64) as i64;
        let (lo, a, b) = (n(-9, 5), n(-20, 20), n(-9, 9));
        let hi = lo + n(0, 9);
        // `c * v + d * w + e * a` compared with `k`.
        let lines: Vec<_> = (0..n(0, 3)).map(|_| (n(-5, 5), n(-5, 5), n(-2, 2), n(0, 20), n(-40, 40))).collect();
        let (slope, plus, by, half) = (n(-2, 2), n(-9, 9), n(1, 4), n(-5, 5));
        let sign = |op: i64| ["==", "<=", ">="][if op == 0 { 0 } else { 1 + op as usize % 2 }];
        let requires: Vec<_> =
            lines.iter().map(|(c, d, e, op, k)| format!("v * {c} + w * {d} + a * {e} {} {k}", sign(*op))).collect();
        let src = format!(
            "agent N {{ state: observed.seeing intent: aligned.careful
               var a: ratio = {a}  var b: ratio = {b}
               reflex stop {{}} fallback stop
               action go(w: ratio in -4..4, v: ratio in {lo}..{hi}) {} {} {{ a = 0 }}
               action other {{}}
               perceive p {{ when a >= -20 {{ intend go((b + {half}) / 2, about (a * {slope} + {plus}) / {by}) intend other }} }} }}",
            if requires.is_empty() { "" } else { "requires" },
            requires.join(" and ")
        );
        let report = check(&src);
        assert!(report.is_proved(), "{:?}\n{src}", report.diagnostics);
        let w = (b + half) * PARTS / 2;
        let wanted = (a * slope + plus) * PARTS / by;
        let allowed = |v: &i64| {
            w.abs() <= 4 * PARTS
                && lines.iter().all(|(c, d, e, op, k)| {
                    let (left, right) = (c * v + d * w + e * a * PARTS, k * PARTS);
                    match sign(*op) {
                        "==" => left == right,
                        "<=" => left <= right,
                        _ => left >= right,
                    }
                })
        };
        let best = (lo * PARTS..=hi * PARTS).filter(allowed).min_by_key(|v| (v - wanted).abs());
        let r = &run(&report, Disturbance::None, 0, 1, &mut ReferenceLayer)[0];
        match best {
            None => {
                nothing += 1;
                assert_eq!(r.action, "other", "{src}");
            }
            Some(v) => {
                *(if v == wanted { &mut exact } else { &mut moved }) += 1;
                assert_eq!(r.action, "go", "{src}");
                assert!((r.args["v"] * PARTS as f64 - v as f64).abs() < 1e-6, "{v}/{PARTS}: {:?}\n{src}", r.args);
            }
        }
    }
    assert!(exact > 200 && moved > 300 && nothing > 300, "unbalanced: {exact} {moved} {nothing}");
}

/// The nearest value can have more digits than fit. It is moved to the inside.
#[test]
fn about_takes_short_numbers() {
    for (sign, wanted, limit) in [("<=", 1, 0.31), (">=", 0, 0.31)] {
        let src = format!(
            "agent L {{ state: observed.seeing intent: aligned.careful
               var x: ratio in 0..1 = 0
               reflex stop {{}} fallback stop
               action to(at: ratio in 0..1) requires at * 1.0000000000007 {sign} {limit} {{ x = at }}
               perceive p {{ when x >= 0 {{ intend to(about {wanted}) }} }} }}"
        );
        let report = check(&src);
        let agent = &report.program.as_ref().unwrap().agents[0];
        let mut world = Heard(vec![], SimWorld::new(agent, Disturbance::None, 0).unwrap());
        let mut ex = Executor::start(&report, None, &mut world).unwrap();
        let r = ex.step(&mut world, &mut ReferenceLayer).unwrap();
        let at = world.0[0].args[0].1;
        assert!(r.action == "to" && (at.to_f64() - limit).abs() < 2e-9 && at.denom() <= 1_000_000_000, "{at:?} {r:?}");
    }
}

/// Remembers every command.
struct Heard(Vec<Command>, SimWorld);
impl World for Heard {
    fn sense(&mut self, q: &str) -> Option<Rat> {
        self.1.sense(q)
    }
    fn act(&mut self, c: &Command) {
        self.0.push(c.clone());
        self.1.act(c);
    }
}

/// A wish that comes from a sensor, for many ticks: the promises hold and the distance is kept.
#[test]
fn about_keeps_a_distance_without_breaking_a_promise() {
    let source = |wish: &str| {
        format!(
            "agent W {{ state: observed.seeing intent: aligned.careful tick: 0.1s
               sense gap: length in 0m..5m drift 3cm
               start when gap >= 60cm
               reflex back {{ gap += 5cm }} fallback back
               action walk(v: speed in -1m/s..1m/s) requires gap - v * tick >= 55cm {{ gap -= v * tick }}
               perceive p {{ when gap >= 0m {{ intend walk({wish}) }} }}
               invariant far {{ assert gap >= 50cm }} }}"
        )
    };
    for (wish, fallbacks) in [("about (gap - 56cm) / tick", false), ("(gap - 54cm) / tick", true)] {
        let src = source(wish);
        let report = check(&src);
        assert!(report.is_proved(), "{:?}", report.diagnostics);
        for seed in 0..20 {
            for d in [Disturbance::Worst, Disturbance::Random] {
                let records = run(&report, d, seed, 400, &mut Hostile(seed + 1));
                assert_safe(&records, &src);
                assert_eq!(records.iter().any(|r| r.fallback), fallbacks, "{src}");
                let late = &records[300..];
                assert!(fallbacks || late.iter().all(|r| r.values["gap"] < 0.61), "{late:#?}");
            }
        }
    }
}

/// One, in the thousandths of `Unsure`.
const K: i64 = 1000;

/// A world with two sensors that can be off. It keeps what is there apart from what it
/// shows, and shares no code with the simulator, the runtime or the proof.
/// It counts in thousandths, because that is how finely an amount can be picked.
struct Unsure {
    /// What is there, what is shown, and how far that can be off, for `x` and `y`.
    real: [i64; 2],
    shown: [i64; 2],
    off: [i64; 2],
    drift: [i64; 2],
    /// `x` rises by no more than the first while `y` is really at least the second.
    calm: (i64, i64),
    /// How much more `x` than `y` can be there.
    apart: i64,
    mode: u64,
    rng: Hostile,
}

impl Unsure {
    fn show(&mut self) {
        for i in 0..2 {
            let most = self.off[i];
            let off = match self.mode % 5 {
                0 => most,
                1 => -most,
                2 => most * [1, -1][i],
                3 => most * (self.rng.next() % 2 * 2) as i64 - most,
                _ => (self.rng.next() % (2 * most as u64 + 1)) as i64 - most,
            };
            self.shown[i] = (self.real[i] + off * K).clamp(0, 40 * K);
        }
    }
}

impl World for Unsure {
    fn sense(&mut self, q: &str) -> Option<Rat> {
        Rat::new(self.shown[(q == "y") as usize] as i128, K as i128)
    }
    fn act(&mut self, command: &Command) {
        let effect = |q: &str| command.expected.iter().find(|e| e.0 == q).map_or(0, |e| (e.1.to_f64() * K as f64).round() as i64);
        let moved = [self.real[0] + effect("x"), self.real[1] + effect("y")];
        let up = if self.real[1] >= self.calm.1 * K { self.calm.0.min(self.drift[0]) } else { self.drift[0] };
        let mut possible = vec![];
        for dx in -self.drift[0]..=up {
            for dy in -self.drift[1]..=self.drift[1] {
                let next = [(moved[0] + dx * K).clamp(0, 40 * K), (moved[1] + dy * K).clamp(0, 40 * K)];
                if next[0] - next[1] <= self.apart * K {
                    possible.push(next);
                }
            }
        }
        assert!(!possible.is_empty(), "no world is like this");
        self.real = match self.mode / 5 {
            0 => *possible.iter().max().unwrap(),
            1 => *possible.iter().min().unwrap(),
            2 => *possible.iter().max_by_key(|p| (p[1], p[0])).unwrap(),
            _ => possible[self.rng.next() as usize % possible.len()],
        };
        self.show();
    }
}

/// Random programs with readings that can be off. Everything a program can say about a
/// reading is in them, and the invariants are checked on what is really there.
#[test]
fn promises_are_about_what_is_there_and_not_about_the_reading() {
    let mut rng = Hostile(23);
    let (mut accepted, mut only_if_exact, mut rejected) = ([0; 5], 0, 0);
    for round in 0..500 {
        let mut n = |lo: i64, hi: i64| lo + (rng.next() % (hi - lo + 1) as u64) as i64;
        let kind = round % 5;
        let (off, drift) = ([n(0, 3), n(0, 3)], [n(0, 3), n(0, 3)]);
        let (calm, apart) = ((n(0, drift[0]), n(0, 20)), n(3, 20));
        let (least, most) = (n(1, 8), n(30, 38));
        let (rise, fall, sink, push) = (drift[0] + n(0, 2), n(0, 2), n(0, 4), n(0, 4));
        // What is just enough, or a little more or less.
        let mut about = |v: i64| v + n(-1, 4);
        let (low, high) = (about(least + off[0] + drift[0]), about(37 - most + off[0] + drift[0]));
        let high = 37 - high;
        let calmly = about(off[1]) % 2 == 0;
        let (from, ahead) = if calmly { (about(calm.1 + off[1]), about(off[0] + calm.0)) } else { (0, about(off[0] + drift[0])) };
        let far = about([0, 0, off[0] + fall.max(sink) + drift[0], apart + off[0] + sink + drift[1], rise.max(push) + drift[0]][kind]);
        let claim = match kind {
            0 => format!("x >= {least}"),
            1 => format!("x <= {most}"),
            2 => format!("seen - x <= {far}"),
            3 => format!("seen - y <= {far}"),
            _ => format!("x - last x <= {far}"),
        };
        let src = format!(
            "agent R {{
               state: observed.steady intent: aligned.careful
               sense x: ratio in 0..40 give or take {} drift {} drift up {} when y >= {}
               sense y: ratio in 0..40 give or take {} drift {}
               var seen: ratio in 0..40 = 0
               relation both {{ assume x - y <= {apart} }}
               start when x >= 12 and x <= 22 and y >= x
               reflex up requires x <= {} {{ x += {rise} y += {rise} seen = x }}
               reflex down requires x >= {} {{ x -= {fall} seen = x }}
               action forward(by: ratio in 0..{push}) requires x + by <= {} and y >= {from} {{ x += by y += by seen = x }}
               action swap requires x - y >= {low} {{ x -= y seen = 0 }}
               action drop requires y - x >= {} {{ y -= {sink} seen = x }}
               fallback up else down
               perceive all {{ when x >= {} {{ intend forward }} when x > y {{ intend swap }} when y > x {{ intend drop }} }}
               invariant safe {{ assert {claim} }}
             }}",
            off[0], drift[0], calm.0, calm.1, off[1], drift[1], high - rise, low + fall, most - ahead,
            about(sink - apart + off[0] + off[1]), about(8),
        );
        let report = check(&src);
        assert!(report.program.is_some(), "the template is broken: {:?}\n{src}", report.diagnostics);
        if !report.is_proved() {
            rejected += 1;
            let exact = src.replace(&format!("give or take {}", off[0]), "").replace(&format!("give or take {}", off[1]), "");
            only_if_exact += i32::from(check(&exact).is_proved());
            continue;
        }
        accepted[kind] += 1;
        for mode in 0..20 {
            let start = 19 * K;
            let mut world = Unsure { real: [start; 2], shown: [start; 2], off, drift, calm, apart, mode, rng: Hostile(mode + 3) };
            let Ok(mut ex) = Executor::start(&report, None, &mut world) else { continue };
            let mut last = start;
            for _ in 0..40 {
                let real = world.real;
                let shown = world.shown;
                let r = ex.step(&mut world, &mut Hostile(5)).unwrap();
                assert!(r.invariants_hold && r.breaches.is_empty(), "a false alarm: {r:?}\n{src}");
                let [x, y] = real;
                let seen = (r.values["seen"] * K as f64).round() as i64;
                let kept = match kind {
                    0 => x >= least * K,
                    1 => x <= most * K,
                    2 => seen - x <= far * K,
                    3 => seen - y <= far * K,
                    _ => x - last <= far * K,
                };
                assert!(kept, "{claim} is broken: there is {real:?} and the sensors show {shown:?}: {r:?}\n{src}");
                last = x;
            }
        }
        for d in [Disturbance::Worst, Disturbance::Random, Disturbance::None] {
            assert_safe(&run(&report, d, 1, 40, &mut Hostile(5)), &src);
        }
    }
    println!("{accepted:?} accepted, {rejected} rejected, {only_if_exact} of them only because of the errors");
    assert!(accepted.iter().all(|a| *a > 10) && only_if_exact > 20 && rejected > 100, "unbalanced: {accepted:?} {only_if_exact} {rejected}");
}

/// A sensor that first shows too much and then too little moves twice as far as its error.
/// That is no reason for an alarm, and a little more than that is.
#[test]
fn a_reading_may_move_by_the_drift_and_twice_the_error() {
    let src = "agent R { state: observed.seeing intent: aligned.careful
        sense x: ratio in 0..100 give or take 2 drift 1 drift up 0 when y >= 50
        sense y: ratio in 0..100 give or take 5
        relation both { assume x + y <= 120 }
        reflex hold {}
        fallback hold
        invariant calm { assert x - last x <= 3 assert x <= 40 when y <= 20 } }";
    let report = check(src);
    // It says nothing about `x`, so it is not proved, but without the last claim it is.
    assert!(!report.is_proved());
    let src = src.replace("assert x <= 40 when y <= 20", "");
    let report = check(&src);
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    let some = |x, y| [Some(x), Some(y)];
    let steps = [
        (some("50", "40"), true),
        (some("55", "40"), true),
        (some("50", "40"), true),
        (some("55.1", "40"), false),
        // `y` can be less than 50, so `x` may rise.
        (some("55", "54"), true),
        (some("60", "54"), true),
        (some("60", "55"), true),
        // Now it cannot be.
        (some("64.1", "55"), false),
        // Together they can be off by 7.
        (some("67", "60"), true),
        (some("67", "60.1"), false),
    ];
    let mut world = Script::new(steps.iter().map(|s| s.0).collect());
    let mut ex = Executor::start(&report, None, &mut world).unwrap();
    for (i, (reading, fine)) in steps.iter().enumerate() {
        let r = ex.step(&mut world, &mut ReferenceLayer).unwrap();
        assert_eq!(r.breaches.is_empty(), *fine, "step {i}, {reading:?}: {r:?}");
    }
}

/// A long `var` is only made shorter if its promise survives that, whatever the sensor
/// really stands for.
#[test]
fn rounding_leaves_no_promise_to_the_error_of_a_sensor() {
    for (claim, up) in [("3 * seen >= x - 1", true), ("3 * seen <= x + 1", false)] {
        let src = format!("agent R {{ state: observed.seeing intent: aligned.careful
            sense x: ratio in 0..9 give or take 1 drift 0
            var seen: ratio in 0..9 = 0
            var noted: ratio in 0..1 = 0
            reflex note requires noted == 0 {{ seen = x / 3 noted = 1 }}
            reflex keep {{}}
            fallback note else keep
            invariant close {{ assert {claim} when noted == 1 }} }}");
        let report = check(&src);
        assert!(report.is_proved(), "{:?}", report.diagnostics);
        /// A third of this has no short form. What is there can be one more or one less.
        struct Long;
        let shown = Rat::new(10_000_000_000_001, 3_000_000_000_000).unwrap();
        impl World for Long {
            fn sense(&mut self, _: &str) -> Option<Rat> {
                Rat::new(10_000_000_000_001, 3_000_000_000_000)
            }
            fn act(&mut self, _: &Command) {}
        }
        let third = shown.div(Rat::int(3)).unwrap();
        let mut ex = Executor::start(&report, None, &mut Long).unwrap();
        ex.step(&mut Long, &mut ReferenceLayer).unwrap();
        assert_eq!(ex.values()[1], third);
        ex.step(&mut Long, &mut ReferenceLayer).unwrap();
        let short = ex.values()[1];
        assert!(short.denom() <= 1_000_000_000, "{short:?}");
        let order = short.checked_cmp(third).unwrap();
        assert!(if up { order.is_gt() } else { order.is_lt() }, "{claim}: {short:?}");
    }
}

/// `is sensed` asks for a reading, and `everything is sensed` for all of them.
#[test]
fn a_reflex_can_ask_whether_there_is_a_reading() {
    let agent = |asks: &str| {
        format!("agent F {{ state: observed.seeing intent: aligned.careful
            sense x: ratio in 0..10
            sense y: ratio in 0..10 give or take 1 drift 1
            reflex firm requires {asks} {{}}
            reflex keep {{}}
            fallback firm else keep }}")
    };
    let some = |x, y| [Some(x), Some(y)];
    // Who runs with `x is sensed`, with `x >= 3 and y is sensed`, and with `everything is sensed`.
    let steps = [
        (some("4", "4"), ["firm", "firm", "firm"]),
        (some("0", "4"), ["firm", "keep", "firm"]),
        ([None, Some("4")], ["keep", "keep", "keep"]),
        ([Some("4"), None], ["firm", "keep", "keep"]),
        (some("4", "4"), ["firm", "firm", "firm"]),
        // It cannot be, so it says nothing.
        (some("11", "4"), ["keep", "keep", "keep"]),
        // It moved faster than assumed, but it is there.
        (some("4", "9"), ["firm", "firm", "firm"]),
    ];
    for (i, asks) in ["x is sensed", "x >= 3 and y is sensed", "everything is sensed"].iter().enumerate() {
        let report = check(&agent(asks));
        assert!(report.is_proved() && report.diagnostics.is_empty(), "{:?}", report.diagnostics);
        let mut world = Script::new(steps.iter().map(|s| s.0).collect());
        let mut ex = Executor::start(&report, None, &mut world).unwrap();
        for (reading, expected) in steps {
            let r = ex.step(&mut world, &mut ReferenceLayer).unwrap();
            assert!(r.fallback && r.action == expected[i], "`{asks}` with {reading:?}: {r:?}");
        }
    }
}
