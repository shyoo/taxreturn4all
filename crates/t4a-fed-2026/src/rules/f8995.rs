//! Form 8995 — Qualified Business Income Deduction (`Rev. Proc. 2025-32 § 4.26`,
//! `P.L. 119-21 § 70105`, `IRC § 199A(a), (i)`).

use super::money;
use crate::Params;
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_money::{ExactRate, Money};
use t4a_tax_kernel::credits_retirement::{
    F8995Params, compute_f8995_business_qbi, compute_f8995_component, compute_f8995_deduction,
    compute_f8995_reit_ptp_component,
};

fn exact_rate(r: t4a_money::Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

const CITE: &str = "irs.rp-25-32.2025 § 4.26, pp. 21-22; congress.pl119-21.2025 § 70105, pp. 91-92; congress.usc26.2026 § 199A(a),(i); irs.i8995.2025";
const BUSINESS_SLOTS: usize = 5;

fn business_qbi(c: &EvalContext, idx: usize) -> Money {
    let prefix = format!("us.schc.{idx}");
    if let Some(direct) = c.get(&format!("us.f8995.l1.{idx}.c_input")).as_money() {
        return direct;
    }
    if c.get_bool(&format!("{prefix}.statutory_employee"))
        || c.get(&format!("{prefix}.is_qbi_eligible")).as_bool() == Some(false)
    {
        return Money::ZERO;
    }
    let net = c.get_money(&format!("{prefix}.l31"));
    let owner = c.get_str(&format!("{prefix}.owner")).unwrap_or("taxpayer");
    let person = if owner == "spouse" {
        "spouse"
    } else {
        "taxpayer"
    };
    let person_np = c.get_money(&format!("us.schc.{person}.net_profit"));
    let person_se_tax = c.get_money(&format!("us.schse.{person}.l12"));
    let total_np = c.get_money("us.schc.total_net_profit");
    let total_hi = c.get_money("us.f7206.l14");
    let excluded_tips = c.get_money(&format!("{prefix}.excluded_section_224_qualified_tips"));
    Money::from_cents(compute_f8995_business_qbi(
        net.cents(),
        person_np.cents(),
        person_se_tax.cents(),
        total_np.cents(),
        total_hi.cents(),
        excluded_tips.cents(),
    ))
}

fn is_active_business(c: &EvalContext, idx: usize) -> bool {
    c.get_bool(&format!("us.schc.{idx}.materially_participated"))
        || c.get_bool(&format!("us.schc.{idx}.active"))
        || c.get_bool(&format!("us.f8995.l1.{idx}.is_active"))
}

/// Registers Form 8995 lines (`l1.*.c`, `l4..l15`, `l16` carryover loss).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    g.register_input(
        "us.f8995.l3",
        "Prior-year qualified business net loss carryforward",
    );
    g.register_input("us.f8995.l8", "Prior-year REIT/PTP net loss carryforward");
    g.register_input(
        "us.qbi.reit_ptp",
        "Direct qualified REIT dividends and PTP income",
    );
    g.register_input("us.f8995.l1.*.c_input", "Direct business QBI override");
    g.register_input(
        "us.f8995.l1.*.is_active",
        "Direct § 469(h) material participation flag",
    );

    for idx in 0..BUSINESS_SLOTS {
        let l31 = format!("us.schc.{idx}.l31");
        let owner = format!("us.schc.{idx}.owner");
        let stat = format!("us.schc.{idx}.statutory_employee");
        let elig = format!("us.schc.{idx}.is_qbi_eligible");
        let tips = format!("us.schc.{idx}.excluded_section_224_qualified_tips");
        let direct = format!("us.f8995.l1.{idx}.c_input");
        money(
            g,
            &format!("us.f8995.l1.{idx}.c"),
            &format!("Form 8995 business {idx} QBI"),
            "Net profit less allocable SE deduction, SE health insurance, and § 224 qualified tips",
            CITE,
            &[
                l31.as_str(),
                owner.as_str(),
                stat.as_str(),
                elig.as_str(),
                tips.as_str(),
                direct.as_str(),
                "us.schc.taxpayer.net_profit",
                "us.schc.spouse.net_profit",
                "us.schc.total_net_profit",
                "us.schse.taxpayer.l12",
                "us.schse.spouse.l12",
                "us.f7206.l14",
            ],
            move |c| business_qbi(c, idx),
        )?;
    }

    money(
        g,
        "us.f8995.l4",
        "Total qualified business income or (loss)",
        "Sum of Form 8995 lines 1(c) (Schedule C + Schedule K-1) + line 3 prior-year QBI loss",
        CITE,
        &[
            "us.f8995.l1.0.c",
            "us.f8995.l1.1.c",
            "us.f8995.l1.2.c",
            "us.f8995.l1.3.c",
            "us.f8995.l1.4.c",
            "us.k1.qbi.0.income",
            "us.k1.qbi.1.income",
            "us.k1.qbi.2.income",
            "us.k1.qbi.3.income",
            "us.k1.qbi.4.income",
            "us.f8995.l3",
        ],
        |c| {
            let sum_biz: Money = (0..BUSINESS_SLOTS)
                .map(|i| c.get_money(&format!("us.f8995.l1.{i}.c")))
                .sum();
            let sum_k1: Money = (0..super::k1::MAX_K1_FORMS)
                .map(|i| c.get_money(&format!("us.k1.qbi.{i}.income")))
                .sum();
            let prior = -c.get_money("us.f8995.l3").abs();
            sum_biz + sum_k1 + prior
        },
    )?;

    money(
        g,
        "us.f8995.l5",
        "QBI component (20% of positive line 4)",
        "max(0, round(0.20 * line 4))",
        CITE,
        &["us.f8995.l4"],
        |c| {
            Money::from_cents(compute_f8995_component(
                c.get_money("us.f8995.l4").cents(),
                exact_rate(Params::load().qbi.rate),
            ))
        },
    )?;

    money(
        g,
        "us.f8995.l6",
        "Qualified REIT dividends and PTP income",
        "Sum of 1099-DIV box 5, Schedule K-1 REIT dividends, and direct REIT/PTP income",
        CITE,
        &[
            "us.1099-div.*.box5",
            "us.k1.total_reit_dividends",
            "us.qbi.reit_ptp",
        ],
        |c| {
            c.sum_money("us.1099-div.*.box5")
                + c.get_money("us.k1.total_reit_dividends")
                + c.get_money("us.qbi.reit_ptp")
        },
    )?;

    money(
        g,
        "us.f8995.l9",
        "20% REIT/PTP component",
        "max(0, round(0.20 * (line 6 + line 8)))",
        CITE,
        &["us.f8995.l6", "us.f8995.l8"],
        |c| {
            Money::from_cents(compute_f8995_reit_ptp_component(
                c.get_money("us.f8995.l6").cents(),
                c.get_money("us.f8995.l8").cents(),
                exact_rate(Params::load().qbi.rate),
            ))
        },
    )?;

    money(
        g,
        "us.f8995.l10",
        "Total qualified business income component",
        "Form 8995 line 5 + line 9",
        CITE,
        &["us.f8995.l5", "us.f8995.l9"],
        |c| c.get_money("us.f8995.l5") + c.get_money("us.f8995.l9"),
    )?;

    money(
        g,
        "us.f8995.l11",
        "Taxable income before QBI deduction",
        "max(0, AGI - pre-§68 itemized/standard deduction - § 170(p) non-itemizer charity - Schedule 1-A deductions) per § 199A(e)(1)",
        CITE,
        &[
            "us.f1040.l11b",
            "us.filing_status",
            "us.itemizes_deductions",
            "us.scha.itemize_election",
            "us.f1040.l12b",
            "us.scha.ws.pre_sec68_total",
            "us.std_deduction.total",
            "us.charity.non_itemizer_cash",
            "us.sch1a.l38",
        ],
        |c| {
            let agi = c.get_money("us.f1040.l11b");
            let pre_sec68 = c.get_money("us.scha.ws.pre_sec68_total");
            let std_ded = c.get_money("us.std_deduction.total");
            let mfs_req = c.get_bool("us.f1040.l12b");
            let exp = c.get("us.itemizes_deductions").as_bool();
            let elec = c.get("us.scha.itemize_election").as_bool();
            let itemizes_pre = if mfs_req || exp == Some(true) || elec == Some(true) {
                true
            } else if exp == Some(false) || elec == Some(false) {
                false
            } else {
                pre_sec68 > std_ded
            };
            let (ded_12e, non_item_charity) = if itemizes_pre {
                (pre_sec68, Money::ZERO)
            } else {
                let cash = c.get_money("us.charity.non_itemizer_cash").non_negative();
                let charity = if cash.is_zero() || mfs_req {
                    Money::ZERO
                } else {
                    let p = Params::load();
                    let cap = p.charity_cap(super::status(c));
                    let agi_cap = agi
                        .non_negative()
                        .mul_rate(p.charity_non_itemizer.agi_limit_rate)
                        .round_dollars();
                    cash.min(cap).min(agi_cap)
                };
                (std_ded, charity)
            };
            (agi - ded_12e - non_item_charity - c.get_money("us.sch1a.l38")).non_negative()
        },
    )?;

    money(
        g,
        "us.f8995.l12",
        "Net capital gain for Form 8995",
        "Qualified dividends plus net capital gain (min(Sch D l15, l16) >= 0 or direct CGD)",
        CITE,
        &[
            "us.f1040.l3a",
            "us.capital.schedule_required",
            "us.schd.l15",
            "us.schd.l16",
            "us.documents.capital_gain_distributions",
            "us.f8814.total_l10",
        ],
        |c| {
            let ncg = if c.get_bool("us.capital.schedule_required") {
                c.get_money("us.schd.l15")
                    .min(c.get_money("us.schd.l16"))
                    .non_negative()
            } else {
                (c.get_money("us.documents.capital_gain_distributions")
                    + c.get_money("us.f8814.total_l10"))
                .non_negative()
            };
            c.get_money("us.f1040.l3a").non_negative() + ncg
        },
    )?;

    money(
        g,
        "us.f8995.l13",
        "Form 8995 ordinary taxable income",
        "max(0, line 11 - line 12)",
        CITE,
        &["us.f8995.l11", "us.f8995.l12"],
        |c| (c.get_money("us.f8995.l11") - c.get_money("us.f8995.l12")).non_negative(),
    )?;

    money(
        g,
        "us.f8995.l14",
        "Form 8995 taxable income limitation (20% of line 13)",
        "round(0.20 * line 13)",
        CITE,
        &["us.f8995.l13"],
        |c| {
            Money::from_cents(compute_f8995_component(
                c.get_money("us.f8995.l13").cents(),
                exact_rate(Params::load().qbi.rate),
            ))
        },
    )?;

    money(
        g,
        "us.f8995.l15",
        "Qualified business income deduction",
        "min(line 10, line 14), overridden to $400 if active § 469(h) QBI >= $1,000 (§ 199A(i)); delegates to Form 8995-A when above threshold or specialized inputs apply",
        CITE,
        &[
            "us.filing_status",
            "us.f8995a.active",
            "us.f8995a.l41",
            "us.f8995.l10",
            "us.f8995.l11",
            "us.f8995.l14",
            "us.f8995.l1.0.c",
            "us.f8995.l1.1.c",
            "us.f8995.l1.2.c",
            "us.f8995.l1.3.c",
            "us.f8995.l1.4.c",
            "us.schc.0.materially_participated",
            "us.schc.1.materially_participated",
            "us.schc.2.materially_participated",
            "us.schc.3.materially_participated",
            "us.schc.4.materially_participated",
            "us.schc.0.active",
            "us.schc.1.active",
            "us.schc.2.active",
            "us.schc.3.active",
            "us.schc.4.active",
            "us.f8995.l1.0.is_active",
            "us.f8995.l1.1.is_active",
            "us.f8995.l1.2.is_active",
            "us.f8995.l1.3.is_active",
            "us.f8995.l1.4.is_active",
            "us.k1.qbi.0.income",
            "us.k1.qbi.1.income",
            "us.k1.qbi.2.income",
            "us.k1.qbi.3.income",
            "us.k1.qbi.4.income",
            "us.k1.qbi.0.is_active",
            "us.k1.qbi.1.is_active",
            "us.k1.qbi.2.is_active",
            "us.k1.qbi.3.is_active",
            "us.k1.qbi.4.is_active",
        ],
        |c| {
            if c.get_bool("us.f8995a.active") {
                return c.get_money("us.f8995a.l41");
            }
            let p = Params::load();
            let l10 = c.get_money("us.f8995.l10");
            let schc_active: Money = (0..BUSINESS_SLOTS)
                .filter(|&i| is_active_business(c, i))
                .map(|i| c.get_money(&format!("us.f8995.l1.{i}.c")))
                .sum();
            let k1_active: Money = (0..super::k1::MAX_K1_FORMS)
                .filter(|&i| c.get_bool(&format!("us.k1.qbi.{i}.is_active")))
                .map(|i| c.get_money(&format!("us.k1.qbi.{i}.income")))
                .sum();
            let active_qbi = schc_active + k1_active;
            let kp = F8995Params {
                qbi_rate: exact_rate(p.qbi.rate),
                active_qbi_min_threshold_cents: p.qbi.active_qbi_min_threshold.cents(),
                active_qbi_min_deduction_cents: p.qbi.active_qbi_min_deduction.cents(),
            };
            Money::from_cents(compute_f8995_deduction(
                l10.cents(),
                c.get_money("us.f8995.l14").cents(),
                active_qbi.cents(),
                kp,
            ))
        },
    )?;

    Ok(())
}
