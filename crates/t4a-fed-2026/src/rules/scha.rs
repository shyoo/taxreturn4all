//! Schedule A — Itemized Deductions (TY2026)
//! (`irs.dft.f1040sa.2026`, `congress.pl119-21.2025 §§ 70108, 70109, 70110, 70111, 70114, 70120, 70425`,
//! `irs.p505.2026`, `irs.n-26-10.2026`, `irs.irb-26-29.2026`).

use super::{
    bool_node, copy, difference, minimum, money, status, sum, sum_mileage_dollars, unsupported,
};
use crate::Phase2Params;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::schedules_ace::{
    MipParamsKernel, PointsInputKernel, apply_scha_charity_floor, compute_scha_charity_agi_limit,
    compute_scha_charity_fifo_step, compute_scha_charity_floor, compute_scha_gambling_loss,
    compute_scha_medical_floor, compute_scha_mip_deduction, compute_scha_mortgage_cap,
    compute_scha_mortgage_deductible, compute_scha_mortgage_first_last_avg,
    compute_scha_mortgage_interest_rate_avg, compute_scha_mortgage_l11,
    compute_scha_mortgage_ratio, compute_scha_points_current, compute_scha_salt_allowed,
    compute_scha_salt_floored_cap, compute_scha_salt_reduction, compute_scha_sec68_reduction,
    compute_scha_total_after_sec68,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn from_exact(e: ExactRate) -> Rate {
    Rate::new(e.num, e.den)
}

const C_A: &str = "irs.dft.f1040sa.2026, pp. 1-3; congress.pl119-21.2025 §§ 70108-70120, 70425";
const C_MILEAGE: &str = "irs.n-26-10.2026 § 3, p. 4; irs.irb-26-29.2026, Ann. 2026-11, p. 49; congress.usc26.2026 § 170(i)";
const C_SALT: &str = "congress.pl119-21.2025 § 70120, pp. 99-100; irs.p505.2026, pp. 3, 27; irs.dft.f1040sa.2026, Line 5e";
const C_MORT: &str = "irs.dft.f1040sa.2026, Lines 8a-8c; congress.usc26.2026 § 163(h)(3)(F); irs.p936.2025, pp. 14-16";
const C_MIP: &str = "congress.pl119-21.2025 § 70108(a)(1)(D), p. 93; congress.usc26.2026 § 163(h)(3)(E),(F)(i)(III); irs.dft.f1040sa.2026, Line 8d; irs.p505.2026, p. 2";
const C_CHARITY: &str = "congress.pl119-21.2025 § 70425(a), pp. 165-167; congress.usc26.2026 §§ 170(b)(1)(I), 170(d)(1)(C); irs.dft.f1040sa.2026, Lines 11-15; irs.p505.2026, Worksheet 2-5, p. 36; irs.p526.2025, pp. 27-34";
const C_SEC68: &str = "congress.pl119-21.2025 § 70111, pp. 94-95; congress.usc26.2026 § 68(a),(b); irs.dft.f1040sa.2026, Line 18; irs.p505.2026, Worksheet 2-6, p. 37";

const MAX_CARRYOVER_ROWS: usize = 10;
const CATS: [&str; 5] = [
    "cash_first",
    "ordinary_first",
    "ordinary_other",
    "capital_gain_first",
    "capital_gain_other",
];

fn qualified(c: &EvalContext, base: &str, amount: Money, cite: &str) {
    if amount != Money::ZERO && !c.get_bool(&format!("{base}.is_eligible")) {
        c.emit_unsupported(
            "Confirm eligibility, allocation, payment, and substantiation before claiming this Schedule A deduction",
            vec![base.into()],
            Some(cite.into()),
        );
    }
}

fn boundary_money(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    dep: &str,
) -> Result<(), GraphError> {
    let d = dep.to_string();
    let cite_owned = cite.to_string();
    money(g, id, label, label, cite, &[dep], move |c| {
        let m = c.get_money(&d);
        if m != Money::ZERO {
            unsupported(c, &d, &cite_owned);
        }
        m
    })
}

/// Registers Schedule A lines (`l1..l19`) and supporting SALT, Mortgage, Charity, and § 68 worksheets.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        ("us.scha.medical.*.paid", "Medical and dental expense paid"),
        (
            "us.scha.medical_expenses",
            "Medical and dental expenses paid (shorthand)",
        ),
        (
            "us.scha.salt_state_income_tax",
            "State and local income tax paid (shorthand)",
        ),
        (
            "us.scha.salt_real_estate_tax",
            "State and local real estate tax paid (shorthand)",
        ),
        (
            "us.scha.salt_personal_property_tax",
            "State and local personal property tax paid (shorthand)",
        ),
        (
            "us.scha.mortgage_interest_1098",
            "Home mortgage interest reported on Form 1098 (shorthand)",
        ),
        (
            "us.scha.mortgage_interest_unreported",
            "Home mortgage interest not reported on Form 1098 (shorthand)",
        ),
        ("us.scha.mortgage_points", "Deductible points (shorthand)"),
        (
            "us.scha.mortgage_insurance_premiums",
            "Qualified mortgage insurance premiums (shorthand)",
        ),
        ("us.scha.charity_cash", "Cash charitable gifts (shorthand)"),
        (
            "us.scha.charity_noncash",
            "Noncash charitable gifts <= $500 (shorthand)",
        ),
        (
            "us.scha.medical.*.is_eligible",
            "Medical expense eligibility confirmed",
        ),
        (
            "us.scha.medical_miles_h1",
            "Medical miles driven Jan 1 - Jun 30, 2026",
        ),
        (
            "us.scha.medical_miles_h2",
            "Medical miles driven Jul 1 - Dec 31, 2026",
        ),
        (
            "us.scha.medical_miles",
            "Undated medical miles (split H1/H2 required)",
        ),
        (
            "us.medical_miles",
            "Undated medical miles (split H1/H2 required)",
        ),
        (
            "us.scha.sales_tax_election",
            "Elect general sales taxes on line 5a",
        ),
        (
            "us.scha.taxes.income",
            "Non-W-2 state and local income taxes",
        ),
        ("us.scha.taxes.sales", "State and local general sales taxes"),
        (
            "us.scha.taxes.real_estate",
            "State and local real estate taxes",
        ),
        (
            "us.scha.taxes.personal_property",
            "State and local personal property taxes",
        ),
        (
            "us.scha.taxes.foreign_income",
            "Elected deductible foreign income taxes",
        ),
        (
            "us.scha.salt_exclusions.*",
            "Foreign income exclusion addbacks for SALT MAGI",
        ),
        (
            "us.scha.mortgage.grandfathered_average",
            "Pre-Oct 14, 1987 grandfathered debt average balance",
        ),
        (
            "us.scha.mortgage.older_acquisition_average",
            "Pre-Dec 16, 2017 acquisition debt average balance",
        ),
        (
            "us.scha.mortgage.newer_acquisition_average",
            "Post-Dec 15, 2017 acquisition debt average balance",
        ),
        (
            "us.scha.mortgage.interest_not_reported",
            "Qualified home mortgage interest not reported on Form 1098",
        ),
        ("us.scha.mortgage.first_balance", "First mortgage balance"),
        ("us.scha.mortgage.last_balance", "Last mortgage balance"),
        (
            "us.scha.mortgage.current_year_interest",
            "Current-year mortgage interest for balance worksheet",
        ),
        (
            "us.scha.mortgage.annual_rate_percent",
            "Lowest annual mortgage interest rate percent",
        ),
        (
            "us.scha.mortgage.average_method",
            "Single-loan average balance calculation method",
        ),
        (
            "us.scha.mortgage.average_vintage",
            "Single-loan average balance vintage category",
        ),
        (
            "us.scha.mortgage.average_is_eligible",
            "Single-loan average balance eligibility confirmed",
        ),
        (
            "us.scha.mortgage.is_eligible",
            "Mortgage interest eligibility confirmed",
        ),
        (
            "us.scha.mortgage.has_nonacquisition_proceeds",
            "Mortgage proceeds not solely acquisition/improvement",
        ),
        (
            "us.scha.mortgage.mip_paid",
            "Qualified mortgage insurance premiums not on Form 1098",
        ),
        (
            "us.scha.mortgage.mip_contract_post_2006",
            "Mortgage insurance contract issued after 2006",
        ),
        (
            "us.scha.mortgage.mip_is_acquisition_debt",
            "Mortgage insurance premiums paid on acquisition debt",
        ),
        ("us.scha.mortgage.points.*.paid", "Mortgage points paid"),
        (
            "us.scha.mortgage.points.*.is_reported",
            "Mortgage points reported on Form 1098 box 6",
        ),
        (
            "us.scha.mortgage.points.*.is_eligible",
            "Mortgage points eligibility confirmed",
        ),
        (
            "us.scha.mortgage.points.*.has_ended",
            "Mortgage ended early in 2026",
        ),
        (
            "us.scha.mortgage.points.*.is_same_lender_refinance",
            "Points refinanced with same lender",
        ),
        (
            "us.scha.mortgage.points.*.previously_deducted",
            "Points previously deducted",
        ),
        (
            "us.scha.mortgage.points.*.eligible_immediate_share",
            "Points eligible for immediate deduction",
        ),
        (
            "us.scha.mortgage.points.*.term_months",
            "Mortgage term in months",
        ),
        (
            "us.scha.mortgage.points.*.payments_this_year",
            "Mortgage payments made in 2026",
        ),
        (
            "us.scha.investment_interest.paid",
            "Investment interest paid",
        ),
        (
            "us.scha.investment_interest.has_other_expenses",
            "Has other investment expenses (requires Form 4952)",
        ),
        (
            "us.scha.investment_interest.has_carryover",
            "Has investment interest carryover (requires Form 4952)",
        ),
        (
            "us.scha.charity_miles",
            "Charitable service miles driven in 2026 ($0.14/mi)",
        ),
        (
            "us.scha.charity.has_complex_carryover",
            "Has complex charitable carryover rules",
        ),
        (
            "us.scha.charity.elects_50pct_basis",
            "Elects 50% basis reduction for capital gain property",
        ),
        (
            "us.scha.charity.unsupported_category1",
            "Unsupported qualified conservation contribution (50%)",
        ),
        (
            "us.scha.charity.unsupported_category2",
            "Unsupported qualified conservation contribution (100%)",
        ),
        (
            "us.scha.charity.unsupported_category4",
            "Unsupported for-use contribution (50%)",
        ),
        (
            "us.scha.charity.unsupported_category5",
            "Unsupported for-use contribution (30%)",
        ),
        (
            "us.scha.casualty_loss",
            "Declared disaster casualty/theft loss (Form 4684)",
        ),
        ("us.scha.gambling_losses", "Gross 2026 wagering losses"),
        ("us.scha.gambling_winnings", "Gross 2026 wagering winnings"),
        (
            "us.scha.educator_expenses",
            "Excess qualifying educator expenses (§ 67(b)(13),(g))",
        ),
        (
            "us.scha.educator_expenses.taxpayer",
            "Taxpayer excess qualifying educator expenses",
        ),
        (
            "us.scha.educator_expenses.spouse",
            "Spouse excess qualifying educator expenses",
        ),
        ("us.scha.other.*", "Other Schedule A lines 17b-17j"),
        ("us.scha.other_deductions", "Other itemized deductions"),
        (
            "us.scha.has_unsupported_medical",
            "Has unsupported medical items",
        ),
        ("us.scha.has_unsupported_taxes", "Has unsupported tax items"),
        (
            "us.scha.has_unsupported_mortgage",
            "Has unsupported mortgage items",
        ),
        (
            "us.scha.has_unsupported_charity",
            "Has unsupported charity items",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    for cat in CATS {
        for suf in [
            "amount",
            "benefits",
            "is_eligible",
            "has_acknowledgment",
            "is_noncash",
        ] {
            g.register_input(
                format!("us.scha.charity.{cat}.*.{suf}"),
                format!("Schedule A {cat} gift {suf}"),
            );
        }
        g.register_input(
            format!("us.scha.charity_carryover.{cat}"),
            format!("Schedule A {cat} carryover"),
        );
        g.register_input(
            format!("us.scha.charity.carryover.{cat}"),
            format!("Schedule A {cat} carryover"),
        );
        for y in 2021..=2025 {
            g.register_input(
                format!("us.scha.charity_carryover.{cat}.{y}"),
                format!("Schedule A {cat} {y} carryover"),
            );
            g.register_input(
                format!("us.scha.charity.carryover.{cat}.{y}"),
                format!("Schedule A {cat} {y} carryover"),
            );
        }
    }
    for i in 0..MAX_CARRYOVER_ROWS {
        g.register_input(
            format!("us.scha.charity.carryover.{i}.amount"),
            format!("Schedule A charity carryover row {i} amount"),
        );
        g.register_input(
            format!("us.scha.charity.carryover.{i}.year"),
            format!("Schedule A charity carryover row {i} year"),
        );
        g.register_input(
            format!("us.scha.charity.carryover.{i}.category"),
            format!("Schedule A charity carryover row {i} category"),
        );
    }

    // Input nonnegativity check
    let nonnegative_patterns = [
        "us.scha.medical.*.paid",
        "us.scha.taxes.*",
        "us.scha.salt_exclusions.*",
        "us.scha.mortgage.grandfathered_average",
        "us.scha.mortgage.older_acquisition_average",
        "us.scha.mortgage.newer_acquisition_average",
        "us.scha.mortgage.interest_not_reported",
        "us.scha.mortgage.first_balance",
        "us.scha.mortgage.last_balance",
        "us.scha.mortgage.current_year_interest",
        "us.scha.mortgage.annual_rate_percent",
        "us.scha.mortgage.mip_paid",
        "us.scha.mortgage.points.*.paid",
        "us.scha.mortgage.points.*.eligible_immediate_share",
        "us.scha.mortgage.points.*.previously_deducted",
        "us.scha.charity.cash_first.*.amount",
        "us.scha.charity.cash_first.*.benefits",
        "us.scha.charity.ordinary_first.*.amount",
        "us.scha.charity.ordinary_first.*.benefits",
        "us.scha.charity.capital_gain_first.*.amount",
        "us.scha.charity.capital_gain_first.*.benefits",
        "us.scha.charity.ordinary_other.*.amount",
        "us.scha.charity.ordinary_other.*.benefits",
        "us.scha.charity.capital_gain_other.*.amount",
        "us.scha.charity.capital_gain_other.*.benefits",
        "us.scha.charity.carryover.*.amount",
        "us.scha.investment_interest.paid",
        "us.1098.*.box1",
        "us.1098.*.box5",
        "us.1098.*.box6",
        "us.1099-b.*.box16",
        "us.w2.*.box17",
        "us.w2.*.box19",
    ];
    bool_node(
        g,
        "us.scha.inputs_valid",
        "Nonnegative Schedule A inputs",
        "Payments, benefits, and balances cannot be negative",
        C_A,
        &nonnegative_patterns,
        move |c| {
            let mut valid = true;
            for pat in nonnegative_patterns {
                for (id, value) in c.query(pat) {
                    if value.as_money().is_none_or(Money::is_negative) {
                        valid = false;
                        c.emit_error(
                            "Schedule A payments, benefits, and balances must be nonnegative money",
                            vec![id.into()],
                            Some(C_A.into()),
                        );
                    }
                }
            }
            valid
        },
    )?;

    // Lines 1-4: Medical & Dental Expenses
    money(
        g,
        "us.scha.l1",
        "Schedule A line 1: Medical and dental expenses",
        "Eligible medical expenses plus split-year medical mileage ($0.205 H1 / $0.235 H2)",
        C_MILEAGE,
        &[
            "us.scha.medical_expenses",
            "us.scha.medical.*.paid",
            "us.scha.medical.*.is_eligible",
            "us.scha.medical_miles_h1",
            "us.scha.medical_miles_h2",
            "us.scha.medical_miles",
            "us.medical_miles",
        ],
        |c| {
            for id in ["us.scha.medical_miles", "us.medical_miles"] {
                if c.get_integer(id) > 0 || c.get_money(id) > Money::ZERO {
                    c.emit_unsupported(
                        "TY2026 medical mileage requires splitting miles into H1 (2026-01-01..=2026-06-30: $0.205/mi) and H2 (2026-07-01..=2026-12-31: $0.235/mi)",
                        vec![id.into()],
                        Some(C_MILEAGE.into()),
                    );
                }
            }
            let paid_sum: Money = c
                .query("us.scha.medical.*.paid")
                .iter()
                .map(|(id, v)| {
                    let base = id.trim_end_matches(".paid");
                    let amt = v.as_money().unwrap_or_default().non_negative();
                    qualified(c, base, amt, C_A);
                    amt
                })
                .sum();
            let mp = &Phase2Params::load().mileage;
            let miles_h1 = c.get_integer("us.scha.medical_miles_h1");
            let miles_h2 = c.get_integer("us.scha.medical_miles_h2");
            let mileage_amt = sum_mileage_dollars(miles_h1, mp.medical_h1, miles_h2, mp.medical_h2);
            paid_sum + c.get_money("us.scha.medical_expenses").non_negative() + mileage_amt
        },
    )?;
    copy(g, "us.scha.l2", "us.f1040.l11b", C_A)?;
    money(
        g,
        "us.scha.l3",
        "Schedule A line 3: 7.5% of AGI",
        "max(0, AGI) * 7.5%",
        C_A,
        &["us.scha.l2"],
        |c| {
            Money::from_cents(compute_scha_medical_floor(
                c.get_money("us.scha.l2").cents(),
                to_exact(Phase2Params::load().medical.agi_floor_rate),
            ))
        },
    )?;
    difference(
        g,
        "us.scha.l4",
        "Schedule A line 4: Medical and dental deduction",
        C_A,
        "us.scha.l1",
        "us.scha.l3",
    )?;

    // Lines 5a-7: Taxes You Paid (SALT Worksheet)
    money(
        g,
        "us.scha.l5a",
        "Schedule A line 5a: State and local income or general sales taxes",
        "Elected sales taxes, or state/local income taxes + W-2 box 17/19 + W-2 box 14 mandatory SDI + 1099-B box 16",
        C_A,
        &[
            "us.scha.sales_tax_election",
            "us.scha.taxes.income",
            "us.scha.salt_state_income_tax",
            "us.scha.taxes.sales",
            "us.w2.*.box15",
            "us.w2.*.box17",
            "us.w2.*.box19",
            "us.w2.*.box14a.*",
            "us.w2.*.box14b.*",
            "us.w2.*.box14c.*",
            "us.w2.*.box14d.*",
            "us.w2.*.box14.*.label",
            "us.w2.*.box14.*.code",
            "us.w2.*.box14.*.amount",
            "us.1099-b.*.box16",
        ],
        |c| {
            if c.get_bool("us.scha.sales_tax_election") {
                c.get_money("us.scha.taxes.sales").non_negative()
            } else {
                c.get_money("us.scha.taxes.income").non_negative()
                    + c.get_money("us.scha.salt_state_income_tax").non_negative()
                    + c.sum_money("us.w2.*.box17")
                    + c.sum_money("us.w2.*.box19")
                    + super::document_fields::sum_w2_box14_mandatory_salt(c)
                    + c.sum_money("us.1099-b.*.box16")
            }
        },
    )?;
    money(
        g,
        "us.scha.l5b_personal_base",
        "Schedule A line 5b personal base: Direct real estate taxes",
        "Real estate taxes entered directly on Schedule A before Form 8829 allocation",
        C_A,
        &["us.scha.taxes.real_estate", "us.scha.salt_real_estate_tax"],
        |c| {
            c.get_money("us.scha.taxes.real_estate").non_negative()
                + c.get_money("us.scha.salt_real_estate_tax").non_negative()
        },
    )?;
    money(
        g,
        "us.scha.l5b",
        "Schedule A line 5b: State and local real estate taxes",
        "Real estate taxes paid (personal portion after Form 8829 ws.l6 allocation)",
        C_A,
        &[
            "us.scha.l5b_personal_base",
            "us.f8829.scha_re_tax_adjustment",
        ],
        |c| {
            (c.get_money("us.scha.l5b_personal_base")
                + c.get_money("us.f8829.scha_re_tax_adjustment"))
            .non_negative()
        },
    )?;
    money(
        g,
        "us.scha.l5c",
        "Schedule A line 5c: State and local personal property taxes",
        "Personal property taxes paid",
        C_A,
        &[
            "us.scha.taxes.personal_property",
            "us.scha.salt_personal_property_tax",
        ],
        |c| {
            c.get_money("us.scha.taxes.personal_property")
                .non_negative()
                + c.get_money("us.scha.salt_personal_property_tax")
                    .non_negative()
        },
    )?;
    sum(
        g,
        "us.scha.l5d",
        "Schedule A line 5d: Total state and local taxes paid",
        "Lines 5a + 5b + 5c",
        C_A,
        &["us.scha.l5a", "us.scha.l5b", "us.scha.l5c"],
    )?;

    register_salt_worksheet(g)?;
    copy(g, "us.scha.l5e", "us.scha.ws.salt.l10", C_SALT)?;

    money(
        g,
        "us.scha.l6",
        "Schedule A line 6: Other taxes",
        "Foreign income taxes elected as deduction (cannot duplicate credit)",
        C_A,
        &[
            "us.scha.taxes.foreign_income",
            "us.foreign_tax.elect_without_1116",
        ],
        |c| {
            let amount = c.get_money("us.scha.taxes.foreign_income");
            if amount != Money::ZERO && c.get_bool("us.foreign_tax.elect_without_1116") {
                c.emit_error(
                    "Foreign taxes cannot be both deducted and credited",
                    vec!["us.scha.taxes.foreign_income".into()],
                    Some(C_A.into()),
                );
            }
            amount
        },
    )?;
    sum(
        g,
        "us.scha.l7",
        "Schedule A line 7: Total taxes paid",
        "Line 5e + line 6 (also feeds Form 6251 line 2a)",
        C_A,
        &["us.scha.l5e", "us.scha.l6"],
    )?;

    // Lines 8a-10: Interest You Paid (including restored TY2026 Line 8d MIP)
    register_mortgage_and_mip(g)?;
    money(
        g,
        "us.scha.l9",
        "Schedule A line 9: Investment interest",
        "Deductible when no-Form-4952 exception tests hold",
        C_A,
        &[
            "us.scha.investment_interest.paid",
            "us.scha.investment_interest.has_other_expenses",
            "us.scha.investment_interest.has_carryover",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l3a",
        ],
        |c| {
            let amount = c.get_money("us.scha.investment_interest.paid");
            if amount != Money::ZERO
                && (amount
                    >= c.get_money("us.f1040.l2b") + c.get_money("us.f1040.l3b")
                        - c.get_money("us.f1040.l3a")
                    || c.get_bool("us.scha.investment_interest.has_other_expenses")
                    || c.get_bool("us.scha.investment_interest.has_carryover"))
            {
                unsupported(c, "us.scha.investment_interest.paid", C_A);
            }
            amount
        },
    )?;
    sum(
        g,
        "us.scha.l10",
        "Schedule A line 10: Total interest paid",
        "Line 8e + line 9",
        C_A,
        &["us.scha.l8e", "us.scha.l9"],
    )?;

    // Lines 11-15: Gifts to Charity (0.5% AGI floor + FIFO 2021..=2025 carryovers)
    register_charity(g)?;

    // Line 16: Casualty and theft losses (Unsupported if > 0)
    boundary_money(
        g,
        "us.scha.l16",
        "Schedule A line 16: Casualty and theft losses (Form 4684)",
        C_A,
        "us.scha.casualty_loss",
    )?;

    // Line 17a: Gambling losses (90% of losses, capped at winnings)
    money(
        g,
        "us.scha.l17a",
        "Schedule A line 17a: Gambling losses (90% cap)",
        "min(round(0.90 * gambling_losses), gambling_winnings)",
        C_A,
        &["us.scha.gambling_losses", "us.scha.gambling_winnings"],
        |c| {
            let gp = &Phase2Params::load().gambling;
            Money::from_cents(compute_scha_gambling_loss(
                c.get_money("us.scha.gambling_losses").cents(),
                c.get_money("us.scha.gambling_winnings").cents(),
                to_exact(gp.loss_rate),
            ))
        },
    )?;

    // Lines 17b..17j: Other itemized deductions (Unsupported if > 0)
    let mut other_17_ids = Vec::new();
    for letter in ['b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j'] {
        let in_id = format!("us.scha.other.17{letter}");
        let out_id = format!("us.scha.l17{letter}");
        boundary_money(
            g,
            &out_id,
            &format!("Schedule A line 17{letter}: Other itemized deduction"),
            C_A,
            &in_id,
        )?;
        other_17_ids.push(out_id);
    }
    boundary_money(
        g,
        "us.scha.ws.other_deductions_boundary",
        "Schedule A other itemized deductions",
        C_A,
        "us.scha.other_deductions",
    )?;

    // Line 17k: Excess educator expenses (§ 67(b)(13), (g))
    money(
        g,
        "us.scha.l17k",
        "Schedule A line 17k: Excess educator expenses",
        "Qualifying § 67(b)(13),(g) educator expenses not deducted on Schedule 1 line 11",
        C_A,
        &[
            "us.filing_status",
            "us.scha.educator_expenses",
            "us.scha.educator_expenses.taxpayer",
            "us.scha.educator_expenses.spouse",
            "us.taxpayer.educator_expenses",
            "us.taxpayer.is_eligible_educator",
            "us.spouse.educator_expenses",
            "us.spouse.is_eligible_educator",
        ],
        |c| {
            let has_explicit = !c.get("us.scha.educator_expenses").is_absent()
                || !c.get("us.scha.educator_expenses.taxpayer").is_absent()
                || !c.get("us.scha.educator_expenses.spouse").is_absent();
            if has_explicit {
                let sp = if status(c) == FilingStatus::Mfj {
                    c.get_money("us.scha.educator_expenses.spouse")
                        .non_negative()
                } else {
                    Money::ZERO
                };
                return c.get_money("us.scha.educator_expenses").non_negative()
                    + c.get_money("us.scha.educator_expenses.taxpayer")
                        .non_negative()
                    + sp;
            }
            let cap = crate::Params::load().adjustments.educator_expense_max;
            let tp_ok = c
                .get("us.taxpayer.is_eligible_educator")
                .as_bool()
                .unwrap_or(true);
            let tp_excess = if tp_ok {
                (c.get_money("us.taxpayer.educator_expenses").non_negative() - cap).non_negative()
            } else {
                Money::ZERO
            };
            let sp_excess = if status(c) == FilingStatus::Mfj {
                let sp_ok = c
                    .get("us.spouse.is_eligible_educator")
                    .as_bool()
                    .unwrap_or(true);
                if sp_ok {
                    (c.get_money("us.spouse.educator_expenses").non_negative() - cap).non_negative()
                } else {
                    Money::ZERO
                }
            } else {
                Money::ZERO
            };
            tp_excess + sp_excess
        },
    )?;

    // Line 17z: Total other itemized deductions
    let mut l17z_deps = vec![
        "us.scha.l17a".to_string(),
        "us.scha.l17k".to_string(),
        "us.scha.ws.other_deductions_boundary".to_string(),
    ];
    l17z_deps.extend(other_17_ids);
    let l17z_refs: Vec<&str> = l17z_deps.iter().map(String::as_str).collect();
    sum(
        g,
        "us.scha.l17z",
        "Schedule A line 17z: Total other itemized deductions",
        "Sum of Schedule A lines 17a through 17k",
        C_A,
        &l17z_refs,
    )?;

    // Pre-§ 68 total, § 68 2/37 reduction, Line 18, Line 19
    sum(
        g,
        "us.scha.ws.pre_sec68_total",
        "Pre-§ 68 total itemized deductions",
        "Lines 4 + 7 + 10 + 15 + 16 + 17z",
        C_SEC68,
        &[
            "us.scha.l4",
            "us.scha.l7",
            "us.scha.l10",
            "us.scha.l15",
            "us.scha.l16",
            "us.scha.l17z",
        ],
    )?;

    money(
        g,
        "us.scha.ws.sec68.reduction",
        "IRC § 68 (2/37) overall itemized deduction reduction",
        "round((2/37) * min(pre_sec68_total, max(0, (AGI - l13a - l13b) - 37%_threshold)))",
        C_SEC68,
        &[
            "us.filing_status",
            "us.scha.ws.pre_sec68_total",
            "us.f1040.l11b",
            "us.f1040.l13a",
            "us.f1040.l13b",
        ],
        |c| {
            let s68 = &Phase2Params::load().sec68;
            Money::from_cents(compute_scha_sec68_reduction(
                c.get_money("us.scha.ws.pre_sec68_total").cents(),
                c.get_money("us.f1040.l11b").cents(),
                c.get_money("us.f1040.l13a").cents(),
                c.get_money("us.f1040.l13b").cents(),
                s68.threshold(status(c)).cents(),
                to_exact(s68.rate()),
            ))
        },
    )?;

    money(
        g,
        "us.scha.l18",
        "Schedule A line 18: Total itemized deductions",
        "max(0, us.scha.ws.pre_sec68_total - us.scha.ws.sec68.reduction)",
        C_A,
        &["us.scha.ws.pre_sec68_total", "us.scha.ws.sec68.reduction"],
        |c| {
            Money::from_cents(compute_scha_total_after_sec68(
                c.get_money("us.scha.ws.pre_sec68_total").cents(),
                c.get_money("us.scha.ws.sec68.reduction").cents(),
            ))
        },
    )?;

    bool_node(
        g,
        "us.scha.l19",
        "Schedule A line 19: Elect to itemize even if less than standard deduction",
        "Explicit Schedule A itemization election",
        C_A,
        &["us.scha.itemize_election"],
        |c| c.get_bool("us.scha.itemize_election"),
    )?;

    bool_node(
        g,
        "us.scha.supported",
        "Schedule A scope checks",
        "Emits Unsupported when out-of-scope Schedule A flags are set",
        C_A,
        &[
            "us.scha.has_unsupported_medical",
            "us.scha.has_unsupported_taxes",
            "us.scha.has_unsupported_mortgage",
            "us.scha.has_unsupported_charity",
        ],
        |c| {
            for id in [
                "us.scha.has_unsupported_medical",
                "us.scha.has_unsupported_taxes",
                "us.scha.has_unsupported_mortgage",
                "us.scha.has_unsupported_charity",
            ] {
                if c.get_bool(id) {
                    unsupported(c, id, C_A);
                }
            }
            true
        },
    )?;

    Ok(())
}

fn register_salt_worksheet(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "us.scha.ws.salt.l1",
        "SALT Worksheet line 1: Starting cap ($40,400)",
        "Phase2Params.salt.cap",
        C_SALT,
        &[],
        |_| Phase2Params::load().salt.cap,
    )?;
    copy(g, "us.scha.ws.salt.l2", "us.f1040.l11b", C_SALT)?;
    for field in ["3a", "3b", "3c", "3d"] {
        let dep = format!("us.scha.salt_exclusions.{field}");
        boundary_money(
            g,
            &format!("us.scha.ws.salt.l{field}"),
            "Foreign income exclusion addback",
            C_SALT,
            &dep,
        )?;
    }
    sum(
        g,
        "us.scha.ws.salt.l3e",
        "SALT Worksheet line 3e: Foreign income addbacks",
        "Sum of lines 3a..3d",
        C_SALT,
        &[
            "us.scha.ws.salt.l3a",
            "us.scha.ws.salt.l3b",
            "us.scha.ws.salt.l3c",
            "us.scha.ws.salt.l3d",
        ],
    )?;
    sum(
        g,
        "us.scha.ws.salt.l4",
        "SALT Worksheet line 4: Modified AGI",
        "Line 2 + line 3e",
        C_SALT,
        &["us.scha.ws.salt.l2", "us.scha.ws.salt.l3e"],
    )?;
    money(
        g,
        "us.scha.ws.salt.l5",
        "SALT Worksheet line 5: Phase-down threshold ($505,000 / $252,500 MFS)",
        "SALT phase-down MAGI threshold by filing status",
        C_SALT,
        &["us.filing_status"],
        |c| Phase2Params::load().salt.threshold(status(c)),
    )?;
    difference(
        g,
        "us.scha.ws.salt.l6",
        "SALT Worksheet line 6: MAGI excess",
        C_SALT,
        "us.scha.ws.salt.l4",
        "us.scha.ws.salt.l5",
    )?;
    money(
        g,
        "us.scha.ws.salt.l7",
        "SALT Worksheet line 7: Cap reduction (30% of excess)",
        "round(0.30 * line 6)",
        C_SALT,
        &["us.scha.ws.salt.l6"],
        |c| {
            Money::from_cents(compute_scha_salt_reduction(
                c.get_money("us.scha.ws.salt.l6").cents(),
                to_exact(Phase2Params::load().salt.phase_down_rate),
            ))
        },
    )?;
    money(
        g,
        "us.scha.ws.salt.l8",
        "SALT Worksheet line 8: Reduced SALT cap",
        "line 1 - line 7",
        C_SALT,
        &["us.scha.ws.salt.l1", "us.scha.ws.salt.l7"],
        |c| c.get_money("us.scha.ws.salt.l1") - c.get_money("us.scha.ws.salt.l7"),
    )?;
    money(
        g,
        "us.scha.ws.salt.l9",
        "SALT Worksheet line 9: SALT cap floor ($10,000)",
        "max(line 8, $10,000)",
        C_SALT,
        &["us.scha.ws.salt.l8"],
        |c| {
            Money::from_cents(compute_scha_salt_floored_cap(
                c.get_money("us.scha.ws.salt.l8").cents(),
                Phase2Params::load().salt.floor.cents(),
            ))
        },
    )?;
    money(
        g,
        "us.scha.ws.salt.l10",
        "SALT Worksheet line 10: Allowed SALT deduction",
        "min(line 5d, line 9 / mfs_divisor)",
        C_SALT,
        &["us.scha.ws.salt.l9", "us.scha.l5d", "us.filing_status"],
        |c| {
            Money::from_cents(compute_scha_salt_allowed(
                c.get_money("us.scha.l5d").cents(),
                c.get_money("us.scha.ws.salt.l9").cents(),
                status(c) == FilingStatus::Mfs,
                Phase2Params::load().salt.mfs_divisor,
            ))
        },
    )
}

fn register_mortgage_and_mip(g: &mut Graph) -> Result<(), GraphError> {
    bool_node(
        g,
        "us.scha.l8",
        "Mortgage nonacquisition-proceeds checkbox",
        "Taxpayer confirms outstanding mortgage proceeds were not all acquisition/improvement proceeds",
        C_MORT,
        &["us.scha.mortgage.has_nonacquisition_proceeds"],
        |c| c.get_bool("us.scha.mortgage.has_nonacquisition_proceeds"),
    )?;
    for (n, field) in [(1, "first_balance"), (2, "last_balance")] {
        copy(
            g,
            &format!("us.scha.ws.balance.l{n}"),
            &format!("us.scha.mortgage.{field}"),
            C_MORT,
        )?;
    }
    sum(
        g,
        "us.scha.ws.balance.l3",
        "First plus last mortgage balance",
        "line 1 + line 2",
        C_MORT,
        &["us.scha.ws.balance.l1", "us.scha.ws.balance.l2"],
    )?;
    money(
        g,
        "us.scha.ws.balance.l4",
        "Average first and last mortgage balance",
        "(first + last) / 2",
        C_MORT,
        &["us.scha.ws.balance.l3"],
        |c| {
            Money::from_cents(compute_scha_mortgage_first_last_avg(
                c.get_money("us.scha.ws.balance.l3").cents(),
            ))
        },
    )?;
    copy(
        g,
        "us.scha.ws.interestbalance.l1",
        "us.scha.mortgage.current_year_interest",
        C_MORT,
    )?;
    g.register_derived(t4a_graph::DerivedNodeDef::new(
        "us.scha.ws.interestbalance.l2",
        "Lowest annual mortgage rate",
        "Documented lowest annual rate",
        vec![t4a_graph::Citation::new(C_MORT)],
        vec!["us.scha.mortgage.annual_rate_percent".into()],
        |c| {
            Value::Rate(Rate::new(
                i128::from(c.get_money("us.scha.mortgage.annual_rate_percent").cents()),
                10_000,
            ))
        },
    ))?;
    money(
        g,
        "us.scha.ws.interestbalance.l3",
        "Average mortgage balance by interest/rate",
        "current-year interest / lowest annual rate",
        C_MORT,
        &[
            "us.scha.ws.interestbalance.l1",
            "us.scha.ws.interestbalance.l2",
        ],
        |c| {
            let interest = c.get_money("us.scha.ws.interestbalance.l1");
            if let Some(rate) = c.get_rate("us.scha.ws.interestbalance.l2")
                && rate.numerator() > 0
            {
                return Money::from_cents(compute_scha_mortgage_interest_rate_avg(
                    interest.cents(),
                    to_exact(rate),
                ));
            }
            if interest != Money::ZERO {
                unsupported(c, "us.scha.mortgage.annual_rate_percent", C_MORT);
            }
            Money::ZERO
        },
    )?;
    money(
        g,
        "us.scha.mortgage.calculated_average",
        "Selected substantiated single-loan average",
        "Selected eligible first/last or interest/rate method",
        C_MORT,
        &[
            "us.scha.mortgage.average_method",
            "us.scha.mortgage.average_is_eligible",
            "us.scha.ws.balance.l4",
            "us.scha.ws.interestbalance.l3",
        ],
        |c| match c.get_str("us.scha.mortgage.average_method") {
            None => Money::ZERO,
            Some(method) => {
                if !c.get_bool("us.scha.mortgage.average_is_eligible") {
                    unsupported(c, "us.scha.mortgage.average_method", C_MORT);
                }
                match method {
                    "first_last" => c.get_money("us.scha.ws.balance.l4"),
                    "interest_rate" => c.get_money("us.scha.ws.interestbalance.l3"),
                    _ => {
                        unsupported(c, "us.scha.mortgage.average_method", C_MORT);
                        Money::ZERO
                    }
                }
            }
        },
    )?;

    for (reported, suffix) in [(true, "reported"), (false, "unreported")] {
        money(
            g,
            &format!("us.scha.mortgage.points_{suffix}.current"),
            "Deductible points for current year",
            "Qualified immediate share plus ratable remainder or remaining points on early termination",
            C_MORT,
            &[
                "us.scha.mortgage.points.*.paid",
                "us.scha.mortgage.points.*.is_reported",
                "us.scha.mortgage.points.*.is_eligible",
                "us.scha.mortgage.points.*.has_ended",
                "us.scha.mortgage.points.*.is_same_lender_refinance",
                "us.scha.mortgage.points.*.previously_deducted",
                "us.scha.mortgage.points.*.eligible_immediate_share",
                "us.scha.mortgage.points.*.term_months",
                "us.scha.mortgage.points.*.payments_this_year",
                "us.1098.*.box6",
            ],
            move |c| {
                c.query("us.scha.mortgage.points.*.paid")
                    .iter()
                    .map(|(id, v)| {
                        let base = id.trim_end_matches(".paid");
                        if c.get_bool(&format!("{base}.is_reported")) != reported {
                            return Money::ZERO;
                        }
                        let paid = v.as_money().unwrap_or_default();
                        qualified(c, base, paid, C_MORT);
                        let has_ended = c.get_bool(&format!("{base}.has_ended"));
                        let is_same_lender_refinance =
                            c.get_bool(&format!("{base}.is_same_lender_refinance"));
                        if has_ended && is_same_lender_refinance {
                            unsupported(c, base, C_MORT);
                        }
                        let immediate = c
                            .get_money(&format!("{base}.eligible_immediate_share"))
                            .min(paid)
                            .non_negative();
                        let term = c.get_integer(&format!("{base}.term_months"));
                        let payments = c.get_integer(&format!("{base}.payments_this_year"));
                        if !(has_ended && !is_same_lender_refinance)
                            && paid > immediate
                            && (term <= 0 || payments < 0 || payments > term)
                        {
                            unsupported(c, id, C_MORT);
                        }
                        Money::from_cents(compute_scha_points_current(PointsInputKernel {
                            paid_cents: paid.cents(),
                            previously_deducted_cents: c
                                .get_money(&format!("{base}.previously_deducted"))
                                .cents(),
                            eligible_immediate_share_cents: immediate.cents(),
                            has_ended,
                            is_same_lender_refinance,
                            term_months: term,
                            payments_this_year: payments,
                        }))
                    })
                    .sum()
            },
        )?;
    }

    bool_node(
        g,
        "us.scha.mortgage.points_supported",
        "Reported points require allocation evidence",
        "1098 points do not establish immediate deductibility",
        C_MORT,
        &[
            "us.1098.*.box6",
            "us.scha.mortgage.points.*.paid",
            "us.scha.mortgage.points.*.is_reported",
        ],
        |c| {
            let allocated: Money = c
                .query("us.scha.mortgage.points.*.paid")
                .iter()
                .filter(|(id, _)| {
                    c.get_bool(&format!("{}.is_reported", id.trim_end_matches(".paid")))
                })
                .map(|(_, v)| v.as_money().unwrap_or_default())
                .sum();
            if c.sum_money("us.1098.*.box6") > allocated {
                unsupported(c, "us.1098.*.box6", C_MORT);
            }
            true
        },
    )?;

    for (n, field) in [
        (1, "grandfathered_average"),
        (2, "older_acquisition_average"),
        (7, "newer_acquisition_average"),
    ] {
        let dep = format!("us.scha.mortgage.{field}");
        let dep_owned = dep.clone();
        money(
            g,
            &format!("us.scha.ws.mortgage.l{n}"),
            "Qualifying mortgage category average balance",
            "Aggregate lender-supported balance plus optional single-loan average",
            C_MORT,
            &[
                dep.as_str(),
                "us.scha.mortgage.calculated_average",
                "us.scha.mortgage.average_vintage",
            ],
            move |c| {
                let selected = match n {
                    1 => "grandfathered",
                    2 => "older",
                    _ => "newer",
                };
                c.get_money(&dep_owned)
                    + if c.get_str("us.scha.mortgage.average_vintage") == Some(selected) {
                        c.get_money("us.scha.mortgage.calculated_average")
                    } else {
                        Money::ZERO
                    }
            },
        )?;
    }

    sum(
        g,
        "us.scha.ws.mortgage.l12",
        "Combined qualified average balances",
        "l1 + l2 + l7",
        C_MORT,
        &[
            "us.scha.ws.mortgage.l1",
            "us.scha.ws.mortgage.l2",
            "us.scha.ws.mortgage.l7",
        ],
    )?;

    for (n, older) in [(3, true), (8, false)] {
        money(
            g,
            &format!("us.scha.ws.mortgage.l{n}"),
            "Acquisition debt limit",
            "Vintage cap divided by MFS divisor",
            C_MORT,
            &["us.filing_status"],
            move |c| {
                let mp = &Phase2Params::load().mortgage;
                let cap = if older { mp.older_cap } else { mp.newer_cap };
                Money::from_cents(compute_scha_mortgage_cap(
                    cap.cents(),
                    status(c) == FilingStatus::Mfs,
                    mp.mfs_divisor,
                ))
            },
        )?;
    }

    sum(
        g,
        "us.scha.ws.mortgage.l5",
        "Older balances",
        "l1 + l2",
        C_MORT,
        &["us.scha.ws.mortgage.l1", "us.scha.ws.mortgage.l2"],
    )?;

    for (n, a, b, is_min) in [
        (4, 1, 3, false),
        (6, 4, 5, true),
        (9, 6, 8, false),
        (11, 9, 10, true),
    ] {
        let (aa, bb) = (
            format!("us.scha.ws.mortgage.l{a}"),
            format!("us.scha.ws.mortgage.l{b}"),
        );
        let mut deps = vec![aa.clone(), bb.clone()];
        if n == 11 {
            deps.extend([
                "us.scha.ws.mortgage.l6".into(),
                "us.scha.ws.mortgage.l7".into(),
                "us.scha.ws.mortgage.l8".into(),
            ]);
        }
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        money(
            g,
            &format!("us.scha.ws.mortgage.l{n}"),
            "Mortgage limit worksheet",
            "Table 1 min/max and line 6 shortcut",
            C_MORT,
            &dep_refs,
            move |c| {
                if n == 11 {
                    return Money::from_cents(compute_scha_mortgage_l11(
                        c.get_money("us.scha.ws.mortgage.l6").cents(),
                        c.get_money("us.scha.ws.mortgage.l7").cents(),
                        c.get_money("us.scha.ws.mortgage.l8").cents(),
                        c.get_money(&aa).cents(),
                        c.get_money(&bb).cents(),
                    ));
                }
                if is_min {
                    c.get_money(&aa).min(c.get_money(&bb))
                } else {
                    c.get_money(&aa).max(c.get_money(&bb))
                }
            },
        )?;
    }

    sum(
        g,
        "us.scha.ws.mortgage.l10",
        "Combined acquisition balances",
        "l6 + l7",
        C_MORT,
        &["us.scha.ws.mortgage.l6", "us.scha.ws.mortgage.l7"],
    )?;
    sum(
        g,
        "us.scha.ws.mortgage.l13",
        "Qualified interest before debt limit",
        "1098 box 1 + shorthand mortgage interest + unreported interest",
        C_MORT,
        &[
            "us.1098.*.box1",
            "us.scha.mortgage_interest_1098",
            "us.scha.mortgage.interest_not_reported",
            "us.scha.mortgage_interest_unreported",
        ],
    )?;

    g.register_derived(t4a_graph::DerivedNodeDef::new(
        "us.scha.ws.mortgage.l14",
        "Deductible mortgage ratio",
        "min(1, qualified limit / average balances), rounded to 3 places",
        vec![t4a_graph::Citation::new(C_MORT)],
        vec![
            "us.scha.ws.mortgage.l11".into(),
            "us.scha.ws.mortgage.l12".into(),
            "us.scha.ws.mortgage.l13".into(),
            "us.scha.mortgage.is_eligible".into(),
            "us.scha.mortgage.points_reported.current".into(),
            "us.scha.mortgage.points_unreported.current".into(),
            "us.scha.mortgage_points".into(),
        ],
        |c| {
            let avg = c.get_money("us.scha.ws.mortgage.l12");
            let interest = c.get_money("us.scha.ws.mortgage.l13");
            let total = interest
                + c.get_money("us.scha.mortgage.points_reported.current")
                + c.get_money("us.scha.mortgage.points_unreported.current")
                + c.get_money("us.scha.mortgage_points");
            if total != Money::ZERO
                && c.get("us.scha.mortgage.is_eligible").as_bool() == Some(false)
            {
                unsupported(c, "us.scha.mortgage", C_MORT);
            }
            if total != Money::ZERO && avg <= Money::ZERO {
                unsupported(c, "us.scha.mortgage.total_average", C_MORT);
            }
            Value::Rate(from_exact(compute_scha_mortgage_ratio(
                c.get_money("us.scha.ws.mortgage.l11").cents(),
                avg.cents(),
            )))
        },
    ))?;

    money(
        g,
        "us.scha.ws.mortgage.l15",
        "Deductible mortgage interest",
        "interest * Table 1 ratio",
        C_MORT,
        &["us.scha.ws.mortgage.l13", "us.scha.ws.mortgage.l14"],
        |c| {
            Money::from_cents(compute_scha_mortgage_deductible(
                c.get_money("us.scha.ws.mortgage.l13").cents(),
                to_exact(c.get_rate("us.scha.ws.mortgage.l14").unwrap_or(Rate::ZERO)),
            ))
        },
    )?;
    difference(
        g,
        "us.scha.ws.mortgage.l16",
        "Nondeductible home mortgage interest",
        C_MORT,
        "us.scha.ws.mortgage.l13",
        "us.scha.ws.mortgage.l15",
    )?;

    for (line, interest, int_short, points, pts_short) in [
        (
            "8a",
            "us.1098.*.box1",
            "us.scha.mortgage_interest_1098",
            "us.scha.mortgage.points_reported.current",
            "us.scha.mortgage.no_points",
        ),
        (
            "8b",
            "us.scha.mortgage.interest_not_reported",
            "us.scha.mortgage_interest_unreported",
            "us.scha.mortgage.no_points",
            "us.scha.mortgage.no_points",
        ),
        (
            "8c",
            "us.scha.mortgage.no_interest",
            "us.scha.mortgage.no_interest",
            "us.scha.mortgage.points_unreported.current",
            "us.scha.mortgage_points",
        ),
    ] {
        let deps = [
            interest,
            int_short,
            points,
            pts_short,
            "us.scha.ws.mortgage.l14",
        ];
        let (int_s, int_short_s, pts_s, pts_short_s) = (
            interest.to_string(),
            int_short.to_string(),
            points.to_string(),
            pts_short.to_string(),
        );
        if line == "8a" {
            money(
                g,
                "us.scha.l8a_personal_base",
                "Schedule A line 8a personal base: Mortgage interest/points before Form 8829",
                "Qualifying interest and points * Table 1 ratio before Form 8829 adjustment",
                C_MORT,
                &deps,
                move |c| {
                    let get = |id: &str| {
                        if id.contains('*') {
                            c.sum_money(id)
                        } else {
                            c.get_money(id)
                        }
                    };
                    Money::from_cents(compute_scha_mortgage_deductible(
                        (get(&int_s) + get(&int_short_s) + get(&pts_s) + get(&pts_short_s)).cents(),
                        to_exact(c.get_rate("us.scha.ws.mortgage.l14").unwrap_or(Rate::ZERO)),
                    ))
                },
            )?;
            money(
                g,
                "us.scha.l8a",
                "Schedule A line 8a: Deductible mortgage interest/points",
                "Personal portion of qualifying home mortgage interest and points",
                C_MORT,
                &[
                    "us.scha.l8a_personal_base",
                    "us.f8829.scha_mortgage_adjustment",
                ],
                |c| {
                    (c.get_money("us.scha.l8a_personal_base")
                        + c.get_money("us.f8829.scha_mortgage_adjustment"))
                    .non_negative()
                },
            )?;
        } else {
            money(
                g,
                &format!("us.scha.l{line}"),
                &format!("Schedule A line {line}: Deductible mortgage interest/points"),
                "Qualifying interest and points * Table 1 ratio",
                C_MORT,
                &deps,
                move |c| {
                    let get = |id: &str| {
                        if id.contains('*') {
                            c.sum_money(id)
                        } else {
                            c.get_money(id)
                        }
                    };
                    Money::from_cents(compute_scha_mortgage_deductible(
                        (get(&int_s) + get(&int_short_s) + get(&pts_s) + get(&pts_short_s)).cents(),
                        to_exact(c.get_rate("us.scha.ws.mortgage.l14").unwrap_or(Rate::ZERO)),
                    ))
                },
            )?;
        }
    }

    // Line 8d: Restored Mortgage Insurance Premiums (§ 70108, § 163(h)(3)(E))
    money(
        g,
        "us.scha.l8d",
        "Schedule A line 8d: Mortgage insurance premiums",
        "Qualified MIP phased out 10% per $1,000 ($500 MFS) over $100,000 ($50,000 MFS) AGI",
        C_MIP,
        &[
            "us.filing_status",
            "us.f1040.l11b",
            "us.1098.*.box5",
            "us.scha.mortgage.mip_paid",
            "us.scha.mortgage_insurance_premiums",
            "us.scha.mortgage.mip_contract_post_2006",
            "us.scha.mortgage.mip_is_acquisition_debt",
            "us.f8829.scha_mip_raw_adjustment",
        ],
        |c| {
            let direct = (c.sum_money("us.1098.*.box5")
                + c.get_money("us.scha.mortgage.mip_paid")
                + c.get_money("us.scha.mortgage_insurance_premiums"))
            .non_negative();
            if c.get("us.scha.mortgage.mip_contract_post_2006").as_bool() == Some(false)
                || c.get("us.scha.mortgage.mip_is_acquisition_debt").as_bool() == Some(false)
            {
                let f8829_only = c
                    .get_money("us.f8829.scha_mip_raw_adjustment")
                    .non_negative();
                if f8829_only.is_zero() {
                    return Money::ZERO;
                }
            }
            let base = if c.get("us.scha.mortgage.mip_contract_post_2006").as_bool() == Some(false)
                || c.get("us.scha.mortgage.mip_is_acquisition_debt").as_bool() == Some(false)
            {
                Money::ZERO
            } else {
                direct
            };
            let raw = (base + c.get_money("us.f8829.scha_mip_raw_adjustment")).non_negative();
            if raw.is_zero() {
                return Money::ZERO;
            }
            let mip = &Phase2Params::load().mip;
            let (thresh, step) = if status(c) == FilingStatus::Mfs {
                (mip.threshold_mfs, mip.step_mfs)
            } else {
                (mip.threshold_other, mip.step_other)
            };
            Money::from_cents(compute_scha_mip_deduction(
                raw.cents(),
                c.get_money("us.f1040.l11b").cents(),
                MipParamsKernel {
                    threshold_cents: thresh.cents(),
                    step_cents: step.cents(),
                },
            ))
        },
    )?;

    sum(
        g,
        "us.scha.l8e",
        "Schedule A line 8e: Total home mortgage interest and MIP",
        "Lines 8a + 8b + 8c + 8d",
        C_A,
        &["us.scha.l8a", "us.scha.l8b", "us.scha.l8c", "us.scha.l8d"],
    )
}

fn register_charity(g: &mut Graph) -> Result<(), GraphError> {
    // Gross substantiated current-year gifts by bucket
    for (n, category) in [
        (6, "capital_gain_other"),
        (7, "ordinary_other"),
        (8, "capital_gain_first"),
        (9, "ordinary_first"),
        (10, "cash_first"),
    ] {
        let pattern = format!("us.scha.charity.{category}.*.amount");
        let eligible = format!("us.scha.charity.{category}.*.is_eligible");
        let acknowledgment = format!("us.scha.charity.{category}.*.has_acknowledgment");
        let benefits = format!("us.scha.charity.{category}.*.benefits");
        let noncash = format!("us.scha.charity.{category}.*.is_noncash");
        let mut deps = vec![pattern.clone(), eligible, acknowledgment, benefits, noncash];
        if category == "cash_first" {
            deps.push("us.scha.charity_miles".into());
            deps.push("us.scha.charity_cash".into());
        } else if category == "ordinary_first" {
            deps.push("us.scha.charity_noncash".into());
            deps.push("us.f8283.a.category_total.ordinary_first".into());
            deps.push("us.f8283.b.category_total.ordinary_first".into());
        } else if category == "capital_gain_first" {
            deps.push("us.f8283.a.category_total.capital_gain_first".into());
            deps.push("us.f8283.b.category_total.capital_gain_first".into());
        } else if category == "capital_gain_other" {
            deps.push("us.f8283.a.category_total.capital_gain_other".into());
            deps.push("us.f8283.b.category_total.capital_gain_other".into());
        }
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        money(
            g,
            &format!("us.scha.ws.charity.l{n}"),
            "Substantiated current-year gifts net of benefits",
            "Sum eligible gifts less benefits (plus charitable mileage for cash_first and Form 8283 noncash buckets)",
            C_CHARITY,
            &dep_refs,
            move |c| {
                let mut total: Money = c
                    .query(&pattern)
                    .iter()
                    .map(|(id, v)| {
                        let base = id.trim_end_matches(".amount");
                        let gross = v.as_money().unwrap_or_default().non_negative();
                        qualified(c, base, gross, C_CHARITY);
                        if category == "ordinary_other" && c.get_bool(&format!("{base}.is_noncash"))
                        {
                            unsupported(c, base, C_CHARITY);
                        }
                        if gross >= Phase2Params::load().charity.acknowledgment
                            && !c.get_bool(&format!("{base}.has_acknowledgment"))
                        {
                            unsupported(c, base, C_CHARITY);
                        }
                        (gross - c.get_money(&format!("{base}.benefits")).non_negative())
                            .non_negative()
                    })
                    .sum();
                if category == "cash_first" {
                    total += c.get_money("us.scha.charity_cash").non_negative();
                    let cmiles = c.get_integer("us.scha.charity_miles").max(0);
                    if cmiles > 0 {
                        let rate = Phase2Params::load().mileage.charitable;
                        total += sum_mileage_dollars(cmiles, rate, 0, Rate::ZERO);
                    }
                } else {
                    if category == "ordinary_first" {
                        total += c.get_money("us.scha.charity_noncash").non_negative();
                    }
                    if matches!(
                        category,
                        "capital_gain_other" | "capital_gain_first" | "ordinary_first"
                    ) {
                        let f8283_sum = c
                            .get_money(&format!("us.f8283.a.category_total.{category}"))
                            + c.get_money(&format!("us.f8283.b.category_total.{category}"));
                        if total == Money::ZERO {
                            total = f8283_sum;
                        } else if f8283_sum != Money::ZERO && f8283_sum != total {
                            total += f8283_sum;
                        }
                    }
                }
                total
            },
        )?;
    }

    for n in [1, 2, 4, 5] {
        boundary_money(
            g,
            &format!("us.scha.ws.charity.l{n}"),
            "Conservation or for-use gifts",
            C_CHARITY,
            &format!("us.scha.charity.unsupported_category{n}"),
        )?;
    }

    // Schedule A Line 11 (gross cash gifts) and Line 12 (gross noncash gifts; Unsupported if > $500)
    money(
        g,
        "us.scha.l11",
        "Schedule A line 11: Gifts by cash or check",
        "cash_first (incl. $0.14/mi charitable miles) + cash ordinary_other",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l10",
            "us.scha.ws.charity.l7",
            "us.scha.charity.ordinary_other.*.is_noncash",
        ],
        |c| c.get_money("us.scha.ws.charity.l10") + c.get_money("us.scha.ws.charity.l7"),
    )?;

    money(
        g,
        "us.scha.l12",
        "Schedule A line 12: Other than by cash or check",
        "ordinary_first + capital_gain_first + capital_gain_other (Form 8283 Sections A & B when > $500)",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l6",
            "us.scha.ws.charity.l8",
            "us.scha.ws.charity.l9",
            "us.scha.charity_noncash",
            "us.f8283.inputs_valid",
            "us.f8283.b.inputs_valid",
        ],
        |c| {
            let _ = (
                c.get("us.f8283.inputs_valid"),
                c.get("us.f8283.b.inputs_valid"),
            );
            let shorthand_noncash = c.get_money("us.scha.charity_noncash").non_negative();
            if shorthand_noncash > Phase2Params::load().charity.form8283 {
                c.emit_unsupported(
                    "Noncash charitable gifts over $500 entered via shorthand us.scha.charity_noncash require Form 8283 Section A/B details",
                    vec!["us.scha.charity_noncash".into()],
                    Some(C_CHARITY.into()),
                );
            }
            c.get_money("us.scha.ws.charity.l6")
                + c.get_money("us.scha.ws.charity.l8")
                + c.get_money("us.scha.ws.charity.l9")
        },
    )?;

    copy(g, "us.scha.ws.charity.l11", "us.f1040.l11b", C_CHARITY)?;
    for (n, pct) in [
        (12, 60),
        (15, 50),
        (19, 50),
        (22, 30),
        (26, 50),
        (29, 30),
        (32, 50),
        (35, 30),
        (38, 20),
    ] {
        money(
            g,
            &format!("us.scha.ws.charity.l{n}"),
            "Charity AGI percentage ceiling",
            "max(0, AGI) * category percentage",
            C_CHARITY,
            &["us.scha.ws.charity.l11"],
            move |c| {
                let cp = &Phase2Params::load().charity;
                let rate = match pct {
                    60 => cp.cash_rate,
                    50 => cp.ordinary_rate,
                    30 => cp.other_rate,
                    _ => cp.capital_gain_other_rate,
                };
                Money::from_cents(compute_scha_charity_agi_limit(
                    c.get_money("us.scha.ws.charity.l11").cents(),
                    to_exact(rate),
                ))
            },
        )?;
    }

    // Prior-year carryover validation and opening balances (2021..=2025)
    let mut carryover_input_deps = vec![
        "us.scha.charity.has_complex_carryover".to_string(),
        "us.scha.charity.elects_50pct_basis".to_string(),
    ];
    for i in 0..MAX_CARRYOVER_ROWS {
        carryover_input_deps.push(format!("us.scha.charity.carryover.{i}.amount"));
        carryover_input_deps.push(format!("us.scha.charity.carryover.{i}.year"));
        carryover_input_deps.push(format!("us.scha.charity.carryover.{i}.category"));
    }
    for cat in CATS {
        carryover_input_deps.push(format!("us.scha.charity_carryover.{cat}"));
        carryover_input_deps.push(format!("us.scha.charity.carryover.{cat}"));
        for y in 2021..=2025 {
            carryover_input_deps.push(format!("us.scha.charity_carryover.{cat}.{y}"));
            carryover_input_deps.push(format!("us.scha.charity.carryover.{cat}.{y}"));
        }
    }
    let carryover_dep_refs: Vec<&str> = carryover_input_deps.iter().map(String::as_str).collect();

    bool_node(
        g,
        "us.scha.ws.charity_carryover.inputs_valid",
        "Schedule A Line 14 carryover input validation",
        "Validates carryover years 2021..=2025, categories, and complex/basis-election boundaries",
        C_CHARITY,
        &carryover_dep_refs,
        |c| {
            let mut valid = true;
            if c.get_bool("us.scha.charity.has_complex_carryover") {
                valid = false;
                unsupported(c, "us.scha.charity.has_complex_carryover", C_CHARITY);
            }
            let mut has_cg_carry = c
                .get_money("us.scha.charity_carryover.capital_gain_first")
                .non_negative()
                + c.get_money("us.scha.charity.carryover.capital_gain_first")
                    .non_negative();
            for y in 2021..=2025 {
                has_cg_carry += c
                    .get_money(&format!("us.scha.charity_carryover.capital_gain_first.{y}"))
                    .non_negative()
                    + c.get_money(&format!("us.scha.charity.carryover.capital_gain_first.{y}"))
                        .non_negative();
            }
            let min_year = 2026 - Phase2Params::load().charity.carryover_years;
            for i in 0..MAX_CARRYOVER_ROWS {
                let id = format!("us.scha.charity.carryover.{i}.amount");
                let amount = c.get_money(&id);
                if amount == Money::ZERO {
                    continue;
                }
                let year = c.get_integer(&format!("us.scha.charity.carryover.{i}.year"));
                let cat = c
                    .get_str(&format!("us.scha.charity.carryover.{i}.category"))
                    .unwrap_or("");
                if !CATS.contains(&cat) || !(min_year..2026).contains(&year) {
                    valid = false;
                    unsupported(c, &id, C_CHARITY);
                    continue;
                }
                if cat == "capital_gain_first" {
                    has_cg_carry += amount.non_negative();
                }
            }
            if c.get_bool("us.scha.charity.elects_50pct_basis") && has_cg_carry > Money::ZERO {
                valid = false;
                unsupported(c, "us.scha.charity.elects_50pct_basis", C_CHARITY);
            }
            valid
        },
    )?;

    let mut indexed_carryover_deps = Vec::new();
    for i in 0..MAX_CARRYOVER_ROWS {
        indexed_carryover_deps.push(format!("us.scha.charity.carryover.{i}.amount"));
        indexed_carryover_deps.push(format!("us.scha.charity.carryover.{i}.year"));
        indexed_carryover_deps.push(format!("us.scha.charity.carryover.{i}.category"));
    }

    for cat in CATS {
        for y in 2021..=2025 {
            let direct_a = format!("us.scha.charity_carryover.{cat}.{y}");
            let direct_b = format!("us.scha.charity.carryover.{cat}.{y}");
            let agg_a = format!("us.scha.charity_carryover.{cat}");
            let agg_b = format!("us.scha.charity.carryover.{cat}");
            let mut open_deps = indexed_carryover_deps.clone();
            open_deps.push(direct_a.clone());
            open_deps.push(direct_b.clone());
            open_deps.push(agg_a.clone());
            open_deps.push(agg_b.clone());
            let open_dep_refs: Vec<&str> = open_deps.iter().map(String::as_str).collect();
            money(
                g,
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.opening"),
                "Opening TY2026 charitable carryover balance",
                "Sum of carryover entries matching (category, year)",
                C_CHARITY,
                &open_dep_refs,
                move |c| {
                    let mut total = c.get_money(&direct_a).non_negative()
                        + c.get_money(&direct_b).non_negative();
                    if y == 2025 {
                        total +=
                            c.get_money(&agg_a).non_negative() + c.get_money(&agg_b).non_negative();
                    }
                    for i in 0..MAX_CARRYOVER_ROWS {
                        let amount = c
                            .get_money(&format!("us.scha.charity.carryover.{i}.amount"))
                            .non_negative();
                        if amount > Money::ZERO
                            && c.get_integer(&format!("us.scha.charity.carryover.{i}.year")) == y
                            && c.get_str(&format!("us.scha.charity.carryover.{i}.category"))
                                == Some(cat)
                        {
                            total += amount;
                        }
                    }
                    total
                },
            )?;
        }
        let open_ids: Vec<String> = (2021..=2025)
            .map(|y| format!("us.scha.ws.charity_carryover.{cat}.{y}.opening"))
            .collect();
        let open_refs: Vec<&str> = open_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.opening_total"),
            "Category total opening carryover",
            "Sum of 2021..=2025 opening carryovers",
            C_CHARITY,
            &open_refs,
        )?;
    }

    let register_category_fifo = |g: &mut Graph, cat: &'static str| -> Result<(), GraphError> {
        for y in 2021..=2025 {
            let open_id = format!("us.scha.ws.charity_carryover.{cat}.{y}.opening");
            let cap_id = format!("us.scha.ws.charity_carryover.{cat}.avail_cap");
            let prior_abs: Vec<String> = (2021..y)
                .map(|p| format!("us.scha.ws.charity_carryover.{cat}.{p}.absorbed"))
                .collect();
            let mut deps: Vec<String> = vec![open_id.clone(), cap_id.clone()];
            deps.extend(prior_abs.clone());
            let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
            money(
                g,
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.absorbed"),
                "FIFO absorbed carryover in TY2026",
                "min(opening, max(0, avail_cap - prior_years_absorbed))",
                C_CHARITY,
                &dep_refs,
                move |c| {
                    let used: Money = prior_abs.iter().map(|id| c.get_money(id)).sum();
                    Money::from_cents(compute_scha_charity_fifo_step(
                        c.get_money(&open_id).cents(),
                        c.get_money(&cap_id).cents(),
                        used.cents(),
                    ))
                },
            )?;
            difference(
                g,
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.remaining"),
                "Remaining unabsorbed carryover after TY2026",
                C_CHARITY,
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.opening"),
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.absorbed"),
            )?;
        }
        let abs_ids: Vec<String> = (2021..=2025)
            .map(|y| format!("us.scha.ws.charity_carryover.{cat}.{y}.absorbed"))
            .collect();
        let abs_refs: Vec<&str> = abs_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.absorbed_total"),
            "Total absorbed carryover for category",
            "Sum of 2021..=2025 absorbed carryovers",
            C_CHARITY,
            &abs_refs,
        )?;
        copy(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.2021.expired"),
            &format!("us.scha.ws.charity_carryover.{cat}.2021.remaining"),
            C_CHARITY,
        )?;
        for y in 2022..=2025 {
            copy(
                g,
                &format!("us.scha.ws.charity_carryover.{cat}.carryforward_2027.{y}"),
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.remaining"),
                C_CHARITY,
            )?;
        }
        Ok(())
    };

    // Step 1: cash_first (60% AGI limit)
    minimum(
        g,
        "us.scha.ws.charity.l13",
        "Tentative allowed cash_first",
        C_CHARITY,
        "us.scha.ws.charity.l10",
        "us.scha.ws.charity.l12",
    )?;
    difference(
        g,
        "us.scha.ws.charity.l14",
        "Percentage-limit excess cash_first",
        C_CHARITY,
        "us.scha.ws.charity.l10",
        "us.scha.ws.charity.l13",
    )?;
    difference(
        g,
        "us.scha.ws.charity_carryover.cash_first.avail_cap",
        "Remaining 60% AGI capacity for cash_first carryovers",
        C_CHARITY,
        "us.scha.ws.charity.l12",
        "us.scha.ws.charity.l13",
    )?;
    register_category_fifo(g, "cash_first")?;

    // Step 2: ordinary_first (50% AGI limit)
    money(
        g,
        "us.scha.ws.charity.l16",
        "Remaining 50% capacity after cash_first",
        "max(0, l15 - (l13 + cash_first.absorbed_total))",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l15",
            "us.scha.ws.charity.l13",
            "us.scha.ws.charity_carryover.cash_first.absorbed_total",
        ],
        |c| {
            (c.get_money("us.scha.ws.charity.l15")
                - c.get_money("us.scha.ws.charity.l13")
                - c.get_money("us.scha.ws.charity_carryover.cash_first.absorbed_total"))
            .non_negative()
        },
    )?;
    minimum(
        g,
        "us.scha.ws.charity.l17",
        "Tentative allowed ordinary_first",
        C_CHARITY,
        "us.scha.ws.charity.l9",
        "us.scha.ws.charity.l16",
    )?;
    difference(
        g,
        "us.scha.ws.charity.l18",
        "Percentage-limit excess ordinary_first",
        C_CHARITY,
        "us.scha.ws.charity.l9",
        "us.scha.ws.charity.l17",
    )?;
    difference(
        g,
        "us.scha.ws.charity_carryover.ordinary_first.avail_cap",
        "Remaining 50% AGI capacity for ordinary_first carryovers",
        C_CHARITY,
        "us.scha.ws.charity.l16",
        "us.scha.ws.charity.l17",
    )?;
    register_category_fifo(g, "ordinary_first")?;

    // Step 3: ordinary_other (30% AGI limit)
    sum(
        g,
        "us.scha.ws.charity.l20",
        "Total 50%-org gifts and carryovers",
        "l8 + l9 + l10 + cash_first/ordinary_first/capital_gain_first opening carryovers",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l8",
            "us.scha.ws.charity.l9",
            "us.scha.ws.charity.l10",
            "us.scha.ws.charity_carryover.cash_first.opening_total",
            "us.scha.ws.charity_carryover.ordinary_first.opening_total",
            "us.scha.ws.charity_carryover.capital_gain_first.opening_total",
        ],
    )?;
    difference(
        g,
        "us.scha.ws.charity.l21",
        "Remaining 50% cap for ordinary_other",
        C_CHARITY,
        "us.scha.ws.charity.l19",
        "us.scha.ws.charity.l20",
    )?;
    sum(
        g,
        "us.scha.ws.charity.l23",
        "Total ordinary_other gifts",
        "l5 + l7",
        C_CHARITY,
        &["us.scha.ws.charity.l5", "us.scha.ws.charity.l7"],
    )?;
    money(
        g,
        "us.scha.ws.charity.l24",
        "Tentative allowed ordinary_other",
        "min(l21, l22, l23)",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l21",
            "us.scha.ws.charity.l22",
            "us.scha.ws.charity.l23",
        ],
        |c| {
            c.get_money("us.scha.ws.charity.l21")
                .min(c.get_money("us.scha.ws.charity.l22"))
                .min(c.get_money("us.scha.ws.charity.l23"))
        },
    )?;
    difference(
        g,
        "us.scha.ws.charity.l25",
        "Percentage-limit excess ordinary_other",
        C_CHARITY,
        "us.scha.ws.charity.l23",
        "us.scha.ws.charity.l24",
    )?;
    money(
        g,
        "us.scha.ws.charity_carryover.ordinary_other.avail_cap",
        "Remaining 30% AGI capacity for ordinary_other carryovers",
        "max(0, min(l21, l22) - l24)",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l21",
            "us.scha.ws.charity.l22",
            "us.scha.ws.charity.l24",
        ],
        |c| {
            let cap = c
                .get_money("us.scha.ws.charity.l21")
                .min(c.get_money("us.scha.ws.charity.l22"));
            (cap - c.get_money("us.scha.ws.charity.l24")).non_negative()
        },
    )?;
    register_category_fifo(g, "ordinary_other")?;

    // Step 4: capital_gain_first (30% AGI limit)
    sum(
        g,
        "us.scha.ws.charity.l27",
        "Cumulative prior charity allowed",
        "cash_first + ordinary_first + ordinary_other allowed & absorbed",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l13",
            "us.scha.ws.charity_carryover.cash_first.absorbed_total",
            "us.scha.ws.charity.l17",
            "us.scha.ws.charity_carryover.ordinary_first.absorbed_total",
            "us.scha.ws.charity.l24",
            "us.scha.ws.charity_carryover.ordinary_other.absorbed_total",
        ],
    )?;
    difference(
        g,
        "us.scha.ws.charity.l28",
        "Remaining 50% capacity for capital_gain_first",
        C_CHARITY,
        "us.scha.ws.charity.l26",
        "us.scha.ws.charity.l27",
    )?;
    money(
        g,
        "us.scha.ws.charity.l30",
        "Tentative allowed capital_gain_first",
        "min(l8, l28, l29)",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l8",
            "us.scha.ws.charity.l28",
            "us.scha.ws.charity.l29",
        ],
        |c| {
            c.get_money("us.scha.ws.charity.l8")
                .min(c.get_money("us.scha.ws.charity.l28"))
                .min(c.get_money("us.scha.ws.charity.l29"))
        },
    )?;
    difference(
        g,
        "us.scha.ws.charity.l31",
        "Percentage-limit excess capital_gain_first",
        C_CHARITY,
        "us.scha.ws.charity.l8",
        "us.scha.ws.charity.l30",
    )?;
    money(
        g,
        "us.scha.ws.charity_carryover.capital_gain_first.avail_cap",
        "Remaining 30% AGI capacity for capital_gain_first carryovers",
        "max(0, min(l28, l29) - l30)",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l28",
            "us.scha.ws.charity.l29",
            "us.scha.ws.charity.l30",
        ],
        |c| {
            let cap = c
                .get_money("us.scha.ws.charity.l28")
                .min(c.get_money("us.scha.ws.charity.l29"));
            (cap - c.get_money("us.scha.ws.charity.l30")).non_negative()
        },
    )?;
    register_category_fifo(g, "capital_gain_first")?;

    // Step 5: capital_gain_other (20% AGI limit)
    sum(
        g,
        "us.scha.ws.charity.l33",
        "Cumulative prior charity allowed before 20% bucket",
        "Sum of prior 4 buckets allowed & absorbed",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l13",
            "us.scha.ws.charity_carryover.cash_first.absorbed_total",
            "us.scha.ws.charity.l17",
            "us.scha.ws.charity_carryover.ordinary_first.absorbed_total",
            "us.scha.ws.charity.l24",
            "us.scha.ws.charity_carryover.ordinary_other.absorbed_total",
            "us.scha.ws.charity.l30",
            "us.scha.ws.charity_carryover.capital_gain_first.absorbed_total",
        ],
    )?;
    difference(
        g,
        "us.scha.ws.charity.l34",
        "Remaining 50% cap for capital_gain_other",
        C_CHARITY,
        "us.scha.ws.charity.l32",
        "us.scha.ws.charity.l33",
    )?;
    money(
        g,
        "us.scha.ws.charity.l36",
        "Remaining 30% cap after ordinary_other",
        "max(0, l35 - (l24 + ordinary_other.absorbed_total))",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l35",
            "us.scha.ws.charity.l24",
            "us.scha.ws.charity_carryover.ordinary_other.absorbed_total",
        ],
        |c| {
            (c.get_money("us.scha.ws.charity.l35")
                - c.get_money("us.scha.ws.charity.l24")
                - c.get_money("us.scha.ws.charity_carryover.ordinary_other.absorbed_total"))
            .non_negative()
        },
    )?;
    money(
        g,
        "us.scha.ws.charity.l37",
        "Remaining 30% cap after capital_gain_first",
        "max(0, l35 - (l30 + capital_gain_first.absorbed_total))",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l35",
            "us.scha.ws.charity.l30",
            "us.scha.ws.charity_carryover.capital_gain_first.absorbed_total",
        ],
        |c| {
            (c.get_money("us.scha.ws.charity.l35")
                - c.get_money("us.scha.ws.charity.l30")
                - c.get_money("us.scha.ws.charity_carryover.capital_gain_first.absorbed_total"))
            .non_negative()
        },
    )?;
    sum(
        g,
        "us.scha.ws.charity.l39",
        "Total capital_gain_other gifts",
        "l4 + l6",
        C_CHARITY,
        &["us.scha.ws.charity.l4", "us.scha.ws.charity.l6"],
    )?;
    money(
        g,
        "us.scha.ws.charity.l40",
        "Tentative allowed capital_gain_other",
        "min(l34, l36, l37, l38, l39)",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l34",
            "us.scha.ws.charity.l36",
            "us.scha.ws.charity.l37",
            "us.scha.ws.charity.l38",
            "us.scha.ws.charity.l39",
        ],
        |c| {
            [
                "us.scha.ws.charity.l34",
                "us.scha.ws.charity.l36",
                "us.scha.ws.charity.l37",
                "us.scha.ws.charity.l38",
                "us.scha.ws.charity.l39",
            ]
            .iter()
            .map(|id| c.get_money(id))
            .min()
            .unwrap_or_default()
        },
    )?;
    difference(
        g,
        "us.scha.ws.charity.l41",
        "Percentage-limit excess capital_gain_other",
        C_CHARITY,
        "us.scha.ws.charity.l39",
        "us.scha.ws.charity.l40",
    )?;
    money(
        g,
        "us.scha.ws.charity_carryover.capital_gain_other.avail_cap",
        "Remaining 20% AGI capacity for capital_gain_other carryovers",
        "max(0, min(l34, l36, l37, l38) - l40)",
        C_CHARITY,
        &[
            "us.scha.ws.charity.l34",
            "us.scha.ws.charity.l36",
            "us.scha.ws.charity.l37",
            "us.scha.ws.charity.l38",
            "us.scha.ws.charity.l40",
        ],
        |c| {
            let cap = [
                "us.scha.ws.charity.l34",
                "us.scha.ws.charity.l36",
                "us.scha.ws.charity.l37",
                "us.scha.ws.charity.l38",
            ]
            .iter()
            .map(|id| c.get_money(id))
            .min()
            .unwrap_or_default();
            (cap - c.get_money("us.scha.ws.charity.l40")).non_negative()
        },
    )?;
    register_category_fifo(g, "capital_gain_other")?;

    // NEW 2026: 0.5% AGI Floor (§ 170(b)(1)(I)) & § 170(d)(1)(C) Carryforward Rule
    money(
        g,
        "us.scha.ws.charity.floor",
        "Schedule A 0.5% AGI charitable floor (§ 170(b)(1)(I))",
        "round(0.005 * max(0, AGI))",
        C_CHARITY,
        &["us.scha.ws.charity.l11"],
        |c| {
            Money::from_cents(compute_scha_charity_floor(
                c.get_money("us.scha.ws.charity.l11").cents(),
                to_exact(Phase2Params::load().charity.agi_floor_rate),
            ))
        },
    )?;

    // Ordered statutory buckets: (D) capital_gain_other -> (C) capital_gain_first -> (B) ordinary_other
    // -> [(E) conservation unsupported] -> (A) ordinary_first -> (G) cash_first.
    let ordered_buckets: [(&str, &str, &str); 5] = [
        (
            "capital_gain_other",
            "us.scha.ws.charity.l40",
            "us.scha.ws.charity.l41",
        ),
        (
            "capital_gain_first",
            "us.scha.ws.charity.l30",
            "us.scha.ws.charity.l31",
        ),
        (
            "ordinary_other",
            "us.scha.ws.charity.l24",
            "us.scha.ws.charity.l25",
        ),
        (
            "ordinary_first",
            "us.scha.ws.charity.l17",
            "us.scha.ws.charity.l18",
        ),
        (
            "cash_first",
            "us.scha.ws.charity.l13",
            "us.scha.ws.charity.l14",
        ),
    ];

    let floor_deps: Vec<&str> = vec![
        "us.scha.ws.charity.floor",
        "us.scha.ws.charity.l40",
        "us.scha.ws.charity.l41",
        "us.scha.ws.charity.l30",
        "us.scha.ws.charity.l31",
        "us.scha.ws.charity.l24",
        "us.scha.ws.charity.l25",
        "us.scha.ws.charity.l17",
        "us.scha.ws.charity.l18",
        "us.scha.ws.charity.l13",
        "us.scha.ws.charity.l14",
    ];

    for (idx, (cat, _, _)) in ordered_buckets.iter().enumerate() {
        money(
            g,
            &format!("us.scha.ws.charity.{cat}.after_floor"),
            &format!("Allowable current-year {cat} after 0.5% AGI floor"),
            "Tentative allowable less absorbed 0.5% floor in (D)->(C)->(B)->(E)->(A)->(G) order",
            C_CHARITY,
            &floor_deps,
            move |c| {
                let mut tentative = [0i64; 5];
                let mut excess = [0i64; 5];
                for (i, (_, allow_id, excess_id)) in ordered_buckets.iter().enumerate() {
                    tentative[i] = c.get_money(allow_id).cents();
                    excess[i] = c.get_money(excess_id).cents();
                }
                let out = apply_scha_charity_floor(
                    c.get_money("us.scha.ws.charity.floor").cents(),
                    tentative,
                    excess,
                );
                Money::from_cents(out.after_floor_cents[idx])
            },
        )?;

        money(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.carryforward_2027.2026"),
            &format!("TY2026 {cat} carryforward to TY2027"),
            "Percentage-limit excess plus § 170(d)(1)(C) floor addback when percentage excess > $0",
            C_CHARITY,
            &floor_deps,
            move |c| {
                let mut tentative = [0i64; 5];
                let mut excess = [0i64; 5];
                for (i, (_, allow_id, excess_id)) in ordered_buckets.iter().enumerate() {
                    tentative[i] = c.get_money(allow_id).cents();
                    excess[i] = c.get_money(excess_id).cents();
                }
                let out = apply_scha_charity_floor(
                    c.get_money("us.scha.ws.charity.floor").cents(),
                    tentative,
                    excess,
                );
                Money::from_cents(out.carryforward_2026_cents[idx])
            },
        )?;

        let cf_ids: Vec<String> = (2022..=2026)
            .map(|y| format!("us.scha.ws.charity_carryover.{cat}.carryforward_2027.{y}"))
            .collect();
        let cf_refs: Vec<&str> = cf_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.carryforward_2027.total"),
            "Total 2027 carryforward for category",
            "Sum of 2022..=2026 carryforwards to 2027",
            C_CHARITY,
            &cf_refs,
        )?;
        copy(
            g,
            &format!("us.scha.ws.charity_carryover.carryforward_2027.{cat}"),
            &format!("us.scha.ws.charity_carryover.{cat}.carryforward_2027.total"),
            C_CHARITY,
        )?;
    }

    // Aggregate 2021..=2025 absorbed/remaining/expired and 2027 carryforwards
    for y in 2021..=2025 {
        let abs_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("us.scha.ws.charity_carryover.{cat}.{y}.absorbed"))
            .collect();
        let abs_refs: Vec<&str> = abs_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{y}.absorbed"),
            "Aggregate FIFO carryover absorbed in TY2026 for source year",
            "Sum across categories",
            C_CHARITY,
            &abs_refs,
        )?;
    }

    let exp_ids: Vec<String> = CATS
        .iter()
        .map(|cat| format!("us.scha.ws.charity_carryover.{cat}.2021.expired"))
        .collect();
    let exp_refs: Vec<&str> = exp_ids.iter().map(String::as_str).collect();
    sum(
        g,
        "us.scha.ws.charity_carryover.2021.expired",
        "Total 2021 carryover permanently expiring after TY2026",
        "Sum of 2021 expired carryovers across categories",
        C_CHARITY,
        &exp_refs,
    )?;

    for y in 2022..=2026 {
        let cf_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("us.scha.ws.charity_carryover.{cat}.carryforward_2027.{y}"))
            .collect();
        let cf_refs: Vec<&str> = cf_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.carryforward_2027.{y}"),
            "Total TY2027 carryforward for source year",
            "Sum across categories",
            C_CHARITY,
            &cf_refs,
        )?;
    }

    sum(
        g,
        "us.scha.ws.charity_carryover.carryforward_2027.total",
        "Grand total TY2027 charitable carryforward ledger balance",
        "Sum of 2022..=2026 carryforwards",
        C_CHARITY,
        &[
            "us.scha.ws.charity_carryover.carryforward_2027.2022",
            "us.scha.ws.charity_carryover.carryforward_2027.2023",
            "us.scha.ws.charity_carryover.carryforward_2027.2024",
            "us.scha.ws.charity_carryover.carryforward_2027.2025",
            "us.scha.ws.charity_carryover.carryforward_2027.2026",
        ],
    )?;

    // Line 13: Allowable current-year charity (after percentage limits AND 0.5% floor)
    money(
        g,
        "us.scha.l13",
        "Schedule A line 13: Allowable current-year charitable deduction",
        "Sum of current-year buckets after percentage limits and 0.5% AGI floor",
        C_CHARITY,
        &[
            "us.scha.ws.charity.cash_first.after_floor",
            "us.scha.ws.charity.ordinary_first.after_floor",
            "us.scha.ws.charity.ordinary_other.after_floor",
            "us.scha.ws.charity.capital_gain_first.after_floor",
            "us.scha.ws.charity.capital_gain_other.after_floor",
            "us.scha.l11",
            "us.scha.l12",
            "us.scha.ws.charity.l1",
            "us.scha.ws.charity.l2",
            "us.scha.ws.charity.l4",
            "us.scha.ws.charity.l5",
        ],
        |c| {
            let _ = (
                c.get_money("us.scha.l11"),
                c.get_money("us.scha.l12"),
                c.get_money("us.scha.ws.charity.l1"),
                c.get_money("us.scha.ws.charity.l2"),
                c.get_money("us.scha.ws.charity.l4"),
                c.get_money("us.scha.ws.charity.l5"),
            );
            c.get_money("us.scha.ws.charity.cash_first.after_floor")
                + c.get_money("us.scha.ws.charity.ordinary_first.after_floor")
                + c.get_money("us.scha.ws.charity.ordinary_other.after_floor")
                + c.get_money("us.scha.ws.charity.capital_gain_first.after_floor")
                + c.get_money("us.scha.ws.charity.capital_gain_other.after_floor")
        },
    )?;

    // Line 14: Carryover from prior year (FIFO 2021..=2025, not subject to second 0.5% floor)
    money(
        g,
        "us.scha.l14",
        "Schedule A line 14: Carryover from prior year",
        "Sum of FIFO absorbed carryovers from 2021..=2025 across all five categories",
        C_CHARITY,
        &[
            "us.scha.ws.charity_carryover.inputs_valid",
            "us.scha.ws.charity_carryover.2021.absorbed",
            "us.scha.ws.charity_carryover.2022.absorbed",
            "us.scha.ws.charity_carryover.2023.absorbed",
            "us.scha.ws.charity_carryover.2024.absorbed",
            "us.scha.ws.charity_carryover.2025.absorbed",
        ],
        |c| {
            (2021..=2025)
                .map(|y| c.get_money(&format!("us.scha.ws.charity_carryover.{y}.absorbed")))
                .sum()
        },
    )?;

    // Line 15: Total charitable deduction
    sum(
        g,
        "us.scha.l15",
        "Schedule A line 15: Total charitable contributions",
        "Line 13 + line 14",
        C_A,
        &["us.scha.l13", "us.scha.l14"],
    )
}
