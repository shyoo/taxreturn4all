//! TY2026 tax computation engine: Rate Schedules (`Rev. Proc. 2025-32 § 4.01`),
//! QDCGT Worksheet (`irs.p505.2026`, Worksheet 2-7), and Schedule D Tax Worksheet
//! (`irs.p505.2026` & `irs.i1040sd.2025`, pp. 15-16).

use crate::{Bracket, CapitalParams, Params};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::brackets::{BracketRow, eval_brackets_sorted};
use t4a_tax_kernel::tax_computation::{
    QdcgtParams, SchdTaxWsParams, compute_qdcgt_worksheet, compute_schedule_d_tax_worksheet,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn to_bracket_rows(brackets: &[Bracket]) -> Vec<BracketRow> {
    brackets
        .iter()
        .map(|b| BracketRow {
            over_cents: b.over.cents(),
            rate: to_exact(b.rate),
        })
        .collect()
}

/// Exact piecewise linear bracket tax before final line rounding.
pub fn bracket_tax(brackets: &[Bracket], taxable_income: Money) -> Money {
    let rows = to_bracket_rows(brackets);
    Money::from_cents(eval_brackets_sorted(taxable_income.cents(), &rows))
}

/// Ordinary income tax under TY2026 statutory rate schedules rounded to whole dollars.
///
/// Pending final `i1040gi (2026)` Tax Table midpoints, both `< $100,000` and `>= $100,000`
/// taxable incomes use `irs.rp-25-32.2025 § 4.01` Tables 1-4 directly.
pub fn regular_tax(status: FilingStatus, taxable_income: Money) -> Money {
    let p = Params::load();
    bracket_tax(p.tax_brackets.get(status), taxable_income).round_dollars()
}

/// Outputs of the 25-line Qualified Dividends and Capital Gain Tax Worksheet (`irs.p505.2026`, Ws 2-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QdcgtWorksheet {
    pub l1: Money,
    pub l2: Money,
    pub l3: Money,
    pub l4: Money,
    pub l5: Money,
    pub l6: Money,
    pub l7: Money,
    pub l8: Money,
    pub l9: Money,
    pub l10: Money,
    pub l11: Money,
    pub l12: Money,
    pub l13: Money,
    pub l14: Money,
    pub l15: Money,
    pub l16: Money,
    pub l17: Money,
    pub l18: Money,
    pub l19: Money,
    pub l20: Money,
    pub l21: Money,
    pub l22: Money,
    pub l23: Money,
    pub l24: Money,
    pub l25: Money,
}

/// Computes the TY2026 Qualified Dividends and Capital Gain Tax Worksheet.
pub fn qdcgt_worksheet(
    status: FilingStatus,
    taxable_income: Money,
    qualified_dividends: Money,
    net_capital_gain: Money,
) -> QdcgtWorksheet {
    let p = Params::load();
    let rows = to_bracket_rows(p.tax_brackets.get(status));
    let out = compute_qdcgt_worksheet(
        taxable_income.cents(),
        qualified_dividends.cents(),
        net_capital_gain.cents(),
        &rows,
        QdcgtParams {
            zero_ceiling_cents: p.capital_gains.zero_ceiling.get(status).cents(),
            fifteen_ceiling_cents: p.capital_gains.fifteen_ceiling.get(status).cents(),
            rate_fifteen: to_exact(p.capital_gains.rates.fifteen),
            rate_twenty: to_exact(p.capital_gains.rates.twenty),
        },
    );
    QdcgtWorksheet {
        l1: Money::from_cents(out.l1),
        l2: Money::from_cents(out.l2),
        l3: Money::from_cents(out.l3),
        l4: Money::from_cents(out.l4),
        l5: Money::from_cents(out.l5),
        l6: Money::from_cents(out.l6),
        l7: Money::from_cents(out.l7),
        l8: Money::from_cents(out.l8),
        l9: Money::from_cents(out.l9),
        l10: Money::from_cents(out.l10),
        l11: Money::from_cents(out.l11),
        l12: Money::from_cents(out.l12),
        l13: Money::from_cents(out.l13),
        l14: Money::from_cents(out.l14),
        l15: Money::from_cents(out.l15),
        l16: Money::from_cents(out.l16),
        l17: Money::from_cents(out.l17),
        l18: Money::from_cents(out.l18),
        l19: Money::from_cents(out.l19),
        l20: Money::from_cents(out.l20),
        l21: Money::from_cents(out.l21),
        l22: Money::from_cents(out.l22),
        l23: Money::from_cents(out.l23),
        l24: Money::from_cents(out.l24),
        l25: Money::from_cents(out.l25),
    }
}

/// Complete 47-line Schedule D Tax Worksheet (`irs.i1040sd.2025`, pp. 15-16; `irs.p505.2026`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchdTaxWorksheet {
    pub lines: [Money; 48], // 1-indexed (lines[1]..=lines[47])
}

/// Computes the TY2026 47-line Schedule D Tax Worksheet (used when Schedule D lines 18 or 19 > 0).
#[allow(clippy::too_many_arguments)]
pub fn schedule_d_tax_worksheet(
    status: FilingStatus,
    taxable_income: Money,
    qualified_dividends: Money,
    f4952_4g: Money,
    f4952_4e: Money,
    schd_l15: Money,
    schd_l16: Money,
    schd_l18: Money,
    schd_l19: Money,
) -> SchdTaxWorksheet {
    let p = Params::load();
    let cp = CapitalParams::load();
    let rows = to_bracket_rows(p.tax_brackets.get(status));
    let out = compute_schedule_d_tax_worksheet(
        taxable_income.cents(),
        qualified_dividends.cents(),
        f4952_4g.cents(),
        f4952_4e.cents(),
        schd_l15.cents(),
        schd_l16.cents(),
        schd_l18.cents(),
        schd_l19.cents(),
        &rows,
        SchdTaxWsParams {
            zero_ceiling_cents: p.capital_gains.zero_ceiling.get(status).cents(),
            ordinary_ceiling_cents: cp.ordinary_ceiling(status).cents(),
            fifteen_ceiling_cents: p.capital_gains.fifteen_ceiling.get(status).cents(),
            rate_fifteen: to_exact(p.capital_gains.rates.fifteen),
            rate_twenty: to_exact(p.capital_gains.rates.twenty),
            rate_unrecaptured_1250: to_exact(p.capital_gains.rates.unrecaptured_1250_max),
            rate_collectibles_28: to_exact(p.capital_gains.rates.collectibles_28_max),
        },
    );
    let mut lines = [Money::ZERO; 48];
    for (dst, src) in lines.iter_mut().zip(out.lines.iter()) {
        *dst = Money::from_cents(*src);
    }
    SchdTaxWorksheet { lines }
}
