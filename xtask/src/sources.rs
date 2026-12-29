//! Source registry: validate `research/sources/*.toml`, download each document into
//! `research/cache/<id>.<ext>`, and verify its SHA-256 (docs/CONVENTIONS.md#source-registry).
//!
//! - An entry whose cached file already hashes to the registered `sha256` is skipped.
//! - A hash mismatch is an error: the document changed upstream (or the registry is wrong), and
//!   every citation into it needs re-checking before the new hash is recorded.
//! - `--update` records the hash of entries registered with `sha256 = ""` (new entries). It never
//!   overwrites a hash that is already recorded.
//! - HTML pages are hashed with their `<script>` elements removed and volatile WordPress
//!   GTranslate wrapper ids (`gt-wrapper-<digits>`) normalized: ftb.ca.gov injects a fresh CDN
//!   beacon token into every response, and tax.newmexico.gov assigns random `gt-wrapper-*` ids,
//!   so the raw bytes never repeat. The cache keeps the raw file.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::repo_root;

const SOURCES_DIR: &str = "research/sources";
const CACHE_DIR: &str = "research/cache";
const PUBLISHERS: &[&str] = &[
    "IRS",
    "FTB",
    "Congress",
    "Treasury",
    "FinCEN",
    "CA-Legislature",
    "NYS-DTF",
];
/// All 52 sub-federal USPS codes (50 states + DC + PR).
const STATE_CODES: &[&str] = &[
    "AK", "AL", "AR", "AZ", "CA", "CO", "CT", "DC", "DE", "FL", "GA", "HI", "IA", "ID", "IL", "IN",
    "KS", "KY", "LA", "MA", "MD", "ME", "MI", "MN", "MO", "MS", "MT", "NC", "ND", "NE", "NH", "NJ",
    "NM", "NV", "NY", "OH", "OK", "OR", "PA", "PR", "RI", "SC", "SD", "TN", "TX", "UT", "VA", "VT",
    "WA", "WI", "WV", "WY",
];
/// Valid agency/legislature suffixes following `<ST>-` for sub-federal sources.
const STATE_PUBLISHER_SUFFIXES: &[&str] = &[
    "DOR",
    "DR",
    "DFA",
    "OTR",
    "Hacienda",
    "Comptroller",
    "Tax",
    "TRS",
    "DOT",
    "DRS",
    "DTF",
    "LDOR",
    "Legislature",
    "DRA",
    "TRD",
    "STC",
    "OTC",
    "MRS",
    "Treasury",
    "FTB",
    "DOTAX",
    "ADOR",
];

pub(crate) fn is_valid_publisher(publisher: &str) -> bool {
    if PUBLISHERS.contains(&publisher) {
        return true;
    }
    if let Some((state, suffix)) = publisher.split_once('-') {
        return STATE_CODES.contains(&state) && STATE_PUBLISHER_SUFFIXES.contains(&suffix);
    }
    false
}

pub(crate) fn resolve_cache_dir(root: &Path) -> PathBuf {
    match std::env::var_os("T4A_CACHE_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => root.join(CACHE_DIR),
    }
}

pub(crate) fn filter_entries<'a>(entries: &'a [Entry], filter: Option<&str>) -> Vec<&'a Entry> {
    match filter {
        Some(substr) => entries.iter().filter(|e| e.file.contains(substr)).collect(),
        None => entries.iter().collect(),
    }
}
/// `format` values that override the URL's extension (extensionless web pages).
const FORMATS: &[&str] = &["html", "json", "xml", "pdf"];
// ftb.ca.gov answers 403 to agents containing "fetch"; keep this plain product token.
const USER_AGENT: &str = concat!("taxreturn4all/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegistryFile {
    #[serde(default)]
    source: Vec<Source>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Source {
    pub id: String,
    pub title: String,
    pub publisher: String,
    pub url: String,
    pub revision: String,
    pub retrieved: String,
    pub sha256: String,
    /// Cache/hash format when the URL path has no usable extension, e.g. `html` for an
    /// extensionless web page, so its `<script>` elements are left out of the hash.
    #[serde(default)]
    pub format: Option<String>,
    /// Free-form reviewer notes; not used by the tool.
    #[serde(default)]
    #[allow(dead_code)]
    pub notes: Option<String>,
}

/// A registry entry together with the file it came from.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub file: String,
    pub source: Source,
}

impl Source {
    /// Cache file extension, taken from the URL path (`.pdf`, `.zip`, ...); `bin` if none.
    pub fn extension(&self) -> String {
        if let Some(format) = &self.format {
            return format.clone();
        }
        let path = self.url.split(['?', '#']).next().unwrap_or("");
        let last = path.rsplit('/').next().unwrap_or("");
        match last.rsplit_once('.') {
            Some((_, ext))
                if (1..=5).contains(&ext.len())
                    && ext.chars().all(|c| c.is_ascii_alphanumeric()) =>
            {
                ext.to_ascii_lowercase()
            }
            _ => "bin".to_string(),
        }
    }
}

pub fn run(update: bool, filter: Option<&str>) -> ExitCode {
    let root = repo_root();
    let all_entries = match load_registry(&root.join(SOURCES_DIR)) {
        Ok(entries) => entries,
        Err(errors) => {
            for e in &errors {
                eprintln!("fetch-sources: {e}");
            }
            eprintln!(
                "fetch-sources: registry invalid ({} error(s))",
                errors.len()
            );
            return ExitCode::FAILURE;
        }
    };
    let entries = filter_entries(&all_entries, filter);
    if filter.is_some() && entries.is_empty() {
        eprintln!(
            "fetch-sources: no registry files matched filter {:?}",
            filter.unwrap_or_default()
        );
        return ExitCode::FAILURE;
    }
    let pending: Vec<&Entry> = entries
        .iter()
        .copied()
        .filter(|e| e.source.sha256.is_empty())
        .collect();
    if !update && !pending.is_empty() {
        for e in &pending {
            eprintln!(
                "fetch-sources: {} ({}) has no sha256; run `cargo xtask fetch-sources --update`",
                e.source.id, e.file
            );
        }
        return ExitCode::FAILURE;
    }

    let cache = resolve_cache_dir(&root);
    if let Err(e) = fs::create_dir_all(&cache) {
        eprintln!("fetch-sources: cannot create {}: {e}", cache.display());
        return ExitCode::FAILURE;
    }

    let agent = ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .build()
        .new_agent();
    let mut failures = 0usize;
    let mut recorded: Vec<(Entry, String)> = Vec::new();
    for entry in &entries {
        let src = &entry.source;
        let path = cache.join(format!("{}.{}", src.id, src.extension()));
        if !src.sha256.is_empty() && path.exists() {
            match hash_file(&path, &src.extension()) {
                Ok(h) if h == src.sha256 => {
                    println!("ok       {}", src.id);
                    continue;
                }
                Ok(_) => println!("stale    {} (cached copy differs; re-downloading)", src.id),
                Err(e) => println!("stale    {} ({e}; re-downloading)", src.id),
            }
        }
        let part = path.with_extension(format!("{}.part", src.extension()));
        let hash = match download(&agent, &src.url, &part)
            .and_then(|()| hash_file(&part, &src.extension()))
        {
            Ok(h) => h,
            Err(e) => {
                eprintln!("FAILED   {}: {e}", src.id);
                failures += 1;
                continue;
            }
        };
        if src.sha256.is_empty() || hash == src.sha256 {
            if let Err(e) = fs::rename(&part, &path) {
                eprintln!("FAILED   {}: {e}", src.id);
                failures += 1;
                continue;
            }
        }
        if src.sha256.is_empty() {
            println!("new      {} sha256={hash}", src.id);
            recorded.push(((*entry).clone(), hash));
        } else if hash == src.sha256 {
            println!("fetched  {}", src.id);
        } else {
            let _ = fs::remove_file(&part);
            eprintln!(
                "MISMATCH {}: registry {} but {} serves {hash}; re-check every citation into it",
                src.id, src.sha256, src.url
            );
            failures += 1;
        }
    }

    for (entry, hash) in &recorded {
        let file = root.join(SOURCES_DIR).join(&entry.file);
        let result = fs::read_to_string(&file)
            .map_err(|e| e.to_string())
            .and_then(|text| record_hash(&text, &entry.source.id, hash))
            .and_then(|text| fs::write(&file, text).map_err(|e| e.to_string()));
        if let Err(e) = result {
            eprintln!(
                "fetch-sources: cannot record hash for {}: {e}",
                entry.source.id
            );
            failures += 1;
        }
    }

    if failures > 0 {
        eprintln!("fetch-sources: {failures} source(s) failed");
        return ExitCode::FAILURE;
    }
    println!("fetch-sources: {} source(s) verified", entries.len());
    ExitCode::SUCCESS
}

/// Reads and validates every `*.toml` registry file in `dir`.
pub(crate) fn load_registry(dir: &Path) -> Result<Vec<Entry>, Vec<String>> {
    let mut files: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect(),
        Err(e) => return Err(vec![format!("cannot read {}: {e}", dir.display())]),
    };
    files.sort();
    let mut parsed = Vec::new();
    let mut errors = Vec::new();
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        match fs::read_to_string(&path) {
            Ok(text) => parsed.push((name, text)),
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    match validate(&parsed) {
        Ok(entries) if errors.is_empty() => Ok(entries),
        Ok(_) => Err(errors),
        Err(mut more) => {
            errors.append(&mut more);
            Err(errors)
        }
    }
}

/// Parses `(file name, contents)` pairs and checks every entry: required fields non-empty, ids
/// well-formed and unique across all files, known publisher, https URL, ISO retrieval date, and a
/// lowercase hex SHA-256 (or `""` for a new entry awaiting `--update`).
pub(crate) fn validate(files: &[(String, String)]) -> Result<Vec<Entry>, Vec<String>> {
    let mut errors = Vec::new();
    let mut entries = Vec::new();
    let mut seen: HashMap<String, String> = HashMap::new();
    for (file, text) in files {
        let reg: RegistryFile = match toml::from_str(text) {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!("{file}: {e}"));
                continue;
            }
        };
        for src in reg.source {
            let at = format!(
                "{file}: {}",
                if src.id.is_empty() {
                    "<no id>"
                } else {
                    &src.id
                }
            );
            for (field, value) in [
                ("id", &src.id),
                ("title", &src.title),
                ("publisher", &src.publisher),
                ("url", &src.url),
                ("revision", &src.revision),
                ("retrieved", &src.retrieved),
            ] {
                if value.trim().is_empty() {
                    errors.push(format!("{at}: `{field}` is empty"));
                }
            }
            if !src.id.is_empty() && !valid_id(&src.id) {
                errors.push(format!(
                    "{at}: id must look like <publisher>.<document>.<edition> (lowercase a-z, 0-9, '-', '_')"
                ));
            }
            if !src.publisher.is_empty() && !is_valid_publisher(&src.publisher) {
                errors.push(format!(
                    "{at}: publisher `{}` is not in {PUBLISHERS:?} or a valid <ST>-<Agency> pattern",
                    src.publisher
                ));
            }
            if let Some(format) = &src.format
                && !FORMATS.contains(&format.as_str())
            {
                errors.push(format!("{at}: format `{format}` is not one of {FORMATS:?}"));
            }
            if !src.url.is_empty() && !src.url.starts_with("https://") {
                errors.push(format!("{at}: url must be https"));
            }
            if !src.retrieved.is_empty() && !valid_date(&src.retrieved) {
                errors.push(format!("{at}: retrieved must be YYYY-MM-DD"));
            }
            if !src.sha256.is_empty()
                && !(src.sha256.len() == 64
                    && src
                        .sha256
                        .chars()
                        .all(|c| matches!(c, '0'..='9' | 'a'..='f')))
            {
                errors.push(format!(
                    "{at}: sha256 must be 64 lowercase hex digits (or \"\")"
                ));
            }
            if !src.id.is_empty() {
                if let Some(other) = seen.get(&src.id) {
                    errors.push(format!("{at}: duplicate id (also in {other})"));
                } else {
                    seen.insert(src.id.clone(), file.clone());
                }
            }
            entries.push(Entry {
                file: file.clone(),
                source: src,
            });
        }
    }
    if errors.is_empty() {
        Ok(entries)
    } else {
        Err(errors)
    }
}

fn valid_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    parts.len() >= 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && !p.starts_with('-')
                && p.chars()
                    .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-' | '_'))
        })
}

fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && matches!(s[5..7].parse::<u8>(), Ok(1..=12))
        && matches!(s[8..10].parse::<u8>(), Ok(1..=31))
}

/// Replaces `sha256 = ""` in the `[[source]]` block whose id is `id`.
pub(crate) fn record_hash(text: &str, id: &str, hash: &str) -> Result<String, String> {
    let id_line = format!("id = \"{id}\"");
    let mut out = String::with_capacity(text.len() + 64);
    let mut in_block = false;
    let mut done = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed == "[[source]]" {
            in_block = false;
        } else if trimmed.starts_with(&id_line) {
            in_block = true;
        }
        if in_block && !done && trimmed.starts_with("sha256") {
            let (key, value) = trimmed.split_once('=').unwrap_or((trimmed, ""));
            if key.trim() == "sha256" && value.trim().starts_with("\"\"") {
                let indent = &line[..line.len() - line.trim_start().len()];
                let eol = if line.ends_with("\r\n") {
                    "\r\n"
                } else if line.ends_with('\n') {
                    "\n"
                } else {
                    ""
                };
                out.push_str(&format!("{indent}sha256 = \"{hash}\"{eol}"));
                done = true;
                continue;
            }
        }
        out.push_str(line);
    }
    if done {
        Ok(out)
    } else {
        Err(format!("no `sha256 = \"\"` line found for {id}"))
    }
}

/// Streams `url` into `dest`.
fn download(agent: &ureq::Agent, url: &str, dest: &Path) -> Result<(), String> {
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    let mut reader = response.body_mut().as_reader();
    let mut file = fs::File::create(dest).map_err(|e| e.to_string())?;
    std::io::copy(&mut reader, &mut file).map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())
}

/// The registry hash of a cached file: raw bytes, except HTML normalized for hashing.
fn hash_file(path: &Path, extension: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let content = if matches!(extension, "html" | "htm") {
        normalize_html(&bytes)
    } else {
        bytes
    };
    Ok(hex(&Sha256::digest(&content)))
}

/// Normalizes HTML bytes before hashing: removes `<script>` elements and replaces random
/// WordPress GTranslate wrapper ids (`gt-wrapper-<digits>`) with `gt-wrapper-0`.
fn normalize_html(html: &[u8]) -> Vec<u8> {
    let stripped = strip_scripts(html);
    normalize_gtranslate_ids(&stripped)
}

/// Replaces ASCII `gt-wrapper-<digits>` (one or more ASCII digits) with `gt-wrapper-0`.
fn normalize_gtranslate_ids(html: &[u8]) -> Vec<u8> {
    const PREFIX: &[u8] = b"gt-wrapper-";
    let mut out = Vec::with_capacity(html.len());
    let mut at = 0;
    while at < html.len() {
        if let Some(rel) = html[at..].windows(PREFIX.len()).position(|w| w == PREFIX) {
            let start = at + rel;
            let digits_start = start + PREFIX.len();
            let mut digits_end = digits_start;
            while digits_end < html.len() && html[digits_end].is_ascii_digit() {
                digits_end += 1;
            }
            out.extend_from_slice(&html[at..digits_start]);
            if digits_end > digits_start {
                out.push(b'0');
                at = digits_end;
            } else {
                at = digits_start;
            }
        } else {
            out.extend_from_slice(&html[at..]);
            break;
        }
    }
    out
}

/// Removes every `<script ...>...</script>` element (tag names matched case-insensitively). An
/// unterminated element is removed through the end of the input.
fn strip_scripts(html: &[u8]) -> Vec<u8> {
    fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
        hay.get(from..)?
            .windows(needle.len())
            .position(|w| w.eq_ignore_ascii_case(needle))
            .map(|i| i + from)
    }
    let mut out = Vec::with_capacity(html.len());
    let mut at = 0;
    while let Some(start) = find(html, b"<script", at) {
        out.extend_from_slice(&html[at..start]);
        at = match find(html, b"</script>", start) {
            Some(end) => end + b"</script>".len(),
            None => html.len(),
        };
    }
    out.extend_from_slice(&html[at..]);
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn entry(id: &str, sha: &str) -> String {
        format!(
            "[[source]]\nid = \"{id}\"\ntitle = \"T\"\npublisher = \"IRS\"\n\
             url = \"https://www.irs.gov/pub/irs-prior/x--2025.pdf\"\nrevision = \"2025\"\n\
             retrieved = \"2026-10-21\"\nsha256 = \"{sha}\"\n"
        )
    }

    fn files(list: &[(&str, String)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(n, t)| (n.to_string(), t.clone()))
            .collect()
    }

    #[test]
    fn accepts_valid_entries_including_pending_hash() {
        let text = entry("irs.i1040gi.2025", HASH) + &entry("irs.i1040sca.2025", "");
        let entries = validate(&files(&[("a.toml", text)])).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].source.extension(), "pdf");
    }

    #[test]
    fn rejects_duplicate_ids_across_files() {
        let errs = validate(&files(&[
            ("a.toml", entry("irs.f1040.2025", HASH)),
            ("b.toml", entry("irs.f1040.2025", HASH)),
        ]))
        .unwrap_err();
        assert_eq!(errs.len(), 1);
        assert!(errs[0].contains("duplicate id") && errs[0].contains("a.toml"));
    }

    #[test]
    fn rejects_missing_and_empty_fields() {
        let missing = "[[source]]\nid = \"irs.f1040.2025\"\ntitle = \"T\"\n";
        assert!(validate(&files(&[("a.toml", missing.to_string())])).is_err());
        let empty = entry("irs.f1040.2025", HASH).replace("title = \"T\"", "title = \"\"");
        let errs = validate(&files(&[("a.toml", empty)])).unwrap_err();
        assert!(errs[0].contains("`title` is empty"), "{errs:?}");
    }

    #[test]
    fn rejects_unknown_fields_and_bad_values() {
        let typo = entry("irs.f1040.2025", HASH).replace("revision", "revison");
        assert!(validate(&files(&[("a.toml", typo)])).is_err());
        let cases = [
            entry("IRS.f1040.2025", HASH),
            entry("irs.f1040", HASH),
            entry("irs.f1040.2025", "ABC"),
            entry("irs.f1040.2025", HASH).replace("\"IRS\"", "\"SSA\""),
            entry("irs.f1040.2025", HASH).replace("https://", "http://"),
            entry("irs.f1040.2025", HASH).replace("2026-10-21", "10/21/2026"),
        ];
        for case in cases {
            assert!(
                validate(&files(&[("a.toml", case.clone())])).is_err(),
                "{case}"
            );
        }
    }

    #[test]
    fn extension_falls_back_to_bin() {
        let mut src = validate(&files(&[("a.toml", entry("irs.f1040.2025", HASH))])).unwrap()[0]
            .source
            .clone();
        src.url = "https://uscode.house.gov/download/htm_usc26@119-121.zip".into();
        assert_eq!(src.extension(), "zip");
        src.url = "https://www.irs.gov/newsroom/some-page".into();
        assert_eq!(src.extension(), "bin");
        // An extensionless web page declares its format so its scripts are not hashed.
        src.format = Some("html".into());
        assert_eq!(src.extension(), "html");
    }

    #[test]
    fn rejects_unknown_format() {
        let bad = entry("irs.f1040.2025", HASH)
            + "format = \"docx\"
";
        assert!(validate(&files(&[("a.toml", bad)])).is_err());
        let good = entry("irs.f1040.2025", HASH)
            + "format = \"html\"
";
        assert!(validate(&files(&[("a.toml", good)])).is_ok());
    }

    #[test]
    fn html_hash_ignores_script_elements_only() {
        let a = b"<html><head><SCRIPT src=x>token=1</script></head><p>Line 7: .50</p></html>";
        let b = b"<html><head><script src=x>token=2</SCRIPT></head><p>Line 7: .50</p></html>";
        let changed = b"<html><head><script>token=1</script></head><p>Line 7: .43</p></html>";
        assert_eq!(strip_scripts(a), strip_scripts(b));
        assert_ne!(strip_scripts(a), strip_scripts(changed));
        assert_eq!(strip_scripts(b"<p>x</p><script>never closed"), b"<p>x</p>");
    }

    #[test]
    fn html_hash_ignores_random_gtranslate_wrapper_ids() {
        let a = b"<div class=\"gtranslate_wrapper\" id=\"gt-wrapper-69571635\"></div><p>$656</p>";
        let b = b"<div class=\"gtranslate_wrapper\" id=\"gt-wrapper-77325820\"></div><p>$656</p>";
        let changed =
            b"<div class=\"gtranslate_wrapper\" id=\"gt-wrapper-77325820\"></div><p>$657</p>";
        assert_eq!(normalize_html(a), normalize_html(b));
        assert_ne!(normalize_html(a), normalize_html(changed));
        assert_eq!(
            normalize_gtranslate_ids(b"gt-wrapper-abc"),
            b"gt-wrapper-abc"
        );
    }

    #[test]
    fn record_hash_fills_only_the_named_pending_entry() {
        let text = entry("irs.a.2025", "") + "\n" + &entry("irs.b.2025", "");
        let out = record_hash(&text, "irs.b.2025", HASH).unwrap();
        let entries = validate(&files(&[("a.toml", out)])).unwrap();
        assert_eq!(entries[0].source.sha256, "");
        assert_eq!(entries[1].source.sha256, HASH);
        let filled = entry("irs.a.2025", HASH);
        assert!(record_hash(&filled, "irs.a.2025", HASH).is_err());
    }

    #[test]
    fn accepts_all_52_state_publishers_and_rejects_invalid_ones() {
        assert_eq!(STATE_CODES.len(), 52);
        for st in STATE_CODES {
            let dor = format!("{st}-DOR");
            let leg = format!("{st}-Legislature");
            assert!(is_valid_publisher(&dor), "{dor} should be accepted");
            assert!(is_valid_publisher(&leg), "{leg} should be accepted");
        }
        for pub_name in [
            "IRS",
            "FTB",
            "Congress",
            "Treasury",
            "FinCEN",
            "CA-Legislature",
            "NYS-DTF",
            "AL-DOR",
            "AK-DR",
            "AR-DFA",
            "DC-OTR",
            "PR-Hacienda",
            "TX-Comptroller",
            "HI-Tax",
            "VA-DOT",
            "CT-DRS",
            "NY-DTF",
            "LA-LDOR",
            "MA-DOR",
            "MA-Legislature",
        ] {
            let text = entry("test.doc.2025", HASH).replace("\"IRS\"", &format!("\"{pub_name}\""));
            assert!(
                validate(&files(&[("state.toml", text)])).is_ok(),
                "{pub_name} should pass validation"
            );
        }
        for bad in ["SSA", "XX-DOR", "CA-Unknown", "NY-"] {
            let text = entry("test.doc.2025", HASH).replace("\"IRS\"", &format!("\"{bad}\""));
            assert!(
                validate(&files(&[("bad.toml", text)])).is_err(),
                "{bad} should be rejected"
            );
        }
    }

    #[test]
    fn filter_entries_matches_registry_filenames() {
        let entries = validate(&files(&[
            ("fed-core-2025.toml", entry("irs.f1040.2025", HASH)),
            ("ny-2025.toml", entry("nys.it201.2025", HASH)),
            ("ma-2025.toml", entry("ma.form1.2025", "")),
        ]))
        .unwrap();
        assert_eq!(filter_entries(&entries, None).len(), 3);
        let ma = filter_entries(&entries, Some("ma-2025"));
        assert_eq!(ma.len(), 1);
        assert_eq!(ma[0].file, "ma-2025.toml");
        assert!(filter_entries(&entries, Some("nonexistent")).is_empty());
    }
}
