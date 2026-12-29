//! Form 461 — Limitation on Business Losses (`IRC § 461(l)`;
//! `Rev. Proc. 2025-32 § 4.31`; `P.L. 119-21 § 70601`;
//! `irs.dft.f461.2026`; `irs.dft.i461.2026`).
//!
//! Computes aggregate trade/business income/loss (`Part I`), automatically strips
//! non-business capital losses (Line 11) and non-business capital gains (Line 10)
//! per `i461--dft.pdf` pp. 2-3 (`Part II`), and applies the `$256,000` (`$512,000` MFJ)
//! limitation (`Part III`), routing disallowed excess losses to `Schedule 1 line 8p`.

use super::{bool_node, copy, money, status, sum};
use crate::Phase6Params;
use t4a_graph::{Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::Money;
use t4a_tax_kernel::business_assets::{
    compute_f461_excess_business_loss, compute_f461_nonbusiness_income,
    compute_f461_nonbusiness_losses, compute_f461_required, compute_f461_threshold,
};

const CITE: &str = "irs.dft.f461.2026, Lines 1-16; irs.dft.i461.2026, pp. 1-4; irs.rp-25-32.2025 § 4.31, p. 23; congress.pl119-21.2025 § 70601, pp. 213-214; congress.usc26.2026 § 461(l)";

/// Registers Form 461 Parts I–III (`us.f461.l1..l16`, `us.f461.excess_business_loss -> us.sch1.l8p`).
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
        "Always $0 per 2026 Form 461",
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
        "Always $0 per 2026 Form 461",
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
        "Sum of lines 1 through 8",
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
            Money::from_cents(compute_f461_nonbusiness_income(
                c.get_money("us.f461.l3").cents(),
                c.get_money("us.f461.business_capital_gain").cents(),
                c.get_money("us.f461.nonbusiness_income").cents(),
            ))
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
            Money::from_cents(compute_f461_nonbusiness_losses(
                c.get_money("us.f461.l3").cents(),
                c.get_money("us.f461.nonbusiness_losses").cents(),
            ))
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
        "$512,000 MFJ / $256,000 Other (Rev. Proc. 2025-32 § 4.31)",
        CITE,
        &["us.filing_status"],
        |c| {
            let p = &Phase6Params::load().f461;
            Money::from_cents(compute_f461_threshold(
                status(c) == FilingStatus::Mfj,
                p.ebl_threshold_mfj.cents(),
                p.ebl_threshold_other.cents(),
            ))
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
        "max(0, -line 16); treated as TY2027 NOL carryover under IRC § 461(l)(2)",
        CITE,
        &["us.f461.l16", "us.f461.l6", "us.f461.l2"],
        |c| {
            let ebl = Money::from_cents(compute_f461_excess_business_loss(
                c.get_money("us.f461.l16").cents(),
            ));
            if ebl > Money::ZERO {
                c.emit_info(
                    format!(
                        "IRC § 461(l) disallows {} of excess business loss on Schedule 1 line 8p; retain for Form 172 NOL carryover to TY2027.",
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
                        Some("irs.dft.i461.2026, p. 3".into()),
                    );
                }
            }
            ebl
        },
    )?;

    bool_node(
        g,
        "us.f461.required",
        "Form 461 filing required",
        "True when aggregate net business loss exceeds $256,000/$512,000 MFJ OR any single line 1-8 loss exceeds $128,000",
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
            let lines = [
                c.get_money("us.f461.l2").cents(),
                c.get_money("us.f461.l3").cents(),
                c.get_money("us.f461.l4").cents(),
                c.get_money("us.f461.l5").cents(),
                c.get_money("us.f461.l6").cents(),
                c.get_money("us.f461.l8").cents(),
            ];
            compute_f461_required(
                &lines,
                c.get_money("us.f461.l14").cents(),
                c.get_money("us.f461.l15").cents(),
                Phase6Params::load().f461.single_line_trigger.cents(),
            )
        },
    )?;

    Ok(())
}
