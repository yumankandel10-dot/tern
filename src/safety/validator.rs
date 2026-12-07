//! Strict argument and path validation for allowlisted commands.

use crate::safety::RiskLevel;

/// System root and critical OS directories that must never be targeted by
/// destructive or permission-altering commands.
const PROTECTED_SYSTEM_PATHS: &[&str] = &[
    "/", "/*", "/bin", "/boot", "/dev", "/etc", "/lib", "/lib64", "/proc", "/root", "/run",
    "/sbin", "/sys", "/usr", "/var", "~", "$HOME",
];

/// Shell metacharacter sequences disallowed inside arguments.
const DANGEROUS_ARG_SEQUENCES: &[&str] = &["$(", "`", "\n", "\r", "\0"];

/// Result of inspecting command arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgumentValidation {
    pub escalated_risk: Option<RiskLevel>,
    pub blocked_reason: Option<String>,
    pub notes: Vec<String>,
}

impl ArgumentValidation {
    fn clean() -> Self {
        Self {
            escalated_risk: None,
            blocked_reason: None,
            notes: Vec::new(),
        }
    }

    fn block(reason: impl Into<String>) -> Self {
        Self {
            escalated_risk: Some(RiskLevel::Blocked),
            blocked_reason: Some(reason.into()),
            notes: Vec::new(),
        }
    }

    fn escalate(risk: RiskLevel, note: impl Into<String>) -> Self {
        Self {
            escalated_risk: Some(risk),
            blocked_reason: None,
            notes: vec![note.into()],
        }
    }
}

/// Validates every argument for control characters, shell substitution patterns,
/// and command-specific hazards.
pub fn validate_arguments(executable: &str, args: &[String]) -> ArgumentValidation {
    for arg in args {
        for seq in DANGEROUS_ARG_SEQUENCES {
            if arg.contains(seq) {
                return ArgumentValidation::block(format!(
                    "Argument `{arg}` contains disallowed control or substitution sequence"
                ));
            }
        }
    }

    match executable {
        "rm" | "rmdir" => validate_rm(args),
        "find" => validate_find(args),
        "dd" => validate_dd(args),
        "chmod" | "chown" | "chgrp" => validate_perm_change(executable, args),
        "git" => validate_git(args),
        "curl" | "wget" => validate_network_fetch(args),
        "sed" => validate_sed(args),
        _ => ArgumentValidation::clean(),
    }
}

fn is_protected_path(arg: &str) -> bool {
    let trimmed = arg.trim_end_matches('/');
    let check = if trimmed.is_empty() && arg.starts_with('/') {
        "/"
    } else {
        trimmed
    };

    PROTECTED_SYSTEM_PATHS.contains(&check)
        || PROTECTED_SYSTEM_PATHS
            .iter()
            .filter(|p| **p != "/" && **p != "/*")
            .any(|p| check.starts_with(&format!("{p}/")))
        || check == "."
        || check == ".."
}

fn validate_rm(args: &[String]) -> ArgumentValidation {
    let mut recursive = false;
    let mut targets = Vec::new();

    for arg in args {
        if arg == "--no-preserve-root" {
            return ArgumentValidation::block("`--no-preserve-root` is unconditionally blocked");
        }
        if arg.starts_with('-') && arg != "--" {
            if arg.contains('r') || arg.contains('R') || arg == "--recursive" {
                recursive = true;
            }
        } else if arg != "--" {
            targets.push(arg.as_str());
        }
    }

    for target in &targets {
        if is_protected_path(target) {
            return ArgumentValidation::block(format!(
                "Removing protected or root path `{target}` is blocked"
            ));
        }
    }

    if recursive && targets.is_empty() {
        return ArgumentValidation::block("Recursive `rm` without explicit safe target is blocked");
    }

    ArgumentValidation::escalate(
        RiskLevel::Dangerous,
        if recursive {
            "Recursive file deletion; verify target paths carefully"
        } else {
            "File deletion cannot be undone"
        },
    )
}

fn validate_find(args: &[String]) -> ArgumentValidation {
    for (idx, arg) in args.iter().enumerate() {
        if matches!(arg.as_str(), "-exec" | "-execdir" | "-ok" | "-okdir") {
            if let Some(next) = args.get(idx + 1) {
                if matches!(next.as_str(), "sh" | "bash" | "zsh" | "rm") {
                    return ArgumentValidation::block(format!(
                        "`find {arg} {next}` is blocked to prevent arbitrary subcommand execution"
                    ));
                }
            }
            return ArgumentValidation::escalate(
                RiskLevel::Dangerous,
                "`find -exec` executes a subcommand on matched entries",
            );
        }
        if arg == "-delete" {
            let targets_root = args.iter().any(|a| is_protected_path(a) && a != ".");
            if targets_root {
                return ArgumentValidation::block("`find -delete` on system paths is blocked");
            }
            return ArgumentValidation::escalate(
                RiskLevel::Dangerous,
                "`find -delete` permanently removes matched files",
            );
        }
    }
    ArgumentValidation::clean()
}

fn validate_dd(args: &[String]) -> ArgumentValidation {
    for arg in args {
        if let Some(target) = arg.strip_prefix("of=") {
            if target.starts_with("/dev/") || is_protected_path(target) {
                return ArgumentValidation::block(format!(
                    "`dd` writing to device or protected path `{target}` is blocked"
                ));
            }
        }
    }
    ArgumentValidation::escalate(
        RiskLevel::Dangerous,
        "`dd` performs low-level block/file copying and can overwrite targets",
    )
}

fn validate_perm_change(executable: &str, args: &[String]) -> ArgumentValidation {
    let mut recursive = false;
    let mut mode_777 = false;

    for arg in args {
        if arg == "-R" || arg == "--recursive" {
            recursive = true;
        } else if arg == "777" || arg == "a+rwx" {
            mode_777 = true;
        } else if !arg.starts_with('-') && is_protected_path(arg) {
            return ArgumentValidation::block(format!(
                "`{executable}` on protected system path `{arg}` is blocked"
            ));
        }
    }

    if recursive && mode_777 {
        return ArgumentValidation::block(
            "Recursive `777` permission changes are blocked by safety policy",
        );
    }

    if recursive {
        return ArgumentValidation::escalate(
            RiskLevel::Dangerous,
            format!("Recursive `{executable}` modifies permissions/ownership across a directory tree"),
        );
    }

    ArgumentValidation::clean()
}

fn validate_git(args: &[String]) -> ArgumentValidation {
    let subcommand = args.first().map(|s| s.as_str()).unwrap_or("");
    match subcommand {
        "status" | "log" | "diff" | "show" | "branch" | "tag" | "remote" | "rev-parse" => {
            ArgumentValidation::escalate(RiskLevel::Safe, "Read-only Git inspection command")
        }
        "push" if args.iter().any(|a| a == "--force" || a == "-f") => {
            ArgumentValidation::escalate(
                RiskLevel::Dangerous,
                "Force-pushing can overwrite remote Git history",
            )
        }
        "reset" if args.iter().any(|a| a == "--hard") => ArgumentValidation::escalate(
            RiskLevel::Dangerous,
            "`git reset --hard` discards uncommitted working tree changes",
        ),
        "clean" if args.iter().any(|a| a.contains('f')) => ArgumentValidation::escalate(
            RiskLevel::Dangerous,
            "`git clean -f` permanently deletes untracked files",
        ),
        _ => ArgumentValidation::clean(),
    }
}

fn validate_network_fetch(args: &[String]) -> ArgumentValidation {
    for (idx, arg) in args.iter().enumerate() {
        if matches!(arg.as_str(), "-o" | "--output" | "-O") {
            if let Some(target) = args.get(idx + 1) {
                if target.starts_with("/dev/") || is_protected_path(target) {
                    return ArgumentValidation::block(format!(
                        "Writing downloaded content to protected path `{target}` is blocked"
                    ));
                }
            }
        }
    }
    ArgumentValidation::clean()
}

fn validate_sed(args: &[String]) -> ArgumentValidation {
    if args.iter().any(|a| a == "-i" || a.starts_with("-i")) {
        return ArgumentValidation::escalate(
            RiskLevel::Caution,
            "`sed -i` modifies files in place",
        );
    }
    ArgumentValidation::escalate(RiskLevel::Safe, "Read-only `sed` stream transformation")
}
