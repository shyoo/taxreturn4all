//! Schedule 2 — Additional Taxes (`irs.dft.f1040s2.2026`, `P.L. 119-21`).
//!
//! Aligned with TY2026 draft Schedule 2 numbering:
//! - Part I: `l1z` ($0 in core scope), `l2` (`us.f6251.l11`), `l3` (`l1z + l2 -> us.f1040.l17`).
//! - Part II: `l4` (SE tax), `l5` (Form 5329 Parts I, II, XI), `l6` (NIIT `us.f8960.l17`),
//!   `l7..l10` ($0), `l11` (`us.f8959.l18`), `l13c` (HSA 20%), `l14` (`sum(13a..13z)`),
//!   `l15` (`l4 + l5 + l6 + l7..l11 + l14`), `l16c`, `l17a..l17c`, `l17d`, `l18` (Form 5329 Parts III–X),
//!   `l19c`, `l20`, `l21` (`l15 + l20 -> us.f1040.l23`).

use super::{copy, money};
use t4a_graph::{Graph, GraphError};
use t4a_money::Money;
use t4a_tax_kernel::core_forms::{
    compute_sch2_part1_total, compute_sch2_part2_subtotal_l15, compute_sch2_part2_subtotal_l17d,
    compute_sch2_part2_subtotal_l20, compute_sch2_part2_total,
};

const CITE: &str = "irs.dft.f1040s2.2026, pp. 1-3; irs.dft.f1040.2026, p. 2";

/// Registers TY2026 Schedule 2 Part I (`l1z..l3`) and Part II (`l4..l21`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // Part I — Tax (`-> us.f1040.l17`)
    copy(g, "us.sch2.l1a", "us.f8962.l27", CITE)?;
    copy(g, "us.sch2.l1z", "us.sch2.l1a", CITE)?;
    copy(g, "us.sch2.l2", "us.f6251.l11", CITE)?;
    money(
        g,
        "us.sch2.l3",
        "Total additional taxes (Schedule 2 line 3)",
        "Lines 1z + 2 (-> Form 1040 line 17)",
        CITE,
        &["us.sch2.l1z", "us.sch2.l2"],
        |c| {
            Money::from_cents(compute_sch2_part1_total(
                c.get_money("us.sch2.l1z").cents(),
                c.get_money("us.sch2.l2").cents(),
            ))
        },
    )?;

    // Part II — Other Taxes (`-> us.f1040.l23`)
    copy(g, "us.sch2.l4", "us.schse.l12", CITE)?;
    copy(g, "us.sch2.l5", "us.f5329.part1_2_11_tax", CITE)?;
    copy(g, "us.sch2.l6", "us.f8960.l17", CITE)?;
    for line in ["l7", "l8", "l9", "l10"] {
        money(
            g,
            &format!("us.sch2.{line}"),
            &format!("Schedule 2 line {line}"),
            "$0 in TY2026 core scope",
            CITE,
            &[],
            |_| Money::ZERO,
        )?;
    }
    copy(g, "us.sch2.l11", "us.f8959.l18", CITE)?;
    copy(g, "us.sch2.l13c", "us.f8889.nonqualified_tax", CITE)?;
    copy(g, "us.sch2.l14", "us.sch2.l13c", CITE)?;

    money(
        g,
        "us.sch2.l15",
        "Schedule 2 line 15: Subtotal other taxes (lines 4-11 + 14)",
        "Self-employment + Form 5329 (I/II/XI) + NIIT + Additional Medicare + HSA 20%",
        CITE,
        &[
            "us.sch2.l4",
            "us.sch2.l5",
            "us.sch2.l6",
            "us.sch2.l7",
            "us.sch2.l8",
            "us.sch2.l9",
            "us.sch2.l10",
            "us.sch2.l11",
            "us.sch2.l14",
        ],
        |c| {
            Money::from_cents(compute_sch2_part2_subtotal_l15(&[
                c.get_money("us.sch2.l4").cents(),
                c.get_money("us.sch2.l5").cents(),
                c.get_money("us.sch2.l6").cents(),
                c.get_money("us.sch2.l7").cents(),
                c.get_money("us.sch2.l8").cents(),
                c.get_money("us.sch2.l9").cents(),
                c.get_money("us.sch2.l10").cents(),
                c.get_money("us.sch2.l11").cents(),
                c.get_money("us.sch2.l14").cents(),
            ]))
        },
    )?;

    for line in ["l16c", "l17b", "l17c", "l19c"] {
        money(
            g,
            &format!("us.sch2.{line}"),
            &format!("Schedule 2 line {line}"),
            "$0 in TY2026 core scope (combined Form 8959 reported on line 11)",
            CITE,
            &[],
            |_| Money::ZERO,
        )?;
    }
    copy(g, "us.sch2.l17a", "us.schh.total", CITE)?;
    money(
        g,
        "us.sch2.l17d",
        "Schedule 2 line 17d: Subtotal lines 17a-17c",
        "Lines 17a + 17b + 17c",
        CITE,
        &["us.sch2.l17a", "us.sch2.l17b", "us.sch2.l17c"],
        |c| {
            Money::from_cents(compute_sch2_part2_subtotal_l17d(
                c.get_money("us.sch2.l17a").cents(),
                c.get_money("us.sch2.l17b").cents(),
                c.get_money("us.sch2.l17c").cents(),
            ))
        },
    )?;
    copy(g, "us.sch2.l18", "us.f5329.part3_to_10_tax", CITE)?;
    money(
        g,
        "us.sch2.l20",
        "Schedule 2 line 20: Subtotal lines 16c + 17d + 18 + 19c",
        "Form 5329 Parts III-X + lines 16c, 17d, 19c",
        CITE,
        &[
            "us.sch2.l16c",
            "us.sch2.l17d",
            "us.sch2.l18",
            "us.sch2.l19c",
        ],
        |c| {
            Money::from_cents(compute_sch2_part2_subtotal_l20(&[
                c.get_money("us.sch2.l16c").cents(),
                c.get_money("us.sch2.l17d").cents(),
                c.get_money("us.sch2.l18").cents(),
                c.get_money("us.sch2.l19c").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.sch2.l21",
        "Total other taxes (Schedule 2 line 21)",
        "Lines 15 + 20 (-> Form 1040 line 23)",
        CITE,
        &["us.sch2.l15", "us.sch2.l20"],
        |c| {
            Money::from_cents(compute_sch2_part2_total(
                c.get_money("us.sch2.l15").cents(),
                c.get_money("us.sch2.l20").cents(),
            ))
        },
    )?;

    Ok(())
}
