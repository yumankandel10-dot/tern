# Tern — Safety-First Linux Command Companion

Tern is a modular, production-minded Linux command companion written in Rust with a Ratatui + Crossterm terminal user interface. It translates natural-language requests into structured Linux commands, explains every flag and argument, enforces a strict four-tier safety architecture, and executes commands directly via `std::process::Command` without ever invoking a shell (`sh -c` or `bash -c`).

## Features

- **Interactive TUI (`ratatui` + `crossterm`)**: Clean split-pane interface with natural-language/command input, risk badge, flag-by-flag explanation, stdout/stderr output viewer, execution history, and help overlay.
- **Natural-Language Interpretation & Suggestions**: Recognizes common Linux tasks (disk usage, large file search, text search, listening ports, memory, running processes, Git status, archives, log tailing) and lets you cycle alternative suggestions with `Tab`.
- **Detailed Command Explanations**: Breaks down the executable, every flag/argument, and safety evaluation notes before execution.
- **Four-Tier Safety Architecture**:
  - `SAFE` — Read-only inspection utilities (`ls`, `df`, `du`, `free`, `ps`, `ss`, `grep`, `find`, `git status`, etc.)
  - `CAUTION` — Local state or network utilities (`cp`, `mv`, `mkdir`, `tar`, `chmod`, `curl`, `git commit`, etc.)
  - `DANGEROUS` — High-impact commands (`rm`, `kill`, `dd`, `git reset --hard`, `find -delete`)
  - `BLOCKED` — Unconditionally prohibited (`sh`, `bash`, `sudo`, `mkfs`, `shutdown`, `rm -rf /`, shell metacharacters `; | && $( )`, non-allowlisted binaries)
- **Explicit Confirmation Gate**: Every non-blocked command requires explicit user confirmation (`ConfirmationToken`) bound to the exact executable and argument vector before `std::process::Command` is spawned.
- **Controlled Process Execution**: Captures `stdout` and `stderr` with bounded buffers, reports exit codes and duration, and terminates timed-out processes.
- **Configuration & History**: TOML configuration (`~/.config/tern/config.toml`) and bounded JSON command history (`~/.config/tern/history.json`).

## Repository Structure

```text
tern/
├── Cargo.toml
├── README.md
├── .github/workflows/ci.yml
├── src/
│   ├── lib.rs
│   ├── main.rs
│   ├── errors.rs
│   ├── assistant/
│   │   ├── mod.rs
│   │   ├── interpreter.rs
│   │   └── explainer.rs
│   ├── command_engine/
│   │   ├── mod.rs
│   │   ├── catalog.rs
│   │   └── parser.rs
│   ├── config/
│   │   ├── mod.rs
│   │   ├── history.rs
│   │   └── settings.rs
│   ├── executor/
│   │   ├── mod.rs
│   │   ├── process.rs
│   │   └── runner.rs
│   ├── interface/
│   │   ├── mod.rs
│   │   ├── app.rs
│   │   ├── events.rs
│   │   └── ui.rs
│   └── safety/
│       ├── mod.rs
│       ├── allowlist.rs
│       ├── classifier.rs
│       └── validator.rs
└── tests/
    ├── integration_tests.rs
    └── security_tests.rs
```

## Installation

### Prerequisites

- Rust stable (`1.75+`) and Cargo (`rustup` from <https://rustup.rs>)
- Linux environment (or WSL) for executing Linux system utilities

### Build from Source

```bash
git clone https://github.com/yumankandel10-dot/tern.git
cd tern
cargo build --release
```

Install locally with Cargo:

```bash
cargo install --path .
```

## Usage

Launch the interactive TUI:

```bash
tern
```

With custom working directory, timeout, or config file:

```bash
tern --dir /var/log --timeout 15 --config ~/.config/tern/config.toml
```

Explain a request or command non-interactively without executing anything:

```bash
tern --explain "find large files over 100MB"
```

### Keybindings

| Key | Action |
| --- | --- |
| `Enter` | Analyze input, or open confirmation modal for analyzed command |
| `Ctrl+R` / `F5` | Open execution confirmation modal |
| `Tab` | Cycle through alternative command suggestions |
| `Up` / `Down` | Navigate command history |
| `PgUp` / `PgDn` | Scroll execution output |
| `Ctrl+L` | Clear execution output |
| `F1` / `?` | Toggle help overlay |
| `Esc` | Close modal or clear input (quit when empty) |
| `Ctrl+Q` / `Ctrl+C` | Quit Tern |

## Validation & Testing

```bash
cargo fmt --all -- --check
cargo check --all-targets
cargo test --all-targets
cargo build --release
```
