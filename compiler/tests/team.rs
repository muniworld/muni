//! Invariants over several agents that act at the same time.

use muni_compiler::check;

const GARAGE: &str = include_str!("../../examples/garage.muni");

/// Two carts in a corridor that come closer or move apart, each on its own.
fn corridor(assumed: &str, margin: &str, link: &str) -> String {
    format!(
        r#"agent Cart {{
  state: observed.seeing
  intent: aligned.careful
  sense gap: length in 0m..10m drift {assumed}
  start when gap >= 2m
  reflex back {{ gap += 0.1m }}
  action near(by: length in 0m..0.3m) requires gap >= {margin} {{ gap -= by }}
  fallback back
}}
team Corridor {{
  agent left: Cart
  agent right: Cart
  {link}
  invariant apart {{ assert left.gap >= 1m }}
}}"#
    )
}

const LINK: &str = "link left.gap = right.gap drift 0.1m";

fn errors(source: &str) -> String {
    check(source).diagnostics.iter().map(|d| d.render("test", source)).collect()
}

#[test]
fn members_that_leave_room_for_each_other_are_proved() {
    let report = check(GARAGE);
    assert!(report.is_proved(), "{}", errors(GARAGE));
    // Six actions each way: 5 of the left with 5 of the right, and the start.
    let fuse = report.proofs.iter().filter(|p| p.claim.contains("left.draw + right.draw <= 24A")).count();
    assert_eq!(fuse, 1 + 4 * 4);

    let good = corridor("0.4m", "1.7m", LINK);
    assert!(check(&good).is_proved(), "{}", errors(&good));
}

#[test]
fn acting_at_the_same_time_is_considered() {
    // There is room for one of them, but not for both.
    let e = errors(&GARAGE.replace("neighbor.draw <= 20A and draw + by", "neighbor.draw <= 22A and draw + by"));
    assert!(e.contains("cannot prove that `left.draw + right.draw <= 24A` holds after `left.speed_up + right.speed_up`"), "{e}");
    assert!(e.contains("act in the same tick") && e.contains("left.by = "), "{e}");
    let e = errors(&corridor("0.4m", "1.6m", LINK));
    assert!(e.contains("holds after `left.near + right.near`"), "{e}");
}

#[test]
fn what_a_member_assumes_about_the_others_is_proved() {
    // The other cart moves by 0.3m and the floor by 0.1m, which is more than 0.3m.
    let e = errors(&corridor("0.3m", "1.7m", LINK));
    assert!(e.contains("cannot prove that `left.gap falls by at most 0.3m` holds after `right.near`"), "{e}");
    assert!(e.contains("give `gap` a larger `drift` in `Cart`"), "{e}");
    // The same for a value that one of them owns.
    let e = errors(&GARAGE.replace("sense neighbor.draw: current in 0A..16A", "sense neighbor.draw: current in 0A..16A drift 2A"));
    assert!(e.contains("`left.draw falls by at most 2A` holds after `left.pause`"), "{e}");
}

/// A direction without a limit is not a promise that the others keep, and not one that
/// a member can rely on.
#[test]
fn a_link_can_have_a_direction() {
    let one_way = "link left.gap = right.gap drift down 0.1m";
    let good = corridor("down 0.4m", "1.7m", one_way);
    assert!(check(&good).is_proved(), "{}", errors(&good));
    // The others keep the limit that is named, and nobody asks about the other one.
    let good = corridor("down 0.4m", "1.7m", LINK);
    assert!(check(&good).is_proved(), "{}", errors(&good));
    let e = errors(&corridor("down 0.3m", "1.7m", one_way));
    assert!(e.contains("cannot prove that `left.gap falls by at most 0.3m` holds after `right.near`"), "{e}");
    assert!(e.contains("give `gap` a larger `drift` in `Cart`") && !e.contains("rises by at most"), "{e}");
    let e = errors(&corridor("0.4m", "1.7m", one_way));
    assert!(e.contains("cannot prove that `left.gap rises by at most 0.4m`"), "{e}");
    assert!(e.contains("nothing limits how far `left.gap` can rise"), "{e}");
    let e = errors(&corridor("0.4m", "1.7m", "link left.gap = right.gap drift up 0.1m"));
    assert!(e.contains("cannot prove that `left.gap falls by at most 0.4m`"), "{e}");
}

/// `link` is not reserved, so it could be taken for the size after a direction.
#[test]
fn a_link_can_follow_a_constant_with_the_name_of_a_direction() {
    let src = format!("const up = 0.1m\n{}", corridor("0.4m", "1.7m", "link left.gap = right.gap drift up\n  link left.mood = right.mood drift 0"));
    let src = src.replace("  start when", "  sense mood: ratio in 0..1 drift 0\n  start when");
    assert!(check(&src).is_proved(), "{}", errors(&src));
}

#[test]
fn mistakes_are_explained() {
    for (change, wanted) in [
        (("agent left: Charger", "agent left: Chrger"), "did you mean `Charger`?"),
        (("agent left: Charger", "agent right: Charger"), "`right` is defined twice"),
        (("= right.draw", "= rigt.draw"), "did you mean `right`?"),
        (("= right.draw", "= right.drw"), "did you mean `right.draw`?"),
        (("= right.draw", "= right"), "write the member first"),
        (("= right.draw", "= right.draw drift 1A"), "so it has no `drift`"),
        (("= right.draw", "= right.driver.hurry"), "expected current"),
        (("link left.neighbor.draw =", "link left.draw ="), "linked twice"),
        (("<= 24A", "<= 24kg"), "expected current"),
        (("var draw: current in 0A..16A", "var draw: current in 0A..17A"), "can leave the range of"),
        (("left.draw + right.draw <= 24A", "left.draw + rght.draw <= 24A"), "did you mean `right.draw`?"),
        (("team Garage", "team Charger"), "`Charger` is defined twice"),
    ] {
        let source = GARAGE.replacen(change.0, change.1, 1);
        assert_ne!(source, GARAGE, "{change:?}");
        let e = errors(&source);
        assert!(e.contains(wanted), "{change:?}: {e}");
    }
    for (link, wanted) in [
        ("link left.gap = right.gap", "how far can this move by itself"),
        ("link left.gap = right.gap drift 0m - 1m", "cannot be negative"),
        ("link left.gap = left.gap drift 0m", "is linked to itself"),
        ("", "unknown name"),
    ] {
        let e = errors(&corridor("0.4m", "1.7m", link).replace("assert left.gap >= 1m", if link.is_empty() { "assert gap >= 1m" } else { "assert left.gap >= 1m" }));
        assert!(e.contains(wanted), "{link}: {e}");
    }
    let empty = "agent A { state: observed.seeing intent: aligned.careful reflex stop {} fallback stop } team T { }";
    assert!(errors(empty).contains("a team needs members"));
    let apart = GARAGE.replace("var draw: current in 0A..16A = 0A", "var draw: current in 0A..16A = 0A\n  start when neighbor.draw >= 1A");
    assert!(errors(&apart).contains("this team can never start"), "{}", errors(&apart));
}

#[test]
fn large_teams_are_refused_and_not_guessed() {
    let members: String = (0..9).map(|i| format!("agent m{i}: Charger\n")).collect();
    let sum: Vec<String> = (0..9).map(|i| format!("m{i}.draw")).collect();
    let team = format!("team Garage {{ {members} invariant fuse {{ assert {} <= 150A }} }}", sum.join(" + "));
    let source = format!("{}{team}", &GARAGE[..GARAGE.find("team Garage").unwrap()]);
    assert!(errors(&source).contains("not proved: this proof is too large"), "{}", errors(&source));
}

#[test]
fn a_team_can_look_back() {
    let with = |claim: &str| GARAGE.replacen("assert left.draw + right.draw <= 24A", &format!("assert left.draw + right.draw <= 24A\n    assert {claim}"), 1);
    let sum = "left.draw + right.draw - last left.draw - last right.draw";
    let rises = |by: &str| errors(&with(&format!("{sum} <= {by}")));
    // Alone a charger adds less than both of them together.
    let most = (1..=32).find(|n| rises(&format!("{n}A")).is_empty()).expect("some number is enough");
    let alone = (1..=32).find(|n| errors(&with(&format!("left.draw - last left.draw <= {n}A"))).is_empty()).unwrap();
    assert!(alone < most, "{alone} {most}");
    assert!(rises(&format!("{}A", most - 1)).contains("cannot prove"));
}

/// All members of a link get the same reading, so they have to agree how far it can be off.
#[test]
fn a_linked_sensor_can_be_off() {
    let off = |error: &str, margin: &str| corridor("0.5m", margin, LINK).replace("0m..10m drift", &format!("0m..10m {error} drift"));
    // Both near by 0.3m, the floor by 0.1m, and a metre has to be left.
    assert!(check(&off("", "1.7m")).is_proved());
    assert!(!check(&off("give or take 0.2m", "1.8m")).is_proved());
    assert!(check(&off("give or take 0.2m", "1.9m")).is_proved(), "{}", errors(&off("give or take 0.2m", "1.9m")));

    let two = off("give or take 0.2m", "1.9m");
    let other = &two[..two.find("team").unwrap()];
    let two = format!("{}{}", other.replace("agent Cart", "agent Other").replace("take 0.2m", "take 0.1m"), two.replace("right: Cart", "right: Other"));
    assert!(errors(&two).contains("write the same `give or take` in each agent"), "{}", errors(&two));
    let late = two.replace("take 0.1m", "take 0.2m").replacen("take 0.2m", "take 0.2m late 0s", 1);
    assert!(errors(&late).contains("are not equally late"), "{}", errors(&late));
    // What a member owns is known exactly, even if the other one only reads it.
    let garage = GARAGE.replace("sense neighbor.draw: current in 0A..16A", "sense neighbor.draw: current in 0A..16A give or take 1A");
    assert_ne!(garage, GARAGE);
    assert!(!errors(&garage).contains("different amounts"), "{}", errors(&garage));
}
