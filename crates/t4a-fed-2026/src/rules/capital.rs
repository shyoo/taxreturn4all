//! Schedule D and Capital Loss Carryover Worksheet (`irs.i1040sd.2025`, `irs.p505.2026`).
//!
//! Includes `us.capital_loss.prior.*` and `us.schd.ws.next_carryover.{l8,l13}` compatibility
//! with `t4a-import` prior-year carryover extraction.

use super::{bool_node, money, status};
use crate::CapitalParams;
use std::collections::BTreeSet;
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_money::Money;
use t4a_tax_kernel::capital::{compute_capital_loss_carryover, compute_capital_loss_deduction};

const CITE: &str =
    "irs.i1040sd.2025, pp. 10-16; irs.p505.2026, pp. 38-39; irs.rp-25-32.2025 § 4.03";

#[derive(Default, Clone, Copy)]
struct LotAgg {
    proceeds: Money,
    basis: Money,
    adjustment: Money,
}

#[derive(Default, Clone, Copy)]
struct CarryoverOut {
    st_carryover: Money,
    lt_carryover: Money,
}

fn calc_carryover_ws(
    prior_ti: Money,
    prior_l7: Money,
    prior_l15: Money,
    prior_l16: Money,
    prior_l21: Money,
) -> CarryoverOut {
    let out = compute_capital_loss_carryover(
        prior_ti.cents(),
        prior_l7.cents(),
        prior_l15.cents(),
        prior_l16.cents(),
        prior_l21.cents(),
    );
    CarryoverOut {
        st_carryover: Money::from_cents(out.st_carryover_cents),
        lt_carryover: Money::from_cents(out.lt_carryover_cents),
    }
}

fn aggregate_capital_lots(c: &EvalContext, want_long: bool) -> (LotAgg, Money) {
    let mut agg = LotAgg::default();
    let mut collectibles_gain = Money::ZERO;

    for root in ["us.capital_sales", "us.1099-b"] {
        let mut indices = BTreeSet::new();
        for (id, _) in c.query(&format!("{root}.*.*")) {
            if let Some(idx) = id.split('.').nth(2).and_then(|s| s.parse::<usize>().ok()) {
                indices.insert(idx);
            }
        }
        for idx in indices {
            let p = format!("{root}.{idx}");
            let proceeds =
                c.get_money(&format!("{p}.proceeds")) + c.get_money(&format!("{p}.box1d"));
            let reported_basis =
                c.get_money(&format!("{p}.basis")) + c.get_money(&format!("{p}.box1e"));
            let corrected_basis = c.get(&format!("{p}.correct_basis")).as_money();
            let covered = root == "us.1099-b"
                && c.get_bool(&format!("{p}.box12"))
                && !c.get_bool(&format!("{p}.box5"));
            let (basis, basis_adj) = match corrected_basis {
                Some(correct) if covered => (reported_basis, reported_basis - correct),
                Some(correct) => (correct, Money::ZERO),
                None => (reported_basis, Money::ZERO),
            };
            let adj = basis_adj
                + c.get_money(&format!("{p}.adjustment"))
                + c.get_money(&format!("{p}.box1g"))
                + c.get_money(&format!("{p}.wash_disallowed"))
                - c.get_money(&format!("{p}.selling_expenses"));
            if proceeds == Money::ZERO && basis == Money::ZERO && adj == Money::ZERO {
                continue;
            }
            let raw_term = c
                .get_str(&format!("{p}.correct_term"))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    c.get_str(&format!("{p}.term"))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                })
                .or_else(|| {
                    c.get_str(&format!("{p}.box2"))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                })
                .map(|s| s.to_ascii_lowercase());
            let is_long = match raw_term.as_deref() {
                Some("long") => true,
                Some("short") => false,
                other => {
                    if !want_long {
                        let shown = other.unwrap_or("missing");
                        c.emit_error(
                            format!(
                                "Capital sale {p} has missing or unrecognized holding period ({shown}); classifying fail-closed as short-term. Specify 'short' or 'long'."
                            ),
                            vec![format!("{p}.term")],
                            Some("irs.i1040sd.2025, pp. 10-16".into()),
                        );
                    }
                    false
                }
            };
            if is_long != want_long {
                continue;
            }
            if c.get_bool(&format!("{p}.qof"))
                || c.get_bool(&format!("{p}.section1202"))
                || c.get_bool(&format!("{p}.straddle"))
            {
                c.emit_unsupported(
                    "Specialty capital transaction (QOF / § 1202 / straddle) is outside TY2026 core scope",
                    vec![p.clone()],
                    Some(CITE.into()),
                );
                continue;
            }
            agg.proceeds += proceeds;
            agg.basis += basis;
            agg.adjustment += adj;
            if want_long && c.get_bool(&format!("{p}.collectibles")) {
                collectibles_gain +=
                    (proceeds.round_dollars() - basis.round_dollars()) + adj.round_dollars();
            }
        }
    }

    (agg, collectibles_gain)
}

fn has_capital_transactions(c: &EvalContext) -> bool {
    !c.query("us.capital_sales.*.*").is_empty()
        || !c.query("us.1099-b.*.*").is_empty()
        || c.get_money("us.capital_loss.prior.schd_l7") != Money::ZERO
        || c.get_money("us.capital_loss.prior.schd_l15") != Money::ZERO
        || c.get_money("us.capital_loss.prior.schd_l21") < Money::ZERO
        || c.get_money("us.schd.l1a.d") != Money::ZERO
        || c.get_money("us.schd.l1a.e") != Money::ZERO
        || c.get_money("us.schd.l1a.h") != Money::ZERO
        || c.get_money("us.schd.l8a.d") != Money::ZERO
        || c.get_money("us.schd.l8a.e") != Money::ZERO
        || c.get_money("us.schd.l8a.h") != Money::ZERO
        || c.sum_money("us.1099-div.*.box2b") > Money::ZERO
        || c.sum_money("us.1099-div.*.box2c") > Money::ZERO
        || c.sum_money("us.1099-div.*.box2d") > Money::ZERO
        || c.get_money("us.schd.l11") != Money::ZERO
        || c.get_money("us.k1.total_st_cap_gain") != Money::ZERO
        || c.get_money("us.k1.total_lt_cap_gain") != Money::ZERO
        || c.get_bool("us.schd.filed")
}

/// Registers Schedule D, carryover worksheet, and special-rate capital gain worksheets.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        ("us.schd.filed", "Schedule D filed"),
        ("us.schd.l0.qof", "Disposed of QOF investment"),
        ("us.schd.l1a.d", "Direct short-term proceeds"),
        ("us.schd.l1a.e", "Direct short-term basis"),
        ("us.schd.l1a.h", "Direct short-term gain/loss"),
        ("us.schd.l8a.d", "Direct long-term proceeds"),
        ("us.schd.l8a.e", "Direct long-term basis"),
        ("us.schd.l8a.h", "Direct long-term gain/loss"),
        (
            "us.schd.l4",
            "Other short-term gain/loss (6252/4684/6781/8824)",
        ),
        ("us.schd.l5", "Short-term K-1 gain/loss"),
        (
            "us.schd.l11_input",
            "Other long-term gain/loss (6252/4684/6781/8824)",
        ),
        ("us.schd.l12", "Long-term K-1 gain/loss"),
        (
            "us.f4952.l4g",
            "Form 4952 line 4g investment interest election",
        ),
        (
            "us.capital_loss.prior.taxable_income",
            "Prior-year taxable income (signed)",
        ),
        (
            "us.capital_loss.prior.schd_l7",
            "Prior-year Schedule D line 7",
        ),
        (
            "us.capital_loss.prior.schd_l15",
            "Prior-year Schedule D line 15",
        ),
        (
            "us.capital_loss.prior.schd_l16",
            "Prior-year Schedule D line 16",
        ),
        (
            "us.capital_loss.prior.schd_l21",
            "Prior-year Schedule D line 21",
        ),
        (
            "us.capital_sales.*.term",
            "Sale holding period (short/long)",
        ),
        ("us.capital_sales.*.proceeds", "Sale proceeds"),
        ("us.capital_sales.*.basis", "Sale cost basis"),
        ("us.capital_sales.*.adjustment", "Sale basis adjustment"),
        (
            "us.capital_sales.*.selling_expenses",
            "Sale selling expenses",
        ),
        (
            "us.capital_sales.*.wash_disallowed",
            "Disallowed wash sale loss",
        ),
        (
            "us.capital_sales.*.collectibles",
            "Sale is a collectible (28% rate)",
        ),
        ("us.capital_sales.*.qof", "Sale involves QOF"),
        (
            "us.capital_sales.*.section1202",
            "Sale involves § 1202 QSBS",
        ),
        (
            "us.capital_sales.*.straddle",
            "Sale involves § 1092 straddle",
        ),
        ("us.1099-b.*.term", "1099-B term (short/long)"),
        ("us.1099-b.*.proceeds", "1099-B proceeds"),
        ("us.1099-b.*.basis", "1099-B cost basis"),
        ("us.1099-b.*.adjustment", "1099-B adjustment"),
        ("us.1099-b.*.box1d", "1099-B box 1d proceeds"),
        ("us.1099-b.*.box1e", "1099-B box 1e cost basis"),
        ("us.1099-b.*.box1g", "1099-B box 1g wash sale disallowed"),
        ("us.1099-b.*.collectibles", "1099-B collectible flag"),
        (
            "us.1099-b.*.records_complete",
            "1099-B broker records complete",
        ),
        (
            "us.1099-b.*.wash_sale_reviewed",
            "1099-B wash sale reviewed",
        ),
        ("us.1099-b.*.correct_basis", "1099-B corrected basis"),
        ("us.1099-b.*.correct_term", "1099-B corrected term"),
        ("us.1099-b.*.selling_expenses", "1099-B selling expenses"),
        ("us.1099-b.*.wash_disallowed", "1099-B disallowed wash loss"),
        (
            "us.1099-b.*.wash_basis_transferred",
            "1099-B wash basis transferred",
        ),
        ("us.1099-b.*.qof", "1099-B QOF indicator"),
        ("us.1099-b.*.section1202", "1099-B § 1202 indicator"),
        ("us.1099-b.*.straddle", "1099-B straddle indicator"),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.schd.l11",
        "Gain from Form 4797, Part I, or other long-term Forms 2439/6252/4684/6781/8824",
        "Form 4797 Part I § 1231 gain (us.f4797.schd_l11_gain) plus direct non-4797 input",
        CITE,
        &["us.f4797.schd_l11_gain", "us.schd.l11_input"],
        |c| c.get_money("us.f4797.schd_l11_gain") + c.get_money("us.schd.l11_input"),
    )?;

    bool_node(
        g,
        "us.capital.schedule_required",
        "Schedule D required",
        "True when capital dispositions, prior-year carryovers, Form 4797 § 1231 gains, or special-rate 1099-DIV distributions require Schedule D",
        CITE,
        &[
            "us.schd.filed",
            "us.capital_sales.*.*",
            "us.1099-b.*.*",
            "us.capital_loss.prior.*",
            "us.schd.l1a.*",
            "us.schd.l8a.*",
            "us.schd.l11",
            "us.k1.total_st_cap_gain",
            "us.k1.total_lt_cap_gain",
            "us.1099-div.*.box2b",
            "us.1099-div.*.box2c",
            "us.1099-div.*.box2d",
        ],
        has_capital_transactions,
    )?;

    bool_node(
        g,
        "us.capital.distribution_review",
        "1099-DIV capital gain distribution subset validation",
        "Non-zero 1099-DIV box 2c (§ 1202 QSBS gain) is unsupported; subsets 2b+2c+2d must be nonnegative and <= box 2a",
        "irs.f1099div.2024, PDF p. 5, boxes 2a-2d; irs.i1040sd.2025, pp. 1, 13",
        &[
            "us.1099-div.*.box2a",
            "us.1099-div.*.box2b",
            "us.1099-div.*.box2c",
            "us.1099-div.*.box2d",
        ],
        |c| {
            let mut roots = BTreeSet::new();
            for field in ["box2a", "box2b", "box2c", "box2d"] {
                for (id, _) in c.query(&format!("us.1099-div.*.{field}")) {
                    if let Some((root, _)) = id.rsplit_once('.') {
                        roots.insert(root.to_owned());
                    }
                }
            }
            let mut all_valid = true;
            for root in roots {
                let amount = |field: &str| c.get_money(&format!("{root}.{field}"));
                let malformed = ["box2a", "box2b", "box2c", "box2d"].iter().any(|field| {
                    let val = c.get(&format!("{root}.{field}"));
                    !val.is_absent() && (val.as_money().is_none() || amount(field) < Money::ZERO)
                });
                let box2c = amount("box2c");
                if box2c > Money::ZERO {
                    c.emit_unsupported(
                        "Form 1099-DIV box 2c Section 1202 gain (QSBS exclusion) is outside TY2026 core scope",
                        vec![format!("{root}.box2c")],
                        Some("irs.f1099div.2024, PDF p. 5, box 2c; irs.i1040sd.2025, pp. 1, 13".into()),
                    );
                    all_valid = false;
                }
                if malformed || amount("box2b") + box2c + amount("box2d") > amount("box2a") {
                    c.emit_unsupported(
                        "Capital gain distribution subsets (boxes 2b-2d) require nonnegative amounts and cannot exceed box 2a",
                        vec![root],
                        Some("irs.f1099div.2024, PDF p. 5, boxes 2a-2d; irs.i1040sd.2025, pp. 1, 13".into()),
                    );
                    all_valid = false;
                }
            }
            all_valid
        },
    )?;

    // Incoming capital loss carryover worksheet (from prior year 2025 -> 2026)
    let prior_deps = &[
        "us.capital_loss.prior.taxable_income",
        "us.capital_loss.prior.schd_l7",
        "us.capital_loss.prior.schd_l15",
        "us.capital_loss.prior.schd_l16",
        "us.capital_loss.prior.schd_l21",
    ];
    let eval_prior_ws = |c: &EvalContext| -> CarryoverOut {
        let l7 = c.get_money("us.capital_loss.prior.schd_l7");
        let l15 = c.get_money("us.capital_loss.prior.schd_l15");
        let l16 = c
            .get("us.capital_loss.prior.schd_l16")
            .as_money()
            .unwrap_or(l7 + l15);
        let l21 = c.get_money("us.capital_loss.prior.schd_l21");
        let ti = c.get_money("us.capital_loss.prior.taxable_income");
        calc_carryover_ws(ti, l7, l15, l16, l21)
    };

    money(
        g,
        "us.schd.ws.carryover.l8",
        "Short-term capital loss carryover from prior year",
        "Capital Loss Carryover Worksheet line 8",
        CITE,
        prior_deps,
        move |c| eval_prior_ws(c).st_carryover,
    )?;
    money(
        g,
        "us.schd.ws.carryover.l13",
        "Long-term capital loss carryover from prior year",
        "Capital Loss Carryover Worksheet line 13",
        CITE,
        prior_deps,
        move |c| eval_prior_ws(c).lt_carryover,
    )?;

    money(
        g,
        "us.schd.l6",
        "Short-term capital loss carryover",
        "Negative of Capital Loss Carryover Worksheet line 8",
        CITE,
        &["us.schd.ws.carryover.l8"],
        |c| -c.get_money("us.schd.ws.carryover.l8"),
    )?;
    money(
        g,
        "us.schd.l14",
        "Long-term capital loss carryover",
        "Negative of Capital Loss Carryover Worksheet line 13",
        CITE,
        &["us.schd.ws.carryover.l13"],
        |c| -c.get_money("us.schd.ws.carryover.l13"),
    )?;

    money(
        g,
        "us.schd.l7",
        "Net short-term capital gain or (loss)",
        "Sum of short-term lots, direct 1a, and line 6 carryover",
        CITE,
        &[
            "us.capital_sales.*.*",
            "us.1099-b.*.*",
            "us.schd.l1a.d",
            "us.schd.l1a.e",
            "us.schd.l1a.h",
            "us.schd.l4",
            "us.schd.l5",
            "us.k1.total_st_cap_gain",
            "us.schd.l6",
        ],
        |c| {
            if c.get_money("us.schd.l4") != Money::ZERO || c.get_money("us.schd.l5") != Money::ZERO
            {
                c.emit_unsupported(
                    "Schedule D lines 4/5 (Forms 6252/4684/6781/8824 or K-1) are outside TY2026 core scope",
                    vec!["us.schd.l4".into(), "us.schd.l5".into()],
                    Some(CITE.into()),
                );
            }
            let (lots, _) = aggregate_capital_lots(c, false);
            let direct_h = c.get("us.schd.l1a.h").as_money().unwrap_or_else(|| {
                c.get_money("us.schd.l1a.d").round_dollars()
                    - c.get_money("us.schd.l1a.e").round_dollars()
            });
            let lot_net = (lots.proceeds.round_dollars() - lots.basis.round_dollars())
                + lots.adjustment.round_dollars();
            lot_net + direct_h + c.get_money("us.k1.total_st_cap_gain") + c.get_money("us.schd.l6")
        },
    )?;

    money(
        g,
        "us.schd.l13",
        "Capital gain distributions on Schedule D",
        "1099-DIV box 2a plus Form 8814 line 10 when Schedule D is required",
        CITE,
        &[
            "us.capital.schedule_required",
            "us.documents.capital_gain_distributions",
            "us.f8814.total_l10",
        ],
        |c| {
            if c.get_bool("us.capital.schedule_required") {
                c.get_money("us.documents.capital_gain_distributions")
                    + c.get_money("us.f8814.total_l10")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "us.schd.l15",
        "Net long-term capital gain or (loss)",
        "Sum of long-term lots, direct 8a, line 13 capital gain distributions, and line 14 carryover",
        CITE,
        &[
            "us.capital_sales.*.*",
            "us.1099-b.*.*",
            "us.schd.l8a.d",
            "us.schd.l8a.e",
            "us.schd.l8a.h",
            "us.schd.l11",
            "us.schd.l11_input",
            "us.schd.l12",
            "us.k1.total_lt_cap_gain",
            "us.schd.l13",
            "us.schd.l14",
        ],
        |c| {
            if c.get_money("us.schd.l11_input") != Money::ZERO
                || c.get_money("us.schd.l12") != Money::ZERO
            {
                c.emit_unsupported(
                    "Schedule D lines 11 (non-4797 Forms 2439/6252/4684/6781/8824) and 12 (K-1) are outside TY2026 core scope",
                    vec!["us.schd.l11_input".into(), "us.schd.l12".into()],
                    Some(CITE.into()),
                );
            }
            let (lots, _) = aggregate_capital_lots(c, true);
            let direct_h = c.get("us.schd.l8a.h").as_money().unwrap_or_else(|| {
                c.get_money("us.schd.l8a.d").round_dollars()
                    - c.get_money("us.schd.l8a.e").round_dollars()
            });
            let lot_net = (lots.proceeds.round_dollars() - lots.basis.round_dollars())
                + lots.adjustment.round_dollars();
            lot_net
                + direct_h
                + c.get_money("us.schd.l11")
                + c.get_money("us.k1.total_lt_cap_gain")
                + c.get_money("us.schd.l13")
                + c.get_money("us.schd.l14")
        },
    )?;

    money(
        g,
        "us.schd.l16",
        "Combined net capital gain or (loss)",
        "Schedule D line 7 + line 15",
        CITE,
        &["us.schd.l7", "us.schd.l15"],
        |c| c.get_money("us.schd.l7") + c.get_money("us.schd.l15"),
    )?;

    money(
        g,
        "us.schd.ws.rate28.l7",
        "28% Rate Gain Worksheet line 7",
        "Collectibles gains/losses + 1099-DIV box 2d less ST/LT loss carryovers",
        CITE,
        &[
            "us.capital_sales.*.*",
            "us.1099-b.*.*",
            "us.1099-div.*.box2d",
            "us.schd.l7",
            "us.schd.l14",
        ],
        |c| {
            let (_, lot_coll) = aggregate_capital_lots(c, true);
            let dist_coll = c.sum_money("us.1099-div.*.box2d");
            let total_pos = lot_coll + dist_coll;
            if total_pos <= Money::ZERO {
                return Money::ZERO;
            }
            let lt_co = c.get_money("us.schd.l14").min(Money::ZERO);
            let st_loss = c.get_money("us.schd.l7").min(Money::ZERO);
            (total_pos + lt_co + st_loss).non_negative()
        },
    )?;

    money(
        g,
        "us.schd.l18",
        "28% rate gain",
        "28% Rate Gain Worksheet line 7 when lines 15 and 16 are both gains",
        CITE,
        &["us.schd.l15", "us.schd.l16", "us.schd.ws.rate28.l7"],
        |c| {
            if c.get_money("us.schd.l15") > Money::ZERO && c.get_money("us.schd.l16") > Money::ZERO
            {
                c.get_money("us.schd.ws.rate28.l7")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "us.schd.ws.unrecaptured1250.l13",
        "Unrecaptured Section 1250 Gain Worksheet line 13",
        "Form 4797 unrecaptured § 1250 gain (WS line 9) + 1099-DIV box 2b",
        CITE,
        &["us.schd.ws.unrecaptured1250.l9", "us.1099-div.*.box2b"],
        |c| c.get_money("us.schd.ws.unrecaptured1250.l9") + c.sum_money("us.1099-div.*.box2b"),
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l14",
        "Unrecaptured Section 1250 Gain Worksheet line 14",
        "28% Rate Gain Worksheet lines 1-4 (lot collectibles + 1099-DIV box 2d)",
        CITE,
        &[
            "us.capital_sales.*.*",
            "us.1099-b.*.*",
            "us.1099-div.*.box2d",
        ],
        |c| {
            let (_, lot_coll) = aggregate_capital_lots(c, true);
            lot_coll + c.sum_money("us.1099-div.*.box2d")
        },
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l15",
        "Unrecaptured Section 1250 Gain Worksheet line 15",
        "min(0, Schedule D line 7)",
        CITE,
        &["us.schd.l7"],
        |c| c.get_money("us.schd.l7").min(Money::ZERO),
    )?;
    super::copy(g, "us.schd.ws.unrecaptured1250.l16", "us.schd.l14", CITE)?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l17",
        "Unrecaptured Section 1250 Gain Worksheet line 17",
        "max(0, -(l14 + l15 + l16))",
        CITE,
        &[
            "us.schd.ws.unrecaptured1250.l14",
            "us.schd.ws.unrecaptured1250.l15",
            "us.schd.ws.unrecaptured1250.l16",
        ],
        |c| {
            let sum_net = c.get_money("us.schd.ws.unrecaptured1250.l14")
                + c.get_money("us.schd.ws.unrecaptured1250.l15")
                + c.get_money("us.schd.ws.unrecaptured1250.l16");
            (-sum_net).non_negative()
        },
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l18",
        "Unrecaptured Section 1250 Gain Worksheet line 18",
        "max(0, line 13 - line 17)",
        CITE,
        &[
            "us.schd.ws.unrecaptured1250.l13",
            "us.schd.ws.unrecaptured1250.l17",
        ],
        |c| {
            let l13 = c.get_money("us.schd.ws.unrecaptured1250.l13");
            if l13 <= Money::ZERO {
                return Money::ZERO;
            }
            (l13 - c.get_money("us.schd.ws.unrecaptured1250.l17")).non_negative()
        },
    )?;

    money(
        g,
        "us.schd.l19",
        "Unrecaptured section 1250 gain",
        "Unrecaptured Section 1250 Gain Worksheet line 18 when lines 15 and 16 are both gains",
        CITE,
        &[
            "us.schd.l15",
            "us.schd.l16",
            "us.schd.ws.unrecaptured1250.l18",
        ],
        |c| {
            if c.get_money("us.schd.l15") > Money::ZERO && c.get_money("us.schd.l16") > Money::ZERO
            {
                c.get_money("us.schd.ws.unrecaptured1250.l18")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "us.schd.l21",
        "Allowed capital loss deduction",
        "When line 16 < 0, -min(|line 16|, $3,000 or $1,500 MFS)",
        CITE,
        &["us.schd.l16", "us.filing_status"],
        |c| {
            let l16 = c.get_money("us.schd.l16");
            let cap = CapitalParams::load().loss_limit(status(c));
            Money::from_cents(compute_capital_loss_deduction(l16.cents(), cap.cents()))
        },
    )?;

    // Outgoing carryover worksheet (2026 -> 2027) for t4a-import compatibility.
    let next_deps = &[
        "us.f1040.l11b",
        "us.f1040.l14",
        "us.schd.l7",
        "us.schd.l15",
        "us.schd.l16",
        "us.schd.l21",
    ];
    let eval_next_ws = |c: &EvalContext| -> CarryoverOut {
        let pre_floor_ti = c.get_money("us.f1040.l11b") - c.get_money("us.f1040.l14");
        calc_carryover_ws(
            pre_floor_ti,
            c.get_money("us.schd.l7"),
            c.get_money("us.schd.l15"),
            c.get_money("us.schd.l16"),
            c.get_money("us.schd.l21"),
        )
    };
    money(
        g,
        "us.schd.ws.next_carryover.l8",
        "Next-year short-term capital loss carryover",
        "TY2026 -> TY2027 short-term capital loss carryover for t4a-import",
        CITE,
        next_deps,
        move |c| eval_next_ws(c).st_carryover,
    )?;
    money(
        g,
        "us.schd.ws.next_carryover.l13",
        "Next-year long-term capital loss carryover",
        "TY2026 -> TY2027 long-term capital loss carryover for t4a-import",
        CITE,
        next_deps,
        move |c| eval_next_ws(c).lt_carryover,
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Graph, Severity, Value};

    fn make_capital_graph() -> Graph {
        let mut g = Graph::new();
        for id in [
            "us.filing_status",
            "us.f4797.schd_l11_gain",
            "us.k1.total_st_cap_gain",
            "us.k1.total_lt_cap_gain",
            "us.documents.capital_gain_distributions",
            "us.f8814.total_l10",
            "us.1099-div.*.box2a",
            "us.1099-div.*.box2b",
            "us.1099-div.*.box2c",
            "us.1099-div.*.box2d",
            "us.schd.ws.unrecaptured1250.l9",
            "us.f1040.l11b",
            "us.f1040.l14",
        ] {
            g.register_input(id, id);
        }
        register(&mut g).unwrap();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g
    }

    #[test]
    fn missing_or_invalid_term_fails_closed_as_short_term_with_error() {
        let mut g = make_capital_graph();
        g.set_value(
            "us.capital_sales.0.proceeds",
            Value::Money(Money::from_dollars(10_000)),
        );
        g.set_value(
            "us.capital_sales.0.basis",
            Value::Money(Money::from_dollars(4_000)),
        );
        g.recompute_all();
        assert_eq!(
            g.get_value("us.schd.l7").as_money(),
            Some(Money::from_dollars(6_000))
        );
        assert_eq!(g.get_value("us.schd.l15").as_money(), Some(Money::ZERO));
        let err = g
            .get_diagnostics()
            .into_iter()
            .find(|d| d.severity == Severity::Error)
            .expect("expected Error diagnostic for missing term");
        assert!(err.ids.contains(&"us.capital_sales.0.term".to_string()));
        assert_eq!(err.citation.as_deref(), Some("irs.i1040sd.2025, pp. 10-16"));

        let mut g2 = make_capital_graph();
        g2.set_value(
            "us.1099-b.0.box1d",
            Value::Money(Money::from_dollars(8_000)),
        );
        g2.set_value(
            "us.1099-b.0.box1e",
            Value::Money(Money::from_dollars(5_000)),
        );
        g2.set_value("us.1099-b.0.term", Value::Text("unknown".into()));
        g2.recompute_all();
        assert_eq!(
            g2.get_value("us.schd.l7").as_money(),
            Some(Money::from_dollars(3_000))
        );
        assert_eq!(g2.get_value("us.schd.l15").as_money(), Some(Money::ZERO));
        let err2 = g2
            .get_diagnostics()
            .into_iter()
            .find(|d| d.severity == Severity::Error)
            .expect("expected Error diagnostic for invalid term");
        assert!(err2.ids.contains(&"us.1099-b.0.term".to_string()));
    }

    #[test]
    fn valid_terms_and_empty_lots_emit_no_error() {
        let mut g = make_capital_graph();
        // Valid short-term lot
        g.set_value(
            "us.capital_sales.0.proceeds",
            Value::Money(Money::from_dollars(5_000)),
        );
        g.set_value(
            "us.capital_sales.0.basis",
            Value::Money(Money::from_dollars(3_000)),
        );
        g.set_value("us.capital_sales.0.term", Value::Text("short".into()));
        // Valid long-term lot
        g.set_value(
            "us.1099-b.0.box1d",
            Value::Money(Money::from_dollars(12_000)),
        );
        g.set_value(
            "us.1099-b.0.box1e",
            Value::Money(Money::from_dollars(7_000)),
        );
        g.set_value("us.1099-b.0.box2", Value::Text("long".into()));
        // Completely empty/all-zero lot with no term
        g.set_value("us.capital_sales.1.proceeds", Value::Money(Money::ZERO));
        g.set_value("us.capital_sales.1.basis", Value::Money(Money::ZERO));
        g.recompute_all();

        assert_eq!(
            g.get_value("us.schd.l7").as_money(),
            Some(Money::from_dollars(2_000))
        );
        assert_eq!(
            g.get_value("us.schd.l15").as_money(),
            Some(Money::from_dollars(5_000))
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .all(|d| d.severity != Severity::Error)
        );
    }
}
