//! Form 8839 — Qualified Adoption Expenses (`IRC §§ 23, 137`;
//! `Rev. Proc. 2025-32 §§ 4.04(1)-(3), 4.18`; `P.L. 119-21 §§ 70402-70403`;
//! `irs.dft.f8839.2026`; `irs.dft.i8839.2026`; `irs.dft.f1040s3a.2026`).
//!
//! Computes:
//! - Part III (`l19..l31`): employer-provided adoption benefits exclusion (`-> us.f1040.l1f`),
//!   using an acyclic pre-`l1f` MAGI computation matching `i8839` Worksheet p. 11 plus a leaf
//!   `part3_interaction_check` boundary guard for circular MAGI items (`Sch E / SS / § 461(l) / IRA`).
//! - Part II (`l2..l18b`): refundable adoption credit up to `$5,120` per eligible child
//!   (`l13 -> us.f1040.l30`, with Schedule 3-A verification check), nonrefundable portion up to
//!   `$17,670 - $5,120` (`l18a -> us.sch3.l6c`), and 5-year FIFO nonrefundable carryforward (`l18b`).

use super::{bool_node, copy, difference, money, money_exact, node, status};
use crate::Phase6Params;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::international_credits::{
    compute_f8839_carryforward_l18b, compute_f8839_child_cap, compute_f8839_child_l5_expenses,
    compute_f8839_child_l24_exclusion_limit, compute_f8839_child_phaseout_reduction,
    compute_f8839_child_refundable_cap, compute_f8839_credit_limit_l17, compute_f8839_excess_magi,
    compute_f8839_phaseout_rate, compute_f8839_prior_carryforward_l15,
    compute_f8839_taxable_benefits_l31, compute_sch3a_public_benefit_from_l2,
};

fn exact_rate(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn from_exact(r: ExactRate) -> Rate {
    Rate::new(r.num, r.den)
}

const MAX_CHILDREN: usize = 3;
const CITE: &str = "irs.dft.f8839.2026, pp. 1-2; irs.dft.i8839.2026, pp. 2-11; irs.rp-25-32.2025 §§ 4.04(1)-(3), 4.18; congress.pl119-21.2025 §§ 70402-70403; congress.usc26.2026 §§ 23, 137";
const CITE_3A: &str = "irs.dft.f1040s3a.2026, Parts I-II; irs.dft.f1040.2026, Lines 30, 32a-32c; irs.dft.i8839.2026, pp. 2, 7; 8 U.S.C. § 1611";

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
        && c.get_bool(&format!("{p}.final_in_2026"))
        && !c.get_bool(&format!("{p}.foreign_child"))
        && c.get("us.f8839.employer_has_qualified_plan")
            .as_bool()
            .unwrap_or(false);
    l22 > Money::ZERO || l20 > Money::ZERO || sn_final
}

fn child_l5_expenses(c: &EvalContext, idx: usize, max_credit: Money) -> Money {
    let p = format!("us.f8839.child.{idx}");
    let direct = c.get(&format!("{p}.qualified_expenses"));
    let direct_opt = if !direct.is_absent() {
        Some(direct.as_money().unwrap_or_default().cents())
    } else {
        None
    };
    Money::from_cents(compute_f8839_child_l5_expenses(
        max_credit.cents(),
        c.get_money(&format!("{p}.l3")).cents(),
        c.get_bool(&format!("{p}.foreign_child")),
        c.get_bool(&format!("{p}.final_in_2026")),
        c.get_bool(&format!("{p}.final_before_2026")),
        c.get_bool(&format!("{p}.special_needs")),
        direct_opt,
        c.get_money(&format!("{p}.expenses_paid_2025")).cents(),
        c.get_money(&format!("{p}.expenses_paid_2026")).cents(),
        c.get_money(&format!("{p}.expenses_paid_prior_foreign"))
            .cents(),
    ))
}

fn child_part2_active(c: &EvalContext, idx: usize, max_credit: Money) -> bool {
    let p = format!("us.f8839.child.{idx}");
    child_l5_expenses(c, idx, max_credit) > Money::ZERO
        || c.get_money(&format!("{p}.l3")).non_negative() > Money::ZERO
}

fn prior_carryforward_buckets(c: &EvalContext) -> [Money; 5] {
    [
        c.get_money("us.f8839.cf_2021").non_negative(),
        c.get_money("us.f8839.cf_2022").non_negative(),
        c.get_money("us.f8839.cf_2023").non_negative(),
        c.get_money("us.f8839.cf_2024").non_negative(),
        c.get_money("us.f8839.cf_2025").non_negative(),
    ]
}

fn carryforward_total_l15(c: &EvalContext) -> Money {
    let explicit = c.get("us.f8839.l15_input");
    let explicit_opt = if !explicit.is_absent() {
        Some(explicit.as_money().unwrap_or_default().cents())
    } else {
        None
    };
    let b = prior_carryforward_buckets(c);
    let bucket_cents = [
        b[0].cents(),
        b[1].cents(),
        b[2].cents(),
        b[3].cents(),
        b[4].cents(),
    ];
    Money::from_cents(compute_f8839_prior_carryforward_l15(
        explicit_opt,
        &bucket_cents,
    ))
}

/// Registers Form 8839 Part I–III lines and Schedule 3-A refundable verification nodes.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let global_inputs = [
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
            "Form 2555 / 4563 / Puerto Rico exclusions added back to Form 8839 MAGI",
        ),
        (
            "us.f8839.l15_input",
            "Nonrefundable adoption credit carryforward from prior years (Form 8839 line 15)",
        ),
        ("us.f8839.cf_2021", "2021 adoption credit carryforward"),
        ("us.f8839.cf_2022", "2022 adoption credit carryforward"),
        ("us.f8839.cf_2023", "2023 adoption credit carryforward"),
        ("us.f8839.cf_2024", "2024 adoption credit carryforward"),
        ("us.f8839.cf_2025", "2025 adoption credit carryforward"),
        (
            "us.sch3a.want_benefit",
            "Schedule 3-A line 7: Wants to receive federal public benefit",
        ),
        (
            "us.sch3a.ssn_citizenship_verified",
            "Schedule 3-A line 8: Taxpayer or spouse is U.S. citizen, national, or qualified alien",
        ),
    ];
    for (id, label) in global_inputs {
        g.register_input(id, label);
    }

    for idx in 0..MAX_CHILDREN {
        let p = format!("us.f8839.child.{idx}");
        let n = idx + 1;
        for (suffix, label) in [
            ("special_needs", format!("Child {n} has special needs")),
            ("foreign_child", format!("Child {n} is a foreign child")),
            (
                "final_in_2026",
                format!("Child {n} adoption became final in 2026"),
            ),
            (
                "final_before_2026",
                format!("Child {n} adoption became final before 2026"),
            ),
            (
                "shared_credit_limit",
                format!("Child {n} divided Form 8839 line 2 limit (<= $17,670)"),
            ),
            (
                "shared_exclusion_limit",
                format!("Child {n} divided Form 8839 line 19 limit (<= $17,670)"),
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
                "expenses_paid_2025",
                format!("Child {n} qualified expenses paid in 2025"),
            ),
            (
                "expenses_paid_2026",
                format!("Child {n} qualified expenses paid in 2026"),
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
                format!("Child {n} pre-2026 foreign employer adoption benefits"),
            ),
        ] {
            g.register_input(format!("{p}.{suffix}"), label);
        }
    }

    // Part III per-child lines 19..24 and aggregate 23, 25..27
    for idx in 0..MAX_CHILDREN {
        let p = format!("us.f8839.child.{idx}");
        let deps = vec![
            format!("{p}.shared_exclusion_limit"),
            format!("{p}.l20"),
            format!("{p}.l22"),
            format!("{p}.special_needs"),
            format!("{p}.final_in_2026"),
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
            "$17,670 maximum employer-provided adoption benefit exclusion per child",
            CITE,
            &dep_refs,
            move |c| {
                let active = child_part3_active(c, idx);
                let cap = Phase6Params::load().f8839.max_exclusion_per_child;
                let s = c.get(&format!("us.f8839.child.{idx}.shared_exclusion_limit"));
                let shared_opt = if s.is_absent() {
                    None
                } else {
                    Some(s.as_money().unwrap_or(cap).cents())
                };
                Money::from_cents(compute_f8839_child_cap(active, cap.cents(), shared_opt))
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
        let fin_prev = format!("{p}.final_before_2026");
        let fin_2026 = format!("{p}.final_in_2026");
        let foreign_id = format!("{p}.foreign_child");
        let sn_id = format!("{p}.special_needs");
        let prior_for_id = format!("{p}.prior_year_foreign_benefits");
        money(
            g,
            &format!("{p}.l24"),
            &format!("Form 8839 child {} line 24: Excludable limit", idx + 1),
            "Smaller of line 21 or line 22 (or line 21 for special-needs 2026 final under written plan)",
            CITE,
            &[
                &l21_id,
                &fin_prev,
                &fin_2026,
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
                        "Exclusion of Prior Year Foreign Adoption Benefits Worksheet is outside TY2026 Form 8839 core scope",
                        vec![format!("{p}.prior_year_foreign_benefits")],
                        Some(CITE.into()),
                    );
                    return Money::ZERO;
                }
                let l22 = child_l22_amount(c, idx);
                let l21 = c.get_money(&format!("{p}.l21"));
                let sn = c.get_bool(&format!("{p}.special_needs"));
                let final_2026 = c.get_bool(&format!("{p}.final_in_2026"));
                let foreign = c.get_bool(&format!("{p}.foreign_child"));
                let has_plan = c
                    .get("us.f8839.employer_has_qualified_plan")
                    .as_bool()
                    .unwrap_or(l22 > Money::ZERO);

                let mfs = mfs_disallowed(c);
                if mfs && l22 > Money::ZERO {
                    c.emit_error(
                        "Married filing separately taxpayers generally cannot exclude employer-provided adoption benefits unless considered unmarried under § 23(f)(1)",
                        vec!["us.filing_status".into(), format!("{p}.l22")],
                        Some(CITE.into()),
                    );
                }
                Money::from_cents(compute_f8839_child_l24_exclusion_limit(
                    l21.cents(),
                    l22.cents(),
                    sn,
                    final_2026,
                    c.get_bool(&format!("{p}.final_before_2026")),
                    foreign,
                    has_plan,
                    mfs,
                    c.get_bool("us.f8839.scorp_over_2pct_owner"),
                ))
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

    // Part III MAGI (acyclic pre-l1f worksheet; excludes l1z, l11b, sch1.l5, sch1.l8p, l6b, sch1.l20, sch1.l21)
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
            "us.f1040.l1e",
            "us.f1040.l1g",
            "us.f1040.l1h",
            "us.f8839.l23",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.l7a",
            "us.sch1.l1",
            "us.sch1.l2a",
            "us.sch1.l3",
            "us.sch1.l4",
            "us.sch1.l7",
            "us.sch1.l8o",
            "us.sch1.l8z",
            "us.sch1.l11",
            "us.sch1.l13",
            "us.sch1.l15",
            "us.sch1.l17",
            "us.sch1.l18",
            "us.sch1.l19a",
            "us.sch1.l24z",
            "us.f8839.foreign_magi_addback",
        ],
        |c| {
            let pre_l1f_wages = c.get_money("us.f1040.l1a")
                + c.get_money("us.f1040.l1b")
                + c.get_money("us.f1040.l1c")
                + c.get_money("us.f1040.l1d")
                + c.get_money("us.f1040.l1e")
                + c.get_money("us.f1040.l1g")
                + c.get_money("us.f1040.l1h");
            let inc = pre_l1f_wages
                + c.get_money("us.f8839.l23")
                + c.get_money("us.f1040.l2b")
                + c.get_money("us.f1040.l3b")
                + c.get_money("us.f1040.l4b")
                + c.get_money("us.f1040.l5b")
                + c.get_money("us.f1040.l7a")
                + c.get_money("us.sch1.l1")
                + c.get_money("us.sch1.l2a")
                + c.get_money("us.sch1.l3")
                + c.get_money("us.sch1.l4")
                + c.get_money("us.sch1.l7")
                + c.get_money("us.sch1.l8o")
                + c.get_money("us.sch1.l8z");
            let adj = c.get_money("us.sch1.l11")
                + c.get_money("us.sch1.l13")
                + c.get_money("us.sch1.l15")
                + c.get_money("us.sch1.l17")
                + c.get_money("us.sch1.l18")
                + c.get_money("us.sch1.l19a")
                + c.get_money("us.sch1.l24z");
            (inc - adj + c.get_money("us.f8839.foreign_magi_addback").non_negative()).non_negative()
        },
    )?;

    money(
        g,
        "us.f8839.l26",
        "Form 8839 line 26: Part III excess MAGI",
        "max(0, line 25 - $265,080)",
        CITE,
        &["us.f8839.l25"],
        |c| {
            Money::from_cents(compute_f8839_excess_magi(
                c.get_money("us.f8839.l25").cents(),
                Phase6Params::load().f8839.magi_phaseout_start.cents(),
            ))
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
            let r = compute_f8839_phaseout_rate(
                c.get_money("us.f8839.l26").cents(),
                Phase6Params::load().f8839.magi_phaseout_span.cents(),
            );
            Value::Rate(from_exact(r))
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
                Money::from_cents(compute_f8839_child_phaseout_reduction(
                    c.get_money(&format!("us.f8839.child.{idx}.l24")).cents(),
                    exact_rate(c.get_rate("us.f8839.l27").unwrap_or(Rate::ZERO)),
                ))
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

    super::sum(
        g,
        "us.f8839.l30",
        "Form 8839 line 30: Total excluded adoption benefits",
        "Sum of child lines 29",
        CITE,
        &[
            "us.f8839.child.0.l29",
            "us.f8839.child.1.l29",
            "us.f8839.child.2.l29",
        ],
    )?;

    // Signed line 31 (preserve negative value when l30 > l23 -> subtracted on Form 1040 line 1f)
    money_exact(
        g,
        "us.f8839.l31",
        "Form 8839 line 31: Taxable employer-provided adoption benefits",
        "line 23 - line 30 (signed; flows to Form 1040 line 1f)",
        CITE,
        &["us.f8839.l23", "us.f8839.l30"],
        |c| {
            Money::from_cents(compute_f8839_taxable_benefits_l31(
                c.get_money("us.f8839.l23").cents(),
                c.get_money("us.f8839.l30").cents(),
            ))
        },
    )?;

    // Leaf boundary check for circular MAGI / Form 8829 items when Part III is active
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
                    "Simultaneous Form 8839 Part III employer adoption benefits with Schedule E passive loss, Social Security benefits, Form 461, IRA deduction, or Form 8829 home office requires simultaneous MAGI computation (outside TY2026 core scope)",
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
            format!("{p}.expenses_paid_2025"),
            format!("{p}.expenses_paid_2026"),
            format!("{p}.expenses_paid_prior_foreign"),
            format!("{p}.special_needs"),
            format!("{p}.foreign_child"),
            format!("{p}.final_in_2026"),
            format!("{p}.final_before_2026"),
        ];
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        money(
            g,
            &format!("{p}.l2"),
            &format!("Form 8839 child {} line 2: Maximum credit", idx + 1),
            "$17,670 maximum adoption credit per child",
            CITE,
            &dep_refs,
            move |c| {
                let max_c = Phase6Params::load().f8839.max_credit_per_child;
                let active = child_part2_active(c, idx, max_c);
                let s = c.get(&format!("us.f8839.child.{idx}.shared_credit_limit"));
                let shared_opt = if s.is_absent() {
                    None
                } else {
                    Some(s.as_money().unwrap_or(max_c).cents())
                };
                Money::from_cents(compute_f8839_child_cap(active, max_c.cents(), shared_opt))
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
            "Qualified adoption expenses eligible for 2026 credit",
            CITE,
            &dep_refs,
            move |c| {
                let max_c = Phase6Params::load().f8839.max_credit_per_child;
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
            "us.f8839.foreign_magi_addback",
            "us.f8839.more_than_three_children",
        ],
        |c| {
            if c.get_bool("us.f8839.more_than_three_children") {
                c.emit_unsupported(
                    "Claiming Form 8839 for more than three eligible children requires multi-form attachment (outside TY2026 core scope)",
                    vec!["us.f8839.more_than_three_children".into()],
                    Some(CITE.into()),
                );
            }
            (c.get_money("us.f1040.l11b") + c.get_money("us.f8839.foreign_magi_addback"))
                .non_negative()
        },
    )?;

    money(
        g,
        "us.f8839.l8",
        "Form 8839 line 8: Part II excess MAGI",
        "max(0, line 7 - $265,080)",
        CITE,
        &["us.f8839.l7"],
        |c| {
            Money::from_cents(compute_f8839_excess_magi(
                c.get_money("us.f8839.l7").cents(),
                Phase6Params::load().f8839.magi_phaseout_start.cents(),
            ))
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
            let r = compute_f8839_phaseout_rate(
                c.get_money("us.f8839.l8").cents(),
                Phase6Params::load().f8839.magi_phaseout_span.cents(),
            );
            Value::Rate(from_exact(r))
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
                Money::from_cents(compute_f8839_child_phaseout_reduction(
                    c.get_money(&format!("us.f8839.child.{idx}.l6")).cents(),
                    exact_rate(c.get_rate("us.f8839.l9").unwrap_or(Rate::ZERO)),
                ))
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
            "min(line 11a, $5,120)",
            CITE,
            &[&l11a_id],
            move |c| {
                Money::from_cents(compute_f8839_child_refundable_cap(
                    c.get_money(&format!("us.f8839.child.{idx}.l11a")).cents(),
                    Phase6Params::load().f8839.refundable_cap_per_child.cents(),
                ))
            },
        )?;
    }

    super::sum(
        g,
        "us.f8839.l11c",
        "Form 8839 line 11c: Sum of refundable per-child credits",
        "Sum of child lines 11b",
        CITE,
        &[
            "us.f8839.child.0.l11b",
            "us.f8839.child.1.l11b",
            "us.f8839.child.2.l11b",
        ],
    )?;

    super::sum(
        g,
        "us.f8839.l12",
        "Form 8839 line 12: Total current-year credit after MAGI",
        "Sum of child lines 11a",
        CITE,
        &[
            "us.f8839.child.0.l11a",
            "us.f8839.child.1.l11a",
            "us.f8839.child.2.l11a",
        ],
    )?;

    copy(g, "us.f8839.l13", "us.f8839.l11c", CITE)?;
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
        "Prior-year unused nonrefundable adoption credit carryforward (remains nonrefundable)",
        CITE,
        &[
            "us.f8839.l15_input",
            "us.f8839.cf_2021",
            "us.f8839.cf_2022",
            "us.f8839.cf_2023",
            "us.f8839.cf_2024",
            "us.f8839.cf_2025",
        ],
        carryforward_total_l15,
    )?;

    super::sum(
        g,
        "us.f8839.l16",
        "Form 8839 line 16: Total nonrefundable adoption credit available",
        "line 14 + line 15",
        CITE,
        &["us.f8839.l14", "us.f8839.l15"],
    )?;

    // Credit Limit Worksheet (i8839 p. 9; acyclic because sch8812.l13 excludes sch3.l6c and l17 excludes sch3.l5a)
    money(
        g,
        "us.f8839.l17",
        "Form 8839 line 17: Credit limit",
        "Credit Limit Worksheet line 5: min(line 16, max(0, 1040.l18 - (1040.l19 + sch3.{1,2,3,4,6d,6l})))",
        CITE,
        &[
            "us.f8839.l16",
            "us.f1040.l18",
            "us.f1040.l19",
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l3",
            "us.sch3.l4",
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
                    "Form 8839 nonrefundable credit combined with Schedule 8812 child/dependent credit requires Credit Limit Worksheet B (outside TY2026 core scope)",
                    vec!["us.f8839.l16".into(), "us.sch8812.l8".into()],
                    Some(CITE.into()),
                );
            }
            let prior = c.get_money("us.f1040.l19")
                + c.get_money("us.sch3.l1")
                + c.get_money("us.sch3.l2")
                + c.get_money("us.sch3.l3")
                + c.get_money("us.sch3.l4")
                + c.get_money("us.sch3.l6d")
                + c.get_money("us.sch3.l6l");
            Money::from_cents(compute_f8839_credit_limit_l17(
                l16.cents(),
                c.get_money("us.f1040.l18").cents(),
                prior.cents(),
            ))
        },
    )?;

    super::minimum(
        g,
        "us.f8839.l18a",
        "Form 8839 line 18a: Nonrefundable adoption credit",
        CITE,
        "us.f8839.l16",
        "us.f8839.l17",
    )?;

    money(
        g,
        "us.f8839.l18b",
        "Form 8839 line 18b: Nonrefundable credit carryforward to 2027",
        "Unused credit carryforward to 2027 (drops expiring 2021 bucket unused after 5 years)",
        CITE,
        &["us.f8839.l16", "us.f8839.l18a", "us.f8839.cf_2021"],
        |c| {
            Money::from_cents(compute_f8839_carryforward_l18b(
                c.get_money("us.f8839.l16").cents(),
                c.get_money("us.f8839.l18a").cents(),
                c.get_money("us.f8839.cf_2021").cents(),
            ))
        },
    )?;

    // Schedule 3-A minimal check lines (`irs.dft.f1040s3a.2026`, `8 U.S.C. § 1611`)
    money(
        g,
        "us.sch3a.l2",
        "Schedule 3-A line 2: Selected refundable credits (l32a - l31)",
        "Sum of EIC (l27a), ACTC (l28), AOTC (l29), and refundable adoption credit (l30)",
        CITE_3A,
        &[
            "us.f1040.l27a",
            "us.f1040.l28",
            "us.f1040.l29",
            "us.f1040.l30",
        ],
        |c| {
            c.get_money("us.f1040.l27a")
                + c.get_money("us.f1040.l28")
                + c.get_money("us.f1040.l29")
                + c.get_money("us.f1040.l30")
        },
    )?;

    money(
        g,
        "us.sch3a.l6",
        "Schedule 3-A line 6: Federal public benefit",
        "max(0, (l32a - l31) - l24) when claiming EIC/ACTC/AOTC/refundable adoption credit",
        CITE_3A,
        &["us.sch3a.l2", "us.f1040.l24", "us.f8839.l13"],
        |c| {
            Money::from_cents(compute_sch3a_public_benefit_from_l2(
                c.get_money("us.sch3a.l2").cents(),
                c.get_money("us.f1040.l24").cents(),
            ))
        },
    )?;

    bool_node(
        g,
        "us.sch3a.required",
        "Schedule 3-A required",
        "True when claiming refundable EIC, ACTC, AOTC, or refundable adoption credit",
        CITE_3A,
        &["us.sch3a.l2"],
        |c| c.get_money("us.sch3a.l2") > Money::ZERO,
    )?;

    money(
        g,
        "us.sch3a.l8",
        "Schedule 3-A line 8: Disallowed federal public benefit (`1040 l32b`)",
        "Zero when U.S. citizen / national / qualified alien verified (else emits Schedule 3-A notice)",
        CITE_3A,
        &[
            "us.f8839.l13",
            "us.sch3a.l6",
            "us.sch3a.want_benefit",
            "us.sch3a.ssn_citizenship_verified",
        ],
        |c| {
            let adoption_ref = c.get_money("us.f8839.l13") > Money::ZERO;
            let benefit = c.get_money("us.sch3a.l6");
            if adoption_ref && benefit > Money::ZERO {
                if c.get("us.sch3a.want_benefit").as_bool() == Some(false) {
                    return benefit;
                }
                if c.get("us.sch3a.ssn_citizenship_verified").as_bool() == Some(false) {
                    c.emit_unsupported(
                        "Schedule 3-A line 8: Unverified citizenship/qualified-alien eligibility reduces refunded federal public benefit on Form 1040 line 32b (8 U.S.C. § 1611)",
                        vec!["us.sch3a.ssn_citizenship_verified".into()],
                        Some(CITE_3A.into()),
                    );
                    return benefit;
                }
            }
            Money::ZERO
        },
    )?;

    Ok(())
}
