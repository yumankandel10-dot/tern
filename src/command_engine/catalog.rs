//! Structured Linux command catalog with templates and flag metadata.

use crate::command_engine::CommandSpec;

/// Category of a Linux command template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandCategory {
    FilesAndNavigation,
    SearchAndText,
    SystemAndProcesses,
    DiskAndStorage,
    Network,
    Permissions,
    Archives,
    Git,
}

impl CommandCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::FilesAndNavigation => "Files & Navigation",
            Self::SearchAndText => "Search & Text",
            Self::SystemAndProcesses => "System & Processes",
            Self::DiskAndStorage => "Disk & Storage",
            Self::Network => "Network",
            Self::Permissions => "Permissions",
            Self::Archives => "Archives",
            Self::Git => "Git",
        }
    }
}

/// A structured command template in Tern's built-in catalog.
#[derive(Debug, Clone)]
pub struct CommandTemplate {
    pub id: &'static str,
    pub category: CommandCategory,
    pub title: &'static str,
    pub keywords: &'static [&'static str],
    pub executable: &'static str,
    pub default_args: &'static [&'static str],
    pub summary: &'static str,
}

impl CommandTemplate {
    /// Converts this template into a concrete [`CommandSpec`].
    pub fn to_spec(&self, extra_args: Vec<String>) -> CommandSpec {
        let mut args: Vec<String> = self.default_args.iter().map(|s| (*s).to_string()).collect();
        args.extend(extra_args);
        CommandSpec::new(self.executable, args, self.summary)
    }
}

/// Built-in catalog of common, structured Linux command templates.
pub const CATALOG: &[CommandTemplate] = &[
    CommandTemplate {
        id: "list-files-detailed",
        category: CommandCategory::FilesAndNavigation,
        title: "List files with permissions, sizes, and hidden entries",
        keywords: &["list", "files", "directory", "hidden", "ls", "permissions", "size"],
        executable: "ls",
        default_args: &["-la", "--color=never"],
        summary: "List all directory entries in long format including hidden dotfiles",
    },
    CommandTemplate {
        id: "tree-view",
        category: CommandCategory::FilesAndNavigation,
        title: "Show directory tree (depth 2)",
        keywords: &["tree", "hierarchy", "structure", "folders", "directories"],
        executable: "find",
        default_args: &[".", "-maxdepth", "2"],
        summary: "Display directory structure up to 2 levels deep",
    },
    CommandTemplate {
        id: "disk-usage-fs",
        category: CommandCategory::DiskAndStorage,
        title: "Check filesystem disk space usage",
        keywords: &["disk", "space", "df", "filesystem", "storage", "free"],
        executable: "df",
        default_args: &["-hT"],
        summary: "Display mounted filesystems with human-readable sizes and types",
    },
    CommandTemplate {
        id: "dir-size-summary",
        category: CommandCategory::DiskAndStorage,
        title: "Measure directory sizes in current folder",
        keywords: &["du", "folder size", "directory size", "large", "biggest", "disk usage"],
        executable: "du",
        default_args: &["-h", "--max-depth=1"],
        summary: "Summarize disk usage for immediate subdirectories",
    },
    CommandTemplate {
        id: "find-large-files",
        category: CommandCategory::SearchAndText,
        title: "Find files larger than 50MB",
        keywords: &["find", "large", "big", "files", "mb", "gb", "size"],
        executable: "find",
        default_args: &[".", "-type", "f", "-size", "+50M"],
        summary: "Search recursively for regular files larger than 50 megabytes",
    },
    CommandTemplate {
        id: "find-recent-files",
        category: CommandCategory::SearchAndText,
        title: "Find files modified in the last 24 hours",
        keywords: &["recent", "modified", "changed", "today", "24h", "new files"],
        executable: "find",
        default_args: &[".", "-type", "f", "-mtime", "-1"],
        summary: "Locate regular files modified within the past 1 day",
    },
    CommandTemplate {
        id: "search-text-recursive",
        category: CommandCategory::SearchAndText,
        title: "Search text recursively with line numbers",
        keywords: &["search", "grep", "text", "pattern", "string", "find text", "code"],
        executable: "grep",
        default_args: &["-rn", "--color=never"],
        summary: "Recursively search for a text pattern and print matching line numbers",
    },
    CommandTemplate {
        id: "memory-usage",
        category: CommandCategory::SystemAndProcesses,
        title: "Check system RAM and swap usage",
        keywords: &["memory", "ram", "swap", "free"],
        executable: "free",
        default_args: &["-h"],
        summary: "Display physical memory and swap usage in human-readable units",
    },
    CommandTemplate {
        id: "system-uptime",
        category: CommandCategory::SystemAndProcesses,
        title: "Show system uptime and load averages",
        keywords: &["uptime", "load", "boot", "running time"],
        executable: "uptime",
        default_args: &[],
        summary: "Print how long the system has been running and 1/5/15m load averages",
    },
    CommandTemplate {
        id: "kernel-info",
        category: CommandCategory::SystemAndProcesses,
        title: "Display kernel and OS architecture information",
        keywords: &["kernel", "os", "uname", "architecture", "version", "linux"],
        executable: "uname",
        default_args: &["-a"],
        summary: "Print kernel name, hostname, release, version, and machine architecture",
    },
    CommandTemplate {
        id: "running-processes",
        category: CommandCategory::SystemAndProcesses,
        title: "List running processes sorted by CPU usage",
        keywords: &["process", "processes", "ps", "cpu", "top", "running", "pid"],
        executable: "ps",
        default_args: &["aux", "--sort=-%cpu"],
        summary: "Show all running processes ordered by descending CPU utilization",
    },
    CommandTemplate {
        id: "listening-ports",
        category: CommandCategory::Network,
        title: "List listening TCP/UDP network ports",
        keywords: &["ports", "listening", "network", "socket", "ss", "tcp", "udp"],
        executable: "ss",
        default_args: &["-tulnp"],
        summary: "Display listening TCP and UDP sockets with owning process info",
    },
    CommandTemplate {
        id: "network-interfaces",
        category: CommandCategory::Network,
        title: "Show IP addresses and network interfaces",
        keywords: &["ip", "address", "interface", "nic", "network", "lan"],
        executable: "ip",
        default_args: &["-brief", "addr"],
        summary: "List network interfaces with concise IPv4/IPv6 address summaries",
    },
    CommandTemplate {
        id: "tail-lines",
        category: CommandCategory::SearchAndText,
        title: "View the last 50 lines of a file",
        keywords: &["tail", "last", "lines", "log", "logs", "recent"],
        executable: "tail",
        default_args: &["-n", "50"],
        summary: "Print the final 50 lines of a log or text file",
    },
    CommandTemplate {
        id: "count-lines",
        category: CommandCategory::SearchAndText,
        title: "Count lines, words, and bytes in a file",
        keywords: &["count", "lines", "words", "wc"],
        executable: "wc",
        default_args: &["-l", "-w", "-c"],
        summary: "Count lines, words, and bytes for the target file",
    },
    CommandTemplate {
        id: "create-tar-archive",
        category: CommandCategory::Archives,
        title: "Create a gzip-compressed tar archive",
        keywords: &["compress", "tar", "archive", "zip", "backup", "gzip"],
        executable: "tar",
        default_args: &["-czvf"],
        summary: "Create a compressed .tar.gz archive from files or directories",
    },
    CommandTemplate {
        id: "git-status",
        category: CommandCategory::Git,
        title: "Check Git working tree status",
        keywords: &["git", "status", "changes", "branch", "modified"],
        executable: "git",
        default_args: &["status", "--short", "--branch"],
        summary: "Show current Git branch and short working tree status",
    },
    CommandTemplate {
        id: "git-log",
        category: CommandCategory::Git,
        title: "View recent Git commit history",
        keywords: &["git", "log", "commits", "history"],
        executable: "git",
        default_args: &["log", "--oneline", "-n", "15"],
        summary: "Show the last 15 Git commits in compact one-line format",
    },
    CommandTemplate {
        id: "file-permissions-stat",
        category: CommandCategory::Permissions,
        title: "Inspect detailed file metadata and permissions",
        keywords: &["stat", "metadata", "permissions", "owner", "inode", "chmod"],
        executable: "stat",
        default_args: &[],
        summary: "Display file size, octal/symbolic permissions, owner, and timestamps",
    },
];
