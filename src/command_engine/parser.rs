//! Safe, shell-free command tokenizer and parser.
//!
//! Splits direct command invocations into an executable and argument vector
//! while explicitly rejecting shell metacharacters that would require `sh -c`.

use crate::command_engine::CommandSpec;
use crate::errors::ParseError;

/// Shell metacharacters and sequences that Tern refuses to interpret or pass
/// to a shell.
const DISALLOWED_UNQUOTED_TOKENS: &[&str] = &[";", "&&", "||", "|", "&", ">", ">>", "<", "<<"];

/// Parses a direct command string into a [`CommandSpec`] without invoking any shell.
///
/// Supports single quotes, double quotes, and backslash escapes outside single quotes.
/// Rejects NUL bytes, newlines, command substitution (`$(...)`, backticks), and
/// unquoted shell control operators (`;`, `&&`, `||`, `|`, `>`, `<`, `&`).
pub fn parse_command_line(input: &str) -> Result<CommandSpec, ParseError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ParseError::EmptyInput);
    }

    if trimmed
        .chars()
        .any(|c| c == '\0' || (c.is_control() && c != '\t'))
    {
        return Err(ParseError::ControlCharacter);
    }

    let tokens = tokenize(trimmed)?;
    if tokens.is_empty() {
        return Err(ParseError::EmptyInput);
    }

    let mut iter = tokens.into_iter();
    let executable = iter.next().ok_or(ParseError::EmptyInput)?;
    let args: Vec<String> = iter.collect();

    Ok(CommandSpec::new(
        executable,
        args,
        "Direct command entered by user",
    ))
}

/// Tokenizes `input` into discrete arguments while rejecting shell metacharacters.
fn tokenize(input: &str) -> Result<Vec<String>, ParseError> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut in_single_quote = false;
    let mut in_double_quote = false;
    let mut escaped = false;

    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        if escaped {
            current.push(ch);
            in_token = true;
            escaped = false;
            i += 1;
            continue;
        }

        if in_single_quote {
            if ch == '\'' {
                in_single_quote = false;
            } else {
                current.push(ch);
            }
            in_token = true;
            i += 1;
            continue;
        }

        if in_double_quote {
            match ch {
                '"' => {
                    in_double_quote = false;
                    in_token = true;
                }
                '\\' => {
                    escaped = true;
                }
                '`' => {
                    return Err(ParseError::ShellMetacharacter {
                        token: "`".to_string(),
                    });
                }
                '$' if chars.get(i + 1) == Some(&'(') => {
                    return Err(ParseError::ShellMetacharacter {
                        token: "$(".to_string(),
                    });
                }
                _ => {
                    current.push(ch);
                    in_token = true;
                }
            }
            i += 1;
            continue;
        }

        // Unquoted context
        match ch {
            ' ' | '\t' => {
                if in_token {
                    check_unquoted_operator(&current)?;
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            '\'' => {
                in_single_quote = true;
                in_token = true;
            }
            '"' => {
                in_double_quote = true;
                in_token = true;
            }
            '\\' => {
                escaped = true;
                in_token = true;
            }
            '`' => {
                return Err(ParseError::ShellMetacharacter {
                    token: "`".to_string(),
                });
            }
            '$' if chars.get(i + 1) == Some(&'(') => {
                return Err(ParseError::ShellMetacharacter {
                    token: "$(".to_string(),
                });
            }
            ';' => {
                return Err(ParseError::ShellMetacharacter {
                    token: ";".to_string(),
                });
            }
            '|' => {
                let tok = if chars.get(i + 1) == Some(&'|') {
                    "||"
                } else {
                    "|"
                };
                return Err(ParseError::ShellMetacharacter {
                    token: tok.to_string(),
                });
            }
            '&' => {
                let tok = if chars.get(i + 1) == Some(&'&') {
                    "&&"
                } else {
                    "&"
                };
                return Err(ParseError::ShellMetacharacter {
                    token: tok.to_string(),
                });
            }
            '>' => {
                let tok = if chars.get(i + 1) == Some(&'>') {
                    ">>"
                } else {
                    ">"
                };
                return Err(ParseError::ShellMetacharacter {
                    token: tok.to_string(),
                });
            }
            '<' => {
                let tok = if chars.get(i + 1) == Some(&'<') {
                    "<<"
                } else {
                    "<"
                };
                return Err(ParseError::ShellMetacharacter {
                    token: tok.to_string(),
                });
            }
            _ => {
                current.push(ch);
                in_token = true;
            }
        }

        i += 1;
    }

    if escaped {
        return Err(ParseError::TrailingEscape);
    }
    if in_single_quote || in_double_quote {
        return Err(ParseError::UnclosedQuote);
    }
    if in_token {
        check_unquoted_operator(&current)?;
        tokens.push(current);
    }

    Ok(tokens)
}

fn check_unquoted_operator(token: &str) -> Result<(), ParseError> {
    if DISALLOWED_UNQUOTED_TOKENS.contains(&token) {
        return Err(ParseError::ShellMetacharacter {
            token: token.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_command_with_quotes() {
        let spec = parse_command_line("grep -rn \"hello world\" ./src").unwrap();
        assert_eq!(spec.executable, "grep");
        assert_eq!(spec.args, vec!["-rn", "hello world", "./src"]);
    }

    #[test]
    fn rejects_shell_chaining_and_substitution() {
        assert!(matches!(
            parse_command_line("ls -la; rm -rf /"),
            Err(ParseError::ShellMetacharacter { .. })
        ));
        assert!(matches!(
            parse_command_line("echo $(whoami)"),
            Err(ParseError::ShellMetacharacter { .. })
        ));
        assert!(matches!(
            parse_command_line("cat file.txt | grep foo"),
            Err(ParseError::ShellMetacharacter { .. })
        ));
        assert!(matches!(
            parse_command_line("echo `id`"),
            Err(ParseError::ShellMetacharacter { .. })
        ));
    }

    #[test]
    fn rejects_unclosed_quotes() {
        assert_eq!(
            parse_command_line("ls \"unclosed"),
            Err(ParseError::UnclosedQuote)
        );
    }
}
