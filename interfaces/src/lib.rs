//! The boundary between Muni and everything around it.
//!
//! - [`World`] is a robot, a simulator or any other environment.
//! - [`IntuitionLayer`] judges how well a sensed value matches a cue such as
//!   "subtle hesitation". It can be anything from a lookup table to a large
//!   model. It is **not trusted**: whatever it answers, only proven actions run.
//! - [`protocol`] lets an intuition layer run as a separate program.
//! - [`TickRecord`] is the trace format that a run produces.
//! - [`Experience`] is what was done in a situation, and what came of it.

mod experience;
pub mod protocol;
pub mod world;

pub use experience::{Act, Did, Experience, Origin, Outcome, Situation, Suggestion};
use muni_compiler::{IntentState, Rat};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the runtime asks an action to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub action: String,
    /// Parameter names and their values in base units.
    pub args: Vec<(String, Rat)>,
    /// How each sensed quantity is expected to change because of the action.
    pub expected: Vec<(String, Rat)>,
    /// What `expected` depends on that the runtime does not know exactly.
    pub varies: Vec<Varies>,
}

/// A change that depends on a quantity whose sensor is late. `expected` was worked out for
/// one value of it. For each unit that it really is above that, the change is larger by `by`.
#[derive(Clone, Debug, PartialEq)]
pub struct Varies {
    pub quantity: String,
    pub with: String,
    pub expected_at: Rat,
    pub by: Rat,
}

pub trait World {
    /// Reads a sensed quantity in base units (metre, kilogram, second, degree,
    /// degree Celsius, ampere, joule, byte).
    /// `None` means that the sensor failed.
    fn sense(&mut self, quantity: &str) -> Option<Rat>;
    /// Carries out an action. One tick passes before the next `sense`.
    fn act(&mut self, command: &Command);
}

/// A question for the intuition layer.
#[derive(Clone, Debug, PartialEq)]
pub struct CueQuery {
    pub tick: u64,
    pub signal: String,
    /// The sensed value, scaled so that its declared range is 0 to 1.
    pub level: f64,
    /// The phrase from the program, in any language the layer understands.
    pub cue: String,
    /// What the agent declares about itself.
    pub state: IntentState,
    pub intent: IntentState,
}

/// The answer. Numbers outside 0 to 1, including NaN, are made safe by the runtime.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// How well the signal matches the cue.
    pub degree: f64,
    /// How strong the response should be.
    pub intensity: f64,
    /// The state the agent is in as a result. A `risk` state makes the runtime
    /// hold back everything except reflexes for this tick.
    pub state: IntentState,
}

pub trait IntuitionLayer {
    fn name(&self) -> String;
    /// `None` means no opinion, and the cue does not match.
    fn read(&mut self, query: &CueQuery) -> Option<Reading>;
}

/// Everything that happened in one tick. `muni run --trace` writes one per line.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TickRecord {
    pub tick: u64,
    pub agent: String,
    /// All quantities in base units, before the action.
    pub values: BTreeMap<String, f64>,
    pub cues: Vec<CueRecord>,
    pub candidates: Vec<CandidateRecord>,
    /// The action that ran, and its arguments in base units.
    pub action: String,
    pub args: BTreeMap<String, f64>,
    /// True if no candidate could run and the fallback took over.
    pub fallback: bool,
    /// The risk state that the intuition layer reported, if any.
    pub risk: Option<String>,
    /// Assumptions about the world that turned out to be false. If this is not
    /// empty, the proof does not cover this tick.
    pub breaches: Vec<String>,
    /// Sensed quantities without a reading. Their entry in `values` is from an earlier tick.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// The lowest and the highest value that can still be there, for quantities with `late`.
    /// What the agent decided is safe for all between them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub there: BTreeMap<String, (f64, f64)>,
    pub invariants_hold: bool,
    /// How far the goals are from being met. Zero means all are met.
    pub goal_gap: f64,
}

/// One tick of a team. Its members acted at the same time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamRecord {
    pub tick: u64,
    pub team: String,
    pub members: BTreeMap<String, TickRecord>,
    /// Whether the invariants of the team were true. Those of its members are in
    /// their own records.
    pub invariants_hold: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CueRecord {
    pub signal: String,
    pub cue: String,
    pub level: f64,
    pub degree: f64,
    pub intensity: f64,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CandidateRecord {
    /// The `perceive` block or symbol that suggested it.
    pub source: String,
    pub symbol: bool,
    pub action: String,
    pub manner: Option<String>,
    pub confidence: f64,
    pub verdict: Verdict,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// This one ran.
    Ran,
    /// Allowed, but a better candidate ran.
    Outranked,
    /// Its `requires` is false right now, so it is not proven safe.
    NotSafeNow,
    /// Held back because of a risk state or a broken assumption.
    HeldBack,
}
