use std::env;

/// Lee la configuración. Ojo: `env::var("DECOY_DOC")` en un doc-comment no cuenta.
fn main() {
    let db = env::var("DATABASE_URL").expect("falta DATABASE_URL");
    let port: u16 = env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let key = format!("{}_TOKEN", "SVC");
    let tok = env::var(&key);
    /* bloque: env::var("DECOY_BLOCK") /* anidado */ */
    let msg = r#"usar env::var("DECOY_RAW") para"#;
    let lifetime_trap: &'static str = "x";
    println!("{db} {port} {tok:?} {msg} {lifetime_trap}");
}
