//! Caso de uso: extraer usos, cruzar con declaraciones y decidir el código de salida.
use crate::domain::extract::extract;
use crate::domain::reconcile::{reconcile, FileUses, Report};
use crate::ports::{DeclarationSource, PortError, Renderer, Workspace};
use std::collections::BTreeSet;

pub struct Outcome {
    pub report: Report,
    pub output: String,
    pub failed: Vec<&'static str>,
}

pub fn analyze(
    ws: &dyn Workspace,
    decls: &dyn DeclarationSource,
    renderer: &dyn Renderer,
    ignore: &BTreeSet<String>,
    fail_on: &[String],
) -> Result<Outcome, PortError> {
    let files: Vec<FileUses> = ws
        .source_files()?
        .into_iter()
        .map(|f| FileUses {
            uses: extract(f.lang, &f.contents),
            file: f.path,
            lang: f.lang,
        })
        .collect();
    let report = reconcile(&files, &decls.declarations()?, ignore);
    let mut failed = Vec::new();
    for (code, hit) in [
        ("missing", !report.missing.is_empty()),
        ("ci-only", !report.ci_only.is_empty()),
        ("dead", !report.dead.is_empty()),
    ] {
        if hit && fail_on.iter().any(|f| f == code) {
            failed.push(code);
        }
    }
    let output = renderer.render(&report);
    Ok(Outcome {
        report,
        output,
        failed,
    })
}
