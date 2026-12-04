use clap::{Parser, ValueEnum};
use env_drift::adapters::fs::FsWorkspace;
use env_drift::adapters::render::{Json, Text};
use env_drift::app::analyze;
use env_drift::ports::Renderer;
use std::collections::BTreeSet;
use std::process::ExitCode;

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

/// Variables de entorno: usadas sin declarar, declaradas y muertas, o sólo presentes en CI.
///
/// Lee Rust, Go, Python, JS/TS y shell, y las cruza con .env.example, docker-compose y .github/workflows.
///
/// Ejemplos:
///   env-drift
///   env-drift services/api --fail-on missing,dead
///   env-drift --format json --ignore SENTRY_DSN
#[derive(Parser)]
#[command(version, verbatim_doc_comment)]
struct Cli {
    /// Directorio a analizar
    #[arg(default_value = ".")]
    dir: std::path::PathBuf,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
    /// Categorías que hacen salir con código 2: missing, ci-only, dead
    #[arg(long, value_delimiter = ',', default_value = "missing")]
    fail_on: Vec<String>,
    /// Variables a ignorar
    #[arg(long, value_delimiter = ',')]
    ignore: Vec<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Some(bad) = cli
        .fail_on
        .iter()
        .find(|f| !["missing", "ci-only", "dead", "none"].contains(&f.as_str()))
    {
        eprintln!("error: --fail-on desconocido: {bad}");
        return ExitCode::from(1);
    }
    let ws = FsWorkspace { root: cli.dir };
    let renderer: &dyn Renderer = match cli.format {
        Format::Text => &Text,
        Format::Json => &Json,
    };
    let ignore: BTreeSet<String> = cli.ignore.into_iter().collect();
    match analyze(&ws, &ws, renderer, &ignore, &cli.fail_on) {
        Ok(o) => {
            print!("{}", o.output);
            if o.failed.is_empty() {
                ExitCode::SUCCESS
            } else {
                eprintln!("falla por: {}", o.failed.join(", "));
                ExitCode::from(2)
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}
