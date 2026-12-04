//! Parsers de declaraciones: `.env` de ejemplo y bloques `environment`/`env` en YAML.
use crate::domain::reconcile::{Declaration, Origin};
use serde::Deserialize;
use serde_yaml::Value;

pub fn parse_env_file(text: &str, file: &str) -> Vec<Declaration> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        // `# FOO=bar` comentado sigue documentando la variable.
        let line = line.strip_prefix('#').map(str::trim).unwrap_or(line);
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((k, _)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        if !k.is_empty()
            && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !k.starts_with(|c: char| c.is_ascii_digit())
        {
            out.push(Declaration {
                name: k.to_string(),
                origin: Origin::EnvFile,
                file: file.to_string(),
                line: i as u32 + 1,
            });
        }
    }
    out
}

fn line_of(text: &str, key: &str) -> u32 {
    text.lines()
        .position(|l| {
            let t = l.trim_start().trim_start_matches("- ");
            t.starts_with(&format!("{key}:"))
                || t.starts_with(&format!("{key}="))
                || t.starts_with(&format!("\"{key}"))
        })
        .map(|p| p as u32 + 1)
        .unwrap_or(0)
}

/// Recorre todo el documento y toma cualquier mapa o lista bajo una clave `env` o `environment`.
pub fn parse_yaml_env(
    text: &str,
    file: &str,
    origin: Origin,
) -> Result<Vec<Declaration>, serde_yaml::Error> {
    let mut out = Vec::new();
    for doc in serde_yaml::Deserializer::from_str(text) {
        let v = Value::deserialize(doc)?;
        visit(&v, &mut |name| {
            out.push(Declaration {
                name: name.to_string(),
                origin,
                file: file.to_string(),
                line: line_of(text, name),
            })
        });
    }
    Ok(out)
}

fn visit(v: &Value, f: &mut impl FnMut(&str)) {
    match v {
        Value::Mapping(m) => {
            for (k, val) in m {
                let key = k.as_str().unwrap_or_default();
                if key == "env" || key == "environment" {
                    match val {
                        Value::Mapping(env) => {
                            for k in env.keys().filter_map(|k| k.as_str()) {
                                f(k);
                            }
                        }
                        Value::Sequence(items) => {
                            for it in items.iter().filter_map(|i| i.as_str()) {
                                f(it.split('=').next().unwrap_or(it).trim());
                            }
                        }
                        _ => {}
                    }
                } else {
                    visit(val, f);
                }
            }
        }
        Value::Sequence(s) => {
            for x in s {
                visit(x, f);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_file_forms() {
        let d = parse_env_file("# comentario libre\nDB_URL=postgres://\nexport PORT=8080\n# OPTIONAL_FLAG=1\n1BAD=x\nnot a var\n", ".env.example");
        let n: Vec<&str> = d.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(n, ["DB_URL", "PORT", "OPTIONAL_FLAG"]);
        assert_eq!(d[1].line, 3);
    }

    #[test]
    fn compose_list_and_map_and_workflow_levels() {
        let compose = "services:\n  api:\n    environment:\n      - DB_URL=x\n      - PORT\n  worker:\n    environment:\n      QUEUE: q\n";
        let n: Vec<String> = parse_yaml_env(compose, "c.yml", Origin::Compose)
            .unwrap()
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert_eq!(n, ["DB_URL", "PORT", "QUEUE"]);
        let wf = "env:\n  TOP: 1\njobs:\n  t:\n    env:\n      JOB: 2\n    steps:\n      - run: x\n        env:\n          STEP: 3\n";
        let n: Vec<String> = parse_yaml_env(wf, "w.yml", Origin::Ci)
            .unwrap()
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert_eq!(n, ["TOP", "JOB", "STEP"]);
    }
}
