//! New York State TY2025 NY-7 rules:
//! - Form IT-2105.9: Underpayment of Estimated Tax by Individuals and Fiduciaries
//! - Form IT-209: Claim for Noncustodial Parent New York State Earned Income Credit
//! - Form IT-227: New York State Voluntary Contributions
//!
//! Specification: `research/specs/2025/ny/ny7-it2105_9-it209-it227.md`
//! Scenarios: `research/NY7-SCENARIOS-2025.md` (`NY7-1`–`NY7-4`)

use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

use crate::rules::{money, node, status};
use crate::{FilingStatus, Params, it209_eic_table_col_a, it209_eic_table_col_bc};

pub const IT2105_9_CITE: &str =
    "Form IT-2105.9 (2025) Part 1 lines 1-17, Part 2 lines 18-24; IT-2105.9-I (2025) pp.1-4";
pub const IT209_CITE: &str =
    "NYS Tax Law § 606(d-1); Form IT-209 (2025) lines 1-47; IT-209-I (2025) pp.1-10";
pub const IT227_CITE: &str = "Form IT-227 (2025) pp.1-2";

/// Returns true if the return is a nonresident or part-year resident return (Form IT-203).
pub(crate) fn is_it203_filer(c: &EvalContext) -> bool {
    c.get_bool("ny.it203.required")
        || matches!(
            c.get_str("ny.residency"),
            Some("nonresident" | "part_year" | "part_year_resident" | "part-year" | "non_resident")
        )
}

/// Returns true if the return is a full-year nonresident return.
pub(crate) fn is_full_year_nonresident(c: &EvalContext) -> bool {
    matches!(
        c.get_str("ny.residency"),
        Some("nonresident" | "non_resident")
    )
}

pub const IT2105_9_INPUT_DEPS: &[&str] = &[
    "ny.it2105_9.required",
    "ny.it2105_9.prior_year.tax",
    "ny.it2105_9.prior_year_tax",
    "ny.it2105_9.prior_year_refundable_credits",
    "ny.it2105_9.prior_year.ny_agi",
    "ny.it2105_9.prior_year_nyagi",
    "ny.it2105_9.prior_year.full_12_months",
    "ny.it2105_9.prior_year_full_12_months",
    "ny.it2105_9.prior_year.had_tax_liability",
    "ny.it2105_9.prior_year_zero_tax",
    "ny.it2105_9.short_method_eligible",
    "ny.it2105_9.days_paid_before_apr15",
    "ny.it2105_9.paid_on_or_after_apr15",
    "ny.it2105_9.uses_regular_method",
    "ny.it2105_9.part3",
    "ny.it2105_9.farmers_fishermen",
    "ny.it2105_9.waiver_requested",
    "ny.it2105_9.star_credit_received",
    "ny.it2105_9.star_credit",
];

pub const IT209_ACTIVE_DEPS: &[&str] = &[
    "ny.it209.claim_credit",
    "ny.it209.required",
    "ny.it209.noncustodial_children_count",
    "ny.it209.scu_order_in_effect",
    "ny.it209.support_payments_current",
    "ny.it209.support_due_amount",
    "ny.it209.support_paid_amount",
    "ny.it209.child.**",
    "ny.it209.prior_year_excess_support",
    "ny.it209.it209_att_attached",
    "ny.it209.taxpayer_age",
    "ny.it209.investment_income",
    "ny.it209.filed_form_2555",
    "ny.it209.has_valid_ssn",
];

/// Returns true if any Form IT-2105.9 input fact has been supplied by the caller.
pub fn has_it2105_9_inputs(c: &EvalContext) -> bool {
    IT2105_9_INPUT_DEPS.iter().any(|id| !c.get(id).is_absent())
        || crate::it2105_9_regular::has_regular_inputs(c)
}

/// Returns true if any Form IT-209 schedule input fact has been supplied by the caller.
pub fn has_it209_inputs(c: &EvalContext) -> bool {
    c.get_bool("ny.it209.claim_credit")
        || c.get_bool("ny.it209.required")
        || c.get_integer("ny.it209.noncustodial_children_count") > 0
        || c.get_bool("ny.it209.scu_order_in_effect")
        || c.get_bool("ny.it209.support_payments_current")
        || c.get_money("ny.it209.support_due_amount") > Money::ZERO
        || c.get_money("ny.it209.support_paid_amount") > Money::ZERO
        || !c.query("ny.it209.child.**").is_empty()
        || !c.get("ny.it209.prior_year_excess_support").is_absent()
        || c.get_bool("ny.it209.it209_att_attached")
        || !c.get("ny.it209.taxpayer_age").is_absent()
        || !c.get("ny.it209.investment_income").is_absent()
        || c.get_bool("ny.it209.filed_form_2555")
        || !c.get("ny.it209.has_valid_ssn").is_absent()
}

/// Returns true if any Form IT-227 schedule input fact has been supplied by the caller.
pub fn has_it227_inputs(c: &EvalContext) -> bool {
    c.get_money("ny.it227.p2.l1") > Money::ZERO
}

/// Returns true if the taxpayer meets all Part 1 & Part 2 eligibility requirements for Form IT-209.
pub fn is_it209_eligible(c: &EvalContext) -> bool {
    c.get_bool("ny.it209.eligible")
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_it227(g)?;
    register_it209(g)?;
    register_it2105_9(g)?;
    register_ny7_diagnostics(g)?;
    Ok(())
}

// =============================================================================================
// Form IT-227: New York State Voluntary Contributions
// =============================================================================================
const IT227_FUNDS: [(u8, &str); 36] = [
    (1, "Return a Gift to Wildlife"),
    (2, "Missing and Exploited Children Clearinghouse Fund"),
    (3, "Breast Cancer Research and Education Fund"),
    (4, "Alzheimer's Disease Fund"),
    (
        5,
        "United States Olympic Committee/Lake Placid Olympic Training Center Fund",
    ),
    (
        6,
        "Prostate and Testicular Cancer Research and Education Fund",
    ),
    (
        7,
        "World Trade Center Memorial Foundation Fund (9/11 Memorial)",
    ),
    (
        8,
        "Volunteer Firefighting and Volunteer Emergency Services Recruitment and Retention Fund",
    ),
    (9, "Teen Health Education Fund"),
    (
        10,
        "Veterans Remembrance and Cemetery Maintenance and Operation Fund",
    ),
    (11, "Homeless Veterans Assistance Fund"),
    (12, "Mental Illness Anti-Stigma Fund"),
    (13, "Women's Cancers Education and Prevention Fund"),
    (14, "Autism Awareness and Research Fund"),
    (15, "Veterans' Home Assistance Fund"),
    (16, "Love Your Library Fund"),
    (17, "Lupus Education and Prevention Fund"),
    (18, "Military Family Relief Fund"),
    (19, "CUNY Fund"),
    (20, "Life Pass It On Trust Fund"),
    (
        21,
        "ALS (Amyotrophic Lateral Sclerosis) Research and Education Fund",
    ),
    (22, "School-Based Health Centers Fund"),
    (23, "Gifts to Food Banks Fund"),
    (
        24,
        "New York State Senior Citizens' Home Delivered Meals Fund",
    ),
    (25, "Gift to the Arts Fund"),
    (26, "Leukemia, Lymphoma, and Myeloma Fund"),
    (27, "New York State Campaign Finance Fund"),
    (
        28,
        "William B. Hoyt Memorial Children and Family Trust Fund",
    ),
    (29, "Firearm Violence Research Fund"),
    (30, "Substance Use Disorder Education and Recovery Fund"),
    (
        31,
        "Retired and Rescued Thoroughbred Race Horse Aftercare Fund",
    ),
    (
        32,
        "Retired and Rescued Standardbred Race Horse Aftercare Fund",
    ),
    (33, "Gifts for the State Library System"),
    (
        34,
        "Gift for Lyme and Tick-Borne Diseases Education, Research, and Prevention",
    ),
    (35, "Diabetes Research and Education Fund"),
    (36, "Childhood Cancer Research Fund"),
];

fn register_it227(g: &mut Graph) -> Result<(), GraphError> {
    for (num, name) in IT227_FUNDS {
        let id = format!("ny.it227.l{num}");
        let input_id = format!("ny.it227.l{num}.input");
        let label = format!("Form IT-227 Line {num}: {name}");
        match num {
            5 => {
                money(
                    g,
                    &id,
                    &label,
                    "ny.it227.l5.input, ny.it227.l5, or (ny.it227.l5.taxpayer + ny.it227.l5.spouse)",
                    IT227_CITE,
                    &[
                        "ny.it227.l5.input",
                        "ny.it227.l5.taxpayer",
                        "ny.it227.l5.spouse",
                        "ny.it227.l5",
                    ],
                    |c| {
                        if !c.get("ny.it227.l5.input").is_absent() {
                            c.get_money("ny.it227.l5.input")
                        } else {
                            let split = c.get_money("ny.it227.l5.taxpayer")
                                + c.get_money("ny.it227.l5.spouse");
                            if split != Money::ZERO {
                                split
                            } else {
                                c.get_money("ny.it227.l5")
                            }
                        }
                    },
                )?;
            }
            27 => {
                money(
                    g,
                    &id,
                    &label,
                    "ny.it227.l27.input, ny.it227.l27, or (ny.it227.l27.taxpayer + ny.it227.l27.spouse)",
                    IT227_CITE,
                    &[
                        "ny.it227.l27.input",
                        "ny.it227.l27.taxpayer",
                        "ny.it227.l27.spouse",
                        "ny.it227.l27",
                    ],
                    |c| {
                        if !c.get("ny.it227.l27.input").is_absent() {
                            c.get_money("ny.it227.l27.input")
                        } else {
                            let split = c.get_money("ny.it227.l27.taxpayer")
                                + c.get_money("ny.it227.l27.spouse");
                            if split != Money::ZERO {
                                split
                            } else {
                                c.get_money("ny.it227.l27")
                            }
                        }
                    },
                )?;
            }
            _ => {
                let id_owned = id.clone();
                let input_owned = input_id.clone();
                money(
                    g,
                    &id,
                    &label,
                    &id,
                    IT227_CITE,
                    &[&input_id, &id],
                    move |c| {
                        if !c.get(&input_owned).is_absent() {
                            c.get_money(&input_owned)
                        } else {
                            c.get_money(&id_owned)
                        }
                    },
                )?;
            }
        }
    }

    let line_deps: Vec<String> = (1..=36).map(|n| format!("ny.it227.l{n}")).collect();
    let line_dep_refs: Vec<&str> = line_deps.iter().map(String::as_str).collect();

    money(
        g,
        "ny.it227.p2.l1",
        "Form IT-227 Part 2 Line 1: Total voluntary contributions",
        "Sum of Form IT-227 Part 1 lines 1 through 36",
        IT227_CITE,
        &line_dep_refs,
        |c| {
            (1..=36)
                .map(|n| c.get_money(&format!("ny.it227.l{n}")).non_negative())
                .sum()
        },
    )?;

    money(
        g,
        "ny.it227.part2.l1",
        "Form IT-227 Part 2 Line 1: Total voluntary contributions",
        "Alias for ny.it227.p2.l1",
        IT227_CITE,
        &["ny.it227.p2.l1"],
        |c| c.get_money("ny.it227.p2.l1"),
    )?;

    Ok(())
}

// =============================================================================================
// Form IT-209: Claim for Noncustodial Parent New York State Earned Income Credit
// =============================================================================================
fn register_it209(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "ny.it209.active",
        "Form IT-209 is active on this return",
        "True if any Form IT-209 input fact is present",
        IT209_CITE,
        IT209_ACTIVE_DEPS,
        |c| Value::Bool(has_it209_inputs(c)),
    )?;

    // Part 1: Eligibility (Lines 1 through 10)
    node(
        g,
        "ny.it209.l1",
        "Form IT-209 Line 1: Full-year New York State resident",
        "True if full-year NYS resident",
        IT209_CITE,
        &["ny.it209.active", "ny.residency", "ny.it203.required"],
        |c| Value::Bool(!is_it203_filer(c)),
    )?;

    node(
        g,
        "ny.it209.l2",
        "Form IT-209 Line 2: Age 18 or older as of December 31",
        "ny.it209.taxpayer_age >= 18",
        IT209_CITE,
        &[
            "ny.it209.active",
            "ny.it209.taxpayer_age",
            "us.taxpayer.age",
        ],
        |c| {
            if let Some(age) = c.get("ny.it209.taxpayer_age").as_integer() {
                return Value::Bool(age >= Params::load().it209.min_age);
            }
            if let Some(age) = c.get("us.taxpayer.age").as_integer() {
                return Value::Bool(age >= Params::load().it209.min_age);
            }
            Value::Bool(true)
        },
    )?;

    node(
        g,
        "ny.it209.l3",
        "Form IT-209 Line 3: Parent of a minor child who did not reside with you",
        "ny.it209.noncustodial_children_count >= 1",
        IT209_CITE,
        &[
            "ny.it209.active",
            "ny.it209.noncustodial_children_count",
            "ny.it209.child.**",
        ],
        |c| {
            let count = c.get_integer("ny.it209.noncustodial_children_count");
            let has_child_rows = !c.query("ny.it209.child.**").is_empty();
            Value::Bool(count >= 1 || has_child_rows)
        },
    )?;

    node(
        g,
        "ny.it209.l4",
        "Form IT-209 Line 4: Child support order payable through NYS SCU for at least half the year",
        "ny.it209.scu_order_in_effect",
        IT209_CITE,
        &["ny.it209.active", "ny.it209.scu_order_in_effect"],
        |c| Value::Bool(c.get_bool("ny.it209.scu_order_in_effect")),
    )?;

    node(
        g,
        "ny.it209.l5",
        "Form IT-209 Line 5: Paid child support at least equal to current child support due",
        "ny.it209.support_payments_current || (support_paid_amount >= support_due_amount)",
        IT209_CITE,
        &[
            "ny.it209.active",
            "ny.it209.support_payments_current",
            "ny.it209.support_due_amount",
            "ny.it209.support_paid_amount",
        ],
        |c| {
            if let Some(b) = c.get("ny.it209.support_payments_current").as_bool() {
                return Value::Bool(b);
            }
            let due = c.get_money("ny.it209.support_due_amount");
            let paid = c.get_money("ny.it209.support_paid_amount");
            Value::Bool(due > Money::ZERO && paid >= due)
        },
    )?;

    // Part 2: Claiming the credit (Lines 11 and 12)
    node(
        g,
        "ny.it209.l12",
        "Form IT-209 Line 12: Want Tax Department to calculate credit or required to file IT-209-ATT",
        "ny.it209.l12",
        IT209_CITE,
        &["ny.it209.active", "ny.it209.l12"],
        |c| Value::Bool(c.get_bool("ny.it209.l12")),
    )?;

    node(
        g,
        "ny.it209.l11",
        "Form IT-209 Line 11: Verified eligibility with NYS OTDA/DCSE",
        "ny.it209.active",
        IT209_CITE,
        &["ny.it209.active"],
        |c| Value::Bool(c.get_bool("ny.it209.active")),
    )?;

    // Part 3: Earned Income (Lines 13 through 17)
    money(
        g,
        "ny.it209.l13",
        "Form IT-209 Line 13: Wages, salaries, tips, etc. (Worksheet A line 5)",
        "max(0, ny.it201.l1 - clergy_church_income) + combat_pay_elected",
        IT209_CITE,
        &[
            "ny.it201.l1",
            "ny.it209.wsa_clergy_church_wages",
            "ny.it209.clergy_church_income",
            "ny.it209.wsa_combat_pay_election",
            "ny.it209.combat_pay_elected",
        ],
        |c| {
            let l1 = c.get_money("ny.it201.l1");
            let clergy = c.get_money("ny.it209.wsa_clergy_church_wages")
                + c.get_money("ny.it209.clergy_church_income");
            let combat = c.get_money("ny.it209.wsa_combat_pay_election")
                + c.get_money("ny.it209.combat_pay_elected");
            (l1 - clergy).non_negative() + combat
        },
    )?;

    money(
        g,
        "ny.it209.l14",
        "Form IT-209 Line 14: Earned income adjustment (Medicaid waiver exclusion)",
        "ny.it209.medicaid_waiver_exclusion",
        IT209_CITE,
        &["ny.it209.l14", "ny.it209.medicaid_waiver_exclusion"],
        |c| {
            let direct = c.get_money("ny.it209.l14");
            if direct != Money::ZERO {
                direct.non_negative()
            } else {
                c.get_money("ny.it209.medicaid_waiver_exclusion")
                    .non_negative()
            }
        },
    )?;

    money(
        g,
        "ny.it209.l15",
        "Form IT-209 Line 15: Business income or loss (Worksheet B line 4)",
        "ny.it209.wsb_net_business_income or ny.it209.business_income",
        IT209_CITE,
        &[
            "ny.it209.l15",
            "ny.it209.wsb_net_business_income",
            "ny.it209.business_income",
            "ny.it209.l15.is_loss",
            "ny.it209.business_is_loss",
        ],
        |c| {
            let raw = if c.get_money("ny.it209.wsb_net_business_income") != Money::ZERO {
                c.get_money("ny.it209.wsb_net_business_income")
            } else if c.get_money("ny.it209.business_income") != Money::ZERO {
                c.get_money("ny.it209.business_income")
            } else {
                c.get_money("ny.it209.l15")
            };
            let is_loss =
                c.get_bool("ny.it209.l15.is_loss") || c.get_bool("ny.it209.business_is_loss");
            if is_loss && raw > Money::ZERO {
                -raw
            } else {
                raw
            }
        },
    )?;

    node(
        g,
        "ny.it209.l15.profit",
        "Form IT-209 Line 15: Business profit checkbox",
        "ny.it209.l15 > 0",
        IT209_CITE,
        &["ny.it209.l15"],
        |c| Value::Bool(c.get_money("ny.it209.l15") > Money::ZERO),
    )?;

    node(
        g,
        "ny.it209.l15.loss",
        "Form IT-209 Line 15: Business loss checkbox",
        "ny.it209.l15 < 0",
        IT209_CITE,
        &["ny.it209.l15"],
        |c| Value::Bool(c.get_money("ny.it209.l15") < Money::ZERO),
    )?;

    money(
        g,
        "ny.it209.l16",
        "Form IT-209 Line 16: Total earned income",
        "max(0, (ny.it209.l13 - ny.it209.l14) + ny.it209.l15)",
        IT209_CITE,
        &["ny.it209.l13", "ny.it209.l14", "ny.it209.l15"],
        |c| {
            let l13 = c.get_money("ny.it209.l13");
            let l14 = c.get_money("ny.it209.l14");
            let l15 = c.get_money("ny.it209.l15");
            ((l13 - l14) + l15).non_negative()
        },
    )?;

    money(
        g,
        "ny.it209.l17",
        "Form IT-209 Line 17: Federal AGI from Form IT-201 line 19",
        "ny.it201.l19",
        IT209_CITE,
        &["ny.it201.l19"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    // Remaining Part 1 lines (Lines 6 through 10)
    node(
        g,
        "ny.it209.l6",
        "Form IT-209 Line 6: Federal AGI less than $50,434",
        "ny.it209.l17 < $50,434",
        IT209_CITE,
        &["ny.it209.active", "ny.it209.l17"],
        |c| Value::Bool(c.get_money("ny.it209.l17") < Params::load().it209.fagi_limit),
    )?;

    node(
        g,
        "ny.it209.l7",
        "Form IT-209 Line 7: Valid Social Security number for federal EIC purposes",
        "ny.it209.has_valid_ssn",
        IT209_CITE,
        &["ny.it209.active", "ny.it209.has_valid_ssn"],
        |c| Value::Bool(c.get("ny.it209.has_valid_ssn").as_bool().unwrap_or(true)),
    )?;

    node(
        g,
        "ny.it209.l8",
        "Form IT-209 Line 8: MFS meeting requirements to be considered unmarried for EIC",
        "filing_status == MFS && ny.it209.mfs_special_rule",
        IT209_CITE,
        &[
            "ny.it209.active",
            "ny.filing_status",
            "us.filing_status",
            "ny.it209.mfs_special_rule",
        ],
        |c| Value::Bool(status(c) == FilingStatus::Mfs && c.get_bool("ny.it209.mfs_special_rule")),
    )?;

    node(
        g,
        "ny.it209.l9",
        "Form IT-209 Line 9: Filing federal Form 2555 (foreign earned income)",
        "ny.it209.filed_form_2555",
        IT209_CITE,
        &["ny.it209.active", "ny.it209.filed_form_2555"],
        |c| Value::Bool(c.get_bool("ny.it209.filed_form_2555")),
    )?;

    node(
        g,
        "ny.it209.l10",
        "Form IT-209 Line 10: Investment income greater than $11,950",
        "ny.it209.investment_income > $11,950",
        IT209_CITE,
        &[
            "ny.it209.active",
            "ny.it209.investment_income",
            "us.eic.investment_income",
        ],
        |c| {
            let inv = if !c.get("ny.it209.investment_income").is_absent() {
                c.get_money("ny.it209.investment_income")
            } else {
                c.get_money("us.eic.investment_income")
            };
            Value::Bool(inv > Params::load().it209.investment_income_limit)
        },
    )?;

    node(
        g,
        "ny.it209.eligible",
        "Form IT-209 Part 1 & Part 2 eligibility satisfied",
        "All Part 1 & Part 2 eligibility requirements satisfied",
        IT209_CITE,
        &[
            "ny.it209.active",
            "ny.filing_status",
            "us.filing_status",
            "ny.it209.l1",
            "ny.it209.l2",
            "ny.it209.l3",
            "ny.it209.l4",
            "ny.it209.l5",
            "ny.it209.l6",
            "ny.it209.l7",
            "ny.it209.l8",
            "ny.it209.l9",
            "ny.it209.l10",
            "ny.it209.l12",
        ],
        |c| {
            if !c.get_bool("ny.it209.active") {
                return Value::Bool(false);
            }
            let st = status(c);
            let mfs_ok = st != FilingStatus::Mfs || c.get_bool("ny.it209.l8");
            let ok = c.get_bool("ny.it209.l1")
                && c.get_bool("ny.it209.l2")
                && c.get_bool("ny.it209.l3")
                && c.get_bool("ny.it209.l4")
                && c.get_bool("ny.it209.l5")
                && c.get_bool("ny.it209.l6")
                && c.get_bool("ny.it209.l7")
                && mfs_ok
                && !c.get_bool("ny.it209.l9")
                && !c.get_bool("ny.it209.l10")
                && !c.get_bool("ny.it209.l12");
            Value::Bool(ok)
        },
    )?;

    // Part 4: Credit Calculation
    // Branch 1: 20% of 1-child EIC (Lines 18 through 24)
    money(
        g,
        "ny.it209.l18",
        "Form IT-209 Line 18: 2025 EIC table Column a amount for Line 16 earned income",
        "it209_eic_table_col_a(ny.it209.l16)",
        IT209_CITE,
        &["ny.it209.l16"],
        |c| it209_eic_table_col_a(c.get_money("ny.it209.l16")),
    )?;

    node(
        g,
        "ny.it209.l19",
        "Form IT-209 Line 19: Are amounts on lines 16 and 17 the same?",
        "ny.it209.l16 == ny.it209.l17",
        IT209_CITE,
        &["ny.it209.l16", "ny.it209.l17"],
        |c| Value::Bool(c.get_money("ny.it209.l16") == c.get_money("ny.it209.l17")),
    )?;

    node(
        g,
        "ny.it209.l20",
        "Form IT-209 Line 20: Is line 17 less than $23,350?",
        "!ny.it209.l19 && ny.it209.l17 < $23,350",
        IT209_CITE,
        &["ny.it209.l19", "ny.it209.l17"],
        |c| {
            let l19 = c.get_bool("ny.it209.l19");
            let l17 = c.get_money("ny.it209.l17");
            Value::Bool(!l19 && l17 < Params::load().it209.one_child_fagi_phaseout_threshold)
        },
    )?;

    money(
        g,
        "ny.it209.l21",
        "Form IT-209 Line 21: 2025 EIC table Column a amount for Line 17 federal AGI",
        "If l19 or l20 is true, $0 (skipped); else it209_eic_table_col_a(ny.it209.l17)",
        IT209_CITE,
        &["ny.it209.l19", "ny.it209.l20", "ny.it209.l17"],
        |c| {
            if c.get_bool("ny.it209.l19") || c.get_bool("ny.it209.l20") {
                Money::ZERO
            } else {
                it209_eic_table_col_a(c.get_money("ny.it209.l17"))
            }
        },
    )?;

    money(
        g,
        "ny.it209.l22",
        "Form IT-209 Line 22: Smaller of line 18 or line 21",
        "If l19 or l20 is true, l18; else min(l18, l21)",
        IT209_CITE,
        &[
            "ny.it209.l18",
            "ny.it209.l19",
            "ny.it209.l20",
            "ny.it209.l21",
        ],
        |c| {
            let l18 = c.get_money("ny.it209.l18");
            if c.get_bool("ny.it209.l19") || c.get_bool("ny.it209.l20") {
                l18
            } else {
                l18.min(c.get_money("ny.it209.l21"))
            }
        },
    )?;

    node(
        g,
        "ny.it209.l23",
        "Form IT-209 Line 23: Noncustodial EIC rate 20% (.20)",
        "0.20",
        IT209_CITE,
        &[],
        |_| Value::Rate(Params::load().it209.one_child_credit_rate),
    )?;

    money(
        g,
        "ny.it209.l24",
        "Form IT-209 Line 24: Noncustodial EIC (20% of 1-child federal EIC)",
        "round_dollars(ny.it209.l22 * 0.20)",
        IT209_CITE,
        &["ny.it209.eligible", "ny.it209.l16", "ny.it209.l22"],
        |c| {
            if !is_it209_eligible(c) || c.get_money("ny.it209.l16") <= Money::ZERO {
                return Money::ZERO;
            }
            c.get_money("ny.it209.l22")
                .mul_rate(Params::load().it209.one_child_credit_rate)
                .round_dollars()
        },
    )?;

    // Branch 2: 2.5 times childless EIC (Lines 25 through 31)
    money(
        g,
        "ny.it209.l25",
        "Form IT-209 Line 25: 2025 EIC table Column b/c amount for Line 16 earned income",
        "it209_eic_table_col_bc(ny.it209.l16, status)",
        IT209_CITE,
        &["ny.it209.l16", "ny.filing_status", "us.filing_status"],
        |c| it209_eic_table_col_bc(c.get_money("ny.it209.l16"), status(c)),
    )?;

    node(
        g,
        "ny.it209.l26",
        "Form IT-209 Line 26: Are amounts on lines 16 and 17 the same?",
        "ny.it209.l16 == ny.it209.l17",
        IT209_CITE,
        &["ny.it209.l16", "ny.it209.l17"],
        |c| Value::Bool(c.get_money("ny.it209.l16") == c.get_money("ny.it209.l17")),
    )?;

    node(
        g,
        "ny.it209.l27",
        "Form IT-209 Line 27: Is line 17 less than $10,650 ($17,750 if MFJ)?",
        "!ny.it209.l26 && ny.it209.l17 < threshold",
        IT209_CITE,
        &[
            "ny.it209.l26",
            "ny.it209.l17",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            let l26 = c.get_bool("ny.it209.l26");
            let l17 = c.get_money("ny.it209.l17");
            let p = &Params::load().it209;
            let thresh = if status(c) == FilingStatus::Mfj {
                p.childless_fagi_phaseout_threshold_mfj
            } else {
                p.childless_fagi_phaseout_threshold_other
            };
            Value::Bool(!l26 && l17 < thresh)
        },
    )?;

    money(
        g,
        "ny.it209.l28",
        "Form IT-209 Line 28: 2025 EIC table Column b/c amount for Line 17 federal AGI",
        "If l26 or l27 is true, $0 (skipped); else it209_eic_table_col_bc(ny.it209.l17, status)",
        IT209_CITE,
        &[
            "ny.it209.l26",
            "ny.it209.l27",
            "ny.it209.l17",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            if c.get_bool("ny.it209.l26") || c.get_bool("ny.it209.l27") {
                Money::ZERO
            } else {
                it209_eic_table_col_bc(c.get_money("ny.it209.l17"), status(c))
            }
        },
    )?;

    money(
        g,
        "ny.it209.l29",
        "Form IT-209 Line 29: Smaller of line 25 or line 28",
        "If l26 or l27 is true, l25; else min(l25, l28)",
        IT209_CITE,
        &[
            "ny.it209.l25",
            "ny.it209.l26",
            "ny.it209.l27",
            "ny.it209.l28",
        ],
        |c| {
            let l25 = c.get_money("ny.it209.l25");
            if c.get_bool("ny.it209.l26") || c.get_bool("ny.it209.l27") {
                l25
            } else {
                l25.min(c.get_money("ny.it209.l28"))
            }
        },
    )?;

    node(
        g,
        "ny.it209.l30",
        "Form IT-209 Line 30: Noncustodial EIC factor (2.50)",
        "2.50",
        IT209_CITE,
        &[],
        |_| Value::Rate(Params::load().it209.childless_credit_multiplier),
    )?;

    money(
        g,
        "ny.it209.l31",
        "Form IT-209 Line 31: Noncustodial EIC calculation (2.5 times childless federal EIC)",
        "round_dollars(ny.it209.l29 * 2.50)",
        IT209_CITE,
        &["ny.it209.eligible", "ny.it209.l16", "ny.it209.l29"],
        |c| {
            if !is_it209_eligible(c) || c.get_money("ny.it209.l16") <= Money::ZERO {
                return Money::ZERO;
            }
            c.get_money("ny.it209.l29")
                .mul_rate(Params::load().it209.childless_credit_multiplier)
                .round_dollars()
        },
    )?;

    money(
        g,
        "ny.it209.l32",
        "Form IT-209 Line 32: Noncustodial EIC (greater of line 24 or line 31)",
        "max(ny.it209.l24, ny.it209.l31)",
        IT209_CITE,
        &["ny.it209.l24", "ny.it209.l31"],
        |c| c.get_money("ny.it209.l24").max(c.get_money("ny.it209.l31")),
    )?;

    // Schedule B: New York State Earned Income Credit (Lines 33 through 43)
    node(
        g,
        "ny.it209.l33",
        "Form IT-209 Line 33: Did you claim the federal EIC?",
        "ny.it209.claimed_federal_eic || ny.it209.federal_eic_amount > 0 || us.f1040.l27a > 0",
        IT209_CITE,
        &[
            "ny.it209.active",
            "ny.it209.claimed_federal_eic",
            "ny.it209.federal_eic_amount",
            "us.f1040.l27",
            "us.f1040.l27a",
        ],
        |c| {
            Value::Bool(
                c.get_bool("ny.it209.claimed_federal_eic")
                    || c.get_money("ny.it209.federal_eic_amount") > Money::ZERO
                    || c.get_money("us.f1040.l27a") > Money::ZERO
                    || c.get_money("us.f1040.l27") > Money::ZERO,
            )
        },
    )?;

    node(
        g,
        "ny.it209.l34",
        "Form IT-209 Line 34: Did you claim qualifying children on your federal Schedule EIC?",
        "ny.it209.claimed_federal_eic_with_children",
        IT209_CITE,
        &[
            "ny.it209.active",
            "ny.it209.claimed_federal_eic_with_children",
        ],
        |c| Value::Bool(c.get_bool("ny.it209.claimed_federal_eic_with_children")),
    )?;

    money(
        g,
        "ny.it209.l35",
        "Form IT-209 Line 35: Amount of federal EIC claimed (Form 1040 line 27a)",
        "ny.it209.federal_eic_amount or us.f1040.l27a",
        IT209_CITE,
        &[
            "ny.it209.l33",
            "ny.it209.federal_eic_amount",
            "us.f1040.l27",
            "us.f1040.l27a",
        ],
        |c| {
            if !c.get_bool("ny.it209.l33") {
                return Money::ZERO;
            }
            let fed_amt = c.get_money("ny.it209.federal_eic_amount");
            if fed_amt != Money::ZERO {
                return fed_amt;
            }
            let l27a = c.get_money("us.f1040.l27a");
            if l27a != Money::ZERO {
                l27a
            } else {
                c.get_money("us.f1040.l27")
            }
        },
    )?;

    node(
        g,
        "ny.it209.l36",
        "Form IT-209 Line 36: NYS EIC rate 30% (.30)",
        "0.30",
        IT209_CITE,
        &[],
        |_| Value::Rate(Params::load().it209.nys_eic_rate),
    )?;

    money(
        g,
        "ny.it209.l37",
        "Form IT-209 Line 37: Tentative NYS EIC",
        "round_dollars(ny.it209.l35 * 0.30)",
        IT209_CITE,
        &["ny.it209.l33", "ny.it209.l35"],
        |c| {
            if !c.get_bool("ny.it209.l33") {
                return Money::ZERO;
            }
            c.get_money("ny.it209.l35")
                .mul_rate(Params::load().it209.nys_eic_rate)
                .round_dollars()
        },
    )?;

    money(
        g,
        "ny.it209.l38a",
        "Form IT-209 Line 38a: Amount from Form IT-201 line 39",
        "ny.it201.l39",
        IT209_CITE,
        &["ny.it209.l33", "ny.it201.l39"],
        |c| {
            if !c.get_bool("ny.it209.l33") {
                Money::ZERO
            } else {
                c.get_money("ny.it201.l39")
            }
        },
    )?;

    money(
        g,
        "ny.it209.l38b",
        "Form IT-209 Line 38b: Resident credit (Form IT-112-R line 30 or Form IT-112-C line 46)",
        "ny.it209.resident_credit or ny.it201.l41 or ny.it112r.l30",
        IT209_CITE,
        &[
            "ny.it209.l33",
            "ny.it209.resident_credit",
            "ny.it201.l41",
            "ny.it112r.l30",
        ],
        |c| {
            if !c.get_bool("ny.it209.l33") {
                return Money::ZERO;
            }
            let rc = c.get_money("ny.it209.resident_credit");
            if rc != Money::ZERO {
                rc
            } else if c.get_money("ny.it201.l41") != Money::ZERO {
                c.get_money("ny.it201.l41")
            } else {
                c.get_money("ny.it112r.l30")
            }
        },
    )?;

    money(
        g,
        "ny.it209.l38c",
        "Form IT-209 Line 38c: Available accumulation distribution credit",
        "ny.it209.accumulation_distribution_credit or ny.it201att.l1",
        IT209_CITE,
        &[
            "ny.it209.l33",
            "ny.it209.accumulation_distribution_credit",
            "ny.it201att.l1",
        ],
        |c| {
            if !c.get_bool("ny.it209.l33") {
                return Money::ZERO;
            }
            if c.get_money("ny.it209.accumulation_distribution_credit") != Money::ZERO {
                c.get_money("ny.it209.accumulation_distribution_credit")
            } else {
                c.get_money("ny.it201att.l1")
            }
        },
    )?;

    money(
        g,
        "ny.it209.l38d",
        "Form IT-209 Line 38d: Add lines 38b and 38c",
        "ny.it209.l38b + ny.it209.l38c",
        IT209_CITE,
        &["ny.it209.l38b", "ny.it209.l38c"],
        |c| c.get_money("ny.it209.l38b") + c.get_money("ny.it209.l38c"),
    )?;

    money(
        g,
        "ny.it209.l38e",
        "Form IT-209 Line 38e: Subtract line 38d from line 38a",
        "max(0, ny.it209.l38a - ny.it209.l38d)",
        IT209_CITE,
        &["ny.it209.l38a", "ny.it209.l38d"],
        |c| (c.get_money("ny.it209.l38a") - c.get_money("ny.it209.l38d")).non_negative(),
    )?;

    money(
        g,
        "ny.it209.l38",
        "Form IT-209 Line 38: Amount from line 38e",
        "ny.it209.l38e",
        IT209_CITE,
        &["ny.it209.l38e"],
        |c| c.get_money("ny.it209.l38e"),
    )?;

    money(
        g,
        "ny.it209.l39",
        "Form IT-209 Line 39: Amount from line 38",
        "ny.it209.l38",
        IT209_CITE,
        &["ny.it209.l38"],
        |c| c.get_money("ny.it209.l38"),
    )?;

    money(
        g,
        "ny.it209.l40",
        "Form IT-209 Line 40: New York State household credit from Form IT-201 line 40",
        "ny.it201.l40",
        IT209_CITE,
        &["ny.it209.l33", "ny.it201.l40"],
        |c| {
            if !c.get_bool("ny.it209.l33") {
                Money::ZERO
            } else {
                c.get_money("ny.it201.l40")
            }
        },
    )?;

    money(
        g,
        "ny.it209.l41",
        "Form IT-209 Line 41: Smaller of line 39 or line 40",
        "min(ny.it209.l39, ny.it209.l40)",
        IT209_CITE,
        &["ny.it209.l39", "ny.it209.l40"],
        |c| c.get_money("ny.it209.l39").min(c.get_money("ny.it209.l40")),
    )?;

    money(
        g,
        "ny.it209.l42",
        "Form IT-209 Line 42: Allowable NYS EIC (subtract line 41 from line 37)",
        "If l33 is true, max(0, ny.it209.l37 - ny.it209.l41); else $0",
        IT209_CITE,
        &["ny.it209.l33", "ny.it209.l37", "ny.it209.l41"],
        |c| {
            if !c.get_bool("ny.it209.l33") {
                return Money::ZERO;
            }
            (c.get_money("ny.it209.l37") - c.get_money("ny.it209.l41")).non_negative()
        },
    )?;

    money(
        g,
        "ny.it209.l43",
        "Form IT-209 Line 43: Noncustodial EIC from line 32",
        "ny.it209.l32",
        IT209_CITE,
        &["ny.it209.l32"],
        |c| c.get_money("ny.it209.l32"),
    )?;

    node(
        g,
        "ny.it209.selected_credit",
        "Form IT-209 selected credit (nys_eic vs noncustodial_eic)",
        "If l33 && l42 > l43 then nys_eic; else if l43 > 0 then noncustodial_eic; else none",
        IT209_CITE,
        &[
            "ny.it209.eligible",
            "ny.it209.l33",
            "ny.it209.l42",
            "ny.it209.l43",
        ],
        |c| {
            if !is_it209_eligible(c) {
                return Value::Text("none".into());
            }
            let l33 = c.get_bool("ny.it209.l33");
            let l42 = c.get_money("ny.it209.l42");
            let l43 = c.get_money("ny.it209.l43");
            if l33 && l42 > l43 {
                Value::Text("nys_eic".into())
            } else if l43 > Money::ZERO {
                Value::Text("noncustodial_eic".into())
            } else {
                Value::Text("none".into())
            }
        },
    )?;

    // Schedule C: New York City Earned Income Credit (Lines 44 through 47)
    node(
        g,
        "ny.it209.l44",
        "Form IT-209 Line 44: Were you a full-year or part-year resident of New York City?",
        "ny.it209.l33 && (nyc full-year or part-year resident)",
        IT209_CITE,
        &[
            "ny.it209.active",
            "ny.it209.l33",
            "ny.nyc.full_year_resident",
            "ny.nyc_residency",
            "ny.nyc_resident",
            "ny.it360_1.l0.box_a",
            "ny.it360_1.l0.box_c",
        ],
        |c| {
            if !c.get_bool("ny.it209.l33") {
                return Value::Bool(false);
            }
            let is_nyc = c.get_bool("ny.nyc.full_year_resident")
                || matches!(
                    c.get_str("ny.nyc_residency")
                        .or_else(|| c.get_str("ny.nyc_resident")),
                    Some("resident" | "full_year" | "part_year" | "part_year_resident")
                )
                || c.get_bool("ny.it360_1.l0.box_a")
                || c.get_bool("ny.it360_1.l0.box_c");
            Value::Bool(is_nyc)
        },
    )?;

    money(
        g,
        "ny.it209.l46",
        "Form IT-209 Line 46: Part-year NYC AGI from Form IT-360.1 line 20 column A",
        "Form IT-360.1 line 20 column A",
        IT209_CITE,
        &["ny.it360_1.l20.a", "ny.nyc_residency", "ny.nyc_resident"],
        |c| {
            if matches!(
                c.get_str("ny.nyc_residency")
                    .or_else(|| c.get_str("ny.nyc_resident")),
                Some("part_year" | "part_year_resident")
            ) {
                c.get_money("ny.it360_1.l20.a")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ny.it209.l47",
        "Form IT-209 Line 47: Part-year NYC AGI from Form IT-360.1 line 20 column B",
        "Form IT-360.1 line 20 column B",
        IT209_CITE,
        &["ny.it360_1.l20.b", "ny.nyc_residency", "ny.nyc_resident"],
        |c| {
            if matches!(
                c.get_str("ny.nyc_residency")
                    .or_else(|| c.get_str("ny.nyc_resident")),
                Some("part_year" | "part_year_resident")
            ) {
                c.get_money("ny.it360_1.l20.b")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ny.it209.l45",
        "Form IT-209 Line 45: New York City EIC (Worksheet C)",
        "Worksheet C allowable NYC EIC",
        IT209_CITE,
        &[
            "ny.it209.l44",
            "ny.it209.l35",
            "ny.it215.nyc_rate_ws.l6",
            "ny.it209.l46",
            "ny.it209.l47",
        ],
        |c| {
            if !c.get_bool("ny.it209.l44") {
                return Money::ZERO;
            }
            let fed_eic = c.get_money("ny.it209.l35");
            let rate = c.get_rate("ny.it215.nyc_rate_ws.l6").unwrap_or(Rate::ZERO);
            let wsc_l3 = fed_eic.mul_rate(rate).round_dollars();
            let l46 = c.get_money("ny.it209.l46");
            let l47 = c.get_money("ny.it209.l47");
            if l46 > Money::ZERO {
                let ratio = Rate::new(l47.cents() as i128, l46.cents() as i128)
                    .round_places(4)
                    .clamp_unit();
                wsc_l3.mul_rate(ratio).round_dollars()
            } else {
                wsc_l3
            }
        },
    )?;

    Ok(())
}

// =============================================================================================
// Form IT-2105.9: Underpayment of Estimated Tax by Individuals and Fiduciaries
// =============================================================================================
fn register_it2105_9(g: &mut Graph) -> Result<(), GraphError> {
    let mut active_deps: Vec<&str> = Vec::from(IT2105_9_INPUT_DEPS);
    active_deps.extend_from_slice(crate::it2105_9_regular::REGULAR_INPUT_DEPS);
    node(
        g,
        "ny.it2105_9.active",
        "Form IT-2105.9 active flag",
        "True when any ny.it2105_9.* input fact is supplied",
        IT2105_9_CITE,
        &active_deps,
        |c| Value::Bool(has_it2105_9_inputs(c)),
    )?;

    // Part 1: All filers must complete this part (Lines 1 through 17)
    money(
        g,
        "ny.it2105_9.l1",
        "Form IT-2105.9 Line 1: Total tax from 2025 return before withholding and estimated tax payments",
        "IT-201 (l46 + l58) or IT-203 (l50 + l55)",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l46",
            "ny.it201.l58",
            "ny.it203.l50",
            "ny.it203.l55",
        ],
        |c| {
            if is_it203_filer(c) {
                c.get_money("ny.it203.l50") + c.get_money("ny.it203.l55")
            } else {
                c.get_money("ny.it201.l46") + c.get_money("ny.it201.l58")
            }
        },
    )?;

    for (l_num, it201_id, label) in [
        (
            "l2",
            "ny.it201.l63",
            "Form IT-2105.9 Line 2: Empire State child credit",
        ),
        (
            "l3",
            "ny.it201.l64",
            "Form IT-2105.9 Line 3: NYS/NYC child and dependent care credit",
        ),
        (
            "l4",
            "ny.it201.l65",
            "Form IT-2105.9 Line 4: NY State earned income credit",
        ),
        (
            "l5",
            "ny.it201.l66",
            "Form IT-2105.9 Line 5: NY State noncustodial parent EIC",
        ),
        (
            "l6",
            "ny.it201.l67",
            "Form IT-2105.9 Line 6: Real property tax credit",
        ),
        (
            "l7",
            "ny.it201.l68",
            "Form IT-2105.9 Line 7: College tuition credit",
        ),
        (
            "l9",
            "ny.it201.l70",
            "Form IT-2105.9 Line 9: NY City earned income credit",
        ),
    ] {
        let id = format!("ny.it2105_9.{l_num}");
        let it201_owned = it201_id.to_string();
        money(
            g,
            &id,
            label,
            it201_id,
            IT2105_9_CITE,
            &[it201_id, "ny.residency", "ny.it203.required"],
            move |c| {
                if is_it203_filer(c) {
                    Money::ZERO
                } else {
                    c.get_money(&it201_owned)
                }
            },
        )?;
    }

    money(
        g,
        "ny.it2105_9.l7a",
        "Form IT-2105.9 Line 7a: Total amount of STAR credit",
        "ny.it2105_9.star_credit or ny.it2105_9.star_credit_received",
        IT2105_9_CITE,
        &[
            "ny.it2105_9.star_credit",
            "ny.it2105_9.star_credit_received",
        ],
        |c| {
            let s = c.get_money("ny.it2105_9.star_credit");
            if s != Money::ZERO {
                s
            } else {
                c.get_money("ny.it2105_9.star_credit_received")
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.l8",
        "Form IT-2105.9 Line 8: NY City school tax credit",
        "IT-201 (l69 + l69a) or IT-203 (l60 + l60a)",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l69",
            "ny.it201.l69a",
            "ny.it203.l60",
            "ny.it203.l60a",
        ],
        |c| {
            if is_it203_filer(c) {
                c.get_money("ny.it203.l60") + c.get_money("ny.it203.l60a")
            } else {
                c.get_money("ny.it201.l69") + c.get_money("ny.it201.l69a")
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.l9a",
        "Form IT-2105.9 Line 9a: NY City income tax elimination credit",
        "IT-201 l70a or IT-203 l60b",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l70a",
            "ny.it203.l60b",
        ],
        |c| {
            if is_it203_filer(c) {
                c.get_money("ny.it203.l60b")
            } else {
                c.get_money("ny.it201.l70a")
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.l10",
        "Form IT-2105.9 Line 10: Other refundable credits",
        "IT-201 l71 or IT-203 l61",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l71",
            "ny.it203.l61",
        ],
        |c| {
            if is_it203_filer(c) {
                c.get_money("ny.it203.l61")
            } else {
                c.get_money("ny.it201.l71")
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.l11",
        "Form IT-2105.9 Line 11: Total refundable credits (add lines 2 through 10)",
        "Sum of lines 2 through 10",
        IT2105_9_CITE,
        &[
            "ny.it2105_9.l2",
            "ny.it2105_9.l3",
            "ny.it2105_9.l4",
            "ny.it2105_9.l5",
            "ny.it2105_9.l6",
            "ny.it2105_9.l7",
            "ny.it2105_9.l7a",
            "ny.it2105_9.l8",
            "ny.it2105_9.l9",
            "ny.it2105_9.l9a",
            "ny.it2105_9.l10",
        ],
        |c| {
            c.get_money("ny.it2105_9.l2")
                + c.get_money("ny.it2105_9.l3")
                + c.get_money("ny.it2105_9.l4")
                + c.get_money("ny.it2105_9.l5")
                + c.get_money("ny.it2105_9.l6")
                + c.get_money("ny.it2105_9.l7")
                + c.get_money("ny.it2105_9.l7a")
                + c.get_money("ny.it2105_9.l8")
                + c.get_money("ny.it2105_9.l9")
                + c.get_money("ny.it2105_9.l9a")
                + c.get_money("ny.it2105_9.l10")
        },
    )?;

    money(
        g,
        "ny.it2105_9.l12",
        "Form IT-2105.9 Line 12: Current year tax (subtract line 11 from line 1)",
        "ny.it2105_9.l1 - ny.it2105_9.l11",
        IT2105_9_CITE,
        &["ny.it2105_9.l1", "ny.it2105_9.l11"],
        |c| c.get_money("ny.it2105_9.l1") - c.get_money("ny.it2105_9.l11"),
    )?;

    money(
        g,
        "ny.it2105_9.l13",
        "Form IT-2105.9 Line 13: Multiply line 12 by 90% (.90)",
        "round_dollars(ny.it2105_9.l12 * 0.90)",
        IT2105_9_CITE,
        &["ny.it2105_9.l12"],
        |c| {
            c.get_money("ny.it2105_9.l12")
                .mul_rate(Params::load().it2105_9.current_year_factor)
                .round_dollars()
                .non_negative()
        },
    )?;

    money(
        g,
        "ny.it2105_9.l14",
        "Form IT-2105.9 Line 14: Income taxes withheld",
        "IT-201 (l72 + l73 + l74) or IT-203 (l62 + l63 + l64)",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l72",
            "ny.it201.l73",
            "ny.it201.l74",
            "ny.it203.l62",
            "ny.it203.l63",
            "ny.it203.l64",
        ],
        |c| {
            if is_it203_filer(c) {
                c.get_money("ny.it203.l62")
                    + c.get_money("ny.it203.l63")
                    + c.get_money("ny.it203.l64")
            } else {
                c.get_money("ny.it201.l72")
                    + c.get_money("ny.it201.l73")
                    + c.get_money("ny.it201.l74")
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.l15",
        "Form IT-2105.9 Line 15: Net current-year tax after withholding (line 12 minus line 14)",
        "ny.it2105_9.l12 - ny.it2105_9.l14",
        IT2105_9_CITE,
        &["ny.it2105_9.l12", "ny.it2105_9.l14"],
        |c| c.get_money("ny.it2105_9.l12") - c.get_money("ny.it2105_9.l14"),
    )?;

    // Line 15 Multiple-Tax Worksheet (ny.it2105_9.ws_l15.a .. f)
    money(
        g,
        "ny.it2105_9.ws_l15.a",
        "Form IT-2105.9 Line 15 Worksheet Line a: NYS net tax after refundable credits and withholding",
        "NYS tax minus NYS refundable credits minus NYS tax withheld",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l46",
            "ny.it2105_9.l2",
            "ny.it2105_9.l3",
            "ny.it2105_9.l4",
            "ny.it2105_9.l5",
            "ny.it2105_9.l6",
            "ny.it2105_9.l7",
            "ny.it2105_9.l7a",
            "ny.it2105_9.l10",
            "ny.it201.l72",
            "ny.it203.l50",
            "ny.it203.l61",
            "ny.it203.l62",
        ],
        |c| {
            if is_it203_filer(c) {
                let nys_tax = c.get_money("ny.it203.l50");
                let nys_cred = c.get_money("ny.it2105_9.l7a") + c.get_money("ny.it203.l61");
                let nys_wh = c.get_money("ny.it203.l62");
                (nys_tax - nys_cred - nys_wh).non_negative()
            } else {
                let nys_tax = c.get_money("ny.it201.l46");
                let nys_cred = c.get_money("ny.it2105_9.l2")
                    + c.get_money("ny.it2105_9.l3")
                    + c.get_money("ny.it2105_9.l4")
                    + c.get_money("ny.it2105_9.l5")
                    + c.get_money("ny.it2105_9.l6")
                    + c.get_money("ny.it2105_9.l7")
                    + c.get_money("ny.it2105_9.l7a")
                    + c.get_money("ny.it2105_9.l10");
                let nys_wh = c.get_money("ny.it201.l72");
                (nys_tax - nys_cred - nys_wh).non_negative()
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.ws_l15.b",
        "Form IT-2105.9 Line 15 Worksheet Line b: NYC net tax after refundable credits and withholding",
        "NYC tax minus NYC refundable credits minus NYC tax withheld",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l54",
            "ny.it2105_9.l8",
            "ny.it2105_9.l9",
            "ny.it2105_9.l9a",
            "ny.it201.l73",
            "ny.it203.l52a",
            "ny.it203.l63",
        ],
        |c| {
            let nyc_cred = c.get_money("ny.it2105_9.l8")
                + c.get_money("ny.it2105_9.l9")
                + c.get_money("ny.it2105_9.l9a");
            if is_it203_filer(c) {
                (c.get_money("ny.it203.l52a") - nyc_cred - c.get_money("ny.it203.l63"))
                    .non_negative()
            } else {
                (c.get_money("ny.it201.l54") - nyc_cred - c.get_money("ny.it201.l73"))
                    .non_negative()
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.ws_l15.c",
        "Form IT-2105.9 Line 15 Worksheet Line c: Yonkers net tax after withholding",
        "Yonkers tax minus Yonkers tax withheld",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l55",
            "ny.it201.l56",
            "ny.it201.l57",
            "ny.it201.l74",
            "ny.it203.l53",
            "ny.it203.l54",
            "ny.it203.l64",
        ],
        |c| {
            if is_it203_filer(c) {
                (c.get_money("ny.it203.l53") + c.get_money("ny.it203.l54")
                    - c.get_money("ny.it203.l64"))
                .non_negative()
            } else {
                (c.get_money("ny.it201.l55")
                    + c.get_money("ny.it201.l56")
                    + c.get_money("ny.it201.l57")
                    - c.get_money("ny.it201.l74"))
                .non_negative()
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.ws_l15.d",
        "Form IT-2105.9 Line 15 Worksheet Line d: MCTMT net tax",
        "MCTMT self-employment tax",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l54e",
            "ny.it203.l52f",
        ],
        |c| {
            if is_it203_filer(c) {
                c.get_money("ny.it203.l52f").non_negative()
            } else {
                c.get_money("ny.it201.l54e").non_negative()
            }
        },
    )?;

    node(
        g,
        "ny.it2105_9.ws_l15.e",
        "Form IT-2105.9 Line 15 Worksheet Line e: Number of taxes >= $300",
        "Count of lines a, b, c, d that are >= $300",
        IT2105_9_CITE,
        &[
            "ny.it2105_9.ws_l15.a",
            "ny.it2105_9.ws_l15.b",
            "ny.it2105_9.ws_l15.c",
            "ny.it2105_9.ws_l15.d",
            "ny.it2105_9.l15",
        ],
        |c| {
            let thresh = Params::load().it2105_9.min_tax_threshold;
            let a = c.get_money("ny.it2105_9.ws_l15.a");
            let b = c.get_money("ny.it2105_9.ws_l15.b");
            let cc = c.get_money("ny.it2105_9.ws_l15.c");
            let d = c.get_money("ny.it2105_9.ws_l15.d");
            if a == Money::ZERO && b == Money::ZERO && cc == Money::ZERO && d == Money::ZERO {
                let l15 = c.get_money("ny.it2105_9.l15");
                return Value::Integer(i64::from(l15 >= thresh));
            }
            let count = [a, b, cc, d].into_iter().filter(|m| *m >= thresh).count() as i64;
            Value::Integer(count)
        },
    )?;

    money(
        g,
        "ny.it2105_9.ws_l15.f",
        "Form IT-2105.9 Line 15 Worksheet Line f: Multiple-tax threshold",
        "ny.it2105_9.ws_l15.e * $300",
        IT2105_9_CITE,
        &["ny.it2105_9.ws_l15.e"],
        |c| {
            let thresh = Params::load().it2105_9.min_tax_threshold;
            let count = c.get_integer("ny.it2105_9.ws_l15.e");
            Money::from_cents(count * thresh.cents())
        },
    )?;

    money(
        g,
        "ny.it2105_9.l16",
        "Form IT-2105.9 Line 16: Prior-year (2024) safe harbor tax",
        "100% of 2024 net tax (or 110% if 2024 NYAGI > $150,000 / $75,000 MFS)",
        IT2105_9_CITE,
        &[
            "ny.it2105_9.prior_year_tax",
            "ny.it2105_9.prior_year.tax",
            "ny.it2105_9.prior_year_refundable_credits",
            "ny.it2105_9.prior_year_nyagi",
            "ny.it2105_9.prior_year.ny_agi",
            "ny.it2105_9.prior_year_zero_tax",
            "ny.it2105_9.prior_year.had_tax_liability",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            if c.get_bool("ny.it2105_9.prior_year_zero_tax")
                || c.get("ny.it2105_9.prior_year.had_tax_liability").as_bool() == Some(false)
            {
                return Money::ZERO;
            }
            let p = &Params::load().it2105_9;
            let prior_tax = {
                let t = c.get_money("ny.it2105_9.prior_year_tax");
                if t != Money::ZERO {
                    t
                } else {
                    c.get_money("ny.it2105_9.prior_year.tax")
                }
            };
            let base = (prior_tax - c.get_money("ny.it2105_9.prior_year_refundable_credits"))
                .round_dollars()
                .non_negative();
            let nyagi_2024 = {
                let a = c.get_money("ny.it2105_9.prior_year_nyagi");
                if a != Money::ZERO {
                    a
                } else {
                    c.get_money("ny.it2105_9.prior_year.ny_agi")
                }
            };
            let threshold = if status(c) == FilingStatus::Mfs {
                p.high_income_nyagi_threshold_mfs
            } else {
                p.high_income_nyagi_threshold
            };
            let factor = if nyagi_2024 > threshold {
                p.prior_year_high_income_factor
            } else {
                p.prior_year_base_factor
            };
            base.mul_rate(factor).round_dollars()
        },
    )?;

    money(
        g,
        "ny.it2105_9.l17",
        "Form IT-2105.9 Line 17: Required annual payment (smaller of line 13 or line 16)",
        "min(ny.it2105_9.l13, ny.it2105_9.l16) if 12-month prior return, else ny.it2105_9.l13",
        IT2105_9_CITE,
        &[
            "ny.it2105_9.l13",
            "ny.it2105_9.l16",
            "ny.it2105_9.prior_year_full_12_months",
            "ny.it2105_9.prior_year.full_12_months",
            "ny.it2105_9.prior_year_zero_tax",
            "ny.it2105_9.prior_year.had_tax_liability",
            "ny.it2105_9.prior_year_tax",
            "ny.it2105_9.prior_year.tax",
        ],
        |c| {
            let l13 = c.get_money("ny.it2105_9.l13");
            if c.get("ny.it2105_9.prior_year_full_12_months").as_bool() == Some(false)
                || c.get("ny.it2105_9.prior_year.full_12_months").as_bool() == Some(false)
            {
                return l13;
            }
            if c.get_bool("ny.it2105_9.prior_year_zero_tax")
                || c.get("ny.it2105_9.prior_year.had_tax_liability").as_bool() == Some(false)
            {
                return Money::ZERO;
            }
            let has_prior_info = c.get("ny.it2105_9.prior_year_tax").as_money().is_some()
                || c.get("ny.it2105_9.prior_year.tax").as_money().is_some()
                || c.get_money("ny.it2105_9.l16") > Money::ZERO;
            if has_prior_info {
                l13.min(c.get_money("ny.it2105_9.l16"))
            } else {
                l13
            }
        },
    )?;

    // Part 2: Short method for computing the penalty (Lines 18 through 24)
    money(
        g,
        "ny.it2105_9.l18",
        "Form IT-2105.9 Line 18: Amount from line 14 (income taxes withheld)",
        "ny.it2105_9.l14",
        IT2105_9_CITE,
        &["ny.it2105_9.l14"],
        |c| c.get_money("ny.it2105_9.l14"),
    )?;

    money(
        g,
        "ny.it2105_9.l19",
        "Form IT-2105.9 Line 19: Total amount of estimated tax payments made",
        "IT-201 l75 or IT-203 l65",
        IT2105_9_CITE,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it201.l75",
            "ny.it203.l65",
        ],
        |c| {
            if is_it203_filer(c) {
                c.get_money("ny.it203.l65")
            } else {
                c.get_money("ny.it201.l75")
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.l20",
        "Form IT-2105.9 Line 20: Total withholding and estimated tax payments (add lines 18 and 19)",
        "ny.it2105_9.l18 + ny.it2105_9.l19",
        IT2105_9_CITE,
        &["ny.it2105_9.l18", "ny.it2105_9.l19"],
        |c| c.get_money("ny.it2105_9.l18") + c.get_money("ny.it2105_9.l19"),
    )?;

    money(
        g,
        "ny.it2105_9.l21",
        "Form IT-2105.9 Line 21: Total underpayment for year (subtract line 20 from line 17)",
        "If l15 >= threshold and l14 < l17, max(0, l17 - l20); else $0",
        IT2105_9_CITE,
        &[
            "ny.it2105_9.l14",
            "ny.it2105_9.l15",
            "ny.it2105_9.ws_l15.e",
            "ny.it2105_9.ws_l15.f",
            "ny.it2105_9.l17",
            "ny.it2105_9.l20",
            "ny.it2105_9.prior_year_zero_tax",
            "ny.it2105_9.prior_year.had_tax_liability",
        ],
        |c| {
            if c.get_bool("ny.it2105_9.prior_year_zero_tax")
                || c.get("ny.it2105_9.prior_year.had_tax_liability").as_bool() == Some(false)
            {
                return Money::ZERO;
            }
            let thresh = Params::load().it2105_9.min_tax_threshold;
            let l14 = c.get_money("ny.it2105_9.l14");
            let l15 = c.get_money("ny.it2105_9.l15");
            let ws_e = c.get_integer("ny.it2105_9.ws_l15.e");
            let ws_f = c.get_money("ny.it2105_9.ws_l15.f");
            let l17 = c.get_money("ny.it2105_9.l17");
            let l20 = c.get_money("ny.it2105_9.l20");
            if l15 < thresh || ws_e == 0 || l15 < ws_f || l14 >= l17 {
                Money::ZERO
            } else {
                (l17 - l20).non_negative()
            }
        },
    )?;

    money(
        g,
        "ny.it2105_9.l22",
        "Form IT-2105.9 Line 22: Multiply line 21 by .06313",
        "round_dollars(ny.it2105_9.l21 * 0.06313)",
        IT2105_9_CITE,
        &["ny.it2105_9.l21"],
        |c| {
            c.get_money("ny.it2105_9.l21")
                .mul_rate(Params::load().it2105_9.short_method_factor)
                .round_dollars()
        },
    )?;

    money(
        g,
        "ny.it2105_9.l23",
        "Form IT-2105.9 Line 23: Early payment reduction before April 15, 2026",
        "round_dollars(ny.it2105_9.l21 * ny.it2105_9.days_paid_before_apr15 * 0.00026)",
        IT2105_9_CITE,
        &[
            "ny.it2105_9.l21",
            "ny.it2105_9.days_paid_before_apr15",
            "ny.it2105_9.paid_on_or_after_apr15",
        ],
        |c| {
            if c.get_bool("ny.it2105_9.paid_on_or_after_apr15") {
                return Money::ZERO;
            }
            let days = c.get_integer("ny.it2105_9.days_paid_before_apr15");
            if !(1..=365).contains(&days) {
                return Money::ZERO;
            }
            let l21 = c.get_money("ny.it2105_9.l21");
            let daily_factor = Params::load().it2105_9.early_payment_daily_factor;
            let rate = daily_factor * Rate::new(days as i128, 1);
            l21.mul_rate(rate).round_dollars()
        },
    )?;

    money(
        g,
        "ny.it2105_9.l24",
        "Form IT-2105.9 Line 24: Estimated tax penalty (subtract line 23 from line 22)",
        "max(0, ny.it2105_9.l22 - ny.it2105_9.l23)",
        IT2105_9_CITE,
        &[
            "ny.it2105_9.l22",
            "ny.it2105_9.l23",
            "ny.it2105_9.uses_regular_method_active",
        ],
        |c| {
            if c.get_bool("ny.it2105_9.uses_regular_method_active") {
                return Money::ZERO;
            }
            (c.get_money("ny.it2105_9.l22") - c.get_money("ny.it2105_9.l23")).non_negative()
        },
    )?;

    crate::it2105_9_regular::register(g)?;

    Ok(())
}

// =============================================================================================
// NY-7 Diagnostics Node
// =============================================================================================
fn register_ny7_diagnostics(g: &mut Graph) -> Result<(), GraphError> {
    let mut deps: Vec<String> = vec![
        "ny.residency".into(),
        "ny.filing_status".into(),
        "us.filing_status".into(),
        // IT-2105.9
        "ny.it2105_9.farmers_fishermen".into(),
        "ny.it2105_9.waiver_requested".into(),
        "ny.it2105_9.days_paid_before_apr15".into(),
        "ny.it2105_9.l21".into(),
        "ny.it2105_9.l24".into(),
        "ny.it2105_9.regular.diagnostics".into(),
        // IT-209
        "ny.it209.active".into(),
        "ny.it209.l1".into(),
        "ny.it209.l2".into(),
        "ny.it209.l3".into(),
        "ny.it209.l4".into(),
        "ny.it209.l5".into(),
        "ny.it209.l6".into(),
        "ny.it209.l7".into(),
        "ny.it209.l8".into(),
        "ny.it209.l9".into(),
        "ny.it209.l10".into(),
        "ny.it209.l11".into(),
        "ny.it209.l12".into(),
        "ny.it209.l32".into(),
        "ny.it215.claim_credit".into(),
        "ny.it215.claimed_federal_eic".into(),
        "ny.eic_it215".into(),
        // IT-227
        "ny.it227.l5.taxpayer".into(),
        "ny.it227.l5.spouse".into(),
        "ny.it227.l27.taxpayer".into(),
        "ny.it227.l27.spouse".into(),
        "ny.it227.p2.l1".into(),
    ];
    for n in 1..=36 {
        deps.push(format!("ny.it227.l{n}"));
    }
    let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();

    node(
        g,
        "ny.ny7.diagnostics",
        "NY-7 validation and scope diagnostics (IT-2105.9, IT-209, IT-227)",
        "Validates Form IT-2105.9, Form IT-209, and Form IT-227 constraints",
        IT209_CITE,
        &dep_refs,
        |c| {
            let params = Params::load();
            let st = status(c);

            // 1. Form IT-2105.9 diagnostics
            let _ = c.get("ny.it2105_9.regular.diagnostics");
            if c.get_bool("ny.it2105_9.farmers_fishermen")
                || c.get_bool("ny.it2105_9.waiver_requested")
            {
                c.emit_unsupported(
                    "Form IT-2105.9 special rules for farmers and fishermen (2/3 required payment) and penalty waiver requests are not supported",
                    vec!["ny.it2105_9.l17".into()],
                    Some(IT2105_9_CITE.into()),
                );
            }
            if let Some(days) = c.get("ny.it2105_9.days_paid_before_apr15").as_integer() {
                if !(0..=365).contains(&days) {
                    c.emit_error(
                        "Form IT-2105.9 Line 23 number of days paid before April 15, 2026 must be between 0 and 365",
                        vec!["ny.it2105_9.l23".into()],
                        Some(IT2105_9_CITE.into()),
                    );
                }
            }

            // 2. Form IT-209 diagnostics
            if c.get_bool("ny.it209.active") {
                let it215_claimed = c.get_bool("ny.it215.claim_credit")
                    || c.get_bool("ny.it215.claimed_federal_eic")
                    || c.get_money("ny.eic_it215") > Money::ZERO;
                if it215_claimed {
                    c.emit_error(
                        "You may claim the noncustodial parent EIC on Form IT-209 or the NYS EIC on Form IT-215, but you may not claim both",
                        vec!["ny.it209.l32".into(), "ny.it215.l16".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if !c.get_bool("ny.it209.l1") {
                    c.emit_error(
                        "Form IT-209 noncustodial parent EIC requires full-year New York State residency (Line 1)",
                        vec!["ny.it209.l1".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if !c.get_bool("ny.it209.l2") {
                    c.emit_error(
                        "Taxpayer must be at least 18 years of age as of December 31, 2025 to claim the Form IT-209 noncustodial parent EIC (Line 2)",
                        vec!["ny.it209.l2".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if !c.get_bool("ny.it209.l3") {
                    c.emit_error(
                        "Taxpayer must be the parent of at least one minor child under age 18 who did not reside with the taxpayer to claim Form IT-209 (Line 3)",
                        vec!["ny.it209.l3".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if !c.get_bool("ny.it209.l4") {
                    c.emit_error(
                        "Taxpayer must have a child support order payable through a New York State Support Collection Unit (SCU) in effect for at least one-half of the tax year to claim Form IT-209 (Line 4)",
                        vec!["ny.it209.l4".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if !c.get_bool("ny.it209.l5") {
                    c.emit_error(
                        "Taxpayer must have paid child support at least equal to the current child support due under all court orders to claim Form IT-209 (Line 5)",
                        vec!["ny.it209.l5".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if !c.get_bool("ny.it209.l6") {
                    c.emit_error(
                        "Federal AGI must be less than $50,434 to qualify for the Form IT-209 noncustodial parent EIC (Line 6)",
                        vec!["ny.it209.l6".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if !c.get_bool("ny.it209.l7") {
                    c.emit_error(
                        "Taxpayer (and spouse if filing jointly) must have a valid Social Security number for EIC purposes to claim Form IT-209 (Line 7)",
                        vec!["ny.it209.l7".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if st == FilingStatus::Mfs && !c.get_bool("ny.it209.l8") {
                    c.emit_error(
                        "Married filing separately taxpayers do not qualify for Form IT-209 unless treated as unmarried for EIC purposes (Line 8)",
                        vec!["ny.it209.l8".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if c.get_bool("ny.it209.l9") {
                    c.emit_error(
                        "Taxpayers filing federal Form 2555 (foreign earned income) do not qualify for Form IT-209 (Line 9)",
                        vec!["ny.it209.l9".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if c.get_bool("ny.it209.l10") {
                    c.emit_error(
                        "Investment income greater than $11,950 disqualifies the taxpayer from claiming Form IT-209 (Line 10)",
                        vec!["ny.it209.l10".into()],
                        Some(IT209_CITE.into()),
                    );
                }
                if c.get_bool("ny.it209.l12") {
                    c.emit_unsupported(
                        "Form IT-209-ATT (recertification after prior EIC disallowance, Line 12) is not supported",
                        vec!["ny.it209.l12".into()],
                        Some(IT209_CITE.into()),
                    );
                }
            }

            // 3. Form IT-227 diagnostics
            for n in 1..=36 {
                let id = format!("ny.it227.l{n}");
                if c.get_money(&id) < Money::ZERO {
                    c.emit_error(
                        format!(
                            "Form IT-227 Line {n} voluntary contribution amount cannot be negative"
                        ),
                        vec![id],
                        Some(IT227_CITE.into()),
                    );
                }
            }
            let l5 = c.get_money("ny.it227.l5");
            let l5_tp = c.get_money("ny.it227.l5.taxpayer");
            let l5_sp = c.get_money("ny.it227.l5.spouse");
            let olympic_max = if st == FilingStatus::Mfj {
                params.it227.olympic_fund_max_mfj
            } else {
                params.it227.olympic_fund_max_single
            };
            if l5 > olympic_max
                || l5_tp > params.it227.olympic_fund_max_single
                || l5_sp > params.it227.olympic_fund_max_single
            {
                c.emit_error(
                    format!(
                        "Form IT-227 Line 5 (Olympic Fund) contribution is limited to $2 per individual ($4 on a joint return when both spouses contribute); entered {}",
                        l5.display_us()
                    ),
                    vec!["ny.it227.l5".into()],
                    Some(IT227_CITE.into()),
                );
            }

            let l27 = c.get_money("ny.it227.l27");
            let l27_tp = c.get_money("ny.it227.l27.taxpayer");
            let l27_sp = c.get_money("ny.it227.l27.spouse");
            if l27 > Money::ZERO && is_full_year_nonresident(c) {
                c.emit_error(
                    "Only New York State full-year residents and part-year residents may contribute to the New York State Campaign Finance Fund (Form IT-227 Line 27); full-year nonresidents are not eligible",
                    vec!["ny.it227.l27".into()],
                    Some(IT227_CITE.into()),
                );
            }
            let campaign_max = if st == FilingStatus::Mfj {
                params.it227.campaign_finance_fund_max_mfj
            } else {
                params.it227.campaign_finance_fund_max_single
            };
            if l27 > campaign_max
                || l27_tp > params.it227.campaign_finance_fund_max_single
                || l27_sp > params.it227.campaign_finance_fund_max_single
            {
                c.emit_error(
                    format!(
                        "Form IT-227 Line 27 (NYS Campaign Finance Fund) contribution is limited to $40 per individual ($80 on a joint return when both spouses contribute); entered {}",
                        l27.display_us()
                    ),
                    vec!["ny.it227.l27".into()],
                    Some(IT227_CITE.into()),
                );
            }

            Value::Bool(true)
        },
    )?;

    Ok(())
}

// =============================================================================================
// Guided Interview Questions for NY-7
// =============================================================================================
pub fn register_ny7_interview(registry: &mut InterviewRegistry) {
    let mut reg = |id: &str, kind: QuestionKind, label: &str, cite: &'static str| {
        registry
            .register_question(QuestionDef::new(id, kind, "new_york", label).with_citation(cite));
    };

    // Form IT-2105.9 questions
    for (id, kind, label) in [
        (
            "ny.it2105_9.prior_year_tax",
            QuestionKind::Money,
            "2024 New York tax before withholding and estimated payments (Form IT-2105.9 Line 16 base)",
        ),
        (
            "ny.it2105_9.prior_year_refundable_credits",
            QuestionKind::Money,
            "2024 New York refundable credits (Form IT-2105.9 Line 16 adjustment)",
        ),
        (
            "ny.it2105_9.prior_year_nyagi",
            QuestionKind::Money,
            "2024 New York adjusted gross income (Form IT-2105.9 Line 16 110% threshold check)",
        ),
        (
            "ny.it2105_9.prior_year_full_12_months",
            QuestionKind::Bool,
            "Did your 2024 New York return cover a full 12-month tax year? (Form IT-2105.9 Line 16)",
        ),
        (
            "ny.it2105_9.prior_year_zero_tax",
            QuestionKind::Bool,
            "Did you have zero New York tax liability for 2024 (12-month year)? (Form IT-2105.9)",
        ),
        (
            "ny.it2105_9.star_credit",
            QuestionKind::Money,
            "Total amount of 2025 STAR credit received (Form IT-2105.9 Line 7a)",
        ),
        (
            "ny.it2105_9.short_method_eligible",
            QuestionKind::Bool,
            "Eligible to use Form IT-2105.9 Part 2 Short Method (no estimated payments or 4 equal timely installments)",
        ),
        (
            "ny.it2105_9.days_paid_before_apr15",
            QuestionKind::Count,
            "Number of days underpayment was paid before April 15, 2026 (Form IT-2105.9 Line 23)",
        ),
    ] {
        reg(id, kind, label, IT2105_9_CITE);
    }

    // Form IT-209 questions
    for (id, kind, label) in [
        (
            "ny.it209.claim_credit",
            QuestionKind::Bool,
            "Claim Noncustodial Parent New York State Earned Income Credit (Form IT-209)",
        ),
        (
            "ny.it209.taxpayer_age",
            QuestionKind::Count,
            "Taxpayer age as of December 31, 2025 (Form IT-209 Line 2)",
        ),
        (
            "ny.it209.noncustodial_children_count",
            QuestionKind::Count,
            "Number of minor children under age 18 who did not reside with you (Form IT-209 Line 3)",
        ),
        (
            "ny.it209.scu_order_in_effect",
            QuestionKind::Bool,
            "Had a child support order payable through a NYS Support Collection Unit (SCU) for at least half the tax year (Form IT-209 Line 4)",
        ),
        (
            "ny.it209.support_payments_current",
            QuestionKind::Bool,
            "Paid child support in 2025 at least equal to the current child support due under all court orders (Form IT-209 Line 5)",
        ),
        (
            "ny.it209.has_valid_ssn",
            QuestionKind::Bool,
            "Taxpayer (and spouse if MFJ) has a valid SSN for EIC purposes (Form IT-209 Line 7)",
        ),
        (
            "ny.it209.mfs_special_rule",
            QuestionKind::Bool,
            "MFS taxpayer meets requirements to be treated as unmarried for EIC (Form IT-209 Line 8)",
        ),
        (
            "ny.it209.filed_form_2555",
            QuestionKind::Bool,
            "Filing federal Form 2555 (foreign earned income) (Form IT-209 Line 9)",
        ),
        (
            "ny.it209.investment_income",
            QuestionKind::Money,
            "2025 investment income for Form IT-209 Line 10 eligibility",
        ),
        (
            "ny.it209.wsa_clergy_church_wages",
            QuestionKind::Money,
            "Clergy or church employee wages on Schedule SE included in Form IT-201 Line 1 (Form IT-209 Worksheet A Line 2)",
        ),
        (
            "ny.it209.wsa_combat_pay_election",
            QuestionKind::Money,
            "Nontaxable combat pay (W-2 Box 12 Code Q) elected to include in earned income (Form IT-209 Worksheet A Line 4)",
        ),
        (
            "ny.it209.medicaid_waiver_exclusion",
            QuestionKind::Money,
            "Medicaid waiver payment excluded from federal AGI that you elect to exclude from earned income (Form IT-209 Line 14)",
        ),
        (
            "ny.it209.wsb_net_business_income",
            QuestionKind::Money,
            "Total net business income or loss from Form IT-209 Worksheet B Line 4 (Form IT-209 Line 15)",
        ),
        (
            "ny.it209.claimed_federal_eic",
            QuestionKind::Bool,
            "Did you claim the federal earned income credit for 2025? (Form IT-209 Line 33)",
        ),
        (
            "ny.it209.claimed_federal_eic_with_children",
            QuestionKind::Bool,
            "Did you claim qualifying children on your 2025 federal Schedule EIC? (Form IT-209 Line 34)",
        ),
        (
            "ny.it209.federal_eic_amount",
            QuestionKind::Money,
            "Amount of 2025 federal EIC claimed on Form 1040 line 27a (Form IT-209 Line 35)",
        ),
        (
            "ny.it209.resident_credit",
            QuestionKind::Money,
            "New York State resident credit from Form IT-112-R line 30 or Form IT-112-C line 46 (Form IT-209 Line 38b)",
        ),
        (
            "ny.it209.accumulation_distribution_credit",
            QuestionKind::Money,
            "Available accumulation distribution credit (Form IT-209 Line 38c)",
        ),
    ] {
        reg(id, kind, label, IT209_CITE);
    }

    // Form IT-227 questions
    for (num, name) in IT227_FUNDS {
        let id = format!("ny.it227.l{num}.input");
        let label = format!("Voluntary contribution to {name} (Form IT-227 Line {num})");
        reg(&id, QuestionKind::Money, &label, IT227_CITE);
    }
}
