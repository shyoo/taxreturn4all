//! New York State modifications (Form IT-225) rules for tax year 2025 (NY-4 increment).
//!
//! Specification: `research/specs/2025/ny/it196-it225.md`
//! Scenarios: `research/NY4-ITEMIZED-MODS-SCENARIOS-2025.md` (`NM4`)

use std::sync::OnceLock;

use serde::Deserialize;
use t4a_graph::{Graph, GraphError, Value};
use t4a_money::Money;

use crate::rules::{money, node};

pub const MODIFICATIONS_PARAMS_TOML: &str = include_str!("../modifications_params.toml");

const IT225_CITE: &str = "Form IT-225 (2025); IT-225-I (2025)";
const IT201_ADD: &str = "Form IT-201 line 23; IT-201-I (2025) p.8; IT-225-I (2025) p.2";
const IT201_SUB: &str = "Form IT-201 line 31; IT-201-I (2025) p.10; IT-225-I (2025) p.2";

const ROWS: [char; 7] = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub schedule_a: ScheduleAParams,
    pub schedule_b: ScheduleBParams,
    pub it201_exclusions: ExclusionsParams,
}

impl ModificationsParams {
    pub fn load() -> &'static ModificationsParams {
        static PARAMS: OnceLock<ModificationsParams> = OnceLock::new();
        PARAMS.get_or_init(|| {
            toml::from_str(MODIFICATIONS_PARAMS_TOML).expect("valid modifications_params.toml")
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleAParams {
    pub source: String,
    pub individual_codes: Vec<String>,
    pub entity_codes: Vec<String>,
}

impl ScheduleAParams {
    pub fn is_valid_individual_code(&self, code: &str) -> bool {
        let code_clean = code.trim();
        self.individual_codes
            .iter()
            .any(|c| c.eq_ignore_ascii_case(code_clean))
    }

    pub fn is_valid_entity_code(&self, code: &str) -> bool {
        let code_clean = code.trim();
        self.entity_codes
            .iter()
            .any(|c| c.eq_ignore_ascii_case(code_clean))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleBParams {
    pub source: String,
    pub individual_codes: Vec<String>,
    pub entity_codes: Vec<String>,
}

impl ScheduleBParams {
    pub fn is_valid_individual_code(&self, code: &str) -> bool {
        let code_clean = code.trim();
        self.individual_codes
            .iter()
            .any(|c| c.eq_ignore_ascii_case(code_clean))
    }

    pub fn is_valid_entity_code(&self, code: &str) -> bool {
        let code_clean = code.trim();
        self.entity_codes
            .iter()
            .any(|c| c.eq_ignore_ascii_case(code_clean))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExcludedCodeEntry {
    pub code: String,
    pub dedicated_line: String,
    pub description: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExclusionsParams {
    pub source: String,
    pub entries: Vec<ExcludedCodeEntry>,
}

impl ExclusionsParams {
    pub fn find_exclusion(&self, code: &str) -> Option<&ExcludedCodeEntry> {
        let code_clean = code.trim();
        self.entries
            .iter()
            .find(|e| e.code.eq_ignore_ascii_case(code_clean))
    }
}

fn normalize_code(raw: &str, default_prefix: &str) -> String {
    let clean = raw.trim();
    let upper = clean.to_ascii_uppercase();
    if upper.starts_with("A-")
        || upper.starts_with("EA-")
        || upper.starts_with("S-")
        || upper.starts_with("ES-")
    {
        upper
    } else if clean.chars().all(|ch| ch.is_ascii_digit()) {
        format!("{default_prefix}{clean}")
    } else {
        upper
    }
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // -----------------------------------------------------------------------------------------
    // Return filed: IT-201 checkbox
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.it225.l0.return_it201",
        "Form IT-225 Return filed: IT-201",
        "IT-201 box marked for Form IT-201 filers",
        IT225_CITE,
        &[],
        |_| Value::Bool(true),
    )?;

    // -----------------------------------------------------------------------------------------
    // Schedule A Part 1: Individual Additions (Lines 1a–1g, 2, 3, 4)
    // -----------------------------------------------------------------------------------------
    for (i, &ch) in ROWS.iter().enumerate() {
        let input_code = format!("ny.it225.add.{i}.code");
        let input_amount = format!("ny.it225.add.{i}.amount");
        let input_alloc = format!("ny.it225.add.{i}.allocated");

        let line_code = format!("ny.it225.l1{ch}.code");
        let line_a = format!("ny.it225.l1{ch}.a");
        let line_b = format!("ny.it225.l1{ch}.b");

        let code_src = input_code.clone();
        let direct_code = line_code.clone();
        let direct_code_cb = direct_code.clone();
        node(
            g,
            &line_code,
            &format!("Form IT-225 line 1{ch} addition code"),
            &input_code,
            IT225_CITE,
            &[&input_code, &direct_code],
            move |c| match c.get_str(&code_src).or_else(|| c.get_str(&direct_code_cb)) {
                Some(s) if !s.trim().is_empty() => Value::Text(normalize_code(s, "A-")),
                _ => Value::Absent,
            },
        )?;

        let amt_src = input_amount.clone();
        let direct_amt = format!("ny.it225.l1{ch}.amount");
        let direct_amt_cb = direct_amt.clone();
        money(
            g,
            &line_a,
            &format!("Form IT-225 line 1{ch} addition amount"),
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
            &format!("Form IT-225 line 1{ch} addition NYS allocated amount"),
            &input_alloc,
            IT225_CITE,
            &[&input_alloc],
            move |c| c.get_money(&alloc_src),
        )?;
    }

    money(
        g,
        "ny.it225.l2",
        "Form IT-225 line 2 total Part 1 lines 1a through 1g",
        "ny.it225.l1a.a + ny.it225.l1b.a + ny.it225.l1c.a + ny.it225.l1d.a + ny.it225.l1e.a + ny.it225.l1f.a + ny.it225.l1g.a",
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
        "Form IT-225 line 3 additional Part 1 forms total",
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

    // -----------------------------------------------------------------------------------------
    // Schedule A Part 2: Entity Additions (Lines 5a–5g, 6, 7, 8, 9)
    // -----------------------------------------------------------------------------------------
    for (i, &ch) in ROWS.iter().enumerate() {
        let input_code = format!("ny.it225.ea.{i}.code");
        let input_amount = format!("ny.it225.ea.{i}.amount");
        let input_alloc = format!("ny.it225.ea.{i}.allocated");

        let line_code = format!("ny.it225.l5{ch}.code");
        let line_a = format!("ny.it225.l5{ch}.a");
        let line_b = format!("ny.it225.l5{ch}.b");

        let code_src = input_code.clone();
        let direct_code = line_code.clone();
        let direct_code_cb = direct_code.clone();
        node(
            g,
            &line_code,
            &format!("Form IT-225 line 5{ch} entity addition code"),
            &input_code,
            IT225_CITE,
            &[&input_code, &direct_code],
            move |c| match c.get_str(&code_src).or_else(|| c.get_str(&direct_code_cb)) {
                Some(s) if !s.trim().is_empty() => Value::Text(normalize_code(s, "EA-")),
                _ => Value::Absent,
            },
        )?;

        let amt_src = input_amount.clone();
        let direct_amt = format!("ny.it225.l5{ch}.amount");
        let direct_amt_cb = direct_amt.clone();
        money(
            g,
            &line_a,
            &format!("Form IT-225 line 5{ch} entity addition amount"),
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
            &format!("Form IT-225 line 5{ch} entity addition NYS allocated amount"),
            &input_alloc,
            IT225_CITE,
            &[&input_alloc],
            move |c| c.get_money(&alloc_src),
        )?;
    }

    money(
        g,
        "ny.it225.l6",
        "Form IT-225 line 6 total Part 2 lines 5a through 5g",
        "ny.it225.l5a.a + ny.it225.l5b.a + ny.it225.l5c.a + ny.it225.l5d.a + ny.it225.l5e.a + ny.it225.l5f.a + ny.it225.l5g.a",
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
        "Form IT-225 line 7 additional Part 2 forms total",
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

    // -----------------------------------------------------------------------------------------
    // Schedule B Part 1: Individual Subtractions (Lines 10a–10g, 11, 12, 13)
    // -----------------------------------------------------------------------------------------
    for (i, &ch) in ROWS.iter().enumerate() {
        let input_code = format!("ny.it225.sub.{i}.code");
        let input_amount = format!("ny.it225.sub.{i}.amount");
        let input_alloc = format!("ny.it225.sub.{i}.allocated");

        let line_code = format!("ny.it225.l10{ch}.code");
        let line_a = format!("ny.it225.l10{ch}.a");
        let line_b = format!("ny.it225.l10{ch}.b");

        let code_src = input_code.clone();
        let direct_code = line_code.clone();
        let direct_code_cb = direct_code.clone();
        node(
            g,
            &line_code,
            &format!("Form IT-225 line 10{ch} subtraction code"),
            &input_code,
            IT225_CITE,
            &[&input_code, &direct_code],
            move |c| match c.get_str(&code_src).or_else(|| c.get_str(&direct_code_cb)) {
                Some(s) if !s.trim().is_empty() => Value::Text(normalize_code(s, "S-")),
                _ => Value::Absent,
            },
        )?;

        let amt_src = input_amount.clone();
        let direct_amt = format!("ny.it225.l10{ch}.amount");
        let direct_amt_cb = direct_amt.clone();
        money(
            g,
            &line_a,
            &format!("Form IT-225 line 10{ch} subtraction amount"),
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
            &format!("Form IT-225 line 10{ch} subtraction NYS allocated amount"),
            &input_alloc,
            IT225_CITE,
            &[&input_alloc],
            move |c| c.get_money(&alloc_src),
        )?;
    }

    money(
        g,
        "ny.it225.l11",
        "Form IT-225 line 11 total Part 1 lines 10a through 10g",
        "ny.it225.l10a.a + ny.it225.l10b.a + ny.it225.l10c.a + ny.it225.l10d.a + ny.it225.l10e.a + ny.it225.l10f.a + ny.it225.l10g.a",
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
        "Form IT-225 line 12 additional Part 1 forms total",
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

    // -----------------------------------------------------------------------------------------
    // Schedule B Part 2: Entity Subtractions (Lines 14a–14g, 15, 16, 17, 18)
    // -----------------------------------------------------------------------------------------
    for (i, &ch) in ROWS.iter().enumerate() {
        let input_code = format!("ny.it225.es.{i}.code");
        let input_amount = format!("ny.it225.es.{i}.amount");
        let input_alloc = format!("ny.it225.es.{i}.allocated");

        let line_code = format!("ny.it225.l14{ch}.code");
        let line_a = format!("ny.it225.l14{ch}.a");
        let line_b = format!("ny.it225.l14{ch}.b");

        let code_src = input_code.clone();
        let direct_code = line_code.clone();
        let direct_code_cb = direct_code.clone();
        node(
            g,
            &line_code,
            &format!("Form IT-225 line 14{ch} entity subtraction code"),
            &input_code,
            IT225_CITE,
            &[&input_code, &direct_code],
            move |c| match c.get_str(&code_src).or_else(|| c.get_str(&direct_code_cb)) {
                Some(s) if !s.trim().is_empty() => Value::Text(normalize_code(s, "ES-")),
                _ => Value::Absent,
            },
        )?;

        let amt_src = input_amount.clone();
        let direct_amt = format!("ny.it225.l14{ch}.amount");
        let direct_amt_cb = direct_amt.clone();
        money(
            g,
            &line_a,
            &format!("Form IT-225 line 14{ch} entity subtraction amount"),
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
            &format!("Form IT-225 line 14{ch} entity subtraction NYS allocated amount"),
            &input_alloc,
            IT225_CITE,
            &[&input_alloc],
            move |c| c.get_money(&alloc_src),
        )?;
    }

    money(
        g,
        "ny.it225.l15",
        "Form IT-225 line 15 total Part 2 lines 14a through 14g",
        "ny.it225.l14a.a + ny.it225.l14b.a + ny.it225.l14c.a + ny.it225.l14d.a + ny.it225.l14e.a + ny.it225.l14f.a + ny.it225.l14g.a",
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
        "Form IT-225 line 16 additional Part 2 forms total",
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

    // -----------------------------------------------------------------------------------------
    // Form IT-201 Overrides (Lines 23 & 31)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l23",
        "Other additions (Form IT-225)",
        "if ny.it225.l9 > 0 { ny.it225.l9 } else { ny.other_additions_it225 }",
        IT201_ADD,
        &["ny.it225.l9", "ny.other_additions_it225"],
        |c| {
            let it225 = c.get_money("ny.it225.l9");
            if it225 > Money::ZERO {
                it225
            } else {
                c.get_money("ny.other_additions_it225")
            }
        },
    )?;

    money(
        g,
        "ny.it201.l31",
        "Other subtractions (Form IT-225)",
        "if ny.it225.l18 > 0 { ny.it225.l18 } else { ny.other_subtractions_it225 }",
        IT201_SUB,
        &["ny.it225.l18", "ny.other_subtractions_it225"],
        |c| {
            let it225 = c.get_money("ny.it225.l18");
            if it225 > Money::ZERO {
                it225
            } else {
                c.get_money("ny.other_subtractions_it225")
            }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-225 Scope and Catalog Validation Node
    // -----------------------------------------------------------------------------------------
    let mut scope_deps = Vec::with_capacity(56);
    for prefix in ["ny.it225.add", "ny.it225.ea", "ny.it225.sub", "ny.it225.es"] {
        for i in 0..7 {
            scope_deps.push(format!("{prefix}.{i}.code"));
            scope_deps.push(format!("{prefix}.{i}.amount"));
        }
    }
    let scope_deps_refs: Vec<&str> = scope_deps.iter().map(|s| s.as_str()).collect();

    node(
        g,
        "ny.it225.scope",
        "Form IT-225 scope and code validation check",
        "Validates Form IT-225 modification codes and direct line exclusions",
        IT225_CITE,
        &scope_deps_refs,
        |c| {
            let params = ModificationsParams::load();
            let sections = [
                ("Schedule A Part 1", "ny.it225.add", true, false),
                ("Schedule A Part 2", "ny.it225.ea", true, true),
                ("Schedule B Part 1", "ny.it225.sub", false, false),
                ("Schedule B Part 2", "ny.it225.es", false, true),
            ];

            for (sec_name, prefix, is_add, is_entity) in sections {
                for i in 0..7 {
                    let code_id = format!("{prefix}.{i}.code");
                    let amount_id = format!("{prefix}.{i}.amount");
                    let amount = c.get_money(&amount_id);
                    let raw_code = c.get_str(&code_id);

                    let code_opt = raw_code.and_then(|s| {
                        let t = s.trim();
                        if t.is_empty() { None } else { Some(t) }
                    });

                    match (amount > Money::ZERO, code_opt) {
                        (true, None) => {
                            c.emit_error(
                                format!("{sec_name} row {i} has amount {amount} with no modification code"),
                                vec![code_id, amount_id],
                                Some("IT-225-I (2025) p.1".into()),
                            );
                        }
                        (_, Some(code)) => {
                            let default_prefix = match (is_add, is_entity) {
                                (true, false) => "A-",
                                (true, true) => "EA-",
                                (false, false) => "S-",
                                (false, true) => "ES-",
                            };
                            let norm = normalize_code(code, default_prefix);

                            // 1. Direct Form IT-201 exclusion check
                            if let Some(exclusion) = params.it201_exclusions.find_exclusion(&norm) {
                                c.emit_error(
                                    format!(
                                        "Modification code {} must not be entered on Form IT-225 by Form IT-201 filers; enter {} directly on Form IT-201, {} instead",
                                        exclusion.code, exclusion.description, exclusion.dedicated_line
                                    ),
                                    vec![code_id],
                                    Some("IT-225-I (2025) pp.1–2".into()),
                                );
                            } else {
                                // 2. Catalog check for this section
                                let is_valid = match (is_add, is_entity) {
                                    (true, false) => {
                                        params.schedule_a.is_valid_individual_code(&norm)
                                    }
                                    (true, true) => params.schedule_a.is_valid_entity_code(&norm),
                                    (false, false) => {
                                        params.schedule_b.is_valid_individual_code(&norm)
                                    }
                                    (false, true) => params.schedule_b.is_valid_entity_code(&norm),
                                };

                                if !is_valid {
                                    c.emit_error(
                                        format!("Unrecognized Form IT-225 modification code '{code}' in {sec_name}"),
                                        vec![code_id],
                                        Some("IT-225-I (2025) pp.4–7".into()),
                                    );
                                }
                            }
                        }
                        (false, None) => {}
                    }
                }
            }

            Value::Bool(true)
        },
    )?;

    Ok(())
}
