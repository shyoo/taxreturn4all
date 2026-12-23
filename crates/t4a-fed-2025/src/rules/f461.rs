//! Form 461 — Limitation on Business Losses (`IRC § 461(l)`, TY2025).
//!
//! Parameters from `irs.rp-24-40.2024 § 2.32, p. 17`:
//! `$313,000` (`$626,000` MFJ) excess business loss threshold; `$156,500` single-line trigger.
//! Disallowed excess business loss flows to `Schedule 1 line 8p` and carries over to TY2026 as NOL.

use super::{money, node, status, sum};
use crate::{Batch3Params, FilingStatus};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::Money;

const CITE: &str = "irs.rp-24-40.2024 § 2.32, p. 17; irs.f1040s1.2025, Line 8p; IRC § 461(l)";

fn bool_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> bool + Send + Sync + 'static,
{
    node(g, id, label, desc, cite, deps, move |c| Value::Bool(f(c)))
}

fn copy(g: &mut Graph, id: &str, dep: &str, cite: &str) -> Result<(), GraphError> {
    let d = dep.to_string();
    money(g, id, id, dep, cite, &[dep], move |c| c.get_money(&d))
}

/// Registers TY2025 Form 461 Parts I–III (`us.f461.l1..l16`, `us.f461.excess_business_loss -> us.sch1.l8p`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        ("us.f461.l6_farm", "Schedule 1 line 6 farm income or (loss)"),
        (
            "us.f461.l8_other",
            "Other trade or business income, gain, or (loss) not on lines 1-7",
        ),
        (
            "us.f461.business_capital_gain",
            "Net capital gain attributable to a trade or business (Part II limit)",
        ),
        (
            "us.f461.nonbusiness_income",
            "Non-business income or gain reported on Part I lines 1-8 (other than line 3)",
        ),
        (
            "us.f461.nonbusiness_losses",
            "Non-business losses or deductions reported on Part I lines 1-8 (other than line 3; positive)",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.f461.l1",
        "Form 461 line 1: Reserved for future use",
        "Always $0 per Form 461",
        CITE,
        &[],
        |_| Money::ZERO,
    )?;
    copy(g, "us.f461.l2", "us.sch1.l3", CITE)?;
    copy(g, "us.f461.l3", "us.f1040.l7a", CITE)?;
    copy(g, "us.f461.l4", "us.sch1.l4", CITE)?;
    copy(g, "us.f461.l5", "us.sch1.l5", CITE)?;
    money(
        g,
        "us.f461.l6",
        "Form 461 line 6: Farm income or (loss)",
        "Schedule 1 line 6 farm income or (loss) (us.f461.l6_farm)",
        CITE,
        &["us.f461.l6_farm"],
        |c| c.get_money("us.f461.l6_farm"),
    )?;
    money(
        g,
        "us.f461.l7",
        "Form 461 line 7: Reserved for future use",
        "Always $0 per Form 461",
        CITE,
        &[],
        |_| Money::ZERO,
    )?;
    money(
        g,
        "us.f461.l8",
        "Form 461 line 8: Other trade or business income/loss",
        "Direct trade or business income, gain, or loss not reported on lines 1-7",
        CITE,
        &["us.f461.l8_other"],
        |c| c.get_money("us.f461.l8_other"),
    )?;

    sum(
        g,
        "us.f461.l9",
        "Form 461 line 9: Combined Part I income/loss items",
        CITE,
        &[
            "us.f461.l1",
            "us.f461.l2",
            "us.f461.l3",
            "us.f461.l4",
            "us.f461.l5",
            "us.f461.l6",
            "us.f461.l7",
            "us.f461.l8",
        ],
    )?;

    // Part II — strip non-business capital gains (l10) and capital losses (l11, entered positive)
    money(
        g,
        "us.f461.l10",
        "Form 461 line 10: Non-trade-or-business income or gain",
        "Non-business capital gain (l3 - allowed business capital gain) + nonbusiness_income",
        CITE,
        &[
            "us.f461.l3",
            "us.f461.business_capital_gain",
            "us.f461.nonbusiness_income",
        ],
        |c| {
            let cap_gain = c.get_money("us.f461.l3").non_negative();
            let biz_cap = cap_gain.min(c.get_money("us.f461.business_capital_gain").non_negative());
            (cap_gain - biz_cap).non_negative()
                + c.get_money("us.f461.nonbusiness_income").non_negative()
        },
    )?;

    money(
        g,
        "us.f461.l11",
        "Form 461 line 11: Non-trade-or-business losses (positive)",
        "Capital losses in line 3 (always disallowed as business deductions) + nonbusiness_losses",
        CITE,
        &["us.f461.l3", "us.f461.nonbusiness_losses"],
        |c| {
            (-c.get_money("us.f461.l3")).non_negative()
                + c.get_money("us.f461.nonbusiness_losses").non_negative()
        },
    )?;

    money(
        g,
        "us.f461.l12",
        "Form 461 line 12: Net non-trade-or-business gain or (loss)",
        "line 10 - line 11",
        CITE,
        &["us.f461.l10", "us.f461.l11"],
        |c| c.get_money("us.f461.l10") - c.get_money("us.f461.l11"),
    )?;

    money(
        g,
        "us.f461.l13",
        "Form 461 line 13: Reversed sign of line 12",
        "-line 12",
        CITE,
        &["us.f461.l12"],
        |c| -c.get_money("us.f461.l12"),
    )?;

    money(
        g,
        "us.f461.l14",
        "Form 461 line 14: Net trade or business income or (loss)",
        "line 9 + line 13",
        CITE,
        &["us.f461.l9", "us.f461.l13"],
        |c| c.get_money("us.f461.l9") + c.get_money("us.f461.l13"),
    )?;

    money(
        g,
        "us.f461.l15",
        "Form 461 line 15: Excess business loss threshold",
        "$626,000 MFJ / $313,000 Other (Rev. Proc. 2024-40 § 2.32)",
        CITE,
        &["us.filing_status"],
        |c| {
            let p = &Batch3Params::load().f461;
            if status(c) == FilingStatus::Mfj {
                p.ebl_threshold_mfj
            } else {
                p.ebl_threshold_other
            }
        },
    )?;

    money(
        g,
        "us.f461.l16",
        "Form 461 line 16: Limitation calculation",
        "line 14 + line 15 (if < $0, excess business loss enters Schedule 1 line 8p as positive)",
        CITE,
        &["us.f461.l14", "us.f461.l15"],
        |c| c.get_money("us.f461.l14") + c.get_money("us.f461.l15"),
    )?;

    money(
        g,
        "us.f461.excess_business_loss",
        "Form 461 disallowed excess business loss adjustment (-> Schedule 1 line 8p)",
        "max(0, -line 16); treated as TY2026 NOL carryover under IRC § 461(l)(2)",
        CITE,
        &["us.f461.l16", "us.f461.l6", "us.f461.l2"],
        |c| {
            let l16 = c.get_money("us.f461.l16");
            if l16 < Money::ZERO {
                let ebl = -l16;
                c.emit_info(
                    format!(
                        "IRC § 461(l) disallows {} of excess business loss on Schedule 1 line 8p; retain for Form 172 NOL carryover to TY2026.",
                        ebl
                    ),
                    vec!["us.f461.excess_business_loss".into()],
                    Some(CITE.into()),
                );
                if c.get_money("us.f461.l6") < Money::ZERO
                    && c.get_money("us.f461.l2") < Money::ZERO
                {
                    c.emit_info(
                        "Both farming and nonfarming business losses exist: allocate the § 461(l) threshold to farming losses first for Form 172 NOL carryback/carryforward.",
                        vec!["us.f461.l6".into()],
                        Some(CITE.into()),
                    );
                }
                ebl
            } else {
                Money::ZERO
            }
        },
    )?;

    bool_node(
        g,
        "us.f461.required",
        "Form 461 filing required",
        "True when aggregate net business loss exceeds $313,000/$626,000 MFJ OR any single line 1-8 loss exceeds $156,500",
        CITE,
        &[
            "us.f461.l2",
            "us.f461.l3",
            "us.f461.l4",
            "us.f461.l5",
            "us.f461.l6",
            "us.f461.l8",
            "us.f461.l14",
            "us.f461.l15",
        ],
        |c| {
            let single_trig = -Batch3Params::load().f461.single_line_trigger;
            let any_single_line = ["l2", "l3", "l4", "l5", "l6", "l8"]
                .iter()
                .any(|l| c.get_money(&format!("us.f461.{l}")) < single_trig);
            any_single_line || c.get_money("us.f461.l14") < -c.get_money("us.f461.l15")
        },
    )?;

    Ok(())
}

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let defs: &[(&str, &str, &str)] = &[
        (
            "us.f461.l6_farm",
            "Schedule F net farm profit or (loss) (Form 461 Line 6)",
            "Enter net farm income or loss from Schedule F line 34 if applicable. Leave blank if you do not operate a farm.\nExample: Enter -20000.00 for a $20,000 farm loss.",
        ),
        (
            "us.f461.l8_other",
            "Other trade or business income or (loss) (Form 461 Line 8)",
            "Enter any other trade or business income or loss not already included on Schedules C, D, E, F, or Form 4797.\nExample: Leave blank unless you have other business losses.",
        ),
        (
            "us.f461.business_capital_gain",
            "Net capital gain attributable to a trade or business (Form 461 Part II)",
            "Enter the portion of Form 1040 Line 7a capital gains that came from a trade or business (personal stock gains do not count).\nExample: Leave blank or 0.00 if your capital gains are personal investments.",
        ),
        (
            "us.f461.nonbusiness_income",
            "Non-business income reported in Form 461 Lines 1–8",
            "Enter any non-business income included in Form 461 Part I lines 1–8 (excluding capital gains on Line 3).\nExample: Leave blank if all business lines reflect active/passive trades or businesses.",
        ),
        (
            "us.f461.nonbusiness_losses",
            "Non-business losses reported in Form 461 Lines 1–8 (enter positive)",
            "Enter any non-business losses included in Form 461 Part I lines 1–8 as a positive dollar amount.\nExample: Leave blank if none apply.",
        ),
    ];
    for (id, label, help) in defs {
        let mut q = QuestionDef::new(*id, QuestionKind::Money, "federal", *label)
            .with_help(*help)
            .with_citation(CITE)
            .with_stage("income")
            .with_topic("self_employment");
        q.advanced = true;
        interview.register_question(q);
    }
}
