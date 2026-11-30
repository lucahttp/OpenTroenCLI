use crate::DbError;
use std::path::{Path, PathBuf};

pub struct AssetLocator;

impl AssetLocator {
    pub fn discover(explicit: Option<&Path>) -> Result<PathBuf, DbError> {
        if let Some(p) = explicit {
            if p.exists() {
                return Ok(p.to_path_buf());
            }
        }

        if let Ok(env_path) = std::env::var("PSADIAG_DB") {
            let p = PathBuf::from(env_path);
            if p.exists() {
                return Ok(p);
            }
        }

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let p = dir.join("assets");
                if p.exists() {
                    return Ok(p);
                }
            }
        }

        let cwd = std::env::current_dir()?;
        let p = cwd.join("assets");
        if p.exists() {
            return Ok(p);
        }

        if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
            let p = PathBuf::from(&manifest_dir).join("../..").join("assets");
            if let Ok(canonical) = p.canonicalize() {
                if canonical.exists() {
                    return Ok(canonical);
                }
            }
            if p.exists() {
                return Ok(p);
            }
            let p = PathBuf::from(&manifest_dir).join("assets");
            if p.exists() {
                return Ok(p);
            }
        }

        if let Ok(workspace_root) = std::env::var("CARGO_WORKSPACE_DIR") {
            let p = PathBuf::from(workspace_root).join("assets");
            if p.exists() {
                return Ok(p);
            }
        }

        Err(DbError::AssetDirNotFound)
    }
}