//! Detailed Linux command and flag explainer.

use crate::assistant::{CommandExplanation, FlagExplanation};
use crate::command_engine::CommandSpec;
use crate::safety::SafetyVerdict;

/// Produces a structured explanation of `spec`, including per-flag meanings
/// and safety considerations from `verdict`.
pub fn explain(spec: &CommandSpec, verdict: &SafetyVerdict) -> CommandExplanation {
    let exe = spec.executable.as_str();
    let overview = command_overview(exe, &spec.summary);

    let mut parts = Vec::with_capacity(spec.args.len() + 1);
    parts.push(FlagExplanation {
        token: spec.executable.clone(),
        description: executable_role(exe).to_string(),
    });

    for (idx, arg) in spec.args.iter().enumerate() {
        let desc = explain_arg(exe, arg, idx, &spec.args);
        parts.push(FlagExplanation {
            token: arg.clone(),
            description: desc,
        });
    }

    CommandExplanation {
        overview,
        parts,
        safety_notes: verdict.reasons.clone(),
    }
}

fn command_overview(exe: &str, summary: &str) -> String {
    if !summary.is_empty() && summary != "Direct command entered by user" {
        return summary.to_string();
    }
    executable_role(exe).to_string()
}

fn executable_role(exe: &str) -> &'static str {
    match exe {
        "ls" => "Lists directory contents and file metadata",
        "find" => "Recursively searches directory hierarchies for matching files",
        "grep" | "rg" => "Searches files for lines matching a text or regex pattern",
        "df" => "Reports mounted filesystem disk space usage",
        "du" => "Estimates file and directory disk space consumption",
        "free" => "Displays system RAM and swap memory statistics",
        "ps" => "Reports a snapshot of currently running processes",
        "ss" => "Inspects active network sockets and listening ports",
        "ip" => "Displays or inspects network interfaces and routing tables",
        "tail" => "Outputs the last lines of a file",
        "head" => "Outputs the first lines of a file",
        "cat" => "Reads and prints file contents sequentially",
        "wc" => "Counts lines, words, and bytes in input files",
        "stat" => "Displays detailed inode, permission, and timestamp metadata",
        "uname" => "Prints kernel, OS, and hardware architecture details",
        "uptime" => "Shows system uptime and 1/5/15-minute load averages",
        "tar" => "Creates, inspects, or extracts tape archive (.tar/.tar.gz) bundles",
        "git" => "Interacts with a Git version-control repository",
        "chmod" => "Changes file mode bits (read/write/execute permissions)",
        "chown" => "Changes file user and group ownership",
        "rm" => "Unlinks (permanently deletes) files or directories",
        "rmdir" => "Removes empty directories",
        "cp" => "Copies files or directories",
        "mv" => "Moves or renames files and directories",
        "mkdir" => "Creates new directories",
        "touch" => "Creates an empty file or updates access/modification timestamps",
        "kill" | "pkill" => "Sends a signal (default SIGTERM) to running processes",
        "curl" | "wget" => "Transfers data from or to a network URL",
        "dd" => "Copies and converts raw bytes between files or devices",
        _ => "Executes the specified utility directly without a shell",
    }
}

fn explain_arg(exe: &str, arg: &str, idx: usize, all_args: &[String]) -> String {
    match (exe, arg) {
        ("ls", "-la") => "Long format (-l) including hidden dotfiles (-a)".to_string(),
        ("ls", "-l") => "Use long listing format showing permissions, owner, size, and date".to_string(),
        ("ls", "-a") => "Include directory entries whose names begin with '.'".to_string(),
        ("ls", "-h") => "Print human-readable sizes (e.g., 1K, 234M, 2G)".to_string(),
        ("df", "-hT") => "Human-readable sizes (-h) with filesystem type column (-T)".to_string(),
        ("df", "-h") => "Print sizes in powers of 1024 (human-readable)".to_string(),
        ("du", "-h") => "Print sizes in human-readable format".to_string(),
        ("du", s) if s.starts_with("--max-depth=") => {
            format!("Limit directory traversal depth to {}", &s["--max-depth=".len()..])
        }
        ("free", "-h") => "Show memory sizes in human-readable units (GiB/MiB)".to_string(),
        ("uname", "-a") => "Print all system information (kernel, host, release, arch)".to_string(),
        ("ps", "aux") => "Show all users' processes (a), with user/CPU/mem (u), including non-tty (x)".to_string(),
        ("ps", s) if s.starts_with("--sort=") => {
            format!("Sort process list by {}", &s["--sort=".len()..])
        }
        ("ss", "-tulnp") => {
            "Show TCP (-t), UDP (-u), listening (-l), numeric ports (-n), and process info (-p)".to_string()
        }
        ("ip", "-brief") => "Display concise, tabular interface output".to_string(),
        ("ip", "addr") => "Query protocol (IPv4/IPv6) addresses assigned to interfaces".to_string(),
        ("grep", "-rn") | ("grep", "-rnw") => {
            "Search recursively (-r) and print 1-based line numbers (-n)".to_string()
        }
        ("find", "-type") => "Filter results by entry type (next token: f=file, d=directory)".to_string(),
        ("find", "f") if idx > 0 && all_args.get(idx - 1).map(|s| s.as_str()) == Some("-type") => {
            "Match regular files only".to_string()
        }
        ("find", "d") if idx > 0 && all_args.get(idx - 1).map(|s| s.as_str()) == Some("-type") => {
            "Match directories only".to_string()
        }
        ("find", "-size") => "Filter files by size (next token: e.g. +50M for >50 MiB)".to_string(),
        ("find", "-maxdepth") => "Descend at most N directory levels below starting path".to_string(),
        ("find", "-mtime") => "Filter by modification time in 24-hour periods".to_string(),
        ("find", "-delete") => "Delete matched files (destructive action)".to_string(),
        ("tail", "-n") | ("head", "-n") => "Specify number of lines to display".to_string(),
        ("tar", "-czvf") => "Create (-c), gzip-compress (-z), verbose (-v), archive file (-f)".to_string(),
        ("tar", "-xzvf") => "Extract (-x), gunzip (-z), verbose (-v), archive file (-f)".to_string(),
        ("rm", "-rf") | ("rm", "-fr") => {
            "Recursively (-r) and forcibly (-f) remove files without prompting".to_string()
        }
        ("git", "status") => "Display working tree and staging area status".to_string(),
        ("git", "log") => "Show commit history".to_string(),
        ("git", "--oneline") => "Format each commit on a single line".to_string(),
        (_, "--color=never") => "Disable ANSI color escape sequences for clean output".to_string(),
        (_, s) if s.starts_with('-') => format!("Command option/flag `{s}`"),
        (_, s) if s == "." => "Target the current working directory".to_string(),
        (_, s) => format!("Positional argument / target `{s}`"),
    }
}
