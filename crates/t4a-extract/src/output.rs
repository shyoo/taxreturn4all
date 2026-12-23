//! Output format, serialization, and working-tree protection.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum OutputError {
    #[error("refusing to write output inside repository working tree: {0}")]
    RefusedRepoPath(PathBuf),
    #[error("failed to write output file: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to serialize JSON")]
    Json(#[from] serde_json::Error),
}

/// Redacted line-value output. `duplicate_pages_skipped` is an additive counter; older JSON
/// without it still deserializes. Recognition counts describe physical pages, not unique forms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractOutput {
    pub tax_year: u32,
    pub pages_total: usize,
    pub pages_recognised: usize,
    /// Exact reprints of singleton form pages excluded from instance numbering.
    #[serde(default)]
    pub duplicate_pages_skipped: usize,
    pub per_form_page_counts: BTreeMap<String, u32>,
    pub values: BTreeMap<String, String>,
    pub unmatched_amount_count: usize,
}

impl ExtractOutput {
    /// Formats the extracted line values as a scenario file `[expected]` table
    /// adhering to the format described in `docs/CONVENTIONS.md`.
    pub fn to_scenario_toml(&self) -> String {
        let mut s = String::new();
        s.push_str("# Automatically extracted non-PII return values\n");
        s.push_str("[meta]\n");
        s.push_str(&format!("id = \"extracted-{}\"\n", self.tax_year));
        s.push_str(&format!("tax_year = {}\n", self.tax_year));

        // Determine jurisdictions from values
        let mut jurisdictions = BTreeSet::new();
        jurisdictions.insert("us".to_string());
        for key in self.values.keys() {
            if let Some(jur) = key.split('.').next() {
                if jur == "ca" || jur == "ny" {
                    jurisdictions.insert(jur.to_string());
                }
            }
        }
        let jurs_formatted: Vec<String> = jurisdictions
            .into_iter()
            .map(|j| format!("\"{j}\""))
            .collect();
        s.push_str(&format!(
            "jurisdictions = [{}]\n",
            jurs_formatted.join(", ")
        ));
        s.push_str("provenance = \"extracted\"\n\n");

        s.push_str("[expected]\n");
        for (k, v) in &self.values {
            s.push_str(&format!("\"{}\" = \"{}\"\n", k, v));
        }
        s
    }

    /// Serializes output to JSON string with pretty formatting.
    pub fn to_json(&self) -> Result<String, OutputError> {
        serde_json::to_string_pretty(self).map_err(OutputError::Json)
    }

    /// Writes output to the given file, either as JSON or as scenario TOML.
    /// Strictly refuses to write inside the repository working tree.
    pub fn write_to_file(&self, path: &Path, as_scenario: bool) -> Result<(), OutputError> {
        if is_inside_repo(path) {
            return Err(OutputError::RefusedRepoPath(path.to_path_buf()));
        }

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let content = if as_scenario {
            self.to_scenario_toml()
        } else {
            self.to_json()?
        };

        std::fs::write(path, content)?;
        Ok(())
    }
}

/// Checks if the target path resides within any git repository working tree.
pub fn is_inside_repo(path: &Path) -> bool {
    let target = if path.exists() {
        path.canonicalize().ok()
    } else {
        path.parent()
            .and_then(|p| p.canonicalize().ok())
            .map(|p| p.join(path.file_name().unwrap_or_default()))
    };

    let Some(target_abs) = target else {
        // If parent does not exist, check prefix against current directory
        if let Ok(cur) = std::env::current_dir() {
            if path.is_relative() {
                return true;
            }
            if let Ok(cur_can) = cur.canonicalize() {
                if path.starts_with(&cur_can) {
                    return true;
                }
            }
        }
        return false;
    };

    // Walk up from current working directory to find repo root
    if let Ok(cur) = std::env::current_dir() {
        let mut check = Some(cur.as_path());
        while let Some(dir) = check {
            if dir.join(".git").exists() {
                if let Ok(repo_root) = dir.canonicalize() {
                    if target_abs.starts_with(&repo_root) {
                        return true;
                    }
                }
            }
            check = dir.parent();
        }
    }

    // Also check CARGO_MANIFEST_DIR if set
    if let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") {
        let p = PathBuf::from(manifest);
        let mut check = Some(p.as_path());
        while let Some(dir) = check {
            if dir.join(".git").exists() {
                if let Ok(repo_root) = dir.canonicalize() {
                    if target_abs.starts_with(&repo_root) {
                        return true;
                    }
                }
            }
            check = dir.parent();
        }
    }

    false
}
