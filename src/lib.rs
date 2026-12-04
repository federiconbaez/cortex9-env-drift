//! cortex9-env-drift: variables de entorno usadas, declaradas y muertas, entendiendo cada lenguaje.
//!
//! Capas: `domain` (lexers, extractores, reconciliación) ← `ports` ← `adapters` (disco, YAML, render) ← `app`.
pub mod adapters;
pub mod app;
pub mod domain;
pub mod ports;
