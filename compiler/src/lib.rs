//! The Muni compiler front end and proof core.
//!
//! ```
//! let report = muni_compiler::check(r#"
//!     agent Lamp {
//!       state: observed.seeing
//!       intent: aligned.gentle
//!       var level: ratio in 0..1 = 0
//!       reflex off { level = 0 }
//!       action dim_to(target: ratio in 0..60%) { level = target }
//!       fallback off
//!       invariant not_blinding { assert level <= 0.6 }
//!     }
//! "#);
//! assert!(report.is_proved());
//! ```

// Checked arithmetic returns `Option`, so it cannot use the operator traits.
#![allow(clippy::should_implement_trait)]

pub mod ast;
pub mod diag;
pub mod intent;
pub mod lexer;
pub mod library;
pub mod linear;
pub mod model;
pub mod parser;
pub mod parts;
pub mod proof;
pub mod rational;
pub mod team;
pub mod units;
pub mod waves;

pub use diag::{Diagnostic, Severity, Span};
pub use intent::{Domain, IntentState, Manner};
pub use model::Program;
pub use proof::Proof;
pub use rational::Rat;

#[derive(Debug)]
pub struct Report {
    /// Present once the program is well formed, even if a proof failed.
    pub program: Option<Program>,
    pub proofs: Vec<Proof>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Report {
    /// True only if there are no errors, so every obligation was proved.
    pub fn is_proved(&self) -> bool {
        self.program.is_some() && !self.diagnostics.iter().any(|d| d.severity == Severity::Error)
    }
    /// The program, but only if it is proved. Runtimes should use this.
    pub fn proved_program(&self) -> Option<&Program> {
        self.program.as_ref().filter(|_| self.is_proved())
    }
}

/// Parses, type checks and proves a program.
pub fn check(src: &str) -> Report {
    let file = match parser::parse(src) {
        Ok(f) => f,
        Err(diagnostics) => return Report { program: None, proofs: vec![], diagnostics },
    };
    // Waves are proved with a few pieces if that is enough, and with more if not.
    let mut report = check_with(src, &file, 0);
    for fineness in 1..model::FINENESS.len() {
        if !report.diagnostics.iter().any(|d| d.too_coarse) {
            break;
        }
        report = check_with(src, &file, fineness);
    }
    report
}

fn check_with(src: &str, file: &ast::File, fineness: usize) -> Report {
    match model::resolve(src, file, fineness) {
        Err(diagnostics) => Report { program: None, proofs: vec![], diagnostics },
        Ok(program) => {
            let mut diagnostics = vec![];
            let mut proofs = vec![];
            // The program has the agents of the file, in the same order.
            for (agent, source) in program.agents.iter().zip(&file.agents) {
                let before = diagnostics.len();
                proofs.extend(proof::prove(agent, &mut diagnostics));
                parts::say_where(&mut diagnostics[before..], source, &file.parts);
            }
            // The proof about a team builds on those about its members.
            if !diagnostics.iter().any(|d| d.severity == Severity::Error) {
                for team in &program.teams {
                    proofs.extend(proof::prove_team(team, &program.agents, &mut diagnostics));
                }
            }
            Report { program: Some(program), proofs, diagnostics }
        }
    }
}
