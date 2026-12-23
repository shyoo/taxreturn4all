//! Taxable Social Security Benefits (`IRS Pub 505 (2026)`, Worksheet 2-2, p. 33; `IRC § 86`).

use super::{money, status};
use crate::Params;
use t4a_graph::{Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::{Money, Rate};

const CITE: &str =
    "irs.p505.2026, Worksheet 2-2, p. 33; irs.p915.2025, pp. 15-16; congress.usc26.2026 § 86";

/// Registers `us.f1040.l6a` and `us.f1040.ws.ssbenefits.l18` (`-> us.f1040.l6b`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    g.register_input(
        "us.ssa1099.benefits",
        "Direct gross Social Security benefits",
    );

    money(
        g,
        "us.f1040.l6a",
        "Social Security benefits (gross)",
        "Total SSA-1099 box 5 Social Security benefits",
        CITE,
        &["us.documents.ssa_benefits"],
        |c| c.get_money("us.documents.ssa_benefits").non_negative(),
    )?;

    money(
        g,
        "us.f1040.ws.ssbenefits.l18",
        "Taxable Social Security benefits",
        "IRS Pub 505 (2026) Worksheet 2-2 line 18 (IRC § 86)",
        CITE,
        &[
            "us.filing_status",
            "us.spouse.lived_apart_all_year",
            "us.married.lived_apart_all_year",
            "us.f1040.l6a",
            "us.documents.wages",
            "us.schb.l4",
            "us.schb.l6",
            "us.documents.tax_exempt_interest",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.l7a",
            "us.sch1.l10",
            "us.sch1.educator_total",
            "us.f8889.l13",
            "us.schse.l13",
            "us.f7206.l14",
            "us.documents.early_withdrawal_penalty",
        ],
        |c| {
            let l1 = c.get_money("us.f1040.l6a");
            if l1 <= Money::ZERO {
                return Money::ZERO;
            }
            let p = Params::load();
            let half_ss = l1.mul_rate(Rate::new(1, 2));
            let other_income = c.get_money("us.documents.wages")
                + c.get_money("us.schb.l4")
                + c.get_money("us.schb.l6")
                + c.get_money("us.f1040.l4b")
                + c.get_money("us.f1040.l5b")
                + c.get_money("us.f1040.l7a")
                + c.get_money("us.sch1.l10");
            let tax_exempt = c.get_money("us.documents.tax_exempt_interest");
            let ws_adjustments = c.get_money("us.sch1.educator_total")
                + c.get_money("us.f8889.l13")
                + c.get_money("us.schse.l13")
                + c.get_money("us.f7206.l14")
                + c.get_money("us.documents.early_withdrawal_penalty");

            let combined = (half_ss + other_income + tax_exempt - ws_adjustments).non_negative();

            let fs = status(c);
            let mfs_together = fs == FilingStatus::Mfs
                && !(c.get_bool("us.spouse.lived_apart_all_year")
                    || c.get_bool("us.married.lived_apart_all_year"));
            let (base, adj_base) = if mfs_together {
                (
                    p.social_security.base_mfs_lived_together,
                    p.social_security.adjusted_base_mfs_lived_together,
                )
            } else if fs == FilingStatus::Mfj {
                (
                    p.social_security.base_mfj,
                    p.social_security.adjusted_base_mfj,
                )
            } else {
                (
                    p.social_security.base_single,
                    p.social_security.adjusted_base_single,
                )
            };

            if combined <= base {
                return Money::ZERO;
            }
            if mfs_together {
                let tier2 = (combined.mul_rate(p.social_security.tier2_rate)).round_dollars();
                let cap = l1
                    .mul_rate(p.social_security.max_taxable_rate)
                    .round_dollars();
                return tier2.min(cap);
            }

            let l9 = (combined - base).non_negative();
            let tier1_max = (adj_base - base)
                .non_negative()
                .mul_rate(p.social_security.tier1_rate);
            let l12 = (l9.mul_rate(p.social_security.tier1_rate))
                .min(tier1_max)
                .min(half_ss);
            let l13 = (combined - adj_base).non_negative();
            let l14 = l13.mul_rate(p.social_security.tier2_rate);
            let l15 = (l12 + l14).round_dollars();
            let cap = l1
                .mul_rate(p.social_security.max_taxable_rate)
                .round_dollars();
            l15.min(cap)
        },
    )?;

    Ok(())
}
