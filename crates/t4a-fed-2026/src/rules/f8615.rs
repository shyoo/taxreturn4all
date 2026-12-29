//! Form 8615 — Tax for Certain Children Who Have Unearned Income (`IRC § 1(g)`;
//! `Rev. Proc. 2025-32 § 4.02`; `irs.dft.f8615.2026`; `irs.dft.i8615.2026`).
//!
//! Replaces the blanket TY2026 Form 8615 `Unsupported` boundary with Parts I–III (`l1..l18`),
//! computing parent-rate kiddie tax stacking (including sibling proration on lines 12a–12b and
//! Form 8615 line 2 itemized directly-connected alternative) while preserving cited `Unsupported`
//! guards when parent return inputs are absent or QDCG / Schedule D / Form 2555 rate-group
//! computation applies.

use super::{anniversary_age_at_year_end, bool_node, money, node, person_death_date, status};
use crate::Phase7Params;
use crate::tax_computation::regular_tax;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::FilingStatus;
use t4a_money::{Money, Rate};
use t4a_tax_kernel::family_education::{
    compute_f8615_allocable_tax, compute_f8615_child_non_kiddie_income,
    compute_f8615_combined_taxable_income, compute_f8615_earned_income, compute_f8615_part1,
    compute_f8615_unearned_income, is_f8615_earned_at_most_half_support,
};

const CITE: &str = "irs.dft.f8615.2026, pp. 1-2; irs.dft.i8615.2026, pp. 1-7; irs.rp-25-32.2025 § 4.02, p. 12; congress.usc26.2026 § 1(g)";

fn parse_filing_status(s: &str) -> Option<FilingStatus> {
    match s.trim().to_ascii_lowercase().as_str() {
        "single" => Some(FilingStatus::Single),
        "mfj" => Some(FilingStatus::Mfj),
        "mfs" => Some(FilingStatus::Mfs),
        "hoh" => Some(FilingStatus::Hoh),
        "qss" => Some(FilingStatus::Qss),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct F8615Eval {
    required: bool,
    l1: Money,
    l2: Money,
    l3: Money,
    l4: Money,
    l5: Money,
    l6: Money,
    l7: Money,
    l8: Money,
    l9: Money,
    l10: Money,
    l11: Money,
    l12a: Money,
    l12b: Rate,
    l13: Money,
    l14: Money,
    l15: Money,
    l16: Money,
    l17: Money,
    l18: Money,
}

impl Default for F8615Eval {
    fn default() -> Self {
        Self {
            required: false,
            l1: Money::ZERO,
            l2: Money::ZERO,
            l3: Money::ZERO,
            l4: Money::ZERO,
            l5: Money::ZERO,
            l6: Money::ZERO,
            l7: Money::ZERO,
            l8: Money::ZERO,
            l9: Money::ZERO,
            l10: Money::ZERO,
            l11: Money::ZERO,
            l12a: Money::ZERO,
            l12b: Rate::ZERO,
            l13: Money::ZERO,
            l14: Money::ZERO,
            l15: Money::ZERO,
            l16: Money::ZERO,
            l17: Money::ZERO,
            l18: Money::ZERO,
        }
    }
}

fn eval_f8615(c: &EvalContext, emit_diags: bool) -> F8615Eval {
    let p7 = &Phase7Params::load().f8615;
    let fs = status(c);
    let earned = Money::from_cents(compute_f8615_earned_income(
        c.get_money("us.f1040.l1z").cents(),
        c.get_money("us.schc.total_net_profit").cents(),
    ));

    let explicit_unearned = c.get("us.f8615.unearned_input").as_money();
    let unearned = explicit_unearned
        .unwrap_or_else(|| {
            Money::from_cents(compute_f8615_unearned_income(
                c.get_money("us.f1040.l9").cents(),
                c.get_money("us.f2555.excluded_income").cents(),
                earned.cents(),
                c.get_money("us.sch1.l18").cents(),
            ))
        })
        .non_negative();

    let age_qualifies = if c.get_bool("us.f8615.force_apply") {
        true
    } else if fs == FilingStatus::Mfj || c.get_bool("us.f8615.both_parents_deceased") {
        false
    } else if let Some(dob) = c.get_date("us.taxpayer.dob") {
        let age = anniversary_age_at_year_end(dob, person_death_date(c, "taxpayer"));
        let student = c.get_bool("us.taxpayer.is_full_time_student")
            || c.get_bool("us.taxpayer.is_student_5_months");
        if age < 18 {
            true
        } else if age == 18 || (student && age < 24) {
            if let Some(under_half) = c
                .get("us.taxpayer.earned_income_under_half_support")
                .as_bool()
            {
                under_half
            } else if let Some(support) = c.get("us.f8615.total_support").as_money() {
                is_f8615_earned_at_most_half_support(earned.cents(), support.cents())
            } else {
                earned <= unearned
            }
        } else {
            false
        }
    } else {
        false
    };

    let required = (c.get_bool("us.f8615.force_apply")
        || (unearned > p7.unearned_threshold && age_qualifies))
        && fs != FilingStatus::Mfj
        && !c.get_bool("us.f8615.both_parents_deceased");

    if !required {
        return F8615Eval::default();
    }

    let p1 = compute_f8615_part1(
        unearned.cents(),
        c.get_bool("us.f1040.itemizes"),
        c.get_money("us.f8615.directly_connected_itemized").cents(),
        c.get_money("us.f1040.l15").cents(),
        p7.unearned_threshold.cents(),
        p7.dep_min_std_deduction.cents(),
    );
    let l1 = Money::from_cents(p1.l1_cents);
    let l2 = Money::from_cents(p1.l2_cents);
    let l3 = Money::from_cents(p1.l3_cents);
    let l4 = Money::from_cents(p1.l4_cents);
    let l5 = Money::from_cents(p1.l5_cents);

    if l5 <= Money::ZERO {
        return F8615Eval {
            required: true,
            l1,
            l2,
            l3,
            l4,
            l5,
            ..F8615Eval::default()
        };
    }

    let parent_ti_opt = c.get("us.f8615.parent_taxable_income").as_money();
    let parent_fs_opt = c
        .get_str("us.f8615.parent_filing_status")
        .and_then(parse_filing_status);

    let has_pref = c.get_money("us.f8615.parent_qdcg") > Money::ZERO
        || c.get_money("us.f1040.l3a") > Money::ZERO
        || c.get_money("us.f1040.l7a") > Money::ZERO
        || c.get_bool("us.f2555.filed");

    if emit_diags {
        if parent_ti_opt.is_none() || parent_fs_opt.is_none() {
            c.emit_unsupported(
                "Form 8615 (Kiddie Tax on child's unearned income > $2,700) requires parent taxable income and filing status",
                vec![
                    "us.f8615.parent_taxable_income".into(),
                    "us.f8615.parent_filing_status".into(),
                ],
                Some(CITE.into()),
            );
        } else if has_pref {
            c.emit_unsupported(
                "Form 8615 with qualified dividends, capital gains, or Form 2555 rate-group computation is outside TY2026 core scope",
                vec!["us.f8615.parent_qdcg".into()],
                Some(CITE.into()),
            );
        }
    }

    let l17 = regular_tax(fs, l4);
    let (Some(parent_ti_raw), Some(parent_fs)) = (parent_ti_opt, parent_fs_opt) else {
        return F8615Eval {
            required: true,
            l1,
            l2,
            l3,
            l4,
            l5,
            l17,
            l18: l17,
            ..F8615Eval::default()
        };
    };

    let l6 = parent_ti_raw.non_negative();
    let l7 = c.get_money("us.f8615.sibling_line5_total").non_negative();
    let l8 = Money::from_cents(compute_f8615_combined_taxable_income(
        l5.cents(),
        l6.cents(),
        l7.cents(),
    ));
    let l9 = regular_tax(parent_fs, l8);
    let l10 = c
        .get("us.f8615.parent_regular_tax_override")
        .as_money()
        .map(Money::non_negative)
        .unwrap_or_else(|| regular_tax(parent_fs, l6));
    let l14 = Money::from_cents(compute_f8615_child_non_kiddie_income(
        l4.cents(),
        l5.cents(),
    ));
    let l15 = regular_tax(fs, l14);
    let alloc = compute_f8615_allocable_tax(
        l5.cents(),
        l7.cents(),
        l9.cents(),
        l10.cents(),
        l15.cents(),
        l17.cents(),
    );
    let l11 = Money::from_cents(alloc.l11_cents);
    let l12a = Money::from_cents(alloc.l12a_cents);
    let l12b = Rate::new(alloc.l12b_ratio.num, alloc.l12b_ratio.den);
    let l13 = Money::from_cents(alloc.l13_cents);
    let l16 = Money::from_cents(alloc.l16_cents);
    let l18 = Money::from_cents(alloc.l18_cents);

    F8615Eval {
        required: true,
        l1,
        l2,
        l3,
        l4,
        l5,
        l6,
        l7,
        l8,
        l9,
        l10,
        l11,
        l12a,
        l12b,
        l13,
        l14,
        l15,
        l16,
        l17,
        l18,
    }
}

/// Registers Form 8615 inputs and derived nodes (`us.f8615.*`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (id, label) in [
        (
            "us.f8615.force_apply",
            "Explicitly apply Form 8615 computation",
        ),
        (
            "us.f8615.both_parents_deceased",
            "Both parents deceased before end of 2026 (Form 8615 inapplicable)",
        ),
        (
            "us.f8615.unearned_input",
            "Override Form 8615 line 1 child unearned income",
        ),
        (
            "us.f8615.total_support",
            "Child's total support for 2026 (IRC § 1(g)(2)(A) half-support test)",
        ),
        (
            "us.f8615.directly_connected_itemized",
            "Itemized deductions directly connected with unearned income (Form 8615 line 2)",
        ),
        (
            "us.f8615.parent_taxable_income",
            "Parent's taxable income from Form 1040 line 15 (Form 8615 line 6)",
        ),
        (
            "us.f8615.parent_filing_status",
            "Parent's filing status (single / mfj / mfs / hoh / qss)",
        ),
        (
            "us.f8615.parent_regular_tax_override",
            "Optional override for parent's regular tax (Form 8615 line 10)",
        ),
        (
            "us.f8615.parent_qdcg",
            "Parent's qualified dividends and net capital gains (triggers QDCG Form 8615 boundary)",
        ),
        (
            "us.f8615.sibling_line5_total",
            "Sum of Form 8615 line 5 from all other children of the parent (Form 8615 line 7)",
        ),
    ] {
        g.register_input(id, label);
    }

    let deps = [
        "us.filing_status",
        "us.taxpayer.dob",
        "us.taxpayer.date_of_death",
        "us.taxpayer.is_full_time_student",
        "us.taxpayer.is_student_5_months",
        "us.taxpayer.earned_income_under_half_support",
        "us.f1040.l1z",
        "us.schc.total_net_profit",
        "us.f1040.l9",
        "us.f1040.l3a",
        "us.f1040.l7a",
        "us.f1040.l15",
        "us.sch1.l18",
        "us.f1040.itemizes",
        "us.f2555.filed",
        "us.f2555.excluded_income",
        "us.f8615.force_apply",
        "us.f8615.both_parents_deceased",
        "us.f8615.unearned_input",
        "us.f8615.total_support",
        "us.f8615.directly_connected_itemized",
        "us.f8615.parent_taxable_income",
        "us.f8615.parent_filing_status",
        "us.f8615.parent_regular_tax_override",
        "us.f8615.parent_qdcg",
        "us.f8615.sibling_line5_total",
    ];

    bool_node(
        g,
        "us.f8615.required",
        "Form 8615 filing required",
        "True when child meets IRC § 1(g) age/support and > $2,700 unearned income criteria",
        CITE,
        &deps,
        |c| eval_f8615(c, false).required,
    )?;

    bool_node(
        g,
        "us.f8615.active",
        "Form 8615 computation active (line 5 > $0)",
        "True when Form 8615 is required and line 5 net unearned income > $0",
        CITE,
        &deps,
        |c| {
            let e = eval_f8615(c, false);
            e.required && e.l5 > Money::ZERO
        },
    )?;

    macro_rules! f8615_line {
        ($id:expr, $title:expr, $desc:expr, $field:ident, $emit:expr) => {
            money(g, $id, $title, $desc, CITE, &deps, |c| {
                eval_f8615(c, $emit).$field
            })?;
        };
    }

    f8615_line!(
        "us.f8615.l1",
        "Form 8615 line 1: Child's unearned income",
        "Child's 2026 unearned income",
        l1,
        false
    );
    f8615_line!(
        "us.f8615.l2",
        "Form 8615 line 2: Exemption deduction",
        "$2,700 (or $1,350 + directly connected itemized if larger)",
        l2,
        false
    );
    f8615_line!(
        "us.f8615.l3",
        "Form 8615 line 3",
        "max(0, line 1 - line 2)",
        l3,
        false
    );
    f8615_line!(
        "us.f8615.l4",
        "Form 8615 line 4: Child's taxable income",
        "From Form 1040 line 15",
        l4,
        false
    );
    f8615_line!(
        "us.f8615.l5",
        "Form 8615 line 5: Net unearned income",
        "min(line 3, line 4)",
        l5,
        false
    );
    f8615_line!(
        "us.f8615.l6",
        "Form 8615 line 6: Parent's taxable income",
        "Parent's Form 1040 line 15",
        l6,
        false
    );
    f8615_line!(
        "us.f8615.l7",
        "Form 8615 line 7: Siblings' net unearned income",
        "Total Form 8615 line 5 of other children",
        l7,
        false
    );
    f8615_line!(
        "us.f8615.l8",
        "Form 8615 line 8: Combined taxable income",
        "Lines 5 + 6 + 7",
        l8,
        false
    );
    f8615_line!(
        "us.f8615.l9",
        "Form 8615 line 9: Tax on line 8 at parent's rates",
        "Parent tax schedule applied to line 8",
        l9,
        false
    );
    f8615_line!(
        "us.f8615.l10",
        "Form 8615 line 10: Parent's tax",
        "Parent's Form 1040 regular tax",
        l10,
        false
    );
    f8615_line!(
        "us.f8615.l11",
        "Form 8615 line 11: Tentative kiddie tax increment",
        "max(0, line 9 - line 10)",
        l11,
        false
    );
    f8615_line!(
        "us.f8615.l12a",
        "Form 8615 line 12a",
        "Line 5 + line 7",
        l12a,
        false
    );

    node(
        g,
        "us.f8615.l12b",
        "Form 8615 line 12b: Allocation decimal",
        "line 5 / line 12a (rounded to 4 decimals)",
        CITE,
        &deps,
        |c| Value::Rate(eval_f8615(c, false).l12b),
    )?;

    f8615_line!(
        "us.f8615.l13",
        "Form 8615 line 13: Parent tax allocable to child",
        "line 11 * line 12b",
        l13,
        false
    );
    f8615_line!(
        "us.f8615.l14",
        "Form 8615 line 14",
        "max(0, line 4 - line 5)",
        l14,
        false
    );
    f8615_line!(
        "us.f8615.l15",
        "Form 8615 line 15: Tax on child's non-kiddie income",
        "Child tax schedule on line 14",
        l15,
        false
    );
    f8615_line!(
        "us.f8615.l16",
        "Form 8615 line 16",
        "Line 13 + line 15",
        l16,
        false
    );
    f8615_line!(
        "us.f8615.l17",
        "Form 8615 line 17: Tax on child's total taxable income",
        "Child tax schedule on line 4",
        l17,
        false
    );
    f8615_line!(
        "us.f8615.l18",
        "Form 8615 line 18: Final tax (-> Form 1040 line 16)",
        "max(line 16, line 17)",
        l18,
        true
    );

    Ok(())
}
