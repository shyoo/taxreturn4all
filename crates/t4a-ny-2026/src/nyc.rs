//! New York City resident income tax, household credit, school tax credits, and withholding (TY2026).
//!
//! Specification: `research/specs/2026/ny/it201-core.md`.

use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::Money;

use crate::rules::{money, node, status};
use crate::{FilingStatus, Params, bracket_tax};

const IT201_NYC: &str = "nys.it2105i.2026 pp.8, 10; nys.it201i.2025 pp.5, 13-14, 20-21";

pub(crate) fn is_nyc_full_year_resident(c: &EvalContext) -> bool {
    if c.get_bool("ny.nyc.full_year_resident")
        || c.get_str("ny.nyc_resident")
            .is_some_and(|s| s.eq_ignore_ascii_case("full_year"))
    {
        return true;
    }
    let tp_months = c.get_integer("ny.nyc.months_lived_taxpayer");
    if tp_months == 12 {
        if status(c) == FilingStatus::Mfj {
            let sp = c.get("ny.nyc.months_lived_spouse");
            sp.is_absent() || sp.as_integer() == Some(12)
        } else {
            true
        }
    } else {
        false
    }
}

pub(crate) fn is_nyc_locality(s: &str) -> bool {
    let clean = s.trim();
    clean.eq_ignore_ascii_case("NYC") || clean.eq_ignore_ascii_case("NEW YORK CITY")
}

/// Computes TY2026 NYC resident tax directly from the published 2026 NYC Tax Rate Schedules
/// (`nys.it2105i.2026`, p. 10), rounded to whole dollars.
pub fn nyc_tax(status: FilingStatus, taxable_income: Money) -> Money {
    if taxable_income <= Money::ZERO {
        return Money::ZERO;
    }
    let params = Params::load();
    bracket_tax(params.nyc_tax_brackets.get(status), taxable_income).round_dollars()
}

/// Computes NYC household credit (Tables 4–6; `NY Tax Law § 1310`, `IT-201-I (2025)` p. 14).
pub fn nyc_household_credit(
    status: FilingStatus,
    federal_agi: Money,
    item_h_dependents: usize,
    item_c_dependent: bool,
    mfs_spouse_federal_agi: Option<Money>,
    mfs_spouse_dependents: Option<usize>,
) -> Money {
    if item_c_dependent {
        return Money::ZERO;
    }
    let hc = &Params::load().nyc_household_credit;

    match status {
        FilingStatus::Single => {
            for row in &hc.table4 {
                if federal_agi <= row.limit {
                    return row.amount;
                }
            }
            Money::ZERO
        }
        FilingStatus::Mfj | FilingStatus::Hoh | FilingStatus::Qss => {
            let individuals = if status == FilingStatus::Mfj {
                item_h_dependents.saturating_add(2)
            } else {
                item_h_dependents.saturating_add(1)
            };
            for row in &hc.table5 {
                if federal_agi <= row.limit {
                    return row.amount_for_individuals(individuals);
                }
            }
            Money::ZERO
        }
        FilingStatus::Mfs => {
            let combined_agi = federal_agi + mfs_spouse_federal_agi.unwrap_or(Money::ZERO);
            let individuals = item_h_dependents
                .saturating_add(mfs_spouse_dependents.unwrap_or(0))
                .saturating_add(2);
            for row in &hc.table6 {
                if combined_agi <= row.limit {
                    return row.amount_for_individuals(individuals);
                }
            }
            Money::ZERO
        }
    }
}

/// NYC School Tax Credit — fixed amount (`ny.it201.l69`, `nys.it2105i.2026` p. 8).
pub fn nyc_school_tax_credit_fixed(
    status: FilingStatus,
    income: Money,
    item_c_dependent: bool,
    is_full_year: bool,
) -> Money {
    if !is_full_year || item_c_dependent {
        return Money::ZERO;
    }
    let p = &Params::load().nyc_school_tax_credit_fixed;
    if income > p.income_ceiling {
        Money::ZERO
    } else {
        match status {
            FilingStatus::Single => p.table1_single,
            FilingStatus::Mfj => p.table1_mfj,
            FilingStatus::Mfs => p.table1_mfs,
            FilingStatus::Hoh => p.table1_hoh,
            FilingStatus::Qss => p.table1_qss,
        }
    }
}

/// NYC School Tax Credit — rate reduction amount (`ny.it201.l69a`, `nys.it2105i.2026` p. 8).
pub fn nyc_school_tax_credit_rate_reduction(status: FilingStatus, taxable_income: Money) -> Money {
    if taxable_income <= Money::ZERO {
        return Money::ZERO;
    }
    let r = &Params::load().nyc_school_tax_credit_rate_reduction;
    let (threshold, base) = match status {
        FilingStatus::Single => (r.single_threshold, r.single_base),
        FilingStatus::Mfj => (r.mfj_threshold, r.mfj_base),
        FilingStatus::Mfs => (r.mfs_threshold, r.mfs_base),
        FilingStatus::Hoh => (r.hoh_threshold, r.hoh_base),
        FilingStatus::Qss => (r.qss_threshold, r.qss_base),
    };
    if taxable_income <= threshold {
        taxable_income.mul_rate(r.rate_initial).round_dollars()
    } else {
        let excess = taxable_income - threshold;
        (base + excess.mul_rate(r.rate_excess)).round_dollars()
    }
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "ny.it201.item_f_1",
        "Item F(1): Months taxpayer lived in NYC",
        "12 for full-year NYC resident, or ny.nyc.months_lived_taxpayer",
        IT201_NYC,
        &[
            "ny.nyc.months_lived_taxpayer",
            "ny.nyc.months_lived_spouse",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            if is_nyc_full_year_resident(c) {
                if !c.get("ny.nyc.months_lived_taxpayer").is_absent() {
                    Value::Integer(c.get_integer("ny.nyc.months_lived_taxpayer"))
                } else {
                    Value::Integer(12)
                }
            } else {
                let m = c.get_integer("ny.nyc.months_lived_taxpayer");
                if m > 0 {
                    Value::Integer(m)
                } else {
                    Value::Absent
                }
            }
        },
    )?;

    node(
        g,
        "ny.it201.item_f_2",
        "Item F(2): Months spouse lived in NYC",
        "12 for full-year NYC joint resident, or ny.nyc.months_lived_spouse",
        IT201_NYC,
        &[
            "ny.nyc.months_lived_spouse",
            "ny.nyc.months_lived_taxpayer",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            if is_nyc_full_year_resident(c) && status(c) == FilingStatus::Mfj {
                if !c.get("ny.nyc.months_lived_spouse").is_absent() {
                    Value::Integer(c.get_integer("ny.nyc.months_lived_spouse"))
                } else {
                    Value::Integer(12)
                }
            } else {
                let m = c.get_integer("ny.nyc.months_lived_spouse");
                if m > 0 {
                    Value::Integer(m)
                } else {
                    Value::Absent
                }
            }
        },
    )?;

    money(
        g,
        "ny.it201.l47",
        "New York City taxable income",
        "Line 38 when full-year NYC resident, else $0",
        IT201_NYC,
        &[
            "ny.it201.l38",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.nyc.months_lived_taxpayer",
            "ny.nyc.months_lived_spouse",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            if is_nyc_full_year_resident(c) {
                c.get_money("ny.it201.l38")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ny.it201.l47a",
        "New York City resident tax",
        "2026 NYC Tax Rate Schedule (Info diagnostic when 0 < l47 < $65,000)",
        IT201_NYC,
        &[
            "ny.it201.l47",
            "ny.filing_status",
            "us.filing_status",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.nyc.months_lived_taxpayer",
            "ny.nyc.months_lived_spouse",
        ],
        |c| {
            if is_nyc_full_year_resident(c) {
                let l47 = c.get_money("ny.it201.l47");
                let limit = Params::load().nyc_tax_table.taxable_income_limit;
                if l47 > Money::ZERO && l47 < limit {
                    c.emit_info(
                        "NYC taxable income < $65,000 computed from 2026 NYC Tax Rate Schedule; final printed $50-band NYC Tax Table in IT-201-I (2026) may differ by ~$1-$2.",
                        vec!["ny.it201.l47".into(), "ny.it201.l47a".into()],
                        Some(Params::load().nyc_tax_table.source.clone()),
                    );
                }
                nyc_tax(status(c), l47)
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ny.it201.l48",
        "New York City household credit",
        "Statutory Tables 4-6 when full-year NYC resident and not dependent (Info diagnostic when > $0)",
        IT201_NYC,
        &[
            "ny.it201.l19",
            "ny.it201.item_h.count",
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.mfs_spouse_federal_agi",
            "ny.mfs_spouse_dependents_count",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.nyc.months_lived_taxpayer",
            "ny.nyc.months_lived_spouse",
        ],
        |c| {
            if !is_nyc_full_year_resident(c)
                || c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
            {
                return Money::ZERO;
            }
            let fed_agi = c.get_money("ny.it201.l19");
            let deps = c.get_integer("ny.it201.item_h.count").max(0) as usize;
            let mfs_spouse_agi = c.get("ny.mfs_spouse_federal_agi").as_money();
            let mfs_spouse_deps = c
                .get("ny.mfs_spouse_dependents_count")
                .as_integer()
                .map(|n| n.max(0) as usize);
            let credit = nyc_household_credit(
                status(c),
                fed_agi,
                deps,
                false,
                mfs_spouse_agi,
                mfs_spouse_deps,
            );
            if credit > Money::ZERO {
                c.emit_info(
                    "NYC Household Credit uses unindexed statutory Tables 4-6 pending IT-201-I (2026) confirmation.",
                    vec!["ny.it201.l48".into()],
                    Some(Params::load().nyc_household_credit.source.clone()),
                );
            }
            credit
        },
    )?;

    money(
        g,
        "ny.it201.l49",
        "NYC tax minus credit",
        "max(0, Line 47a - Line 48)",
        IT201_NYC,
        &["ny.it201.l47a", "ny.it201.l48"],
        |c| (c.get_money("ny.it201.l47a") - c.get_money("ny.it201.l48")).non_negative(),
    )?;

    money(
        g,
        "ny.it201.l50",
        "Part-year NYC resident tax (Form IT-360.1)",
        "Form IT-360.1 Line 55 when part-year NYC resident, or explicit ny.nyc.part_year_tax_it360_1",
        IT201_NYC,
        &["ny.it360_1.l55", "ny.nyc.part_year_tax_it360_1"],
        |c| {
            let from_form = c.get_money("ny.it360_1.l55");
            if from_form > Money::ZERO {
                from_form
            } else {
                c.get_money("ny.nyc.part_year_tax_it360_1")
            }
        },
    )?;

    money(
        g,
        "ny.it201.l51",
        "Other New York City taxes (Form IT-201-ATT)",
        "Unsupported when supplied; absent = $0",
        IT201_NYC,
        &["ny.it201att.l34", "ny.nyc.other_taxes_it201att"],
        |c| {
            for k in ["ny.it201att.l34", "ny.nyc.other_taxes_it201att"] {
                if c.get_money(k) > Money::ZERO {
                    c.emit_unsupported(
                        "Other NYC taxes (Form IT-201-ATT) are unsupported in TY2026 core",
                        vec![k.into()],
                        Some(IT201_NYC.into()),
                    );
                }
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "ny.it201.l52",
        "Total NYC taxes before credits",
        "Line 49 + Line 50 + Line 51",
        IT201_NYC,
        &["ny.it201.l49", "ny.it201.l50", "ny.it201.l51"],
        |c| c.get_money("ny.it201.l49") + c.get_money("ny.it201.l50") + c.get_money("ny.it201.l51"),
    )?;

    money(
        g,
        "ny.it201.l53",
        "NYC nonrefundable credits (Form IT-201-ATT / IT-219)",
        "Unsupported when supplied; absent = $0",
        IT201_NYC,
        &[
            "ny.it201att.l10",
            "ny.nyc.nonrefundable_credits_it201att",
            "ny.nyc.ubt_credit_it219",
        ],
        |c| {
            for k in [
                "ny.it201att.l10",
                "ny.nyc.nonrefundable_credits_it201att",
                "ny.nyc.ubt_credit_it219",
            ] {
                if c.get_money(k) > Money::ZERO {
                    c.emit_unsupported(
                        "NYC nonrefundable credits (Form IT-201-ATT / IT-219) are unsupported in TY2026 core",
                        vec![k.into()],
                        Some(IT201_NYC.into()),
                    );
                }
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "ny.it201.l54",
        "NYC tax after nonrefundable credits",
        "max(0, Line 52 - Line 53)",
        IT201_NYC,
        &["ny.it201.l52", "ny.it201.l53"],
        |c| (c.get_money("ny.it201.l52") - c.get_money("ny.it201.l53")).non_negative(),
    )?;

    money(
        g,
        "ny.it201.l69",
        "NYC school tax credit (fixed)",
        "Full-year NYC resident, not dependent, (l19 - l9) <= $250,000: $63 or $125 (MFJ/QSS)",
        IT201_NYC,
        &[
            "ny.it201.l19",
            "ny.it201.l9",
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.nyc.months_lived_taxpayer",
            "ny.nyc.months_lived_spouse",
        ],
        |c| {
            let item_c = c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            let income = c.get_money("ny.it201.l19") - c.get_money("ny.it201.l9");
            nyc_school_tax_credit_fixed(status(c), income, item_c, is_nyc_full_year_resident(c))
        },
    )?;

    money(
        g,
        "ny.it201.l69a",
        "NYC school tax credit (rate reduction)",
        "Full-year NYC resident, not dependent, (l19 - l9) <= $500,000: 0.171% / 0.228% on Line 47",
        IT201_NYC,
        &[
            "ny.it201.l19",
            "ny.it201.l9",
            "ny.it201.l47",
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.nyc.months_lived_taxpayer",
            "ny.nyc.months_lived_spouse",
        ],
        |c| {
            if c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || !is_nyc_full_year_resident(c)
            {
                return Money::ZERO;
            }
            let income = c.get_money("ny.it201.l19") - c.get_money("ny.it201.l9");
            if income
                > Params::load()
                    .nyc_school_tax_credit_rate_reduction
                    .income_ceiling
            {
                return Money::ZERO;
            }
            nyc_school_tax_credit_rate_reduction(status(c), c.get_money("ny.it201.l47"))
        },
    )?;

    money(
        g,
        "ny.it201.l73",
        "Total NYC tax withheld",
        "Local withholding where locality is NYC/NEW YORK CITY across W-2, 1099-R, 1099-G, W-2G",
        IT201_NYC,
        &[
            "us.w2.*.box19",
            "us.w2.*.box20",
            "us.1099-r.*.box17",
            "us.1099-r.*.box18",
            "us.1099-g.*.box12",
            "us.1099-g.*.box13",
            "us.w2g.*.box17",
            "us.w2g.*.box18",
            "ny.nyc.tax_withheld",
        ],
        |c| {
            let doc_specs = [
                ("us.w2.*.box19", ".box19", ".box20"),
                ("us.1099-r.*.box17", ".box17", ".box18"),
                ("us.1099-g.*.box12", ".box12", ".box13"),
                ("us.w2g.*.box17", ".box17", ".box18"),
            ];
            let mut withheld = c.get_money("ny.nyc.tax_withheld");
            for (pattern, tax_box, locality_box) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    let locality_id = tax_id.replace(tax_box, locality_box);
                    if let Some(loc) = c.get_str(&locality_id)
                        && is_nyc_locality(loc)
                    {
                        withheld += v.as_money().unwrap_or(Money::ZERO);
                    }
                }
            }
            withheld
        },
    )?;

    node(
        g,
        "ny.nyc.scope",
        "New York City TY2026 scope check",
        "Emits Unsupported for out-of-scope NYC credits",
        IT201_NYC,
        &[
            "ny.nyc.resident_tax",
            "ny.nyc.eic",
            "ny.nyc.eic_it215",
            "ny.nyc.tax_elimination_credit_it270",
            "ny.nyc.tax_elimination_credit",
        ],
        |c| {
            for k in [
                "ny.nyc.resident_tax",
                "ny.nyc.eic",
                "ny.nyc.eic_it215",
                "ny.nyc.tax_elimination_credit_it270",
                "ny.nyc.tax_elimination_credit",
            ] {
                if c.get_money(k) > Money::ZERO {
                    c.emit_unsupported(
                        format!("{k} requires an out-of-scope NYC form (IT-215 / IT-270)"),
                        vec![k.into()],
                        Some(IT201_NYC.into()),
                    );
                }
            }
            Value::Bool(true)
        },
    )?;

    Ok(())
}
