//! What is written down is what happened, and it changes nothing.

use muni_compiler::{check, Rat};
use muni_interfaces::{Command, Did, Experience, Origin, TickRecord, World};
use muni_runtime::{Disturbance, Executor, Experiences, ReferenceLayer, SimWorld, TeamExecutor};
use std::collections::BTreeMap;

const FOLLOWER: &str = include_str!("../../examples/follower.muni");
const GARAGE: &str = include_str!("../../examples/garage.muni");

fn walk(seed: u64, ticks: u64) -> Vec<TickRecord> {
    let report = check(FOLLOWER);
    let agent = &report.proved_program().unwrap().agents[0];
    let mut world = SimWorld::new(agent, Disturbance::Random, seed).unwrap();
    let mut ex = Executor::start(&report, None, &mut world).unwrap();
    (0..ticks).map(|_| ex.step(&mut world, &mut ReferenceLayer).unwrap()).collect()
}

fn pile(steps: u32) -> Experiences {
    Experiences::with_steps(check(FOLLOWER).proved_program().unwrap(), "Follower", Origin::Simulator, steps).unwrap()
}

fn text(e: &Experiences) -> String {
    let mut out = vec![];
    e.write(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// Everything is counted once. This counts again in another way, with the numbers of a
/// step instead of rounded values.
#[test]
fn the_same_moments_are_counted_together() {
    const PACES: f64 = 2.2;
    // With these, no value lies exactly between two steps.
    for steps in [1, 7, 23] {
        let mut all = pile(steps);
        let mut expected: BTreeMap<Vec<i64>, u64> = BTreeMap::new();
        let mut moments = 0;
        for seed in 0..3 {
            all.new_run();
            let records = walk(seed, 400);
            records.iter().for_each(|r| all.see(r));
            moments += records.len() as u64 - 1;
            for pair in records.windows(2) {
                let step = |v: f64, lo: f64, width: f64| ((v - lo) / width * f64::from(steps)).round() as i64;
                let at = |r: &TickRecord| [step(r.values["distance(self, human)"], 0.0, 5.0), step(r.values["human.hand"], 0.0, 1.0)];
                let mut key = [at(&pair[0]), at(&pair[1])].concat();
                key.push(pair[0].args.get("pace").map_or(i64::MAX, |p| step(*p, -1.0, PACES)));
                key.push((pair[1].goal_gap * 20.0).ceil() as i64);
                key.push(pair[0].candidates.iter().fold(pair[0].candidates.len() as i64, |n, c| n * 7 + c.verdict as i64));
                *expected.entry(key).or_default() += 1;
            }
        }
        let mut counts: Vec<u64> = all.all().map(|e| e.times).collect();
        let mut wanted: Vec<u64> = expected.into_values().collect();
        counts.sort_unstable();
        wanted.sort_unstable();
        assert_eq!(counts.iter().sum::<u64>(), moments);
        assert_eq!(counts, wanted, "{steps} steps");
    }
}

/// The same act in the same situation can end well or badly, and both are kept.
#[test]
fn different_results_stay_apart() {
    let mut all = pile(5);
    for seed in 0..5 {
        all.new_run();
        walk(seed, 400).iter().for_each(|r| all.see(r));
    }
    let mut results: BTreeMap<String, [u64; 2]> = BTreeMap::new();
    for e in all.all() {
        let Did::One(act) = &e.did else { panic!("{e:?}") };
        results.entry(format!("{:?} {act:?}", e.situation)).or_default()[usize::from(e.result.goal_gap == 0.0)] += e.times;
    }
    assert!(results.values().any(|r| r[0] > 5 && r[1] > 5), "{results:?}");
}

/// The simulation, in which the person's hand cannot be read in some ticks and the
/// distance jumps in others.
struct Troubled(SimWorld, u64);
impl World for Troubled {
    fn sense(&mut self, q: &str) -> Option<Rat> {
        match (self.1 % 10, q) {
            (5, "human.hand") => None,
            (8, "distance(self, human)") => self.0.sense(q)?.add(Rat::parse_decimal("0.7321")?),
            _ => self.0.sense(q),
        }
    }
    fn act(&mut self, c: &Command) {
        self.1 += 1;
        self.0.act(c);
    }
}

#[test]
fn what_was_broken_never_disappears_in_a_number() {
    let report = check(FOLLOWER);
    let agent = &report.proved_program().unwrap().agents[0];
    let mut world = Troubled(SimWorld::new(agent, Disturbance::None, 1).unwrap(), 0);
    let mut ex = Executor::start(&report, None, &mut world).unwrap();
    let mut all = pile(1);
    let records: Vec<_> = (0..100).map(|_| ex.step(&mut world, &mut ReferenceLayer).unwrap()).collect();
    records.iter().for_each(|r| all.see(r));
    let broken = records.windows(2).filter(|p| p.iter().any(|r| !r.breaches.is_empty())).count();
    assert!(broken >= 40, "{broken}");
    let (alone, counted): (Vec<&Experience>, Vec<_>) = all.all().partition(|e| !e.noticed.is_empty() || !e.result.noticed.is_empty());
    assert_eq!(alone.len(), broken);
    assert!(alone.iter().all(|e| e.times == 1));
    assert_eq!(counted.iter().map(|e| e.times).sum::<u64>() + broken as u64, 99);
    // What did not come is not the value that came before, and the others are exact.
    let without: Vec<_> = alone.iter().filter(|e| e.situation["human.hand"].is_none()).collect();
    assert_eq!(without.len(), 10);
    for (e, r) in without.iter().zip(records.iter().filter(|r| !r.missing.is_empty())) {
        assert_eq!(e.situation["distance(self, human)"], Some(r.values["distance(self, human)"]));
        assert_eq!(e.noticed, r.breaches);
    }
    // Reading them again changes none of this.
    let mut again = pile(1);
    again.read(text(&all).as_bytes()).unwrap();
    again.read(text(&all).as_bytes()).unwrap();
    assert_eq!(again.all().filter(|e| e.times == 1 && !(e.noticed.is_empty() && e.result.noticed.is_empty())).count(), 2 * broken);
}

/// Experience grows from run to run, and a file can hold lines that nobody here knows.
#[test]
fn a_file_grows_from_run_to_run() {
    let (first, second) = (walk(1, 300), walk(2, 300));
    let mut together = pile(20);
    first.iter().for_each(|r| together.see(r));
    together.new_run();
    second.iter().for_each(|r| together.see(r));

    let mut one = pile(20);
    first.iter().for_each(|r| one.see(r));
    let other = r#"{"faults":["the brake is weak"]}"#;
    let file = format!("{other}\n{}\n", text(&one));
    let mut two = pile(20);
    two.read(file.as_bytes()).unwrap();
    second.iter().for_each(|r| two.see(r));
    assert_eq!(text(&two), format!("{other}\n{}", text(&together)));
    assert!(together.all().any(|e| e.times > 1));
    // Something that a later version adds is no obstacle.
    let newer = text(&one).replace("\"times\"", "\"weather\":\"rain\",\"times\"");
    let mut read = pile(20);
    read.read(newer.as_bytes()).unwrap();
    assert_eq!(text(&read), text(&one));
}

#[test]
fn a_team_has_one_act_for_each_member() {
    let report = check(GARAGE);
    let program = report.proved_program().unwrap();
    let mut world = SimWorld::new(&program.teams[0].joint, Disturbance::Random, 1).unwrap();
    let mut ex = TeamExecutor::start(&report, None, &mut world).unwrap();
    let mut all = Experiences::new(program, "Garage", Origin::Device).unwrap();
    for _ in 0..200 {
        all.see_team(&ex.step(&mut world, &mut ReferenceLayer).unwrap());
    }
    assert_eq!(all.all().map(|e| e.times).sum::<u64>(), 199);
    for e in all.all() {
        let Did::Each(acts) = &e.did else { panic!("{e:?}") };
        assert_eq!(acts.keys().collect::<Vec<_>>(), ["left", "right"]);
        assert!(e.situation.contains_key("left.draw") && e.suggestion.iter().all(|s| s.action.contains('.')));
    }
    let line = text(&all);
    let line = line.lines().next().unwrap();
    assert!(line.starts_with(r#"{"from":"device","agent":"Garage","situation":{"#), "{line}");
    let back: Experience = serde_json::from_str(line).unwrap();
    assert!(matches!(back.did, Did::Each(_)));
    assert!(Experiences::new(program, "Nobody", Origin::Device).is_none());
}

/// The program in the specification is the one that is written.
#[test]
fn the_line_in_the_specification_is_an_experience() {
    let spec = include_str!("../../spec/experience.md");
    let line = spec.split("```json\n").nth(1).unwrap().lines().next().unwrap();
    let e: Experience = serde_json::from_str(line).unwrap();
    assert_eq!(serde_json::to_string(&e).unwrap(), line);
    assert!(e.situation.values().any(Option::is_none) || !e.noticed.is_empty() || e.times > 1);
}
