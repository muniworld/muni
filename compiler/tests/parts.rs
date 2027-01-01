use muni_compiler::library::{entries, module, MODULES};
use muni_compiler::{check, parser, Severity};

const HEAD: &str = "agent A { state: observed.seeing intent: aligned.careful tick: 100ms";

fn agent(body: &str) -> String {
    format!("{HEAD}\n{body}\n}}")
}
fn messages(src: &str) -> String {
    check(src).diagnostics.iter().map(|d| d.render("t.muni", src)).collect()
}
#[track_caller]
fn accepts(src: &str) {
    let r = check(src);
    assert!(r.is_proved() && r.diagnostics.is_empty(), "{src}\n{}", messages(src));
}
#[track_caller]
fn rejects(src: &str, expected: &str) {
    assert!(!check(src).is_proved(), "accepted: {src}");
    let text = messages(src);
    assert!(text.contains(expected), "expected `{expected}` in:\n{text}");
}

#[test]
fn the_library_is_well_formed() {
    for (name, src) in MODULES {
        let file = parser::parse(src).unwrap_or_else(|e| panic!("{}", e[0].render(name, src)));
        assert!(file.agents.is_empty() && file.consts.is_empty() && !file.parts.is_empty());
        assert_eq!(module(name).unwrap().len(), file.parts.len());
    }
    let doc = include_str!("../../spec/standard-library.md");
    for e in entries() {
        assert!(!e.about.is_empty(), "{} has no description", e.path);
        assert!(e.source.starts_with("//") && e.source.ends_with('}'), "{}", e.source);
        assert!(doc.contains(&format!("`{}`", e.path)), "{} is not documented", e.path);
    }
}

#[test]
fn every_part_works_and_they_work_together() {
    let space = "use std.space.keep_distance(other = human)\n";
    let alone = [
        "use std.space.keep_distance(other = human)",
        "use std.motion.soft_arm fallback relax",
        "use std.climate.keep_warm(room = office)",
        "use std.energy.keep_charge(battery = home)",
        "use std.water.keep_level(tank = cistern)",
        "use std.touch.soft_hold fallback let_go",
        "use std.signal.soft_light fallback dim",
    ];
    let with_space = [
        "use std.space.approach(other = human)",
        "use std.people.notice_stress(other = human)",
        "use std.motion.slow_near(other = human)",
        "use std.motion.soft_arm",
        "use std.touch.soft_hold",
        "use std.signal.soft_light",
    ];
    for a in alone {
        accepts(&agent(a));
    }
    // Every combination of the parts that go with keeping a distance.
    for mask in 0..1 << with_space.len() {
        let chosen: Vec<&str> = (0..with_space.len()).filter(|i| mask >> i & 1 == 1).map(|i| with_space[i]).collect();
        accepts(&agent(&format!("{space}{}", chosen.join("\n"))));
    }
    // A part that is missing from both lists would not be tested.
    for e in entries() {
        assert!(alone.iter().chain(&with_space).any(|u| u.contains(&e.path)), "{} is not tested", e.path);
    }
}

/// Whatever numbers are given, a part is proved or explains which number is
/// impossible. It must never fail in the middle of a proof.
#[test]
fn parts_are_proved_for_any_sensible_numbers() {
    let mut proved = 0;
    for nearest in ["0m", "35cm", "2m", "4.9m"] {
        for speed in ["0m/s", "0.1m/s", "1.5m/s", "7m/s"] {
            for stride in ["1cm", "0.4m", "1m"] {
                for tick in ["10ms", "100ms", "1s"] {
                    let same = format!("other = human, nearest = {nearest}, closing_speed = {speed}, stride = {stride}");
                    let src = agent(&format!(
                        "use std.space.keep_distance({same}) use std.space.approach({same})
                         use std.motion.slow_near(other = human, closing_speed = {speed})"
                    ))
                    .replace("100ms", tick);
                    let r = check(&src);
                    proved += u32::from(r.is_proved());
                    for d in r.diagnostics.iter().filter(|d| d.severity == Severity::Error) {
                        assert!(d.message.contains("this range is empty"), "{}\n{src}", d.message);
                    }
                }
            }
        }
    }
    assert!(proved > 80, "only {proved} were proved");
}

#[test]
fn a_part_means_the_same_as_its_lines_written_by_hand() {
    let part = "part p(who: name, least: length, by: length = 3 * least / 10) {
        sense gap(self, who): length in 0m..5m drift 0.1m
        start when gap(self, who) >= least
        reflex back { gap(self, who) += by }
        action near(x: length in 0m..by) requires gap(self, who) >= least + by + 0.1m { gap(self, who) -= x }
        fallback back
        invariant safe { assert gap(self, who) >= least }
      }";
    let used = format!("{part} {}", agent("use p(who = human, least = 1m)"));
    let by_hand = agent(
        "sense gap(self, human): length in 0m..5m drift 0.1m
         start when gap(self, human) >= 1m
         reflex back { gap(self, human) += 0.3m }
         action near(x: length in 0m..0.3m) requires gap(self, human) >= 1m + 0.3m + 0.1m { gap(self, human) -= x }
         fallback back
         invariant safe { assert gap(self, human) >= 1m }",
    );
    let (a, b) = (check(&used), check(&by_hand));
    assert!(a.is_proved() && b.is_proved(), "{}{}", messages(&used), messages(&by_hand));
    let show = |r: &muni_compiler::Report| r.proofs.iter().map(|p| format!("{} {:?}", p.claim, p.problem)).collect::<Vec<_>>();
    assert_eq!(show(&a), show(&b));
}

#[test]
fn a_part_cannot_weaken_a_proof() {
    // The numbers of two parts do not fit together, so the whole is rejected.
    let src = agent(
        "use std.space.keep_distance(other = human, nearest = 1m)
         use std.space.approach(other = human, nearest = 0.5m)",
    );
    rejects(&src, "cannot prove that `distance(self, human) >= 1m` holds after `come_closer`");
    rejects(&src, "this is inside `std.space.keep_distance`");
    // Your own lines are checked against the promises of a part.
    let lunge = "action lunge requires distance(self, human) >= 1m { distance(self, human) -= 0.5m }";
    rejects(&agent(&format!("use std.space.keep_distance(other = human) {lunge}")), "holds after `lunge`");
    // A message about a part in the file points at the part.
    let own = "part bad { var x: ratio in 0..1 = 0 reflex r { x = 2 } fallback r }";
    rejects(&format!("{own} {}", agent("use bad")), "`bad` as used by `A`");
}

#[test]
fn guards_hold_back_actions_that_ignore_them() {
    let base = "sense gap: length in 0m..5m drift 0.1m start when gap >= 1m
        reflex back { gap += 0.2m } fallback back action rest {}
        invariant safe { assert gap >= 1m }";
    rejects(&agent(base), "holds after `rest`");
    accepts(&agent(&format!("{base} guard gap >= 1.1m")));
    rejects(&agent(&format!("{base} guard gap >= 1.09m")), "holds after `rest`");
    // An action that changes the quantity has to look after itself.
    rejects(&agent(&format!("{base} guard gap >= 1.1m action near {{ gap -= 0.1m }}")), "holds after `near`");
    rejects(&agent(&format!("{base} guard 1m >= 0m")), "something that can change");
}

#[test]
fn several_fallbacks_are_joined() {
    let two = "var a: ratio in 0..1 = 0 var b: ratio in 0..1 = 0 reflex x { a = 0 } reflex y { b = 0 } fallback x fallback y";
    accepts(&agent(two));
    let program = check(&agent(two)).program.unwrap();
    let f = &program.agents[0].actions[program.agents[0].fallback.together[0]];
    assert_eq!((f.name.as_str(), f.effects.len()), ("x and y", 2));
    rejects(&agent(&two.replace("b = 0 }", "a = 1 }")), "`x` and `y` both change `a`");
    rejects(&agent(&two.replace("fallback y", "fallback x")), "`x` is defined twice");
}

#[test]
fn every_fallback_line_picks_for_itself() {
    let lines = "sense x: ratio in 0..1 var a: ratio in 0..1 = 0 var b: ratio in 0..1 = 0
        reflex a0 requires x < 0.5 { a = 0 } reflex a1 { a = 1 }
        reflex b0 requires x < 0.2 { b = 0 } reflex b1 requires x < 0.7 { b = 0.5 } reflex b2 { b = 1 }
        fallback a0 else a1 fallback b0 else b1 else b2";
    accepts(&agent(lines));
    let program = check(&agent(lines)).program.unwrap();
    let a = &program.agents[0];
    let names: Vec<&str> = a.fallback.together.iter().map(|i| a.actions[*i].name.as_str()).collect();
    assert_eq!(names, ["a0 and b0", "a0 and b1", "a0 and b2", "a1 and b0", "a1 and b1", "a1 and b2"]);
    // Every reflex of one line runs with every reflex of the other.
    rejects(&agent(&lines.replace("b2 { b = 1 }", "b2 { a = 1 }")), "`a0` and `b2` both change `a`");
    rejects(&agent(&lines.replace("b2 {", "b2 requires x < 0.9 {")), "no fallback is allowed");
    let both = "invariant s { assert a + b <= 1.9 }";
    rejects(&agent(&format!("{lines} {both}")), "holds after `a1 and b2`");
    // The conditions of all lines are known when they run together.
    let needs = "sense gap: length in 0m..5m drift 0.1m start when gap >= 2m and gap <= 3m
        var light: ratio in 0..1 = 0
        reflex off { light = 0 }
        reflex far requires gap < 2.5m { gap += 0.2m } reflex near requires gap >= 2.5m { gap -= 0.2m }
        fallback off fallback far else near
        guard gap >= 2.1m and gap <= 2.9m
        invariant between { assert gap >= 2m assert gap <= 3m }";
    accepts(&agent(needs));
    let many: String = (0..7).map(|i| format!("var v{i}: ratio in 0..1 = 0 reflex p{i} requires v{i} < 1 {{ v{i} = 0 }} reflex q{i} {{ v{i} = 0 }} fallback p{i} else q{i}\n")).collect();
    rejects(&agent(&many), "in more than 100 ways");
}

#[test]
fn the_fallback_is_not_guarded_whatever_its_order() {
    let lines = "sense gap: length in 0m..5m drift 0.1m start when gap >= 1m
        var light: ratio in 0..1 = 0
        reflex far { gap += 0.2m }
        reflex dim requires light >= 0.5 { light = 0 } reflex dark { light = 0 }
        fallback far fallback dim else dark
        guard gap >= 1.1m
        invariant safe { assert gap >= 1m }";
    accepts(&agent(lines));
}

#[test]
fn mistakes_are_explained() {
    rejects(&agent("use std.space.keep_distanc(other = human)"), "did you mean `std.space.keep_distance`");
    rejects(&agent("use std.spcae.keep_distance(other = human)"), "did you mean `std.space.keep_distance`");
    rejects(&agent("use std.space.keep_distance(other = human, nearset = 1m)"), "did you mean `nearest`");
    rejects(&agent("use std.space.keep_distance(other = human, other = dog)"), "given twice");
    rejects(&agent("use std.space.keep_distance"), "needs `other`");
    rejects(&agent("use std.space.keep_distance(other = 3m)"), "must be a name");
    rejects(&agent("use std.space.keep_distance(other = human, nearest = 1N)"), "expected length, found force");
    rejects(&agent("use std.space.keep_distance(other = human)").replace("tick: 100ms", ""), "as in `tick: 100ms`");
    rejects(&agent("use std.people.notice_stress(other = human) reflex r {} fallback r"), "unknown action `give_space`");
    rejects(&agent("use std.touch.soft_hold use std.touch.soft_hold fallback let_go"), "`grip.force` is defined twice");
    let twice = "part p {} part p {}";
    rejects(&format!("{twice} {}", agent("use p reflex r {} fallback r")), "`p` is defined twice");
    rejects(&format!("part p {{ use q }} {}", agent("")), "a part cannot contain `use`");
    rejects(&format!("part p {{ intent: aligned.gentle }} {}", agent("")), "a part cannot contain `intent`");
    rejects(&format!("part p(x: lenth) {{}} {}", agent("use p(x = 1m)")), "unknown type `lenth`");
    let clash = "part p(x: ratio) { action a(x: ratio in 0..1) {} }";
    rejects(&format!("{clash} {}", agent("use p(x = 1)")), "`x` is defined twice");
}

#[test]
fn a_part_can_limit_one_direction() {
    let src = |drift: &str| {
        format!(
            "part keep(speed: length = 0.1m, up: length = 0.2m) {{
               sense gap: length in 0m..5m drift {drift}
               start when gap >= 1m
               reflex back {{ gap += speed }}
               fallback back
               invariant safe {{ assert gap >= 1m }}
             }}
             agent A {{ state: observed.seeing intent: aligned.careful use keep(speed = 0.3m) }}"
        )
    };
    for (drift, good) in [("down speed", true), ("up 1m down speed", true), ("up", true), ("up up", false), ("down speed + 1cm", false)] {
        assert_eq!(check(&src(drift)).is_proved(), good, "{drift}: {:?}", check(&src(drift)).diagnostics);
    }
}

#[test]
fn a_part_can_look_back() {
    let src = |claim: &str| {
        format!(
            "part smooth(what: name, step: force = 2N) {{
               var what.push: force in 0N..10N = 0N
               action more(by: force in 0N..step) requires what.push <= 10N - step {{ what.push += by }}
               reflex rest {{ what.push = 0N }} fallback rest
               invariant even {{ assert {claim} }}
             }}
             agent A {{ state: observed.seeing intent: aligned.careful use smooth(what = arm) }}"
        )
    };
    accepts(&src("what.push - last what.push <= step"));
    rejects(&src("what.push - last what.push <= step / 2"), "cannot prove that `arm.push - last arm.push <= ");
    // A parameter is a number, also if something in the agent has the same name.
    rejects(&src("what.push <= last step"), "`2N` never changes, so it has no earlier value");
}
