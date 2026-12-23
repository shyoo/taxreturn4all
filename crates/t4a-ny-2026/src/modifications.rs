//! New York State modifications (Form IT-225) rules for tax year 2026 (Phase 2).
//!
//! Specification: `research/specs/2026/ny/it201-phase2.md`

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::Deserialize;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::Money;

use crate::rules::{money, node};

const IT225_CITE: &str = "Form IT-225 (2025); IT-225-I (2025); TSB-M / N-26-1 (2026)";
const IT201_MOD: &str = "Form IT-201 lines 23 and 31; IT-201-I (2025) pp. 8-10";

pub const MODIFICATIONS_PARAMS_TOML: &str = include_str!("../modifications_params.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeCatalog {
    pub source: String,
    pub individual_codes: Vec<String>,
    pub entity_codes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExclusionEntry {
    pub code: String,
    pub dedicated_line: String,
    pub description: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExclusionsCatalog {
    pub source: String,
    pub entries: Vec<ExclusionEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub schedule_a: CodeCatalog,
    pub schedule_b: CodeCatalog,
    pub it201_exclusions: ExclusionsCatalog,
}

impl ModificationsParams {
    pub fn load() -> &'static ModificationsParams {
        static PARAMS: OnceLock<ModificationsParams> = OnceLock::new();
        PARAMS.get_or_init(|| {
            toml::from_str(MODIFICATIONS_PARAMS_TOML).expect("valid modifications_params.toml")
        })
    }

    pub fn exclusion_for_code(&self, code: &str) -> Option<&ExclusionEntry> {
        self.it201_exclusions
            .entries
            .iter()
            .find(|e| e.code == code)
    }

    pub fn is_valid_addition_individual(&self, code: &str) -> bool {
        self.schedule_a.individual_codes.iter().any(|c| c == code)
    }

    pub fn is_valid_addition_entity(&self, code: &str) -> bool {
        self.schedule_a.entity_codes.iter().any(|c| c == code)
    }

    pub fn is_valid_subtraction_individual(&self, code: &str) -> bool {
        self.schedule_b.individual_codes.iter().any(|c| c == code)
    }

    pub fn is_valid_subtraction_entity(&self, code: &str) -> bool {
        self.schedule_b.entity_codes.iter().any(|c| c == code)
    }
}

const ROWS: [&str; 7] = ["a", "b", "c", "d", "e", "f", "g"];

fn normalize_code(raw: &str, default_prefix: &str) -> String {
    let trimmed = raw.trim().to_uppercase();
    if trimmed.starts_with("A-")
        || trimmed.starts_with("EA-")
        || trimmed.starts_with("S-")
        || trimmed.starts_with("ES-")
    {
        trimmed
    } else if trimmed.chars().all(|c| c.is_ascii_digit()) {
        format!("{default_prefix}{trimmed}")
    } else {
        trimmed
    }
}

fn has_sec168n_federal_depreciation(c: &EvalContext) -> bool {
    c.query("us.f4562.**").iter().any(|(k, v)| {
        (k.ends_with(".l14d") || k.ends_with(".l19k") || k.contains("sec168n"))
            && v.as_money().is_some_and(|m| m > Money::ZERO)
    })
}

fn register_part_rows(
    g: &mut Graph,
    kind_label: &str,
    default_prefix: &str,
    input_prefix: &str,
    line_num: u8,
) -> Result<(), GraphError> {
    for (i, &ch) in ROWS.iter().enumerate() {
        let input_code = format!("ny.it225.{input_prefix}.{i}.code");
        let input_amount = format!("ny.it225.{input_prefix}.{i}.amount");
        let input_alloc = format!("ny.it225.{input_prefix}.{i}.allocated");

        let line_code = format!("ny.it225.l{line_num}{ch}.code");
        let line_a = format!("ny.it225.l{line_num}{ch}.a");
        let line_b = format!("ny.it225.l{line_num}{ch}.b");

        let code_src = input_code.clone();
        let direct_code = line_code.clone();
        let direct_code_cb = direct_code.clone();
        let pfx = default_prefix.to_string();
        node(
            g,
            &line_code,
            &format!("Form IT-225 line {line_num}{ch} {kind_label} code"),
            &input_code,
            IT225_CITE,
            &[&input_code, &direct_code],
            move |c| match c.get_str(&code_src).or_else(|| c.get_str(&direct_code_cb)) {
                Some(s) if !s.trim().is_empty() => Value::Text(normalize_code(s, &pfx)),
                _ => Value::Absent,
            },
        )?;

        let amt_src = input_amount.clone();
        let direct_amt = format!("ny.it225.l{line_num}{ch}.amount");
        let direct_amt_cb = direct_amt.clone();
        money(
            g,
            &line_a,
            &format!("Form IT-225 line {line_num}{ch} {kind_label} amount"),
            &input_amount,
            IT225_CITE,
            &[&input_amount, &direct_amt],
            move |c| {
                let v = c.get_money(&amt_src);
                if !v.is_zero() {
                    v
                } else {
                    c.get_money(&direct_amt_cb)
                }
            },
        )?;

        let alloc_src = input_alloc.clone();
        money(
            g,
            &line_b,
            &format!("Form IT-225 line {line_num}{ch} {kind_label} NYS allocated amount"),
            &input_alloc,
            IT225_CITE,
            &[&input_alloc],
            move |c| c.get_money(&alloc_src),
        )?;
    }
    Ok(())
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "ny.it225.l0.return_it201",
        "Form IT-225 return type IT-201 indicator",
        "true for full-year resident IT-201",
        IT225_CITE,
        &["ny.residency"],
        |c| {
            Value::Bool(matches!(
                c.get_str("ny.residency"),
                None | Some("full_year" | "full_year_resident")
            ))
        },
    )?;

    // Schedule A Part 1 (Lines 1a-1g -> Line 4) and Part 2 (Lines 5a-5g -> Line 8 -> Line 9)
    register_part_rows(g, "addition", "A-", "add", 1)?;
    money(
        g,
        "ny.it225.l2",
        "Form IT-225 line 2 total Part 1 lines 1a through 1g",
        "sum(ny.it225.l1a.a..l1g.a)",
        IT225_CITE,
        &[
            "ny.it225.l1a.a",
            "ny.it225.l1b.a",
            "ny.it225.l1c.a",
            "ny.it225.l1d.a",
            "ny.it225.l1e.a",
            "ny.it225.l1f.a",
            "ny.it225.l1g.a",
        ],
        |c| {
            ROWS.iter()
                .map(|ch| c.get_money(&format!("ny.it225.l1{ch}.a")))
                .sum()
        },
    )?;
    money(
        g,
        "ny.it225.l3",
        "Form IT-225 line 3 additional Part 1 additions total",
        "ny.it225.l3.additional",
        IT225_CITE,
        &["ny.it225.l3.additional"],
        |c| c.get_money("ny.it225.l3.additional"),
    )?;
    money(
        g,
        "ny.it225.l4",
        "Form IT-225 line 4 total Part 1 additions (lines 2 + 3)",
        "ny.it225.l2 + ny.it225.l3",
        IT225_CITE,
        &["ny.it225.l2", "ny.it225.l3"],
        |c| c.get_money("ny.it225.l2") + c.get_money("ny.it225.l3"),
    )?;

    register_part_rows(g, "entity addition", "EA-", "ea", 5)?;
    money(
        g,
        "ny.it225.l6",
        "Form IT-225 line 6 total Part 2 lines 5a through 5g",
        "sum(ny.it225.l5a.a..l5g.a)",
        IT225_CITE,
        &[
            "ny.it225.l5a.a",
            "ny.it225.l5b.a",
            "ny.it225.l5c.a",
            "ny.it225.l5d.a",
            "ny.it225.l5e.a",
            "ny.it225.l5f.a",
            "ny.it225.l5g.a",
        ],
        |c| {
            ROWS.iter()
                .map(|ch| c.get_money(&format!("ny.it225.l5{ch}.a")))
                .sum()
        },
    )?;
    money(
        g,
        "ny.it225.l7",
        "Form IT-225 line 7 additional Part 2 additions total",
        "ny.it225.l7.additional",
        IT225_CITE,
        &["ny.it225.l7.additional"],
        |c| c.get_money("ny.it225.l7.additional"),
    )?;
    money(
        g,
        "ny.it225.l8",
        "Form IT-225 line 8 total Part 2 additions (lines 6 + 7)",
        "ny.it225.l6 + ny.it225.l7",
        IT225_CITE,
        &["ny.it225.l6", "ny.it225.l7"],
        |c| c.get_money("ny.it225.l6") + c.get_money("ny.it225.l7"),
    )?;
    money(
        g,
        "ny.it225.l9",
        "Form IT-225 line 9 total additions (lines 4 + 8)",
        "ny.it225.l4 + ny.it225.l8",
        IT225_CITE,
        &["ny.it225.l4", "ny.it225.l8"],
        |c| c.get_money("ny.it225.l4") + c.get_money("ny.it225.l8"),
    )?;

    // Schedule B Part 1 (Lines 10a-10g -> Line 13) and Part 2 (Lines 14a-14g -> Line 17 -> Line 18)
    register_part_rows(g, "subtraction", "S-", "sub", 10)?;
    money(
        g,
        "ny.it225.l11",
        "Form IT-225 line 11 total Part 1 lines 10a through 10g",
        "sum(ny.it225.l10a.a..l10g.a)",
        IT225_CITE,
        &[
            "ny.it225.l10a.a",
            "ny.it225.l10b.a",
            "ny.it225.l10c.a",
            "ny.it225.l10d.a",
            "ny.it225.l10e.a",
            "ny.it225.l10f.a",
            "ny.it225.l10g.a",
        ],
        |c| {
            ROWS.iter()
                .map(|ch| c.get_money(&format!("ny.it225.l10{ch}.a")))
                .sum()
        },
    )?;
    money(
        g,
        "ny.it225.l12",
        "Form IT-225 line 12 additional Part 1 subtractions total",
        "ny.it225.l12.additional",
        IT225_CITE,
        &["ny.it225.l12.additional"],
        |c| c.get_money("ny.it225.l12.additional"),
    )?;
    money(
        g,
        "ny.it225.l13",
        "Form IT-225 line 13 total Part 1 subtractions (lines 11 + 12)",
        "ny.it225.l11 + ny.it225.l12",
        IT225_CITE,
        &["ny.it225.l11", "ny.it225.l12"],
        |c| c.get_money("ny.it225.l11") + c.get_money("ny.it225.l12"),
    )?;

    register_part_rows(g, "entity subtraction", "ES-", "es", 14)?;
    money(
        g,
        "ny.it225.l15",
        "Form IT-225 line 15 total Part 2 lines 14a through 14g",
        "sum(ny.it225.l14a.a..l14g.a)",
        IT225_CITE,
        &[
            "ny.it225.l14a.a",
            "ny.it225.l14b.a",
            "ny.it225.l14c.a",
            "ny.it225.l14d.a",
            "ny.it225.l14e.a",
            "ny.it225.l14f.a",
            "ny.it225.l14g.a",
        ],
        |c| {
            ROWS.iter()
                .map(|ch| c.get_money(&format!("ny.it225.l14{ch}.a")))
                .sum()
        },
    )?;
    money(
        g,
        "ny.it225.l16",
        "Form IT-225 line 16 additional Part 2 subtractions total",
        "ny.it225.l16.additional",
        IT225_CITE,
        &["ny.it225.l16.additional"],
        |c| c.get_money("ny.it225.l16.additional"),
    )?;
    money(
        g,
        "ny.it225.l17",
        "Form IT-225 line 17 total Part 2 subtractions (lines 15 + 16)",
        "ny.it225.l15 + ny.it225.l16",
        IT225_CITE,
        &["ny.it225.l15", "ny.it225.l16"],
        |c| c.get_money("ny.it225.l15") + c.get_money("ny.it225.l16"),
    )?;
    money(
        g,
        "ny.it225.l18",
        "Form IT-225 line 18 total subtractions (lines 13 + 17)",
        "ny.it225.l13 + ny.it225.l17",
        IT225_CITE,
        &["ny.it225.l13", "ny.it225.l17"],
        |c| c.get_money("ny.it225.l13") + c.get_money("ny.it225.l17"),
    )?;

    // =========================================================================================
    // Wire Form IT-225 totals into Form IT-201 Lines 23 and 31
    // =========================================================================================
    money(
        g,
        "ny.it201.l23",
        "Other additions (Form IT-225, line 9)",
        "ny.it225.l9 or direct ny.other_additions_it225",
        IT201_MOD,
        &["ny.it225.l9", "ny.other_additions_it225"],
        |c| {
            let l9 = c.get_money("ny.it225.l9");
            if l9 > Money::ZERO {
                l9
            } else {
                c.get_money("ny.other_additions_it225")
            }
        },
    )?;

    money(
        g,
        "ny.it201.l31",
        "Other subtractions (Form IT-225, line 18)",
        "ny.it225.l18 or direct ny.other_subtractions_it225",
        IT201_MOD,
        &["ny.it225.l18", "ny.other_subtractions_it225"],
        |c| {
            let l18 = c.get_money("ny.it225.l18");
            if l18 > Money::ZERO {
                l18
            } else {
                c.get_money("ny.other_subtractions_it225")
            }
        },
    )?;

    // =========================================================================================
    // Form IT-225 Validation & TY2026 OBBBA Decoupling Scope Checks
    // =========================================================================================
    let mut scope_deps: Vec<String> = vec![
        "ny.it225.l9".into(),
        "ny.it225.l18".into(),
        "ny.it225.l3.additional".into(),
        "ny.it225.l7.additional".into(),
        "ny.it225.l12.additional".into(),
        "ny.it225.l16.additional".into(),
        "ny.other_additions_it225".into(),
        "ny.other_subtractions_it225".into(),
        "us.f4562.**".into(),
    ];
    for ch in ROWS {
        for num in [1u8, 5, 10, 14] {
            scope_deps.push(format!("ny.it225.l{num}{ch}.code"));
            scope_deps.push(format!("ny.it225.l{num}{ch}.a"));
            scope_deps.push(format!("ny.it225.l{num}{ch}.b"));
        }
    }
    let scope_dep_refs: Vec<&str> = scope_deps.iter().map(String::as_str).collect();

    node(
        g,
        "ny.it225.scope",
        "Form IT-225 validation and TY2026 decoupling check",
        "Validates IT-225 codes, IT-201 dedicated-line exclusions, and § 168(n) / IT-398 decoupling",
        IT225_CITE,
        &scope_dep_refs,
        |c| {
            let params = ModificationsParams::load();
            let mut has_it225_entries = false;
            let mut has_a209_entry = false;

            let check_rows = |line_num: u8,
                              kind: &str,
                              validator: fn(&ModificationsParams, &str) -> bool|
             -> (bool, bool) {
                let mut seen_any = false;
                let mut seen_a209 = false;
                let mut codes_seen = HashSet::new();
                for ch in ROWS {
                    let code_id = format!("ny.it225.l{line_num}{ch}.code");
                    let amt_id = format!("ny.it225.l{line_num}{ch}.a");
                    let amt = c.get_money(&amt_id);
                    let code = c.get_str(&code_id);
                    if let Some(code_str) = code {
                        seen_any = true;
                        if (code_str == "A-209" || code_str == "EA-209") && amt > Money::ZERO {
                            seen_a209 = true;
                        }
                        if let Some(excl) = params.exclusion_for_code(code_str) {
                            c.emit_error(
                                format!(
                                    "Form IT-225 code {code_str} ({}) must be reported on Form IT-201 {}, not Form IT-225",
                                    excl.description, excl.dedicated_line
                                ),
                                vec![code_id.clone()],
                                Some(params.it201_exclusions.source.clone()),
                            );
                        } else if !validator(params, code_str) {
                            c.emit_error(
                                format!("Unrecognized Form IT-225 {kind} code '{code_str}'"),
                                vec![code_id.clone()],
                                Some(IT225_CITE.into()),
                            );
                        }
                        if !codes_seen.insert(code_str.to_string()) {
                            c.emit_error(
                                format!("Duplicate Form IT-225 {kind} code '{code_str}' in same schedule part"),
                                vec![code_id.clone()],
                                Some(IT225_CITE.into()),
                            );
                        }
                        if amt <= Money::ZERO {
                            c.emit_error(
                                format!("Form IT-225 {kind} code '{code_str}' requires a positive amount"),
                                vec![amt_id.clone()],
                                Some(IT225_CITE.into()),
                            );
                        }
                    } else if amt > Money::ZERO {
                        seen_any = true;
                        c.emit_error(
                            format!("Form IT-225 line {line_num}{ch} has amount without a modification code"),
                            vec![code_id, amt_id],
                            Some(IT225_CITE.into()),
                        );
                    }
                    if c.get_money(&format!("ny.it225.l{line_num}{ch}.b")) > Money::ZERO {
                        c.emit_error(
                            format!("Column B NYS allocated amount on Form IT-225 line {line_num}{ch} applies only to Form IT-203 nonresidents/part-year residents"),
                            vec![format!("ny.it225.l{line_num}{ch}.b")],
                            Some(IT225_CITE.into()),
                        );
                    }
                }
                (seen_any, seen_a209)
            };

            let (any1, a209_1) = check_rows(
                1,
                "Schedule A addition",
                ModificationsParams::is_valid_addition_individual,
            );
            let (any5, a209_5) = check_rows(
                5,
                "Schedule A entity addition",
                ModificationsParams::is_valid_addition_entity,
            );
            let (any10, _) = check_rows(
                10,
                "Schedule B subtraction",
                ModificationsParams::is_valid_subtraction_individual,
            );
            let (any14, _) = check_rows(
                14,
                "Schedule B entity subtraction",
                ModificationsParams::is_valid_subtraction_entity,
            );
            has_it225_entries |= any1
                || any5
                || any10
                || any14
                || c.get_money("ny.it225.l3.additional") > Money::ZERO
                || c.get_money("ny.it225.l7.additional") > Money::ZERO
                || c.get_money("ny.it225.l12.additional") > Money::ZERO
                || c.get_money("ny.it225.l16.additional") > Money::ZERO;
            has_a209_entry |= a209_1 || a209_5;

            // Direct totals without IT-225 itemized codes are unsupported unless IT-225 rows carry them
            if c.get_money("ny.it225.l9").is_zero()
                && c.get_money("ny.other_additions_it225") > Money::ZERO
            {
                c.emit_unsupported(
                    "Direct ny.other_additions_it225 requires Form IT-225 Schedule A modification codes (ny.it225.add.*)",
                    vec!["ny.other_additions_it225".into()],
                    Some(IT225_CITE.into()),
                );
            }
            if c.get_money("ny.it225.l18").is_zero()
                && c.get_money("ny.other_subtractions_it225") > Money::ZERO
            {
                c.emit_unsupported(
                    "Direct ny.other_subtractions_it225 requires Form IT-225 Schedule B modification codes (ny.it225.sub.*)",
                    vec!["ny.other_subtractions_it225".into()],
                    Some(IT225_CITE.into()),
                );
            }

            // OBBBA N-26-1 § 168(n) guard when federal Form 4562 carries § 168(n) depreciation without A-209/EA-209
            if has_sec168n_federal_depreciation(c) && !has_a209_entry {
                c.emit_unsupported(
                    "Federal Form 4562 carries IRC § 168(n) qualified production property depreciation; NY decouples under Notice N-26-1 and requires Form IT-398 / IT-225 addition code A-209 (or EA-209)",
                    vec!["ny.it225.add.0.code".into()],
                    Some("nys.n-26-1.2026".into()),
                );
            }

            if has_it225_entries {
                c.emit_info(
                    "Form IT-225 (2026) incorporates Notice N-26-1 decoupling codes (A-225, S-221, S-222) mapped onto the 2025 Form IT-225 layout pending final 2026 DTF forms.",
                    vec!["ny.it225.l9".into(), "ny.it225.l18".into()],
                    Some(IT225_CITE.into()),
                );
            }

            Value::Bool(true)
        },
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifications_params_include_ty2026_obbba_codes() {
        let p = ModificationsParams::load();
        assert!(p.is_valid_addition_individual("A-209"));
        assert!(p.is_valid_addition_individual("A-225"));
        assert!(p.is_valid_addition_entity("EA-225"));
        assert!(p.is_valid_subtraction_individual("S-213"));
        assert!(p.is_valid_subtraction_individual("S-221"));
        assert!(p.is_valid_subtraction_individual("S-222"));
        assert!(p.is_valid_subtraction_entity("ES-221"));
        assert!(p.is_valid_subtraction_entity("ES-222"));
        assert!(p.exclusion_for_code("A-113").is_some());
    }
}
