//! California Schedule D (540) — California Capital Gain or Loss Adjustment (TY2026).
//!
//! Specification: `research/specs/2026/ca/schedule-d.md`.
//!
//! Structural baseline: `ftb.schd.2025` / `ftb.ischd.2025` / `ftb.ischca.2025` under TY2026
//! `Jan 1, 2025` IRC conformity (`SB 711` / `SB 1435`, `ftb.taxnews-2026-10.2026`). Emits an
//! `Info` diagnostic whenever Schedule D (540) is triggered pending late-December 2026 FTB release.

use crate::Params;
use crate::rules::{STATUS, is_active_val, money, node, status};
use std::collections::BTreeSet;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::Money;

const C_SCHD: &str = "ftb.taxnews-2026-10.2026 (SB 711 / SB 1435); ftb.schd.2025; ftb.ischd.2025";
const C_SCHD_L1: &str = "ftb.schd.2025, Sides 1-4, Line 1; ftb.ischd.2025, Line 1; ftb.ischca.2025, Line 7a; ftb.p1001.2025, p. 9";
const C_SCHD_L2: &str = "ftb.schd.2025, Side 4, Line 2; ftb.ischd.2025, Line 2";
const C_SCHD_L3: &str =
    "ftb.schd.2025, Side 4, Line 3; ftb.ischd.2025, Line 3; ftb.p1001.2025, p. 10";
const C_SCHD_L6: &str =
    "ftb.schd.2025, Side 4, Line 6; ftb.ischd.2025, Line 6 & Carryover Worksheet";
const C_SCHD_WS: &str = "ftb.ischd.2025, California Capital Loss Carryover Worksheet Lines 1-8";
const C_SCHD_L9: &str = "ftb.schd.2025, Side 4, Line 9; ftb.ischd.2025, Line 9; IRC § 1211(b)";
const C_SCHD_L12: &str =
    "ftb.schd.2025, Side 4, Lines 12a-12b; ftb.ischd.2025, Lines 12a-12b; ftb.ischca.2025, Line 7a";
const C_SCHD_SCOPE: &str = "ftb.taxnews-2026-10.2026; ftb.whats-new.2026; ftb.sb711-final.2025, p. 11; ftb.ischd.2025; ftb.ischca.2025; ftb.p1001.2025, pp. 9-11; congress.pl119-21.2025, pp. 6, 170";

const L1_ROWS: std::ops::RangeInclusive<char> = 'a'..='v';

#[derive(Default, Clone, Copy)]
struct Line1Totals {
    loss: Money,
    gain: Money,
    has_ca_lot_override: bool,
}

fn collect_lot_keys(c: &EvalContext, root: &str) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for (id, _) in c.query(&format!("{root}.*.*")) {
        if let Some(key) = id.split('.').nth(2) {
            keys.insert(key.to_owned());
        }
    }
    keys
}

fn add_signed_to_totals(totals: &mut Line1Totals, net: Money) {
    if net < Money::ZERO {
        totals.loss += -net;
    } else if net > Money::ZERO {
        totals.gain += net;
    }
}

fn compute_line1(c: &EvalContext) -> Line1Totals {
    let mut totals = Line1Totals::default();

    // 1. Federal lots (us.capital_sales.<n>, us.1099-b.<n>) unified without ST/LT split,
    // applying optional per-lot ca_proceeds / ca_basis / ca_adjustment overrides.
    for root in ["us.capital_sales", "us.1099-b"] {
        for key in collect_lot_keys(c, root) {
            let p = format!("{root}.{key}");
            let fed_proceeds = (c.get_money(&format!("{p}.proceeds"))
                + c.get_money(&format!("{p}.box1d")))
            .round_dollars();
            let reported_basis = (c.get_money(&format!("{p}.basis"))
                + c.get_money(&format!("{p}.box1e")))
            .round_dollars();
            let fed_basis = c
                .get(&format!("{p}.correct_basis"))
                .as_money()
                .map(Money::round_dollars)
                .unwrap_or(reported_basis);
            let wash = c
                .get(&format!("{p}.wash_disallowed"))
                .as_money()
                .unwrap_or_else(|| c.get_money(&format!("{p}.box1g")))
                .round_dollars();
            let interest = (fed_proceeds - fed_basis)
                .non_negative()
                .min(c.get_money(&format!("{p}.box1f")).round_dollars());
            let fed_adj = c.get_money(&format!("{p}.adjustment")).round_dollars() + wash
                - interest
                - c.get_money(&format!("{p}.selling_expenses"))
                    .round_dollars();

            let ca_p = c.get(&format!("{p}.ca_proceeds")).as_money();
            let ca_b = c.get(&format!("{p}.ca_basis")).as_money();
            let ca_a = c.get(&format!("{p}.ca_adjustment")).as_money();

            if ca_p.is_some_and(|v| v.round_dollars() != fed_proceeds)
                || ca_b.is_some_and(|v| v.round_dollars() != fed_basis)
                || ca_a.is_some_and(|v| v.round_dollars() != fed_adj)
            {
                totals.has_ca_lot_override = true;
            }

            let proceeds = ca_p.map(Money::round_dollars).unwrap_or(fed_proceeds);
            let basis = ca_b.map(Money::round_dollars).unwrap_or(fed_basis);
            let adj = ca_a.map(Money::round_dollars).unwrap_or(fed_adj);
            let net = proceeds - basis + adj;
            add_signed_to_totals(&mut totals, net);
        }
    }

    // 2. Federal direct broker summary lines (l1a ST and l8a LT merged without ST/LT split),
    // only when lot-level federal records are absent so derived totals are never double-counted.
    if collect_lot_keys(c, "us.capital_sales").is_empty()
        && collect_lot_keys(c, "us.1099-b").is_empty()
    {
        for prefix in ["us.schd.l1a", "us.schd.l8a"] {
            let direct_net = c
                .get(&format!("{prefix}.h"))
                .as_money()
                .map(Money::round_dollars)
                .unwrap_or_else(|| {
                    c.get_money(&format!("{prefix}.d")).round_dollars()
                        - c.get_money(&format!("{prefix}.e")).round_dollars()
                });
            add_signed_to_totals(&mut totals, direct_net);
        }
    }

    // 3. Standalone California capital asset dispositions (ca.capital_sales.<n>).
    for key in collect_lot_keys(c, "ca.capital_sales") {
        let p = format!("ca.capital_sales.{key}");
        let proceeds = c.get_money(&format!("{p}.proceeds")).round_dollars();
        let basis = c.get_money(&format!("{p}.basis")).round_dollars();
        let adj = (c.get_money(&format!("{p}.adjustment"))
            + c.get_money(&format!("{p}.wash_disallowed"))
            - c.get_money(&format!("{p}.selling_expenses")))
        .round_dollars();
        let net = proceeds - basis + adj;
        add_signed_to_totals(&mut totals, net);
    }

    // 4. Explicit printed Schedule D (540) rows 1a..=1v.
    for row in L1_ROWS {
        let d_id = format!("ca.schd.l1.{row}.d");
        let e_id = format!("ca.schd.l1.{row}.e");
        let b_id = format!("ca.schd.l1.{row}.b");
        let c_id = format!("ca.schd.l1.{row}.c");
        if !c.get(&d_id).is_absent() || !c.get(&e_id).is_absent() {
            totals.loss += c.get_money(&d_id).round_dollars().non_negative();
            totals.gain += c.get_money(&e_id).round_dollars().non_negative();
        } else if !c.get(&b_id).is_absent() || !c.get(&c_id).is_absent() {
            let net = c.get_money(&b_id).round_dollars() - c.get_money(&c_id).round_dollars();
            add_signed_to_totals(&mut totals, net);
        }
    }

    // 5. HSA capital gain / loss routed through Schedule D (540) Line 1.
    let hsa_net = c.get_money("ca.hsa.capital_gain").round_dollars()
        - c.get_money("ca.hsa.capital_loss")
            .round_dollars()
            .non_negative();
    add_signed_to_totals(&mut totals, hsa_net);

    totals
}

fn line1_deps() -> Vec<&'static str> {
    vec![
        "us.capital_sales.*.*",
        "us.1099-b.*.*",
        "us.schd.l1a.d",
        "us.schd.l1a.e",
        "us.schd.l1a.h",
        "us.schd.l8a.d",
        "us.schd.l8a.e",
        "us.schd.l8a.h",
        "ca.capital_sales.*.*",
        "ca.schd.l1.*.*",
        "ca.hsa.capital_gain",
        "ca.hsa.capital_loss",
    ]
}

fn direct_prior_carryover(c: &EvalContext) -> Option<Money> {
    c.get("ca.capital_loss.prior.direct_carryover")
        .as_money()
        .or_else(|| c.get("ca.schd.direct_l6").as_money())
}

fn prior_records_error(c: &EvalContext) -> Option<(&'static str, Vec<String>)> {
    let schd_l8 = c.get("ca.capital_loss.prior.schd_l8").as_money();
    let schd_l11 = c.get("ca.capital_loss.prior.schd_l11").as_money();
    if !schd_l8.is_some_and(|m| m < Money::ZERO) && !schd_l11.is_some_and(|m| m < Money::ZERO) {
        return None;
    }

    let (Some(l8), Some(l11)) = (schd_l8, schd_l11) else {
        return Some((
            "Prior-year California capital loss carryover requires both ca.capital_loss.prior.schd_l8 and ca.capital_loss.prior.schd_l11",
            vec![
                "ca.capital_loss.prior.schd_l8".into(),
                "ca.capital_loss.prior.schd_l11".into(),
            ],
        ));
    };

    let has_ti = !c.get("ca.capital_loss.prior.taxable_income").is_absent()
        || (!c.get("ca.capital_loss.prior.agi").is_absent()
            && !c.get("ca.capital_loss.prior.deduction").is_absent());
    if !has_ti {
        return Some((
            "Prior-year California capital loss carryover requires prior AGI and deduction (or prior.taxable_income)",
            vec![
                "ca.capital_loss.prior.agi".into(),
                "ca.capital_loss.prior.deduction".into(),
            ],
        ));
    }

    let l8_r = l8.round_dollars();
    let l11_r = l11.round_dollars();
    if l11_r > Money::ZERO
        || (l8_r < Money::ZERO) != (l11_r < Money::ZERO)
        || l11_r.abs() > l8_r.abs()
    {
        return Some((
            "Inconsistent prior-year California Schedule D line 8 and line 11 values",
            vec![
                "ca.capital_loss.prior.schd_l8".into(),
                "ca.capital_loss.prior.schd_l11".into(),
            ],
        ));
    }

    None
}

/// Registers California Schedule D (540), Capital Loss Carryover Worksheets (incoming 2025->2026
/// and outgoing 2026->2027), Schedule CA Line 7a Columns B & C, and Schedule D scope boundaries.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        ("ca.schd.filed", "Schedule D (540) explicitly required"),
        (
            "ca.hsa.capital_gain",
            "Net capital gain or (loss) from investments inside an HSA",
        ),
        (
            "ca.hsa.capital_loss",
            "Capital loss from investments inside an HSA (positive magnitude)",
        ),
        (
            "ca.capital_sales.*.description",
            "California capital property description",
        ),
        (
            "ca.capital_sales.*.proceeds",
            "California capital sale proceeds",
        ),
        ("ca.capital_sales.*.basis", "California capital sale basis"),
        (
            "ca.capital_sales.*.adjustment",
            "California capital sale basis adjustment",
        ),
        (
            "ca.capital_sales.*.selling_expenses",
            "California capital sale selling expenses",
        ),
        (
            "ca.capital_sales.*.wash_disallowed",
            "California disallowed wash sale loss",
        ),
        (
            "ca.capital_sales.*.qof",
            "California capital sale involves QOF",
        ),
        (
            "ca.capital_sales.*.section1202",
            "California capital sale involves IRC § 1202 QSBS",
        ),
        (
            "ca.capital_sales.*.straddle",
            "California capital sale involves IRC § 1092 straddle",
        ),
        (
            "us.capital_sales.*.ca_proceeds",
            "California override for federal capital sale proceeds",
        ),
        (
            "us.capital_sales.*.ca_basis",
            "California override for federal capital sale basis",
        ),
        (
            "us.capital_sales.*.ca_adjustment",
            "California override for federal capital sale adjustment",
        ),
        (
            "us.1099-b.*.ca_proceeds",
            "California override for 1099-B proceeds",
        ),
        (
            "us.1099-b.*.ca_basis",
            "California override for 1099-B basis",
        ),
        (
            "us.1099-b.*.ca_adjustment",
            "California override for 1099-B adjustment",
        ),
        (
            "ca.schd.l1.*.b",
            "Schedule D (540) line 1 column (b) sales price",
        ),
        ("ca.schd.l1.*.c", "Schedule D (540) line 1 column (c) basis"),
        ("ca.schd.l1.*.d", "Schedule D (540) line 1 column (d) loss"),
        ("ca.schd.l1.*.e", "Schedule D (540) line 1 column (e) gain"),
        (
            "ca.schd.l2.d",
            "Net loss on California Schedule(s) K-1 (100S, 541, 565, 568)",
        ),
        (
            "ca.schd.l2.e",
            "Net gain on California Schedule(s) K-1 (100S, 541, 565, 568)",
        ),
        (
            "ca.schd.direct_l6",
            "Direct entry of prior-year California capital loss carryover",
        ),
        (
            "ca.capital_loss.same_as_federal",
            "Incoming California capital loss carryover equals federal carryover",
        ),
        (
            "ca.capital_loss.prior.direct_carryover",
            "Direct entry of 2025 California capital loss carryover",
        ),
        (
            "ca.capital_loss.prior.agi",
            "Prior-year (2025) Form 540 line 17 (California AGI)",
        ),
        (
            "ca.capital_loss.prior.deduction",
            "Prior-year (2025) Form 540 line 18 (CA deduction)",
        ),
        (
            "ca.capital_loss.prior.taxable_income",
            "Prior-year (2025) pre-floor CA taxable income (signed)",
        ),
        (
            "ca.capital_loss.prior.schd_l8",
            "Prior-year (2025) California Schedule D (540) line 8",
        ),
        (
            "ca.capital_loss.prior.schd_l11",
            "Prior-year (2025) California Schedule D (540) line 11",
        ),
        (
            "ca.capital_loss.prior_nonresident_recalc_required",
            "Prior-year capital loss carryover arose while nonresident (FTB Pub. 1100)",
        ),
        (
            "ca.schd.qsbs_adjustment",
            "California QSBS nonconformity adjustment (§§ 1045/1202)",
        ),
        (
            "ca.schd.qof_adjustment",
            "California Qualified Opportunity Fund adjustment (§§ 1400Z-1/1400Z-2)",
        ),
        (
            "ca.schd.like_kind_exchange",
            "Like-kind exchange (§ 1031 / Form 8824)",
        ),
        (
            "ca.schd.ric_undistributed_gain",
            "Form 2439 undistributed RIC capital gain",
        ),
        (
            "ca.schd.assisted_housing_deferral",
            "Assisted housing gain deferral (R&TC § 18041.5)",
        ),
        (
            "ca.schd.patent_capital_asset",
            "Self-created patent/invention disposition (§ 1221(a)(3) nonconformity)",
        ),
        (
            "ca.schd.pre1987_basis_difference",
            "Pre-1987 inherited or S-Corp California basis difference",
        ),
        (
            "ca.schd.carryback_claimed",
            "Capital loss carryback claimed (prohibited in California)",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    // --- 1. Incoming California Capital Loss Carryover Worksheet (2025 -> 2026) ---
    money(
        g,
        "ca.schd.ws.carryover.l1",
        "Prior California Schedule D line 11 loss (positive)",
        "max(0, -ca.capital_loss.prior.schd_l11)",
        C_SCHD_WS,
        &["ca.capital_loss.prior.schd_l11"],
        |c| {
            (-c.get_money("ca.capital_loss.prior.schd_l11"))
                .round_dollars()
                .non_negative()
        },
    )?;
    money(
        g,
        "ca.schd.ws.carryover.l2",
        "Prior Form 540 line 17 (California AGI)",
        "ca.capital_loss.prior.agi",
        C_SCHD_WS,
        &["ca.capital_loss.prior.agi"],
        |c| c.get_money("ca.capital_loss.prior.agi").round_dollars(),
    )?;
    money(
        g,
        "ca.schd.ws.carryover.l3",
        "Prior Form 540 line 18 (California deduction)",
        "ca.capital_loss.prior.deduction",
        C_SCHD_WS,
        &["ca.capital_loss.prior.deduction"],
        |c| {
            c.get_money("ca.capital_loss.prior.deduction")
                .round_dollars()
                .non_negative()
        },
    )?;
    money(
        g,
        "ca.schd.ws.carryover.l4",
        "Prior pre-floor California taxable income (signed)",
        "ca.capital_loss.prior.taxable_income ?? (ws.l2 - ws.l3)",
        C_SCHD_WS,
        &[
            "ca.capital_loss.prior.taxable_income",
            "ca.schd.ws.carryover.l2",
            "ca.schd.ws.carryover.l3",
        ],
        |c| {
            if let Some(ti) = c.get("ca.capital_loss.prior.taxable_income").as_money() {
                ti.round_dollars()
            } else {
                c.get_money("ca.schd.ws.carryover.l2") - c.get_money("ca.schd.ws.carryover.l3")
            }
        },
    )?;
    money(
        g,
        "ca.schd.ws.carryover.l5",
        "Combine carryover worksheet line 1 and line 4",
        "max(0, ws.l1 + ws.l4)",
        C_SCHD_WS,
        &["ca.schd.ws.carryover.l1", "ca.schd.ws.carryover.l4"],
        |c| {
            (c.get_money("ca.schd.ws.carryover.l1") + c.get_money("ca.schd.ws.carryover.l4"))
                .non_negative()
        },
    )?;
    money(
        g,
        "ca.schd.ws.carryover.l6",
        "Prior California Schedule D line 8 loss (positive)",
        "max(0, -ca.capital_loss.prior.schd_l8)",
        C_SCHD_WS,
        &["ca.capital_loss.prior.schd_l8"],
        |c| {
            (-c.get_money("ca.capital_loss.prior.schd_l8"))
                .round_dollars()
                .non_negative()
        },
    )?;
    money(
        g,
        "ca.schd.ws.carryover.l7",
        "Smaller of carryover worksheet line 1 or line 5",
        "min(ws.l1, ws.l5)",
        C_SCHD_WS,
        &["ca.schd.ws.carryover.l1", "ca.schd.ws.carryover.l5"],
        |c| {
            c.get_money("ca.schd.ws.carryover.l1")
                .min(c.get_money("ca.schd.ws.carryover.l5"))
        },
    )?;
    money(
        g,
        "ca.schd.ws.carryover.l8",
        "California capital loss carryover to 2026",
        "max(0, ws.l6 - ws.l7)",
        C_SCHD_WS,
        &["ca.schd.ws.carryover.l6", "ca.schd.ws.carryover.l7"],
        |c| {
            (c.get_money("ca.schd.ws.carryover.l6") - c.get_money("ca.schd.ws.carryover.l7"))
                .non_negative()
        },
    )?;

    // --- 2. Schedule D (540) Lines 1..=12b ---
    let l1_deps = line1_deps();
    money(
        g,
        "ca.schd.l1.d",
        "Schedule D (540) line 1 total loss, column (d)",
        "Sum of California loss magnitudes across federal lots (with CA overrides), ca.capital_sales.*, rows 1a-1v, and HSA net loss",
        C_SCHD_L1,
        &l1_deps,
        |c| compute_line1(c).loss,
    )?;
    money(
        g,
        "ca.schd.l1.e",
        "Schedule D (540) line 1 total gain, column (e)",
        "Sum of California gain magnitudes across federal lots (with CA overrides), ca.capital_sales.*, rows 1a-1v, and HSA net gain",
        C_SCHD_L1,
        &l1_deps,
        |c| compute_line1(c).gain,
    )?;

    money(
        g,
        "ca.schd.l3",
        "Capital gain distributions (Form 1099-DIV, box 2a)",
        "us.documents.capital_gain_distributions (fallback sum of us.1099-div.*.box2a)",
        C_SCHD_L3,
        &[
            "us.documents.capital_gain_distributions",
            "us.1099-div.*.box2a",
        ],
        |c| {
            if !c.get("us.documents.capital_gain_distributions").is_absent() {
                c.get_money("us.documents.capital_gain_distributions")
                    .round_dollars()
                    .non_negative()
            } else {
                c.sum_money("us.1099-div.*.box2a")
                    .round_dollars()
                    .non_negative()
            }
        },
    )?;

    money(
        g,
        "ca.schd.l4",
        "Total 2026 California capital gains from all sources",
        "ca.schd.l1.e + ca.schd.l2.e + ca.schd.l3",
        C_SCHD,
        &["ca.schd.l1.e", "ca.schd.l2.e", "ca.schd.l3"],
        |c| {
            c.get_money("ca.schd.l1.e")
                + c.get_money("ca.schd.l2.e").round_dollars().non_negative()
                + c.get_money("ca.schd.l3")
        },
    )?;
    money(
        g,
        "ca.schd.l5",
        "2026 California capital loss",
        "ca.schd.l1.d + ca.schd.l2.d",
        C_SCHD,
        &["ca.schd.l1.d", "ca.schd.l2.d"],
        |c| {
            c.get_money("ca.schd.l1.d") + c.get_money("ca.schd.l2.d").round_dollars().non_negative()
        },
    )?;

    money(
        g,
        "ca.schd.l6",
        "California capital loss carryover from 2025",
        "direct_carryover ?? worksheet_l8 (if prior loss) ?? federal_carryover (if same_as_federal) ?? $0",
        C_SCHD_L6,
        &[
            "ca.capital_loss.prior.direct_carryover",
            "ca.schd.direct_l6",
            "ca.capital_loss.prior.agi",
            "ca.capital_loss.prior.deduction",
            "ca.capital_loss.prior.taxable_income",
            "ca.capital_loss.prior.schd_l8",
            "ca.capital_loss.prior.schd_l11",
            "ca.schd.ws.carryover.l8",
            "ca.capital_loss.same_as_federal",
            "us.schd.ws.carryover.l8",
            "us.schd.ws.carryover.l13",
        ],
        |c| {
            if let Some(direct) = direct_prior_carryover(c) {
                return direct.round_dollars().non_negative();
            }
            let schd_l8 = c.get("ca.capital_loss.prior.schd_l8").as_money();
            let schd_l11 = c.get("ca.capital_loss.prior.schd_l11").as_money();
            if schd_l8.is_some_and(|m| m < Money::ZERO) || schd_l11.is_some_and(|m| m < Money::ZERO)
            {
                if let Some((msg, ids)) = prior_records_error(c) {
                    c.emit_unsupported(msg, ids, Some(C_SCHD_L6.into()));
                    return Money::ZERO;
                }
                return c.get_money("ca.schd.ws.carryover.l8");
            }
            if c.get_bool("ca.capital_loss.same_as_federal") {
                return (c.get_money("us.schd.ws.carryover.l8")
                    + c.get_money("us.schd.ws.carryover.l13"))
                .round_dollars()
                .non_negative();
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "ca.schd.l7",
        "Total 2026 California capital loss",
        "ca.schd.l5 + ca.schd.l6",
        C_SCHD,
        &["ca.schd.l5", "ca.schd.l6"],
        |c| c.get_money("ca.schd.l5") + c.get_money("ca.schd.l6"),
    )?;
    money(
        g,
        "ca.schd.l8",
        "California net capital gain or (loss)",
        "ca.schd.l4 - ca.schd.l7 (signed)",
        C_SCHD,
        &["ca.schd.l4", "ca.schd.l7"],
        |c| c.get_money("ca.schd.l4") - c.get_money("ca.schd.l7"),
    )?;
    money(
        g,
        "ca.schd.l9a",
        "The loss on line 8",
        "max(0, -ca.schd.l8)",
        C_SCHD_L9,
        &["ca.schd.l8"],
        |c| (-c.get_money("ca.schd.l8")).non_negative(),
    )?;
    money(
        g,
        "ca.schd.l9b",
        "California annual capital loss deduction limit",
        "$1,500 if MFS; otherwise $3,000",
        &Params::load().capital_loss.source,
        STATUS,
        |c| Params::load().capital_loss.loss_limit(status(c)),
    )?;
    money(
        g,
        "ca.schd.l9",
        "Allowed California capital loss",
        "If line 8 < 0: -min(-line 8, line 9b); else $0",
        C_SCHD_L9,
        &["ca.schd.l8", "ca.schd.l9b"],
        |c| {
            let l8 = c.get_money("ca.schd.l8");
            if l8 < Money::ZERO {
                -((-l8).min(c.get_money("ca.schd.l9b")))
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "ca.schd.l10",
        "Gain or (loss) from federal Form 1040 / 1040-SR, line 7a",
        "us.f1040.l7a (signed)",
        C_SCHD,
        &["us.f1040.l7a"],
        |c| c.get_money("us.f1040.l7a").round_dollars(),
    )?;
    money(
        g,
        "ca.schd.l11",
        "California capital gain from line 8 or (loss) from line 9",
        "If line 8 < 0: line 9; else line 8",
        C_SCHD,
        &["ca.schd.l8", "ca.schd.l9"],
        |c| {
            let l8 = c.get_money("ca.schd.l8");
            if l8 < Money::ZERO {
                c.get_money("ca.schd.l9")
            } else {
                l8
            }
        },
    )?;
    money(
        g,
        "ca.schd.l12a",
        "Schedule D (540) subtraction (line 10 more than line 11)",
        "max(0, ca.schd.l10 - ca.schd.l11)",
        C_SCHD_L12,
        &["ca.schd.l10", "ca.schd.l11"],
        |c| (c.get_money("ca.schd.l10") - c.get_money("ca.schd.l11")).non_negative(),
    )?;
    money(
        g,
        "ca.schd.l12b",
        "Schedule D (540) addition (line 11 more than line 10)",
        "max(0, ca.schd.l11 - ca.schd.l10)",
        C_SCHD_L12,
        &["ca.schd.l10", "ca.schd.l11"],
        |c| (c.get_money("ca.schd.l11") - c.get_money("ca.schd.l10")).non_negative(),
    )?;

    // --- 3. Schedule D (540) Required Trigger & Pre-Release 2026 Gate ---
    let mut req_deps = l1_deps;
    req_deps.extend([
        "ca.schd.filed",
        "ca.schd.l2.d",
        "ca.schd.l2.e",
        "ca.schd.l6",
        "ca.schd.l10",
        "ca.schd.l11",
        "us.schd.ws.carryover.l8",
        "us.schd.ws.carryover.l13",
    ]);
    node(
        g,
        "ca.schd.required",
        "Schedule D (540) required",
        "True when filed override, CA capital/HSA/lot-override/K-1 differences, or carryover/net difference exists",
        C_SCHD,
        &req_deps,
        |c| {
            let line1 = compute_line1(c);
            let fed_co = (c.get_money("us.schd.ws.carryover.l8")
                + c.get_money("us.schd.ws.carryover.l13"))
            .round_dollars();
            let required = c.get_bool("ca.schd.filed")
                || c.get_money("ca.hsa.capital_gain").round_dollars() != Money::ZERO
                || c.get_money("ca.hsa.capital_loss").round_dollars() != Money::ZERO
                || !c.query("ca.capital_sales.*.*").is_empty()
                || !c.query("ca.schd.l1.*.*").is_empty()
                || c.get_money("ca.schd.l2.d").round_dollars() != Money::ZERO
                || c.get_money("ca.schd.l2.e").round_dollars() != Money::ZERO
                || line1.has_ca_lot_override
                || c.get_money("ca.schd.l6") != fed_co
                || c.get_money("ca.schd.l11") != c.get_money("ca.schd.l10");

            if required {
                c.emit_info(
                    "Schedule D (540) line structure (1a-1v, 2-12b) and Capital Loss Carryover Worksheet (1-8) are mapped from 2025 FTB Schedule D (540) and instructions pending late-December 2026 FTB publication.",
                    vec!["ca.schd.required".into()],
                    Some(C_SCHD.into()),
                );
            }
            Value::Bool(required)
        },
    )?;

    // --- 4. Schedule CA (540) Part I, Section A, Line 7a Columns B & C ---
    money(
        g,
        "ca.schca.l7a.b",
        "Schedule CA Line 7a Column B — Capital gain or (loss) subtraction",
        "If ca.schd.required: ca.schd.l12a; else $0",
        C_SCHD_L12,
        &["ca.schd.required", "ca.schd.l12a"],
        |c| {
            if c.get_bool("ca.schd.required") {
                c.get_money("ca.schd.l12a")
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "ca.schca.l7a.c",
        "Schedule CA Line 7a Column C — Capital gain or (loss) addition",
        "If ca.schd.required: ca.schd.l12b; else $0",
        C_SCHD_L12,
        &["ca.schd.required", "ca.schd.l12b"],
        |c| {
            if c.get_bool("ca.schd.required") {
                c.get_money("ca.schd.l12b")
            } else {
                Money::ZERO
            }
        },
    )?;

    // --- 5. Outgoing California Capital Loss Carryover Worksheet (2026 -> 2027) ---
    money(
        g,
        "ca.schd.ws.next_carryover.l1",
        "2026 Schedule D (540) line 11 loss (positive)",
        "max(0, -ca.schd.l11) when line 8 < $0",
        C_SCHD_WS,
        &["ca.schd.l8", "ca.schd.l11"],
        |c| {
            if c.get_money("ca.schd.l8") < Money::ZERO {
                (-c.get_money("ca.schd.l11")).non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "ca.schd.ws.next_carryover.l2",
        "2026 Form 540 line 17 (California AGI)",
        "ca.f540.l17 when line 8 < $0",
        C_SCHD_WS,
        &["ca.schd.l8", "ca.f540.l17"],
        |c| {
            if c.get_money("ca.schd.l8") < Money::ZERO {
                c.get_money("ca.f540.l17")
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "ca.schd.ws.next_carryover.l3",
        "2026 Form 540 line 18 (California deduction)",
        "ca.f540.l18 when line 8 < $0",
        C_SCHD_WS,
        &["ca.schd.l8", "ca.f540.l18"],
        |c| {
            if c.get_money("ca.schd.l8") < Money::ZERO {
                c.get_money("ca.f540.l18")
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "ca.schd.ws.next_carryover.l4",
        "2026 pre-floor California taxable income (signed)",
        "ca.f540.l17 - ca.f540.l18 when line 8 < $0 (retain negative)",
        C_SCHD_WS,
        &[
            "ca.schd.l8",
            "ca.schd.ws.next_carryover.l2",
            "ca.schd.ws.next_carryover.l3",
        ],
        |c| {
            if c.get_money("ca.schd.l8") < Money::ZERO {
                c.get_money("ca.schd.ws.next_carryover.l2")
                    - c.get_money("ca.schd.ws.next_carryover.l3")
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "ca.schd.ws.next_carryover.l5",
        "Combine outgoing carryover worksheet line 1 and line 4",
        "max(0, ws.l1 + ws.l4) when line 8 < $0",
        C_SCHD_WS,
        &[
            "ca.schd.l8",
            "ca.schd.ws.next_carryover.l1",
            "ca.schd.ws.next_carryover.l4",
        ],
        |c| {
            if c.get_money("ca.schd.l8") < Money::ZERO {
                (c.get_money("ca.schd.ws.next_carryover.l1")
                    + c.get_money("ca.schd.ws.next_carryover.l4"))
                .non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "ca.schd.ws.next_carryover.l6",
        "2026 Schedule D (540) line 8 loss (positive)",
        "max(0, -ca.schd.l8)",
        C_SCHD_WS,
        &["ca.schd.l8"],
        |c| (-c.get_money("ca.schd.l8")).non_negative(),
    )?;
    money(
        g,
        "ca.schd.ws.next_carryover.l7",
        "Smaller of outgoing carryover worksheet line 1 or line 5",
        "min(ws.l1, ws.l5) when line 8 < $0",
        C_SCHD_WS,
        &[
            "ca.schd.l8",
            "ca.schd.ws.next_carryover.l1",
            "ca.schd.ws.next_carryover.l5",
        ],
        |c| {
            if c.get_money("ca.schd.l8") < Money::ZERO {
                c.get_money("ca.schd.ws.next_carryover.l1")
                    .min(c.get_money("ca.schd.ws.next_carryover.l5"))
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "ca.schd.ws.next_carryover.l8",
        "California capital loss carryover to 2027",
        "max(0, ws.l6 - ws.l7) (zero when line 8 >= $0)",
        C_SCHD_WS,
        &[
            "ca.schd.l8",
            "ca.schd.ws.next_carryover.l6",
            "ca.schd.ws.next_carryover.l7",
        ],
        |c| {
            if c.get_money("ca.schd.l8") < Money::ZERO {
                (c.get_money("ca.schd.ws.next_carryover.l6")
                    - c.get_money("ca.schd.ws.next_carryover.l7"))
                .non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;

    // --- 6. Explicit Unsupported Boundaries ---
    node(
        g,
        "ca.schd.scope",
        "Schedule D (540) scope and nonconformity boundaries",
        "Validates carryover confirmation and specialty capital exclusions (QSBS, QOF, K-1, 3805E, § 1031, Form 2439, carrybacks)",
        C_SCHD_SCOPE,
        &[
            "ca.capital_loss.same_as_federal",
            "ca.capital_loss.prior.direct_carryover",
            "ca.schd.direct_l6",
            "ca.capital_loss.prior.schd_l8",
            "ca.capital_loss.prior.schd_l11",
            "ca.capital_loss.prior_nonresident_recalc_required",
            "us.schd.ws.carryover.l8",
            "us.schd.ws.carryover.l13",
            "us.capital_sales.*.*",
            "us.1099-b.*.*",
            "ca.capital_sales.*.*",
            "us.schd.l0.qof",
            "us.schd.l4",
            "us.schd.l5",
            "us.schd.l11",
            "us.schd.l12",
            "ca.schd.l2.d",
            "ca.schd.l2.e",
            "ca.schd.qsbs_adjustment",
            "ca.schd.qof_adjustment",
            "ca.ftb3805e.*",
            "ca.schd.like_kind_exchange",
            "ca.schd.ric_undistributed_gain",
            "ca.schd.assisted_housing_deferral",
            "ca.schd.patent_capital_asset",
            "ca.schd.pre1987_basis_difference",
            "ca.schd.carryback_claimed",
        ],
        |c| {
            // 1. Incoming carryover confirmation guard
            let fed_co = (c.get_money("us.schd.ws.carryover.l8")
                + c.get_money("us.schd.ws.carryover.l13"))
            .round_dollars();
            let has_ca_prior_info = direct_prior_carryover(c).is_some()
                || !c.get("ca.capital_loss.prior.schd_l8").is_absent()
                || !c.get("ca.capital_loss.prior.schd_l11").is_absent()
                || c.get_bool("ca.capital_loss.same_as_federal");
            if fed_co > Money::ZERO && !has_ca_prior_info {
                c.emit_unsupported(
                    "Confirm whether incoming 2025 -> 2026 California capital loss carryover equals federal carryover or supply California prior-year carryover inputs",
                    vec!["ca.capital_loss.same_as_federal".into()],
                    Some(C_SCHD_L6.into()),
                );
            }

            // 2. Prior-year nonresident carryover recalculation (FTB Pub. 1100)
            if c.get_bool("ca.capital_loss.prior_nonresident_recalc_required") {
                c.emit_unsupported(
                    "Prior-year capital loss carryovers arising while nonresident require FTB Pub. 1100 recalculation (Schedule D (540NR))",
                    vec!["ca.capital_loss.prior_nonresident_recalc_required".into()],
                    Some(C_SCHD_SCOPE.into()),
                );
            }

            // 3 & 4 & 6. Lot-level QSBS (§ 1202), QOF (§ 1400Z), and straddle (§ 1092) flags
            for root in ["us.capital_sales", "us.1099-b", "ca.capital_sales"] {
                for key in collect_lot_keys(c, root) {
                    let p = format!("{root}.{key}");
                    if c.get_bool(&format!("{p}.section1202")) {
                        c.emit_unsupported(
                            "Qualified Small Business Stock (IRC §§ 1045/1202) nonconformity requires full California gain inclusion and is unsupported",
                            vec![format!("{p}.section1202")],
                            Some(C_SCHD_SCOPE.into()),
                        );
                    }
                    if c.get_bool(&format!("{p}.qof")) {
                        c.emit_unsupported(
                            "Qualified Opportunity Fund (IRC §§ 1400Z-1/1400Z-2) nonconformity is unsupported",
                            vec![format!("{p}.qof")],
                            Some(C_SCHD_SCOPE.into()),
                        );
                    }
                    if c.get_bool(&format!("{p}.straddle")) {
                        c.emit_unsupported(
                            "IRC § 1092 straddles (Form 6781) are outside TY2026 Schedule D (540) scope",
                            vec![format!("{p}.straddle")],
                            Some(C_SCHD_SCOPE.into()),
                        );
                    }
                }
            }
            if c.get_money("ca.schd.qsbs_adjustment") != Money::ZERO {
                c.emit_unsupported(
                    "Qualified Small Business Stock (IRC §§ 1045/1202) adjustment is unsupported in TY2026",
                    vec!["ca.schd.qsbs_adjustment".into()],
                    Some(C_SCHD_SCOPE.into()),
                );
            }
            if c.get_bool("us.schd.l0.qof") || c.get_money("ca.schd.qof_adjustment") != Money::ZERO
            {
                c.emit_unsupported(
                    "Qualified Opportunity Fund (IRC §§ 1400Z-1/1400Z-2) nonconformity is unsupported in TY2026",
                    vec!["us.schd.l0.qof".into(), "ca.schd.qof_adjustment".into()],
                    Some(C_SCHD_SCOPE.into()),
                );
            }

            // 5. California and federal Schedule(s) K-1
            if c.get_money("ca.schd.l2.d") != Money::ZERO
                || c.get_money("ca.schd.l2.e") != Money::ZERO
                || c.get_money("us.schd.l5") != Money::ZERO
                || c.get_money("us.schd.l12") != Money::ZERO
            {
                c.emit_unsupported(
                    "Schedule(s) K-1 (100S, 541, 565, 568) capital gains/losses on Schedule D Line 2 are unsupported in TY2026",
                    vec!["ca.schd.l2.d".into(), "ca.schd.l2.e".into()],
                    Some(C_SCHD_L2.into()),
                );
            }

            // 6. Installment sales (FTB 3805E), like-kind exchanges, Form 4684/4797/6252/6781/8824
            for (k, v) in c.query("ca.ftb3805e.*") {
                if is_active_val(v) {
                    c.emit_unsupported(
                        "Installment sale gain reporting (Form FTB 3805E) is unsupported in TY2026",
                        vec![k.to_owned()],
                        Some(C_SCHD_SCOPE.into()),
                    );
                }
            }
            if c.get_bool("ca.schd.like_kind_exchange")
                || c.get_money("us.schd.l4") != Money::ZERO
                || c.get_money("us.schd.l11") != Money::ZERO
            {
                c.emit_unsupported(
                    "Installment sales, like-kind exchanges (Form 8824), casualties (Form 4684), straddles (Form 6781), and Schedule D-1 / Form 4797 are unsupported in TY2026",
                    vec!["us.schd.l4".into(), "us.schd.l11".into()],
                    Some(C_SCHD_SCOPE.into()),
                );
            }

            // 7. Specialty capital regimes
            if c.get_money("ca.schd.ric_undistributed_gain") != Money::ZERO {
                c.emit_unsupported(
                    "Form 2439 undistributed RIC capital gains are excluded from Schedule D (540) and unsupported in TY2026",
                    vec!["ca.schd.ric_undistributed_gain".into()],
                    Some(C_SCHD_L3.into()),
                );
            }
            for (id, msg) in [
                (
                    "ca.schd.assisted_housing_deferral",
                    "Assisted housing gain deferral (R&TC § 18041.5) is unsupported in TY2026",
                ),
                (
                    "ca.schd.patent_capital_asset",
                    "Self-created patent/invention disposition (IRC § 1221(a)(3) nonconformity) is unsupported in TY2026",
                ),
                (
                    "ca.schd.pre1987_basis_difference",
                    "Pre-1987 inherited or S-Corp basis differences are unsupported in TY2026",
                ),
                (
                    "ca.schd.carryback_claimed",
                    "Capital loss carrybacks are prohibited in California",
                ),
            ] {
                if c.get_bool(id) {
                    c.emit_unsupported(msg, vec![id.into()], Some(C_SCHD_SCOPE.into()));
                }
            }

            Value::Bool(true)
        },
    )?;

    Ok(())
}

/// Registers interview questions for California Schedule D (540), HSA capital gains/losses,
/// and incoming California capital loss carryovers.
pub fn interview(registry: &mut InterviewRegistry) {
    registry.register_question(
        QuestionDef::new(
            "ca.hsa.capital_gain",
            QuestionKind::Money,
            "california",
            "Net capital gain or (loss) realized inside Health Savings Account (HSA)",
        )
        .with_help("California does not conform to IRC § 223 HSA tax deferral; net capital gains or losses realized inside an HSA flow through Schedule D (540) Line 1.")
        .with_citation(C_SCHD_L1),
    );
    registry.register_question(
        QuestionDef::new(
            "ca.hsa.capital_loss",
            QuestionKind::Money,
            "california",
            "Capital loss realized inside Health Savings Account (HSA) (positive magnitude)",
        )
        .with_citation(C_SCHD_L1),
    );
    registry.register_question(
        QuestionDef::new(
            "ca.capital_loss.same_as_federal",
            QuestionKind::Bool,
            "california",
            "Confirm incoming 2025 -> 2026 California capital loss carryover equals federal carryover",
        )
        .with_help("California does not split short-term/long-term carryovers and may differ from federal if prior-year CA AGI, standard/itemized deductions, or asset bases differed.")
        .with_citation(C_SCHD_L6),
    );
    for (id, kind, label) in [
        (
            "ca.schd.filed",
            QuestionKind::Bool,
            "Force completion of California Schedule D (540)",
        ),
        (
            "ca.capital_loss.prior.direct_carryover",
            QuestionKind::Money,
            "2025 California capital loss carryover entering 2026 (direct entry)",
        ),
        (
            "ca.capital_loss.prior.agi",
            QuestionKind::Money,
            "Prior-year (2025) Form 540 line 17 (California AGI)",
        ),
        (
            "ca.capital_loss.prior.deduction",
            QuestionKind::Money,
            "Prior-year (2025) Form 540 line 18 (California deduction)",
        ),
        (
            "ca.capital_loss.prior.schd_l8",
            QuestionKind::Money,
            "Prior-year (2025) California Schedule D (540) line 8",
        ),
        (
            "ca.capital_loss.prior.schd_l11",
            QuestionKind::Money,
            "Prior-year (2025) California Schedule D (540) line 11",
        ),
        (
            "ca.capital_loss.prior_nonresident_recalc_required",
            QuestionKind::Bool,
            "Any portion of 2025 capital loss carryover arose while nonresident (FTB Pub. 1100)",
        ),
        (
            "ca.schd.l2.d",
            QuestionKind::Money,
            "Net loss from California Schedule(s) K-1 (100S, 541, 565, 568)",
        ),
        (
            "ca.schd.l2.e",
            QuestionKind::Money,
            "Net gain from California Schedule(s) K-1 (100S, 541, 565, 568)",
        ),
    ] {
        registry.register_question(
            QuestionDef::new(id, kind, "california", label).with_citation(C_SCHD),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::Severity;
    use t4a_state::StateModule;

    fn d(dollars: i64) -> Value {
        Value::Money(Money::from_dollars(dollars))
    }

    fn eval_schd(status: &str, facts: &[(&str, Value)]) -> Graph {
        let mut g = Graph::new();
        crate::rules::California2026.register_rules(&mut g).unwrap();
        g.set_value("us.filing_status", Value::Text(status.into()));
        g.set_value("ca.residency", Value::Text("full_year_resident".into()));
        g.set_value("ca.health_coverage.full_year", Value::Bool(true));
        for (id, v) in facts {
            g.set_value(*id, v.clone());
        }
        g.recompute_all();
        g
    }

    #[test]
    fn unit_half_up_rounding_and_explicit_rows_and_direct_summary() {
        // Explicit row 1a via (b)/(c), row 1v via direct (d), direct federal broker summary us.schd.l8a.h,
        // and half-up rounding on ca.capital_sales.0.
        let g = eval_schd(
            "single",
            &[
                ("us.f1040.l11b", d(100_000)),
                ("us.f1040.l7a", d(1_000)),
                ("ca.schd.l1.a.b", d(5_000)),
                ("ca.schd.l1.a.c", d(3_500)), // +$1,500 gain
                ("ca.schd.l1.v.d", d(400)),   // -$400 loss
                ("us.schd.l8a.h", d(1_000)),  // +$1,000 gain
                (
                    "ca.capital_sales.0.proceeds",
                    Value::Money(Money::from_cents(20_050)),
                ), // rounds to $201
                ("ca.capital_sales.0.basis", d(100)), // +$101 gain
                ("ca.capital_sales.0.selling_expenses", d(1)), // net +$100 gain
            ],
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
        assert_eq!(
            g.get_value("ca.schd.l1.d").as_money(),
            Some(Money::from_dollars(400))
        );
        assert_eq!(
            g.get_value("ca.schd.l1.e").as_money(),
            Some(Money::from_dollars(2_600))
        );
        assert_eq!(
            g.get_value("ca.schd.l8").as_money(),
            Some(Money::from_dollars(2_200))
        );
        assert_eq!(
            g.get_value("ca.schd.l12b").as_money(),
            Some(Money::from_dollars(1_200))
        );
        assert_eq!(
            g.get_value("ca.schca.l7a.c").as_money(),
            Some(Money::from_dollars(1_200))
        );
        assert_eq!(
            g.get_value("ca.schd.ws.next_carryover.l8").as_money(),
            Some(Money::ZERO)
        );
    }

    #[test]
    fn unit_hsa_loss_and_direct_l6_and_same_as_federal() {
        // 1) ca.hsa.capital_gain + ca.hsa.capital_loss + ca.schd.direct_l6
        let g = eval_schd(
            "single",
            &[
                ("us.f1040.l11b", d(60_000)),
                ("us.f1040.l7a", d(0)),
                ("ca.hsa.capital_gain", d(500)),
                ("ca.hsa.capital_loss", d(2_000)), // net -$1,500
                ("ca.schd.direct_l6", d(2_000)),   // total -$3,500 loss -> -$3,000 allowed, $500 co
            ],
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
        assert_eq!(
            g.get_value("ca.schd.l1.d").as_money(),
            Some(Money::from_dollars(1_500))
        );
        assert_eq!(
            g.get_value("ca.schd.l6").as_money(),
            Some(Money::from_dollars(2_000))
        );
        assert_eq!(
            g.get_value("ca.schd.l8").as_money(),
            Some(Money::from_dollars(-3_500))
        );
        assert_eq!(
            g.get_value("ca.schd.l9").as_money(),
            Some(Money::from_dollars(-3_000))
        );
        assert_eq!(
            g.get_value("ca.schd.l12a").as_money(),
            Some(Money::from_dollars(3_000))
        );
        assert_eq!(
            g.get_value("ca.schd.ws.next_carryover.l8").as_money(),
            Some(Money::from_dollars(500))
        );

        // 2) same_as_federal = true with no CA differences -> ca.schd.required = false
        let g_same = eval_schd(
            "single",
            &[
                ("us.f1040.l11b", d(60_000)),
                ("us.schd.ws.carryover.l8", d(1_000)),
                ("us.schd.ws.carryover.l13", d(3_000)),
                ("us.f1040.l7a", d(-3_000)),
                ("ca.capital_loss.same_as_federal", Value::Bool(true)),
                ("us.capital_sales.0.proceeds", d(1_000)),
                ("us.capital_sales.0.basis", d(1_000)),
            ],
        );
        assert!(
            !g_same
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
        assert_eq!(
            g_same.get_value("ca.schd.l6").as_money(),
            Some(Money::from_dollars(4_000))
        );
        assert_eq!(g_same.get_value("ca.schd.required"), &Value::Bool(false));
        assert!(
            !g_same
                .get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Info
                    && diag.ids.contains(&"ca.schd.required".into()))
        );
    }

    #[test]
    fn unit_unsupported_gates_for_carryover_and_specialty_forms() {
        let cases: Vec<Vec<(&str, Value)>> = vec![
            // Unconfirmed federal carryover
            vec![("us.schd.ws.carryover.l13", d(4_000))],
            // Incomplete prior-year records (missing schd_l11 / agi / deduction)
            vec![("ca.capital_loss.prior.schd_l8", d(-5_000))],
            // Inconsistent prior-year records (|l11| > |l8|)
            vec![
                ("ca.capital_loss.prior.agi", d(50_000)),
                ("ca.capital_loss.prior.deduction", d(5_706)),
                ("ca.capital_loss.prior.schd_l8", d(-2_000)),
                ("ca.capital_loss.prior.schd_l11", d(-3_000)),
            ],
            // K-1 Schedule D line 2
            vec![("ca.schd.l2.e", d(1_000))],
            vec![("ca.schd.l2.d", d(1_000))],
            // QSBS & QOF & Straddle & FTB 3805E & Like-kind & Form 2439 & Carryback
            vec![("us.capital_sales.0.section1202", Value::Bool(true))],
            vec![("us.schd.l0.qof", Value::Bool(true))],
            vec![("us.1099-b.0.straddle", Value::Bool(true))],
            vec![("ca.ftb3805e.installment_gain", d(2_000))],
            vec![("ca.schd.like_kind_exchange", Value::Bool(true))],
            vec![("ca.schd.ric_undistributed_gain", d(500))],
            vec![("ca.schd.carryback_claimed", Value::Bool(true))],
            vec![(
                "ca.capital_loss.prior_nonresident_recalc_required",
                Value::Bool(true),
            )],
        ];
        for (i, facts) in cases.into_iter().enumerate() {
            let mut all = vec![("us.f1040.l11b", d(50_000))];
            all.extend(facts);
            let g = eval_schd("single", &all);
            assert!(
                g.get_diagnostics()
                    .iter()
                    .any(|diag| diag.severity == Severity::Unsupported),
                "case #{i} should emit Unsupported"
            );
        }
    }
}
