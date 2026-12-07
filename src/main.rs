//! Tern binary entrypoint.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

use tern::assistant::analyze_input;
use tern::config::TernConfig;
use tern::interface::run_tui;

#[derive(Debug, Parser)]
#[command(
    name = "tern",
    version,
    about = "Tern — Safety-first interactive Linux command companion"
)]
struct Cli {
    /// Path to a custom TOML configuration file.
    #[arg(short, long, value_name = "PATH")]
    config: Option<PathBuf>,

    /// Override the working directory for command execution.
    #[arg(short = 'd', long, value_name = "DIR")]
    dir: Option<PathBuf>,

    /// Override the execution timeout in seconds.
    #[arg(short, long, value_name = "SECS")]
    timeout: Option<u64>,

    /// Interpret and explain a request or command non-interactively without executing it.
    #[arg(short, long, value_name = "QUERY")]
    explain: Option<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let config_path = cli
        .config
        .unwrap_or_else(TernConfig::default_config_path);

    let mut config = match TernConfig::load_or_default(&config_path) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("Error loading configuration: {err}");
            return ExitCode::FAILURE;
        }
    };

    if let Some(dir) = cli.dir {
        config.working_dir = dir;
    }
    if let Some(timeout) = cli.timeout {
        config.timeout_secs = timeout;
    }

    if let Err(err) = config.validate() {
        eprintln!("Invalid configuration: {err}");
        return ExitCode::FAILURE;
    }

    if let Some(query) = cli.explain {
        let policy = config.safety_policy();
        match analyze_input(&query, &policy) {
            Ok(resp) => {
                println!("Command : {}", resp.primary.display_command());
                println!("Risk    : {}", resp.verdict.risk.label());
                println!("Overview: {}", resp.explanation.overview);
                println!("Breakdown:");
                for part in &resp.explanation.parts {
                    println!("  {:<14} {}", part.token, part.description);
                }
                if !resp.explanation.safety_notes.is_empty() {
                    println!("Safety Notes:");
                    for note in &resp.explanation.safety_notes {
                        println!("  - {note}");
                    }
                }
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("Could not analyze input: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    if let Err(err) = run_tui(config) {
        eprintln!("Tern exited with error: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}
