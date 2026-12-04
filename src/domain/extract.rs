//! Extracción de usos de variables de entorno sobre tokens (o texto, para shell).
use super::lexer::{lex_clike, lex_python, CLike, Tok, Token};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Rust,
    Go,
    Python,
    Js,
    Shell,
}

impl Lang {
    pub fn from_path(path: &str) -> Option<Lang> {
        let ext = path.rsplit_once('.').map(|(_, e)| e)?;
        Some(match ext {
            "rs" => Lang::Rust,
            "go" => Lang::Go,
            "py" => Lang::Python,
            "js" | "mjs" | "cjs" | "jsx" | "ts" | "mts" | "cts" | "tsx" => Lang::Js,
            "sh" | "bash" | "zsh" => Lang::Shell,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Use {
    /// `None` si la clave no es un literal (búsqueda dinámica).
    pub name: Option<String>,
    pub line: u32,
    pub has_default: bool,
}

pub fn extract(lang: Lang, src: &str) -> Vec<Use> {
    match lang {
        Lang::Rust => rust(&lex_clike(src, CLike::Rust)),
        Lang::Go => go(&lex_clike(src, CLike::Go)),
        Lang::Js => js(&lex_clike(src, CLike::Js)),
        Lang::Python => python(&lex_python(src)),
        Lang::Shell => shell(src),
    }
}

fn is_id(t: Option<&Token>, w: &str) -> bool {
    matches!(t.map(|t| &t.tok), Some(Tok::Ident(s)) if s == w)
}

fn is_p(t: Option<&Token>, p: char) -> bool {
    matches!(t.map(|t| &t.tok), Some(Tok::Punct(c)) if *c == p)
}

fn str_at(t: Option<&Token>) -> Option<String> {
    match t.map(|t| &t.tok) {
        Some(Tok::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Argumento de llamada en `i` (justo tras el paréntesis): literal o dinámico; y si hay segundo argumento.
fn call_arg(t: &[Token], i: usize) -> (Option<String>, bool) {
    let name = if is_p(t.get(i + 1), ')') || is_p(t.get(i + 1), ',') {
        str_at(t.get(i))
    } else {
        None
    };
    let second = is_p(t.get(i + 1), ',');
    (name, second)
}

fn rust(t: &[Token]) -> Vec<Use> {
    let mut out = Vec::new();
    for i in 0..t.len() {
        // env::var("X") / env::var_os("X")
        if is_id(t.get(i), "env") && is_p(t.get(i + 1), ':') && is_p(t.get(i + 2), ':') {
            if let Some(Tok::Ident(f)) = t.get(i + 3).map(|x| &x.tok) {
                if (f == "var" || f == "var_os") && is_p(t.get(i + 4), '(') {
                    let (name, _) = call_arg(t, i + 5);
                    // `.unwrap_or(..)`, `.ok()`, `.unwrap_or_default()` tras el `)` indican valor por defecto.
                    let close = (i + 5..t.len())
                        .find(|&k| is_p(t.get(k), ')'))
                        .unwrap_or(i + 5);
                    let has_default = is_p(t.get(close + 1), '.')
                        && matches!(t.get(close + 2).map(|x| &x.tok),
                            Some(Tok::Ident(m)) if m.starts_with("unwrap_or") || m == "ok" || m == "is_ok" || m == "is_err");
                    out.push(Use {
                        name,
                        line: t[i].line,
                        has_default,
                    });
                }
            }
        }
        // env!("X") / option_env!("X")
        if (is_id(t.get(i), "env") || is_id(t.get(i), "option_env"))
            && is_p(t.get(i + 1), '!')
            && is_p(t.get(i + 2), '(')
            && !is_p(i.checked_sub(1).and_then(|k| t.get(k)), ':')
        {
            let (name, _) = call_arg(t, i + 3);
            out.push(Use {
                name,
                line: t[i].line,
                has_default: is_id(t.get(i), "option_env"),
            });
        }
    }
    out
}

fn go(t: &[Token]) -> Vec<Use> {
    let mut out = Vec::new();
    for i in 0..t.len() {
        if is_id(t.get(i), "os") && is_p(t.get(i + 1), '.') && is_p(t.get(i + 3), '(') {
            let lookup = is_id(t.get(i + 2), "LookupEnv");
            if is_id(t.get(i + 2), "Getenv") || lookup {
                let (name, _) = call_arg(t, i + 4);
                out.push(Use {
                    name,
                    line: t[i].line,
                    has_default: lookup,
                });
            }
        }
    }
    out
}

fn python(t: &[Token]) -> Vec<Use> {
    let mut out = Vec::new();
    for i in 0..t.len() {
        let prev_dot = is_p(i.checked_sub(1).and_then(|k| t.get(k)), '.');
        let qualified_os = i >= 2 && is_p(t.get(i - 1), '.') && is_id(t.get(i - 2), "os");
        let ok_receiver = !prev_dot || qualified_os;
        if is_id(t.get(i), "getenv") && ok_receiver && is_p(t.get(i + 1), '(') {
            let (name, second) = call_arg(t, i + 2);
            out.push(Use {
                name,
                line: t[i].line,
                has_default: second,
            });
        }
        if is_id(t.get(i), "environ") && ok_receiver {
            if is_p(t.get(i + 1), '[') {
                let name = if is_p(t.get(i + 3), ']') {
                    str_at(t.get(i + 2))
                } else {
                    None
                };
                // `environ["X"] = ...` es una asignación, no una lectura.
                let assign = is_p(t.get(i + 4), '=') && !is_p(t.get(i + 5), '=');
                if !assign {
                    out.push(Use {
                        name,
                        line: t[i].line,
                        has_default: false,
                    });
                }
            } else if is_p(t.get(i + 1), '.') && is_p(t.get(i + 3), '(') {
                if let Some(Tok::Ident(m)) = t.get(i + 2).map(|x| &x.tok) {
                    if m == "get" || m == "setdefault" || m == "pop" {
                        let (name, second) = call_arg(t, i + 4);
                        out.push(Use {
                            name,
                            line: t[i].line,
                            has_default: second || m == "setdefault",
                        });
                    }
                }
            }
        }
    }
    out
}

fn js(t: &[Token]) -> Vec<Use> {
    let mut out = Vec::new();
    for i in 0..t.len() {
        let base = if is_id(t.get(i), "process")
            && is_p(t.get(i + 1), '.')
            && is_id(t.get(i + 2), "env")
        {
            Some(i + 3)
        } else if is_id(t.get(i), "import")
            && is_p(t.get(i + 1), '.')
            && is_id(t.get(i + 2), "meta")
            && is_p(t.get(i + 3), '.')
            && is_id(t.get(i + 4), "env")
        {
            Some(i + 5)
        } else {
            None
        };
        let Some(j) = base else { continue };
        let default_after = |k: usize| {
            (is_p(t.get(k), '?') && is_p(t.get(k + 1), '?'))
                || (is_p(t.get(k), '|') && is_p(t.get(k + 1), '|'))
        };
        if is_p(t.get(j), '.') {
            if let Some(Tok::Ident(n)) = t.get(j + 1).map(|x| &x.tok) {
                out.push(Use {
                    name: Some(n.clone()),
                    line: t[i].line,
                    has_default: default_after(j + 2),
                });
            }
        } else if is_p(t.get(j), '[') {
            let name = if is_p(t.get(j + 2), ']') {
                str_at(t.get(j + 1))
            } else {
                None
            };
            out.push(Use {
                name,
                line: t[i].line,
                has_default: default_after(j + 3),
            });
        } else if i >= 2 && is_p(t.get(i - 1), '=') && is_p(t.get(i - 2), '}') {
            // const { A, B: b, C = "x" } = process.env
            let mut k = i - 2;
            let mut depth = 0;
            let mut names = Vec::new();
            while k > 0 {
                k -= 1;
                match &t[k].tok {
                    Tok::Punct('}') => depth += 1,
                    Tok::Punct('{') if depth == 0 => break,
                    Tok::Punct('{') => depth -= 1,
                    Tok::Ident(n) if depth == 0 => {
                        let before = k.checked_sub(1).and_then(|b| t.get(b));
                        if is_p(before, '{') || is_p(before, ',') {
                            let has_default = is_p(t.get(k + 1), '=');
                            names.push(Use {
                                name: Some(n.clone()),
                                line: t[k].line,
                                has_default,
                            });
                        }
                    }
                    _ => {}
                }
            }
            names.reverse();
            out.extend(names);
        }
    }
    out
}

/// Variables que el sistema o el shell definen siempre: no se exige declararlas.
pub const SYSTEM_VARS: &[&str] = &[
    "HOME",
    "PATH",
    "USER",
    "PWD",
    "OLDPWD",
    "SHELL",
    "TERM",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    "HOSTNAME",
    "UID",
    "EUID",
    "PPID",
    "RANDOM",
    "LINENO",
    "SECONDS",
    "BASH_SOURCE",
    "BASH_VERSION",
    "IFS",
    "OSTYPE",
    "CI",
    "EDITOR",
    "PAGER",
];

fn shell(src: &str) -> Vec<Use> {
    let mut uses = Vec::new();
    let mut assigned: BTreeSet<String> = BTreeSet::new();
    let lines: Vec<&str> = src.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let ln = i as u32 + 1;
        let cs: Vec<char> = line.chars().collect();
        let mut k = 0;
        let mut in_dq = false;
        let mut heredoc: Option<(String, bool)> = None;
        let mut word_start = true;
        while k < cs.len() {
            let c = cs[k];
            if !in_dq && c == '#' && word_start {
                break;
            }
            if !in_dq && c == '\'' {
                k += 1;
                while k < cs.len() && cs[k] != '\'' {
                    k += 1;
                }
                k += 1;
                word_start = false;
                continue;
            }
            if c == '\\' {
                k += 2;
                continue;
            }
            if c == '"' {
                in_dq = !in_dq;
                k += 1;
                word_start = false;
                continue;
            }
            if !in_dq && c == '<' && cs.get(k + 1) == Some(&'<') && cs.get(k + 2) != Some(&'<') {
                let rest: String = cs[k + 2..].iter().collect();
                let rest = rest.trim_start_matches('-').trim_start();
                let quoted = rest.starts_with('\'') || rest.starts_with('"');
                let tag: String = rest
                    .trim_matches(|x| x == '\'' || x == '"')
                    .chars()
                    .take_while(|x| x.is_alphanumeric() || *x == '_')
                    .collect();
                if !tag.is_empty() {
                    heredoc = Some((tag, quoted));
                }
            }
            if c == '$' {
                let (name, len, has_default) = shell_param(&cs[k + 1..]);
                if let Some(n) = name {
                    uses.push((n, ln, has_default));
                }
                k += 1 + len;
                word_start = false;
                continue;
            }
            if word_start && !in_dq && (c.is_ascii_alphabetic() || c == '_') {
                let mut e = k;
                while e < cs.len() && (cs[e].is_ascii_alphanumeric() || cs[e] == '_') {
                    e += 1;
                }
                let word: String = cs[k..e].iter().collect();
                if cs.get(e) == Some(&'=') {
                    assigned.insert(word);
                } else if matches!(
                    word.as_str(),
                    "export" | "local" | "readonly" | "declare" | "read" | "for"
                ) {
                    for w in cs[e..].iter().collect::<String>().split_whitespace() {
                        let n: String = w
                            .chars()
                            .take_while(|x| x.is_ascii_alphanumeric() || *x == '_')
                            .collect();
                        if !n.is_empty() && !n.starts_with('-') && n != "in" {
                            assigned.insert(n);
                        }
                        if word == "for" {
                            break;
                        }
                    }
                }
                k = e;
                word_start = false;
                continue;
            }
            word_start = c.is_whitespace() || ";|&(){}".contains(c);
            k += 1;
        }
        i += 1;
        if let Some((tag, quoted)) = heredoc {
            while i < lines.len() && lines[i].trim() != tag {
                if !quoted {
                    let cs: Vec<char> = lines[i].chars().collect();
                    let mut k = 0;
                    while k < cs.len() {
                        if cs[k] == '$' {
                            let (name, len, d) = shell_param(&cs[k + 1..]);
                            if let Some(n) = name {
                                uses.push((n, i as u32 + 1, d));
                            }
                            k += len;
                        }
                        k += 1;
                    }
                }
                i += 1;
            }
            i += 1;
        }
    }
    uses.into_iter()
        .filter(|(n, _, _)| {
            n.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        })
        .filter(|(n, _, _)| n.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
        .filter(|(n, _, _)| !assigned.contains(n) && !SYSTEM_VARS.contains(&n.as_str()))
        .map(|(n, line, has_default)| Use {
            name: Some(n),
            line,
            has_default,
        })
        .collect()
}

/// Tras un `$`: `NAME`, `{NAME}`, `{NAME:-x}`… Devuelve (nombre, caracteres consumidos, tiene_default).
fn shell_param(cs: &[char]) -> (Option<String>, usize, bool) {
    if cs.first() == Some(&'{') {
        let mut e = 1;
        while e < cs.len() && (cs[e].is_ascii_alphanumeric() || cs[e] == '_') {
            e += 1;
        }
        let name: String = cs[1..e].iter().collect();
        let has_default = matches!(
            (cs.get(e), cs.get(e + 1)),
            (Some(':'), Some('-' | '=')) | (Some('-' | '='), _)
        );
        let close = cs
            .iter()
            .position(|c| *c == '}')
            .map(|p| p + 1)
            .unwrap_or(cs.len());
        return ((!name.is_empty()).then_some(name), close, has_default);
    }
    let mut e = 0;
    while e < cs.len() && (cs[e].is_ascii_alphanumeric() || cs[e] == '_') {
        e += 1;
    }
    let name: String = cs[..e].iter().collect();
    (
        (!name.is_empty() && !name.chars().next().is_some_and(|c| c.is_ascii_digit()))
            .then_some(name),
        e,
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[Use]) -> Vec<String> {
        v.iter()
            .map(|u| u.name.clone().unwrap_or_else(|| "<dyn>".into()))
            .collect()
    }

    #[test]
    fn rust_forms_and_defaults() {
        let src = r#"
            let a = env::var("DB_URL")?;
            let b = env::var("PORT").unwrap_or("8080".into());
            let c = env!("BUILD_SHA");
            let d = option_env!("FEATURE_X");
            let e = env::var(key);
            // env::var("COMMENTED")
            let s = "env::var(\"IN_STRING\")";
        "#;
        let u = extract(Lang::Rust, src);
        assert_eq!(
            names(&u),
            ["DB_URL", "PORT", "BUILD_SHA", "FEATURE_X", "<dyn>"]
        );
        assert_eq!(
            u.iter().map(|x| x.has_default).collect::<Vec<_>>(),
            [false, true, false, true, false]
        );
    }

    #[test]
    fn go_forms() {
        let u = extract(Lang::Go, "a := os.Getenv(\"API_KEY\")\nv, ok := os.LookupEnv(\"REGION\")\nx := os.Getenv(k)\ns := `os.Getenv(\"NO\")`");
        assert_eq!(names(&u), ["API_KEY", "REGION", "<dyn>"]);
    }

    #[test]
    fn python_forms() {
        let src = "import os\nfrom os import environ, getenv\na = os.environ['A']\nb = os.environ.get('B', 'x')\nc = getenv(\"C\")\nos.environ['SET_ONLY'] = '1'\nd = self.environ['NOT_OS']\ne = environ.get(name)\n# os.getenv('NO')\n";
        let u = extract(Lang::Python, src);
        assert_eq!(names(&u), ["A", "B", "C", "<dyn>"]);
        assert!(u[1].has_default);
    }

    #[test]
    fn js_forms_and_destructuring() {
        let src = "const a = process.env.API_URL ?? 'x';\nconst b = process.env['TOKEN'];\nconst { DB_HOST, DB_PORT = '5432', LOG: lvl } = process.env;\nconst c = import.meta.env.VITE_KEY;\nconst d = process.env[name];\n// process.env.NO\n";
        let u = extract(Lang::Js, src);
        assert_eq!(
            names(&u),
            ["API_URL", "TOKEN", "DB_HOST", "DB_PORT", "LOG", "VITE_KEY", "<dyn>"]
        );
        assert!(u[0].has_default && u[3].has_default && !u[2].has_default);
    }

    #[test]
    fn shell_forms() {
        let src = "#!/bin/sh\n# $COMMENTED\nLOCAL=1\necho \"$LOCAL ${DEPLOY_ENV:-dev} $HOME\"\necho '$SINGLE_QUOTED'\ncurl -H \"Authorization: $API_TOKEN\" $URL_BASE/x\nfor F in *; do echo $F; done\ncat <<'EOF'\n$IN_QUOTED_HEREDOC\nEOF\ncat <<EOF\n$IN_HEREDOC\nEOF\necho $1 $lower\n";
        let u = extract(Lang::Shell, src);
        assert_eq!(
            names(&u),
            ["DEPLOY_ENV", "API_TOKEN", "URL_BASE", "IN_HEREDOC"]
        );
        assert!(u[0].has_default);
    }

    #[test]
    fn lang_from_path() {
        assert_eq!(Lang::from_path("a/b.tsx"), Some(Lang::Js));
        assert_eq!(Lang::from_path("x.sh"), Some(Lang::Shell));
        assert_eq!(Lang::from_path("Makefile"), None);
    }
}
