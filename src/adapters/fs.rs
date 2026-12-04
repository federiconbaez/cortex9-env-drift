//! Recorrido del disco: archivos de código y archivos que declaran variables.
use crate::domain::extract::Lang;
use crate::domain::reconcile::{Declaration, Origin};
use crate::ports::{DeclarationSource, PortError, SourceFile, Workspace};
use std::path::{Path, PathBuf};

const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "vendor",
    ".venv",
    "venv",
    "dist",
    "build",
    "__pycache__",
    ".next",
];
const MAX_FILE: u64 = 2 * 1024 * 1024;

pub struct FsWorkspace {
    pub root: PathBuf,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), PortError> {
    let rd = std::fs::read_dir(dir).map_err(|e| PortError(format!("{}: {e}", dir.display())))?;
    let mut entries: Vec<_> = rd.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let ft = e.file_type().map_err(|e| PortError(e.to_string()))?;
        if ft.is_dir() {
            // `.github` se recorre (workflows); el resto de directorios ocultos y de dependencias, no.
            if SKIP_DIRS.contains(&name.as_str()) || (name.starts_with('.') && name != ".github") {
                continue;
            }
            walk(&p, out)?;
        } else if ft.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

impl FsWorkspace {
    fn files(&self) -> Result<Vec<PathBuf>, PortError> {
        let mut v = Vec::new();
        walk(&self.root, &mut v)?;
        Ok(v)
    }

    fn rel(&self, p: &Path) -> String {
        p.strip_prefix(&self.root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/")
    }
}

impl Workspace for FsWorkspace {
    fn source_files(&self) -> Result<Vec<SourceFile>, PortError> {
        let mut out = Vec::new();
        for p in self.files()? {
            let rel = self.rel(&p);
            let Some(lang) = Lang::from_path(&rel) else {
                continue;
            };
            if std::fs::metadata(&p)
                .map(|m| m.len() > MAX_FILE)
                .unwrap_or(true)
            {
                continue;
            }
            // Archivos binarios o no UTF-8 se omiten sin abortar el análisis.
            let Ok(contents) = std::fs::read_to_string(&p) else {
                continue;
            };
            out.push(SourceFile {
                path: rel,
                lang,
                contents,
            });
        }
        Ok(out)
    }
}

fn is_env_example(name: &str) -> bool {
    matches!(
        name,
        ".env.example"
            | ".env.sample"
            | ".env.template"
            | ".env.dist"
            | "env.example"
            | "example.env"
    )
}

fn is_compose(name: &str) -> bool {
    (name.starts_with("docker-compose") || name.starts_with("compose"))
        && (name.ends_with(".yml") || name.ends_with(".yaml"))
}

impl DeclarationSource for FsWorkspace {
    fn declarations(&self) -> Result<Vec<Declaration>, PortError> {
        let mut out = Vec::new();
        // Los `.env.example` están ocultos: se buscan explícitamente en la raíz y en cada directorio recorrido.
        let mut env_files: Vec<PathBuf> = Vec::new();
        let files = self.files()?;
        let mut dirs = vec![self.root.clone()];
        for p in &files {
            if let Some(d) = p.parent() {
                if !dirs.iter().any(|x| x == d) {
                    dirs.push(d.to_path_buf());
                }
            }
        }
        for d in &dirs {
            if let Ok(rd) = std::fs::read_dir(d) {
                let mut names: Vec<PathBuf> = rd
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .is_some_and(|n| is_env_example(&n.to_string_lossy()))
                    })
                    .collect();
                names.sort();
                env_files.extend(names);
            }
        }
        for p in env_files {
            let rel = self.rel(&p);
            let text = std::fs::read_to_string(&p).map_err(|e| PortError(format!("{rel}: {e}")))?;
            out.extend(super::decl::parse_env_file(&text, &rel));
        }
        for p in files {
            let rel = self.rel(&p);
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let origin = if is_compose(&name) {
                Origin::Compose
            } else if rel.starts_with(".github/workflows/")
                && (name.ends_with(".yml") || name.ends_with(".yaml"))
            {
                Origin::Ci
            } else {
                continue;
            };
            let text = std::fs::read_to_string(&p).map_err(|e| PortError(format!("{rel}: {e}")))?;
            out.extend(
                super::decl::parse_yaml_env(&text, &rel, origin)
                    .map_err(|e| PortError(format!("{rel}: {e}")))?,
            );
        }
        Ok(out)
    }
}
