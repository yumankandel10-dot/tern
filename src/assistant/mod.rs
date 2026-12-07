//! Natural-language request interpretation, command suggestions, and
//! detailed Linux command explanations.

pub mod explainer;
pub mod interpreter;

use crate::command_engine::CommandSpec;
use crate::errors::ParseError;
use crate::safety::classifier::classify;
use crate::safety::{SafetyPolicy, SafetyVerdict};

/// Breakdown of a single flag or argument in a Linux command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagExplanation {
    pub token: String,
    pub description: String,
}

/// Detailed human-readable explanation of a Linux command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandExplanation {
    pub overview: String,
    pub parts: Vec<FlagExplanation>,
    pub safety_notes: Vec<String>,
}

/// Complete assistant output for a user query or direct command.
#[derive(Debug, Clone)]
pub struct AssistantResponse {
    pub input_kind: InputKind,
    pub primary: CommandSpec,
    pub verdict: SafetyVerdict,
    pub explanation: CommandExplanation,
    pub alternatives: Vec<CommandSpec>,
}

/// Whether the user input was interpreted as a natural-language request or a direct command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    NaturalLanguage,
    DirectCommand,
}

/// Interprets `input`, generates or parses the primary [`CommandSpec`],
/// classifies its risk under `policy`, and builds a detailed explanation.
pub fn analyze_input(
    input: &str,
    policy: &SafetyPolicy,
) -> Result<AssistantResponse, ParseError> {
    let interpretation = interpreter::interpret(input)?;
    let verdict = classify(&interpretation.primary, policy);
    let explanation = explainer::explain(&interpretation.primary, &verdict);

    Ok(AssistantResponse {
        input_kind: interpretation.kind,
        primary: interpretation.primary,
        verdict,
        explanation,
        alternatives: interpretation.alternatives,
    })
}
