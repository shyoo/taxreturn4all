//! Schedule A and its SALT, mortgage and ordinary charity worksheets.
//! Eligibility is established from interview evidence, never inferred from a 1098 box alone.
use super::*;
use serde::Deserialize;
use std::sync::OnceLock;

const A: &str = "irs.blank.f1040sa.2025 p.1; irs.i1040sca.2025 pp.1-11";
const S: &str = "irs.i1040sca.2025 p.7, State and Local Tax Deduction Worksheet";
const M: &str = "irs.p936.2025 pp.14-16, Table 1";
const C: &str = "irs.p526.2025 pp.27-29, Worksheet 2 and carryovers";

#[derive(Deserialize)]
struct MortgageParams {
    source: String,
    older_cap: Money,
    newer_cap: Money,
    mfs_divisor: i128,
}
#[derive(Deserialize)]
struct CharityParams {
    source: String,
    #[serde(deserialize_with = "crate::percent")]
    cash_rate: Rate,
    #[serde(deserialize_with = "crate::percent")]
    ordinary_rate: Rate,
    #[serde(deserialize_with = "crate::percent")]
    other_rate: Rate,
    #[serde(deserialize_with = "crate::percent")]
    capital_gain_other_rate: Rate,
    acknowledgment: Money,
    form8283: Money,
    appraisal: Money,
    carryover_years: i64,
}
#[derive(Deserialize)]
struct ItemizedParams {
    mortgage: MortgageParams,
    charity: CharityParams,
}
fn params() -> &'static ItemizedParams {
    static P: OnceLock<ItemizedParams> = OnceLock::new();
    P.get_or_init(|| {
        let p: ItemizedParams = toml::from_str(include_str!("../../itemized-params.toml"))
            .expect("validated Schedule A parameters");
        assert!(!p.mortgage.source.is_empty() && !p.charity.source.is_empty());
        p
    })
}
fn copy(g: &mut Graph, id: &str, dep: &str, cite: &str) -> Result<(), GraphError> {
    sum(g, id, id, cite, &[dep])
}
fn qualified(c: &EvalContext, base: &str, amount: Money, cite: &str) {
    if amount != Money::ZERO && !c.get_bool(&format!("{base}.is_eligible")) {
        c.emit_unsupported(
            "Confirm eligibility, allocation, payment and substantiation before claiming this deduction",
            vec![base.into()], Some(cite.into()),
        );
    }
}

pub(super) fn register(g: &mut Graph) -> Result<(), GraphError> {
    let nonnegative_inputs = [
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
        "us.1098.*.box6",
        "us.1099-b.*.box16",
        "us.w2.*.box17",
        "us.w2.*.box19",
    ];
    node(
        g,
        "us.scha.inputs_valid",
        "Nonnegative Schedule A inputs",
        "payments, benefits and balances cannot be negative",
        A,
        &nonnegative_inputs,
        move |c| {
            let mut valid = true;
            for pattern in nonnegative_inputs {
                for (id, value) in c.query(pattern) {
                    if value.as_money().is_none_or(Money::is_negative) {
                        valid = false;
                        c.emit_error(
                            "Schedule A payments, benefits and balances must be nonnegative money",
                            vec![id.into()],
                            Some(A.into()),
                        );
                    }
                }
            }
            Value::Bool(valid)
        },
    )?;
    money(
        g,
        "us.scha.l1",
        "Eligible unreimbursed medical expenses",
        "sum paid eligible medical expenses",
        A,
        &["us.scha.medical.*.paid", "us.scha.medical.*.is_eligible"],
        |c| {
            c.query("us.scha.medical.*.paid")
                .iter()
                .map(|(id, v)| {
                    let base = id.trim_end_matches(".paid");
                    let amount = v.as_money().unwrap_or_default();
                    qualified(c, base, amount, A);
                    amount
                })
                .sum()
        },
    )?;
    copy(g, "us.scha.l2", "us.f1040.l11b", A)?;
    money(
        g,
        "us.scha.l3",
        "Medical AGI floor",
        "AGI × medical.agi_floor_rate",
        A,
        &["us.scha.l2"],
        |c| {
            c.get_money("us.scha.l2")
                .mul_rate(Params::load().medical.agi_floor_rate)
        },
    )?;
    difference(
        g,
        "us.scha.l4",
        "Medical deduction",
        A,
        "us.scha.l1",
        "us.scha.l3",
    )?;
    money(
        g,
        "us.scha.l5a",
        "Income or elected sales taxes",
        "eligible income taxes including withholding, or sales taxes",
        A,
        &[
            "us.scha.sales_tax_election",
            "us.scha.taxes.income",
            "us.scha.taxes.sales",
            "us.w2.*.box14a.*",
            "us.w2.*.box14b.*",
            "us.w2.*.box14c.*",
            "us.w2.*.box14d.*",
            "us.w2.*.box14.*.label",
            "us.w2.*.box14.*.code",
            "us.w2.*.box14.*.amount",
            "us.w2.*.box15",
            "us.w2.*.box17",
            "us.w2.*.box19",
            "us.1099-b.*.box16",
        ],
        |c| {
            if c.get_bool("us.scha.sales_tax_election") {
                c.get_money("us.scha.taxes.sales")
            } else {
                c.get_money("us.scha.taxes.income")
                    + c.sum_money("us.w2.*.box17")
                    + c.sum_money("us.w2.*.box19")
                    + c.sum_money("us.1099-b.*.box16")
                    + super::documents::sum_w2_box14_mandatory_salt(c)
            }
        },
    )?;
    copy(
        g,
        "us.scha.l5b_personal_base",
        "us.scha.taxes.real_estate",
        A,
    )?;
    money(
        g,
        "us.scha.l5b",
        "State and local real estate taxes",
        "Direct real estate taxes plus Form 8829 Schedule A line 5b adjustment",
        A,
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
    copy(g, "us.scha.l5c", "us.scha.taxes.personal_property", A)?;
    sum(
        g,
        "us.scha.l5d",
        "Total state and local taxes",
        A,
        &["us.scha.l5a", "us.scha.l5b", "us.scha.l5c"],
    )?;
    salt(g)?;
    copy(g, "us.scha.l5e", "us.scha.ws.salt.l10", S)?;
    money(
        g,
        "us.scha.l6",
        "Other deductible taxes",
        "foreign income taxes elected as deduction; no duplicate credit",
        A,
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
                    Some(A.into()),
                );
            }
            amount
        },
    )?;
    sum(
        g,
        "us.scha.l7",
        "Deductible taxes",
        A,
        &["us.scha.l5e", "us.scha.l6"],
    )?;
    mortgage(g)?;
    money(
        g,
        "us.scha.l9",
        "Investment interest exception",
        "deduct interest only when all no-Form-4952 exception tests hold",
        "irs.i1040sca.2025 p.9 Line 9",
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
                unsupported(
                    c,
                    "us.scha.investment_interest.paid",
                    "irs.i1040sca.2025 p.9 Line 9",
                );
            }
            amount
        },
    )?;
    sum(
        g,
        "us.scha.l10",
        "Interest deduction",
        A,
        &["us.scha.l8e", "us.scha.l9"],
    )?;
    charity(g)?;
    for (line, dep) in [(15, "casualty_loss"), (16, "other_deductions")] {
        boundary(
            g,
            &format!("us.scha.l{line}"),
            "Unimplemented itemized deduction",
            A,
            &[&format!("us.scha.{dep}")],
        )?;
    }
    sum(
        g,
        "us.scha.l17",
        "Total itemized deductions",
        A,
        &[
            "us.scha.l4",
            "us.scha.l7",
            "us.scha.l10",
            "us.scha.l14",
            "us.scha.l15",
            "us.scha.l16",
        ],
    )?;
    node(
        g,
        "us.scha.l18",
        "Elect itemizing despite lower deduction",
        "explicit itemization election",
        A,
        &["us.scha.itemize_election"],
        |c| Value::Bool(c.get_bool("us.scha.itemize_election")),
    )?;
    node(
        g,
        "us.scha.supported",
        "Itemized deduction scope checks",
        "unsupported flags require additional forms",
        A,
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
                    unsupported(c, id, A);
                }
            }
            Value::Bool(true)
        },
    )
}

fn salt(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "us.scha.ws.salt.l1",
        "SALT starting cap",
        "Params.salt.cap",
        S,
        &[],
        |_| Params::load().salt.cap,
    )?;
    copy(g, "us.scha.ws.salt.l2", "us.f1040.l11b", S)?;
    for field in ["3a", "3b", "3c", "3d"] {
        let dep = format!("us.scha.salt_exclusions.{field}");
        boundary(
            g,
            &format!("us.scha.ws.salt.l{field}"),
            "Foreign income exclusion",
            S,
            &[&dep],
        )?;
    }
    sum(
        g,
        "us.scha.ws.salt.l3e",
        "Foreign income addbacks",
        S,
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
        "SALT modified AGI",
        S,
        &["us.scha.ws.salt.l2", "us.scha.ws.salt.l3e"],
    )?;
    money(
        g,
        "us.scha.ws.salt.l5",
        "SALT phase-down threshold",
        "Params.salt.phase_down_threshold[status]",
        S,
        &["us.filing_status"],
        |c| *Params::load().salt.phase_down_threshold.get(status(c)),
    )?;
    difference(
        g,
        "us.scha.ws.salt.l6",
        "MAGI excess",
        S,
        "us.scha.ws.salt.l4",
        "us.scha.ws.salt.l5",
    )?;
    money(
        g,
        "us.scha.ws.salt.l7",
        "SALT reduction",
        "excess × Params.salt.phase_down_rate",
        S,
        &["us.scha.ws.salt.l6"],
        |c| {
            c.get_money("us.scha.ws.salt.l6")
                .mul_rate(Params::load().salt.phase_down_rate)
        },
    )?;
    money(
        g,
        "us.scha.ws.salt.l8",
        "Reduced SALT cap",
        "starting cap minus reduction",
        S,
        &["us.scha.ws.salt.l1", "us.scha.ws.salt.l7"],
        |c| c.get_money("us.scha.ws.salt.l1") - c.get_money("us.scha.ws.salt.l7"),
    )?;
    money(
        g,
        "us.scha.ws.salt.l9",
        "SALT minimum cap",
        "max(reduced cap, Params.salt.floor)",
        S,
        &["us.scha.ws.salt.l8"],
        |c| {
            c.get_money("us.scha.ws.salt.l8")
                .max(Params::load().salt.floor)
        },
    )?;
    money(
        g,
        "us.scha.ws.salt.l10",
        "Allowed SALT",
        "min(paid SALT, cap divided by MFS divisor)",
        S,
        &["us.scha.ws.salt.l9", "us.scha.l5d", "us.filing_status"],
        |c| {
            let divisor = if status(c) == FilingStatus::Mfs {
                i128::from(Params::load().salt.mfs_divisor)
            } else {
                1
            };
            c.get_money("us.scha.l5d").min(
                c.get_money("us.scha.ws.salt.l9")
                    .mul_rate(Rate::new(1, divisor)),
            )
        },
    )
}

fn mortgage(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "us.scha.l8",
        "Mortgage nonacquisition-proceeds checkbox",
        "taxpayer confirms outstanding mortgage proceeds were not all acquisition/improvement proceeds",
        "irs.i1040sca.2025 p.8 Line 8",
        &["us.scha.mortgage.has_nonacquisition_proceeds"],
        |c| Value::Bool(c.get_bool("us.scha.mortgage.has_nonacquisition_proceeds")),
    )?;
    // Optional single-loan average worksheets feed the selected debt vintage. Multiple loans
    // may instead supply substantiated aggregate category averages from lender statements.
    for (n, field) in [(1, "first_balance"), (2, "last_balance")] {
        copy(
            g,
            &format!("us.scha.ws.balance.l{n}"),
            &format!("us.scha.mortgage.{field}"),
            "irs.p936.2025 p.15 average of first and last balance",
        )?;
    }
    sum(
        g,
        "us.scha.ws.balance.l3",
        "First plus last balance",
        M,
        &["us.scha.ws.balance.l1", "us.scha.ws.balance.l2"],
    )?;
    money(
        g,
        "us.scha.ws.balance.l4",
        "Average first and last balance",
        "(first + last) / 2",
        "irs.p936.2025 p.15",
        &["us.scha.ws.balance.l3"],
        |c| {
            c.get_money("us.scha.ws.balance.l3")
                .mul_rate(Rate::new(1, 2))
        },
    )?;
    copy(
        g,
        "us.scha.ws.interestbalance.l1",
        "us.scha.mortgage.current_year_interest",
        "irs.p936.2025 p.15",
    )?;
    node(
        g,
        "us.scha.ws.interestbalance.l2",
        "Lowest annual mortgage rate",
        "documented lowest annual rate",
        "irs.p936.2025 p.15",
        &["us.scha.mortgage.annual_rate_percent"],
        |c| {
            Value::Rate(Rate::new(
                i128::from(c.get_money("us.scha.mortgage.annual_rate_percent").cents()),
                10_000,
            ))
        },
    )?;
    money(
        g,
        "us.scha.ws.interestbalance.l3",
        "Average by interest/rate",
        "current-year interest / lowest annual rate",
        "irs.p936.2025 p.15",
        &[
            "us.scha.ws.interestbalance.l1",
            "us.scha.ws.interestbalance.l2",
        ],
        |c| {
            let interest = c.get_money("us.scha.ws.interestbalance.l1");
            if let Some(rate) = c.get_rate("us.scha.ws.interestbalance.l2") {
                if rate.numerator() > 0 {
                    return interest.mul_rate(Rate::new(rate.denominator(), rate.numerator()));
                }
            }
            if interest != Money::ZERO {
                unsupported(c, "us.scha.mortgage.annual_rate", "irs.p936.2025 p.15");
            }
            Money::ZERO
        },
    )?;
    money(
        g,
        "us.scha.mortgage.calculated_average",
        "Selected substantiated single-loan average",
        "selected eligible first/last or interest/rate method",
        "irs.p936.2025 p.15",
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
                    unsupported(c, "us.scha.mortgage.average_method", "irs.p936.2025 p.15");
                }
                match method {
                    "first_last" => c.get_money("us.scha.ws.balance.l4"),
                    "interest_rate" => c.get_money("us.scha.ws.interestbalance.l3"),
                    _ => {
                        unsupported(
                            c,
                            "us.scha.mortgage.average_method",
                            "irs.p936.2025 pp.15-16",
                        );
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
            "qualified immediate share plus ratable remainder or remaining points on early termination",
            "irs.p936.2025 pp.8-9,16 Points",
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
                        qualified(c, base, paid, "irs.p936.2025 pp.8-9 Points");
                        if c.get_bool(&format!("{base}.has_ended")) && c.get_bool(&format!("{base}.is_same_lender_refinance")) {
                            unsupported(c,base,"irs.p936.2025 p.9, same-lender refinancing requires spreading remaining points over the new loan");
                        }
                        if c.get_bool(&format!("{base}.has_ended"))
                            && !c.get_bool(&format!("{base}.is_same_lender_refinance"))
                        {
                            return (paid - c.get_money(&format!("{base}.previously_deducted")))
                                .non_negative();
                        }
                        let immediate = c
                            .get_money(&format!("{base}.eligible_immediate_share"))
                            .min(paid)
                            .non_negative();
                        let term = c.get_integer(&format!("{base}.term_months"));
                        let payments = c.get_integer(&format!("{base}.payments_this_year"));
                        if paid > immediate && (term <= 0 || payments < 0 || payments > term) {
                            unsupported(c, id, "irs.p936.2025 pp.8-9 Points");
                            return immediate;
                        }
                        immediate
                            + if term > 0 {
                                (paid - immediate)
                                    .mul_rate(Rate::new(i128::from(payments), i128::from(term)))
                            } else {
                                Money::ZERO
                            }
                    })
                    .sum()
            },
        )?;
    }
    node(
        g,
        "us.scha.mortgage.points_supported",
        "Reported points require allocation evidence",
        "1098 points do not establish immediate deductibility",
        "irs.p936.2025 pp.8-9",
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
                unsupported(c, "us.1098.*.box6", "irs.p936.2025 pp.8-9 Points");
            }
            Value::Bool(true)
        },
    )?;
    for (n, field) in [
        (1, "grandfathered_average"),
        (2, "older_acquisition_average"),
        (7, "newer_acquisition_average"),
    ] {
        let dep = format!("us.scha.mortgage.{field}");
        money(
            g,
            &format!("us.scha.ws.mortgage.l{n}"),
            "Qualifying category average balance",
            "aggregate lender-supported balance plus optional single-loan average",
            M,
            &[
                &dep.clone(),
                "us.scha.mortgage.calculated_average",
                "us.scha.mortgage.average_vintage",
            ],
            move |c| {
                let selected = match n {
                    1 => "grandfathered",
                    2 => "older",
                    _ => "newer",
                };
                c.get_money(&dep)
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
        M,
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
            "vintage cap divided by MFS divisor",
            M,
            &["us.filing_status"],
            move |c| {
                let p = &params().mortgage;
                (if older { p.older_cap } else { p.newer_cap }).mul_rate(Rate::new(
                    1,
                    if status(c) == FilingStatus::Mfs {
                        p.mfs_divisor
                    } else {
                        1
                    },
                ))
            },
        )?;
    }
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
        let mut deps = vec![aa.as_str(), bb.as_str()];
        if n == 11 {
            deps.extend([
                "us.scha.ws.mortgage.l6",
                "us.scha.ws.mortgage.l7",
                "us.scha.ws.mortgage.l8",
            ]);
        }
        money(
            g,
            &format!("us.scha.ws.mortgage.l{n}"),
            "Mortgage limit worksheet",
            "Table 1 min/max and line 6 shortcut",
            M,
            &deps,
            {
                let (aa, bb) = (aa.clone(), bb.clone());
                move |c| {
                    if n == 11
                        && (c.get_money("us.scha.ws.mortgage.l7") == Money::ZERO
                            || c.get_money("us.scha.ws.mortgage.l6")
                                >= c.get_money("us.scha.ws.mortgage.l8"))
                    {
                        return c.get_money("us.scha.ws.mortgage.l6");
                    }
                    if is_min {
                        c.get_money(&aa).min(c.get_money(&bb))
                    } else {
                        c.get_money(&aa).max(c.get_money(&bb))
                    }
                }
            },
        )?;
    }
    sum(
        g,
        "us.scha.ws.mortgage.l5",
        "Older balances",
        M,
        &["us.scha.ws.mortgage.l1", "us.scha.ws.mortgage.l2"],
    )?;
    sum(
        g,
        "us.scha.ws.mortgage.l10",
        "Combined acquisition balances",
        M,
        &["us.scha.ws.mortgage.l6", "us.scha.ws.mortgage.l7"],
    )?;
    sum(
        g,
        "us.scha.ws.mortgage.l13",
        "Qualified interest before debt limit",
        M,
        &["us.1098.*.box1", "us.scha.mortgage.interest_not_reported"],
    )?;
    node(
        g,
        "us.scha.ws.mortgage.l14",
        "Deductible mortgage ratio",
        "min(1, qualified limit / average balances), round three places",
        M,
        &[
            "us.scha.ws.mortgage.l11",
            "us.scha.ws.mortgage.l12",
            "us.scha.ws.mortgage.l13",
            "us.scha.mortgage.is_eligible",
            "us.scha.mortgage.points_reported.current",
            "us.scha.mortgage.points_unreported.current",
        ],
        |c| {
            let avg = c.get_money("us.scha.ws.mortgage.l12");
            let interest = c.get_money("us.scha.ws.mortgage.l13");
            let total = interest
                + c.get_money("us.scha.mortgage.points_reported.current")
                + c.get_money("us.scha.mortgage.points_unreported.current");
            qualified(c, "us.scha.mortgage", total, M);
            if total != Money::ZERO && avg <= Money::ZERO {
                unsupported(c, "us.scha.mortgage.total_average", M);
            }
            Value::Rate(if avg > Money::ZERO {
                c.get_money("us.scha.ws.mortgage.l11")
                    .min(avg)
                    .ratio(avg)
                    .unwrap()
                    .round_places(3)
            } else {
                Rate::new(0, 1)
            })
        },
    )?;
    money(
        g,
        "us.scha.ws.mortgage.l15",
        "Deductible mortgage interest",
        "interest × Table 1 ratio",
        M,
        &["us.scha.ws.mortgage.l13", "us.scha.ws.mortgage.l14"],
        |c| {
            c.get_money("us.scha.ws.mortgage.l13").mul_rate(
                c.get_rate("us.scha.ws.mortgage.l14")
                    .unwrap_or(Rate::new(0, 1)),
            )
        },
    )?;
    difference(
        g,
        "us.scha.ws.mortgage.l16",
        "Nondeductible home mortgage interest",
        M,
        "us.scha.ws.mortgage.l13",
        "us.scha.ws.mortgage.l15",
    )?;
    for (line, interest, points) in [
        (
            "8a",
            "us.1098.*.box1",
            "us.scha.mortgage.points_reported.current",
        ),
        (
            "8b",
            "us.scha.mortgage.interest_not_reported",
            "us.scha.mortgage.no_points",
        ),
        (
            "8c",
            "us.scha.mortgage.no_interest",
            "us.scha.mortgage.points_unreported.current",
        ),
    ] {
        if line == "8a" {
            money(
                g,
                "us.scha.l8a_personal_base",
                "Deductible mortgage interest and qualified points (before Form 8829)",
                "qualifying interest and currently deductible points × Table 1 ratio",
                M,
                &[interest, points, "us.scha.ws.mortgage.l14"],
                move |c| {
                    let get = |id: &str| {
                        if id.contains('*') {
                            c.sum_money(id)
                        } else {
                            c.get_money(id)
                        }
                    };
                    let point_amount = get(points);
                    (get(interest) + point_amount).mul_rate(
                        c.get_rate("us.scha.ws.mortgage.l14")
                            .unwrap_or(Rate::new(0, 1)),
                    )
                },
            )?;
            money(
                g,
                "us.scha.l8a",
                "Deductible mortgage interest and qualified points",
                "Personal mortgage interest/points plus Form 8829 Schedule A line 8a adjustment",
                M,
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
                "Deductible mortgage interest and qualified points",
                "qualifying interest and currently deductible points × Table 1 ratio",
                M,
                &[interest, points, "us.scha.ws.mortgage.l14"],
                move |c| {
                    let get = |id: &str| {
                        if id.contains('*') {
                            c.sum_money(id)
                        } else {
                            c.get_money(id)
                        }
                    };
                    let point_amount = get(points);
                    (get(interest) + point_amount).mul_rate(
                        c.get_rate("us.scha.ws.mortgage.l14")
                            .unwrap_or(Rate::new(0, 1)),
                    )
                },
            )?;
        }
    }
    sum(
        g,
        "us.scha.l8e",
        "Mortgage deduction",
        A,
        &["us.scha.l8a", "us.scha.l8b", "us.scha.l8c"],
    )
}

fn charity(g: &mut Graph) -> Result<(), GraphError> {
    const CATS: [&str; 5] = [
        "cash_first",
        "ordinary_first",
        "ordinary_other",
        "capital_gain_first",
        "capital_gain_other",
    ];
    // Inputs are gift-level values; the engine subtracts benefits and verifies records, then
    // allocates the categories under the published worksheet instead of independent caps.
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
        money(
            g,
            &format!("us.scha.ws.charity.l{n}"),
            "Substantiated gifts net of benefits",
            "sum eligible gifts less benefits; property value supplied after basis/FMV qualification",
            C,
            &[
                &pattern.clone(),
                &eligible,
                &acknowledgment,
                &benefits,
                &noncash,
                "us.f8283.a.category_total.capital_gain_other",
                "us.f8283.a.category_total.capital_gain_first",
                "us.f8283.a.category_total.ordinary_first",
                "us.f8283.b.category_total.capital_gain_other",
                "us.f8283.b.category_total.capital_gain_first",
                "us.f8283.b.category_total.ordinary_first",
            ],
            move |c| {
                let scha_sum: Money = c
                    .query(&pattern)
                    .iter()
                    .map(|(id, v)| {
                        let base = id.trim_end_matches(".amount");
                        let gross = v.as_money().unwrap_or_default();
                        qualified(c, base, gross, C);
                        if category == "ordinary_other" && c.get_bool(&format!("{base}.is_noncash"))
                        {
                            unsupported(
                                c,
                                base,
                                "irs.p526.2025 pp.27-28, noncash allocation to other organizations",
                            );
                        }
                        if gross >= params().charity.acknowledgment
                            && !c.get_bool(&format!("{base}.has_acknowledgment"))
                        {
                            unsupported(
                                c,
                                base,
                                "irs.p526.2025 pp.30-31, contributions of $250 or more",
                            );
                        }
                        (gross - c.get_money(&format!("{base}.benefits"))).non_negative()
                    })
                    .sum();
                if matches!(
                    category,
                    "capital_gain_other" | "capital_gain_first" | "ordinary_first"
                ) {
                    let f8283_sum = c.get_money(&format!("us.f8283.a.category_total.{category}"))
                        + c.get_money(&format!("us.f8283.b.category_total.{category}"));
                    if scha_sum == Money::ZERO {
                        f8283_sum
                    } else if f8283_sum == Money::ZERO || f8283_sum == scha_sum {
                        scha_sum
                    } else {
                        scha_sum + f8283_sum
                    }
                } else {
                    scha_sum
                }
            },
        )?;
    }
    for n in [1, 2, 4, 5] {
        boundary(
            g,
            &format!("us.scha.ws.charity.l{n}"),
            "Conservation or for-use gifts",
            C,
            &[&format!("us.scha.charity.unsupported_category{n}")],
        )?;
    }
    copy(g, "us.scha.ws.charity.l11", "us.f1040.l11b", C)?;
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
            "Charity AGI ceiling",
            "nonnegative AGI × category percentage",
            C,
            &["us.scha.ws.charity.l11"],
            move |c| {
                let p = &params().charity;
                let rate = match pct {
                    60 => p.cash_rate,
                    50 => p.ordinary_rate,
                    30 => p.other_rate,
                    _ => p.capital_gain_other_rate,
                };
                c.get_money("us.scha.ws.charity.l11")
                    .non_negative()
                    .mul_rate(rate)
            },
        )?;
    }

    // Opening carryover balances per (category, year) for 2020..=2024 and carryover input validation.
    const MAX_CARRYOVER_ROWS: usize = 10;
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
        for y in 2020..=2024 {
            carryover_input_deps.push(format!("us.scha.charity_carryover.{cat}.{y}"));
            carryover_input_deps.push(format!("us.scha.charity.carryover.{cat}.{y}"));
        }
    }
    let carryover_dep_refs: Vec<&str> = carryover_input_deps.iter().map(String::as_str).collect();

    node(
        g,
        "us.scha.ws.charity_carryover.inputs_valid",
        "Schedule A Line 13 carryover input validation",
        "validate carryover years 2020..=2024, categories, and complex/basis-election boundaries",
        C,
        &carryover_dep_refs,
        |c| {
            let mut valid = true;
            if c.get_bool("us.scha.charity.has_complex_carryover") {
                valid = false;
                unsupported(
                    c,
                    "us.scha.charity.has_complex_carryover",
                    "irs.p526.2025 p.29, complex marital/NOL/standard-deduction carryover rules",
                );
            }
            let mut has_cg_carry = c
                .get_money("us.scha.charity_carryover.capital_gain_first")
                .non_negative()
                + c.get_money("us.scha.charity.carryover.capital_gain_first")
                    .non_negative();
            for y in 2020..=2024 {
                has_cg_carry += c
                    .get_money(&format!("us.scha.charity_carryover.capital_gain_first.{y}"))
                    .non_negative()
                    + c.get_money(&format!("us.scha.charity.carryover.capital_gain_first.{y}"))
                        .non_negative();
            }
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
                if !CATS.contains(&cat)
                    || !(2025 - params().charity.carryover_years..2025).contains(&year)
                {
                    valid = false;
                    unsupported(c, &id, C);
                    continue;
                }
                if cat == "capital_gain_first" {
                    has_cg_carry += amount.non_negative();
                }
            }
            if c.get_bool("us.scha.charity.elects_50pct_basis") && has_cg_carry > Money::ZERO {
                valid = false;
                unsupported(
                    c,
                    "us.scha.charity.elects_50pct_basis",
                    "irs.p526.2025 pp.25, 29, 50% basis election with existing 30% capital gain carryover requires refiguring prior carryovers",
                );
            }
            Value::Bool(valid)
        },
    )?;

    let mut indexed_carryover_deps = Vec::new();
    for i in 0..MAX_CARRYOVER_ROWS {
        indexed_carryover_deps.push(format!("us.scha.charity.carryover.{i}.amount"));
        indexed_carryover_deps.push(format!("us.scha.charity.carryover.{i}.year"));
        indexed_carryover_deps.push(format!("us.scha.charity.carryover.{i}.category"));
    }

    for cat in CATS {
        for y in 2020..=2024 {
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
                "Opening TY2025 charitable carryover balance",
                "sum of carryover entries matching (category, year)",
                C,
                &open_dep_refs,
                move |c| {
                    let mut total = c.get_money(&direct_a).non_negative()
                        + c.get_money(&direct_b).non_negative();
                    if y == 2024 {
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
        let open_ids: Vec<String> = (2020..=2024)
            .map(|y| format!("us.scha.ws.charity_carryover.{cat}.{y}.opening"))
            .collect();
        let open_refs: Vec<&str> = open_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.opening_total"),
            "Category total opening carryover",
            C,
            &open_refs,
        )?;
    }

    for y in 2020..=2024 {
        let open_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("us.scha.ws.charity_carryover.{cat}.{y}.opening"))
            .collect();
        let open_refs: Vec<&str> = open_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{y}.opening"),
            "Aggregate opening TY2025 carryover for origin year",
            C,
            &open_refs,
        )?;
    }

    // Helper closure to register FIFO absorption (2020..=2024), remaining, 2020.expired, and 2026 carryforwards for a category.
    let register_category_fifo = |g: &mut Graph,
                                  cat: &'static str,
                                  current_unabsorbed_node: &str|
     -> Result<(), GraphError> {
        for y in 2020..=2024 {
            let open_id = format!("us.scha.ws.charity_carryover.{cat}.{y}.opening");
            let cap_id = format!("us.scha.ws.charity_carryover.{cat}.avail_cap");
            let prior_abs: Vec<String> = (2020..y)
                .map(|p| format!("us.scha.ws.charity_carryover.{cat}.{p}.absorbed"))
                .collect();
            let mut deps: Vec<String> = vec![open_id.clone(), cap_id.clone()];
            deps.extend(prior_abs.clone());
            let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
            money(
                g,
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.absorbed"),
                "FIFO absorbed carryover in TY2025",
                "min(opening, max(0, avail_cap - prior_years_absorbed))",
                C,
                &dep_refs,
                move |c| {
                    let used: Money = prior_abs.iter().map(|id| c.get_money(id)).sum();
                    let rem_cap = (c.get_money(&cap_id) - used).non_negative();
                    c.get_money(&open_id).min(rem_cap)
                },
            )?;
            difference(
                g,
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.remaining"),
                "Remaining unabsorbed carryover after TY2025",
                C,
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.opening"),
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.absorbed"),
            )?;
        }
        let abs_ids: Vec<String> = (2020..=2024)
            .map(|y| format!("us.scha.ws.charity_carryover.{cat}.{y}.absorbed"))
            .collect();
        let abs_refs: Vec<&str> = abs_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.absorbed_total"),
            "Total absorbed carryover for category",
            C,
            &abs_refs,
        )?;
        copy(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.2020.expired"),
            &format!("us.scha.ws.charity_carryover.{cat}.2020.remaining"),
            C,
        )?;
        for y in 2021..=2024 {
            copy(
                g,
                &format!("us.scha.ws.charity_carryover.{cat}.carryforward_2026.{y}"),
                &format!("us.scha.ws.charity_carryover.{cat}.{y}.remaining"),
                C,
            )?;
        }
        copy(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.carryforward_2026.2025"),
            current_unabsorbed_node,
            C,
        )?;
        let cf_ids: Vec<String> = (2021..=2025)
            .map(|y| format!("us.scha.ws.charity_carryover.{cat}.carryforward_2026.{y}"))
            .collect();
        let cf_refs: Vec<&str> = cf_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{cat}.carryforward_2026.total"),
            "Total 2026 carryforward for category",
            C,
            &cf_refs,
        )?;
        copy(
            g,
            &format!("us.scha.ws.charity_carryover.carryforward_2026.{cat}"),
            &format!("us.scha.ws.charity_carryover.{cat}.carryforward_2026.total"),
            C,
        )
    };

    // Step 1: cash_first (60% AGI limit)
    minimum(
        g,
        "us.scha.ws.charity.l13",
        "Allowed charity",
        C,
        "us.scha.ws.charity.l10",
        "us.scha.ws.charity.l12",
    )?;
    difference(
        g,
        "us.scha.ws.charity.l14",
        "Charity remaining amount",
        C,
        "us.scha.ws.charity.l10",
        "us.scha.ws.charity.l13",
    )?;
    difference(
        g,
        "us.scha.ws.charity_carryover.cash_first.avail_cap",
        "Remaining 60% AGI capacity for cash_first carryovers",
        C,
        "us.scha.ws.charity.l12",
        "us.scha.ws.charity.l13",
    )?;
    register_category_fifo(g, "cash_first", "us.scha.ws.charity.l14")?;

    // Step 2: ordinary_first (50% AGI limit)
    money(
        g,
        "us.scha.ws.charity.l16",
        "Charity remaining amount",
        "max(0, l15 - (l13 + cash_first.absorbed_total))",
        C,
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
        "Allowed charity",
        C,
        "us.scha.ws.charity.l9",
        "us.scha.ws.charity.l16",
    )?;
    difference(
        g,
        "us.scha.ws.charity.l18",
        "Charity remaining amount",
        C,
        "us.scha.ws.charity.l9",
        "us.scha.ws.charity.l17",
    )?;
    difference(
        g,
        "us.scha.ws.charity_carryover.ordinary_first.avail_cap",
        "Remaining 50% AGI capacity for ordinary_first carryovers",
        C,
        "us.scha.ws.charity.l16",
        "us.scha.ws.charity.l17",
    )?;
    register_category_fifo(g, "ordinary_first", "us.scha.ws.charity.l18")?;

    // Step 3: ordinary_other (30% AGI limit, non-50% orgs; 50%-limit org carryovers reduce 50% cap first)
    sum(
        g,
        "us.scha.ws.charity.l20",
        "Charity category total",
        C,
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
        "Charity remaining amount",
        C,
        "us.scha.ws.charity.l19",
        "us.scha.ws.charity.l20",
    )?;
    sum(
        g,
        "us.scha.ws.charity.l23",
        "Charity category total",
        C,
        &["us.scha.ws.charity.l5", "us.scha.ws.charity.l7"],
    )?;
    money(
        g,
        "us.scha.ws.charity.l24",
        "Allowed charity category",
        "minimum of printed worksheet ceilings",
        C,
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
        "Charity remaining amount",
        C,
        "us.scha.ws.charity.l23",
        "us.scha.ws.charity.l24",
    )?;
    money(
        g,
        "us.scha.ws.charity_carryover.ordinary_other.avail_cap",
        "Remaining 30% AGI capacity for ordinary_other carryovers",
        "max(0, min(l21, l22) - l24)",
        C,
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
    register_category_fifo(g, "ordinary_other", "us.scha.ws.charity.l25")?;

    // Step 4: capital_gain_first (30% AGI limit, 50% org capital gain property)
    sum(
        g,
        "us.scha.ws.charity.l27",
        "Charity category total",
        C,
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
        "Charity remaining amount",
        C,
        "us.scha.ws.charity.l26",
        "us.scha.ws.charity.l27",
    )?;
    money(
        g,
        "us.scha.ws.charity.l30",
        "Allowed charity category",
        "minimum of printed worksheet ceilings",
        C,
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
        "Charity remaining amount",
        C,
        "us.scha.ws.charity.l8",
        "us.scha.ws.charity.l30",
    )?;
    money(
        g,
        "us.scha.ws.charity_carryover.capital_gain_first.avail_cap",
        "Remaining 30% AGI capacity for capital_gain_first carryovers",
        "max(0, min(l28, l29) - l30)",
        C,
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
    register_category_fifo(g, "capital_gain_first", "us.scha.ws.charity.l31")?;

    // Step 5: capital_gain_other (20% AGI limit, non-50% org capital gain property)
    sum(
        g,
        "us.scha.ws.charity.l33",
        "Charity category total",
        C,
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
        "Charity remaining amount",
        C,
        "us.scha.ws.charity.l32",
        "us.scha.ws.charity.l33",
    )?;
    money(
        g,
        "us.scha.ws.charity.l36",
        "Charity remaining amount",
        "max(0, l35 - (l24 + ordinary_other.absorbed_total))",
        C,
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
        "Charity remaining amount",
        "max(0, l35 - (l30 + capital_gain_first.absorbed_total))",
        C,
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
        "Charity category total",
        C,
        &["us.scha.ws.charity.l4", "us.scha.ws.charity.l6"],
    )?;
    money(
        g,
        "us.scha.ws.charity.l40",
        "Allowed charity category",
        "minimum of printed worksheet ceilings",
        C,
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
        "Charity remaining amount",
        C,
        "us.scha.ws.charity.l39",
        "us.scha.ws.charity.l40",
    )?;
    money(
        g,
        "us.scha.ws.charity_carryover.capital_gain_other.avail_cap",
        "Remaining 20% AGI capacity for capital_gain_other carryovers",
        "max(0, min(l34, l36, l37, l38) - l40)",
        C,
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
    register_category_fifo(g, "capital_gain_other", "us.scha.ws.charity.l41")?;

    // Aggregate per-year absorbed, remaining, 2020.expired, and 2026 carryforwards across all 5 categories.
    for y in 2020..=2024 {
        let abs_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("us.scha.ws.charity_carryover.{cat}.{y}.absorbed"))
            .collect();
        let abs_refs: Vec<&str> = abs_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{y}.absorbed"),
            "Aggregate FIFO carryover absorbed in TY2025 for source year",
            C,
            &abs_refs,
        )?;
        let rem_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("us.scha.ws.charity_carryover.{cat}.{y}.remaining"))
            .collect();
        let rem_refs: Vec<&str> = rem_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.{y}.remaining"),
            "Aggregate remaining carryover after TY2025 for source year",
            C,
            &rem_refs,
        )?;
    }

    let exp_ids: Vec<String> = CATS
        .iter()
        .map(|cat| format!("us.scha.ws.charity_carryover.{cat}.2020.expired"))
        .collect();
    let exp_refs: Vec<&str> = exp_ids.iter().map(String::as_str).collect();
    sum(
        g,
        "us.scha.ws.charity_carryover.2020.expired",
        "Total 2020 carryover permanently expiring after TY2025",
        C,
        &exp_refs,
    )?;

    for y in 2021..=2025 {
        let cf_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("us.scha.ws.charity_carryover.{cat}.carryforward_2026.{y}"))
            .collect();
        let cf_refs: Vec<&str> = cf_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("us.scha.ws.charity_carryover.carryforward_2026.{y}"),
            "Total TY2026 carryforward for source year",
            C,
            &cf_refs,
        )?;
    }

    sum(
        g,
        "us.scha.ws.charity_carryover.carryforward_2026.total",
        "Grand total TY2026 charitable carryforward ledger balance",
        C,
        &[
            "us.scha.ws.charity_carryover.carryforward_2026.2021",
            "us.scha.ws.charity_carryover.carryforward_2026.2022",
            "us.scha.ws.charity_carryover.carryforward_2026.2023",
            "us.scha.ws.charity_carryover.carryforward_2026.2024",
            "us.scha.ws.charity_carryover.carryforward_2026.2025",
        ],
    )?;

    sum(
        g,
        "us.scha.l11",
        "Allowed cash gifts",
        C,
        &["us.scha.ws.charity.l13", "us.scha.ws.charity.l24"],
    )?;
    money(
        g,
        "us.scha.l12",
        "Allowed noncash and other gifts",
        "other allowed categories; noncash over threshold requires Form 8283",
        C,
        &[
            "us.scha.ws.charity.l17",
            "us.scha.ws.charity.l24",
            "us.scha.ws.charity.l30",
            "us.scha.ws.charity.l40",
            "us.scha.ws.charity.l6",
            "us.scha.ws.charity.l8",
            "us.scha.ws.charity.l9",
            "us.scha.ws.charity.l7",
            "us.f8283.a.l1_total_claimed",
            "us.f8283.b.l3_total_claimed",
        ],
        |c| {
            // Other-organization cash is printed on line 11, corrected by the allocation nodes below.
            let amount = c.get_money("us.scha.ws.charity.l17")
                + c.get_money("us.scha.ws.charity.l30")
                + c.get_money("us.scha.ws.charity.l40");
            let before_income_limits = c.get_money("us.scha.ws.charity.l6")
                + c.get_money("us.scha.ws.charity.l8")
                + c.get_money("us.scha.ws.charity.l9");
            let f8283_claimed = c.get_money("us.f8283.a.l1_total_claimed")
                + c.get_money("us.f8283.b.l3_total_claimed");
            if before_income_limits > params().charity.form8283
                && f8283_claimed < before_income_limits
            {
                unsupported(c, "us.scha.l12", "irs.p526.2025 pp.33-34 Form 8283");
            }
            if before_income_limits > params().charity.appraisal {
                c.emit_info(
                    "Review similar-item aggregation and appraisal exceptions",
                    vec!["us.scha.l12".into()],
                    Some(C.into()),
                );
            }
            amount
        },
    )?;
    money(
        g,
        "us.scha.l13",
        "Allowed prior-year charitable carryover",
        "sum of FIFO absorbed carryovers from 2020..=2024 across all five percentage-limit categories",
        C,
        &[
            "us.scha.ws.charity_carryover.inputs_valid",
            "us.scha.ws.charity_carryover.2020.absorbed",
            "us.scha.ws.charity_carryover.2021.absorbed",
            "us.scha.ws.charity_carryover.2022.absorbed",
            "us.scha.ws.charity_carryover.2023.absorbed",
            "us.scha.ws.charity_carryover.2024.absorbed",
        ],
        |c| {
            (2020..=2024)
                .map(|y| c.get_money(&format!("us.scha.ws.charity_carryover.{y}.absorbed")))
                .sum()
        },
    )?;
    sum(
        g,
        "us.scha.l14",
        "Charitable deduction",
        A,
        &["us.scha.l11", "us.scha.l12", "us.scha.l13"],
    )
}
