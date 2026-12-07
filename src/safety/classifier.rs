//! Safety classifier combining executable allowlisting and argument validation.

use crate::command_engine::CommandSpec;
use crate::safety::allowlist::{baseline_risk, normalize_executable};
use crate::safety::validator::validate_arguments;
use crate::safety::{RiskLevel, SafetyPolicy, SafetyVerdict};

/// Evaluates a [`CommandSpec`] under `policy` and produces a [`SafetyVerdict`].
pub fn classify(spec: &CommandSpec, policy: &SafetyPolicy) -> SafetyVerdict {
    let mut reasons = Vec::new();

    let normalized = match normalize_executable(&spec.executable) {
        Ok(name) => name,
        Err(reason) => {
            return SafetyVerdict {
                risk: RiskLevel::Blocked,
                reasons: vec![reason],
                requires_confirmation: false,
            };
        }
    };

    let base_risk = match baseline_risk(&normalized, policy) {
        Ok(risk) => risk,
        Err(reason) => {
            return SafetyVerdict {
                risk: RiskLevel::Blocked,
                reasons: vec![reason],
                requires_confirmation: false,
            };
        }
    };

    let arg_check = validate_arguments(&normalized, &spec.args);
    if let Some(block_reason) = arg_check.blocked_reason {
        return SafetyVerdict {
            risk: RiskLevel::Blocked,
            reasons: vec![block_reason],
            requires_confirmation: false,
        };
    }

    let final_risk = match arg_check.escalated_risk {
        Some(escalated) => escalated,
        None => base_risk,
    };

    if reasons.is_empty() {
        reasons.push(match final_risk {
            RiskLevel::Safe => format!("`{normalized}` is an allowlisted read-only utility"),
            RiskLevel::Caution => format!("`{normalized}` may modify local state or perform I/O"),
            RiskLevel::Dangerous => {
                format!("`{normalized}` is a high-impact/destructive command")
            }
            RiskLevel::Blocked => format!("`{normalized}` is blocked"),
        });
    }
    reasons.extend(arg_check.notes);

    SafetyVerdict {
        risk: final_risk,
        reasons,
        // Tern requires explicit user confirmation before EVERY non-blocked execution.
        requires_confirmation: final_risk.is_executable(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_safe_command() {
        let spec = CommandSpec::new("ls", vec!["-la".into()], "list");
        let verdict = classify(&spec, &SafetyPolicy::default());
        assert_eq!(verdict.risk, RiskLevel::Safe);
        assert!(verdict.requires_confirmation);
    }

    #[test]
    fn blocks_shell_wrappers() {
        let spec = CommandSpec::new("bash", vec!["-c".into(), "ls".into()], "shell");
        let verdict = classify(&spec, &SafetyPolicy::default());
        assert_eq!(verdict.risk, RiskLevel::Blocked);
        assert!(!verdict.requires_confirmation);
    }

    #[test]
    fn blocks_rm_rf_root() {
        let spec = CommandSpec::new("rm", vec!["-rf".into(), "/".into()], "wipe");
        let verdict = classify(&spec, &SafetyPolicy::default());
        assert_eq!(verdict.risk, RiskLevel::Blocked);
    }

    #[test]
    fn classifies_targeted_rm_as_dangerous() {
        let spec = CommandSpec::new("rm", vec!["./old.log".into()], "remove file");
        let verdict = classify(&spec, &SafetyPolicy::default());
        assert_eq!(verdict.risk, RiskLevel::Dangerous);
        assert!(verdict.requires_confirmation);
    }
}
