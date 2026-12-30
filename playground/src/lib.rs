//! The compiler and the runtime for a web page.
//!
//! The page writes a JSON request into memory and gets JSON back:
//!
//! ```text
//! {"do":"check","source":"..."}
//! {"do":"run","source":"...","ticks":60,"seed":1,"world":"worst","intuition":"random"}
//! ```

use muni_compiler::diag::line_col;
use muni_compiler::linear::{Rel, Var};
use muni_compiler::model::{Agent, Assert, Kind};
use muni_compiler::units::Dim;
use muni_compiler::{check, Rat, Severity};
use muni_interfaces::{CueQuery, IntuitionLayer, Reading, TickRecord, Verdict};
use muni_runtime::{Disturbance, Executor, ReferenceLayer, SimWorld, TeamExecutor};
use serde_json::{json, Value};
use std::cell::Cell;
use std::sync::Mutex;

static BUFFER: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Makes room for a request of this many bytes, and says where to write it.
#[no_mangle]
pub extern "C" fn room(bytes: usize) -> *mut u8 {
    let Ok(mut b) = BUFFER.lock() else { return std::ptr::null_mut() };
    b.clear();
    b.resize(bytes, 0);
    b.as_mut_ptr()
}

/// Handles the request, and returns the length of the answer.
#[no_mangle]
pub extern "C" fn answer() -> usize {
    let Ok(mut b) = BUFFER.lock() else { return 0 };
    let text = handle(&String::from_utf8_lossy(&b)).to_string();
    *b = text.into_bytes();
    b.len()
}

/// Where the answer begins.
#[no_mangle]
pub extern "C" fn result() -> *const u8 {
    BUFFER.lock().map_or(std::ptr::null(), |b| b.as_ptr())
}

pub fn handle(request: &str) -> Value {
    let Ok(r) = serde_json::from_str::<Value>(request) else { return json!({ "error": "not a request" }) };
    let source = r["source"].as_str().unwrap_or("");
    match r["do"].as_str() {
        Some("check") => check_source(source),
        Some("run") => run(source, &r).unwrap_or_else(|e| json!({ "error": e })),
        _ => json!({ "error": "not a request" }),
    }
}

fn check_source(source: &str) -> Value {
    let report = check(source);
    let messages: Vec<Value> = (report.diagnostics.iter())
        .map(|d| {
            let (line, column) = line_col(source, d.span.start);
            let (end_line, end_column) = line_col(source, d.span.end);
            json!({
                "error": d.severity == Severity::Error, "message": d.message, "notes": d.notes, "help": d.help,
                "line": line, "column": column, "end_line": end_line, "end_column": end_column,
            })
        })
        .collect();
    let claims: Vec<&str> = report.proofs.iter().map(|p| p.claim.as_str()).collect();
    json!({ "proved": report.is_proved(), "claims": claims, "messages": messages })
}

/// An intuition layer that knows nothing and is sure of it.
struct Random(u64);

impl Random {
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) % 1001) as f64 / 1000.0
    }
}

impl IntuitionLayer for Random {
    fn name(&self) -> String {
        "random".into()
    }
    fn read(&mut self, q: &CueQuery) -> Option<Reading> {
        Some(Reading { degree: self.roll(), intensity: self.roll(), state: if self.roll() < 0.5 { q.intent } else { q.state } })
    }
}

fn run(source: &str, r: &Value) -> Result<Value, String> {
    let report = check(source);
    let program = report.proved_program().ok_or("not proved, so it does not run")?;
    let team = program.teams.first();
    let whole = team.map(|t| &t.joint).or(program.agents.first()).ok_or("there is no agent to run")?;
    let seed = r["seed"].as_u64().unwrap_or(1);
    let ticks = r["ticks"].as_u64().unwrap_or(60).min(1000);
    let disturbance = match r["world"].as_str() {
        Some("calm") => Disturbance::None,
        Some("worst") => Disturbance::Worst,
        _ => Disturbance::Random,
    };
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut reference = ReferenceLayer;
    let layer: &mut dyn IntuitionLayer = if r["intuition"] == "random" { &mut random } else { &mut reference };
    let mut world = SimWorld::new(whole, disturbance, seed).ok_or("there is no starting point for this agent")?;

    // The values of the whole, in the units that people use, and what was done.
    let mut series = vec![Vec::<f64>::new(); whole.quantities.len()];
    let mut steps = vec![];
    let held = Cell::new(true);
    let mut note = |agent: &Agent, places: Option<&[usize]>, r: &TickRecord| {
        for (q, quantity) in agent.quantities.iter().enumerate() {
            let place = places.map_or(q, |p| p[q]);
            if series[place].len() as u64 == r.tick {
                series[place].push(shown(r.values[&quantity.name], quantity.dim));
            }
        }
        held.set(held.get() && r.invariants_hold && r.breaches.is_empty());
        step(agent, r)
    };
    if let Some(t) = team {
        let mut ex = TeamExecutor::start(&report, None, &mut world).map_err(|e| e.to_string())?;
        for _ in 0..ticks {
            let r = ex.step(&mut world, layer).map_err(|e| e.to_string())?;
            let done = t.members.iter().map(|m| note(&program.agents[m.agent], Some(&m.places), &r.members[&m.name]));
            steps.push(done.collect::<Vec<_>>());
            held.set(held.get() && r.invariants_hold);
        }
    } else {
        let mut ex = Executor::start(&report, None, &mut world).map_err(|e| e.to_string())?;
        for _ in 0..ticks {
            let r = ex.step(&mut world, layer).map_err(|e| e.to_string())?;
            steps.push(vec![note(whole, None, &r)]);
        }
    }
    let mut quantities: Vec<Value> = whole.quantities.iter().zip(&series).enumerate().map(|(i, (q, values))| {
        let range = q.range.map(|(lo, hi)| [shown(lo.to_f64(), q.dim), shown(hi.to_f64(), q.dim)]);
        json!({
            "name": q.name, "unit": q.dim.suffix(), "range": range, "values": values,
            "limits": whole.asserts.iter().filter(|a| a.piece.is_none()).filter_map(|a| limit(a, i, q.dim)).collect::<Vec<_>>(),
            "own": matches!(q.kind, Kind::Var { .. }),
        })
    }).collect();
    quantities.extend(whole.asserts.iter().filter(|a| a.piece.is_none()).filter_map(|a| total(a, whole, &series)));
    let members: Vec<&str> = team.map_or(vec![whole.name.as_str()], |t| t.members.iter().map(|m| m.name.as_str()).collect());
    Ok(json!({ "quantities": quantities, "steps": steps, "members": members, "held": held.get() }))
}

fn shown(v: f64, dim: Dim) -> f64 {
    let v = v / dim.scale().to_f64();
    (v * 1e4).round() / 1e4
}

/// What one agent did in one tick, and why.
fn step(agent: &Agent, r: &TickRecord) -> Value {
    let by = r.candidates.iter().find(|c| c.verdict == Verdict::Ran);
    let action = agent.actions.iter().find(|a| a.name == r.action);
    let args: Vec<String> = (action.iter().flat_map(|a| &a.params))
        .filter_map(|p| Some(format!("{} = {}{}", p.name, shown(*r.args.get(&p.name)?, p.dim), p.dim.suffix())))
        .collect();
    json!({
        "action": r.action, "args": args.join(", "), "by": by.map(|c| &c.source), "fallback": r.fallback,
        "sure": by.map(|c| c.confidence), "risk": r.risk,
        "refused": r.candidates.iter().filter(|c| matches!(c.verdict, Verdict::NotSafeNow | Verdict::HeldBack)).count(),
    })
}

/// An invariant about one quantity alone, as a line that must not be crossed.
fn limit(a: &Assert, quantity: usize, dim: Dim) -> Option<Value> {
    let e = &a.claim.atom.expr;
    let k = *e.terms.get(&Var::Now(quantity))?;
    if !a.when.is_empty() || e.terms.len() != 1 || a.claim.atom.rel == Rel::Eq {
        return None;
    }
    let at: Rat = e.constant.neg().div(k)?;
    Some(json!({ "at": shown(at.to_f64(), dim), "least": k.is_pos(), "claim": a.claim.text }))
}


/// An invariant about a sum, such as what two chargers draw together.
fn total(a: &Assert, whole: &Agent, series: &[Vec<f64>]) -> Option<Value> {
    let e = &a.claim.atom.expr;
    let first = e.terms.keys().next()?;
    let Var::Now(i) = *first else { return None };
    let (dim, sign) = (whole.quantities[i].dim, e.terms[first]);
    // Leaves out what would need more than an addition to explain.
    if e.terms.len() < 2 || !a.when.is_empty() || a.claim.atom.rel == Rel::Eq || e.terms.values().any(|k| *k != sign) {
        return None;
    }
    let of = |v: &Var| if let Var::Now(i) = v { series.get(*i) } else { None };
    let parts: Vec<&Vec<f64>> = e.terms.keys().map(of).collect::<Option<_>>()?;
    let ticks = parts.iter().map(|p| p.len()).min()?;
    let values: Vec<f64> = (0..ticks).map(|t| (parts.iter().map(|p| p[t]).sum::<f64>() * 1e4).round() / 1e4).collect();
    let at = e.constant.neg().div(sign)?;
    let name = a.claim.text.split(['<', '>']).next().unwrap_or("").trim();
    Some(json!({
        "name": name, "unit": dim.suffix(), "values": values, "own": false,
        "limits": [{ "at": shown(at.to_f64(), dim), "least": sign.is_pos(), "claim": a.claim.text }],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLES: [&str; 8] = [
        include_str!("../../examples/observer.muni"),
        include_str!("../../examples/gripper.muni"),
        include_str!("../../examples/room.muni"),
        include_str!("../../examples/battery.muni"),
        include_str!("../../examples/tank.muni"),
        include_str!("../../examples/cart.muni"),
        include_str!("../../examples/garage.muni"),
        include_str!("../../examples/heat_pump.muni"),
    ];

    #[test]
    fn the_examples_run_and_hold_whatever_intuition_says() {
        for source in EXAMPLES {
            assert_eq!(handle(&json!({ "do": "check", "source": source }).to_string())["proved"], true);
            for (world, intuition) in [("worst", "random"), ("random", "reference"), ("calm", "random")] {
                let r = json!({ "do": "run", "source": source, "ticks": 80, "world": world, "intuition": intuition });
                let r = handle(&r.to_string());
                assert_eq!(r["held"], true, "{r}");
                assert_eq!(r["steps"].as_array().unwrap().len(), 80);
                for q in r["quantities"].as_array().unwrap() {
                    let values: Vec<f64> = q["values"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
                    assert_eq!(values.len(), 80);
                    for l in q["limits"].as_array().unwrap() {
                        let (at, least) = (l["at"].as_f64().unwrap(), l["least"].as_bool().unwrap());
                        assert!(values.iter().all(|v| if least { *v >= at } else { *v <= at }), "{q}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_shared_limit_is_shown_as_a_sum() {
        let r = json!({ "do": "run", "source": EXAMPLES[6], "ticks": 60, "world": "worst", "intuition": "reference" });
        let r = handle(&r.to_string());
        let sum = r["quantities"].as_array().unwrap().iter().find(|q| q["name"] == "left.draw + right.draw").unwrap();
        assert_eq!((sum["limits"][0]["at"].as_f64(), sum["limits"][0]["least"].as_bool()), (Some(24.0), Some(false)));
        assert_eq!(sum["values"][1].as_f64(), Some(3.3334));
    }

    #[test]
    fn problems_come_with_their_place() {
        let r = handle(&json!({ "do": "check", "source": include_str!("../../examples/rejected.muni") }).to_string());
        assert_eq!(r["proved"], false);
        let m = &r["messages"][0];
        assert!(m["notes"][0].as_str().unwrap().starts_with("counterexample") && m["line"].as_u64().unwrap() > 0, "{r}");
        assert_eq!(handle("{\"do\":\"run\",\"source\":\"agent\"}")["error"], "not proved, so it does not run");
        assert!(handle("nonsense")["error"].is_string());
    }
}
