//! TY2026 tax computation engine: Rate Schedules (`Rev. Proc. 2025-32 § 4.01`),
//! QDCGT Worksheet (`irs.p505.2026`, Worksheet 2-7), and Schedule D Tax Worksheet
//! (`irs.p505.2026` & `irs.i1040sd.2025`, pp. 15-16).

use crate::{Bracket, CapitalParams, Params};
use t4a_model::FilingStatus;
use t4a_money::Money;

/// Exact piecewise linear bracket tax before final line rounding.
pub fn bracket_tax(brackets: &[Bracket], taxable_income: Money) -> Money {
    let income = taxable_income.non_negative();
    let mut tax = Money::ZERO;
    for (idx, b) in brackets.iter().enumerate() {
        if income <= b.over {
            break;
        }
        let upper = brackets.get(idx + 1).map_or(income, |n| income.min(n.over));
        let slice = (upper - b.over).non_negative();
        tax += slice.mul_rate(b.rate);
    }
    tax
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
    let l1 = taxable_income.non_negative();
    let l2 = qualified_dividends.non_negative();
    let l3 = net_capital_gain.non_negative();
    let l4 = l2 + l3;
    let l5 = (l1 - l4).non_negative();
    let l6 = p.capital_gains.zero_ceiling.get(status);
    let l7 = l1.min(l6);
    let l8 = l5.min(l7);
    let l9 = (l7 - l8).non_negative();
    let l10 = l1.min(l4);
    let l11 = l9;
    let l12 = (l10 - l11).non_negative();
    let l13 = p.capital_gains.fifteen_ceiling.get(status);
    let l14 = l1.min(l13);
    let l15 = l5 + l9;
    let l16 = (l14 - l15).non_negative();
    let l17 = l12.min(l16);
    let l18 = l17.mul_rate(p.capital_gains.rates.fifteen).round_dollars();
    let l19 = l9 + l17;
    let l20 = (l10 - l19).non_negative();
    let l21 = l20.mul_rate(p.capital_gains.rates.twenty).round_dollars();
    let l22 = regular_tax(status, l5);
    let l23 = l18 + l21 + l22;
    let l24 = regular_tax(status, l1);
    let l25 = l23.min(l24);
    QdcgtWorksheet {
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
        l12,
        l13,
        l14,
        l15,
        l16,
        l17,
        l18,
        l19,
        l20,
        l21,
        l22,
        l23,
        l24,
        l25,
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
    let mut l = [Money::ZERO; 48];

    l[1] = taxable_income.non_negative();
    l[2] = qualified_dividends.non_negative();
    l[3] = f4952_4g.non_negative();
    l[4] = f4952_4e.non_negative();
    l[5] = (l[3] - l[4]).non_negative();
    l[6] = (l[2] - l[5]).non_negative();
    l[7] = if schd_l15 > Money::ZERO && schd_l16 > Money::ZERO {
        schd_l15.min(schd_l16)
    } else {
        Money::ZERO
    };
    l[8] = l[3].min(l[4]);
    l[9] = (l[7] - l[8]).non_negative();
    l[10] = l[6] + l[9];
    l[11] = schd_l18.non_negative() + schd_l19.non_negative();
    l[12] = l[9].min(l[11]);
    l[13] = (l[10] - l[12]).non_negative();
    l[14] = (l[1] - l[13]).non_negative();
    l[15] = p.capital_gains.zero_ceiling.get(status);
    l[16] = l[1].min(l[15]);
    l[17] = l[14].min(l[16]);
    l[18] = (l[1] - l[10]).non_negative();
    l[19] = l[1].min(cp.ordinary_ceiling(status));
    l[20] = l[14].min(l[19]);
    l[21] = l[18].max(l[20]);
    l[22] = (l[16] - l[17]).non_negative();

    if l[1] > l[16] {
        l[23] = l[1].min(l[13]);
        l[24] = l[22];
        l[25] = (l[23] - l[24]).non_negative();
        l[26] = p.capital_gains.fifteen_ceiling.get(status);
        l[27] = l[1].min(l[26]);
        l[28] = l[21] + l[22];
        l[29] = (l[27] - l[28]).non_negative();
        l[30] = l[25].min(l[29]);
        l[31] = l[30]
            .mul_rate(p.capital_gains.rates.fifteen)
            .round_dollars();
        l[32] = l[24] + l[30];
        if l[1] > l[32] {
            l[33] = (l[23] - l[32]).non_negative();
            l[34] = l[33].mul_rate(p.capital_gains.rates.twenty).round_dollars();
            if schd_l19 > Money::ZERO {
                l[35] = l[9].min(schd_l19.non_negative());
                l[36] = l[10] + l[21];
                l[37] = l[1];
                l[38] = (l[36] - l[37]).non_negative();
                l[39] = (l[35] - l[38]).non_negative();
                l[40] = l[39]
                    .mul_rate(p.capital_gains.rates.unrecaptured_1250_max)
                    .round_dollars();
            }
            if schd_l18 > Money::ZERO {
                l[41] = l[21] + l[22] + l[30] + l[33] + l[39];
                l[42] = (l[1] - l[41]).non_negative();
                l[43] = l[42]
                    .mul_rate(p.capital_gains.rates.collectibles_28_max)
                    .round_dollars();
            }
        }
    }

    l[44] = regular_tax(status, l[21]);
    l[45] = l[31] + l[34] + l[40] + l[43] + l[44];
    l[46] = regular_tax(status, l[1]);
    l[47] = l[45].min(l[46]);
    SchdTaxWorksheet { lines: l }
}
