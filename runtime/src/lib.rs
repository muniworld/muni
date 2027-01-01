//! Runs proven agents.
//!
//! [`Executor`] only accepts a program whose proofs all succeeded. Each tick it
//! senses the world, asks the intuition layer about cues, and runs the best
//! candidate whose `requires` is true. If there is none, it runs the fallback.
//! [`Experiences`] writes down what was done and what came of it. Nothing here reads that.

mod executor;
mod experience;
mod external;
mod late;
mod reference;
mod sim;
mod team;

pub use executor::{Executor, Halt, StartError};
pub use experience::Experiences;
pub use external::{ExternalEngine, ExternalWorld};
pub use reference::ReferenceLayer;
pub use sim::{Disturbance, SimWorld};
pub use team::TeamExecutor;
