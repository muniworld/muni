use muni_compiler::{check, Severity};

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
const REJECTED: &str = include_str!("../../examples/rejected.muni");

/// Uses everything that parts can contain.
const PARTS: &str = r#"
const NEAR = 1m
part keep(what: name, least: length = NEAR, step: length = 2 * least / 10) {
  sense gap(self, what): length in 0m..5m drift 0.1m
  start when gap(self, what) >= least
  guard gap(self, what) >= least + 0.1m
  reflex back { gap(self, what) += step }
  action near(by: length in 0m..step) requires gap(self, what) >= least + (step + 0.1m) { gap(self, what) -= by }
  action rest {}
  fallback back
  perceive space {
    when gap(self, what) is sensed with "wide open" { intend gently.near() }
    when gap(self, what) < 2m { intend near(step / 2) }
  }
  invariant safe { assert gap(self, what) >= least }
  goal close { prefer gap(self, what) <= 2 * least }
}
agent A {
  state: observed.seeing
  intent: aligned.careful
  use keep(what = human.hand)
}
"#;

/// A small valid agent. Tests replace parts of it.
const BASE: &str = r#"
agent A {
  state: observed.seeing
  intent: aligned.careful
  sense gap: length in 0m..5m drift 0.1m
  var push: force in 0N..10N = 0N
  start when gap >= 1m
  reflex back { gap += 0.2m push = 0N }
  action near(step: length in 0m..0.2m) requires gap >= 1.3m { gap -= step }
  fallback back
  perceive space { when gap is sensed with "wide open" { intend gently.near() } }
  invariant safe { assert gap >= 1m }
}
"#;

fn messages(src: &str) -> String {
    check(src).diagnostics.iter().map(|d| d.render("t.muni", src)).collect()
}

#[track_caller]
fn rejects(from: &str, to: &str, expected: &str) {
    assert!(BASE.contains(from), "the base program has no `{from}`");
    let src = BASE.replace(from, to);
    let r = check(&src);
    assert!(!r.is_proved(), "accepted: {src}");
    let text = messages(&src);
    assert!(text.contains(expected), "expected `{expected}` in:\n{text}");
}

#[test]
fn examples_behave_as_documented() {
    assert!(check(BASE).is_proved(), "{}", messages(BASE));
    for src in [OBSERVER, GRIPPER, COMPANION, ROOM, BATTERY, TANK, CART, HEAT_PUMP, KETTLE, FANS, FOLLOWER, BALANCE, CHIP] {
        assert!(check(src).is_proved(), "{}", messages(src));
        assert!(check(src).diagnostics.is_empty(), "{}", messages(src));
    }
    let text = messages(REJECTED);
    assert!(text.contains("holds after `approach`") && text.contains("counterexample"), "{text}");
}

#[test]
fn unsafe_actions_are_rejected() {
    // `gap >= 1.3m` in the base program is exactly enough. A hair less is not.
    rejects("gap >= 1.3m", "gap >= 1.299m", "cannot prove that `gap >= 1m` holds after `near`");
    rejects("requires gap >= 1.3m", "", "add `requires");
    // The fallback itself must beat the drift.
    rejects("gap += 0.2m", "gap += 0.09m", "holds after `back`");
    // A sensor that can jump cannot be held to anything.
    rejects(" drift 0.1m\n", "\n", "this quantity can jump");
    rejects("start when gap >= 1m", "", "when the agent starts");
    rejects("start when gap >= 1m", "start when gap >= 1m and gap < 1m", "can never start");
    // The range of a variable is checked like an invariant.
    rejects("push = 0N }", "push = 11N }", "`push <= 10N` holds after `back`");
    rejects("force in 0N..10N = 0N", "force in 0N..10N = 11N", "when the agent starts");
}

#[test]
fn a_sensor_at_the_end_of_its_range_is_handled() {
    // Moving away at the far end keeps the reading at 5m, which is still fine.
    assert!(check(&BASE.replace("assert gap >= 1m", "assert gap >= 1m assert gap <= 5m")).is_proved());
    // The saturated case is real: this is only false when the reading sticks.
    rejects("assert gap >= 1m", "assert gap >= 1m assert gap < 5m", "cannot prove");
}

#[test]
fn drift_can_have_a_direction() {
    let with = |drift: &str| BASE.replace("drift 0.1m\n", &format!("drift {drift}\n"));
    // Only the fall matters here, and 0.1m is exactly what there is room for.
    for good in ["down 0.1m", "down 0.1m up 3m", "up 3m down 0.1m", "down (0.05m + 0.05m)", "down NEAR"] {
        let src = format!("const NEAR = 0.1m\n{}", with(good));
        assert!(check(&src).is_proved(), "{good}: {}", messages(&src));
    }
    rejects("drift 0.1m", "drift down 0.101m", "cannot prove that `gap >= 1m` holds after `near`");
    rejects("drift 0.1m", "drift up 0.1m", "nothing limits how far `gap` can fall in one tick. If something does, add `down ...`");
    let far = BASE.replace("gap >= 1m }", "gap >= 1m assert gap <= 4m }").replace("drift 0.1m", "drift down 0.1m");
    assert!(messages(&far).contains("nothing limits how far `gap` can rise in one tick. If something does, add `up ...`"), "{}", messages(&far));
    // An effect in the direction without a limit counts, but proves nothing about that side.
    rejects("drift 0.1m", "drift up 0m", "holds after `back`");

    rejects("drift 0.1m", "drift down 0.1m down 0.2m", "`down` is said twice");
    rejects("drift 0.1m", "drift -0.1m", "name the direction instead, as in `drift down 5cm`");
    rejects("drift 0.1m", "drift down -0.1m", "unknown name `down`");
    rejects("drift 0.1m", "drift down 0.1kg", "mass");
    rejects("drift 0.1m", "drift down", "unknown name `down`");
}

/// `up` and `down` were free before they had a meaning, and programs may use them.
#[test]
fn directions_are_still_names() {
    for drift in ["up", "up + 0.01m", "up up down up", "down up", "up * 1", "(up)"] {
        let src = format!("const up = 0.05m\n{}", BASE.replace("drift 0.1m", &format!("drift {drift}")));
        assert!(check(&src).is_proved(), "{drift}: {}", messages(&src));
    }
    // What follows can be the next line, and not all of these words are reserved.
    let src = format!("const up = 0.1m\n{}", BASE.replace("drift 0.1m", "drift up\n  tick: 100ms"));
    assert!(check(&src).is_proved(), "{}", messages(&src));
    let src = format!("const up = 0.05m\n{}", BASE.replace("drift 0.1m", "drift down up up tick * 1m/s").replace("  sense", "  tick: 100ms\n  sense"));
    assert!(check(&src).is_proved(), "{}", messages(&src));
    let src = BASE.replace("reflex back", "reflex up").replace("fallback back", "fallback up").replace("near(", "down(").replace("gently.near()", "gently.down()");
    assert!(check(&src).is_proved(), "{}", messages(&src));
}

/// An agent with nothing but these lines and a fallback that does nothing.
fn tiny(lines: &str) -> String {
    format!("agent T {{ state: observed.seeing intent: aligned.careful\nreflex stop {{}} fallback stop\n{lines}\n}}")
}

/// Each pair differs in one number or word. The first is safe and the second is not.
#[test]
fn what_can_go_wrong_in_one_tick_is_considered() {
    let pairs = [
        // The step leads past the end of the range, and the sensor stays at the end.
        (
            "sense x: length in 0m..5m drift 0m start when x >= 1m
             action a requires x <= 1m { x -= 2m } invariant s { assert x >= 0m }",
            "assert x >= 0m",
            "assert x >= 0.5m",
        ),
        (
            "sense x: length in 0m..5m drift 0m start when x <= 4m
             action a requires x >= 4m { x += 2m } invariant s { assert x <= 5m }",
            "assert x <= 5m",
            "assert x <= 4.5m",
        ),
        // Without `drift` a sensor can be anywhere in the next tick.
        (
            "sense x: length in 0m..5m drift 0m start when x >= 1m invariant s { assert x >= 0.5m }",
            " drift 0m",
            "",
        ),
        // Both conditions have to be true before the invariant can be relied on.
        (
            "sense x: length in 0m..5m drift 0m sense y: ratio in 0..1 drift 0 sense z: ratio in 0..1 drift 0
             start when x >= 1m and z <= 0.5 invariant s { assert x >= 2m when y > 0.5 and z > 0.5 }",
            "z: ratio in 0..1 drift 0",
            "z: ratio in 0..1",
        ),
        // The drift goes in both directions.
        (
            "sense x: length in 0m..5m drift 0.1m start when x >= 2m
             reflex up { x += 0.1m } fallback up action a requires x >= 2.1m {} invariant s { assert x >= 2m }",
            "x >= 2.1m",
            "x >= 2.09m",
        ),
        (
            "sense x: length in 0m..5m drift 0.1m start when x <= 2m
             reflex down { x -= 0.1m } fallback down action a requires x <= 1.9m {} invariant s { assert x <= 2m }",
            "x <= 1.9m",
            "x <= 1.91m",
        ),
        // Every value of a parameter counts, and so do both ends of the range of a `var`.
        (
            "var v: force in 0N..10N = 5N action a(by: force in 0N..1N) requires v <= 9N { v += by }",
            "0N..1N",
            "0N..1.1N",
        ),
        (
            "var v: force in 0N..10N = 5N action a(by: force in 0N..1N) requires v >= 1N { v -= by }",
            "v >= 1N",
            "v >= 0.9N",
        ),
    ];
    for (safe, from, to) in pairs {
        // These agents have their own fallback.
        let source = |lines: &str| {
            let t = tiny(lines);
            if lines.contains("fallback") { t.replace("reflex stop {} fallback stop", "") } else { t }
        };
        assert!(safe.contains(from), "no `{from}` in {safe}");
        assert!(check(&source(safe)).is_proved(), "{}", messages(&source(safe)));
        let unsafe_one = source(&safe.replacen(from, to, 1));
        assert!(messages(&unsafe_one).contains("cannot prove"), "accepted: {unsafe_one}");
    }
}

#[test]
fn many_sensors_are_no_problem() {
    let list = |f: &dyn Fn(usize) -> String| (0..16).map(f).collect::<String>();
    let source = tiny(&format!(
        "{}{}invariant s {{ {} }}",
        list(&|i| format!("sense s{i}: length in 0m..5m drift 0m start when s{i} >= 1m\n")),
        list(&|i| format!("action a{i}(by: length in 0m..0.2m) requires s{i} >= 1m {{ s{i} -= by }}\n")),
        list(&|i| format!("assert s{i} >= 0.8m ")),
    ));
    let report = check(&source);
    assert!(report.is_proved(), "{}", messages(&source));
    // 16 at the start, and 16 after each of the 17 things it can do.
    assert_eq!(report.proofs.len(), 16 * 18);
}

#[track_caller]
fn warns(lines: &str, expected: &str) {
    let source = tiny(lines);
    let text = messages(&source);
    assert!(check(&source).is_proved(), "{text}");
    assert!(text.contains("warning: ") && text.contains(expected), "expected `{expected}` in:\n{text}");
}

#[test]
fn proofs_that_say_little_come_with_a_warning() {
    let sense = "sense x: length in 0m..5m drift 0.1m\n";
    // The range already says what the invariant says, so any action is accepted.
    warns(
        "sense x: length in 1m..5m drift 0.1m action rush { x -= 3m } invariant s { assert x >= 1m }",
        "`x >= 1m` is assumed here and not proved",
    );
    warns(&format!("{sense} invariant s {{ assert x >= 1m when x >= 6m }}"), "its `when` can never be true");
    warns(&format!("{sense} perceive p {{ when x >= 6m {{ intend stop }} }}"), "this rule can never apply");
    warns(
        &format!("{sense} action a requires x >= 2m {{}} perceive p {{ when x <= 1m {{ intend a }} }}"),
        "`a` can never run when this is true",
    );
    warns(&format!("{sense} goal g {{ prefer x >= 6m }}"), "can never be reached");
    let once = "var left: ratio in 0..1 = 1 action spend requires left >= 0.5 { left = 0 }";
    warns(once, "`T` can get stuck");

    // None of these is a mistake.
    for fine in [
        // This range is proved, because the agent decides about it.
        "var v: force in 0N..5N = 0N action a(to: force in 0N..5N) { v = to } invariant s { assert v <= 5N }".to_string(),
        once.replace("{ left = 0 }", "{ left = 0 } action wait {}"),
        "sense x: length in 0m..5m drift 0.1m action a requires x >= 2m { x -= 0.1m }".to_string(),
    ] {
        assert!(check(&tiny(&fine)).diagnostics.is_empty(), "{}", messages(&tiny(&fine)));
    }
}

#[test]
fn intent_types_are_enforced() {
    rejects("intent: aligned.careful", "intent: risk.overreach", "must start with `aligned.`");
    rejects("state: observed.seeing", "state: aligned.careful", "must start with `observed.`");
    rejects("near(step: length in 0m..0.2m)", "near(step: length in 0m..0.2m): risk.bias", "constructive intent");
    rejects("near(step: length in 0m..0.2m)", "near(step: length in 0m..0.2m): reflex.hold", "constructive intent");
    rejects("reflex back", "reflex back(x: length in 0m..1m)", "cannot have parameters");
    rejects("fallback back", "fallback near", "cannot be the fallback");
    rejects("aligned.careful", "aligned.carefull", "did you mean `aligned.careful`");
}

#[test]
fn units_and_names_are_checked() {
    rejects("assert gap >= 1m", "assert gap >= 1N", "expected length, found force");
    rejects("assert gap >= 1m", "assert gap >= 1", "expected length, found ratio");
    rejects("assert gap >= 1m", "assert gpa >= 1m", "did you mean `gap`");
    rejects("assert gap >= 1m", "assert gap * gap >= 1m", "multiply two changing values");
    rejects("1.3m", "1.3mm2", "unknown unit");
    rejects("gently.near()", "softly.near()", "unknown manner");
    rejects("gently.near()", "near(0.3m)", "must be in 0m..0.2m");
    rejects("gently.near()", "naer()", "did you mean `near`");
    rejects("gap -= step", "gap = step", "cannot be set directly");
    rejects("fallback back", "", "has no `fallback`");
    rejects("sense gap", "sense push", "defined twice");
    rejects("0m..5m", "5m..0m", "range is empty");
    // Different units of one dimension are the same number.
    assert!(check(&BASE.replace("1.3m", "130cm")).is_proved());
}

#[test]
fn an_action_that_can_never_run_is_a_warning() {
    let r = check(&BASE.replace("requires gap >= 1.3m", "requires gap >= 6m"));
    assert!(r.is_proved());
    assert!(r.diagnostics.iter().any(|d| d.severity == Severity::Warning && d.message.contains("never run")));
}

#[test]
fn conditional_invariants_are_used_and_proved() {
    let src = GRIPPER.replace("requires object.wear <= 40%", "requires object.wear <= 49%");
    assert!(check(&src).is_proved(), "{}", messages(&src));
    let src = GRIPPER.replace("requires object.wear <= 40%", "requires object.wear <= 49.1%");
    assert!(!check(&src).is_proved());
}

#[test]
fn damaged_input_never_panics() {
    let mut seed = 7u64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let extra: Vec<char> = "{}()\"..+-*/=<>é무0m9%\n ".chars().collect();
    for src in [OBSERVER, GRIPPER, COMPANION, PARTS, REJECTED, HEAT_PUMP] {
        for _ in 0..400 {
            let mut chars: Vec<char> = src.chars().collect();
            for _ in 0..=next(4) {
                let i = next(chars.len());
                match next(3) {
                    0 => { chars.remove(i); }
                    1 => chars.insert(i, extra[next(extra.len())]),
                    _ => { let end = (i + next(80)).min(chars.len()); chars.drain(i..end); }
                }
            }
            let s: String = chars.into_iter().collect();
            messages(&s);
        }
    }
    for s in ["(".repeat(100_000), "-".repeat(100_000), format!("1{}", "+1".repeat(100_000)), "9".repeat(80)] {
        assert!(!check(&format!("const X = {s}")).is_proved());
    }
}

/// Two reflexes that together fit every allowed situation, and hardly so.
const TURNS: &str = "agent T { state: observed.seeing intent: aligned.careful
  sense x: length in 0m..10m drift 0.5m
  start when x >= 2m and x <= 8m
  reflex up requires x < 5m { x += 1m }
  reflex down requires x >= 5m { x -= 1m }
  fallback up else down
  invariant s { assert x >= 2m assert x <= 8m }
}";

#[test]
fn a_fallback_with_an_order_fits_every_situation() {
    let turns = |from: &str, to: &str| {
        assert!(TURNS.contains(from), "no `{from}`");
        messages(&TURNS.replace(from, to))
    };
    let none = "there are situations in which no fallback is allowed";
    assert_eq!(messages(TURNS), "");
    // A gap of a single point is found, and an overlap is fine.
    let gap = turns("x >= 5m {", "x > 5m {");
    assert!(gap.contains(none) && gap.contains("counterexample: x = 5m\n"), "{gap}");
    assert_eq!(turns("x >= 5m {", "x >= 4m {"), "");
    // The example shows everything that the reflexes ask about, even if it is zero.
    let src = TURNS.replace("x < 5m {", "x < 5m and rested >= 1 {").replace("  start", "  var rested: ratio in 0..1 = 1 start");
    assert!(messages(&src).contains("rested = 0"), "{}", messages(&src));
    // Every condition of every reflex counts.
    assert!(turns("x >= 5m {", "x >= 5m and x <= 7m {").contains(none));
    assert!(turns("x < 5m {", "x > 2m and x < 5m {").contains(none));
    assert!(turns("x < 5m {", "x == 3m {").contains(none));
    // What the invariants and ranges exclude does not matter.
    assert_eq!(turns("x >= 5m {", "x >= 5m and x <= 8m {"), "");
    // An order does not make an unsafe reflex safe.
    let unsafe_reflex = turns("x < 5m { x += 1m }", "x < 5m { x += 0.4m }");
    assert!(unsafe_reflex.contains("`x >= 2m` holds after `up`"), "{unsafe_reflex}");
    // One reflex can have conditions too, if they are always true.
    let one = |requires: &str| messages(&BASE.replace("reflex back {", &format!("reflex back requires {requires} {{")));
    assert_eq!(one("gap >= 0.5m"), "");
    assert!(one("gap > 2m").contains(none), "{}", one("gap > 2m"));
}

#[test]
fn a_fallback_lists_reflexes_that_get_their_turn() {
    let turns = |line: &str| messages(&TURNS.replace("fallback up else down", line));
    let rest = "reflex rest { x += 5m - x } fallback";
    // Only what comes after a reflex that is always allowed is pointless.
    assert_eq!(turns(&format!("{rest} up else rest")), "");
    let late = turns(&format!("{rest} rest else up"));
    assert!(late.contains("warning: `up` can never have its turn") && late.contains("`rest` comes before it"), "{late}");
    // This one is only for broken assumptions.
    assert_eq!(turns("reflex far_up requires x < 1m { x += 3m } fallback far_up else up else down"), "");
    assert!(turns("fallback up else down else up").contains("`up` is defined twice"));
    assert!(turns("fallback up else").contains("expected the name of a reflex"));
    assert!(turns("action go {} fallback up else go").contains("`go` cannot be the fallback"));
    // `else` is an ordinary name everywhere else.
    assert_eq!(turns("var else: ratio in 0..1 = 0 fallback up else down"), "");
}

#[test]
fn an_agent_can_get_stuck_in_a_fallback_with_an_order() {
    let src = |back: &str| format!(
        "agent T {{ state: observed.seeing intent: aligned.careful
           sense x: ratio in 0..1
           var fuel: ratio in 0..1 = 1
           reflex a requires x < 0.5 {{}}
           reflex b requires x >= 0.5 {{ {back} }}
           action burn requires fuel >= 0.5 {{ fuel -= 0.5 }}
           fallback a else b }}"
    );
    let stuck = messages(&src(""));
    assert!(stuck.contains("`T` can get stuck") && stuck.contains("only the fallback runs"), "{stuck}");
    // It is enough that one of them brings it back.
    assert_eq!(messages(&src("fuel = 1")), "");
}

#[test]
fn an_agent_can_get_stuck_because_each_action_lacks_something_else() {
    // It follows somebody, and slows down step by step if they come too near. Once it
    // goes backwards it is too slow for one action, and too far away for the other.
    let src = |near: &str, more: &str| format!(
        "agent T {{ state: observed.seeing intent: aligned.careful
           {near}
           sense gap: length in 0m..5m drift down 0.05m
           var speed: speed in -1m/s..1m/s = 0m/s
           reflex brake requires speed >= -0.5m/s {{ gap -= 0.1s * speed speed -= 0.5m/s }}
           reflex back requires speed <= -0.5m/s {{ gap -= 0.1s * speed speed = -1m/s }}
           action follow requires (gap - 1m) / 1s <= speed + 0.2m/s and gap >= 1m {{ speed = 0m/s }}
           action faster requires speed >= 0m/s and speed <= 0.5m/s {{ speed += 0.5m/s }}
           {more}
           fallback brake else back }}"
    );
    let stuck = messages(&src("", ""));
    for part in ["`T` can get stuck", "only the fallback can run", "`faster` needs `speed >= 0m/s`", "`follow` needs `(gap - 1m) / 1s <= speed + 0.2m/s`"] {
        assert!(stuck.contains(part), "no `{part}` in:\n{stuck}");
    }
    // One action that helps is enough.
    assert_eq!(messages(&src("", "action ease requires speed < 0m/s { speed = 0m/s }")), "");
    // And so is a parameter that can have the right value, or a sensor that can jump back.
    assert_eq!(messages(&src("", "action to(v: speed in 0m/s..1m/s) requires v - speed <= 1m/s { speed = v }")), "");
    assert_eq!(messages(&src("sense free: ratio in 0..1", "action go requires free >= 1 { speed = 0m/s }")), "");
}

/// A machine that pushes only while its switch is on.
fn pusher(more: &str, invariant: &str) -> String {
    let agent = tiny(&format!(
        "sense switch.on: ratio in 0..1
         var torque: torque in 0Nm..20Nm = 0Nm
         reflex off {{ torque = 0Nm }} action more requires {more} {{ torque += 2Nm }}
         invariant i {{ assert {invariant} }}"
    ))
    .replace("reflex stop {} fallback stop", "fallback off");
    format!("const LEAST = 2Nm\n{agent}")
}

#[test]
fn an_invariant_can_look_back_one_tick() {
    let asks = "torque <= 10Nm and switch.on >= 1";
    for good in [
        "torque <= 0Nm when last switch.on <= 0",
        "torque - last torque <= 2Nm",
        "torque <= last torque + LEAST",
        "torque <= last torque when last torque > 10Nm",
        "torque <= 0Nm when last switch.on < 1 and last torque >= 0Nm",
    ] {
        let src = pusher(asks, good);
        assert!(check(&src).is_proved() && messages(&src).is_empty(), "{good}: {}", messages(&src));
    }
    for (more, bad, why) in [
        // The action does not ask for the switch, or the invariant asks for its value now.
        ("torque <= 10Nm", "torque <= 0Nm when last switch.on <= 0", "torque = 5Nm, torque becomes 7Nm"),
        (asks, "torque <= 0Nm when switch.on <= 0", "holds after `more`"),
        (asks, "torque - last torque <= 1.9Nm", "holds after `more`"),
        (asks, "last torque - torque <= 9Nm", "holds after `off`"),
        // At the start, nothing is different from before.
        (asks, "torque > last torque", "holds when the agent starts"),
        (asks, "last torque >= 1Nm", "holds when the agent starts"),
    ] {
        let text = messages(&pusher(more, bad));
        assert!(text.contains("cannot prove") && text.contains(why), "{bad}: {text}");
    }
}

/// What was true one tick earlier must not be taken for something that is true now.
#[test]
fn looking_back_proves_nothing_about_now() {
    let src = pusher("torque <= 10Nm", "torque <= 12Nm assert torque <= 5Nm when last torque >= 0Nm");
    assert!(messages(&src).contains("cannot prove that `torque <= 5Nm` holds after `more`"), "{}", messages(&src));
    // The switch can go off right after a push, so a push can be there while it is off.
    let src = pusher("torque <= 10Nm and switch.on >= 1", "torque <= 0Nm when last switch.on <= 0 assert seen <= 0Nm")
        .replace("reflex off", "var seen: torque in 0Nm..20Nm = 0Nm action look requires switch.on <= 0 { seen = torque torque = 0Nm } reflex off");
    assert!(messages(&src).contains("cannot prove that `seen <= 0Nm` holds after `look`"), "{}", messages(&src));
}

/// At the start both are the same, so the difference is 0, and not one of the two.
#[test]
fn at_the_start_nothing_has_changed_yet() {
    let agent = |claim: &str| {
        format!(
            "agent R {{ state: observed.steady intent: aligned.careful
               sense x: ratio in 5..40 drift 2
               var y: ratio in 0..9 = 5
               reflex rest {{ y = y }}
               fallback rest
               invariant steady {{ assert {claim} }}
             }}"
        )
    };
    for good in ["last x - x <= 2", "x - last x <= 2", "last y - y <= 0", "2 * x - last x >= 3"] {
        assert!(check(&agent(good)).is_proved(), "{good}: {}", messages(&agent(good)));
    }
    for bad in ["last y - y >= 1 when y >= 1", "last x - x >= 1", "x - last x >= 1"] {
        let text = messages(&agent(bad));
        assert!(text.contains("holds when the agent starts"), "{bad}: {text}");
    }
}

#[test]
fn mistakes_with_last_are_explained() {
    let asks = "torque <= 10Nm";
    for (more, invariant, expected) in [
        (asks, "torque - last last torque <= 2Nm", "`last` goes back one tick"),
        ("last torque <= 10Nm", "torque <= 20Nm", "only be used in an `invariant`"),
        (asks, "torque <= last LEAST", "`LEAST` never changes, so it has no earlier value"),
        (asks, "torque <= last torqe", "did you mean `torque`?"),
        (asks, "torque <= last switch.on", "expected torque"),
        (asks, "torque <= 1Nm when last switch.on > 2", "never has to hold"),
        (asks, "last switch.on <= 1", "is assumed here and not proved"),
    ] {
        let text = messages(&pusher(more, invariant));
        assert!(text.contains(expected), "{more}, {invariant}: {text}");
    }
}

/// `last` was free before it had a meaning, and programs may use it.
#[test]
fn last_is_still_a_name() {
    let base = pusher("torque <= 10Nm and torque <= last", "torque <= last when torque <= last assert torque - last <= last");
    let constant = format!("const last = 20Nm\n{base}");
    assert!(check(&constant).is_proved(), "{}", messages(&constant));
    // The next line starts with a word that is not reserved.
    let line = constant.replace("var torque:", "start when switch.on * 20Nm <= last\n tick: 100ms\n var torque:");
    assert!(check(&line).is_proved(), "{}", messages(&line));
    let sensor = base.replace("sense switch.on", "sense last: torque in 0Nm..20Nm drift 0Nm\n sense switch.on");
    let sensor = sensor.replace("torque <= last when torque <= last assert torque - last <= last", "last <= last last assert torque <= 20Nm");
    assert!(check(&sensor).is_proved(), "{}", messages(&sensor));
}

/// An arm with two gauges for one torque. It asks the first and promises about the second.
fn two_gauges(relation: &str, push: &str) -> String {
    format!(
        "agent Arm {{ state: observed.touching intent: aligned.careful
           sense a: torque in 0Nm..20Nm drift 0Nm
           sense b: torque in 0Nm..20Nm drift 0Nm
           var seen: torque in 0Nm..20Nm = 0Nm
           {relation}
           start when a <= 5Nm and b <= 5Nm
           reflex wait {{}}
           action push requires a <= 8Nm {{ {push} }}
           fallback wait
           perceive p {{ when a <= 8Nm {{ intend push }} }}
           invariant safe {{ assert b <= 10Nm }}
         }}"
    )
}

#[test]
fn a_relation_carries_a_promise_to_another_sensor() {
    let both = "a += 1Nm b += 1Nm";
    let close = "relation gauges { assume a - b <= 1Nm assume b - a <= 1Nm }";
    assert!(messages(&two_gauges("", both)).contains("cannot prove that `b <= 10Nm` holds after `push`"));
    let related = two_gauges(close, both);
    assert!(check(&related).is_proved(), "{}", messages(&related));
    let wider = two_gauges(&close.replace("1Nm", "1.5Nm"), both);
    assert!(messages(&wider).contains("cannot prove that `b <= 10Nm`"), "{}", messages(&wider));
}

/// Assumptions that no world can meet would prove everything.
#[test]
fn a_relation_cannot_contradict_the_program() {
    let close = "relation gauges { assume a - b <= 1Nm assume b - a <= 1Nm }";
    for (relation, push, expected) in [
        // Only one side moves, and the relation would hide that.
        (close, "a += 3Nm", "cannot prove that `a - b <= 1Nm` from `relation gauges` holds after `push`"),
        // A sensor at the end of its range stays there, and the other one goes on.
        ("relation r { assume b - a >= 0Nm when a >= 18Nm assume a >= 13Nm + b when b >= 1Nm }", "a += 1Nm b += 1Nm", "from `relation r` holds after `push`"),
        ("relation r { assume a >= 6Nm }", "a += 1Nm", "can never start: its start conditions and relations contradict"),
        ("relation r { assume a <= 3Nm assume a >= 4Nm }", "a += 1Nm", "can never start"),
    ] {
        let text = messages(&two_gauges(relation, push));
        assert!(text.contains(expected), "{relation}: {text}");
    }
}

#[test]
fn mistakes_with_relations_are_explained() {
    for (relation, expected) in [
        ("relation r { assume a <= seen }", "a `relation` is about sensed quantities, and `seen` is a `var`"),
        ("relation r { assume a <= b when seen >= 1Nm }", "`seen` is a `var`"),
        ("relation r { assert a <= b }", "belongs in an `invariant`"),
        ("relation r { assume last a <= b }", "it can only be used in an `invariant`"),
        ("relation safe { assume a <= b }", "`safe` is defined twice"),
        ("relation r { assume a <= 3m }", "expected torque"),
        ("relation r { assume b <= 10Nm }", "the relations already say it"),
    ] {
        let text = messages(&two_gauges(relation, "seen = a"));
        assert!(text.contains(expected), "{relation}: {text}");
    }
}

/// Water on a stove. The less there is, the faster it heats up.
fn stove(drift: &str) -> String {
    format!(
        "const HOT = 1degC
         agent Stove {{ state: observed.touching intent: aligned.careful tick: 1s
           sense water: temperature in 0degC..150degC {drift}
           sense level: length in 0cm..100cm
           var on.stove: ratio in 0..1 = 0
           start when water <= 90degC
           reflex lift {{ on.stove = 0 water -= 5degC }}
           action leave_on requires water <= 95degC and level >= 50cm {{ on.stove = 1 }}
           fallback lift
           perceive p {{ when level >= 50cm {{ intend leave_on }} }}
           invariant safe {{ assert water <= 98degC }}
         }}"
    )
}

#[test]
fn drift_can_depend_on_the_situation() {
    for good in [
        "drift up 5degC drift up 1degC when level >= 50cm",
        "drift up 1degC when level >= 50cm drift up 5degC",
        "drift up 5degC drift up HOT when level >= 30cm and level <= 100cm",
        // The tightest one counts, also without a condition.
        "drift up 5degC drift up 1degC",
        "drift 5degC drift 1degC when level >= 50cm",
    ] {
        assert!(check(&stove(good)).is_proved(), "{good}: {}", messages(&stove(good)));
    }
    for (bad, expected) in [
        ("drift up 5degC", "water drifts by"),
        ("drift up 5degC drift up 1degC when level >= 51cm", "water drifts by"),
        ("drift up 5degC drift up 1degC when level >= 50cm and water <= 90degC", "water drifts by"),
        ("drift up 5degC drift down 1degC when level >= 50cm", "water drifts by"),
        ("drift up 1degC when level <= 60cm", "nothing limits how far `water` can rise"),
        ("drift up 5degC drift up 1degC when on.stove <= 0", "`on.stove` is a `var`"),
        ("drift up 5degC drift up 1m when level >= 50cm", "expected temperature"),
        ("drift up 5degC drift -1degC when level >= 50cm", "cannot be negative"),
    ] {
        let text = messages(&stove(bad));
        assert!(text.contains(expected), "{bad}: {text}");
    }
}

/// `relation` and `assume` were free before they had a meaning, and programs may use them.
#[test]
fn relation_and_assume_are_still_names() {
    let source = "const relation = 1Nm const assume = 2Nm const up = 1Nm
        part gauges(limit: torque = 9Nm) { relation close { assume a <= assume + relation when a <= relation assume a <= limit } }
        agent Arm { state: observed.touching intent: aligned.careful
          sense a: torque in 0Nm..20Nm drift up relation
          sense b: torque in 0Nm..20Nm drift up
          relation other { assume b <= relation assume b <= 3Nm }
          use gauges(limit = 8Nm)
          reflex wait {} fallback wait
          invariant safe { assert a + b <= 9Nm }
        }";
    assert!(check(source).is_proved(), "{}", messages(source));
}

/// The second gauge ends at 20 Nm. There it stands still, and the first one goes on.
#[test]
fn a_sensor_at_the_end_of_its_range_can_break_a_relation() {
    let source = two_gauges("relation close { assume a - b <= 1Nm }", "a += 1Nm b += 1Nm")
        .replace("sense a: torque in 0Nm..20Nm", "sense a: torque in 0Nm..30Nm")
        .replace("assert b <= 10Nm", "assert seen <= 10Nm");
    assert!(check(&source).is_proved(), "{}", messages(&source));
    let further = source.replace("requires a <= 8Nm", "requires a <= 25Nm");
    let text = messages(&further);
    assert!(text.contains("`a - b <= 1Nm` from `relation close` holds after `push`") && text.contains("b becomes 20Nm"), "{text}");
}

/// Two wires that share a neutral one, with what the two of them have to do with each other.
fn two_wires(claim: &str) -> String {
    format!(
        "part shared(turn: angle = 120deg) {{ invariant from_a_part {{ assert size(a at 0deg + b at turn) <= 32A }} }}
         agent Wires {{ state: observed.receiving intent: aligned.careful
           use shared(turn = 90deg)
           sense phase: angle in 0deg..180deg drift 1deg
           sense other: angle in 0deg..180deg drift 1deg
           sense size(self, wire): current in 0A..40A
           var a: current in 0A..16A = 0A
           var b: current in 0A..16A = 0A
           var c: current in -16A..16A = 0A
           var free: current = 0A
           reflex off {{ a = 0A b = 0A }}
           action set(x: current in 0A..16A, y: current in 0A..16A) requires phase >= 120deg {{ a = x b = y }}
           fallback off
           perceive all {{ when phase >= 120deg {{ intend set }} }}
           invariant neutral {{ assert {claim} }}
         }}"
    )
}

#[test]
fn waves_add_up_by_their_phase() {
    for good in [
        // In step they add up exactly, and opposite ones cancel.
        "size(a at 0deg + b at 0deg) <= 32A",
        "size(a at 70deg + b at 430deg) <= 32A",
        "size(a at 0deg + b at 180deg) <= 16.01A",
        "size(a at 0deg + b at 120deg) <= 16.01A",
        "size(b at -80deg + a at 40deg) < 16.01A",
        // The size of (16, 16) at a right angle is 22.63A.
        "size(a at 0deg + b at 90deg) <= 22.64A",
        "size(a at 0deg + b at 100deg..140deg) <= 20.6A",
        // Not knowing the phase costs the most.
        "size(a at 0deg + b) <= 32A",
        "size(a + b) <= 32A",
        "size(2 * a at 0deg + b * 0.5 at 0deg + 1A at 0deg) <= 41A",
        // The phase is at least 119deg after `set`, because it drifts by 1deg.
        "size(a at 0deg + b at phase) <= 16.8A",
        "size(a at phase + b at 0deg) <= 16.8A",
        "size(a at (phase + 10deg) + b at 10deg) <= 16.8A",
        "size(a at phase + b at (phase + 120deg)) <= 16.01A",
        "size(a at 0deg + b at phase) <= 16.8A when phase >= 60deg",
        "size(a at 0deg + b at (phase + 180deg)) <= 30.6A when phase <= 140deg",
        // This is a name, as it always was.
        "size(self, wire) <= 40A when size(self, wire) >= 1A",
    ] {
        assert!(check(&two_wires(good)).is_proved(), "{good}: {}", messages(&two_wires(good)));
    }
    for (bad, expected) in [
        ("size(a at 0deg + b at 0deg) <= 31A", "Together that is 10"),
        ("size(a at 0deg + b at 120deg) <= 15.9A", "of the limit"),
        ("size(a at 0deg + b at 120deg) <= 16A", "too close to be sure"),
        ("size(a at 0deg + b at 90deg) <= 22.6A", "of the limit"),
        ("size(a at 0deg + b at 100deg..140deg) <= 20.5A", "of the limit"),
        ("size(a at 0deg + b) <= 31A", "of the limit"),
        ("size(a at 0deg + b at phase) <= 15A", "phase becomes "),
        // They come into step at the very end of the range, and in the middle of a sector.
        ("size(a at 0deg + b at (phase + 180deg)) <= 31A when phase >= 179deg", "of the limit"),
        ("size(a at 0deg + b at (phase + 180deg)) <= 29A when phase <= 140deg", "cannot prove"),
        ("size(a at 0deg + b at 90deg) >= 0A", "only an upper limit"),
        ("size(a at 0deg + b at 90deg) + 1A <= 32A", "`size` has to stand alone"),
        ("a <= 16A when size(a at 0deg + b at 90deg) <= 1A", "`size` has to stand alone"),
        ("size(a at 0deg + c at 90deg) <= 32A", "cannot be negative"),
        ("size(a at 0deg + free at 90deg) <= 32A", "needs a range"),
        ("size(a at 0deg + phase at 90deg) <= 32A", "expected current"),
        ("size(a at 0deg + b at 90) <= 32A", "expected angle"),
        ("size(a at 0deg + b at 90deg..80deg) <= 32A", "is empty"),
        ("size(a at 0deg + b at phase + 1A at other) <= 40A", "change independently"),
    ] {
        let text = messages(&two_wires(bad));
        assert!(text.contains(expected), "{bad}: {text}");
        assert!(text.matches("cannot prove").count() <= 2, "{bad} says the same too often: {text}");
    }
}

/// What the message says to do. Each of these is a mistake that AI models made.
#[test]
fn common_mistakes_come_with_a_way_out() {
    let mut missing = String::new();
    for (wrong, help) in [
        ("state: assessing", "write `observed.assessing`"),
        ("state: flying", "write one of: observed.seeing"),
        ("sense gap in 0m..5m", "as in `sense gap: length in ...`"),
        ("sense gap in NEAR..FAR", "as in `sense gap: length in 0m..5m`"),
        ("sense left (ratio in 0..60)", "as in `sense left: ratio in ...`"),
        ("sense gap: length in 0m..5m drift up 1cm and down 1cm", "drift up 5cm down 2cm"),
        ("sense gap: length in 0m..5m = 1m", "has no first value"),
        ("sense gap: m in 0m..5m", "Its type is `length`"),
        ("var x: length in 0m..5m", "needs a first value"),
        ("var x: length in 0m..5m drift 1cm", "only a `sense` has a `drift`"),
        ("var x: length in 0m..5m = 0", "write it with one, as in `1m`"),
        ("start when a = 1", "`==` compares"),
        ("start when a >= 1 or a <= 0", "there is no `or`"),
        ("start when (a >= 1) and b >= 1", "parentheses are only for arithmetic"),
        ("start when a", "two sides"),
        ("start when a != 1", "the opposite comparison"),
        ("reflex r requires gap is sensed with \"near\" { }", "only for a `when`"),
        ("reflex r requires a >= 1 requires b >= 1 { }", "say `requires` once"),
        ("reflex r { requires a >= 1 }", "before the `{`"),
        ("reflex r requires true { }", "leave the condition out"),
        ("reflex r { stop(1) }", "cannot call another action"),
        ("reflex r else stop { }", "listed in one `fallback`"),
        ("fallback r(1)", "without parentheses"),
        ("invariant i { assert a >= 0 and a <= 1 }", "one `assert` for each"),
        ("invariant i { assert 0 <= a <= 1 }", "two sides at a time"),
        ("invariant i { assert abs(a - b) <= 1 }", "one comparison for each side"),
        ("perceive p { when a is missing { intend r } }", "the last fallback runs by itself"),
        ("perceive p { when a >= 1 { intent r } }", "the word is `intend`"),
        ("invariant i { assert 1 <= 1 / W }", "write `/ 1W`"),
        ("sense v: volume in 0 L..5L", "without a space, as in `1L`"),
    ] {
        let src = format!("agent A {{\n  state: observed.seeing\n  intent: aligned.careful\n  {wrong}\n  reflex off {{ }}\n  fallback off\n}}");
        let text = messages(&src);
        if !text.contains(help) {
            missing.push_str(&format!("`{wrong}` needs `{help}`:\n{text}\n"));
        }
    }
    assert!(missing.is_empty(), "{missing}");
    let outside = messages("sense gap: length in 0m..5m");
    assert!(outside.contains("inside `agent Name"), "{outside}");
}

/// One run shows the mistakes of several items, and none that only follow from another.
#[test]
fn several_mistakes_are_shown_at_once() {
    let said = |src: &str| -> Vec<(usize, String)> {
        let line = |d: &muni_compiler::Diagnostic| src[..d.span.start].matches('\n').count() + 1;
        check(src).diagnostics.iter().map(|d| (line(d), d.message.clone())).collect()
    };
    let lines = |src: &str| said(src).iter().map(|s| s.0).collect::<Vec<_>>();
    let src = "const A = 1m..2m
agent One {
  state: seeing
  sense gap in 0m..5m
  reflex off requires gap is missing {
    x = 1
  }
  action go(by: length in 0m..1m)
    requires gap >= 1m
  { }
  invariant i {
    assert gap >= 0m and gap <= 1m
  }
}
agent Two {
  tick: 1s
  intent: kind
  fallback off()
}";
    assert_eq!(lines(src), [1, 3, 4, 5, 12, 17, 18], "{:?}", said(src));
    // Without line breaks nothing says where the next item begins.
    assert_eq!(said(&src.replace('\n', " ")).len(), 1);
    // The same wrong unit on many lines is one mistake.
    assert_eq!(lines("const A = 1dollar\nconst B = 2dollar\nconst C = 1ß"), [1, 3]);
    // Wrong types are also collected, in the order of the file.
    let types = "agent A {\n  state: observed.seeing\n  intent: aligned.careful\n  var a: length = 1\n  var b: m = 1m\n  var c: time = 1m\n  reflex off { }\n  fallback off\n}";
    assert_eq!(lines(types), [4, 5, 6], "{:?}", said(types));
    assert!(said(&"const\n".repeat(50)).len() <= 8);
}

/// `about` in front of a value, and amounts that are worked out from what is sensed.
#[test]
fn a_rule_can_ask_for_as_much_as_is_allowed() {
    let walks = |intend: &str| {
        let agent = tiny(&format!(
            "tick: 100ms sense gap: length in 0m..5m drift 0cm
             var pace: speed in -1m/s..1m/s = 0m/s
             start when gap >= 60cm
             action walk(v: speed in -1m/s..1m/s) requires gap - v * tick >= 55cm {{ gap -= v * tick pace = v }}
             action creep(v: speed in 0m/s..1m/s, more: speed in 0m/s..1m/s)
               requires gap >= 2m and v + more < 1m/s {{ gap -= (v + more) * tick }}
             perceive p {{ when gap >= 60cm {{ intend {intend} }} }}
             invariant far {{ assert gap >= 50cm }}"
        ));
        format!("const PACE = 1m/s\nconst about = 1m/s\n{agent}")
    };
    let good = [
        "walk(about 1m/s)",
        "walk(about 9m/s)",
        "walk(about PACE)",
        "walk(about (-1m/s))",
        "walk(about (gap - 1m) / 1s)",
        "walk(about pace + 1cm/s)",
        "walk((gap - 1m) / 1s)",
        "walk(pace)",
        // The name of a constant, also right behind the word.
        "walk(about)",
        "walk(about -1m/s)",
        "walk(about - 2 * about)",
        "walk(about about)",
        "creep(pace, 1cm/s)",
    ];
    for intend in good {
        let report = check(&walks(intend));
        assert!(report.is_proved() && report.diagnostics.is_empty(), "{intend}: {:?}", report.diagnostics);
    }
    let bad = [
        ("walk(about gap)", "expected speed, found length"),
        ("walk(gap)", "expected speed, found length"),
        ("walk(about pace * gap / 1m)", "cannot multiply two changing values"),
        ("walk(about v)", "unknown name `v`"),
        ("walk(9m/s)", "`about 9m/s` takes the nearest value that is allowed"),
        ("walk(-9m/s)", "`about (-9m/s)` takes the nearest value that is allowed"),
        ("creep(0m/s, about 1m/s)", "has no nearest value that is allowed"),
        ("creep(about 0m/s, 1m/s)", "write `<=` or `>=` in the `requires` of `creep`"),
        ("creep(about 0m/s, about 1m/s)", "only one amount can be `about` a value"),
        ("gently.walk(about 1m/s)", "give either a manner or exact amounts, not both"),
    ];
    for (intend, expected) in bad {
        let text = messages(&walks(intend));
        assert!(text.contains(expected), "{intend}: expected `{expected}` in:\n{text}");
    }
    for intend in ["walk(1m/s + gap / 1s)", "creep(pace + gap / 1s, 0m/s)"] {
        let text = messages(&walks(intend));
        assert!(text.contains("can never run") && text.contains("what this rule asks for"), "{intend}: {text}");
    }
    // The same in a part.
    let part = PARTS.replace("intend near(step / 2)", "intend near(about gap(self, what) / 2 - least)");
    assert!(check(&part).is_proved(), "{}", messages(&part));
}

/// A robot that keeps half a metre, with a sensor that can be off.
fn unsure(sense: &str, room: &str) -> String {
    format!(
        "agent T {{ state: observed.seeing intent: aligned.careful tick: 100ms
         sense gap: length in 0m..5m {sense}
         start when gap >= 1m
         reflex back {{ gap += 10cm }}
         action walk(v: speed in -1m/s..1m/s) requires gap - v * tick >= {room} {{ gap -= v * tick }}
         fallback back
         invariant far {{ assert gap >= 50cm }} }}"
    )
}

#[test]
fn a_promise_leaves_room_for_the_error_of_a_sensor() {
    for (sense, enough, too_little) in [
        ("drift 3cm", "53cm", "52cm"),
        ("give or take 2cm drift 3cm", "55cm", "54cm"),
        ("give or take (1cm + 1cm) drift 3cm", "55cm", "54cm"),
        ("give or take 0cm drift 3cm", "53cm", "52cm"),
        ("give or take 2cm drift up 1m down 3cm", "55cm", "54cm"),
    ] {
        let report = check(&unsure(sense, enough));
        assert!(report.is_proved(), "{sense}: {:?}", report.diagnostics);
        let text = messages(&unsure(sense, too_little));
        assert!(text.contains("cannot prove that `gap >= 50cm` holds after `walk`"), "{sense}: {text}");
        assert_eq!(text.contains("gap is read as"), too_little == "54cm", "{text}");
    }
    // What is worked out from a reading is as wrong as the reading, and effects change what is there.
    let proved = |lines: &str| {
        check(&tiny(&format!(
            "sense x: ratio in 0..100 give or take 2 drift 0 var seen: ratio in 0..100 = 0 start when x >= 50 {lines}"
        )))
        .is_proved()
    };
    assert!(proved("action note { seen = x } invariant i { assert seen <= x + 2 }"));
    assert!(!proved("action note { seen = x } invariant i { assert seen <= x + 1 }"));
    assert!(!proved("action note { seen = x } invariant i { assert seen >= x - 1 when seen > 0 }"));
    assert!(proved("action halve { x -= x / 2 } invariant i { assert x >= 0 }"));
    // Half of a reading that is 2 too much is 1 too much.
    assert!(proved("action halve requires x >= 50 { x -= x / 2 } invariant i { assert x >= 23 }"));
    assert!(!proved("action halve requires x >= 50 { x -= x / 2 } invariant i { assert x >= 24 }"));
}

#[test]
fn a_start_condition_and_a_fallback_use_the_reading() {
    let start = |least: u32| check(&tiny(&format!(
        "sense x: ratio in 0..100 give or take 2 drift 0 start when x >= {least} invariant i {{ assert x >= 50 }}"
    )));
    assert!(start(52).is_proved(), "{:?}", start(52).diagnostics);
    assert!(!start(51).is_proved());
    // Both reflexes see the same reading, so there is always one that fits.
    let order = |first: &str| {
        format!("agent A {{ state: observed.seeing intent: aligned.careful
           sense x: ratio in 0..100 give or take 2 drift 1
           start when x >= 40
           reflex up requires x <= {first} {{ x += 5 }}
           reflex down requires x >= 30 {{ x -= 5 }}
           fallback up else down
           invariant i {{ assert x >= 20 }} }}")
    };
    assert!(check(&order("30")).is_proved(), "{}", messages(&order("30")));
    let text = messages(&order("29"));
    assert!(text.contains("there are situations in which no fallback is allowed"), "{text}");
    // An invariant is about what is there, so it excludes less of what can be read.
    let alone = |least: u32| check(&order("30").replace("up requires x <= 30", "up requires x <= 0").replace("x >= 30 { x -= 5 }", &format!("x >= {least} {{}}")).replace("x >= 20", "x >= 0"));
    assert!(!alone(1).is_proved());
}

#[test]
fn mistakes_with_errors_are_explained() {
    for (sense, expected) in [
        ("give or take -2cm drift 3cm", "how far a reading can be off is a size, so it cannot be negative"),
        ("give or take 2kg drift 3cm", "expected length, found mass"),
        ("give or take gap drift 3cm", "gap"),
        ("give 2cm drift 3cm", "expected `or`"),
        ("give or 2cm drift 3cm", "expected `take`"),
        ("drift 3cm give or take 2cm", "write how far a reading can be off before the `drift`"),
        ("give or take 2cm give or take 2cm drift 3cm", "said once"),
    ] {
        let text = messages(&unsure(sense, "60cm"));
        assert!(text.contains(expected), "{sense}: expected `{expected}` in:\n{text}");
    }
    let text = messages(&tiny("var x: ratio in 0..5 give or take 1 = 0"));
    assert!(text.contains("found `give`"), "{text}");
}

fn mistakes_about(sense: &str) -> String {
    messages(&format!(
        "agent A {{ state: observed.seeing intent: aligned.careful tick: 100ms
           sense gap: length in 0m..5m {sense}
           start when gap >= 1m
           reflex back {{ gap += 10cm }}
           action walk(v: speed in -1m/s..1m/s) requires gap - v * tick >= 53cm {{ gap -= v * tick }}
           fallback back
           invariant far {{ assert gap >= 50cm }} }}"
    ))
}

#[test]
fn a_sensor_can_be_late() {
    // The runtime asks for everything that can be there, so the proof needs no more room.
    for sense in ["late 300ms drift 3cm", "give or take 2cm late 300ms drift 3cm", "late 0s drift 3cm", "late 3 * tick drift 3cm"] {
        assert_eq!(mistakes_about(sense), "", "{sense}");
    }
    for (sense, expected) in [
        ("late 300ms drift 4cm", "cannot prove that `gap >= 50cm` holds after `walk`"),
        ("late -1s drift 3cm", "how late a sensor is cannot be negative"),
        ("late 3cm drift 3cm", "expected time, found length"),
        ("late 300ms give or take 2cm drift 3cm", "write how far a reading can be off before how late it is"),
        ("drift 3cm late 300ms", "write how long a sensor takes before the `drift`"),
        ("late 1s late 1s drift 3cm", "said once"),
    ] {
        let text = mistakes_about(sense);
        assert!(text.contains(expected), "{sense}: expected `{expected}` in:\n{text}");
    }
    let report = check(&tiny("sense x: ratio in 0..5 late 1s drift 1"));
    assert!(!report.is_proved() && messages(&tiny("sense x: ratio in 0..5 late 1s drift 1")).contains("say how long a tick is"));
    // Nobody reserved the word.
    assert!(check(&tiny("sense late: ratio in 0..5 late 0s drift 1")).is_proved());
    // An amount that follows from it would be a guess, but what the world does is not.
    let late = |line: &str| messages(&tiny(&format!("sense x: ratio in 0..5 late 0s drift 1 var seen: ratio in 0..9 = 0 {line}")));
    assert!(late("action note { seen = x }").contains("`x` is late, so nobody knows which number this is"));
    assert_eq!(late("action halve { x -= x / 2 }"), "");
}

/// If nobody knows which reflex is allowed, the last one runs, so it always has to be.
#[test]
fn the_last_fallback_is_for_what_nobody_knows() {
    let order = |late: &str, last: &str| {
        format!("agent A {{ state: observed.seeing intent: aligned.careful
           sense x: ratio in 0..100 {late} drift 1
           sense y: ratio in 0..100 drift 1
           start when x >= 40
           reflex up requires x <= 30 {{ x += 5 }}
           reflex down requires {last} {{ x -= 5 }}
           fallback up else down
           invariant i {{ assert x >= 20 }} }}")
    };
    assert!(check(&order("", "x >= 30")).is_proved());
    let text = messages(&order("late 0s", "x >= 30"));
    assert!(text.contains("there are situations in which no fallback is allowed") && text.contains("then the last one runs"), "{text}");
    // Conditions about other quantities still count.
    let other = order("late 0s", "y >= 30 and x >= 0").replace("x <= 30", "y <= 30").replace("x -= 5", "").replace("late 0s drift 1", "late 0s drift 0");
    assert!(check(&other).is_proved(), "{}", messages(&other));
}

/// An agent that only its fallback can get stuck still gets the warning.
#[test]
fn an_agent_with_errors_can_get_stuck() {
    let stuck = |error: &str| format!("agent A {{ state: observed.seeing intent: aligned.careful
        sense x: ratio in 0..100 {error} drift 0
        start when x >= 50
        action down requires x >= 20 {{ x -= 10 }}
        action more requires x >= 30 {{ x += 10 }}
        reflex wait {{}}
        fallback wait }}");
    assert!(messages(&stuck("")).contains("can get stuck"), "{}", messages(&stuck("")));
    assert!(messages(&stuck("give or take 2")).contains("can get stuck"), "{}", messages(&stuck("give or take 2")));
}

#[test]
fn a_reflex_can_ask_for_a_reading() {
    let asks = |line: &str| tiny(&format!("sense x: ratio in 0..5 drift 1 var seen: ratio in 0..5 = 0 {line}"));
    for line in [
        "reflex firm requires x is sensed {} reflex keep {} fallback firm else keep",
        "reflex firm requires x >= 1 and x is sensed and x <= 4 {} reflex keep {} fallback firm else keep",
        "reflex firm requires everything is sensed {} reflex keep {} fallback firm else keep",
    ] {
        let text = messages(&asks(line));
        assert!(check(&asks(line)).is_proved() && text.is_empty(), "{line}: {text}");
    }
    for (line, expected) in [
        ("reflex firm requires seen is sensed {} reflex keep {} fallback firm else keep", "`seen` is a `var`, so its value is always there"),
        ("reflex firm requires z is sensed {} reflex keep {} fallback firm else keep", "unknown name `z`"),
        ("reflex firm requires x + 1 is sensed {} reflex keep {} fallback firm else keep", "ask about one reading at a time"),
        ("reflex firm requires x is sensed {} fallback firm", "nothing says what happens otherwise"),
        ("action go requires x is sensed {}", "An `action` never runs while a reading is missing"),
        ("invariant i { assert x is sensed }", "can only stand in the `requires` of a `reflex`"),
        ("guard x is sensed", "can only stand in the `requires` of a `reflex`"),
        // It adds nothing to what is known in a proof.
        ("reflex firm requires everything is sensed { seen += 1 } reflex keep {} fallback firm else keep", "cannot prove that `seen <= 5`"),
    ] {
        let text = messages(&asks(line));
        assert!(text.contains(expected), "{line}: expected `{expected}` in:\n{text}");
    }
}

/// None of the new words is reserved.
#[test]
fn give_take_and_everything_are_still_names() {
    let src = "const take = 1
        agent A { state: observed.seeing intent: aligned.careful
          sense give: ratio in 0..take give or take take drift take
          sense everything: ratio in 0..5 drift 1
          var sensed: ratio in 0..5 = 0
          reflex or requires everything is sensed and sensed >= 0 {}
          reflex keep {}
          fallback or else keep }";
    let report = check(src);
    assert!(report.is_proved(), "{}", messages(src));
    let asked = &report.program.unwrap().agents[0].actions[0].requires;
    assert!(asked.iter().all(|c| c.sensed != Some(muni_compiler::model::Sensed::Everything)), "{asked:?}");
}
