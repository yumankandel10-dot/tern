//! Natural-language intent interpreter and direct-command router.

use crate::assistant::InputKind;
use crate::command_engine::catalog::{CommandTemplate, CATALOG};
use crate::command_engine::parser::parse_command_line;
use crate::command_engine::CommandSpec;
use crate::errors::ParseError;
use crate::safety::allowlist::{
    BLOCKED_SHELLS_AND_WRAPPERS, BLOCKED_SYSTEM_BINARIES, CAUTION_ALLOWLIST, DANGEROUS_ALLOWLIST,
    SAFE_ALLOWLIST,
};

/// Result of interpreting raw user input.
#[derive(Debug, Clone)]
pub struct Interpretation {
    pub kind: InputKind,
    pub primary: CommandSpec,
    pub alternatives: Vec<CommandSpec>,
}

/// Interprets `input` as either a direct command or a natural-language request.
pub fn interpret(input: &str) -> Result<Interpretation, ParseError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ParseError::EmptyInput);
    }

    if looks_like_direct_command(trimmed) {
        let spec = parse_command_line(trimmed)?;
        return Ok(Interpretation {
            kind: InputKind::DirectCommand,
            primary: spec,
            alternatives: Vec::new(),
        });
    }

    Ok(interpret_natural_language(trimmed))
}

/// Heuristic to distinguish direct commands (`ls -la`, `grep -rn foo .`, `bash -c ...`)
/// from natural-language queries (`find large files over 100MB`, `list running processes`).
fn looks_like_direct_command(input: &str) -> bool {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    let Some(&first) = tokens.first() else {
        return false;
    };

    // Strip trusted path prefix if present (e.g. `/bin/sh`)
    let base = first.rsplit('/').next().unwrap_or(first);

    let is_known_binary = SAFE_ALLOWLIST.contains(&base)
        || CAUTION_ALLOWLIST.contains(&base)
        || DANGEROUS_ALLOWLIST.contains(&base)
        || BLOCKED_SHELLS_AND_WRAPPERS.contains(&base)
        || BLOCKED_SYSTEM_BINARIES.contains(&base);

    if !is_known_binary && !first.contains('/') && !first.contains('\\') {
        return false;
    }

    // Single-token command (e.g. `ls`, `df`, `uptime`, `free`, `pwd`, `whoami`)
    if tokens.len() == 1 {
        return true;
    }

    // Contains shell metacharacters or flags or explicit path arguments -> treat as direct command
    // so the parser/safety layer can validate or block it cleanly.
    let has_flags_or_paths_or_meta = tokens[1..].iter().any(|t| {
        t.starts_with('-')
            || t.starts_with('/')
            || t.starts_with("./")
            || t.starts_with("../")
            || t.starts_with('~')
            || t.contains(';')
            || t.contains('|')
            || t.contains('&')
            || t.contains('`')
            || t.contains("$(")
            || *t == "."
    });

    if has_flags_or_paths_or_meta {
        return true;
    }

    // Explicit blocked binaries like `sudo apt update` or `sh script.sh` are always direct commands
    if BLOCKED_SHELLS_AND_WRAPPERS.contains(&base) || BLOCKED_SYSTEM_BINARIES.contains(&base) {
        return true;
    }

    // Known git subcommands like `git status`
    if base == "git"
        && matches!(
            tokens.get(1).copied(),
            Some("status" | "log" | "diff" | "branch" | "show" | "add" | "commit" | "push" | "pull" | "reset")
        )
    {
        return true;
    }

    false
}

/// Scores all catalog templates against `query` and builds the best [`CommandSpec`]
/// with parameter extraction (such as file sizes, line counts, or search terms).
fn interpret_natural_language(query: &str) -> Interpretation {
    let lower = query.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .filter(|w| !w.is_empty())
        .collect();

    let mut scored: Vec<(usize, &CommandTemplate)> = CATALOG
        .iter()
        .map(|tpl| {
            let mut score = 0usize;
            for kw in tpl.keywords {
                if lower.contains(kw) {
                    score += if kw.contains(' ') { 4 } else { 2 };
                }
                for w in &words {
                    if w == kw {
                        score += 3;
                    }
                }
            }
            (score, tpl)
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));

    let best_score = scored.first().map(|s| s.0).unwrap_or(0);
    if best_score == 0 {
        // Fallback: safe directory listing with helpful summary
        let fallback = CommandSpec::new(
            "ls",
            vec!["-la".to_string(), "--color=never".to_string()],
            format!("No exact catalog match for \"{query}\"; suggesting safe directory listing"),
        );
        return Interpretation {
            kind: InputKind::NaturalLanguage,
            primary: fallback,
            alternatives: CATALOG.iter().take(3).map(|t| t.to_spec(vec![])).collect(),
        };
    }

    let primary_tpl = scored[0].1;
    let primary = specialize_template(primary_tpl, &lower, query);
    let alternatives = scored
        .iter()
        .skip(1)
        .filter(|(score, _)| *score > 0)
        .take(3)
        .map(|(_, tpl)| specialize_template(tpl, &lower, query))
        .collect();

    Interpretation {
        kind: InputKind::NaturalLanguage,
        primary,
        alternatives,
    }
}

/// Extracts simple parameters (sizes, line counts, quoted search strings) from
/// natural language to customize the matched template.
fn specialize_template(tpl: &CommandTemplate, lower: &str, original: &str) -> CommandSpec {
    match tpl.id {
        "find-large-files" => {
            if let Some(size_arg) = extract_size_token(lower) {
                return CommandSpec::new(
                    "find",
                    vec![
                        ".".to_string(),
                        "-type".to_string(),
                        "f".to_string(),
                        "-size".to_string(),
                        format!("+{size_arg}"),
                    ],
                    format!("Search recursively for regular files larger than {size_arg}"),
                );
            }
            tpl.to_spec(vec![])
        }
        "tail-lines" => {
            let count = extract_number(lower).unwrap_or(50);
            let mut args = vec!["-n".to_string(), count.to_string()];
            if let Some(path) = extract_file_like_token(original) {
                args.push(path);
            }
            CommandSpec::new("tail", args, format!("Print the last {count} lines of a file"))
        }
        "search-text-recursive" => {
            let mut args: Vec<String> = tpl.default_args.iter().map(|s| (*s).to_string()).collect();
            if let Some(quoted) = extract_quoted_phrase(original) {
                args.push(quoted);
                args.push(".".to_string());
            }
            CommandSpec::new(tpl.executable, args, tpl.summary)
        }
        _ => tpl.to_spec(vec![]),
    }
}

fn extract_size_token(lower: &str) -> Option<String> {
    for word in lower.split_whitespace() {
        let clean = word.trim_matches(|c: char| !c.is_alphanumeric());
        if let Some(num) = clean.strip_suffix("mb") {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                return Some(format!("{num}M"));
            }
        }
        if let Some(num) = clean.strip_suffix("gb") {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                return Some(format!("{num}G"));
            }
        }
        if let Some(num) = clean.strip_suffix("kb") {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                return Some(format!("{num}k"));
            }
        }
    }
    None
}

fn extract_number(lower: &str) -> Option<usize> {
    lower
        .split_whitespace()
        .find_map(|w| w.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok())
}

fn extract_quoted_phrase(original: &str) -> Option<String> {
    let start = original.find('"')?;
    let rest = &original[start + 1..];
    let end = rest.find('"')?;
    let inner = rest[..end].trim();
    if inner.is_empty() {
        None
    } else {
        Some(inner.to_string())
    }
}

fn extract_file_like_token(original: &str) -> Option<String> {
    original
        .split_whitespace()
        .find(|t| t.contains('/') || (t.contains('.') && !t.ends_with('.')))
        .map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interprets_natural_language_disk_query() {
        let res = interpret("check disk space usage").unwrap();
        assert_eq!(res.kind, InputKind::NaturalLanguage);
        assert_eq!(res.primary.executable, "df");
    }

    #[test]
    fn interprets_natural_language_large_files_with_size() {
        let res = interpret("find large files over 100MB").unwrap();
        assert_eq!(res.kind, InputKind::NaturalLanguage);
        assert_eq!(res.primary.executable, "find");
        assert!(res.primary.args.contains(&"+100M".to_string()));
    }

    #[test]
    fn routes_direct_command_with_flags() {
        let res = interpret("ls -la /tmp").unwrap();
        assert_eq!(res.kind, InputKind::DirectCommand);
        assert_eq!(res.primary.executable, "ls");
        assert_eq!(res.primary.args, vec!["-la", "/tmp"]);
    }
}
