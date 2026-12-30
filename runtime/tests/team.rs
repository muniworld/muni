//! Teams keep their promises, whatever the intuition layer says.

use muni_compiler::{check, IntentState, Rat, Report};
use muni_interfaces::{Command, CueQuery, IntuitionLayer, Reading, TeamRecord, World};
use muni_runtime::{Disturbance, ReferenceLayer, SimWorld, TeamExecutor};

const GARAGE: &str = include_str!("../../examples/garage.muni");

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % n
    }
}

/// Answers at random, and remembers whose signals it was asked about.
struct Wild(Rng, Vec<String>);
impl IntuitionLayer for Wild {
    fn name(&self) -> String {
        "wild".into()
    }
    fn read(&mut self, q: &CueQuery) -> Option<Reading> {
        self.1.push(q.signal.clone());
        let mut roll = || self.0.below(1001) as f64 / 1000.0;
        Some(Reading { degree: roll(), intensity: roll(), state: IntentState::parse("aligned.careful").unwrap() })
    }
}

fn run(report: &Report, d: Disturbance, seed: u64, ticks: usize, layer: &mut dyn IntuitionLayer) -> Vec<TeamRecord> {
    let team = &report.proved_program().unwrap().teams[0];
    let mut world = SimWorld::new(&team.joint, d, seed).unwrap();
    let mut ex = TeamExecutor::start(report, None, &mut world).unwrap();
    (0..ticks).map(|_| ex.step(&mut world, layer).unwrap()).collect()
}

#[track_caller]
fn assert_safe(records: &[TeamRecord], source: &str) {
    for r in records {
        let members = r.members.values().all(|m| m.invariants_hold && m.breaches.is_empty());
        assert!(r.invariants_hold && members, "{r:#?}\n{source}");
    }
}

#[test]
fn two_chargers_share_a_fuse() {
    let report = check(GARAGE);
    let mut wild = Wild(Rng(5), vec![]);
    for seed in 0..10 {
        assert_safe(&run(&report, Disturbance::Random, seed, 300, &mut wild), GARAGE);
    }
    assert!(wild.1.iter().any(|s| s == "left.driver.hurry") && wild.1.iter().any(|s| s == "right.driver.hurry"));

    let records = run(&report, Disturbance::Random, 1, 500, &mut ReferenceLayer);
    assert_safe(&records, GARAGE);
    let charged = records.iter().filter(|r| r.members.values().all(|m| m.goal_gap == 0.0)).count();
    assert!(charged > 400, "both cars charged in only {charged} of 500 ticks");
    // Each of them sees at once what the other one did.
    for r in &records {
        assert_eq!(r.members["left"].values["neighbor.draw"], r.members["right"].values["draw"]);
        assert!(r.members["left"].values["draw"] + r.members["right"].values["draw"] <= 24.0);
    }
    assert!(records.iter().any(|r| r.members["left"].values["draw"] + r.members["right"].values["draw"] > 20.0));
}

/// Random corridors, in which carts and the floor move by random amounts.
#[test]
fn accepted_random_teams_are_safe() {
    let mut rng = Rng(11);
    let (mut accepted, mut rejected) = (0, 0);
    for case in 0..300 {
        let mut n = |lo: u64, hi: u64| lo + rng.below(hi - lo + 1);
        let (step, back, floor, assumed, margin) = (n(1, 4), n(0, 4), n(0, 2), n(2, 8), n(12, 24));
        let agent = |name: &str| {
            format!(
                r#"agent {name} {{
  state: observed.seeing intent: aligned.careful
  sense gap: length in 0m..5m drift {assumed}dm
  sense mood: ratio in 0..1
  start when gap >= 2m
  reflex back {{ gap += {back}dm }}
  action near(by: length in 0m..{step}dm) requires gap >= {margin}dm {{ gap -= by }}
  action wait {{}}
  fallback back
  perceive all {{
    when mood is sensed with "a" {{ intend near }}
    when mood is sensed with "b" {{ intend wait }}
  }}
}}
"#
            )
        };
        let source = format!(
            "{}{}team T {{ agent a: A agent b: B agent c: A link a.gap = b.gap = c.gap drift {floor}dm invariant apart {{ assert a.gap >= 1m }} }}",
            agent("A"),
            agent("B")
        )
        .replace("dm", " * 0.1m");
        let report = check(&source);
        assert!(report.program.is_some(), "{:?}\n{source}", report.diagnostics);
        if !report.is_proved() {
            rejected += 1;
            continue;
        }
        accepted += 1;
        for d in [Disturbance::Worst, Disturbance::Random] {
            assert_safe(&run(&report, d, case, 60, &mut Wild(Rng(case + 1), vec![])), &source);
        }
    }
    assert!(accepted > 20 && rejected > 20, "unbalanced: {accepted} {rejected}");
}

/// What one member scales the other one sees, and both keep the same number.
#[test]
fn a_team_can_run_for_ever() {
    let source = r#"
agent Lamp {
  state: observed.seeing intent: aligned.careful
  var level: ratio in 0..1 = 1
  reflex dim { level = level * 0.93 }
  fallback dim
}
agent Watcher {
  state: observed.seeing intent: aligned.careful
  sense light: ratio in 0..1 drift 0.07
  reflex watch {}
  fallback watch
}
team Room {
  agent lamp: Lamp
  agent watcher: Watcher
  link lamp.level = watcher.light
  invariant lit { assert lamp.level > 0 }
}
"#;
    let report = check(source);
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    let records = run(&report, Disturbance::None, 0, 1000, &mut ReferenceLayer);
    assert_safe(&records, source);
}

/// A world in which a sensor of the left charger breaks: from then on this is its reading.
struct Broken(SimWorld, u32, Option<Rat>);
impl World for Broken {
    fn sense(&mut self, q: &str) -> Option<Rat> {
        if self.1 >= 5 && q == "left.driver.hurry" { self.2 } else { self.0.sense(q) }
    }
    fn act(&mut self, c: &Command) {
        self.1 += 1;
        self.0.act(c);
    }
}

#[test]
fn a_broken_assumption_of_one_holds_back_all() {
    let report = check(GARAGE);
    let team = &report.proved_program().unwrap().teams[0];
    // Either there is no reading, or it is outside its range.
    for reading in [None, Some(Rat::int(2))] {
        let mut world = Broken(SimWorld::new(&team.joint, Disturbance::None, 1).unwrap(), 0, reading);
        let mut ex = TeamExecutor::start(&report, None, &mut world).unwrap();
        for tick in 0..8 {
            let r = ex.step(&mut world, &mut ReferenceLayer).unwrap();
            assert_eq!(r.members.values().all(|m| m.fallback), tick >= 5, "{r:#?}");
        }
    }
}

/// What the chargers drew one tick earlier is known to the team, and checked on every tick.
#[test]
fn a_team_looks_back_while_it_runs() {
    let claim = "left.draw + right.draw - last left.draw - last right.draw <= 4A";
    let source = GARAGE.replacen("assert left.draw + right.draw <= 24A", &format!("assert left.draw + right.draw <= 24A assert {claim}"), 1);
    assert!(source.contains(claim));
    let report = check(&source);
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    let mut most: f64 = 0.0;
    for seed in 0..20 {
        let records = run(&report, Disturbance::Random, seed, 100, &mut Wild(Rng(seed + 1), vec![]));
        assert_safe(&records, &source);
        let sums: Vec<f64> = records.iter().map(|r| r.members["left"].values["draw"] + r.members["right"].values["draw"]).collect();
        most = sums.windows(2).map(|w| w[1] - w[0]).fold(most, f64::max);
    }
    // They do come close to it, so an old value that is too old would be noticed.
    assert!(most > 2.0 && most <= 4.0 + 1e-6, "{most}");
}

/// Two members share two gauges for one gap. Each asks one of them, and the team
/// promises something about the other.
fn corridor(step: u64, back: u64, floor: u64, apart: u64, margin: u64, both: bool) -> String {
    let far = |sign: &str, by: &str| if both { format!("far {sign}= {by}") } else { String::new() };
    format!(
        r#"agent A {{
  state: observed.seeing intent: aligned.careful
  sense near: length in 0m..5m drift 9dm
  sense far: length in 0m..5m drift 9dm drift down {step}dm when mood <= 0.5
  sense mood: ratio in 0..1
  relation gauges {{ assume near - far <= {apart}dm assume far - near <= {apart}dm }}
  start when near >= 3m
  reflex back {{ near += {back}dm {} }}
  action closer(by: length in 0m..{step}dm) requires near >= {margin}dm {{ near -= by {} }}
  fallback back
  perceive all {{ when mood is sensed with "a" {{ intend closer }} }}
}}
team T {{
  agent a: A agent b: A
  link a.near = b.near drift {floor}dm
  link a.far = b.far drift {floor}dm
  link a.mood = b.mood drift 1
  invariant apart {{ assert a.far >= 1m }}
}}"#,
        far("+", &format!("{back}dm")),
        far("-", "by"),
    )
    .replace("dm", " * 0.1m")
}

#[test]
fn relations_hold_in_teams() {
    let mut rng = Rng(17);
    let (mut accepted, mut rejected) = (0, 0);
    for case in 0..150 {
        let mut n = |lo: u64, hi: u64| lo + rng.below(hi - lo + 1);
        let source = corridor(n(1, 4), n(0, 4), n(0, 2), n(0, 3), n(12, 28), true);
        let report = check(&source);
        assert!(report.program.is_some(), "{:?}\n{source}", report.diagnostics);
        if !report.is_proved() {
            rejected += 1;
            continue;
        }
        accepted += 1;
        for d in [Disturbance::Worst, Disturbance::Random] {
            assert_safe(&run(&report, d, case, 60, &mut Wild(Rng(case + 1), vec![])), &source);
        }
    }
    assert!(accepted > 20 && rejected > 20, "unbalanced: {accepted} {rejected}");
    // What a member assumes in one situation must be true of the other one in it.
    let source = corridor(2, 2, 0, 1, 28, true);
    assert!(check(&source).is_proved(), "{:?}", check(&source).diagnostics);
    let text = |s: &str| format!("{:?}", check(s).diagnostics);
    let faster = source.replace("drift down 2 * 0.1m when", "drift down 1 * 0.1m when");
    assert!(text(&faster).contains("a.far falls by at most 0.1m"), "{}", text(&faster));
}

/// Each member keeps the relation possible alone. Together they do not.
#[test]
fn a_team_cannot_make_a_relation_impossible() {
    let agent = |name: &str, relation: &str, moves: &str| {
        format!(
            "agent {name} {{ state: observed.seeing intent: aligned.careful
               sense x: ratio in 0..100 drift 9 sense y: ratio in 0..100 drift 9
               {relation} start when x <= 1 and y <= 1
               reflex go {{ {moves} }} fallback go
               invariant any {{ assert x >= 0 }} }}"
        )
    };
    let team = "team T { agent a: A agent b: B link a.x = b.x drift 0 link a.y = b.y drift 0 invariant small { assert a.x <= 100 } }";
    let source = |other: &str| format!("{}{}{team}", agent("A", "relation r { assume x <= y + 5 }", "x += 1 y += 1"), agent("B", "", other));
    assert!(check(&source("x += 1 y += 1")).is_proved(), "{:?}", check(&source("x += 1 y += 1")).diagnostics);
    let report = check(&source("x += 1"));
    let text = format!("{:?}", report.diagnostics);
    assert!(!report.is_proved() && text.contains("from `relation a.r` holds after `a.go + b.go`"), "{text}");
}

/// What a relation says about `x` depends on everyone who moves `y`.
#[test]
fn a_relation_counts_the_moves_of_all_members() {
    let source = |limit: u32| {
        format!(
            "agent A {{ state: observed.seeing intent: aligned.careful
               sense x: ratio in 0..100 sense y: ratio in 0..100 drift 9
               relation r {{ assume x <= y + 5 }} start when x <= 1 and y <= 1
               reflex wait {{ }} fallback wait
               invariant any {{ assert x >= 0 }} }}
             agent B {{ state: observed.seeing intent: aligned.careful
               sense y: ratio in 0..100 drift 9
               reflex go {{ y += 1 }} fallback go
               invariant any {{ assert y >= 0 }} }}
             team T {{ agent a: A agent b: B link a.y = b.y drift 0 invariant near {{ assert a.x <= last a.y + {limit} }} }}"
        )
    };
    let report = check(&source(5));
    assert!(!report.is_proved() && format!("{:?}", report.diagnostics).contains("holds after `b.go`"), "{:?}", report.diagnostics);
    let report = check(&source(6));
    assert!(report.is_proved(), "{:?}", report.diagnostics);
    for seed in 0..5 {
        assert_safe(&run(&report, Disturbance::Random, seed, 100, &mut ReferenceLayer), &source(6));
    }
}
