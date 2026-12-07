//! Security tests verifying Tern's safety architecture, injection defenses,
//! allowlisting, argument validation, and confirmation gate enforcement.

use std::time::Duration;

use tempfile::tempdir;

use tern::command_engine::parser::parse_command_line;
use tern::command_engine::CommandSpec;
use tern::errors::{ParseError, SafetyError, TernError};
use tern::executor::runner::execute_confirmed;
use tern::executor::ExecutionOptions;
use tern::safety::classifier::classify;
use tern::safety::{ConfirmationToken, RiskLevel, SafetyPolicy};

#[test]
fn blocks_shells_and_command_wrappers() {
    let policy = SafetyPolicy::default();
    for exe in [
        "sh",
        "bash",
        "/bin/sh",
        "/usr/bin/bash",
        "zsh",
        "dash",
        "fish",
        "env",
        "xargs",
        "sudo",
        "su",
    ] {
        let spec = CommandSpec::new(exe, vec!["-c".into(), "id".into()], "shell");
        let verdict = classify(&spec, &policy);
        assert_eq!(
            verdict.risk,
            RiskLevel::Blocked,
            "Expected `{exe}` to be BLOCKED"
        );
        assert!(!verdict.requires_confirmation);
    }
}

#[test]
fn blocks_system_destruction_binaries() {
    let policy = SafetyPolicy::default();
    for exe in [
        "mkfs",
        "mkfs.ext4",
        "fdisk",
        "parted",
        "shutdown",
        "reboot",
        "poweroff",
        "iptables",
    ] {
        let spec = CommandSpec::new(exe, vec![], "destructive");
        let verdict = classify(&spec, &policy);
        assert_eq!(
            verdict.risk,
            RiskLevel::Blocked,
            "Expected `{exe}` to be BLOCKED"
        );
    }
}

#[test]
fn rejects_shell_injection_payloads_in_parser() {
    let payloads = [
        "ls -la; rm -rf /",
        "ls -la && whoami",
        "ls -la || id",
        "cat /etc/passwd | grep root",
        "echo $(whoami)",
        "echo `id`",
        "ls > /tmp/out.txt",
        "ls\nwhoami",
        "ls\0whoami",
    ];

    for payload in payloads {
        let res = parse_command_line(payload);
        assert!(
            matches!(
                res,
                Err(ParseError::ShellMetacharacter { .. }) | Err(ParseError::ControlCharacter)
            ),
            "Payload `{payload}` should be rejected, got {res:?}"
        );
    }
}

#[test]
fn blocks_dangerous_arguments_on_allowlisted_commands() {
    let policy = SafetyPolicy::default();

    let cases = [
        CommandSpec::new("rm", vec!["-rf".into(), "/".into()], "wipe root"),
        CommandSpec::new("rm", vec!["-rf".into(), "/*".into()], "wipe root glob"),
        CommandSpec::new(
            "rm",
            vec!["--no-preserve-root".into(), "-rf".into(), "/tmp/a".into()],
            "no preserve root",
        ),
        CommandSpec::new(
            "dd",
            vec!["if=/dev/zero".into(), "of=/dev/sda".into()],
            "overwrite disk",
        ),
        CommandSpec::new(
            "chmod",
            vec!["-R".into(), "777".into(), "/tmp/test".into()],
            "recursive 777",
        ),
        CommandSpec::new("chmod", vec!["755".into(), "/etc".into()], "system path"),
        CommandSpec::new(
            "find",
            vec![".".into(), "-exec".into(), "sh".into(), "-c".into(), "id".into()],
            "find exec sh",
        ),
        CommandSpec::new("find", vec!["/etc".into(), "-delete".into()], "find delete etc"),
    ];

    for spec in cases {
        let verdict = classify(&spec, &policy);
        assert_eq!(
            verdict.risk,
            RiskLevel::Blocked,
            "Expected `{}` to be BLOCKED",
            spec.display_command()
        );
    }
}

#[test]
fn blocks_non_allowlisted_and_relative_path_executables() {
    let policy = SafetyPolicy::default();

    for exe in ["./evil.sh", "/tmp/evil", "nc", "python3"] {
        let spec = CommandSpec::new(exe, vec![], "untrusted");
        let verdict = classify(&spec, &policy);
        assert_eq!(
            verdict.risk,
            RiskLevel::Blocked,
            "Expected `{exe}` to be BLOCKED"
        );
    }
}

#[test]
fn confirmation_token_cannot_be_reused_for_different_command() {
    let dir = tempdir().expect("tempdir");
    let policy = SafetyPolicy::default();

    let safe_spec = CommandSpec::new("ls", vec!["-la".into()], "safe");
    let safe_verdict = classify(&safe_spec, &policy);
    let token = ConfirmationToken::confirm(&safe_spec, &safe_verdict, &policy).expect("confirm");

    let other_spec = CommandSpec::new("rm", vec!["./file.txt".into()], "swap attack");
    let opts = ExecutionOptions {
        working_dir: dir.path().to_path_buf(),
        timeout: Duration::from_secs(5),
        max_output_bytes: 8192,
    };

    let err = execute_confirmed(&other_spec, &token, &policy, &opts).unwrap_err();
    assert!(matches!(
        err,
        TernError::Safety(SafetyError::ConfirmationRequired)
    ));
}

#[test]
fn dangerous_commands_are_denied_when_disabled_in_policy() {
    let mut policy = SafetyPolicy::default();
    policy.allow_dangerous_with_confirmation = false;

    let rm_spec = CommandSpec::new("rm", vec!["./scratch.tmp".into()], "delete file");
    let verdict = classify(&rm_spec, &policy);
    assert_eq!(verdict.risk, RiskLevel::Dangerous);

    let err = ConfirmationToken::confirm(&rm_spec, &verdict, &policy).unwrap_err();
    assert_eq!(err, SafetyError::DangerousDisabled);
}
