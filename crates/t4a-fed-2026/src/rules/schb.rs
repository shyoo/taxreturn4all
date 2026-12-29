//! Schedule B — Interest and Ordinary Dividends (`irs.i1040sb.2025`, `irs.f1040.2025`).

use super::{bool_node, money};
use t4a_graph::{Graph, GraphError};
use t4a_money::Money;
use t4a_tax_kernel::core_forms::{
    compute_schb_dividend_total, compute_schb_interest_total, compute_schb_required,
};

const CITE: &str = "irs.i1040sb.2025, pp. 1-3; irs.f1040.2025, p. 1";

/// Registers Schedule B nodes (`us.schb.l4`, `us.schb.l6`, `us.schb.required`, `l7a/l7b/l8` checks).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.interest.direct",
            "Direct taxable interest not on 1099-INT",
        ),
        (
            "us.dividends.ordinary_direct",
            "Direct ordinary dividends not on 1099-DIV",
        ),
        (
            "us.dividends.qualified_direct",
            "Direct qualified dividends not on 1099-DIV",
        ),
        (
            "us.schb.l7a",
            "Schedule B line 7a foreign financial account",
        ),
        (
            "us.schb.l8",
            "Schedule B line 8 foreign trust distribution/transfer",
        ),
        (
            "us.schb.has_seller_financed_mortgage",
            "Seller-financed mortgage interest received",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.schb.l2",
        "Schedule B total taxable interest",
        "Sum of 1099-INT/OID taxable interest, direct taxable interest, and Schedule K-1 interest",
        CITE,
        &[
            "us.documents.taxable_interest",
            "us.interest.direct",
            "us.k1.total_interest",
        ],
        |c| {
            Money::from_cents(compute_schb_interest_total(&[
                c.get_money("us.documents.taxable_interest").cents(),
                c.get_money("us.interest.direct").cents(),
                c.get_money("us.k1.total_interest").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.schb.l4",
        "Schedule B net taxable interest",
        "Schedule B line 2 less excludable savings bond interest (Form 8815 unsupported)",
        CITE,
        &["us.schb.l2"],
        |c| c.get_money("us.schb.l2"),
    )?;

    money(
        g,
        "us.schb.l5",
        "Schedule B ordinary dividends",
        "Sum of 1099-DIV box 1a, direct ordinary dividends, Schedule K-1 dividends, and Form 8814 line 9",
        CITE,
        &[
            "us.documents.ordinary_dividends",
            "us.dividends.ordinary_direct",
            "us.k1.total_ordinary_dividends",
            "us.f8814.total_l9",
        ],
        |c| {
            Money::from_cents(compute_schb_dividend_total(&[
                c.get_money("us.documents.ordinary_dividends").cents(),
                c.get_money("us.dividends.ordinary_direct").cents(),
                c.get_money("us.k1.total_ordinary_dividends").cents(),
                c.get_money("us.f8814.total_l9").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.schb.l6",
        "Schedule B total ordinary dividends",
        "Transfers to Form 1040 line 3b",
        CITE,
        &["us.schb.l5"],
        |c| c.get_money("us.schb.l5"),
    )?;

    bool_node(
        g,
        "us.schb.required",
        "Schedule B required",
        "Required when taxable interest or ordinary dividends exceed $1,500 or Part III applies",
        CITE,
        &[
            "us.schb.l4",
            "us.schb.l6",
            "us.schb.l7a",
            "us.schb.l7a.account",
            "us.schb.l8",
            "us.schb.has_seller_financed_mortgage",
        ],
        |c| {
            let threshold = Money::from_dollars(1500);
            if c.get_bool("us.schb.l8") {
                c.emit_unsupported(
                    "Schedule B line 8 (foreign trust distributions/transfers / Form 3520) is outside TY2026 core Form 1040 scope",
                    vec!["us.schb.l8".into()],
                    Some(CITE.into()),
                );
            }
            if c.get_bool("us.schb.has_seller_financed_mortgage") {
                c.emit_unsupported(
                    "Seller-financed mortgage interest on Schedule B line 1 is outside TY2026 core Form 1040 scope",
                    vec!["us.schb.has_seller_financed_mortgage".into()],
                    Some(CITE.into()),
                );
            }
            compute_schb_required(
                c.get_money("us.schb.l4").cents(),
                c.get_money("us.schb.l6").cents(),
                threshold.cents(),
                c.get_bool("us.schb.l7a") || c.get_bool("us.schb.l7a.account"),
                c.get_bool("us.schb.l8"),
            )
        },
    )?;

    Ok(())
}
