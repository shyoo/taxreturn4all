//! Schedule SE — Self-Employment Tax (`irs.f1040es.2026`, `irs.p505.2026`, `irs.i1040sse.2025`).

use super::money;
use crate::Params;
use t4a_graph::{Graph, GraphError};
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::core_forms::{
    SeTaxParams, compute_schse_deductible_half, compute_schse_medicare_tax,
    compute_schse_net_earnings, compute_schse_ss_tax,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn se_params(p: &Params) -> SeTaxParams {
    SeTaxParams {
        net_earnings_factor: to_exact(p.se_tax.net_earnings_factor),
        min_net_earnings_cents: p.se_tax.min_net_earnings.cents(),
        ss_wage_base_cents: p.se_tax.ss_wage_base.cents(),
        ss_rate: to_exact(p.se_tax.ss_rate),
        medicare_rate: to_exact(p.se_tax.medicare_rate),
        deductible_fraction: to_exact(p.se_tax.deductible_fraction),
    }
}

const CITE: &str =
    "irs.f1040es.2026, pp. 2, 9; irs.p505.2026, pp. 2, 23-24; irs.f1040sse.2025; irs.i1040sse.2025";

/// Registers taxpayer, spouse, and joint Schedule SE lines (`l4a`, `l10`, `l11`, `l12`, `l13`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.schse.taxpayer.church_wages",
            "Taxpayer church employee income",
        ),
        (
            "us.schse.spouse.church_wages",
            "Spouse church employee income",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    for person in ["taxpayer", "spouse"] {
        let np_id = format!("us.schc.{person}.net_profit");
        let k1_se_id = format!("us.k1.se_earnings.{person}");
        let w2_ss_id = format!("us.documents.w2_ss_wages.{person}");
        let church_id = format!("us.schse.{person}.church_wages");

        let (np_c, k1_c, ch_c) = (np_id.clone(), k1_se_id.clone(), church_id.clone());
        money(
            g,
            &format!("us.schse.{person}.l4a"),
            &format!("{person} net earnings from self-employment"),
            "92.35% of net SE profit + 1065 K-1 Box 14A if >= $400",
            CITE,
            &[np_id.as_str(), k1_se_id.as_str(), church_id.as_str()],
            move |c| {
                let p = se_params(Params::load());
                let gross = c.get_money(&np_c) + c.get_money(&k1_c) + c.get_money(&ch_c);
                Money::from_cents(compute_schse_net_earnings(gross.cents(), p))
            },
        )?;

        let l4a_id = format!("us.schse.{person}.l4a");
        let (l4a_c, w2_c) = (l4a_id.clone(), w2_ss_id.clone());
        money(
            g,
            &format!("us.schse.{person}.l10"),
            &format!("{person} Social Security SE tax"),
            "12.4% up to remaining $184,500 SS wage base",
            CITE,
            &[l4a_id.as_str(), w2_ss_id.as_str()],
            move |c| {
                let p = se_params(Params::load());
                Money::from_cents(compute_schse_ss_tax(
                    c.get_money(&l4a_c).cents(),
                    c.get_money(&w2_c).cents(),
                    p,
                ))
            },
        )?;

        let l4a_c = l4a_id.clone();
        money(
            g,
            &format!("us.schse.{person}.l11"),
            &format!("{person} Medicare SE tax"),
            "2.9% on all net earnings from self-employment",
            CITE,
            &[l4a_id.as_str()],
            move |c| {
                let p = se_params(Params::load());
                Money::from_cents(compute_schse_medicare_tax(c.get_money(&l4a_c).cents(), p))
            },
        )?;

        let l10_id = format!("us.schse.{person}.l10");
        let l11_id = format!("us.schse.{person}.l11");
        let (l10_c, l11_c) = (l10_id.clone(), l11_id.clone());
        money(
            g,
            &format!("us.schse.{person}.l12"),
            &format!("{person} total self-employment tax"),
            "Schedule SE line 10 + line 11",
            CITE,
            &[l10_id.as_str(), l11_id.as_str()],
            move |c| c.get_money(&l10_c) + c.get_money(&l11_c),
        )?;
    }

    money(
        g,
        "us.schse.l4a",
        "Combined net earnings from self-employment",
        "Taxpayer + spouse Schedule SE line 4a",
        CITE,
        &["us.schse.taxpayer.l4a", "us.schse.spouse.l4a"],
        |c| c.get_money("us.schse.taxpayer.l4a") + c.get_money("us.schse.spouse.l4a"),
    )?;

    money(
        g,
        "us.schse.l12",
        "Total self-employment tax",
        "Taxpayer + spouse Schedule SE line 12 (-> Schedule 2 line 4)",
        CITE,
        &["us.schse.taxpayer.l12", "us.schse.spouse.l12"],
        |c| c.get_money("us.schse.taxpayer.l12") + c.get_money("us.schse.spouse.l12"),
    )?;

    money(
        g,
        "us.schse.l13",
        "Deductible part of self-employment tax",
        "50% of Schedule SE line 12 rounded to whole dollars (-> Schedule 1 line 15)",
        CITE,
        &["us.schse.l12"],
        |c| {
            let p = Params::load();
            Money::from_cents(compute_schse_deductible_half(
                c.get_money("us.schse.l12").cents(),
                to_exact(p.se_tax.deductible_fraction),
            ))
        },
    )?;

    Ok(())
}
