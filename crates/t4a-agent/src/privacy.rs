//! Zero-knowledge PII pseudonymization for outbound AI prompts and tool responses.
//!
//! Replaces configured real names (`taxpayer`, `spouse`, dependents) with neutral placeholders
//! (`Person A`, `Person B`, ...), redacts SSNs (`[SSN-REDACTED]`) and EINs (`[EIN-REDACTED]`),
//! tracks replacement counts, and unmasks `Person A` style placeholders back to real names locally.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use regex::{Regex, RegexBuilder};

pub const SSN_REDACTED: &str = "[SSN-REDACTED]";
pub const EIN_REDACTED: &str = "[EIN-REDACTED]";

fn ssn_regex() -> Regex {
    // Match 3-2-4 SSNs even when PDF text extraction strips spaces before the digits (e.g. `SSN900-00-0000`),
    // while avoiding partial matches inside longer digit sequences.
    Regex::new(r"(?P<pre>^|[^0-9])\d{3}[- ]\d{2}[- ]\d{4}(?P<post>[^0-9]|$)")
        .expect("valid SSN regex")
}

fn ein_regex() -> Regex {
    Regex::new(r"(?P<pre>^|[^0-9])\d{2}-\d{7}(?P<post>[^0-9]|$)").expect("valid EIN regex")
}

fn index_to_letter(mut index: usize) -> String {
    let mut chars = Vec::new();
    loop {
        let rem = (index % 26) as u8;
        chars.push((b'A' + rem) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    chars.into_iter().rev().collect()
}

/// Strips raw SSNs and EINs from `text`, returning `(sanitized_text, replacement_count)`.
pub fn strip_ssn_and_ein(text: &str) -> (String, usize) {
    let mut count = 0usize;
    let ssn_re = ssn_regex();
    let mut after_ssn = text.to_string();
    loop {
        let matches = ssn_re.find_iter(&after_ssn).count();
        if matches == 0 {
            break;
        }
        count += matches;
        after_ssn = ssn_re
            .replace_all(&after_ssn, format!("${{pre}}{SSN_REDACTED}${{post}}"))
            .into_owned();
    }

    let ein_re = ein_regex();
    let mut after_ein = after_ssn;
    loop {
        let matches = ein_re.find_iter(&after_ein).count();
        if matches == 0 {
            break;
        }
        count += matches;
        after_ein = ein_re
            .replace_all(&after_ein, format!("${{pre}}{EIN_REDACTED}${{post}}"))
            .into_owned();
    }

    (after_ein, count)
}

/// Replaces real person names with `Person A`, `Person B`, ... and redacts SSNs/EINs.
#[derive(Debug, Clone)]
pub struct Pseudonymizer {
    disabled: bool,
    real_to_pseudo: Vec<(String, String)>,
    pseudo_to_real: Vec<(String, String)>,
    replacement_count: Arc<AtomicUsize>,
}

impl Default for Pseudonymizer {
    fn default() -> Self {
        Self::new(&[])
    }
}

impl Pseudonymizer {
    /// Constructs a pseudonymizer from an ordered list of real names (e.g. taxpayer, spouse,
    /// dependents). SSNs and EINs are still redacted even when `names` is empty.
    pub fn new(names: &[String]) -> Self {
        let mut real_to_pseudo = Vec::new();
        let mut seen = HashSet::new();
        let mut idx = 0usize;

        for raw in names {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("unassigned") {
                continue;
            }
            let lower = trimmed.to_lowercase();
            if !seen.insert(lower) {
                continue;
            }
            let pseudo = format!("Person {}", index_to_letter(idx));
            idx += 1;
            real_to_pseudo.push((trimmed.to_string(), pseudo));
        }

        // Longest names first so compound names mask before shorter tokens.
        real_to_pseudo.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

        let mut pseudo_to_real: Vec<(String, String)> = real_to_pseudo
            .iter()
            .map(|(real, pseudo)| (pseudo.clone(), real.clone()))
            .collect();
        pseudo_to_real.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

        Self {
            disabled: false,
            real_to_pseudo,
            pseudo_to_real,
            replacement_count: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Constructs a pseudonymizer from `(role_or_label, real_name)` pairs.
    pub fn from_pairs<K: AsRef<str>, V: AsRef<str>>(pairs: &[(K, V)]) -> Self {
        let names: Vec<String> = pairs
            .iter()
            .map(|(_, name)| name.as_ref().to_string())
            .collect();
        Self::new(&names)
    }

    /// Constructs a pass-through pseudonymizer (no masking or redaction).
    pub fn disabled() -> Self {
        Self {
            disabled: true,
            real_to_pseudo: Vec::new(),
            pseudo_to_real: Vec::new(),
            replacement_count: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Returns whether pseudonymization is enabled.
    pub fn is_enabled(&self) -> bool {
        !self.disabled
    }

    /// Total number of name/SSN/EIN replacements performed across `mask` calls on this instance.
    pub fn replacement_count(&self) -> usize {
        self.replacement_count.load(Ordering::Relaxed)
    }

    /// Local-only legend mapping `"Person A"` -> real name for UI display.
    pub fn legend(&self) -> BTreeMap<String, String> {
        if self.disabled {
            return BTreeMap::new();
        }
        self.pseudo_to_real.iter().cloned().collect()
    }

    /// Masks configured real names, SSNs, and EINs in `text`.
    pub fn mask(&self, text: &str) -> String {
        if self.disabled || text.is_empty() {
            return text.to_string();
        }

        let (mut current, mut count) = strip_ssn_and_ein(text);

        for (real_name, pseudo) in &self.real_to_pseudo {
            let escaped = regex::escape(real_name);
            let left_b = if real_name
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                r"\b"
            } else {
                ""
            };
            let right_b = if real_name
                .chars()
                .last()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                r"\b"
            } else {
                ""
            };
            let pattern = format!("{left_b}{escaped}{right_b}");
            if let Ok(re) = RegexBuilder::new(&pattern).case_insensitive(true).build() {
                let hits = re.find_iter(&current).count();
                if hits > 0 {
                    count += hits;
                    current = re.replace_all(&current, pseudo.as_str()).into_owned();
                }
            }
        }

        if count > 0 {
            self.replacement_count.fetch_add(count, Ordering::Relaxed);
        }
        current
    }

    /// Restores `Person A` style placeholders back to real names. Redacted SSNs/EINs remain redacted.
    pub fn unmask(&self, text: &str) -> String {
        if self.disabled || text.is_empty() || self.pseudo_to_real.is_empty() {
            return text.to_string();
        }
        let mut current = text.to_string();
        for (pseudo, real_name) in &self.pseudo_to_real {
            let pattern = format!(r"\b{}\b", regex::escape(pseudo));
            if let Ok(re) = Regex::new(&pattern) {
                current = re.replace_all(&current, real_name.as_str()).into_owned();
            }
        }
        current
    }

    /// Recursively masks all string values and object keys inside a JSON value.
    pub fn mask_json(&self, value: &serde_json::Value) -> serde_json::Value {
        if self.disabled {
            return value.clone();
        }
        match value {
            serde_json::Value::String(s) => serde_json::Value::String(self.mask(s)),
            serde_json::Value::Array(items) => {
                serde_json::Value::Array(items.iter().map(|i| self.mask_json(i)).collect())
            }
            serde_json::Value::Object(map) => {
                let mut out = serde_json::Map::with_capacity(map.len());
                for (k, v) in map {
                    out.insert(self.mask(k), self.mask_json(v));
                }
                serde_json::Value::Object(out)
            }
            other => other.clone(),
        }
    }

    /// Recursively unmasks `Person A` placeholders inside a JSON value.
    pub fn unmask_json(&self, value: &serde_json::Value) -> serde_json::Value {
        if self.disabled {
            return value.clone();
        }
        match value {
            serde_json::Value::String(s) => serde_json::Value::String(self.unmask(s)),
            serde_json::Value::Array(items) => {
                serde_json::Value::Array(items.iter().map(|i| self.unmask_json(i)).collect())
            }
            serde_json::Value::Object(map) => {
                let mut out = serde_json::Map::with_capacity(map.len());
                for (k, v) in map {
                    out.insert(self.unmask(k), self.unmask_json(v));
                }
                serde_json::Value::Object(out)
            }
            other => other.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pseudonymizer_masks_names_ssns_eins_and_tracks_count() {
        let p = Pseudonymizer::from_pairs(&[
            ("taxpayer", "Alice Taxpayer"),
            ("spouse", "Bob"),
            ("dependent", "Alice"),
        ]);
        let input = concat!(
            "W-2 for alice taxpayer (SSN 900-12-3456) ", // pii-ok: synthetic test SSN
            "and Bob at Acme EIN 12-3456789; also Alice."  // pii-ok: synthetic test EIN
        );
        let masked = p.mask(input);
        assert!(!masked.contains("Alice Taxpayer"));
        assert!(!masked.contains("alice taxpayer"));
        assert!(!masked.contains("Bob"));
        assert!(!masked.contains("900-12-3456")); // pii-ok: synthetic test SSN
        assert!(!masked.contains("12-3456789")); // pii-ok: synthetic test EIN
        assert!(masked.contains("Person A"));
        assert!(masked.contains("Person B"));
        assert!(masked.contains("Person C"));
        assert!(masked.contains(SSN_REDACTED));
        assert!(masked.contains(EIN_REDACTED));
        assert_eq!(p.replacement_count(), 5);

        // Legend maps pseudonyms back to real names locally.
        assert_eq!(
            p.legend().get("Person A").map(String::as_str),
            Some("Alice Taxpayer")
        );

        // Unmask restores names case-sensitively without touching plain English or redactions.
        let reply = "Person A and Person B earned wages; per person a year SSN [SSN-REDACTED].";
        let unmasked = p.unmask(reply);
        assert_eq!(
            unmasked,
            "Alice Taxpayer and Bob earned wages; per person a year SSN [SSN-REDACTED]."
        );
    }

    #[test]
    fn disabled_pseudonymizer_passes_through() {
        let p = Pseudonymizer::disabled();
        let raw = "Alice 900-12-3456"; // pii-ok: synthetic test SSN
        assert_eq!(p.mask(raw), raw);
        assert_eq!(p.unmask("Person A"), "Person A");
        assert_eq!(p.replacement_count(), 0);
        assert!(p.legend().is_empty());
    }
}
