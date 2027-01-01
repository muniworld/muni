"""Plants mistakes in the code that Muni's promises depend on, one at a time, and
checks that the tests notice each of them. A test suite that passes says little
until it is known to fail when it should.

    python3 planted/planted.py            every mistake
    python3 planted/planted.py kernel     those with this word in their name
    python3 planted/planted.py 2/4        the second of four equal shares

It works on copies in a temporary folder and never changes the repository. If the
code has changed so that a mistake no longer fits, it says so and fails: update the
mistake here.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MODEL = "compiler/src/model.rs"
KERNEL = "compiler/src/proof/kernel.rs"
PROOF = "compiler/src/proof/mod.rs"
TEAM = "compiler/src/proof/team.rs"
WAVES = "compiler/src/waves.rs"
RUN = "runtime/src/executor.rs"
RUN_TEAM = "runtime/src/team.rs"

# A name, a file, the text to replace (once), and the mistake to put there.
MISTAKES = [
    ("kernel: a multiplier of zero makes a sum strict", KERNEL, "k.is_pos() && atom.rel", "atom.rel"),
    ("kernel: negative multipliers are fine", KERNEL, "k.is_neg() && atom.rel != Rel::Eq", "false"),
    ("kernel: variables may be left over", KERNEL, "sum.is_constant() && false_sum", "false_sum"),
    ("kernel: the first case is skipped", KERNEL, "split.cases.iter().zip(cases)", "split.cases.iter().zip(cases).skip(1)"),
    ("kernel: the number of cases is not checked", KERNEL, "split.cases.len() != cases.len()", "false"),
    ("kernel: cases stay in the list", KERNEL, "atoms.truncate(before);", "let _ = before;"),
    ("proof: drift is ignored", PROOF, "moved.add(&drifting(i, d, p)?)?;\n", "{ let _ = drifting(i, d, p)?; moved };\n"),
    ("proof: drift only goes up", PROOF, "&Lin::constant(down.neg()))?", "&Lin::constant(down.sub(down)?))?"),
    ("proof: drift only goes down", PROOF, "Atom::ge(&Lin::constant(up), v)?", "Atom::ge(&Lin::constant(up.sub(up)?), v)?"),
    ("proof: without a limit it never falls", PROOF, "if let Some(down) = d.down {", "if let Some(down) = d.down.or(Some(Rat::ZERO)) {"),
    ("proof: without a limit it never rises", PROOF, "if let Some(up) = d.up {", "if let Some(up) = d.up.or(Some(Rat::ZERO)) {"),
    ("proof: one direction that stands still is enough", PROOF, "d.up.is_some_and(|d| d.is_zero()) && d.down.is_some_and(|d| d.is_zero())", "d.up.is_some_and(|d| d.is_zero()) || d.down.is_some_and(|d| d.is_zero())"),
    ("proof: the directions are mixed up", MODEL, "Ok(Drift { up: size(&d.up)?, down: size(&d.down)? })", "Ok(Drift { up: size(&d.down)?, down: size(&d.up)? })"),
    ("proof: no sensor reaches its lower end", PROOF, "                vec![Atom::eq(&next, &lo)?, Atom::ge(&lo, &raw)?],\n", ""),
    ("proof: no sensor reaches its upper end", PROOF, "                vec![Atom::eq(&next, &hi)?, Atom::ge(&raw, &hi)?],\n", ""),
    ("proof: a sensor without drift stands still", PROOF, "            p.atoms.push(Atom::ge(&next, &lo)?);\n            p.atoms.push(Atom::ge(&hi, &next)?);\n", "            p.atoms.push(Atom::eq(&next, &moved)?);\n"),
    ("proof: the range of a var is assumed at the start", PROOF, "ranges(agent, Var::Now, true)?, splits", "ranges(agent, Var::Now, false)?, splits"),
    ("proof: only the first `when` counts", PROOF, "for w in &a.when {", "for w in a.when.iter().take(1) {"),
    ("proof: the upper end of a parameter is not considered", PROOF, "&Lin::constant(p.hi), &v)?", "&Lin::constant(p.lo), &v)?"),
    ("proof: the lower range of a var is not proved", PROOF, '            out.push((i, format!("{} >= {}", q.name, q.dim.show(lo)), q.span, low));\n', "            let _ = low;\n"),
    ("proof: only the first claim about an invariant counts", PROOF, "(a.when.iter().chain([&a.claim]))", "a.when.iter().chain([&a.claim]).take(1)"),
    ("last: it means the value now", PROOF, "        Var::Now(i) => Var::Next(i),\n        Var::Last(i) => Var::Now(i),\n", "        Var::Now(i) | Var::Last(i) => Var::Next(i),\n"),
    ("last: what was true before counts as true now", PROOF, "any(looks_back) {\n        return Some(());\n    }\n", "any(looks_back) {\n        let now = |c: &Condition| c.rename(at_start);\n        return assume(&Assert { claim: now(&a.claim)?, when: a.when.iter().map(now).collect::<Option<_>>()?, ..a.clone() }, p);\n    }\n"),
    ("last: the runtime never updates it", RUN, "        self.last.clone_from(&self.now);\n", ""),
    ("last: the runtime takes the value now", RUN, "Var::Last(i) => last.values[i],", "Var::Last(i) => now.values[i],"),
    ("last: at the start, `last x` pushes `x` out of a claim", "compiler/src/linear.rs", "sum.add_scaled(*c, &Lin::var(f(*v)))", "{ let mut sum: Lin = sum; sum.terms.insert(f(*v), *c); Some(sum) }"),
    ("last: the runtime of a team never updates it", RUN_TEAM, "        self.last = joint;\n", ""),
    ("drift: a limit applies in every situation", PROOF, "        for w in &l.when {\n", "        for w in l.when.iter().take(0) {\n"),
    ("drift: only the first condition of a limit counts", PROOF, "        for w in &l.when {\n", "        for w in l.when.iter().take(1) {\n"),
    ("drift: the limits of a member are not checked", TEAM, "for l in &seen.limits {", "for l in seen.limits.iter().take(0) {"),
    ("drift: the runtime ignores a limit that depends", RUN, "if applies {", "if applies && false {"),
    ("drift: the runtime applies a limit in every situation", RUN, "applies &= surely(&c.atom, now, now)?;", "let _ = surely(&c.atom, now, now)?;"),
    ("relation: it can contradict an action", PROOF, "relations_stay_possible(agent, action, &step, &agent.relations, diags, proofs)?;", ""),
    ("relation: it can contradict what a team does", TEAM, "for r in &joint.relations {", "for r in joint.relations.iter().take(0) {"),
    ("relation: at the end of a range it is not checked", PROOF, "transition(agent, action, &mut after, |q| about.contains(&q), false)?;", "transition(agent, action, &mut after, |q| about.contains(&q), false)?;\n        after.splits.last_mut()?.cases.truncate(1);"),
    ("relation: it is about a `var`", MODEL, "matches!(self.quantities[*i].kind, Kind::Var { .. }) => Some(&self", "matches!(self.quantities[*i].kind, Kind::Var { .. }) && false => Some(&self"),
    ("relation: only some of those who act count in a team", TEAM, "related(&team.joint, mentioned(a));\n    let movers = movers_of(team, agents, &about);", "related(&team.joint, mentioned(a));\n    let movers = movers_of(team, agents, &mentioned(a));"),
    ("relation: the runtime does not check it", RUN, "&& !kept(r, &self.last, &self.now)", "&& false"),
    ("relation: the runtime starts without it", RUN, "agent.relations.iter().find(|r| !kept(r, &now, &now))", "agent.relations.iter().find(|_| false)"),
    ("size: a cosine is rounded to the easy side", WAVES, "if up { (scaled + 1e-3).ceil() }", "if up { (scaled - 1e-3).floor() }"),
    ("size: the largest cosine of a range is not looked for", WAVES, "if a.checked_cmp(b)?.is_ge() { a } else { b }", "if a.checked_cmp(b)?.is_ge() { b } else { a }"),
    ("size: a phase inside of a range does not count", WAVES, "if start.is_zero() || end.checked_cmp(Rat::int(FULL))?.is_ge() {", "if start.is_zero() {"),
    ("size: waves that pull in any direction are looked at from one side", WAVES, "if turn > 0 && gap.checked_cmp(Rat::int(FULL / 2))?.is_ge() {", "if turn > 0 && gap.checked_cmp(Rat::int(FULL / 4))?.is_ge() {"),
    ("size: between two directions nothing is lost", MODEL, "limit.scale(waves::least(half)?)?", "limit.scale(waves::least(half.sub(half)?)?)?"),
    ("size: a phase that is not known does not count", MODEL, "None => Rat::ONE,\n                    Some((lo, hi))", "None => Rat::ZERO,\n                    Some((lo, hi))"),
    ("size: a strength can be negative", MODEL, "if lowest.0.is_neg() {", "if lowest.0.is_neg() && false {"),
    ("size: only the beginning of a sector counts", MODEL, "(lo.add(from)?, hi.add(to)?)", "(lo.add(from)?, hi.add(from)?)"),
    ("size: the last sector is missing", MODEL, "sectors.push((from, if last { hi } else { to }));", "if !last { sectors.push((from, to)); }"),
    ("size: the range of a phase is only its beginning", MODEL, "Some(Phase { at: at.lin, lo: Rat::ZERO, hi: width })", "Some(Phase { at: at.lin, lo: Rat::ZERO, hi: width.sub(width).unwrap_or(width) })"),
    ("size: it is not proved for all pieces", PROOF, "self.last.is_some_and(|o| self.done.contains(&o))", "self.last.is_some_and(|o| !self.done.insert(o))"),
    ("fallback: nobody proves that one is always allowed", PROOF, "if line.iter().any(|t| t.requires.is_empty()) {", "if !line.is_empty() {"),
    ("fallback: only the first condition can be false", PROOF, "for c in &turn.requires {", "for c in turn.requires.iter().take(1) {"),
    ("fallback: a reflex that runs together loses its conditions", MODEL, "a.requires.extend(b.requires.iter().cloned());", ""),
    ("fallback: the last one runs too early", MODEL, "turn.unwrap_or(line.len() - 1)", "turn.map_or(line.len() - 1, |_| line.len() - 1)"),
    ("fallback: the lines are mixed up", MODEL, "at * line.len() + turn", "at + turn"),
    ("fallback: a missing reading counts as the last one", RUN, "known(c) && certain(c, now, &[])", "{ let _ = known(c); certain(c, now, &[]) }"),
    ("fallback: a reading that cannot be counts as known", RUN, "reading.is_none_or(|v| q.range.is_some_and(|r| !within(v, r)))", "reading.is_none()"),
    ("team: only the first of those who act counts", TEAM, "movers.into_iter().collect() }", "movers.into_iter().take(1).collect() }"),
    ("team: what happens without the members is ignored", TEAM, "change = change.add(&drifting(link.joint, own, &mut p)?)?;", "let _ = own;"),
    ("team: falls are not checked", TEAM, "if let Some(down) = allowed.down {", "if let Some(down) = allowed.down.filter(|_| false) {"),
    ("team: rises are not checked", TEAM, "if let Some(up) = allowed.up {", "if let Some(up) = allowed.up.filter(|_| false) {"),
    ("error: a sensor is never off", PROOF, "if !agent.quantities[i].error.is_zero() {", "if agent.quantities[i].error.is_neg() {"),
    ("error: a sensor never shows too much", PROOF, "&Lin::constant(q.error), &off)?", "&Lin::default(), &off)?"),
    ("error: a sensor never shows too little", PROOF, "Atom::ge(&off, &Lin::constant(q.error.neg()))?", "Atom::ge(&off, &Lin::default())?"),
    ("error: it is the one of another sensor", PROOF, "&Lin::var(Var::Error(i)))?;\n                }", "&Lin::var(Var::Error(agent.quantities.len() - 1 - i)))?;\n                }"),
    ("error: `requires` is about what is there", PROOF, "a.requires.iter_mut().try_for_each(|c| read(&mut c.atom.expr))?;", ""),
    ("error: amounts are worked out from what is there", PROOF, "a.effects.iter_mut().try_for_each(|e| read(&mut e.value))?;", ""),
    ("error: it starts by what is there", PROOF, "let decisions = (out.start.iter_mut())", "let decisions = (out.start.iter_mut().take(0))"),
    ("error: every fallback has a reading of its own", PROOF, ".chain(out.fallback.lines.iter_mut().flatten().flat_map(|t| &mut t.requires))", ".chain(out.fallback.lines.iter_mut().flatten().take(1).flat_map(|t| &mut t.requires))"),
    ("error: a team does not know of it", TEAM, "let team = &Team { joint, ..team.clone() };", "let team = &Team { joint: team.joint.clone(), ..Team { joint, ..team.clone() } };"),
    ("error: linked sensors can disagree about it", "compiler/src/team.rs", "if of(*e).error != out.error {", "if false {"),
    ("error: the last reading was exact", RUN, "(moved.sub(q.error)?.sub(unsure)?, moved.add(q.error)?.add(unsure)?)", "(moved, moved)"),
    ("error: this reading is exact", RUN, "(clamp(lo.sub(q.error)?, range)?, clamp(hi.add(q.error)?, range)?)", "(lo, hi)"),
    ("error: a reading can be off by any amount", RUN, "(clamp(lo.sub(q.error)?, range)?, clamp(hi.add(q.error)?, range)?)", "if q.error.is_zero() { (lo, hi) } else { range }"),
    ("error: an invariant has to be true of every reading", RUN, "|| maybe(&a.claim.atom, last, now)", "|| surely(&a.claim.atom, last, now)"),
    ("error: a limit applies as soon as it might", RUN, "applies &= surely(&c.atom, now, now)?;", "applies &= maybe(&c.atom, now, now)?;"),
    ("error: rounding relies on it", RUN, "&& unsure.iter().all(|a| stays(a, last, &so_far, now).unwrap_or(false))", "&& unsure.iter().all(|a| stays(a, last, &so_far, now).is_some())"),
    ("sensed: `everything` is only what the member senses", RUN_TEAM, "self.members.iter().all(Executor::senses_everything);", "true;"),
    ("sensed: `everything` asks about nothing", RUN, "(everything || c.sensed != Some(Sensed::Everything))", "(everything || c.sensed.is_some())"),
    ("sensed: the last fallback can ask", MODEL, "t.requires.iter().find(|c| c.sensed.is_some())", "t.requires.iter().find(|_| false)"),
    ("run: `requires` is ignored", RUN, "        && action.requires.iter().all(|r| certain(r, now, args))\n", ""),
    ("run: an amount can be out of its range", RUN, "action.params.iter().zip(args).all(|(p, v)| within(*v, (p.lo, p.hi)))\n        && ", ""),
    ("about: a lower limit does not count", RUN, "(slope.is_pos() || c.atom.rel == Rel::Eq)", "c.atom.rel == Rel::Eq"),
    ("about: an upper limit does not count", RUN, "(slope.is_neg() || c.atom.rel == Rel::Eq)", "c.atom.rel == Rel::Eq"),
    ("about: `==` is only a lower limit", RUN, "(slope.is_neg() || c.atom.rel == Rel::Eq)", "slope.is_neg()"),
    ("about: it takes the far end", RUN, "let value = clamp(args[i], (lo, hi))?;", "let value = clamp(args[i].neg(), (lo, hi))?;"),
    ("about: it is used although the wish is allowed", RUN, "intend.about.filter(|_| !allowed(action, now, &args))", "intend.about.filter(|_| allowed(action, now, &args))"),
    ("about: short numbers are on the outside", RUN, ".find(|v| within(*v, (lo, hi))).unwrap_or(value))", ".find(|v| !within(*v, (lo, hi))).unwrap_or(value))"),
    ("about: `<` has a nearest value", MODEL, "c.atom.rel == Rel::Gt && c.atom.expr.terms.contains_key(&Var::Param(at))", "c.atom.rel == Rel::Gt && c.atom.expr.terms.is_empty() && at > 0"),
    ("about: in the advice it means exactly that value", "compiler/src/proof/advice.rs", "intend.about != Some(*i)", "intend.about.is_none_or(|_| *i < args.len())"),
    ("run: a fall that is too fast is not reported", RUN, "d.down.map_or(Some(range.0), |d| clamp(low.sub(d)?, range))?", "{ let _ = d.down; range.0 }"),
    ("run: a rise that is too fast is not reported", RUN, "d.up.map_or(Some(range.1), |d| clamp(high.add(d)?, range))?", "{ let _ = d.up; range.1 }"),
    ("run: a broken assumption changes nothing", RUN, "record.breaches.is_empty() && record.invariants_hold", "record.invariants_hold"),
    ("run: a false invariant changes nothing", RUN, "record.breaches.is_empty() && record.invariants_hold", "record.breaches.is_empty()"),
    ("run: a risk state holds nothing back", RUN, "(record.risk.is_some() && !action.is_reflex())", "false"),
    ("run: the start conditions are not checked", RUN, "agent.start.iter().find(|c| !certain(c, &now, &[]))", "agent.start.iter().find(|_| false)"),
    ("run: rounding ignores the invariants", RUN, "all(|(now, was)| *now || !was)", "all(|_| true)"),
    ("run: a member that sees trouble is alone with it", RUN_TEAM, "invariants_hold && records.iter().all(|r| r.breaches.is_empty() && r.invariants_hold)", "invariants_hold"),
    ("experience: what was broken is counted with the rest", "runtime/src/experience.rs", "        if alone(&e) {\n            self.lines", "        if false {\n            self.lines"),
    ("experience: what was broken is rounded", "runtime/src/experience.rs", "        if !alone(&e) {", "        if true {"),
    ("experience: a broken result is not seen", "runtime/src/experience.rs", "!e.noticed.is_empty() || !e.result.noticed.is_empty()", "!e.noticed.is_empty()"),
    ("experience: runs are joined together", "runtime/src/experience.rs", "        self.before = None;\n    }\n\n    /// Takes the next tick of an agent.", "    }\n\n    /// Takes the next tick of an agent."),
    ("experience: a missing reading has a value", "runtime/src/experience.rs", "(!r.missing.contains(name)).then_some(*v)", "Some(*v)"),
    ("experience: a small gap counts as met", "runtime/src/experience.rs", "gap.ceil()", "gap.round()"),
    ("experience: unknown lines are lost", "runtime/src/experience.rs", "Err(_) => self.lines.push(Line::Other(line)),", "Err(_) => {}"),
    ("late: what a sensor shows is never old", "runtime/src/late.rs", "        if late.is_zero() {\n            return Some(Rat::ZERO);", "        if !late.is_neg() {\n            return Some(Rat::ZERO);"),
    ("late: nothing changes at the beginning of a tick", "runtime/src/late.rs", "vec![(0, peak), (TICK, net)]", "vec![(0, 0), (TICK, net)]"),
    ("late: only the tick before counts", "runtime/src/late.rs", "(age.checked_add(TICK)?, far + net)", "(age.checked_add(TICK)?, far + 0 * net)"),
    ("late: the corners do not get older, and count as young", "runtime/src/late.rs", "young.1 += share(far - young.1, late - young.0, age - young.0)?;", "young.1 += 0;"),
    ("late: merged corners are as far as the younger one", "runtime/src/late.rs", "let (age, _) = self.corners.pop()?;\n            self.push((age, far))?;", "let (age, near) = self.corners.pop()?;\n            self.push((age, near.min(far)))?;"),
    ("late: the error does not count", "runtime/src/late.rs", "shown.sub(self.error)?", "shown"),
    ("late: a rise and a fall are mixed up", "runtime/src/late.rs", "self.up.tick(rise, up.add(positive(most)?)?)?;", "self.up.tick(fall, up.add(positive(most)?)?)?;"),
    ("late: the drift does not count without a reading", "runtime/src/late.rs", "clamp(round_down(next.0.sub(d)?)?, self.range)", "clamp(round_down(next.0.add(d.sub(d)?)?)?, self.range)"),
    ("late: a reading widens what can be there", "runtime/src/late.rs", "self.there = if some { (lo, hi) } else { fits };", "self.there = fits;"),
    ("late: a reading that fits nothing is fine", "runtime/src/late.rs", "        some\n    }", "        some || !some\n    }"),
    ("late: a decision only has to fit the middle", "runtime/src/executor.rs", "        Some(_) => least().is_some_and(", "        Some(_) => eval(&c.atom.expr, &now.values, args).is_some_and("),
    ("late: the nearest amount only has to fit the middle", "runtime/src/executor.rs", ".sub(doubt(&c.atom.expr, now)?)?;\n        let limit", ";\n        let limit"),
    ("late: what an action does is known exactly", "runtime/src/executor.rs", "let change = (change.sub(unsure)?, change.add(unsure)?);", "let change = (change, change);"),
    ("late: silence breaks an assumption", "runtime/src/executor.rs", "                if let Some(v) = reading {\n                    let (before", "                if reading.is_none() {\n                    record.breaches.push(String::new());\n                }\n                if let Some(v) = reading {\n                    let (before"),
    ("late: a fallback that may be allowed is enough", "compiler/src/proof/mod.rs", "*i == line.len() - 1 || !unclear(t)", "*i < line.len() && (unclear(t) || !unclear(t))"),
    ("late: a program proves the error twice", "compiler/src/proof/mod.rs", "filter(|q| q.late.is_some()).for_each(|q| q.error = Rat::ZERO)", "filter(|q| q.late.is_some_and(|l| l.is_neg())).for_each(|q| q.error = Rat::ZERO)"),
    ("late: linked sensors can disagree about it", "compiler/src/team.rs", "if of(*e).late != out.late {", "if false {"),
    ("late: a `var` can be worked out from it", "compiler/src/model.rs", "|q| q.late.is_some()),\n                _ => None", "|q| q.late.is_some_and(|l| l.is_neg())),\n                _ => None"),
]


def notices(folder, name, path, text, mistake):
    """What the tests say about one mistake. `None` means that they noticed."""
    path = os.path.join(folder, path)
    with open(path, encoding="utf-8") as f:
        original = f.read()
    if original.count(text) != 1:
        return f"does not fit any more: its text is there {original.count(text)} times"
    try:
        with open(path, "w", encoding="utf-8") as f:
            f.write(original.replace(text, mistake))
        # Compiling comes first, so that a mistake that does not compile is not a success.
        build = ["cargo", "build", "--locked", "-q", "-p", "muni-runtime"]
        done = subprocess.run(build, cwd=folder, capture_output=True, text=True)
        if done.returncode != 0:
            return "does not compile:\n" + done.stderr[-800:]
        for package in ["muni-compiler", "muni-runtime"]:
            test = ["cargo", "test", "--locked", "-q", "--tests", "-p", package]
            if subprocess.run(test, cwd=folder, capture_output=True).returncode != 0:
                return None
        return "NOT NOTICED by any test"
    finally:
        with open(path, "w", encoding="utf-8") as f:
            f.write(original)


def main():
    word = sys.argv[1] if len(sys.argv) > 1 else ""
    share = re.fullmatch(r"([1-9])/([1-9])", word)
    if share and int(share[1]) <= int(share[2]):
        chosen = MISTAKES[int(share[1]) - 1 :: int(share[2])]
    else:
        chosen = [m for m in MISTAKES if word in m[0]]
    if not chosen:
        sys.exit(f"no mistake has `{word}` in its name")
    workers = min(4, os.cpu_count() or 1, len(chosen))
    with tempfile.TemporaryDirectory() as temp:

        def work(index):
            folder = os.path.join(temp, str(index))
            shutil.copytree(ROOT, folder, ignore=shutil.ignore_patterns("target", ".git", "node_modules"))
            # Without a mistake the tests have to pass, or nothing below means anything.
            if index == 0:
                plain = subprocess.run(["cargo", "test", "--locked", "-q", "--tests"], cwd=folder, capture_output=True, text=True)
                if plain.returncode != 0:
                    return ["the tests already fail without a mistake:\n" + plain.stdout[-3000:] + plain.stderr[-3000:]]
            problems = []
            for name, path, text, mistake in chosen[index::workers]:
                problem = notices(folder, name, path, text, mistake)
                print(f"{'noticed' if problem is None else 'PROBLEM':8} {name}", flush=True)
                if problem:
                    problems.append(f"{name}: {problem}")
            return problems

        with ThreadPoolExecutor(workers) as pool:
            problems = [p for found in pool.map(work, range(workers)) for p in found]
    if problems:
        sys.exit("\n" + "\n".join(problems))
    print(f"all {len(chosen)} planted mistakes were noticed")


if __name__ == "__main__":
    main()
