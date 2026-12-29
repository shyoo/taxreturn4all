//! QDCGT Worksheet (`irs.p505.2026, Ws 2-7`) and 47-line Schedule D Tax Worksheet
//! (`irs.i1040sd.2025, pp. 15-16; irs.p505.2026`).

use t4a_money_core::{ExactRate, mul_rate_cents, non_negative_cents, round_dollars_cents};

use crate::brackets::{BracketRow, eval_brackets_sorted};
use crate::{max_i64, min_i64};

/// Filing-status-specific thresholds and rates for the QDCGT Worksheet (`irs.p505.2026, Ws 2-7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QdcgtParams {
    pub zero_ceiling_cents: i64,
    pub fifteen_ceiling_cents: i64,
    pub rate_fifteen: ExactRate,
    pub rate_twenty: ExactRate,
}

/// Output of the 25-line Qualified Dividends and Capital Gain Tax Worksheet in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QdcgtOut {
    pub l1: i64,
    pub l2: i64,
    pub l3: i64,
    pub l4: i64,
    pub l5: i64,
    pub l6: i64,
    pub l7: i64,
    pub l8: i64,
    pub l9: i64,
    pub l10: i64,
    pub l11: i64,
    pub l12: i64,
    pub l13: i64,
    pub l14: i64,
    pub l15: i64,
    pub l16: i64,
    pub l17: i64,
    pub l18: i64,
    pub l19: i64,
    pub l20: i64,
    pub l21: i64,
    pub l22: i64,
    pub l23: i64,
    pub l24: i64,
    pub l25: i64,
}

/// Computes the 25-line Qualified Dividends and Capital Gain Tax Worksheet (`irs.p505.2026, Ws 2-7`).
pub fn compute_qdcgt_worksheet(
    taxable_cents: i64,
    qual_div_cents: i64,
    net_cap_gain_cents: i64,
    brackets: &[BracketRow],
    p: QdcgtParams,
) -> QdcgtOut {
    let l1 = non_negative_cents(taxable_cents);
    let l2 = non_negative_cents(qual_div_cents);
    let l3 = non_negative_cents(net_cap_gain_cents);
    let l4 = l2 + l3;
    let l5 = non_negative_cents(l1 - l4);
    let l6 = p.zero_ceiling_cents;
    let l7 = min_i64(l1, l6);
    let l8 = min_i64(l5, l7);
    let l9 = non_negative_cents(l7 - l8);
    let l10 = min_i64(l1, l4);
    let l11 = l9;
    let l12 = non_negative_cents(l10 - l11);
    let l13 = p.fifteen_ceiling_cents;
    let l14 = min_i64(l1, l13);
    let l15 = l5 + l9;
    let l16 = non_negative_cents(l14 - l15);
    let l17 = min_i64(l12, l16);
    let l18 = round_dollars_cents(mul_rate_cents(l17, p.rate_fifteen));
    let l19 = l9 + l17;
    let l20 = non_negative_cents(l10 - l19);
    let l21 = round_dollars_cents(mul_rate_cents(l20, p.rate_twenty));
    let l22 = round_dollars_cents(eval_brackets_sorted(l5, brackets));
    let l23 = l18 + l21 + l22;
    let l24 = round_dollars_cents(eval_brackets_sorted(l1, brackets));
    let l25 = min_i64(l23, l24);
    QdcgtOut {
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

/// Filing-status-specific thresholds and rates for the 47-line Schedule D Tax Worksheet
/// (`irs.i1040sd.2025, pp. 15-16; irs.p505.2026`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchdTaxWsParams {
    pub zero_ceiling_cents: i64,
    pub ordinary_ceiling_cents: i64,
    pub fifteen_ceiling_cents: i64,
    pub rate_fifteen: ExactRate,
    pub rate_twenty: ExactRate,
    pub rate_unrecaptured_1250: ExactRate,
    pub rate_collectibles_28: ExactRate,
}

/// 1-indexed lines (`lines[1]..=lines[47]`) of the Schedule D Tax Worksheet in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchdTaxWsOut {
    pub lines: [i64; 48],
}

/// Computes the 47-line Schedule D Tax Worksheet (`irs.i1040sd.2025, pp. 15-16; irs.p505.2026`).
#[allow(clippy::too_many_arguments)]
pub fn compute_schedule_d_tax_worksheet(
    taxable_cents: i64,
    qual_div_cents: i64,
    f4952_4g_cents: i64,
    f4952_4e_cents: i64,
    schd_l15_cents: i64,
    schd_l16_cents: i64,
    schd_l18_cents: i64,
    schd_l19_cents: i64,
    brackets: &[BracketRow],
    p: SchdTaxWsParams,
) -> SchdTaxWsOut {
    let mut l = [0i64; 48];

    l[1] = non_negative_cents(taxable_cents);
    l[2] = non_negative_cents(qual_div_cents);
    l[3] = non_negative_cents(f4952_4g_cents);
    l[4] = non_negative_cents(f4952_4e_cents);
    l[5] = non_negative_cents(l[3] - l[4]);
    l[6] = non_negative_cents(l[2] - l[5]);
    l[7] = min_i64(
        non_negative_cents(schd_l15_cents),
        non_negative_cents(schd_l16_cents),
    );
    l[8] = min_i64(l[3], l[4]);
    l[9] = non_negative_cents(l[7] - l[8]);
    l[10] = l[6] + l[9];
    l[11] = non_negative_cents(schd_l18_cents) + non_negative_cents(schd_l19_cents);
    l[12] = min_i64(l[9], l[11]);
    l[13] = non_negative_cents(l[10] - l[12]);
    l[14] = non_negative_cents(l[1] - l[13]);
    l[15] = p.zero_ceiling_cents;
    l[16] = min_i64(l[1], l[15]);
    l[17] = min_i64(l[14], l[16]);
    l[18] = non_negative_cents(l[1] - l[10]);
    l[19] = min_i64(l[1], p.ordinary_ceiling_cents);
    l[20] = min_i64(l[14], l[19]);
    l[21] = max_i64(l[18], l[20]);
    l[22] = non_negative_cents(l[16] - l[17]);

    if l[1] > l[16] {
        l[23] = min_i64(l[1], l[13]);
        l[24] = l[22];
        l[25] = non_negative_cents(l[23] - l[24]);
        l[26] = p.fifteen_ceiling_cents;
        l[27] = min_i64(l[1], l[26]);
        l[28] = l[21] + l[22];
        l[29] = non_negative_cents(l[27] - l[28]);
        l[30] = min_i64(l[25], l[29]);
        l[31] = round_dollars_cents(mul_rate_cents(l[30], p.rate_fifteen));
        l[32] = l[24] + l[30];
        if l[1] > l[32] {
            l[33] = non_negative_cents(l[23] - l[32]);
            l[34] = round_dollars_cents(mul_rate_cents(l[33], p.rate_twenty));
            if schd_l19_cents > 0 {
                l[35] = min_i64(l[9], non_negative_cents(schd_l19_cents));
                l[36] = l[10] + l[21];
                l[37] = l[1];
                l[38] = non_negative_cents(l[36] - l[37]);
                l[39] = non_negative_cents(l[35] - l[38]);
                l[40] = round_dollars_cents(mul_rate_cents(l[39], p.rate_unrecaptured_1250));
            }
            if schd_l18_cents > 0 {
                l[41] = l[21] + l[22] + l[30] + l[33] + l[39];
                l[42] = non_negative_cents(l[1] - l[41]);
                l[43] = round_dollars_cents(mul_rate_cents(l[42], p.rate_collectibles_28));
            }
        }
    }

    l[44] = round_dollars_cents(eval_brackets_sorted(l[21], brackets));
    l[45] = l[31] + l[34] + l[40] + l[43] + l[44];
    l[46] = round_dollars_cents(eval_brackets_sorted(l[1], brackets));
    l[47] = min_i64(l[45], l[46]);
    SchdTaxWsOut { lines: l }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_money_core::normalize_rate;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    fn simple_brackets() -> [BracketRow; 4] {
        [
            BracketRow {
                over_cents: 0,
                rate: normalize_rate(10, 100),
            },
            BracketRow {
                over_cents: d(12_000),
                rate: normalize_rate(12, 100),
            },
            BracketRow {
                over_cents: d(50_000),
                rate: normalize_rate(22, 100),
            },
            BracketRow {
                over_cents: d(100_000),
                rate: normalize_rate(35, 100),
            },
        ]
    }

    #[test]
    fn qdcgt_applies_zero_fifteen_twenty_and_caps_at_regular_tax() {
        let brackets = simple_brackets();
        let p = QdcgtParams {
            zero_ceiling_cents: d(49_450),
            fifteen_ceiling_cents: d(545_500),
            rate_fifteen: normalize_rate(15, 100),
            rate_twenty: normalize_rate(20, 100),
        };
        // All LTCG fits in 0% bucket
        let zero = compute_qdcgt_worksheet(d(40_000), d(10_000), d(20_000), &brackets, p);
        assert_eq!(zero.l9, d(30_000));
        assert_eq!(zero.l18, 0);
        assert_eq!(zero.l21, 0);
        assert_eq!(zero.l25, zero.l22);
        assert!(zero.l25 <= zero.l24);

        // Straddles 0%, 15%, and 20%
        let high = compute_qdcgt_worksheet(d(600_000), d(50_000), d(500_000), &brackets, p);
        assert_eq!(high.l5, d(50_000));
        assert_eq!(high.l9, 0);
        assert_eq!(high.l17, d(495_500)); // 545,500 - 50,000
        assert_eq!(high.l20, d(54_500)); // 550,000 - 495,500
        assert_eq!(high.l18, d(74_325));
        assert_eq!(high.l21, d(10_900));
        assert_eq!(high.l25, high.l23);
        assert!(high.l25 <= high.l24);

        // Simultaneously positive l5, l9, l17, and l20
        let all_buckets = compute_qdcgt_worksheet(d(600_000), d(20_000), d(560_000), &brackets, p);
        assert_eq!(all_buckets.l5, d(20_000));
        assert_eq!(all_buckets.l9, d(29_450));
        assert_eq!(all_buckets.l12, d(550_550));
        assert_eq!(all_buckets.l15, d(49_450));
        assert_eq!(all_buckets.l17, d(496_050));
        assert_eq!(all_buckets.l18, d(74_408));
        assert_eq!(all_buckets.l19, d(525_500));
        assert_eq!(all_buckets.l20, d(54_500));
        assert_eq!(all_buckets.l21, d(10_900));
        assert_eq!(all_buckets.l22, d(2_160));
        assert_eq!(all_buckets.l23, d(87_468));
        assert_eq!(all_buckets.l25, d(87_468));
    }

    #[test]
    fn schedule_d_tax_worksheet_handles_1250_and_collectibles() {
        let brackets = simple_brackets();
        let p = SchdTaxWsParams {
            zero_ceiling_cents: d(49_450),
            ordinary_ceiling_cents: d(105_700),
            fifteen_ceiling_cents: d(545_500),
            rate_fifteen: normalize_rate(15, 100),
            rate_twenty: normalize_rate(20, 100),
            rate_unrecaptured_1250: normalize_rate(25, 100),
            rate_collectibles_28: normalize_rate(28, 100),
        };
        let out = compute_schedule_d_tax_worksheet(
            d(200_000),
            d(10_000),
            0,
            0,
            d(100_000),
            d(100_000),
            d(20_000),
            d(30_000),
            &brackets,
            p,
        );
        assert_eq!(out.lines[10], d(110_000));
        assert_eq!(out.lines[11], d(50_000));
        assert_eq!(out.lines[13], d(60_000)); // 110k - 50k
        assert_eq!(out.lines[25], d(60_000));
        assert_eq!(out.lines[30], d(60_000));
        assert_eq!(out.lines[31], d(9_000));
        assert_eq!(out.lines[38], d(15_700)); // (110k + 105.7k) - 200k absorbed by ordinary ceiling
        assert_eq!(out.lines[39], d(14_300)); // unrecaptured §1250 = 30k - 15.7k
        assert_eq!(out.lines[40], d(3_575)); // 14.3k * 25%
        assert_eq!(out.lines[41], d(180_000));
        assert_eq!(out.lines[42], d(20_000)); // collectibles
        assert_eq!(out.lines[43], d(5_600)); // 20k * 28%
        assert_eq!(out.lines[44], d(18_755));
        assert_eq!(out.lines[45], d(36_930));
        assert_eq!(out.lines[46], d(51_760));
        assert_eq!(out.lines[47], d(36_930));

        // Comprehensive Form 4952 + positive l[22], l[30], l[33]
        let f4952 = compute_schedule_d_tax_worksheet(
            d(600_000),
            d(25_000),
            d(8_000),
            d(3_000),
            d(600_000),
            d(590_000),
            d(20_000),
            d(30_000),
            &brackets,
            p,
        );
        assert_eq!(f4952.lines[5], d(5_000));
        assert_eq!(f4952.lines[6], d(20_000));
        assert_eq!(f4952.lines[7], d(590_000));
        assert_eq!(f4952.lines[8], d(3_000));
        assert_eq!(f4952.lines[9], d(587_000));
        assert_eq!(f4952.lines[10], d(607_000));
        assert_eq!(f4952.lines[13], d(557_000));
        assert_eq!(f4952.lines[14], d(43_000));
        assert_eq!(f4952.lines[18], 0);
        assert_eq!(f4952.lines[21], d(43_000));
        assert_eq!(f4952.lines[22], d(6_450));
        assert_eq!(f4952.lines[25], d(550_550));
        assert_eq!(f4952.lines[28], d(49_450));
        assert_eq!(f4952.lines[29], d(496_050));
        assert_eq!(f4952.lines[30], d(496_050));
        assert_eq!(f4952.lines[31], d(74_408));
        assert_eq!(f4952.lines[32], d(502_500));
        assert_eq!(f4952.lines[33], d(54_500));
        assert_eq!(f4952.lines[34], d(10_900));
        assert_eq!(f4952.lines[38], d(50_000));
        assert_eq!(f4952.lines[39], 0);
        assert_eq!(f4952.lines[40], 0);
        assert_eq!(f4952.lines[41], d(600_000));
        assert_eq!(f4952.lines[42], 0);
        assert_eq!(f4952.lines[43], 0);
        assert_eq!(f4952.lines[44], d(4_920));
        assert_eq!(f4952.lines[45], d(90_228));
        assert_eq!(f4952.lines[47], d(90_228));

        // Edge guards: l15/l16 non-positive, l1 == l16, l1 == l32, l18 == l19 == 0
        let l15_neg = compute_schedule_d_tax_worksheet(
            d(100_000),
            0,
            0,
            0,
            d(-100),
            d(100),
            0,
            0,
            &brackets,
            p,
        );
        assert_eq!(l15_neg.lines[7], 0);
        let l16_neg = compute_schedule_d_tax_worksheet(
            d(100_000),
            0,
            0,
            0,
            d(100),
            d(-100),
            0,
            0,
            &brackets,
            p,
        );
        assert_eq!(l16_neg.lines[7], 0);

        let at_zero_ceil = compute_schedule_d_tax_worksheet(
            d(49_450),
            0,
            0,
            0,
            d(49_450),
            d(49_450),
            d(10_000),
            0,
            &brackets,
            p,
        );
        assert_eq!(at_zero_ceil.lines[23], 0);
        assert_eq!(at_zero_ceil.lines[43], 0);

        let at_l32 = compute_schedule_d_tax_worksheet(
            d(200_000),
            0,
            0,
            0,
            d(250_000),
            d(250_000),
            0,
            d(30_000),
            &brackets,
            p,
        );
        assert_eq!(at_l32.lines[32], d(200_000));
        assert_eq!(at_l32.lines[37], 0);

        let no_1250_or_coll = compute_schedule_d_tax_worksheet(
            d(600_000),
            d(100_000),
            0,
            0,
            d(500_000),
            d(500_000),
            0,
            0,
            &brackets,
            p,
        );
        assert_eq!(no_1250_or_coll.lines[37], 0);
        assert_eq!(no_1250_or_coll.lines[41], 0);
    }
}
