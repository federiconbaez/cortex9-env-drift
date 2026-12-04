//! Cruce de usos en código contra declaraciones (archivos de ejemplo, compose, CI).
use super::extract::{Lang, Use};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    EnvFile,
    Compose,
    Ci,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Declaration {
    pub name: String,
    pub origin: Origin,
    pub file: String,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Site {
    pub file: String,
    pub line: u32,
    pub lang: Lang,
    pub has_default: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub name: String,
    /// Todas las lecturas tienen valor por defecto: el olvido es menos grave.
    pub all_defaulted: bool,
    pub sites: Vec<Site>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    pub missing: Vec<Finding>,
    pub ci_only: Vec<Finding>,
    pub dead: Vec<Declaration>,
    pub dynamic: Vec<Site>,
    pub used: usize,
    pub declared: usize,
}

impl Report {
    pub fn is_clean(&self) -> bool {
        self.missing.is_empty() && self.ci_only.is_empty() && self.dead.is_empty()
    }
}

pub struct FileUses {
    pub file: String,
    pub lang: Lang,
    pub uses: Vec<Use>,
}

/// Prefijos que define la plataforma (Cargo, GitHub Actions, runners): nunca se exigen.
pub const PLATFORM_PREFIXES: &[&str] = &["CARGO_", "GITHUB_", "RUNNER_", "npm_", "NODE_ENV"];

pub fn reconcile(files: &[FileUses], decls: &[Declaration], ignore: &BTreeSet<String>) -> Report {
    let skip = |n: &str| ignore.contains(n) || PLATFORM_PREFIXES.iter().any(|p| n.starts_with(p));
    let mut used: BTreeMap<String, Vec<Site>> = BTreeMap::new();
    let mut dynamic = Vec::new();
    for f in files {
        for u in &f.uses {
            let site = Site {
                file: f.file.clone(),
                line: u.line,
                lang: f.lang,
                has_default: u.has_default,
            };
            match &u.name {
                Some(n) if skip(n) => {}
                Some(n) => used.entry(n.clone()).or_default().push(site),
                None => dynamic.push(site),
            }
        }
    }
    let mut origins: BTreeMap<&str, BTreeSet<Origin>> = BTreeMap::new();
    for d in decls {
        origins.entry(d.name.as_str()).or_default().insert(d.origin);
    }
    let finding = |n: &str, sites: &Vec<Site>| Finding {
        name: n.to_string(),
        all_defaulted: sites.iter().all(|s| s.has_default),
        sites: sites.clone(),
    };
    let mut missing = Vec::new();
    let mut ci_only = Vec::new();
    for (n, sites) in &used {
        match origins.get(n.as_str()) {
            None => missing.push(finding(n, sites)),
            Some(o) if o.iter().all(|x| *x == Origin::Ci) => ci_only.push(finding(n, sites)),
            Some(_) => {}
        }
    }
    let mut seen = BTreeSet::new();
    let dead = decls
        .iter()
        .filter(|d| d.origin == Origin::EnvFile && !used.contains_key(&d.name) && !skip(&d.name))
        .filter(|d| seen.insert(d.name.clone()))
        .cloned()
        .collect();
    Report {
        missing,
        ci_only,
        dead,
        dynamic,
        used: used.len(),
        declared: origins.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(n: &str, d: bool) -> Use {
        Use {
            name: Some(n.into()),
            line: 1,
            has_default: d,
        }
    }
    fn decl(n: &str, o: Origin) -> Declaration {
        Declaration {
            name: n.into(),
            origin: o,
            file: "x".into(),
            line: 1,
        }
    }

    #[test]
    fn categories() {
        let files = vec![FileUses {
            file: "a.py".into(),
            lang: Lang::Python,
            uses: vec![
                u("A", false),
                u("B", true),
                u("C", false),
                u("GITHUB_SHA", false),
                Use {
                    name: None,
                    line: 9,
                    has_default: false,
                },
            ],
        }];
        let decls = vec![
            decl("C", Origin::Ci),
            decl("D", Origin::EnvFile),
            decl("A", Origin::Compose),
            decl("D", Origin::EnvFile),
        ];
        let r = reconcile(&files, &decls, &BTreeSet::new());
        assert_eq!(
            r.missing
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            ["B"]
        );
        assert!(r.missing[0].all_defaulted);
        assert_eq!(r.ci_only[0].name, "C");
        assert_eq!(r.dead.len(), 1);
        assert_eq!(r.dynamic.len(), 1);
        assert!(!r.is_clean());
    }

    #[test]
    fn ignore_list() {
        let files = vec![FileUses {
            file: "a.go".into(),
            lang: Lang::Go,
            uses: vec![u("X", false)],
        }];
        let r = reconcile(&files, &[], &["X".to_string()].into());
        assert!(r.is_clean());
    }
}
