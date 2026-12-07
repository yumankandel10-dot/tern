//! Executable allowlisting and explicit blocklisting.

use std::path::Path;

use crate::safety::{RiskLevel, SafetyPolicy};

/// Standard system directories from which absolute executable paths may resolve.
const TRUSTED_BIN_PREFIXES: &[&str] = &["/bin/", "/usr/bin/", "/sbin/", "/usr/sbin/", "/usr/local/bin/"];

/// Shells and command-execution wrappers that are unconditionally blocked.
pub const BLOCKED_SHELLS_AND_WRAPPERS: &[&str] = &[
    "sh", "bash", "zsh", "dash", "fish", "csh", "tcsh", "ksh", "ash", "pwsh", "powershell",
    "cmd", "cmd.exe", "eval", "exec", "xargs", "env", "nohup", "screen", "tmux",
];

/// Privilege-escalation and system-destruction binaries that are unconditionally blocked.
pub const BLOCKED_SYSTEM_BINARIES: &[&str] = &[
    "sudo", "su", "doas", "pkexec", "mkfs", "mkfs.ext4", "mkfs.ext3", "mkfs.ext2", "mkfs.xfs",
    "mkfs.btrfs", "mkfs.vfat", "fdisk", "parted", "gdisk", "sfdisk", "wipefs", "shred",
    "shutdown", "reboot", "halt", "poweroff", "init", "telinit", "systemctl", "insmod",
    "rmmod", "modprobe", "iptables", "ip6tables", "nft", "ufw", "chroot", "mount", "umount",
    "losetup", "visudo", "passwd", "useradd", "userdel", "usermod", "groupadd", "groupdel",
];

/// Read-only inspection utilities with `SAFE` baseline classification.
pub const SAFE_ALLOWLIST: &[&str] = &[
    "ls", "pwd", "whoami", "id", "date", "uptime", "uname", "hostname", "df", "du", "free",
    "ps", "ss", "ip", "stat", "file", "wc", "head", "tail", "cat", "nl", "sort", "uniq",
    "cut", "tr", "grep", "rg", "egrep", "fgrep", "find", "which", "whereis", "readlink",
    "realpath", "basename", "dirname", "lsblk", "lscpu", "lsusb", "lspci", "dmesg",
    "printenv", "echo", "printf", "diff", "cmp", "sha256sum", "md5sum", "tree", "ping",
    "dig", "nslookup", "host", "traceroute",
];

/// State-modifying utilities with `CAUTION` baseline classification.
pub const CAUTION_ALLOWLIST: &[&str] = &[
    "mkdir", "touch", "cp", "mv", "ln", "tar", "gzip", "gunzip", "zip", "unzip", "chmod",
    "chown", "chgrp", "curl", "wget", "git", "tee", "sed", "awk", "nano", "vim", "less",
];

/// High-impact utilities with `DANGEROUS` baseline classification.
pub const DANGEROUS_ALLOWLIST: &[&str] = &["rm", "rmdir", "kill", "pkill", "killall", "dd"];

/// Normalizes an executable string into its bare command name if it is either
/// a plain command name or located in a trusted system bin directory.
///
/// Rejects relative paths like `./script.sh` or `../bin/foo` and untrusted
/// directories like `/tmp/foo`.
pub fn normalize_executable(raw: &str) -> Result<String, String> {
    if raw.is_empty() {
        return Err("Executable name is empty".to_string());
    }
    if raw.contains('\0') || raw.chars().any(|c| c.is_control()) {
        return Err("Executable contains control characters".to_string());
    }

    // Check if it contains a path separator
    if raw.contains('/') || raw.contains('\\') {
        let is_trusted = TRUSTED_BIN_PREFIXES.iter().any(|p| raw.starts_with(p));
        if !is_trusted {
            return Err(format!(
                "Executable path `{raw}` is outside trusted system bin directories"
            ));
        }
        let file_name = Path::new(raw)
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("Invalid executable path `{raw}`"))?;
        return Ok(file_name.to_string());
    }

    Ok(raw.to_string())
}

/// Checks whether `normalized_exe` is explicitly blocked or allowlisted,
/// returning its baseline [`RiskLevel`].
pub fn baseline_risk(normalized_exe: &str, policy: &SafetyPolicy) -> Result<RiskLevel, String> {
    // Note: `env` is in BLOCKED_SHELLS_AND_WRAPPERS so it cannot be used as a wrapper.
    if BLOCKED_SHELLS_AND_WRAPPERS.contains(&normalized_exe) {
        return Err(format!(
            "`{normalized_exe}` is a shell or command wrapper and is unconditionally blocked"
        ));
    }

    if BLOCKED_SYSTEM_BINARIES.contains(&normalized_exe) {
        return Err(format!(
            "`{normalized_exe}` is a restricted system/privilege binary and is unconditionally blocked"
        ));
    }

    if DANGEROUS_ALLOWLIST.contains(&normalized_exe) {
        return Ok(RiskLevel::Dangerous);
    }

    if CAUTION_ALLOWLIST.contains(&normalized_exe) {
        return Ok(RiskLevel::Caution);
    }

    if SAFE_ALLOWLIST.contains(&normalized_exe) {
        return Ok(RiskLevel::Safe);
    }

    if policy.extra_allowlist.contains(normalized_exe) {
        return Ok(RiskLevel::Caution);
    }

    Err(format!(
        "`{normalized_exe}` is not in Tern's permitted executable allowlist"
    ))
}
