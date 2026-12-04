//! Fixture políglota: 15 casos sembrados y señuelos en comentarios/strings de cada lenguaje.
use env_drift::adapters::fs::FsWorkspace;
use env_drift::adapters::render::Text;
use env_drift::app::analyze;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/polyglot")
}

#[test]
fn seeded_cases_exact_and_no_decoys() {
    let ws = FsWorkspace { root: root() };
    let o = analyze(&ws, &ws, &Text, &BTreeSet::new(), &["missing".into()]).unwrap();
    let r = &o.report;
    let names = |v: &[env_drift::domain::reconcile::Finding]| {
        v.iter().map(|f| f.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(
        names(&r.missing),
        [
            "DATABASE_URL",
            "DEPLOY_TARGET",
            "PAYMENTS_API_KEY",
            "REDIS_URL",
            "STRIPE_SECRET",
            "VITE_SENTRY_DSN"
        ]
    );
    assert_eq!(
        names(&r.ci_only),
        ["GRPC_TIMEOUT_MS", "S3_BUCKET", "TEST_DB_URL"]
    );
    let dead: Vec<&str> = r.dead.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(
        dead,
        [
            "LEGACY_FTP_HOST",
            "UNUSED_PORT",
            "OLD_FEATURE_FLAG",
            "MAILGUN_KEY"
        ]
    );
    assert_eq!(r.dynamic.len(), 2);
    let seeded = r.missing.len() + r.ci_only.len() + r.dead.len() + r.dynamic.len();
    assert_eq!(seeded, 15);
    let out = &o.output;
    assert!(!out.contains("DECOY"), "un señuelo se coló:\n{out}");
    assert!(
        !out.contains("CHILD_ONLY"),
        "una asignación se tomó como lectura"
    );
    assert_eq!(o.failed, ["missing"]);
    assert_eq!(
        out,
        &std::fs::read_to_string(root().with_extension("expected.txt")).unwrap()
    );
}

#[test]
fn cli_exit_codes_and_json() {
    let bin = env!("CARGO_BIN_EXE_env-drift");
    let run = |args: &[&str]| Command::new(bin).arg(root()).args(args).output().unwrap();
    assert_eq!(run(&[]).status.code(), Some(2));
    assert_eq!(run(&["--fail-on", "none"]).status.code(), Some(0));
    assert_eq!(run(&["--fail-on", "bogus"]).status.code(), Some(1));
    let ign = "DATABASE_URL,DEPLOY_TARGET,PAYMENTS_API_KEY,REDIS_URL,STRIPE_SECRET,VITE_SENTRY_DSN";
    assert_eq!(run(&["--ignore", ign]).status.code(), Some(0));
    assert_eq!(
        run(&["--ignore", ign, "--fail-on", "dead"]).status.code(),
        Some(2)
    );
    let j = run(&["--format", "json", "--fail-on", "none"]);
    let v: serde_json::Value = serde_json::from_slice(&j.stdout).unwrap();
    assert_eq!(v["missing"][0]["sites"][0]["lang"], "rust");
    assert_eq!(v["dead"][0]["origin"], "env-file");
}
