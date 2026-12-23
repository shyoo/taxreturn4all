//! New York State Resident Credit (Form IT-112-R) and Form IT-201-ATT summary rules for tax year 2025 (NY-5B increment).
//!
//! Specification: `research/specs/2025/ny/ny5-yonkers-mctmt-it112r.md`
//! Scenarios: `research/NY5-SCENARIOS-2025.md` (`NY5-4`)

use t4a_graph::{Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::rules::{money, node, transfer_money};

pub const IT112R_CITE: &str = "Form IT-112-R (2025); IT-112-R-I (2025)";
pub const IT201ATT_CITE: &str = "Form IT-201-ATT (2025); IT-201-I (2025) pp. 12–13, 28–30";

/// Computes the limitation fraction for Form IT-112-R line 26: `col_b / col_a` rounded to 4 decimal places half-up.
pub fn compute_limitation_fraction(col_b: Money, col_a: Money) -> (Rate, String) {
    if col_a <= Money::ZERO || col_b <= Money::ZERO {
        return (Rate::ZERO, "0.0000".to_string());
    }
    let rate = col_b.ratio(col_a).unwrap_or(Rate::ZERO).round_places(4);
    let scaled = (rate.numerator() * 10_000 + rate.denominator() / 2) / rate.denominator();
    let int_part = scaled / 10_000;
    let frac_part = (scaled % 10_000).abs();
    let formatted = format!("{int_part}.{frac_part:04}");
    (rate, formatted)
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // -----------------------------------------------------------------------------------------
    // Registered Input Facts
    // -----------------------------------------------------------------------------------------
    g.register_input(
        "ny.it112r.required",
        "Claim New York State Resident Credit (Form IT-112-R)",
    );
    g.register_input(
        "ny.it112r.other_state",
        "Other state two-letter postal code (Form IT-112-R Line 23)",
    );
    g.register_input(
        "ny.it112r.locality_name",
        "Other state locality name (Form IT-112-R Line 23)",
    );
    for i in 1..=15 {
        g.register_input(
            format!("ny.it112r.col_b.l{i}"),
            format!("Column B sourced income line {i}"),
        );
    }
    g.register_input(
        "ny.it112r.col_b.l17",
        "Column B federal adjustments allowed by other jurisdiction",
    );
    g.register_input(
        "ny.it112r.col_a.l21",
        "Column A lump-sum capital gain distribution",
    );
    g.register_input(
        "ny.it112r.col_b.l21",
        "Column B lump-sum capital gain distribution",
    );
    g.register_input(
        "ny.it112r.tax_paid_taxpayer",
        "Income tax imposed paid by taxpayer Line 24a",
    );
    g.register_input(
        "ny.it112r.ptet_paid_entity",
        "Pass-through entity tax paid by entity Line 24b",
    );
    g.register_input(
        "ny.it112r.l29",
        "Total from additional Forms IT-112-R line 29",
    );
    g.register_input(
        "ny.it112r.additional_forms_credit",
        "Additional Forms IT-112-R credit alias",
    );
    g.register_input(
        "ny.it112r.other_credits_before",
        "Other credits applied before resident credit Line 32",
    );
    g.register_input(
        "ny.it112r.prepayments",
        "Total prepayments made to other state Line 35",
    );
    g.register_input(
        "ny.it112c.claimed",
        "Claim credit for taxes paid to Canadian province (Form IT-112-C)",
    );
    g.register_input(
        "ny.it112r.dual_residency",
        "Statutory dual resident of New York and other state",
    );

    for (id, label) in [
        (
            "ny.it201att.required",
            "Claim other credits or report other taxes on Form IT-201-ATT",
        ),
        (
            "ny.it201att.l7",
            "Total NYS nonrefundable credits used (Form IT-201-ATT line 7)",
        ),
        (
            "ny.it201att.l10",
            "Total other NYC nonrefundable credits used (Form IT-201-ATT line 10)",
        ),
        (
            "ny.it201att.l13",
            "Total other refundable credits for Yonkers Worksheet A (Form IT-201-ATT line 13)",
        ),
        (
            "ny.it201att.l18",
            "Total other refundable credits (Form IT-201-ATT line 18)",
        ),
        (
            "ny.it201att.l21",
            "Other NYS taxes for IT-112-R line 31 (Form IT-201-ATT line 21)",
        ),
        (
            "ny.it201att.l30",
            "Net other New York State taxes (Form IT-201-ATT line 30)",
        ),
        (
            "ny.it201att.l34",
            "Total other New York City taxes (Form IT-201-ATT line 34)",
        ),
    ] {
        g.register_input(id, label);
    }

    // -----------------------------------------------------------------------------------------
    // Form IT-112-R Part 1: Income and adjustments (Lines 1–22)
    // -----------------------------------------------------------------------------------------
    // Column A: Automatically populated from Form IT-201
    transfer_money(
        g,
        "ny.it112r.col_a.l1",
        "Line 1 Column A wages",
        "ny.it201.l1",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l2",
        "Line 2 Column A interest",
        "ny.it201.l2",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l3",
        "Line 3 Column A dividends",
        "ny.it201.l3",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l4",
        "Line 4 Column A refunds",
        "ny.it201.l4",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l5",
        "Line 5 Column A alimony",
        "ny.it201.l5",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l6",
        "Line 6 Column A business income",
        "ny.it201.l6",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l7",
        "Line 7 Column A capital gain",
        "ny.it201.l7",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l8",
        "Line 8 Column A other gains",
        "ny.it201.l8",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l9",
        "Line 9 Column A IRA distributions",
        "ny.it201.l9",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l10",
        "Line 10 Column A pensions",
        "ny.it201.l10",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l11",
        "Line 11 Column A rental/pass-through",
        "ny.it201.l11",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l12",
        "Line 12 Column A farm income",
        "ny.it201.l13",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l13",
        "Line 13 Column A unemployment",
        "ny.it201.l14",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l14",
        "Line 14 Column A Social Security",
        "ny.it201.l15",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.col_a.l15",
        "Line 15 Column A other income",
        "ny.it201.l16",
        IT112R_CITE,
    )?;

    money(
        g,
        "ny.it112r.col_a.l16",
        "Line 16 Column A total income",
        "Sum of lines 1 through 15",
        IT112R_CITE,
        &[
            "ny.it112r.col_a.l1",
            "ny.it112r.col_a.l2",
            "ny.it112r.col_a.l3",
            "ny.it112r.col_a.l4",
            "ny.it112r.col_a.l5",
            "ny.it112r.col_a.l6",
            "ny.it112r.col_a.l7",
            "ny.it112r.col_a.l8",
            "ny.it112r.col_a.l9",
            "ny.it112r.col_a.l10",
            "ny.it112r.col_a.l11",
            "ny.it112r.col_a.l12",
            "ny.it112r.col_a.l13",
            "ny.it112r.col_a.l14",
            "ny.it112r.col_a.l15",
        ],
        |c| {
            let mut sum = Money::ZERO;
            for i in 1..=15 {
                sum += c.get_money(&format!("ny.it112r.col_a.l{i}"));
            }
            sum
        },
    )?;

    transfer_money(
        g,
        "ny.it112r.col_a.l17",
        "Line 17 Column A federal adjustments",
        "ny.it201.l18",
        IT112R_CITE,
    )?;

    money(
        g,
        "ny.it112r.col_a.l18",
        "Line 18 Column A federal AGI",
        "Line 16 minus Line 17",
        IT112R_CITE,
        &["ny.it112r.col_a.l16", "ny.it112r.col_a.l17"],
        |c| c.get_money("ny.it112r.col_a.l16") - c.get_money("ny.it112r.col_a.l17"),
    )?;

    money(
        g,
        "ny.it112r.col_a.l19",
        "Line 19 Column A net New York adjustments",
        "(ny.it201.l24 - ny.it201.l19) - ny.it201.l32",
        IT112R_CITE,
        &["ny.it201.l24", "ny.it201.l19", "ny.it201.l32"],
        |c| {
            let additions = c.get_money("ny.it201.l24") - c.get_money("ny.it201.l19");
            let subtractions = c.get_money("ny.it201.l32");
            additions - subtractions
        },
    )?;

    transfer_money(
        g,
        "ny.it112r.col_a.l20",
        "Line 20 Column A NYAGI",
        "ny.it201.l33",
        IT112R_CITE,
    )?;

    money(
        g,
        "ny.it112r.col_a.l22",
        "Line 22 Column A total base income",
        "Line 20 + Line 21",
        IT112R_CITE,
        &["ny.it112r.col_a.l20", "ny.it112r.col_a.l21"],
        |c| c.get_money("ny.it112r.col_a.l20") + c.get_money("ny.it112r.col_a.l21"),
    )?;

    // Column B: Sourced income in other taxing jurisdiction
    money(
        g,
        "ny.it112r.col_b.l16",
        "Line 16 Column B total income",
        "Sum of lines 1 through 15 Column B",
        IT112R_CITE,
        &[
            "ny.it112r.col_b.l1",
            "ny.it112r.col_b.l2",
            "ny.it112r.col_b.l3",
            "ny.it112r.col_b.l4",
            "ny.it112r.col_b.l5",
            "ny.it112r.col_b.l6",
            "ny.it112r.col_b.l7",
            "ny.it112r.col_b.l8",
            "ny.it112r.col_b.l9",
            "ny.it112r.col_b.l10",
            "ny.it112r.col_b.l11",
            "ny.it112r.col_b.l12",
            "ny.it112r.col_b.l13",
            "ny.it112r.col_b.l14",
            "ny.it112r.col_b.l15",
        ],
        |c| {
            let mut sum = Money::ZERO;
            for i in 1..=15 {
                sum += c.get_money(&format!("ny.it112r.col_b.l{i}"));
            }
            sum
        },
    )?;

    money(
        g,
        "ny.it112r.col_b.l18",
        "Line 18 Column B AGI",
        "Line 16 minus Line 17 Column B",
        IT112R_CITE,
        &["ny.it112r.col_b.l16", "ny.it112r.col_b.l17"],
        |c| c.get_money("ny.it112r.col_b.l16") - c.get_money("ny.it112r.col_b.l17"),
    )?;

    transfer_money(
        g,
        "ny.it112r.col_b.l20",
        "Line 20 Column B NYAGI",
        "ny.it112r.col_b.l18",
        IT112R_CITE,
    )?;

    money(
        g,
        "ny.it112r.col_b.l22",
        "Line 22 Column B total base income",
        "Line 20 + Line 21 Column B",
        IT112R_CITE,
        &["ny.it112r.col_b.l20", "ny.it112r.col_b.l21"],
        |c| c.get_money("ny.it112r.col_b.l20") + c.get_money("ny.it112r.col_b.l21"),
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-112-R Part 2: Calculating credit (Lines 23–30)
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.it112r.l23",
        "Other state abbreviation (Form IT-112-R line 23)",
        "from ny.it112r.other_state",
        IT112R_CITE,
        &["ny.it112r.other_state"],
        |c| {
            let state = c.get_str("ny.it112r.other_state").unwrap_or("");
            Value::Text(state.to_string())
        },
    )?;

    node(
        g,
        "ny.it112r.l23.locality",
        "Other state locality name (Form IT-112-R line 23)",
        "from ny.it112r.locality_name",
        IT112R_CITE,
        &["ny.it112r.locality_name"],
        |c| {
            let loc = c.get_str("ny.it112r.locality_name").unwrap_or("");
            Value::Text(loc.to_string())
        },
    )?;

    node(
        g,
        "ny.it112r.locality",
        "Other state locality alias",
        "from ny.it112r.l23.locality",
        IT112R_CITE,
        &["ny.it112r.l23.locality"],
        |c| {
            let loc = c.get_str("ny.it112r.l23.locality").unwrap_or("");
            Value::Text(loc.to_string())
        },
    )?;

    transfer_money(
        g,
        "ny.it112r.l24a",
        "Tax imposed paid by taxpayer",
        "ny.it112r.tax_paid_taxpayer",
        IT112R_CITE,
    )?;
    transfer_money(
        g,
        "ny.it112r.l24b",
        "PTET paid by entity",
        "ny.it112r.ptet_paid_entity",
        IT112R_CITE,
    )?;

    money(
        g,
        "ny.it112r.l24",
        "Total tax imposed",
        "(Line 24a + Line 24b).non_negative()",
        IT112R_CITE,
        &["ny.it112r.l24a", "ny.it112r.l24b"],
        |c| (c.get_money("ny.it112r.l24a") + c.get_money("ny.it112r.l24b")).non_negative(),
    )?;

    money(
        g,
        "ny.it112r.l25",
        "New York State tax payable",
        "(IT-201 Line 39 - Household credit Line 40).non_negative()",
        IT112R_CITE,
        &["ny.it201.l39", "ny.it201.l40"],
        |c| (c.get_money("ny.it201.l39") - c.get_money("ny.it201.l40")).non_negative(),
    )?;

    node(
        g,
        "ny.it112r.l26",
        "Form IT-112-R line 26 limitation percentage",
        "round_half_up(col_b.l22 / col_a.l22, 4)",
        IT112R_CITE,
        &["ny.it112r.col_b.l22", "ny.it112r.col_a.l22"],
        |c| {
            let col_b = c.get_money("ny.it112r.col_b.l22");
            let col_a = c.get_money("ny.it112r.col_a.l22");
            let (rate, _) = compute_limitation_fraction(col_b, col_a);
            Value::Rate(rate)
        },
    )?;

    money(
        g,
        "ny.it112r.l27",
        "Form IT-112-R line 27 limitation amount",
        "round_half_up(l25 * l26)",
        IT112R_CITE,
        &[
            "ny.it112r.l25",
            "ny.it112r.col_b.l22",
            "ny.it112r.col_a.l22",
            "ny.it112r.l26",
        ],
        |c| {
            let l25 = c.get_money("ny.it112r.l25");
            let rate = c.get_rate("ny.it112r.l26").unwrap_or_else(|| {
                let col_b = c.get_money("ny.it112r.col_b.l22");
                let col_a = c.get_money("ny.it112r.col_a.l22");
                compute_limitation_fraction(col_b, col_a).0
            });
            l25.mul_rate_dollars(rate)
        },
    )?;

    money(
        g,
        "ny.it112r.l28",
        "Form IT-112-R line 28 allowable credit from this form",
        "min(l24, l27)",
        IT112R_CITE,
        &["ny.it112r.l24", "ny.it112r.l27"],
        |c| {
            c.get_money("ny.it112r.l24")
                .min(c.get_money("ny.it112r.l27"))
        },
    )?;

    money(
        g,
        "ny.it112r.l30",
        "Form IT-112-R line 30 add lines 28 and 29",
        "l28 + l29",
        IT112R_CITE,
        &[
            "ny.it112r.l28",
            "ny.it112r.l29",
            "ny.it112r.additional_forms_credit",
        ],
        |c| {
            let l28 = c.get_money("ny.it112r.l28");
            let l29 = c.get_money("ny.it112r.l29");
            let addl = c.get_money("ny.it112r.additional_forms_credit");
            l28 + if l29 > Money::ZERO { l29 } else { addl }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-112-R Part 3: Application of credit (Lines 31–34)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it112r.l31",
        "Form IT-112-R line 31 tax due before credits",
        "IT-201 Line 39 + IT-201-ATT Line 21",
        IT112R_CITE,
        &["ny.it201.l39", "ny.it201att.l21"],
        |c| {
            let l39 = c.get_money("ny.it201.l39");
            let l21 = c.get_money("ny.it201att.l21");
            l39 + l21
        },
    )?;

    money(
        g,
        "ny.it112r.l32",
        "Form IT-112-R line 32 other credits applied before this credit",
        "IT-201 Line 40 + other_credits_before",
        IT112R_CITE,
        &["ny.it201.l40", "ny.it112r.other_credits_before"],
        |c| c.get_money("ny.it201.l40") + c.get_money("ny.it112r.other_credits_before"),
    )?;

    money(
        g,
        "ny.it112r.l33",
        "Form IT-112-R line 33 subtract line 32 from line 31",
        "(l31 - l32).non_negative()",
        IT112R_CITE,
        &["ny.it112r.l31", "ny.it112r.l32"],
        |c| (c.get_money("ny.it112r.l31") - c.get_money("ny.it112r.l32")).non_negative(),
    )?;

    money(
        g,
        "ny.it112r.l34",
        "Form IT-112-R line 34 allowable resident credit",
        "min(l30, l33)",
        IT112R_CITE,
        &["ny.it112r.l30", "ny.it112r.l33"],
        |c| {
            c.get_money("ny.it112r.l30")
                .min(c.get_money("ny.it112r.l33"))
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-112-R Part 4: Information from return filed with other state (Lines 35–37)
    // -----------------------------------------------------------------------------------------
    transfer_money(
        g,
        "ny.it112r.l35",
        "Prepayments made to other state",
        "ny.it112r.prepayments",
        IT112R_CITE,
    )?;

    money(
        g,
        "ny.it112r.l36",
        "Form IT-112-R line 36 overpayment on other state return",
        "(l35 - l24a).non_negative()",
        IT112R_CITE,
        &["ny.it112r.l35", "ny.it112r.l24a"],
        |c| (c.get_money("ny.it112r.l35") - c.get_money("ny.it112r.l24a")).non_negative(),
    )?;

    money(
        g,
        "ny.it112r.l37",
        "Form IT-112-R line 37 balance due on other state return",
        "(l24a - l35).non_negative()",
        IT112R_CITE,
        &["ny.it112r.l24a", "ny.it112r.l35"],
        |c| (c.get_money("ny.it112r.l24a") - c.get_money("ny.it112r.l35")).non_negative(),
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-201-ATT Summary Lines
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201att.l22",
        "Nonrefundable credits limitation base",
        "Form IT-201-ATT line 22",
        IT201ATT_CITE,
        &["ny.it201.l43"],
        |c| c.get_money("ny.it201.l43"),
    )?;

    Ok(())
}
