//! What was done, and what came of it. There is no field for a cause, because a cause
//! would be a guess.

use crate::Verdict;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Values in base units by their names, and `None` where no reading came.
pub type Situation = BTreeMap<String, Option<f64>>;

/// One line of a file of experiences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Experience {
    pub from: Origin,
    /// The agent, or the team.
    pub agent: String,
    pub situation: Situation,
    /// What the intuition layer and the rules suggested, in the order of their confidence.
    pub suggestion: Vec<Suggestion>,
    pub did: Did,
    /// The assumptions and invariants that were broken in this situation.
    pub noticed: Vec<String>,
    pub result: Outcome,
    /// How often exactly this happened.
    pub times: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Something that is really there.
    Device,
    Simulator,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    /// In a team with the name of the member, as in `left.charge`.
    pub action: String,
    pub verdict: Verdict,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Did {
    One(Act),
    /// The members of a team, by their names.
    Each(BTreeMap<String, Act>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Act {
    pub action: String,
    pub args: BTreeMap<String, f64>,
    pub fallback: bool,
}

/// What was there one tick later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub situation: Situation,
    /// What was broken then.
    pub noticed: Vec<String>,
    /// How far the goals were from being met, in a team those of all members together.
    pub goal_gap: f64,
    /// Whether every invariant held.
    pub kept: bool,
}
