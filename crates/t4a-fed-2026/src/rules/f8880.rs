//! Form 8880 — Credit for Qualified Retirement Savings Contributions (`Notice 2025-67`,
//! `P.L. 119-21 § 70116`, `IRC § 25B`).

use super::document_fields::{W2_ELECTIVE_DEFERRAL_CODES, iter_w2_box12_slots};
use super::{doc_owner_matches, money, status};
use crate::Params;
use t4a_graph::{Date, EvalContext, Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money};
use t4a_tax_kernel::credits_retirement::{
    SaversTierKernel, compute_f8880_credit, compute_f8880_person_contributions,
};

fn savers_tiers(p: &Params, fs: FilingStatus) -> Vec<SaversTierKernel> {
    let tiers = match fs {
        FilingStatus::Mfj => &p.savers_credit.tiers_mfj,
        FilingStatus::Hoh => &p.savers_credit.tiers_hoh,
        FilingStatus::Single | FilingStatus::Mfs | FilingStatus::Qss => {
            &p.savers_credit.tiers_other
        }
    };
    tiers
        .iter()
        .map(|t| SaversTierKernel {
            max_agi_cents: t.max_agi.cents(),
            rate: ExactRate {
                num: t.rate.numerator(),
                den: t.rate.denominator(),
            },
        })
        .collect()
}

const CITE: &str = "irs.n-25-67.2025, pp. 3-4; congress.pl119-21.2025 § 70116, pp. 96-97; congress.usc26.2026 § 25B; irs.f8880.2025";
const MAX_BIRTH_DATE: Date = Date::new(2009, 1, 1);

fn saver_elective_deferrals(c: &EvalContext, person: &str) -> Money {
    let mut total = Money::ZERO;
    for (_id, doc_prefix, slot_prefix, code) in iter_w2_box12_slots(c) {
        if !W2_ELECTIVE_DEFERRAL_CODES.contains(&code.as_str()) {
            continue;
        }
        if !doc_owner_matches(c, &doc_prefix, person) {
            continue;
        }
        let saver_key = format!("{slot_prefix}.saver_eligible_amount");
        let amt = c
            .get(&saver_key)
            .as_money()
            .unwrap_or_else(|| c.get_money(&format!("{slot_prefix}.amount")));
        total += amt.non_negative();
    }
    total
}

fn eligible_for_savers_credit(c: &EvalContext, person: &str) -> bool {
    let Some(dob) = c.get_date(&format!("us.{person}.dob")) else {
        return false;
    };
    if dob > MAX_BIRTH_DATE {
        return false;
    }
    if c.get_bool(&format!("us.{person}.can_be_claimed_as_dependent"))
        || c.get_bool(&format!("us.{person}.is_full_time_student"))
        || c.get_bool(&format!("us.{person}.is_student_5_months"))
    {
        return false;
    }
    true
}

fn person_able_contrib(c: &EvalContext, person: &str) -> Money {
    let mut sum = Money::ZERO;
    for suffix in [
        "able_contrib",
        "able_contributions",
        "able_contrib_2026",
        "able_contrib_2025",
    ] {
        sum += c.get_money(&format!("us.{person}.{suffix}")).non_negative();
    }
    sum
}

fn net_qualified_contrib(c: &EvalContext, person: &str, col: &str) -> Money {
    let eligible = eligible_for_savers_credit(c, person);
    let ira_direct = c
        .get(&format!("us.f8880.l1.{col}"))
        .as_money()
        .unwrap_or_else(|| {
            c.get_money(&format!("us.ira.{person}.traditional_contribution"))
                + c.get_money(&format!("us.ira.{person}.traditional"))
                + c.get_money(&format!("us.ira.{person}.contributions"))
                + c.get_money(&format!("us.ira_contributions.{person}"))
                + c.get_money(&format!("us.ira.{person}.roth_contribution"))
                + c.get_money(&format!("us.ira.{person}.roth"))
                + person_able_contrib(c, person)
        });
    let plan_direct = c
        .get(&format!("us.f8880.l2.{col}"))
        .as_money()
        .unwrap_or_else(|| saver_elective_deferrals(c, person));
    let dist = c.get_money(&format!("us.{person}.saver_distributions"));
    Money::from_cents(compute_f8880_person_contributions(
        eligible,
        ira_direct.cents(),
        plan_direct.cents(),
        dist.cents(),
        Params::load()
            .savers_credit
            .max_contribution_per_person
            .cents(),
    ))
}

/// Registers Form 8880 Saver's Credit (`us.f8880.l12 -> us.sch3.l4`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.f8880.l1.a",
            "Form 8880 line 1(a) taxpayer IRA/ABLE contributions",
        ),
        (
            "us.f8880.l1.b",
            "Form 8880 line 1(b) spouse IRA/ABLE contributions",
        ),
        (
            "us.f8880.l2.a",
            "Form 8880 line 2(a) taxpayer retirement plan deferrals",
        ),
        (
            "us.f8880.l2.b",
            "Form 8880 line 2(b) spouse retirement plan deferrals",
        ),
        (
            "us.taxpayer.able_contrib",
            "Taxpayer ABLE account contributions (§ 25B)",
        ),
        (
            "us.taxpayer.able_contributions",
            "Taxpayer ABLE contributions",
        ),
        (
            "us.taxpayer.able_contrib_2026",
            "Taxpayer 2026 ABLE contributions",
        ),
        (
            "us.taxpayer.able_contrib_2025",
            "Taxpayer 2025 ABLE contributions",
        ),
        (
            "us.spouse.able_contrib",
            "Spouse ABLE account contributions (§ 25B)",
        ),
        ("us.spouse.able_contributions", "Spouse ABLE contributions"),
        (
            "us.spouse.able_contrib_2026",
            "Spouse 2026 ABLE contributions",
        ),
        (
            "us.spouse.able_contrib_2025",
            "Spouse 2025 ABLE contributions",
        ),
        (
            "us.taxpayer.saver_distributions",
            "Taxpayer testing-period retirement distributions",
        ),
        (
            "us.spouse.saver_distributions",
            "Spouse testing-period retirement distributions",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    let common_deps = &[
        "us.filing_status",
        "us.f1040.l11b",
        "us.taxpayer.dob",
        "us.taxpayer.can_be_claimed_as_dependent",
        "us.taxpayer.is_full_time_student",
        "us.taxpayer.is_student_5_months",
        "us.spouse.dob",
        "us.spouse.can_be_claimed_as_dependent",
        "us.spouse.is_full_time_student",
        "us.spouse.is_student_5_months",
        "us.f8880.l1.a",
        "us.f8880.l1.b",
        "us.f8880.l2.a",
        "us.f8880.l2.b",
        "us.taxpayer.able_contrib",
        "us.taxpayer.able_contributions",
        "us.taxpayer.able_contrib_2026",
        "us.taxpayer.able_contrib_2025",
        "us.spouse.able_contrib",
        "us.spouse.able_contributions",
        "us.spouse.able_contrib_2026",
        "us.spouse.able_contrib_2025",
        "us.taxpayer.saver_distributions",
        "us.spouse.saver_distributions",
        "us.ira.taxpayer.traditional_contribution",
        "us.ira.taxpayer.traditional",
        "us.ira.taxpayer.contributions",
        "us.ira_contributions.taxpayer",
        "us.ira.taxpayer.roth_contribution",
        "us.ira.taxpayer.roth",
        "us.ira.spouse.traditional_contribution",
        "us.ira.spouse.traditional",
        "us.ira.spouse.contributions",
        "us.ira_contributions.spouse",
        "us.ira.spouse.roth_contribution",
        "us.ira.spouse.roth",
        "us.w2.*.owner",
        "us.w2.*.box12a.code",
        "us.w2.*.box12a.amount",
        "us.w2.*.box12a.saver_eligible_amount",
        "us.w2.*.box12b.code",
        "us.w2.*.box12b.amount",
        "us.w2.*.box12b.saver_eligible_amount",
        "us.w2.*.box12c.code",
        "us.w2.*.box12c.amount",
        "us.w2.*.box12c.saver_eligible_amount",
        "us.w2.*.box12d.code",
        "us.w2.*.box12d.amount",
        "us.w2.*.box12d.saver_eligible_amount",
        "us.w2.*.box12.*.code",
        "us.w2.*.box12.*.amount",
        "us.w2.*.box12.*.saver_eligible_amount",
    ];

    money(
        g,
        "us.f8880.l6.a",
        "Form 8880 line 6(a): Taxpayer capped qualifying contributions",
        "Up to $2,000 eligible IRA, retirement deferral, and ABLE contributions",
        CITE,
        common_deps,
        |c| net_qualified_contrib(c, "taxpayer", "a"),
    )?;

    money(
        g,
        "us.f8880.l6.b",
        "Form 8880 line 6(b): Spouse capped qualifying contributions",
        "Up to $2,000 for spouse on MFJ",
        CITE,
        common_deps,
        |c| {
            if status(c) == FilingStatus::Mfj {
                net_qualified_contrib(c, "spouse", "b")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "us.f8880.l7",
        "Form 8880 line 7: Total qualifying contributions",
        "Line 6(a) + line 6(b)",
        CITE,
        &["us.f8880.l6.a", "us.f8880.l6.b"],
        |c| c.get_money("us.f8880.l6.a") + c.get_money("us.f8880.l6.b"),
    )?;

    money(
        g,
        "us.f8880.l10",
        "Form 8880 line 10: Tentative Saver's Credit",
        "Qualifying contributions * applicable 2026 rate (50%, 20%, 10%, or 0%)",
        CITE,
        &["us.filing_status", "us.f1040.l11b", "us.f8880.l7"],
        |c| {
            let p = Params::load();
            let tiers = savers_tiers(p, status(c));
            let res = compute_f8880_credit(
                c.get_money("us.f8880.l7").cents(),
                0,
                c.get_money("us.f1040.l11b").cents(),
                0,
                0,
                &tiers,
            );
            Money::from_cents(res.l10_tentative_cents)
        },
    )?;

    money(
        g,
        "us.f8880.l11",
        "Form 8880 line 11: Tax liability limit",
        "Form 1040 line 18 minus Schedule 3 line 1 foreign tax credit",
        CITE,
        &["us.f1040.l18", "us.sch3.l1"],
        |c| {
            let res = compute_f8880_credit(
                0,
                0,
                0,
                c.get_money("us.f1040.l18").cents(),
                c.get_money("us.sch3.l1").cents(),
                &[],
            );
            Money::from_cents(res.l11_tax_limit_cents)
        },
    )?;

    money(
        g,
        "us.f8880.l12",
        "Form 8880 line 12: Credit for qualified retirement savings contributions",
        "min(line 10, line 11) (-> Schedule 3 line 4)",
        CITE,
        &["us.f8880.l10", "us.f8880.l11"],
        |c| c.get_money("us.f8880.l10").min(c.get_money("us.f8880.l11")),
    )?;

    Ok(())
}
