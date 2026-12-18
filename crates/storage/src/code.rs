//! Whether a text is code: a command, a snippet, markup or data, rather than prose.
//!
//! Each line is read on its own. A clear sign (`let x = 1;`, `}`, `npm install`) makes it
//! code; a hint (an indent, `return x`, `x = 1`) only counts next to clear signs. Prose is the
//! default: a word in parentheses or a French « ; » is not enough.

/// Lines read at most: a long text tells what it is early on.
const LINES_READ: usize = 200;

/// Typed in a terminal: one of these first, then anything, is a command.
const COMMANDS: [&str; 31] = [
    "apt", "apt-get", "brew", "bun", "bunx", "cargo", "choco", "curl", "deno", "docker", "dotnet",
    "gh", "git", "kubectl", "node", "npm", "npx", "pip", "pip3", "pipx", "pnpm", "python",
    "python3", "rustup", "scoop", "ssh", "sudo", "uv", "wget", "winget", "yarn",
];

/// Also words: a command only with a path, a flag or an operator after them.
const PLAIN_COMMANDS: [&str; 13] = [
    "cat", "cd", "chmod", "code", "cp", "echo", "export", "go", "ls", "mkdir", "mv", "rm", "touch",
];

/// What a line of code starts with, and seldom a line of prose, at least in lowercase.
const KEYWORDS: [&str; 39] = [
    "async",
    "await",
    "case",
    "class",
    "const",
    "def",
    "elif",
    "else",
    "enum",
    "except",
    "export",
    "fn",
    "for",
    "from",
    "func",
    "function",
    "if",
    "impl",
    "import",
    "interface",
    "let",
    "match",
    "mod",
    "package",
    "private",
    "protected",
    "pub",
    "public",
    "return",
    "static",
    "struct",
    "switch",
    "trait",
    "try",
    "type",
    "use",
    "var",
    "while",
    "with",
];

/// Never prose, whatever follows them.
const STRONG_KEYWORDS: [&str; 9] = [
    "def", "elif", "fn", "func", "function", "impl", "#include", "#define", "#!/",
];

/// Operators prose has no use for.
const OPERATORS: [&str; 15] = [
    "=>", "::", "===", "!==", "==", "!=", "&&", "||", "+=", "-=", ":=", "${", "#[", "</", "/>",
];

const SQL: [&str; 8] = [
    "SELECT", "INSERT", "UPDATE", "DELETE", "CREATE", "ALTER", "DROP", "WITH",
];
const SQL_CLAUSES: [&str; 6] = ["FROM", "INTO", "SET", "TABLE", "VALUES", "WHERE"];

pub(crate) fn is_code(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return false;
    }
    if is_object(text) {
        return true;
    }
    let (mut signs, mut hints, mut lines) = (0, 0, 0);
    for line in text.lines().take(LINES_READ) {
        if line.trim().is_empty() {
            continue;
        }
        lines += 1;
        match read(line) {
            Line::Sign => signs += 1,
            Line::Hint => hints += 1,
            Line::Prose => {}
        }
    }
    signs > 0 && (signs + hints) * 2 >= lines
}

#[derive(Debug, PartialEq, Eq)]
enum Line {
    /// Code, whatever surrounds it.
    Sign,
    /// Code if the lines around are.
    Hint,
    Prose,
}

fn read(line: &str) -> Line {
    let indented = line.starts_with(['\t', ' ']);
    let line = line.trim();
    let first = line.split_whitespace().next().unwrap_or_default();
    let keyword = KEYWORDS.contains(&first);
    // `if (`, or code characters further on: not `with love (and hugs)`.
    let keyword_sign = keyword
        && (line[first.len()..].trim_start().starts_with('(')
            || line.contains(['{', '}', '[', ']', '=', ';', '<', '>', '"', '\'']));
    let signs = [
        is_command(line),
        STRONG_KEYWORDS.iter().any(|keyword| {
            line.starts_with(keyword) && (keyword.starts_with('#') || first == *keyword)
        }),
        keyword_sign,
        is_statement(line),
        is_block(line),
        OPERATORS.iter().any(|operator| line.contains(operator)),
        is_call(line),
        is_markup(line),
        is_declaration(line),
        is_sql(line),
        is_python_import(line),
    ];
    if signs.into_iter().any(|sign| sign) {
        Line::Sign
    } else if indented || keyword || is_assignment(line) || is_comment(line) {
        Line::Hint
    } else {
        Line::Prose
    }
}

/// `npm install`, `cd ~/projects`, `$ ls -la`.
fn is_command(line: &str) -> bool {
    let line = line.strip_prefix("$ ").unwrap_or(line);
    let mut words = line.split_whitespace();
    let (Some(first), Some(_)) = (words.next(), words.clone().next()) else {
        return false;
    };
    COMMANDS.contains(&first)
        || (PLAIN_COMMANDS.contains(&first)
            && words.any(|word| {
                word.starts_with('-')
                    || word.contains(['/', '\\', '.', '~', '$', '=', '|', '&', '*', '>'])
            }))
}

/// A statement ended by a semicolon right after code: `let x = 1;`, not `demain ; 14h`.
fn is_statement(line: &str) -> bool {
    line.strip_suffix(';').is_some_and(|rest| {
        !rest.ends_with(char::is_whitespace) && rest.contains(['(', ')', '=', '[', ']', '"', '\''])
    })
}

/// A block opened or closed: `if (x) {`, `}`, `});`, `.btn { color: red; }`.
fn is_block(line: &str) -> bool {
    if line.ends_with('{') {
        return true;
    }
    if line
        .chars()
        .all(|c| matches!(c, '}' | ']' | ')' | ';' | ','))
    {
        return line.contains(['}', ']']);
    }
    // One line holding a whole block: its content ends with `;`, has a `:`, or is empty.
    line.strip_suffix('}')
        .and_then(|rest| rest.rsplit_once('{'))
        .is_some_and(|(_, inside)| {
            let inside = inside.trim();
            inside.is_empty() || inside.ends_with(';') || inside.contains(':')
        })
}

/// A call: `foo()`, `console.log(x)`, `max(a, b)`, but not `friend(s)`.
fn is_call(line: &str) -> bool {
    let line = line.strip_suffix(';').unwrap_or(line);
    let Some(open) = line.find('(') else {
        return false;
    };
    if !line.ends_with(')') {
        return false;
    }
    let Some(callee) = line[..open]
        .rsplit(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | '!')))
        .next()
        .filter(|callee| callee.starts_with(|c: char| c.is_alphabetic() || c == '_'))
    else {
        return false;
    };
    let arguments = &line[open + 1..line.len() - 1];
    let camel = callee
        .chars()
        .zip(callee.chars().skip(1))
        .any(|(a, b)| a.is_lowercase() && b.is_uppercase());
    callee.contains(['.', '_', '!'])
        || camel
        || arguments.is_empty()
        || arguments.contains(['"', '\'', ',', '(', '[', '{', '=', ':'])
}

/// A tag, or a line of them: `<div class="a">`, `</p>`, `<!DOCTYPE html>`, not
/// `<sam@mail.com>`.
fn is_markup(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('<').filter(|_| line.ends_with('>')) else {
        return false;
    };
    let rest = rest.strip_prefix(['/', '!']).unwrap_or(rest);
    let name_end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .unwrap_or(rest.len());
    rest.starts_with(|c: char| c.is_ascii_alphabetic())
        && rest[name_end..].starts_with([' ', '>', '/'])
}

/// A CSS declaration: `color: red;`, its property in lowercase.
fn is_declaration(line: &str) -> bool {
    line.strip_suffix(';')
        .and_then(|rest| rest.split_once(':'))
        .is_some_and(|(property, value)| {
            !property.is_empty()
                && property.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                && !value.trim().is_empty()
        })
}

/// `SELECT * FROM users`, in capitals, or in lowercase with an operator.
fn is_sql(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or_default();
    if SQL.contains(&first) {
        return line
            .split_whitespace()
            .skip(1)
            .any(|word| SQL_CLAUSES.contains(&word));
    }
    SQL.iter().any(|verb| verb.eq_ignore_ascii_case(first)) && line.contains(['*', '=', ';'])
}

/// `from os import path`.
fn is_python_import(line: &str) -> bool {
    let words: Vec<_> = line.split_whitespace().take(4).collect();
    matches!(words.as_slice(), ["from", _, "import", _])
}

/// `x = 1`, `total += item.price`.
fn is_assignment(line: &str) -> bool {
    let Some((target, value)) = line.split_once('=') else {
        return false;
    };
    let target = target
        .trim_end()
        .trim_end_matches(['+', '-', '*', '/', ':']);
    !target.is_empty()
        && !value.starts_with('=')
        && !value.trim().is_empty()
        && target
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '[' | ']'))
}

fn is_comment(line: &str) -> bool {
    ["//", "/*", "*/", "# ", "--"]
        .iter()
        .any(|start| line.starts_with(start))
}

/// JSON, or a JavaScript object: `{"a": 1}`.
fn is_object(text: &str) -> bool {
    text.starts_with('{') && text.ends_with('}') && text.contains("\":")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_code() {
        for text in [
            "npm install",
            "cargo build --release",
            "git commit -m \"wip\"",
            "pnpm dlx shadcn@latest add button",
            "docker run -it ubuntu",
            "cd ~/projects",
            "ls -la",
            "$ npm run dev",
            "python -m venv .venv",
            "winget install Microsoft.PowerToys",
            "go run main.go",
        ] {
            assert!(is_code(text), "{text}");
        }
    }

    #[test]
    fn snippets_are_code() {
        for text in [
            "const x = 1;",
            "let total = items.len();",
            "console.log(x)",
            "foo()",
            "print(\"hi\")",
            "x => x * 2",
            "std::mem::take(&mut x)",
            "#include <stdio.h>",
            "if (a && b) {",
            "fn main() { }",
            "SELECT * FROM users WHERE id = 1",
            "select * from users",
            "<div class=\"a\">x</div>",
            ".btn { color: red; }",
            "{\"a\": 1}",
            "import React from 'react';",
            "<!DOCTYPE html>",
            "max(a, b)",
            "useState()",
        ] {
            assert!(is_code(text), "{text}");
        }
    }

    #[test]
    fn blocks_of_code_are_code() {
        for text in [
            "def greet(name):\n    return f\"Hello {name}\"",
            "from os import path\nprint(path)",
            ".btn {\n  color: red;\n}",
            "<ul>\n  <li>One</li>\n</ul>",
            "#[derive(Debug)]\nstruct Foo {\n    bar: u32,\n}",
            "#!/bin/bash\necho hi",
            "{\n  \"name\": \"mimiq\",\n  \"version\": \"2.0.0\"\n}",
            "for item in items:\n    total += item.price\nprint(total)",
        ] {
            assert!(is_code(text), "{text}");
        }
    }

    #[test]
    fn prose_is_not_code() {
        for text in [
            "Rendez-vous demain ; 14h",
            "ok ;)",
            "Merci :)",
            "See you (maybe) tomorrow",
            "Bring your friend(s)",
            "I love C++ and Rust",
            "Note: call Bob {urgent}",
            "A -> B",
            "Hello, world!",
            "Prix : 12 € (TTC)",
            "Select one from the list",
            "Go to the store",
            "go home",
            "echo chamber",
            "12 rue des Lilas, 75011 Paris",
            "3.14",
            "x = 1",
            "Import duties apply.",
            "Total = 45 €",
            "Hi Sam,\n\nThanks for the notes (very helpful).\nLet's talk tomorrow; I'm free at 3.\n\nBest,\nAlex",
            "- apples;\n- pears;\n- grapes",
            "# Shopping list\n\nMilk\nEggs",
            "<sam@mail.com>",
            "with love (and hugs)",
            "for example:\nthe cat",
        ] {
            assert!(!is_code(text), "{text}");
        }
    }
}
