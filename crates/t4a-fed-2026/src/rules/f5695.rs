//! Form 5695 — Carryforward of Residential Energy Credit (`irs.dft.f5695.2026`,
//! `irs.dft.i5695.2026`, `congress.pl119-21.2025 §§ 70505-70506`).
//!
//! Under `P.L. 119-21`:
//! - `§ 25C` is completely terminated after `2025-12-31` (`placed in service`, no carryforward).
//! - `§ 25D` is terminated for expenditures made after `2025-12-31`, while `§ 25D(c)` preserves
//!   unused `2025 Form 5695, line 16` carryforwards on `2026 Form 5695` Lines 1–4 (`-> us.sch3.l5a`).

use super::{copy, money, unsupported};
use t4a_graph::{Graph, GraphError};
use t4a_money::Money;
use t4a_tax_kernel::international_credits::{
    compute_f5695_allowed_and_carryforward, compute_f5695_prior_credits,
    compute_f5695_remaining_carryforward, compute_f5695_tax_liability_limit,
};

const CITE: &str = "irs.dft.f5695.2026, Lines 1-4; irs.dft.i5695.2026, p. 1; congress.pl119-21.2025 §§ 70505-70506, p. 181; congress.usc26.2026 §§ 25C, 25D(c),(h); irs.dft.f1040s3.2026, Lines 5a-5b";

/// Registers 2026 Form 5695 Lines 1–4 and the Credit Limit Worksheet (`-> us.sch3.l5a`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.f5695.carryforward_2025",
            "2025 Form 5695 line 16 residential clean energy credit carryforward",
        ),
        (
            "us.f5695.sec25d_expenditures_2026",
            "Terminated 2026 § 25D residential clean energy expenditures",
        ),
        (
            "us.f5695.has_pre_2025_unverified_carryforward",
            "Unverified pre-2025 Form 5695 carryforward without 2025 line 16",
        ),
        (
            "us.f5695.has_concurrent_other_credits",
            "Concurrent Form 8396 / 8839 / 8859 / 8936 credits active on Form 5695 Limit Worksheet",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.f5695.l1",
        "Form 5695 line 1: Credit carryforward from 2025",
        "Unused residential clean energy credit from 2025 Form 5695 line 16 (IRC § 25D(c))",
        CITE,
        &[
            "us.f5695.carryforward_2025",
            "us.f5695.sec25d_expenditures_2026",
            "us.f5695.has_pre_2025_unverified_carryforward",
        ],
        |c| {
            if c.get_money("us.f5695.sec25d_expenditures_2026") > Money::ZERO {
                unsupported(c, "us.f5695.sec25d_expenditures_2026", CITE);
            }
            if c.get_bool("us.f5695.has_pre_2025_unverified_carryforward") {
                unsupported(c, "us.f5695.has_pre_2025_unverified_carryforward", CITE);
                return Money::ZERO;
            }
            let cf = c.get_money("us.f5695.carryforward_2025");
            if cf < Money::ZERO {
                c.emit_error(
                    "Form 5695 line 1 carryforward from 2025 cannot be negative",
                    vec!["us.f5695.carryforward_2025".into()],
                    Some(CITE.into()),
                );
                return Money::ZERO;
            }
            cf
        },
    )?;

    copy(g, "us.f5695.ws.limit.l1", "us.f1040.l18", CITE)?;

    money(
        g,
        "us.f5695.ws.limit.l2",
        "Form 5695 Credit Limit Worksheet line 2: Prior nonrefundable credits",
        "Sum of prior Schedule 3 nonrefundable credits and Form 1040 line 19 (gates Schedule 8812 Worksheet B when CTC applies)",
        CITE,
        &[
            "us.f5695.l1",
            "us.f5695.has_concurrent_other_credits",
            "us.dependents.ctc_count",
            "us.sch8812.l12",
            "us.f1040.l19",
            "us.sch3.l6l",
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l6d",
            "us.sch3.l3",
            "us.sch3.l4",
            "us.sch3.l6c",
        ],
        |c| {
            let l1 = c.get_money("us.f5695.l1");
            if c.get_bool("us.f5695.has_concurrent_other_credits") {
                unsupported(c, "us.f5695.has_concurrent_other_credits", CITE);
            }
            let f1040_l19 = c.get_money("us.f1040.l19");
            if l1 > Money::ZERO
                && (c.get_integer("us.dependents.ctc_count") > 0
                    || c.get_money("us.sch8812.l12") > f1040_l19)
            {
                c.emit_unsupported(
                    "Form 5695 carryforward combined with qualifying child CTC or excess Schedule 8812 credit requires Schedule 8812 Credit Limit Worksheet B (outside TY2026 core scope)",
                    vec!["us.f5695.l1".into(), "us.dependents.ctc_count".into()],
                    Some(CITE.into()),
                );
            }
            Money::from_cents(compute_f5695_prior_credits(&[
                c.get_money("us.sch3.l6l").cents(),
                c.get_money("us.sch3.l1").cents(),
                c.get_money("us.sch3.l2").cents(),
                c.get_money("us.sch3.l6d").cents(),
                c.get_money("us.sch3.l3").cents(),
                c.get_money("us.sch3.l4").cents(),
                c.get_money("us.sch3.l6c").cents(),
                f1040_l19.cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.f5695.ws.limit.l3",
        "Form 5695 Credit Limit Worksheet line 3: Tax liability limit",
        "max(0, ws.limit.l1 - ws.limit.l2)",
        CITE,
        &["us.f5695.ws.limit.l1", "us.f5695.ws.limit.l2"],
        |c| {
            Money::from_cents(compute_f5695_tax_liability_limit(
                c.get_money("us.f5695.ws.limit.l1").cents(),
                c.get_money("us.f5695.ws.limit.l2").cents(),
            ))
        },
    )?;

    copy(g, "us.f5695.l2", "us.f5695.ws.limit.l3", CITE)?;

    money(
        g,
        "us.f5695.l3",
        "Form 5695 line 3: Residential clean energy credit carryforward allowed",
        "min(line 1, line 2) (-> Schedule 3 line 5a)",
        CITE,
        &["us.f5695.l1", "us.f5695.l2"],
        |c| {
            Money::from_cents(
                compute_f5695_allowed_and_carryforward(
                    c.get_money("us.f5695.l1").cents(),
                    c.get_money("us.f5695.l2").cents(),
                )
                .0,
            )
        },
    )?;

    money(
        g,
        "us.f5695.l4",
        "Form 5695 line 4: Credit carryforward to 2027",
        "max(0, line 1 - line 3)",
        CITE,
        &["us.f5695.l1", "us.f5695.l3"],
        |c| {
            Money::from_cents(compute_f5695_remaining_carryforward(
                c.get_money("us.f5695.l1").cents(),
                c.get_money("us.f5695.l3").cents(),
            ))
        },
    )?;

    Ok(())
}
