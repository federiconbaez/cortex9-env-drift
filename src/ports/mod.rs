//! Puertos: de dónde salen los archivos de código, las declaraciones y cómo se presenta el informe.
use crate::domain::extract::Lang;
use crate::domain::reconcile::{Declaration, Report};
use std::fmt;

#[derive(Debug)]
pub struct PortError(pub String);

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PortError {}

pub struct SourceFile {
    pub path: String,
    pub lang: Lang,
    pub contents: String,
}

pub trait Workspace {
    fn source_files(&self) -> Result<Vec<SourceFile>, PortError>;
}

pub trait DeclarationSource {
    fn declarations(&self) -> Result<Vec<Declaration>, PortError>;
}

pub trait Renderer {
    fn render(&self, r: &Report) -> String;
}
