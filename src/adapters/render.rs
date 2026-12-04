use crate::domain::reconcile::{Finding, Report};
use crate::ports::Renderer;
use std::fmt::Write;

pub struct Text;

fn sites(f: &Finding) -> String {
    let mut v: Vec<String> = f
        .sites
        .iter()
        .take(3)
        .map(|s| format!("{}:{}", s.file, s.line))
        .collect();
    if f.sites.len() > 3 {
        v.push(format!("+{}", f.sites.len() - 3));
    }
    v.join(", ")
}

impl Renderer for Text {
    fn render(&self, r: &Report) -> String {
        let mut o = String::new();
        let _ = writeln!(
            o,
            "{} variables usadas · {} declaradas · {} faltantes · {} sólo en CI · {} muertas · {} dinámicas",
            r.used,
            r.declared,
            r.missing.len(),
            r.ci_only.len(),
            r.dead.len(),
            r.dynamic.len()
        );
        if !r.missing.is_empty() {
            let _ = writeln!(o, "\nfaltan en .env.example / compose / CI:");
            for f in &r.missing {
                let d = if f.all_defaulted {
                    " (tiene default)"
                } else {
                    ""
                };
                let _ = writeln!(o, "  {}{}  ← {}", f.name, d, sites(f));
            }
        }
        if !r.ci_only.is_empty() {
            let _ = writeln!(o, "\nsólo declaradas en CI (en local fallan):");
            for f in &r.ci_only {
                let _ = writeln!(o, "  {}  ← {}", f.name, sites(f));
            }
        }
        if !r.dead.is_empty() {
            let _ = writeln!(o, "\nmuertas (declaradas, nadie las lee):");
            for d in &r.dead {
                let _ = writeln!(o, "  {}  ({}:{})", d.name, d.file, d.line);
            }
        }
        if !r.dynamic.is_empty() {
            let _ = writeln!(o, "\nlecturas dinámicas (no verificables):");
            for s in &r.dynamic {
                let _ = writeln!(o, "  {}:{}", s.file, s.line);
            }
        }
        o
    }
}

pub struct Json;

impl Renderer for Json {
    fn render(&self, r: &Report) -> String {
        serde_json::to_string_pretty(r).expect("informe serializable") + "\n"
    }
}
