//! Schedule 3 — Additional Credits and Payments (`irs.f1040s3.2025`,
//! `P.L. 119-21 §§ 70501-70506`, `IRC §§ 3101(a), 6413(c)`).

use super::{copy, money};
use crate::Params;
use t4a_graph::{Graph, GraphError};
use t4a_money::Money;
use t4a_tax_kernel::core_forms::{
    compute_sch3_excess_ss_withheld, compute_sch3_part1_total, compute_sch3_part2_total,
};

const CITE: &str = "irs.f1040s3.2025, pp. 1-2; congress.pl119-21.2025 §§ 70501-70506, pp. 180-181; irs.f1040es.2026, p. 2";

/// Registers Schedule 3 nonrefundable credits (`l1`, `l4`, `l8`) and refundable payments (`l10`, `l11`, `l15`),
/// plus explicit `Unsupported`/terminated boundaries for clean energy credits.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.f5695.residential_clean_energy",
            "Terminated § 25D residential clean energy property (Schedule 3 line 5a)",
        ),
        (
            "us.f5695.energy_efficient_home",
            "Terminated § 25C energy efficient home improvement (Schedule 3 line 5b)",
        ),
        (
            "us.f8936.clean_vehicle_credit",
            "Terminated § 30D clean vehicle credit (Schedule 3 line 6f)",
        ),
        (
            "us.f8936.previously_owned_credit",
            "Terminated § 25E previously owned clean vehicle credit (Schedule 3 line 6m)",
        ),
        (
            "us.f3800.commercial_clean_vehicle",
            "Terminated § 45W qualified commercial clean vehicle credit (Schedule 3 line 6a)",
        ),
        (
            "us.f8911.alternative_fuel_refueling",
            "§ 30C alternative fuel refueling credit (terminates after 2026-06-30, line 6j)",
        ),
        ("us.sch3.l5a_input", "Direct Schedule 3 line 5a entry"),
        ("us.sch3.l5b_input", "Direct Schedule 3 line 5b entry"),
        ("us.sch3.l6a_input", "Direct Schedule 3 line 6a entry"),
        ("us.sch3.l6f_input", "Direct Schedule 3 line 6f entry"),
        ("us.sch3.l6j_input", "Direct Schedule 3 line 6j entry"),
        ("us.sch3.l6m_input", "Direct Schedule 3 line 6m entry"),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    copy(g, "us.sch3.l2", "us.f2441.l11", CITE)?;
    copy(g, "us.sch3.l3", "us.f8863.l19", CITE)?;
    copy(g, "us.sch3.l4", "us.f8880.l12", CITE)?;
    copy(g, "us.sch3.l5a", "us.f5695.l3", CITE)?;
    copy(g, "us.sch3.l6c", "us.f8839.l18a", CITE)?;
    money(
        g,
        "us.sch3.l6d",
        "Schedule 3 line 6d: Credit for the elderly or the disabled",
        "Zero unless entered (Schedule R unsupported)",
        CITE,
        &[],
        |_| Money::ZERO,
    )?;
    money(
        g,
        "us.sch3.l6l",
        "Schedule 3 line 6l: Form 8978 / other prior credits before Form 2441 and Form 8863",
        "Zero in current scope",
        CITE,
        &[],
        |_| Money::ZERO,
    )?;

    money(
        g,
        "us.sch3.clean_energy_check",
        "Terminated TY2026 clean energy credit boundary check",
        "Checks terminated §§ 25C, 25D, 25E, 30D, 45W and sunsetting § 30C credits",
        CITE,
        &[
            "us.f5695.residential_clean_energy",
            "us.f5695.energy_efficient_home",
            "us.f8936.clean_vehicle_credit",
            "us.f8936.previously_owned_credit",
            "us.f3800.commercial_clean_vehicle",
            "us.f8911.alternative_fuel_refueling",
            "us.sch3.l5a_input",
            "us.sch3.l5b_input",
            "us.sch3.l6a_input",
            "us.sch3.l6f_input",
            "us.sch3.l6j_input",
            "us.sch3.l6m_input",
        ],
        |c| {
            let expired = [
                ("us.f5695.residential_clean_energy", "§ 25D (line 5a)"),
                ("us.sch3.l5a_input", "§ 25D (line 5a)"),
                ("us.f5695.energy_efficient_home", "§ 25C (line 5b)"),
                ("us.sch3.l5b_input", "§ 25C (line 5b)"),
                ("us.f8936.clean_vehicle_credit", "§ 30D (line 6f)"),
                ("us.sch3.l6f_input", "§ 30D (line 6f)"),
                ("us.f8936.previously_owned_credit", "§ 25E (line 6m)"),
                ("us.sch3.l6m_input", "§ 25E (line 6m)"),
                ("us.f3800.commercial_clean_vehicle", "§ 45W (line 6a)"),
                ("us.sch3.l6a_input", "§ 45W (line 6a)"),
                ("us.f8911.alternative_fuel_refueling", "§ 30C (line 6j)"),
                ("us.sch3.l6j_input", "§ 30C (line 6j)"),
            ];
            for (id, desc) in expired {
                if c.get_money(id) > Money::ZERO {
                    c.emit_unsupported(
                        format!("Clean energy / vehicle credit {desc} is terminated or restricted under P.L. 119-21 §§ 70501-70506 for TY2026"),
                        vec![id.into()],
                        Some(CITE.into()),
                    );
                }
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "us.sch3.l8",
        "Total nonrefundable credits (Schedule 3 line 8)",
        "Lines 1 + 2 + 3 + 4 + 5a (-> Form 1040 line 20)",
        CITE,
        &[
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l3",
            "us.sch3.l4",
            "us.sch3.l5a",
            "us.sch3.l6c",
            "us.sch3.l6d",
            "us.sch3.l6l",
            "us.sch3.clean_energy_check",
        ],
        |c| {
            Money::from_cents(compute_sch3_part1_total(&[
                c.get_money("us.sch3.l1").cents(),
                c.get_money("us.sch3.l2").cents(),
                c.get_money("us.sch3.l3").cents(),
                c.get_money("us.sch3.l4").cents(),
                c.get_money("us.sch3.l5a").cents(),
                c.get_money("us.sch3.l6c").cents(),
                c.get_money("us.sch3.l6d").cents(),
                c.get_money("us.sch3.l6l").cents(),
                c.get_money("us.sch3.clean_energy_check").cents(),
            ]))
        },
    )?;

    copy(g, "us.sch3.l9", "us.f8962.l26", CITE)?;
    copy(g, "us.sch3.l10", "us.payment_with_extension", CITE)?;

    money(
        g,
        "us.sch3.l11",
        "Excess Social Security and tier 1 RRTA tax withheld",
        "Per-person excess W-2 box 4 withholding above $11,439 (`0.062 * $184,500`)",
        CITE,
        &[
            "us.documents.w2_ss_tax.taxpayer",
            "us.documents.w2_ss_tax.spouse",
        ],
        |c| {
            let max_tax = Params::load().se_tax.max_employee_ss_tax;
            Money::from_cents(compute_sch3_excess_ss_withheld(
                c.get_money("us.documents.w2_ss_tax.taxpayer").cents(),
                c.get_money("us.documents.w2_ss_tax.spouse").cents(),
                max_tax.cents(),
            ))
        },
    )?;

    money(
        g,
        "us.sch3.l15",
        "Total other payments and refundable credits (Schedule 3 line 15)",
        "Net PTC (line 9) + amount paid with extension (line 10) + excess Social Security tax withheld (line 11) (-> Form 1040 line 31)",
        CITE,
        &["us.sch3.l9", "us.sch3.l10", "us.sch3.l11"],
        |c| {
            Money::from_cents(compute_sch3_part2_total(&[
                c.get_money("us.sch3.l9").cents(),
                c.get_money("us.sch3.l10").cents(),
                c.get_money("us.sch3.l11").cents(),
            ]))
        },
    )?;

    Ok(())
}
