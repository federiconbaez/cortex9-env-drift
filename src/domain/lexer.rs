//! Lexers mínimos por lenguaje: lo suficiente para separar código de comentarios y strings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tok {
    Ident(String),
    Str(String),
    Punct(char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CLike {
    Rust,
    Go,
    Js,
}

struct Cur<'a> {
    s: &'a [char],
    i: usize,
    line: u32,
}

impl Cur<'_> {
    fn peek(&self, k: usize) -> Option<char> {
        self.s.get(self.i + k).copied()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.s.get(self.i).copied()?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }
    fn starts(&self, pat: &str) -> bool {
        pat.chars()
            .enumerate()
            .all(|(k, c)| self.peek(k) == Some(c))
    }
}

fn is_ident_start(c: char, lang: CLike) -> bool {
    c.is_alphabetic() || c == '_' || (lang == CLike::Js && c == '$')
}

fn is_ident(c: char, lang: CLike) -> bool {
    is_ident_start(c, lang) || c.is_ascii_digit()
}

/// String con escapes `\` terminado en `q`. Devuelve el contenido sin las comillas.
fn quoted(c: &mut Cur, q: char, escapes: bool) -> String {
    let mut out = String::new();
    while let Some(ch) = c.bump() {
        if escapes && ch == '\\' {
            if let Some(n) = c.bump() {
                out.push(n);
            }
            continue;
        }
        if ch == q {
            break;
        }
        out.push(ch);
    }
    out
}

fn regex_allowed(prev: Option<&Token>) -> bool {
    match prev.map(|t| &t.tok) {
        None => true,
        Some(Tok::Punct(p)) => "(,=:[!&|?{};+-*%<>~^".contains(*p),
        Some(Tok::Ident(w)) => matches!(
            w.as_str(),
            "return" | "typeof" | "case" | "do" | "else" | "in" | "of"
        ),
        Some(Tok::Str(_)) => false,
    }
}

pub fn lex_clike(src: &str, lang: CLike) -> Vec<Token> {
    let chars: Vec<char> = src.chars().collect();
    let mut c = Cur {
        s: &chars,
        i: 0,
        line: 1,
    };
    let mut out: Vec<Token> = Vec::new();
    lex_clike_into(&mut c, lang, &mut out, false);
    out
}

/// Lexea hasta fin de entrada o, si `until_brace`, hasta la `}` que cierra una interpolación `${…}` de JS.
fn lex_clike_into(c: &mut Cur, lang: CLike, out: &mut Vec<Token>, until_brace: bool) {
    let mut depth = 0usize;
    while let Some(ch) = c.peek(0) {
        let line = c.line;
        if ch.is_whitespace() {
            c.bump();
        } else if c.starts("//") {
            while let Some(x) = c.peek(0) {
                if x == '\n' {
                    break;
                }
                c.bump();
            }
        } else if c.starts("/*") {
            c.bump();
            c.bump();
            let mut nest = 1;
            while nest > 0 && c.peek(0).is_some() {
                if lang == CLike::Rust && c.starts("/*") {
                    nest += 1;
                    c.bump();
                } else if c.starts("*/") {
                    nest -= 1;
                    c.bump();
                }
                c.bump();
            }
        } else if lang == CLike::Rust && (ch == 'r' || ch == 'b') && raw_string_ahead(c) {
            if ch == 'b' {
                c.bump();
            }
            c.bump(); // r
            let mut hashes = 0;
            while c.peek(0) == Some('#') {
                hashes += 1;
                c.bump();
            }
            c.bump(); // "
            let mut s = String::new();
            loop {
                match c.bump() {
                    None => break,
                    Some('"') if (0..hashes).all(|k| c.peek(k) == Some('#')) => {
                        for _ in 0..hashes {
                            c.bump();
                        }
                        break;
                    }
                    Some(x) => s.push(x),
                }
            }
            out.push(Token {
                tok: Tok::Str(s),
                line,
            });
        } else if lang == CLike::Rust && ch == 'b' && c.peek(1) == Some('"') {
            c.bump();
            c.bump();
            let s = quoted(c, '"', true);
            out.push(Token {
                tok: Tok::Str(s),
                line,
            });
        } else if ch == '"' {
            c.bump();
            let s = quoted(c, '"', true);
            out.push(Token {
                tok: Tok::Str(s),
                line,
            });
        } else if ch == '`' && lang == CLike::Go {
            c.bump();
            let s = quoted(c, '`', false);
            out.push(Token {
                tok: Tok::Str(s),
                line,
            });
        } else if ch == '`' && lang == CLike::Js {
            c.bump();
            let mut s = String::new();
            loop {
                match c.peek(0) {
                    None => break,
                    Some('\\') => {
                        c.bump();
                        if let Some(n) = c.bump() {
                            s.push(n);
                        }
                    }
                    Some('`') => {
                        c.bump();
                        break;
                    }
                    Some('$') if c.peek(1) == Some('{') => {
                        c.bump();
                        c.bump();
                        lex_clike_into(c, lang, out, true);
                    }
                    Some(_) => s.push(c.bump().unwrap_or_default()),
                }
            }
            out.push(Token {
                tok: Tok::Str(s),
                line,
            });
        } else if ch == '\'' {
            if lang == CLike::Rust && !rust_char_ahead(c) {
                // lifetime o etiqueta: `'a`
                c.bump();
                out.push(Token {
                    tok: Tok::Punct('\''),
                    line,
                });
                continue;
            }
            c.bump();
            let s = quoted(c, '\'', true);
            out.push(Token {
                tok: Tok::Str(s),
                line,
            });
        } else if ch == '/' && lang == CLike::Js && regex_allowed(out.last()) {
            c.bump();
            let mut in_class = false;
            while let Some(x) = c.bump() {
                match x {
                    '\\' => {
                        c.bump();
                    }
                    '[' => in_class = true,
                    ']' => in_class = false,
                    '/' if !in_class => break,
                    '\n' => break,
                    _ => {}
                }
            }
            while c.peek(0).is_some_and(|x| x.is_ascii_alphabetic()) {
                c.bump();
            }
        } else if is_ident_start(ch, lang) {
            let mut s = String::new();
            while let Some(x) = c.peek(0).filter(|x| is_ident(*x, lang)) {
                s.push(x);
                c.bump();
            }
            out.push(Token {
                tok: Tok::Ident(s),
                line,
            });
        } else if ch.is_ascii_digit() {
            while c
                .peek(0)
                .is_some_and(|x| x.is_ascii_alphanumeric() || x == '_' || x == '.')
            {
                c.bump();
            }
        } else {
            c.bump();
            if until_brace {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                }
            }
            out.push(Token {
                tok: Tok::Punct(ch),
                line,
            });
        }
    }
}

fn raw_string_ahead(c: &Cur) -> bool {
    let mut k = if c.peek(0) == Some('b') { 1 } else { 0 };
    if c.peek(k) != Some('r') {
        return false;
    }
    k += 1;
    while c.peek(k) == Some('#') {
        k += 1;
    }
    c.peek(k) == Some('"') && !c.peek_prev_is_ident()
}

impl Cur<'_> {
    fn peek_prev_is_ident(&self) -> bool {
        self.i > 0
            && self
                .s
                .get(self.i - 1)
                .is_some_and(|p| p.is_alphanumeric() || *p == '_')
    }
}

/// `'x'`, `'\n'`, `'\u{1F600}'` son chars; `'a` (sin cierre inmediato) es lifetime.
fn rust_char_ahead(c: &Cur) -> bool {
    matches!(
        (c.peek(1), c.peek(2)),
        (Some('\\'), _) | (Some(_), Some('\''))
    )
}

pub fn lex_python(src: &str) -> Vec<Token> {
    let chars: Vec<char> = src.chars().collect();
    let mut c = Cur {
        s: &chars,
        i: 0,
        line: 1,
    };
    let mut out = Vec::new();
    while let Some(ch) = c.peek(0) {
        let line = c.line;
        if ch == '#' {
            while c.peek(0).is_some_and(|x| x != '\n') {
                c.bump();
            }
        } else if ch.is_whitespace() {
            c.bump();
        } else if let Some((plen, raw)) = py_string_prefix(&c) {
            for _ in 0..plen {
                c.bump();
            }
            let q = c.bump().unwrap_or('"');
            let triple = c.peek(0) == Some(q) && c.peek(1) == Some(q);
            let mut s = String::new();
            if triple {
                c.bump();
                c.bump();
                loop {
                    match c.peek(0) {
                        None => break,
                        Some('\\') if !raw => {
                            c.bump();
                            c.bump();
                        }
                        Some(x) if x == q && c.peek(1) == Some(q) && c.peek(2) == Some(q) => {
                            c.bump();
                            c.bump();
                            c.bump();
                            break;
                        }
                        Some(_) => s.push(c.bump().unwrap_or_default()),
                    }
                }
            } else {
                while let Some(x) = c.bump() {
                    if x == '\\' {
                        if let Some(n) = c.bump() {
                            if raw {
                                s.push('\\');
                            }
                            s.push(n);
                        }
                        continue;
                    }
                    if x == q || x == '\n' {
                        break;
                    }
                    s.push(x);
                }
            }
            out.push(Token {
                tok: Tok::Str(s),
                line,
            });
        } else if ch.is_alphabetic() || ch == '_' {
            let mut s = String::new();
            while let Some(x) = c.peek(0).filter(|x| x.is_alphanumeric() || *x == '_') {
                s.push(x);
                c.bump();
            }
            out.push(Token {
                tok: Tok::Ident(s),
                line,
            });
        } else if ch.is_ascii_digit() {
            while c
                .peek(0)
                .is_some_and(|x| x.is_ascii_alphanumeric() || x == '_' || x == '.')
            {
                c.bump();
            }
        } else {
            c.bump();
            out.push(Token {
                tok: Tok::Punct(ch),
                line,
            });
        }
    }
    out
}

/// Si en la posición actual empieza un string de Python, devuelve (largo del prefijo, es_raw).
fn py_string_prefix(c: &Cur) -> Option<(usize, bool)> {
    if c.peek_prev_is_ident() {
        return None;
    }
    let mut k = 0;
    let mut raw = false;
    while k < 2 {
        match c.peek(k) {
            Some(x) if "rRbBuUfF".contains(x) => {
                raw |= x == 'r' || x == 'R';
                k += 1;
            }
            _ => break,
        }
    }
    matches!(c.peek(k), Some('"') | Some('\'')).then_some((k, raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idents(t: &[Token]) -> Vec<String> {
        t.iter()
            .filter_map(|t| {
                if let Tok::Ident(s) = &t.tok {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .collect()
    }
    fn strs(t: &[Token]) -> Vec<String> {
        t.iter()
            .filter_map(|t| {
                if let Tok::Str(s) = &t.tok {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    #[test]
    fn rust_comments_raw_strings_and_lifetimes() {
        let src = "/* a /* nested */ env */ fn f<'a>(x: &'a str) { let c = '\"'; let r = r#\"dice \"env::var\"\"#; } // env";
        let t = lex_clike(src, CLike::Rust);
        assert!(!idents(&t).contains(&"env".to_string()));
        assert_eq!(strs(&t), ["\"", "dice \"env::var\""]);
        assert!(idents(&t).contains(&"str".to_string()));
    }

    #[test]
    fn go_backticks_and_lines() {
        let t = lex_clike("x := `a\nb`\n// os.Getenv(\"NO\")\ny", CLike::Go);
        assert_eq!(strs(&t), ["a\nb"]);
        assert_eq!(t.last().unwrap().line, 4);
    }

    #[test]
    fn js_template_interpolation_and_regex() {
        let t = lex_clike(
            "const u = `http://${process.env.HOST}:${p}`; const re = /\"[a-z]'/g; f(\"x\")",
            CLike::Js,
        );
        let ids = idents(&t);
        assert!(ids.contains(&"HOST".to_string()) && ids.contains(&"p".to_string()));
        assert_eq!(strs(&t).last().unwrap(), "x");
    }

    #[test]
    fn python_prefixes_and_triple_quotes() {
        let t = lex_python(
            "s = r'\\d+' # os.getenv('NO')\nd = \"\"\"os.environ['NO']\n\"\"\"\nf = f\"{x}\"\nos",
        );
        assert_eq!(strs(&t), ["\\d+", "os.environ['NO']\n", "{x}"]);
        assert_eq!(idents(&t), ["s", "d", "f", "os"]);
        assert_eq!(t.last().unwrap().line, 5);
    }
}
