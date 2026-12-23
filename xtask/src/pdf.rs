//! Dump publisher field names and geometry as JSON or migrate prior-year field maps.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Serialize;

use crate::repo_root;

pub fn run(path: Option<&String>) -> ExitCode {
    let Some(path) = path else {
        eprintln!("usage: cargo xtask pdf-fields <official-blank.pdf>");
        return ExitCode::FAILURE;
    };
    let result = t4a_pdf::load(path).and_then(|doc| t4a_pdf::inspect(&doc));
    match result {
        Ok(fields) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&fields).expect("field serialization")
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("pdf-fields: {error}");
            ExitCode::FAILURE
        }
    }
}

struct MigrateArgs {
    old_map: String,
    new_pdf: String,
    to_year: u16,
    source: Option<String>,
    pdf: Option<String>,
    write: Option<String>,
    json: bool,
}

fn parse_migrate_args(args: &[String]) -> Result<MigrateArgs, String> {
    let mut positional = Vec::new();
    let mut to_year: u16 = 2026;
    let mut source = None;
    let mut pdf = None;
    let mut write = None;
    let mut json = false;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--json" {
            json = true;
        } else if a == "--year" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "pdf-migrate: --year requires a value".to_string())?;
            to_year = val
                .parse()
                .map_err(|_| format!("pdf-migrate: invalid year {val:?}"))?;
            i += 1;
        } else if a == "--source" {
            source = Some(
                args.get(i + 1)
                    .ok_or_else(|| "pdf-migrate: --source requires a value".to_string())?
                    .clone(),
            );
            i += 1;
        } else if a == "--pdf" {
            pdf = Some(
                args.get(i + 1)
                    .ok_or_else(|| "pdf-migrate: --pdf requires a value".to_string())?
                    .clone(),
            );
            i += 1;
        } else if a == "--write" {
            write = Some(
                args.get(i + 1)
                    .ok_or_else(|| "pdf-migrate: --write requires a value".to_string())?
                    .clone(),
            );
            i += 1;
        } else if a.starts_with('-') {
            return Err(format!("pdf-migrate: unknown flag {a:?}"));
        } else {
            positional.push(a.clone());
        }
        i += 1;
    }
    if positional.len() != 2 {
        return Err(
            "usage: cargo xtask pdf-migrate <old-map.fields.toml> <new-blank.pdf> [--year 2026] [--source <id>] [--pdf <filename>] [--write <out.fields.toml>] [--json]"
                .into(),
        );
    }
    Ok(MigrateArgs {
        old_map: positional[0].clone(),
        new_pdf: positional[1].clone(),
        to_year,
        source,
        pdf,
        write,
        json,
    })
}

pub fn run_migrate(args: &[String]) -> ExitCode {
    let parsed = match parse_migrate_args(args) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };
    let map_text = match fs::read_to_string(&parsed.old_map) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("pdf-migrate: failed to read {}: {e}", parsed.old_map);
            return ExitCode::FAILURE;
        }
    };
    let old_map = match t4a_pdf::FieldMap::parse(&map_text) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("pdf-migrate: invalid map {}: {e}", parsed.old_map);
            return ExitCode::FAILURE;
        }
    };
    let new_doc = match t4a_pdf::load(&parsed.new_pdf) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("pdf-migrate: failed to load {}: {e}", parsed.new_pdf);
            return ExitCode::FAILURE;
        }
    };
    let report = match t4a_pdf::diff_field_map(&old_map, &new_doc, parsed.to_year) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("pdf-migrate: diff failed: {e}");
            return ExitCode::FAILURE;
        }
    };

    let default_source = if parsed.to_year != old_map.year {
        old_map
            .source
            .replace(&old_map.year.to_string(), &parsed.to_year.to_string())
    } else {
        old_map.source.clone()
    };
    let default_pdf = if parsed.to_year != old_map.year {
        old_map
            .pdf
            .replace(&old_map.year.to_string(), &parsed.to_year.to_string())
    } else {
        old_map.pdf.clone()
    };
    let new_source = parsed.source.as_deref().unwrap_or(&default_source);
    let new_pdf = parsed.pdf.as_deref().unwrap_or(&default_pdf);
    let rendered = t4a_pdf::render_migrated_toml(&old_map, &report, new_source, new_pdf);

    if let Some(out_path) = &parsed.write {
        if let Err(e) = fs::write(out_path, &rendered) {
            eprintln!("pdf-migrate: failed to write {out_path}: {e}");
            return ExitCode::FAILURE;
        }
        eprintln!("Wrote {out_path}");
    }

    if parsed.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("migration report serialization")
        );
    } else {
        println!(
            "{} ({} {} -> {}): exact={} shifted={} renamed={} missing={} overlay={} unmapped={}",
            report.form,
            report.jurisdiction,
            report.from_year,
            report.to_year,
            report.summary.exact,
            report.summary.shifted,
            report.summary.renamed_candidate,
            report.summary.missing,
            report.summary.overlay_preserved,
            report.summary.new_unmapped
        );
        if parsed.write.is_none() {
            println!("{rendered}");
        }
    }
    ExitCode::SUCCESS
}

#[derive(Debug, PartialEq, Eq)]
struct MigrateBatchArgs {
    from_year: u16,
    to_year: u16,
    cache_dir: Option<String>,
    json: bool,
}

fn parse_migrate_batch_args(args: &[String]) -> Result<MigrateBatchArgs, String> {
    let mut from_year: u16 = 2025;
    let mut to_year: u16 = 2026;
    let mut cache_dir = None;
    let mut json = false;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--json" {
            json = true;
        } else if a == "--year" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "pdf-migrate-batch: --year requires a value".to_string())?;
            to_year = val
                .parse()
                .map_err(|_| format!("pdf-migrate-batch: invalid year {val:?}"))?;
            i += 1;
        } else if a == "--from-year" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "pdf-migrate-batch: --from-year requires a value".to_string())?;
            from_year = val
                .parse()
                .map_err(|_| format!("pdf-migrate-batch: invalid from-year {val:?}"))?;
            i += 1;
        } else if a == "--cache-dir" {
            cache_dir = Some(
                args.get(i + 1)
                    .ok_or_else(|| "pdf-migrate-batch: --cache-dir requires a value".to_string())?
                    .clone(),
            );
            i += 1;
        } else {
            return Err(format!("pdf-migrate-batch: unknown argument {a:?}"));
        }
        i += 1;
    }
    Ok(MigrateBatchArgs {
        from_year,
        to_year,
        cache_dir,
        json,
    })
}

pub(crate) fn candidate_pdf_filenames(
    old_source: &str,
    from_year: u16,
    to_year: u16,
) -> Vec<String> {
    let from_suffix = format!(".{from_year}");
    let to_suffix = format!(".{to_year}");
    let base = if let Some(prefix) = old_source.strip_suffix(&from_suffix) {
        format!("{prefix}{to_suffix}")
    } else {
        old_source.replace(&from_year.to_string(), &to_year.to_string())
    };
    let mut stems = Vec::new();
    let mut push_unique = |s: String| {
        if !stems.contains(&s) {
            stems.push(s);
        }
    };
    push_unique(base.clone());
    if base.contains("_fillable.") {
        push_unique(base.replace("_fillable.", "."));
    }
    if base.contains(".blank.") {
        push_unique(base.replace(".blank.", ".dft."));
        push_unique(base.replace(".blank.", "."));
    } else if let Some(rest) = base.strip_prefix("irs.")
        && !rest.starts_with("dft.")
    {
        push_unique(format!("irs.dft.{rest}"));
    }
    stems.into_iter().map(|s| format!("{s}.pdf")).collect()
}

#[derive(Serialize)]
struct BatchSummary {
    total_maps: usize,
    exact_match: usize,
    shifted_only: usize,
    needs_mapping_review: usize,
    missing_draft_pdf: usize,
    parse_error: usize,
}

#[derive(Serialize)]
struct BatchEntry {
    map_file: String,
    form: String,
    jurisdiction: String,
    old_source: String,
    matched_pdf: Option<String>,
    status: &'static str,
    exact: usize,
    shifted: usize,
    renamed_candidate: usize,
    missing: usize,
    overlay_preserved: usize,
    new_unmapped: usize,
    error: Option<String>,
}

#[derive(Serialize)]
struct BatchReport {
    from_year: u16,
    to_year: u16,
    cache_dir: String,
    summary: BatchSummary,
    entries: Vec<BatchEntry>,
}

fn resolve_cache_dir(explicit: Option<&str>) -> PathBuf {
    if let Some(dir) = explicit {
        return PathBuf::from(dir);
    }
    if let Ok(env_dir) = std::env::var("T4A_CACHE_DIR")
        && !env_dir.trim().is_empty()
    {
        return PathBuf::from(env_dir);
    }
    repo_root().join("research/cache")
}

fn find_candidate_pdf(cache_dir: &Path, candidates: &[String]) -> Option<String> {
    candidates
        .iter()
        .find(|name| cache_dir.join(name).is_file())
        .cloned()
}

pub fn run_migrate_batch(args: &[String]) -> ExitCode {
    let parsed = match parse_migrate_batch_args(args) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };
    let root = repo_root();
    let forms_dir = root.join(format!("forms/{}", parsed.from_year));
    let cache_dir = resolve_cache_dir(parsed.cache_dir.as_deref());
    let mut map_paths: Vec<PathBuf> = match fs::read_dir(&forms_dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|v| v.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with(".fields.toml"))
            })
            .collect(),
        Err(e) => {
            eprintln!(
                "pdf-migrate-batch: failed to read {}: {e}",
                forms_dir.display()
            );
            return ExitCode::FAILURE;
        }
    };
    map_paths.sort();

    let mut summary = BatchSummary {
        total_maps: map_paths.len(),
        exact_match: 0,
        shifted_only: 0,
        needs_mapping_review: 0,
        missing_draft_pdf: 0,
        parse_error: 0,
    };
    let mut entries = Vec::with_capacity(map_paths.len());

    for path in map_paths {
        let map_file = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let map_text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                summary.parse_error += 1;
                entries.push(BatchEntry {
                    map_file,
                    form: String::new(),
                    jurisdiction: String::new(),
                    old_source: String::new(),
                    matched_pdf: None,
                    status: "parse_error",
                    exact: 0,
                    shifted: 0,
                    renamed_candidate: 0,
                    missing: 0,
                    overlay_preserved: 0,
                    new_unmapped: 0,
                    error: Some(format!("read error: {e}")),
                });
                continue;
            }
        };
        let old_map = match t4a_pdf::FieldMap::parse(&map_text) {
            Ok(m) => m,
            Err(e) => {
                summary.parse_error += 1;
                entries.push(BatchEntry {
                    map_file,
                    form: String::new(),
                    jurisdiction: String::new(),
                    old_source: String::new(),
                    matched_pdf: None,
                    status: "parse_error",
                    exact: 0,
                    shifted: 0,
                    renamed_candidate: 0,
                    missing: 0,
                    overlay_preserved: 0,
                    new_unmapped: 0,
                    error: Some(format!("parse error: {e}")),
                });
                continue;
            }
        };
        let candidates = candidate_pdf_filenames(&old_map.source, parsed.from_year, parsed.to_year);
        let Some(matched_pdf) = find_candidate_pdf(&cache_dir, &candidates) else {
            summary.missing_draft_pdf += 1;
            entries.push(BatchEntry {
                map_file,
                form: old_map.form,
                jurisdiction: old_map.jurisdiction,
                old_source: old_map.source,
                matched_pdf: None,
                status: "missing_draft_pdf",
                exact: 0,
                shifted: 0,
                renamed_candidate: 0,
                missing: 0,
                overlay_preserved: 0,
                new_unmapped: 0,
                error: None,
            });
            continue;
        };

        let pdf_path = cache_dir.join(&matched_pdf);
        match t4a_pdf::load(&pdf_path)
            .and_then(|doc| t4a_pdf::diff_field_map(&old_map, &doc, parsed.to_year))
        {
            Ok(diff) => {
                let s = &diff.summary;
                let status = if s.renamed_candidate > 0 || s.missing > 0 {
                    summary.needs_mapping_review += 1;
                    "needs_mapping_review"
                } else if s.shifted > 0 {
                    summary.shifted_only += 1;
                    "shifted_only"
                } else {
                    summary.exact_match += 1;
                    "exact_match"
                };
                entries.push(BatchEntry {
                    map_file,
                    form: old_map.form,
                    jurisdiction: old_map.jurisdiction,
                    old_source: old_map.source,
                    matched_pdf: Some(matched_pdf),
                    status,
                    exact: s.exact,
                    shifted: s.shifted,
                    renamed_candidate: s.renamed_candidate,
                    missing: s.missing,
                    overlay_preserved: s.overlay_preserved,
                    new_unmapped: s.new_unmapped,
                    error: None,
                });
            }
            Err(e) => {
                summary.parse_error += 1;
                entries.push(BatchEntry {
                    map_file,
                    form: old_map.form,
                    jurisdiction: old_map.jurisdiction,
                    old_source: old_map.source,
                    matched_pdf: Some(matched_pdf),
                    status: "parse_error",
                    exact: 0,
                    shifted: 0,
                    renamed_candidate: 0,
                    missing: 0,
                    overlay_preserved: 0,
                    new_unmapped: 0,
                    error: Some(e.to_string()),
                });
            }
        }
    }

    let report = BatchReport {
        from_year: parsed.from_year,
        to_year: parsed.to_year,
        cache_dir: cache_dir
            .strip_prefix(&root)
            .unwrap_or(&cache_dir)
            .display()
            .to_string(),
        summary,
        entries,
    };

    if parsed.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("batch migration serialization")
        );
    } else {
        println!(
            "TY{} -> TY{} PDF Migration Audit ({} maps; cache: {}):",
            report.from_year, report.to_year, report.summary.total_maps, report.cache_dir
        );
        println!(
            "  exact_match={} shifted_only={} needs_mapping_review={} missing_draft_pdf={} parse_error={}",
            report.summary.exact_match,
            report.summary.shifted_only,
            report.summary.needs_mapping_review,
            report.summary.missing_draft_pdf,
            report.summary.parse_error
        );
        for e in report
            .entries
            .iter()
            .filter(|e| e.matched_pdf.is_some() || e.error.is_some())
        {
            println!(
                "  {:<22} {:<4} {:<10} pdf={:<26} status={:<20} exact={} shifted={} renamed={} missing={} overlay={} unmapped={}",
                e.map_file,
                e.jurisdiction,
                e.form,
                e.matched_pdf.as_deref().unwrap_or("-"),
                e.status,
                e.exact,
                e.shifted,
                e.renamed_candidate,
                e.missing,
                e.overlay_preserved,
                e.new_unmapped
            );
            if let Some(err) = &e.error {
                println!("    error: {err}");
            }
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{candidate_pdf_filenames, parse_migrate_args, parse_migrate_batch_args};

    #[test]
    fn parses_pdf_migrate_flags() {
        let args: Vec<String> = [
            "forms/2025/f1040.fields.toml",
            "forms/official/2025/f1040.pdf",
            "--year",
            "2026",
            "--source",
            "irs.dft.f1040.2026",
            "--pdf",
            "f1040.pdf",
            "--json",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        let parsed = parse_migrate_args(&args).unwrap();
        assert_eq!(parsed.old_map, "forms/2025/f1040.fields.toml");
        assert_eq!(parsed.new_pdf, "forms/official/2025/f1040.pdf");
        assert_eq!(parsed.to_year, 2026);
        assert_eq!(parsed.source.as_deref(), Some("irs.dft.f1040.2026"));
        assert!(parsed.json);
    }

    #[test]
    fn parses_pdf_migrate_batch_flags_and_candidate_filenames() {
        let args: Vec<String> = ["--year", "2026", "--from-year", "2025", "--json"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let parsed = parse_migrate_batch_args(&args).unwrap();
        assert_eq!(parsed.from_year, 2025);
        assert_eq!(parsed.to_year, 2026);
        assert!(parsed.json);

        assert_eq!(
            candidate_pdf_filenames("irs.blank.f1040.2025", 2025, 2026),
            vec![
                "irs.blank.f1040.2026.pdf",
                "irs.dft.f1040.2026.pdf",
                "irs.f1040.2026.pdf",
            ]
        );
        assert_eq!(
            candidate_pdf_filenames("irs.f1040x.2025", 2025, 2026),
            vec!["irs.f1040x.2026.pdf", "irs.dft.f1040x.2026.pdf"]
        );
        assert_eq!(
            candidate_pdf_filenames("mn-dor.m1.2025", 2025, 2026),
            vec!["mn-dor.m1.2026.pdf"]
        );
        assert_eq!(
            candidate_pdf_filenames("dc-otr.d40_fillable.2025", 2025, 2026),
            vec!["dc-otr.d40_fillable.2026.pdf", "dc-otr.d40.2026.pdf"]
        );
    }
}
