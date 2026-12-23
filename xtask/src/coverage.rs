//! Coverage scorecard across all 52 sub-federal jurisdictions plus `us`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::{Deserialize, Serialize};

use crate::repo_root;

/// All 52 canonical sub-federal jurisdictions (50 states + DC + PR) plus federal (`us`).
pub const JURISDICTIONS: &[&str] = &[
    "us", "al", "ak", "az", "ar", "ca", "co", "ct", "dc", "de", "fl", "ga", "hi", "id", "il", "in",
    "ia", "ks", "ky", "la", "me", "md", "ma", "mi", "mn", "ms", "mo", "mt", "ne", "nv", "nh", "nj",
    "nm", "ny", "nc", "nd", "oh", "ok", "or", "pa", "pr", "ri", "sc", "sd", "tn", "tx", "ut", "vt",
    "va", "wa", "wv", "wi", "wy",
];

#[derive(Debug, Deserialize)]
struct SourceToml {
    #[serde(default)]
    source: Vec<SourceEntry>,
}

#[derive(Debug, Deserialize)]
struct SourceEntry {
    #[serde(default)]
    sha256: String,
}

#[derive(Debug, Deserialize)]
struct ScenarioHeader {
    meta: Option<ScenarioMeta>,
}

#[derive(Debug, Deserialize)]
struct ScenarioMeta {
    #[serde(default)]
    jurisdictions: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct FieldMapHeader {
    jurisdiction: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JurisdictionCoverage {
    pub code: String,
    pub sources_file_exists: bool,
    pub sources_count: usize,
    pub sources_hashed: usize,
    pub all_sources_hashed: bool,
    pub specs_dir_exists: bool,
    pub specs_count: usize,
    pub specs_verified: usize,
    pub specs_all_verified: bool,
    pub params_exists: bool,
    pub module_registered: bool,
    pub scenarios_count: usize,
    pub pdf_maps_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CoverageTotals {
    pub jurisdictions_total: usize,
    pub jurisdictions_with_sources: usize,
    pub sources_count: usize,
    pub sources_hashed: usize,
    pub jurisdictions_with_specs: usize,
    pub specs_count: usize,
    pub specs_verified: usize,
    pub params_present: usize,
    pub modules_registered: usize,
    pub scenarios_count: usize,
    pub pdf_maps_count: usize,
}

#[derive(Debug, Serialize)]
pub struct CoverageReport {
    pub jurisdictions: Vec<JurisdictionCoverage>,
    pub totals: CoverageTotals,
}

pub fn run(args: &[String]) -> ExitCode {
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            other => {
                eprintln!("coverage-report: unknown argument {other:?}");
                eprintln!("usage: cargo xtask coverage-report [--json]");
                return ExitCode::FAILURE;
            }
        }
    }

    let root = repo_root();
    let report = collect_coverage(&root);

    if json {
        match serde_json::to_string_pretty(&report) {
            Ok(text) => println!("{text}"),
            Err(e) => {
                eprintln!("coverage-report: failed to serialize JSON: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        print_markdown(&report);
    }

    ExitCode::SUCCESS
}

fn collect_coverage(root: &Path) -> CoverageReport {
    let scenario_counts = count_scenarios_by_jurisdiction(root);
    let pdf_map_counts = count_pdf_maps_by_jurisdiction(root);
    let states_crate_src = read_states_2025_sources(root);

    let mut rows = Vec::with_capacity(JURISDICTIONS.len());
    for &code in JURISDICTIONS {
        let (sources_file_exists, sources_count, sources_hashed) = count_sources(root, code);
        let all_sources_hashed = sources_count > 0 && sources_hashed == sources_count;

        let (specs_dir_exists, specs_count, specs_verified) = count_specs(root, code);
        let specs_all_verified = specs_count > 0 && specs_verified == specs_count;

        let params_exists = check_params_exists(root, code);
        let module_registered = check_module_registered(root, code, &states_crate_src);
        let scenarios_count = scenario_counts.get(code).copied().unwrap_or(0);
        let pdf_maps_count = pdf_map_counts.get(code).copied().unwrap_or(0);

        rows.push(JurisdictionCoverage {
            code: code.to_string(),
            sources_file_exists,
            sources_count,
            sources_hashed,
            all_sources_hashed,
            specs_dir_exists,
            specs_count,
            specs_verified,
            specs_all_verified,
            params_exists,
            module_registered,
            scenarios_count,
            pdf_maps_count,
        });
    }

    let totals = CoverageTotals {
        jurisdictions_total: rows.len(),
        jurisdictions_with_sources: rows.iter().filter(|r| r.sources_count > 0).count(),
        sources_count: rows.iter().map(|r| r.sources_count).sum(),
        sources_hashed: rows.iter().map(|r| r.sources_hashed).sum(),
        jurisdictions_with_specs: rows.iter().filter(|r| r.specs_count > 0).count(),
        specs_count: rows.iter().map(|r| r.specs_count).sum(),
        specs_verified: rows.iter().map(|r| r.specs_verified).sum(),
        params_present: rows.iter().filter(|r| r.params_exists).count(),
        modules_registered: rows.iter().filter(|r| r.module_registered).count(),
        scenarios_count: rows.iter().map(|r| r.scenarios_count).sum(),
        pdf_maps_count: rows.iter().map(|r| r.pdf_maps_count).sum(),
    };

    CoverageReport {
        jurisdictions: rows,
        totals,
    }
}

fn count_sources(root: &Path, code: &str) -> (bool, usize, usize) {
    let sources_dir = root.join("research/sources");
    let files: Vec<PathBuf> = if code == "us" {
        let Ok(entries) = fs::read_dir(&sources_dir) else {
            return (false, 0, 0);
        };
        let mut matched: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().and_then(|n| n.to_str()).is_some_and(|name| {
                    name.ends_with(".toml")
                        && (name.starts_with("fed-")
                            || (name.starts_with("us-") && name.ends_with("-params.toml"))
                            || name == "fbar-2025.toml"
                            || name == "ats-2025.toml")
                })
            })
            .collect();
        matched.sort();
        matched
    } else {
        let Ok(entries) = fs::read_dir(&sources_dir) else {
            return (false, 0, 0);
        };
        let prefix = format!("{code}-");
        let mut matched: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".toml"))
            })
            .collect();
        matched.sort();
        matched
    };

    if files.is_empty() {
        return (false, 0, 0);
    }

    let mut total = 0usize;
    let mut hashed = 0usize;
    for file in files {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        if let Ok(parsed) = toml::from_str::<SourceToml>(&content) {
            for entry in parsed.source {
                total += 1;
                if !entry.sha256.trim().is_empty() {
                    hashed += 1;
                }
            }
        }
    }

    (true, total, hashed)
}

fn count_specs(root: &Path, code: &str) -> (bool, usize, usize) {
    let mut dir_exists = false;
    let mut md_files = Vec::new();
    for year in ["2025", "2026"] {
        let dir = root.join(format!("research/specs/{year}/{code}"));
        if dir.is_dir() {
            dir_exists = true;
            collect_files_by_ext(&dir, "md", &mut md_files);
        }
    }
    if !dir_exists {
        return (false, 0, 0);
    }

    md_files.retain(|p| {
        p.file_name().and_then(|n| n.to_str()).is_none_or(|n| {
            !n.eq_ignore_ascii_case("README.md") && !n.eq_ignore_ascii_case("DEFERRED.md")
        })
    });

    let mut verified = 0usize;
    for path in &md_files {
        if let Ok(content) = fs::read_to_string(path)
            && is_spec_verified(&content)
        {
            verified += 1;
        }
    }

    (true, md_files.len(), verified)
}

fn is_spec_verified(content: &str) -> bool {
    for line in content.lines() {
        let trimmed = line.trim();
        let value_part = if let Some(rest) = trimmed.strip_prefix("| Verifier |") {
            rest.trim_end_matches('|').trim()
        } else if let Some(rest) = trimmed.strip_prefix("- **Verifier:**") {
            rest.trim()
        } else {
            continue;
        };

        if value_part.is_empty() {
            continue;
        }
        let lower = value_part.to_ascii_lowercase();
        if !lower.contains("unverified")
            && !lower.contains("<agent")
            && !lower.contains("tbd")
            && !lower.contains("pending")
        {
            return true;
        }
    }
    false
}

fn check_params_exists(root: &Path, code: &str) -> bool {
    let path = match code {
        "us" => root.join("crates/t4a-fed-2025/params.toml"),
        "ca" => root.join("crates/t4a-ca-2025/params.toml"),
        "ny" => root.join("crates/t4a-ny-2025/params.toml"),
        _ => root.join(format!("crates/t4a-states-2025/params/{code}.toml")),
    };
    path.is_file()
}

fn read_states_2025_sources(root: &Path) -> String {
    fs::read_to_string(root.join("crates/t4a-states-2025/src/lib.rs")).unwrap_or_default()
}

fn check_module_registered(root: &Path, code: &str, lib_rs_src: &str) -> bool {
    match code {
        "us" => root.join("crates/t4a-fed-2025/src/lib.rs").is_file(),
        "ca" => root.join("crates/t4a-ca-2025/src/lib.rs").is_file(),
        "ny" => root.join("crates/t4a-ny-2025/src/lib.rs").is_file(),
        _ => {
            let file_mod = root.join(format!("crates/t4a-states-2025/src/{code}.rs"));
            let dir_mod = root.join(format!("crates/t4a-states-2025/src/{code}/mod.rs"));
            let has_mod_file = file_mod.is_file() || dir_mod.is_file();
            let mod_decl = format!("mod {code};");
            let raw_mod_decl = format!("mod r#{code};");
            let alt_mod_decl = format!("mod {code}_;");
            has_mod_file
                && (lib_rs_src.contains(&mod_decl)
                    || lib_rs_src.contains(&raw_mod_decl)
                    || lib_rs_src.contains(&alt_mod_decl))
        }
    }
}

fn count_scenarios_by_jurisdiction(root: &Path) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();

    for year in ["2025", "2026"] {
        // 1. State-specific fixture directories: fixtures/states/<year>/<st>/**/*.toml
        let states_dir = root.join(format!("fixtures/states/{year}"));
        if states_dir.is_dir()
            && let Ok(entries) = fs::read_dir(&states_dir)
        {
            for entry in entries.filter_map(Result::ok) {
                let sub = entry.path();
                if sub.is_dir()
                    && let Some(st) = sub.file_name().and_then(|n| n.to_str())
                {
                    let st_lower = st.to_ascii_lowercase();
                    let mut files = Vec::new();
                    collect_files_by_ext(&sub, "toml", &mut files);
                    for f in files {
                        if seen.insert(f) {
                            *counts.entry(st_lower.clone()).or_insert(0) += 1;
                        }
                    }
                }
            }
        }

        // 2. Shared corpora (ats, synthetic, parity, ftb) keyed by meta.jurisdictions
        for corpus in ["ats", "synthetic", "parity", "ftb"] {
            let dir = root.join(format!("fixtures/{corpus}/{year}"));
            let mut files = Vec::new();
            collect_files_by_ext(&dir, "toml", &mut files);
            for f in files {
                if !seen.insert(f.clone()) {
                    continue;
                }
                let Ok(content) = fs::read_to_string(&f) else {
                    continue;
                };
                if let Ok(parsed) = toml::from_str::<ScenarioHeader>(&content)
                    && let Some(meta) = parsed.meta
                {
                    for jur in meta.jurisdictions {
                        *counts.entry(jur.to_ascii_lowercase()).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    counts
}

fn count_pdf_maps_by_jurisdiction(root: &Path) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let dir = root.join("forms/2025");
    let mut files = Vec::new();
    collect_files_by_ext(&dir, "toml", &mut files);
    for file in files {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        if let Ok(parsed) = toml::from_str::<FieldMapHeader>(&content)
            && let Some(jur) = parsed.jurisdiction
        {
            *counts.entry(jur.to_ascii_lowercase()).or_insert(0) += 1;
        }
    }
    counts
}

fn collect_files_by_ext(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_files_by_ext(&path, ext, out);
        } else if path.extension().is_some_and(|e| e == ext) {
            out.push(path);
        }
    }
}

fn print_markdown(report: &CoverageReport) {
    println!("| Jur | Sources | Specs | Params | Module | Scenarios | PDF Maps |");
    println!("| --- | ---: | ---: | :---: | :---: | ---: | ---: |");
    for row in &report.jurisdictions {
        let sources_col = if !row.sources_file_exists {
            "-".to_string()
        } else if row.all_sources_hashed {
            format!("{}/{} ok", row.sources_hashed, row.sources_count)
        } else {
            format!("{}/{} !", row.sources_hashed, row.sources_count)
        };
        let specs_col = if !row.specs_dir_exists || row.specs_count == 0 {
            "-".to_string()
        } else if row.specs_all_verified {
            format!("{}/{} ok", row.specs_verified, row.specs_count)
        } else {
            format!("{}/{} !", row.specs_verified, row.specs_count)
        };
        let params_col = if row.params_exists { "yes" } else { "-" };
        let module_col = if row.module_registered { "yes" } else { "-" };
        println!(
            "| {} | {} | {} | {} | {} | {} | {} |",
            row.code,
            sources_col,
            specs_col,
            params_col,
            module_col,
            row.scenarios_count,
            row.pdf_maps_count
        );
    }
    let t = &report.totals;
    println!(
        "| **Total ({})** | **{}/{} ({}/{})** | **{}/{} ({}/{})** | **{}/{}** | **{}/{}** | **{}** | **{}** |",
        t.jurisdictions_total,
        t.jurisdictions_with_sources,
        t.jurisdictions_total,
        t.sources_hashed,
        t.sources_count,
        t.jurisdictions_with_specs,
        t.jurisdictions_total,
        t.specs_verified,
        t.specs_count,
        t.params_present,
        t.jurisdictions_total,
        t.modules_registered,
        t.jurisdictions_total,
        t.scenarios_count,
        t.pdf_maps_count
    );
}
