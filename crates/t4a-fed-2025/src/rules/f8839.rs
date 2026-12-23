//! Form 8839 — Qualified Adoption Expenses — TY2025
//! (`IRC §§ 23, 137`; `irs.rp-24-40.2024 §§ 2.04, 2.19`;
//! `congress.pl119-21.2025 §§ 70402-70403, pp. 143-144`; `irs.i1040gi.2025, pp. 24, 61, 116`).
//!
//! TY2025-exact rules:
//! - `$17,280` maximum credit/exclusion per eligible child (`MAGI` phaseout `$259,190`–`$299,190`).
//! - `$5,000` per-child **refundable** adoption credit (`P.L. 119-21 § 70402(a),(d)`, effective
//!   for taxable years beginning after Dec. 31, 2024; `l13 -> us.f1040.l30`).
//! - Indian tribal government special-needs parity (`P.L. 119-21 § 70403`, effective TY2025+).
//! - Nonrefundable portion `l18a -> us.sch3.l6c`, 5-year FIFO carryforward (`cf_2020..cf_2024`).
//! - NO TY2026 Schedule 3-A nodes.
//! - Acyclic Part III MAGI (`l25`): reads upstream wage/IRA/income nodes excluding `l1e`, `l1f`,
//!   `l4b`, `sch1.l5`, `sch1.l8p`, `l6b`, `sch1.l20`.

use super::{difference, minimum, money, node, status, sum};
use crate::{Batch4Params, FilingStatus};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const MAX_CHILDREN: usize = 3;
const CITE: &str = "irs.rp-24-40.2024 §§ 2.04, 2.19; congress.pl119-21.2025 §§ 70402-70403, pp. 143-144; irs.i1040gi.2025, pp. 24, 61, 116; congress.usc26.2026 §§ 23, 137";

fn mfs_disallowed(c: &EvalContext) -> bool {
    status(c) == FilingStatus::Mfs && !c.get_bool("us.f8839.mfs_considered_unmarried")
}

fn any_explicit_l22(c: &EvalContext) -> bool {
    (0..MAX_CHILDREN).any(|i| !c.get(&format!("us.f8839.child.{i}.l22")).is_absent())
}

fn child_l22_amount(c: &EvalContext, idx: usize) -> Money {
    let explicit = c.get(&format!("us.f8839.child.{idx}.l22"));
    if !explicit.is_absent() {
        return explicit.as_money().unwrap_or_default().non_negative();
    }
    if idx == 0 && !any_explicit_l22(c) {
        return c.get_money("us.documents.adoption_benefits").non_negative();
    }
    Money::ZERO
}

fn child_part3_active(c: &EvalContext, idx: usize) -> bool {
    let p = format!("us.f8839.child.{idx}");
    let l22 = child_l22_amount(c, idx);
    let l20 = c.get_money(&format!("{p}.l20")).non_negative();
    let sn_final = c.get_bool(&format!("{p}.special_needs"))
        && c.get_bool(&format!("{p}.final_in_2025"))
        && !c.get_bool(&format!("{p}.foreign_child"))
        && c.get("us.f8839.employer_has_qualified_plan")
            .as_bool()
            .unwrap_or(false);
    l22 > Money::ZERO || l20 > Money::ZERO || sn_final
}

fn child_l5_expenses(c: &EvalContext, idx: usize, max_credit: Money) -> Money {
    let p = format!("us.f8839.child.{idx}");
    let foreign = c.get_bool(&format!("{p}.foreign_child"));
    let final_2025 = c.get_bool(&format!("{p}.final_in_2025"));
    let final_or_earlier = final_2025 || c.get_bool(&format!("{p}.final_before_2025"));
    if foreign && !final_or_earlier {
        return Money::ZERO;
    }
    let l3 = c.get_money(&format!("{p}.l3")).non_negative();
    if !foreign && final_2025 && c.get_bool(&format!("{p}.special_needs")) {
        return (max_credit - l3).non_negative();
    }
    let direct = c.get(&format!("{p}.qualified_expenses"));
    if !direct.is_absent() {
        return direct.as_money().unwrap_or_default().non_negative();
    }
    let paid_2024 = c
        .get_money(&format!("{p}.expenses_paid_2024"))
        .non_negative();
    let paid_2025 = c
        .get_money(&format!("{p}.expenses_paid_2025"))
        .non_negative();
    let paid_prior_foreign = c
        .get_money(&format!("{p}.expenses_paid_prior_foreign"))
        .non_negative();
    if c.get_bool(&format!("{p}.final_before_2025")) {
        paid_2025
    } else if final_2025 {
        paid_2024
            + paid_2025
            + if foreign {
                paid_prior_foreign
            } else {
                Money::ZERO
            }
    } else {
        // Domestic adoption not yet finalized by end of 2025: only 2024 payments qualify in 2025
        paid_2024
    }
}

fn child_part2_active(c: &EvalContext, idx: usize, max_credit: Money) -> bool {
    let p = format!("us.f8839.child.{idx}");
    child_l5_expenses(c, idx, max_credit) > Money::ZERO
        || c.get_money(&format!("{p}.l3")).non_negative() > Money::ZERO
}

fn prior_carryforward_buckets(c: &EvalContext) -> [Money; 5] {
    [
        c.get_money("us.f8839.cf_2020").non_negative(),
        c.get_money("us.f8839.cf_2021").non_negative(),
        c.get_money("us.f8839.cf_2022").non_negative(),
        c.get_money("us.f8839.cf_2023").non_negative(),
        c.get_money("us.f8839.cf_2024").non_negative(),
    ]
}

fn carryforward_total_l15(c: &EvalContext) -> Money {
    let explicit = c.get("us.f8839.l15_input");
    let bucket_sum: Money = prior_carryforward_buckets(c).into_iter().sum();
    if !explicit.is_absent() {
        explicit.as_money().unwrap_or_default().non_negative()
    } else {
        bucket_sum
    }
}

/// Registers TY2025 Form 8839 Parts I–III (`us.f8839.*`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (id, label) in [
        (
            "us.f8839.more_than_three_children",
            "Claiming Form 8839 for more than three eligible children",
        ),
        (
            "us.f8839.mfs_considered_unmarried",
            "Married filing separately but considered unmarried under IRC §§ 23(f)(1), 7703(b)",
        ),
        (
            "us.f8839.scorp_over_2pct_owner",
            "Owns more than 2% of S corporation employer stock",
        ),
        (
            "us.f8839.employer_has_qualified_plan",
            "Employer maintains a written qualified adoption assistance program (§ 137)",
        ),
        (
            "us.f8839.foreign_magi_addback",
            "Form 4563 / Puerto Rico exclusions added back to Form 8839 MAGI",
        ),
        (
            "us.f8839.l15_input",
            "Nonrefundable adoption credit carryforward from prior years (Form 8839 line 15)",
        ),
        ("us.f8839.cf_2020", "2020 adoption credit carryforward"),
        ("us.f8839.cf_2021", "2021 adoption credit carryforward"),
        ("us.f8839.cf_2022", "2022 adoption credit carryforward"),
        ("us.f8839.cf_2023", "2023 adoption credit carryforward"),
        ("us.f8839.cf_2024", "2024 adoption credit carryforward"),
    ] {
        g.register_input(id, label);
    }

    for idx in 0..MAX_CHILDREN {
        let p = format!("us.f8839.child.{idx}");
        let n = idx + 1;
        for (suffix, label) in [
            ("special_needs", format!("Child {n} has special needs")),
            ("foreign_child", format!("Child {n} is a foreign child")),
            (
                "final_in_2025",
                format!("Child {n} adoption became final in 2025"),
            ),
            (
                "final_before_2025",
                format!("Child {n} adoption became final before 2025"),
            ),
            (
                "shared_credit_limit",
                format!("Child {n} divided Form 8839 line 2 limit (<= $17,280)"),
            ),
            (
                "shared_exclusion_limit",
                format!("Child {n} divided Form 8839 line 19 limit (<= $17,280)"),
            ),
            (
                "l3",
                format!("Child {n} Form 8839 line 3 prior-year expenses claimed"),
            ),
            (
                "qualified_expenses",
                format!("Child {n} qualified adoption expenses (unreimbursed)"),
            ),
            (
                "expenses_paid_2024",
                format!("Child {n} qualified expenses paid in 2024"),
            ),
            (
                "expenses_paid_2025",
                format!("Child {n} qualified expenses paid in 2025"),
            ),
            (
                "expenses_paid_prior_foreign",
                format!("Child {n} prior-year foreign adoption expenses"),
            ),
            (
                "l20",
                format!("Child {n} Form 8839 line 20 prior-year employer adoption benefits"),
            ),
            (
                "l22",
                format!("Child {n} Form 8839 line 22 employer adoption benefits (W-2 code T)"),
            ),
            (
                "prior_year_foreign_benefits",
                format!("Child {n} pre-2025 foreign employer adoption benefits"),
            ),
        ] {
            g.register_input(format!("{p}.{suffix}"), label);
        }
    }

    // Part III per-child lines 19..24 and aggregate 23, 25..31
    for idx in 0..MAX_CHILDREN {
        let p = format!("us.f8839.child.{idx}");
        let deps = vec![
            format!("{p}.shared_exclusion_limit"),
            format!("{p}.l20"),
            format!("{p}.l22"),
            format!("{p}.special_needs"),
            format!("{p}.final_in_2025"),
            format!("{p}.foreign_child"),
            "us.f8839.employer_has_qualified_plan".to_string(),
            "us.documents.adoption_benefits".to_string(),
            "us.f8839.child.0.l22".to_string(),
            "us.f8839.child.1.l22".to_string(),
            "us.f8839.child.2.l22".to_string(),
        ];
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        money(
            g,
            &format!("{p}.l19"),
            &format!("Form 8839 child {} line 19: Maximum exclusion", idx + 1),
            "$17,280 maximum employer-provided adoption benefit exclusion per child",
            CITE,
            &dep_refs,
            move |c| {
                if !child_part3_active(c, idx) {
                    return Money::ZERO;
                }
                let cap = Batch4Params::load().f8839.max_exclusion_per_child;
                let s = c.get(&format!("us.f8839.child.{idx}.shared_exclusion_limit"));
                if s.is_absent() {
                    cap
                } else {
                    s.as_money().unwrap_or(cap).non_negative().min(cap)
                }
            },
        )?;

        let l19_id = format!("{p}.l19");
        let l20_id = format!("{p}.l20");
        difference(
            g,
            &format!("{p}.l21"),
            &format!("Form 8839 child {} line 21", idx + 1),
            CITE,
            &l19_id,
            &l20_id,
        )?;

        let l21_id = format!("{p}.l21");
        let fin_prev = format!("{p}.final_before_2025");
        let fin_2025 = format!("{p}.final_in_2025");
        let foreign_id = format!("{p}.foreign_child");
        let sn_id = format!("{p}.special_needs");
        let prior_for_id = format!("{p}.prior_year_foreign_benefits");
        money(
            g,
            &format!("{p}.l24"),
            &format!("Form 8839 child {} line 24: Excludable limit", idx + 1),
            "Smaller of line 21 or line 22 (or line 21 for special-needs 2025 final under written plan)",
            CITE,
            &[
                &l21_id,
                &fin_prev,
                &fin_2025,
                &foreign_id,
                &sn_id,
                &prior_for_id,
                "us.filing_status",
                "us.f8839.mfs_considered_unmarried",
                "us.f8839.scorp_over_2pct_owner",
                "us.f8839.employer_has_qualified_plan",
                "us.documents.adoption_benefits",
                "us.f8839.child.0.l22",
                "us.f8839.child.1.l22",
                "us.f8839.child.2.l22",
            ],
            move |c| {
                let p = format!("us.f8839.child.{idx}");
                if c.get_money(&format!("{p}.prior_year_foreign_benefits")) > Money::ZERO {
                    c.emit_unsupported(
                        "Exclusion of Prior Year Foreign Adoption Benefits Worksheet is outside TY2025 Form 8839 core scope",
                        vec![format!("{p}.prior_year_foreign_benefits")],
                        Some(CITE.into()),
                    );
                    return Money::ZERO;
                }
                let l22 = child_l22_amount(c, idx);
                let l21 = c.get_money(&format!("{p}.l21"));
                let sn = c.get_bool(&format!("{p}.special_needs"));
                let final_2025 = c.get_bool(&format!("{p}.final_in_2025"));
                let final_or_earlier = final_2025 || c.get_bool(&format!("{p}.final_before_2025"));
                let foreign = c.get_bool(&format!("{p}.foreign_child"));
                let has_plan = c
                    .get("us.f8839.employer_has_qualified_plan")
                    .as_bool()
                    .unwrap_or(l22 > Money::ZERO);

                if mfs_disallowed(c) {
                    if l22 > Money::ZERO {
                        c.emit_error(
                            "Married filing separately taxpayers generally cannot exclude employer-provided adoption benefits unless considered unmarried under § 23(f)(1)",
                            vec!["us.filing_status".into(), format!("{p}.l22")],
                            Some(CITE.into()),
                        );
                    }
                    return Money::ZERO;
                }
                if c.get_bool("us.f8839.scorp_over_2pct_owner") {
                    return Money::ZERO;
                }
                if foreign && !final_or_earlier {
                    return Money::ZERO;
                }
                if sn && final_2025 && !foreign && has_plan {
                    l21
                } else {
                    l21.min(l22)
                }
            },
        )?;
    }

    money(
        g,
        "us.f8839.l23",
        "Form 8839 line 23: Total employer-provided adoption benefits",
        "Sum of child lines 22 (defaults to W-2 box 12 code T when child lines absent)",
        CITE,
        &[
            "us.documents.adoption_benefits",
            "us.f8839.child.0.l22",
            "us.f8839.child.1.l22",
            "us.f8839.child.2.l22",
        ],
        |c| (0..MAX_CHILDREN).map(|i| child_l22_amount(c, i)).sum(),
    )?;

    // Part III MAGI — strictly upstream (excludes l1e, l1f, l4b, sch1.l5, sch1.l8p, l6b, sch1.l20)
    money(
        g,
        "us.f8839.l25",
        "Form 8839 line 25: Modified AGI (Part III)",
        "Form 8839 Line 25 Worksheet MAGI computed without circular l1f dependency",
        CITE,
        &[
            "us.f1040.l1a",
            "us.f1040.l1b",
            "us.f1040.l1c",
            "us.f1040.l1d",
            "us.f1040.l1g",
            "us.f1040.l1h",
            "us.f8839.l23",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.ira.taxpayer.distributions",
            "us.ira.taxpayer.conversions",
            "us.ira.spouse.distributions",
            "us.ira.spouse.conversions",
            "us.f1040.l5b",
            "us.f1040.l7a",
            "us.sch1.l1",
            "us.sch1.l2a",
            "us.sch1.l3",
            "us.sch1.l4",
            "us.sch1.l7",
            "us.sch1.l8z",
            "us.sch1.l11",
            "us.sch1.l13",
            "us.sch1.l15",
            "us.sch1.l17",
            "us.sch1.l18",
            "us.sch1.l19a",
            "us.sch1.l25",
            "us.f2555.l45",
            "us.f2555.l50",
            "us.f8839.foreign_magi_addback",
        ],
        |c| {
            let pre_l1f_wages = c.get_money("us.f1040.l1a")
                + c.get_money("us.f1040.l1b")
                + c.get_money("us.f1040.l1c")
                + c.get_money("us.f1040.l1d")
                + c.get_money("us.f1040.l1g")
                + c.get_money("us.f1040.l1h");
            let ira_raw = c.get_money("us.ira.taxpayer.distributions")
                + c.get_money("us.ira.taxpayer.conversions")
                + c.get_money("us.ira.spouse.distributions")
                + c.get_money("us.ira.spouse.conversions");
            let inc = pre_l1f_wages
                + c.get_money("us.f8839.l23")
                + c.get_money("us.f1040.l2b")
                + c.get_money("us.f1040.l3b")
                + ira_raw
                + c.get_money("us.f1040.l5b")
                + c.get_money("us.f1040.l7a")
                + c.get_money("us.sch1.l1")
                + c.get_money("us.sch1.l2a")
                + c.get_money("us.sch1.l3")
                + c.get_money("us.sch1.l4")
                + c.get_money("us.sch1.l7")
                + c.get_money("us.sch1.l8z");
            let adj = c.get_money("us.sch1.l11")
                + c.get_money("us.sch1.l13")
                + c.get_money("us.sch1.l15")
                + c.get_money("us.sch1.l17")
                + c.get_money("us.sch1.l18")
                + c.get_money("us.sch1.l19a")
                + c.get_money("us.sch1.l25");
            let addback = c.get_money("us.f2555.l45")
                + c.get_money("us.f2555.l50")
                + c.get_money("us.f8839.foreign_magi_addback").non_negative();
            (inc - adj + addback).non_negative()
        },
    )?;

    money(
        g,
        "us.f8839.l26",
        "Form 8839 line 26: Part III excess MAGI",
        "max(0, line 25 - $259,190)",
        CITE,
        &["us.f8839.l25"],
        |c| {
            (c.get_money("us.f8839.l25") - Batch4Params::load().f8839.magi_phaseout_start)
                .non_negative()
        },
    )?;

    node(
        g,
        "us.f8839.l27",
        "Form 8839 line 27: Part III phaseout decimal",
        "min(1.000, round_4(line 26 / $40,000))",
        CITE,
        &["us.f8839.l26"],
        |c| {
            let l26 = c.get_money("us.f8839.l26");
            if l26 <= Money::ZERO {
                return Value::Rate(Rate::ZERO);
            }
            Value::Rate(
                l26.ratio(Batch4Params::load().f8839.magi_phaseout_span)
                    .unwrap_or(Rate::ZERO)
                    .round_places(4)
                    .clamp_unit(),
            )
        },
    )?;

    for idx in 0..MAX_CHILDREN {
        let p = format!("us.f8839.child.{idx}");
        let l24_id = format!("{p}.l24");
        let l28_id = format!("{p}.l28");
        money(
            g,
            &l28_id,
            &format!("Form 8839 child {} line 28", idx + 1),
            "line 24 * line 27",
            CITE,
            &[&l24_id, "us.f8839.l27"],
            move |c| {
                c.get_money(&format!("us.f8839.child.{idx}.l24"))
                    .mul_rate_dollars(c.get_rate("us.f8839.l27").unwrap_or(Rate::ZERO))
            },
        )?;
        difference(
            g,
            &format!("{p}.l29"),
            &format!("Form 8839 child {} line 29: Excluded benefits", idx + 1),
            CITE,
            &l24_id,
            &l28_id,
        )?;
    }

    sum(
        g,
        "us.f8839.l30",
        "Form 8839 line 30: Total excluded adoption benefits",
        CITE,
        &[
            "us.f8839.child.0.l29",
            "us.f8839.child.1.l29",
            "us.f8839.child.2.l29",
        ],
    )?;

    // Signed line 31 (preserve negative when l30 > l23 -> subtracted on Form 1040 line 1f)
    node(
        g,
        "us.f8839.l31",
        "Form 8839 line 31: Taxable employer-provided adoption benefits",
        "line 23 - line 30 (signed; flows to Form 1040 line 1f)",
        CITE,
        &["us.f8839.l23", "us.f8839.l30"],
        |c| {
            Value::Money(
                (c.get_money("us.f8839.l23") - c.get_money("us.f8839.l30")).round_dollars(),
            )
        },
    )?;

    // Leaf boundary guard for circular MAGI / Form 8829 interactions when Part III is active
    money(
        g,
        "us.f8839.part3_interaction_check",
        "Form 8839 Part III simultaneous MAGI check",
        "Emits Unsupported when Part III adoption benefits coincide with Sch E / SS / Form 461 / IRA / Form 8829 interaction",
        CITE,
        &[
            "us.f8839.l23",
            "us.f8839.l30",
            "us.sch1.l5",
            "us.f1040.l6a",
            "us.sch1.l8p",
            "us.sch1.l20",
            "us.f8829.0.active",
            "us.f8829.1.active",
            "us.f8829.2.active",
            "us.f8829.3.active",
        ],
        |c| {
            let active = c.get_money("us.f8839.l23") > Money::ZERO
                || c.get_money("us.f8839.l30") > Money::ZERO;
            let f8829_active = (0..4).any(|h| c.get_bool(&format!("us.f8829.{h}.active")));
            if active
                && (c.get_money("us.sch1.l5") != Money::ZERO
                    || c.get_money("us.f1040.l6a") > Money::ZERO
                    || c.get_money("us.sch1.l8p") > Money::ZERO
                    || c.get_money("us.sch1.l20") > Money::ZERO
                    || f8829_active)
            {
                c.emit_unsupported(
                    "Simultaneous Form 8839 Part III employer adoption benefits with Schedule E passive loss, Social Security benefits, Form 461, IRA deduction, or Form 8829 home office requires simultaneous MAGI computation (outside TY2025 core scope)",
                    vec!["us.f8839.l25".into()],
                    Some(CITE.into()),
                );
            }
            Money::ZERO
        },
    )?;

    // Part II — Adoption Credit (l2..l18b)
    for idx in 0..MAX_CHILDREN {
        let p = format!("us.f8839.child.{idx}");
        let deps = vec![
            format!("{p}.shared_credit_limit"),
            format!("{p}.l3"),
            format!("{p}.qualified_expenses"),
            format!("{p}.expenses_paid_2024"),
            format!("{p}.expenses_paid_2025"),
            format!("{p}.expenses_paid_prior_foreign"),
            format!("{p}.special_needs"),
            format!("{p}.foreign_child"),
            format!("{p}.final_in_2025"),
            format!("{p}.final_before_2025"),
        ];
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        money(
            g,
            &format!("{p}.l2"),
            &format!("Form 8839 child {} line 2: Maximum credit", idx + 1),
            "$17,280 maximum adoption credit per child",
            CITE,
            &dep_refs,
            move |c| {
                let max_c = Batch4Params::load().f8839.max_credit_per_child;
                if !child_part2_active(c, idx, max_c) {
                    return Money::ZERO;
                }
                let s = c.get(&format!("us.f8839.child.{idx}.shared_credit_limit"));
                if s.is_absent() {
                    max_c
                } else {
                    s.as_money().unwrap_or(max_c).non_negative().min(max_c)
                }
            },
        )?;

        let l2_id = format!("{p}.l2");
        let l3_id = format!("{p}.l3");
        difference(
            g,
            &format!("{p}.l4"),
            &format!("Form 8839 child {} line 4", idx + 1),
            CITE,
            &l2_id,
            &l3_id,
        )?;

        money(
            g,
            &format!("{p}.l5"),
            &format!("Form 8839 child {} line 5: Qualified expenses", idx + 1),
            "Qualified adoption expenses eligible for 2025 credit",
            CITE,
            &dep_refs,
            move |c| {
                let max_c = Batch4Params::load().f8839.max_credit_per_child;
                child_l5_expenses(c, idx, max_c)
            },
        )?;

        let l4_id = format!("{p}.l4");
        let l5_id = format!("{p}.l5");
        money(
            g,
            &format!("{p}.l6"),
            &format!("Form 8839 child {} line 6", idx + 1),
            "min(line 4, line 5) (disallowed if MFS without § 23(f)(1))",
            CITE,
            &[
                &l4_id,
                &l5_id,
                "us.filing_status",
                "us.f8839.mfs_considered_unmarried",
                "us.f8839.more_than_three_children",
            ],
            move |c| {
                let raw = c
                    .get_money(&format!("us.f8839.child.{idx}.l4"))
                    .min(c.get_money(&format!("us.f8839.child.{idx}.l5")));
                if raw > Money::ZERO && mfs_disallowed(c) {
                    c.emit_error(
                        "Married filing separately taxpayers generally cannot claim the adoption credit unless considered unmarried under § 23(f)(1)",
                        vec!["us.filing_status".into(), format!("us.f8839.child.{idx}.l5")],
                        Some(CITE.into()),
                    );
                    return Money::ZERO;
                }
                raw
            },
        )?;
    }

    money(
        g,
        "us.f8839.l7",
        "Form 8839 line 7: Modified AGI (Part II)",
        "Form 1040 line 11b plus Form 2555/4563/PR exclusions",
        CITE,
        &[
            "us.f1040.l11b",
            "us.f2555.l45",
            "us.f2555.l50",
            "us.f8839.foreign_magi_addback",
            "us.f8839.more_than_three_children",
        ],
        |c| {
            if c.get_bool("us.f8839.more_than_three_children") {
                c.emit_unsupported(
                    "Claiming Form 8839 for more than three eligible children requires multi-form attachment (outside TY2025 core scope)",
                    vec!["us.f8839.more_than_three_children".into()],
                    Some(CITE.into()),
                );
            }
            (c.get_money("us.f1040.l11b")
                + c.get_money("us.f2555.l45")
                + c.get_money("us.f2555.l50")
                + c.get_money("us.f8839.foreign_magi_addback"))
            .non_negative()
        },
    )?;

    money(
        g,
        "us.f8839.l8",
        "Form 8839 line 8: Part II excess MAGI",
        "max(0, line 7 - $259,190)",
        CITE,
        &["us.f8839.l7"],
        |c| {
            (c.get_money("us.f8839.l7") - Batch4Params::load().f8839.magi_phaseout_start)
                .non_negative()
        },
    )?;

    node(
        g,
        "us.f8839.l9",
        "Form 8839 line 9: Part II phaseout decimal",
        "min(1.000, round_4(line 8 / $40,000))",
        CITE,
        &["us.f8839.l8"],
        |c| {
            let l8 = c.get_money("us.f8839.l8");
            if l8 <= Money::ZERO {
                return Value::Rate(Rate::ZERO);
            }
            Value::Rate(
                l8.ratio(Batch4Params::load().f8839.magi_phaseout_span)
                    .unwrap_or(Rate::ZERO)
                    .round_places(4)
                    .clamp_unit(),
            )
        },
    )?;

    for idx in 0..MAX_CHILDREN {
        let p = format!("us.f8839.child.{idx}");
        let l6_id = format!("{p}.l6");
        let l10_id = format!("{p}.l10");
        let l11a_id = format!("{p}.l11a");
        let l11b_id = format!("{p}.l11b");
        money(
            g,
            &l10_id,
            &format!("Form 8839 child {} line 10", idx + 1),
            "line 6 * line 9",
            CITE,
            &[&l6_id, "us.f8839.l9"],
            move |c| {
                c.get_money(&format!("us.f8839.child.{idx}.l6"))
                    .mul_rate_dollars(c.get_rate("us.f8839.l9").unwrap_or(Rate::ZERO))
            },
        )?;
        difference(
            g,
            &l11a_id,
            &format!("Form 8839 child {} line 11a", idx + 1),
            CITE,
            &l6_id,
            &l10_id,
        )?;
        money(
            g,
            &l11b_id,
            &format!("Form 8839 child {} line 11b: Refundable cap", idx + 1),
            "min(line 11a, $5,000)",
            CITE,
            &[&l11a_id],
            move |c| {
                c.get_money(&format!("us.f8839.child.{idx}.l11a"))
                    .min(Batch4Params::load().f8839.refundable_cap_per_child)
            },
        )?;
    }

    sum(
        g,
        "us.f8839.l11c",
        "Form 8839 line 11c: Sum of refundable per-child credits",
        CITE,
        &[
            "us.f8839.child.0.l11b",
            "us.f8839.child.1.l11b",
            "us.f8839.child.2.l11b",
        ],
    )?;

    sum(
        g,
        "us.f8839.l12",
        "Form 8839 line 12: Total current-year credit after MAGI",
        CITE,
        &[
            "us.f8839.child.0.l11a",
            "us.f8839.child.1.l11a",
            "us.f8839.child.2.l11a",
        ],
    )?;

    sum(
        g,
        "us.f8839.l13",
        "Form 8839 line 13: Refundable adoption credit (-> Form 1040 line 30)",
        CITE,
        &["us.f8839.l11c"],
    )?;

    difference(
        g,
        "us.f8839.l14",
        "Form 8839 line 14: Current-year nonrefundable portion",
        CITE,
        "us.f8839.l12",
        "us.f8839.l13",
    )?;

    money(
        g,
        "us.f8839.l15",
        "Form 8839 line 15: Prior-year credit carryforward",
        "Prior-year unused nonrefundable adoption credit carryforward (2020-2024)",
        CITE,
        &[
            "us.f8839.l15_input",
            "us.f8839.cf_2020",
            "us.f8839.cf_2021",
            "us.f8839.cf_2022",
            "us.f8839.cf_2023",
            "us.f8839.cf_2024",
        ],
        carryforward_total_l15,
    )?;

    sum(
        g,
        "us.f8839.l16",
        "Form 8839 line 16: Total nonrefundable adoption credit available",
        CITE,
        &["us.f8839.l14", "us.f8839.l15"],
    )?;

    // Credit Limit Worksheet: after f5695 Part II (sch3.l5b) and f1040.l19, before f5695 Part I (sch3.l5a)
    money(
        g,
        "us.f8839.l17",
        "Form 8839 line 17: Credit limit",
        "max(0, 1040.l18 - (1040.l19 + sch3.{l1,l2,l3,l4,l5b,l6d,l6l}))",
        CITE,
        &[
            "us.f8839.l16",
            "us.f1040.l18",
            "us.f1040.l19",
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l3",
            "us.sch3.l4",
            "us.sch3.l5b",
            "us.sch3.l6d",
            "us.sch3.l6l",
            "us.sch8812.l8",
        ],
        |c| {
            let l16 = c.get_money("us.f8839.l16");
            if l16 <= Money::ZERO {
                return Money::ZERO;
            }
            if c.get_money("us.sch8812.l8") > Money::ZERO {
                c.emit_unsupported(
                    "Form 8839 nonrefundable credit combined with Schedule 8812 child/dependent credit requires Credit Limit Worksheet B (outside TY2025 core scope)",
                    vec!["us.f8839.l16".into(), "us.sch8812.l8".into()],
                    Some(CITE.into()),
                );
            }
            let prior = c.get_money("us.f1040.l19")
                + c.get_money("us.sch3.l1")
                + c.get_money("us.sch3.l2")
                + c.get_money("us.sch3.l3")
                + c.get_money("us.sch3.l4")
                + c.get_money("us.sch3.l5b")
                + c.get_money("us.sch3.l6d")
                + c.get_money("us.sch3.l6l");
            (c.get_money("us.f1040.l18") - prior).non_negative()
        },
    )?;

    minimum(
        g,
        "us.f8839.l18a",
        "Form 8839 line 18a: Nonrefundable adoption credit (-> Schedule 3 line 6c)",
        CITE,
        "us.f8839.l16",
        "us.f8839.l17",
    )?;

    money(
        g,
        "us.f8839.l18b",
        "Form 8839 line 18b: Nonrefundable credit carryforward to 2026",
        "Unused credit carryforward to 2026 (drops expiring 2020 bucket unused after 5 years)",
        CITE,
        &["us.f8839.l16", "us.f8839.l18a", "us.f8839.cf_2020"],
        |c| {
            let unused =
                (c.get_money("us.f8839.l16") - c.get_money("us.f8839.l18a")).non_negative();
            let cf20 = c.get_money("us.f8839.cf_2020").non_negative();
            let expiring_2020 = (cf20 - c.get_money("us.f8839.l18a")).non_negative();
            (unused - expiring_2020).non_negative()
        },
    )?;

    Ok(())
}

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let mut q = QuestionDef::new(
        "us.f8839.l15_input",
        QuestionKind::Money,
        "federal",
        "Prior-year nonrefundable adoption credit carryforward (Form 8839 line 15)",
    )
    .with_help("Enter unused nonrefundable adoption credits carried forward from 2020–2024 Form 8839.\nExample: Enter 0.00 if you have no prior-year adoption credit carryforward.")
    .with_citation(CITE)
    .with_stage("deductions")
    .with_topic("other_credits");
    q.advanced = true;
    interview.register_question(q);
}
