//! Dedicated safety architecture for Tern.
//!
//! Enforces `SAFE`, `CAUTION`, `DANGEROUS`, and `BLOCKED` risk classifications,
//! executable allowlisting, strict argument validation, and explicit user
//! confirmation tokens before any process execution.

pub mod allowlist;
pub mod classifier;
pub mod validator;

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::command_engine::CommandSpec;
use crate::errors::SafetyError;

/// Four-tier risk classification assigned to every evaluated command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RiskLevel {
    /// Read-only inspection commands with no side effects.
    Safe,
    /// Commands that modify local files, state, or make network requests.
    Caution,
    /// Destructive or high-impact commands (e.g., `rm`, `kill`, `git reset --hard`).
    Dangerous,
    /// Prohibited commands (shells, privilege escalation, system destruction, injection).
    Blocked,
}

impl RiskLevel {
    /// Short uppercase badge label for UI and logs.
    pub fn label(self) -> &'static str {
        match self {
            Self::Safe => "SAFE",
            Self::Caution => "CAUTION",
            Self::Dangerous => "DANGEROUS",
            Self::Blocked => "BLOCKED",
        }
    }

    /// Returns `true` if the command is permitted to run once confirmed.
    pub fn is_executable(self) -> bool {
        !matches!(self, Self::Blocked)
    }
}

/// Result of evaluating a [`CommandSpec`] against Tern's safety policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyVerdict {
    pub risk: RiskLevel,
    pub reasons: Vec<String>,
    pub requires_confirmation: bool,
}

impl SafetyVerdict {
    /// Returns `true` if the command is blocked from execution.
    pub fn is_blocked(&self) -> bool {
        self.risk == RiskLevel::Blocked
    }
}

/// Configurable safety policy controlling allowlist extensions and dangerous-command handling.
#[derive(Debug, Clone)]
pub struct SafetyPolicy {
    pub allow_dangerous_with_confirmation: bool,
    pub extra_allowlist: HashSet<String>,
}

impl Default for SafetyPolicy {
    fn default() -> Self {
        Self {
            allow_dangerous_with_confirmation: true,
            extra_allowlist: HashSet::new(),
        }
    }
}

/// Explicit confirmation proof bound to a specific [`CommandSpec`] and [`SafetyVerdict`].
///
/// The executor requires a [`ConfirmationToken`] so that no code path can
/// accidentally execute a command without explicit user approval.
#[derive(Debug, Clone)]
pub struct ConfirmationToken {
    executable: String,
    args: Vec<String>,
    risk: RiskLevel,
}

impl ConfirmationToken {
    /// Issues a confirmation token only if the verdict permits execution under `policy`.
    pub fn confirm(
        spec: &CommandSpec,
        verdict: &SafetyVerdict,
        policy: &SafetyPolicy,
    ) -> Result<Self, SafetyError> {
        if verdict.is_blocked() {
            return Err(SafetyError::BlockedCommand {
                executable: spec.executable.clone(),
                reason: verdict
                    .reasons
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "Command is blocked by safety policy".to_string()),
            });
        }

        if verdict.risk == RiskLevel::Dangerous && !policy.allow_dangerous_with_confirmation {
            return Err(SafetyError::DangerousDisabled);
        }

        Ok(Self {
            executable: spec.executable.clone(),
            args: spec.args.clone(),
            risk: verdict.risk,
        })
    }

    /// Verifies that this confirmation token matches the exact [`CommandSpec`] being executed.
    pub fn matches(&self, spec: &CommandSpec) -> bool {
        self.executable == spec.executable && self.args == spec.args && self.risk.is_executable()
    }

    /// Returns the risk level recorded at confirmation time.
    pub fn risk(&self) -> RiskLevel {
        self.risk
    }
}
