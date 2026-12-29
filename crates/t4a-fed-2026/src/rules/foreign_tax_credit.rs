//! Foreign Tax Credit — `IRC § 904(j)` Direct Election & Form 1116 Routing
//! (`irs.dft.f1116.2026`, `irs.dft.i1116.2026`, `irs.dft.f1040s3.2026`).

use super::money;
use t4a_graph::{Graph, GraphError};
use t4a_money::Money;
use t4a_tax_kernel::international_credits::compute_sch3_l1_foreign_tax_credit;

const CITE: &str = "irs.dft.f1116.2026; irs.dft.i1116.2026, pp. 2-3; irs.dft.f1040s3.2026, Line 1; congress.usc26.2026 § 904(j)";

/// Registers `us.sch3.l1`: uses `§ 904(j)` direct credit when eligible (`<= $300 / $600 MFJ`),
/// otherwise routes from `us.f1116.l35`.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    g.register_input(
        "us.foreign_tax.is_eligible_individual",
        "Qualifies for Form 1116 exemption election (§ 904(j))",
    );
    g.register_input(
        "us.foreign_tax.paid_direct",
        "Direct qualifying foreign taxes paid",
    );

    money(
        g,
        "us.sch3.l1",
        "Foreign tax credit (Schedule 3 line 1)",
        "Direct § 904(j) election (<= $300 / $600 MFJ) or Form 1116 line 35",
        CITE,
        &[
            "us.f1116.direct_election_applied",
            "us.f1116.supported_scope",
            "us.f1116.l35",
            "us.1099-div.*.box7",
            "us.1099-int.*.box6",
            "us.foreign_tax.paid_direct",
            "us.f1040.l16",
        ],
        |c| {
            let _ = c.get("us.f1116.supported_scope");
            let direct = c.get_bool("us.f1116.direct_election_applied");
            Money::from_cents(compute_sch3_l1_foreign_tax_credit(
                direct,
                c.sum_money("us.1099-div.*.box7").cents(),
                c.sum_money("us.1099-int.*.box6").cents(),
                c.get_money("us.foreign_tax.paid_direct").cents(),
                c.get_money("us.f1040.l16").cents(),
                c.get_money("us.f1116.l35").cents(),
            ))
        },
    )?;

    Ok(())
}
