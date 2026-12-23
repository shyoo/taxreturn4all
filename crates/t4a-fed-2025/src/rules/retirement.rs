use super::*;
use serde::Deserialize;
use std::sync::OnceLock;
const IRA: &str = "i1040 (2025) pp.95-98, IRA Deduction Worksheet; Pub 590-A (2025) pp.9-10,16-20";
const BASIS: &str = "Form 8606 (2025) lines 1-25; Pub 590-B (2025) pp.16-19, Worksheet 1-1";
const PENALTY: &str = "Form 5329 (2025) lines 1-4,9-25,42-49; i5329 (2025) pp.5-8";
#[derive(Deserialize)]
struct RetirementParams {
    source: String,
    #[serde(deserialize_with = "crate::percent")]
    excess_rate: Rate,
    #[serde(deserialize_with = "crate::percent")]
    simple_early_rate: Rate,
    ratio_places: u32,
    qcd_limit: Money,
}
fn params() -> &'static RetirementParams {
    static P: OnceLock<RetirementParams> = OnceLock::new();
    P.get_or_init(|| {
        let p: RetirementParams = toml::from_str(include_str!("../../params-retirement.toml"))
            .expect("retirement params");
        assert!(!p.source.is_empty());
        p
    })
}
fn ratio(a: Money, b: Money) -> Rate {
    a.ratio(b)
        .unwrap_or(Rate::new(0, 1))
        .round_places(params().ratio_places)
        .clamp_unit()
}
fn id(person: &str, field: &str) -> String {
    format!("us.ira.{person}.{field}")
}
fn line(form: &str, person: &str, field: &str) -> String {
    format!("us.{form}.{person}.{field}")
}
fn copy(g: &mut Graph, out: &str, input: &str, cite: &str) -> Result<(), GraphError> {
    sum(g, out, field_label(out), cite, &[input])
}
fn field_label(out: &str) -> &str {
    out.rsplit('.').next().unwrap_or(out)
}
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for person in ["taxpayer", "spouse"] {
        register_person(g, person)?;
    }
    sum(
        g,
        "us.f8606.ira_gross",
        "Gross IRA distributions",
        BASIS,
        &["us.ira.taxpayer.gross", "us.ira.spouse.gross"],
    )?;
    sum(
        g,
        "us.f8606.ira_taxable",
        "Taxable IRA distributions",
        BASIS,
        &["us.ira.taxpayer.taxable", "us.ira.spouse.taxable"],
    )?;
    sum(
        g,
        "us.f5329.additional_tax",
        "Retirement account additional taxes",
        PENALTY,
        &[
            "us.f5329.taxpayer.l4",
            "us.f5329.spouse.l4",
            "us.f5329.taxpayer.l17",
            "us.f5329.spouse.l17",
            "us.f5329.taxpayer.l25",
            "us.f5329.spouse.l25",
            "us.f5329.taxpayer.l49",
            "us.f5329.spouse.l49",
        ],
    )?;
    let deps = [
        "us.f1040.l1z",
        "us.f1040.l2b",
        "us.f1040.l3b",
        "us.f1040.l5b",
        "us.f1040.l7a",
        "us.sch1.l10",
        "us.ira.taxpayer.preliminary_taxable",
        "us.ira.spouse.preliminary_taxable",
        "us.sch1.ws.ira.adjustments",
    ];
    money(
        g,
        "us.ira.magi",
        "IRA deduction modified AGI",
        "Income with preliminary Worksheet 1-1 IRA taxable amount, less adjustments excluding IRA/student interest; coupled Social Security unsupported",
        IRA,
        &deps,
        move |c| deps[..8].iter().map(|s| c.get_money(s)).sum::<Money>() - c.get_money(deps[8]),
    )?;
    Ok(())
}
fn register_person(g: &mut Graph, person: &'static str) -> Result<(), GraphError> {
    let other = if person == "taxpayer" {
        "spouse"
    } else {
        "taxpayer"
    };
    let b = |s: &str| line("f8606", person, s);
    let i = |s: &str| id(person, s);
    let raw_contribution = format!("us.ira_contributions.{person}");
    let doc_contribution = format!("us.documents.{person}.ira_contributions");
    money(
        g,
        &i("total_contributions"),
        "Traditional IRA contributions",
        "Explicit total contribution ledger overrides Form5498 sum",
        IRA,
        &[&raw_contribution.clone(), &doc_contribution.clone()],
        move |c| {
            if c.get(&raw_contribution).is_absent() {
                c.get_money(&doc_contribution)
            } else {
                c.get_money(&raw_contribution)
            }
        },
    )?;
    let raw_value = i("year_end_value");
    let doc_value = format!("us.documents.{person}.ira_year_end_value");
    money(
        g,
        &i("account_value"),
        "Aggregate year-end traditional IRA value",
        "Explicit aggregate ledger including outstanding rollovers overrides Form5498 values",
        BASIS,
        &[&raw_value.clone(), &doc_value.clone()],
        move |c| {
            if c.get(&raw_value).is_absent() {
                c.get_money(&doc_value)
            } else {
                c.get_money(&raw_value)
            }
        },
    )?;
    money(
        g,
        &i("annual_limit"),
        "Age-based annual IRA contribution limit",
        "Params.ira.contribution_limit plus age-50 catch-up",
        IRA,
        &[
            &format!("us.{person}.dob"),
            &id(person, "total_contributions"),
        ],
        move |c| {
            let p = Params::load();
            let dob_id = format!("us.{person}.dob");
            if c.get_date(&dob_id).is_none()
                && c.get_money(&id(person, "total_contributions")) > Money::ZERO
            {
                c.emit_error(
                    "Date of birth required for IRA contribution limit",
                    vec![dob_id.clone()],
                    Some(IRA.into()),
                );
            }
            p.ira.contribution_limit
                + if c
                    .get_date(&dob_id)
                    .is_some_and(|d| d.age_on(2025, 12, 31) >= p.core.ira_catchup_age)
                {
                    p.ira.catch_up
                } else {
                    Money::ZERO
                }
        },
    )?;
    let comp_deps = [
        "us.f1040.l1z",
        "us.f1040.l1i",
        "us.sch1.l2a",
        "us.sch1.l3",
        "us.sch1.l6",
        "us.sch1.l15",
        "us.sch1.l16",
        "us.filing_status",
    ];
    money(
        g,
        &i("total_compensation"),
        "Compensation for IRA contributions",
        "Wages, combat pay, eligible alimony and nonnegative net self-employment compensation",
        IRA,
        &comp_deps,
        |c| {
            (c.get_money("us.f1040.l1z")
                + c.get_money("us.f1040.l1i")
                + c.get_money("us.sch1.l2a")
                + (c.get_money("us.sch1.l3") + c.get_money("us.sch1.l6")
                    - c.get_money("us.sch1.l15")
                    - c.get_money("us.sch1.l16"))
                .non_negative())
            .non_negative()
        },
    )?;
    let deps = [
        i("annual_limit"),
        i("total_compensation"),
        i("compensation"),
        id(other, "compensation"),
        id(other, "total_contributions"),
        id(other, "roth_contributions"),
        "us.filing_status".into(),
    ];
    money(
        g,
        &i("contribution_limit"),
        "Compensation-limited IRA contribution limit",
        "Individual compensation, or lower-compensation spouse combined compensation less other spouse traditional/Roth contributions",
        IRA,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let cap = c.get_money(&id(person, "annual_limit"));
            let total = c.get_money(&id(person, "total_compensation"));
            if person == "spouse" && status(c) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let available = if status(c) == FilingStatus::Mfj {
                if !c.get(&id(person, "compensation")).is_absent()
                    && !c.get(&id(other, "compensation")).is_absent()
                {
                    let own = c.get_money(&id(person, "compensation"));
                    if own < c.get_money(&id(other, "compensation")) {
                        (total
                            - c.get_money(&id(other, "total_contributions"))
                            - c.get_money(&id(other, "roth_contributions")))
                        .non_negative()
                    } else {
                        own
                    }
                } else if total
                    >= times(
                        Params::load().ira.contribution_limit + Params::load().ira.catch_up,
                        2,
                    )
                {
                    total
                } else {
                    // At low compensation, explicit per-spouse amounts are necessary to allocate it correctly.
                    if total > Money::ZERO {
                        unsupported(c, &id(person, "compensation"), IRA);
                    }
                    Money::ZERO
                }
            } else {
                total
            };
            cap.min(available)
        },
    )?;
    let carry_deps = [
        i("contribution_limit"),
        i("total_contributions"),
        i("roth_contributions"),
        i("distributions"),
        i("conversions"),
        format!("us.retirement.{person}.prior_traditional_excess"),
        format!("us.retirement.{person}.prior_traditional_excess_tax_paid"),
    ];
    money(
        g,
        &i("absorbed_prior_excess"),
        "Prior traditional excess treated as current contribution",
        "Unused shared capacity absorbs prior taxed excess; simultaneous distributions require historical worksheet",
        PENALTY,
        &carry_deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let prior = if c.get_money(&format!(
                "us.retirement.{person}.prior_traditional_excess_tax_paid"
            )) > Money::ZERO
            {
                c.get_money(&format!("us.retirement.{person}.prior_traditional_excess"))
            } else {
                Money::ZERO
            };
            if prior > Money::ZERO
                && c.get_money(&id(person, "distributions"))
                    + c.get_money(&id(person, "conversions"))
                    > Money::ZERO
            {
                unsupported(c, &id(person, "absorbed_prior_excess"), PENALTY);
                return Money::ZERO;
            }
            prior.min(
                (c.get_money(&id(person, "contribution_limit"))
                    - c.get_money(&id(person, "total_contributions"))
                    - c.get_money(&id(person, "roth_contributions")))
                .non_negative(),
            )
        },
    )?;
    money(
        g,
        &i("valid_contributions"),
        "Permitted traditional IRA contributions",
        "min(traditional contributions, contribution limit less Roth contributions); corrected amounts excluded from entered contributions",
        IRA,
        &[
            &id(person, "total_contributions"),
            &i("contribution_limit"),
            &i("roth_contributions"),
            &i("absorbed_prior_excess"),
        ],
        move |c| {
            c.get_money(&id(person, "total_contributions")).min(
                (c.get_money(&id(person, "contribution_limit"))
                    - c.get_money(&id(person, "roth_contributions")))
                .non_negative(),
            ) + c.get_money(&id(person, "absorbed_prior_excess"))
        },
    )?;
    // Preliminary taxable income breaks the deduction/distribution dependency using Pub 590-B Worksheet 1-1.
    money(
        g,
        &i("preliminary_taxable"),
        "Preliminary IRA taxable amount",
        "Worksheet 1-1: gross less gross × min(1,(prior basis + all current contributions)/(year-end value + gross)); no current contributions uses ordinary basis",
        BASIS,
        &[
            &i("distributions"),
            &i("conversions"),
            &i("prior_basis"),
            &i("account_value"),
            &i("valid_contributions"),
        ],
        move |c| {
            let gross =
                c.get_money(&id(person, "distributions")) + c.get_money(&id(person, "conversions"));
            let basis = c.get_money(&id(person, "prior_basis"))
                + c.get_money(&id(person, "valid_contributions"));
            gross
                - gross
                    .mul_rate(ratio(
                        basis,
                        c.get_money(&id(person, "account_value")) + gross,
                    ))
                    .round_dollars()
        },
    )?;
    let deps = [
        "us.filing_status".into(),
        "us.ira.magi".into(),
        i("annual_limit"),
        i("valid_contributions"),
        format!("us.{person}.covered_by_workplace_plan"),
        format!("us.{other}.covered_by_workplace_plan"),
        format!("us.documents.{person}.covered_by_workplace_plan"),
        format!("us.documents.{other}.covered_by_workplace_plan"),
        "us.spouse.lived_apart_all_year".into(),
        "us.f1040.l6a".into(),
        i("elected_deduction"),
    ];
    money(
        g,
        &i("deduction"),
        "Traditional IRA deduction",
        "Coverage/MAGI phaseout; round cap up to $10, minimum $200; permitted contributions and elected smaller deduction",
        IRA,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let contribution = c.get_money(&id(person, "valid_contributions"));
            if contribution.is_zero() {
                return Money::ZERO;
            }
            let fs = status(c);
            let covered = c.get_bool(&format!("us.{person}.covered_by_workplace_plan"))
                || c.get_bool(&format!("us.documents.{person}.covered_by_workplace_plan"));
            let other_covered = c.get_bool(&format!("us.{other}.covered_by_workplace_plan"))
                || c.get_bool(&format!("us.documents.{other}.covered_by_workplace_plan"));
            if (covered || other_covered) && c.get_money("us.f1040.l6a") > Money::ZERO {
                unsupported(c, "us.ira.social_security_appendix_b", IRA);
                return Money::ZERO;
            }
            let effective =
                if fs == FilingStatus::Mfs && c.get_bool("us.spouse.lived_apart_all_year") {
                    FilingStatus::Single
                } else {
                    fs
                };
            let p = Params::load();
            let range = if covered {
                Some(*p.ira.covered_phaseout.get(effective))
            } else if other_covered
                && (fs == FilingStatus::Mfj
                    || (fs == FilingStatus::Mfs && effective != FilingStatus::Single))
            {
                p.ira.spouse_covered_phaseout.get(fs).copied()
            } else {
                None
            };
            let cap = c.get_money(&id(person, "annual_limit"));
            let allowed = range.map_or(cap, |r| {
                let magi = c.get_money("us.ira.magi");
                if magi >= r.end {
                    Money::ZERO
                } else if magi <= r.start {
                    cap
                } else {
                    times(
                        p.core.ira_round_step,
                        ceil_steps(
                            cap.mul_rate(
                                (r.end - magi)
                                    .ratio(r.end - r.start)
                                    .expect("phaseout width"),
                            ),
                            p.core.ira_round_step,
                        ),
                    )
                    .max(p.core.ira_minimum)
                    .min(cap)
                }
            });
            let mut deduction = contribution.min(allowed);
            if !c.get(&id(person, "elected_deduction")).is_absent() {
                deduction =
                    deduction.min(c.get_money(&id(person, "elected_deduction")).non_negative());
            }
            deduction
        },
    )?;
    difference(
        g,
        &b("l1"),
        "Nondeductible traditional contributions",
        BASIS,
        &i("valid_contributions"),
        &i("deduction"),
    )?;
    copy(g, &b("l2"), &i("prior_basis"), BASIS)?;
    sum(g, &b("l3"), "Total basis", BASIS, &[&b("l1"), &b("l2")])?;
    copy(g, &b("l4"), &i("contributions_in_2026"), BASIS)?;
    difference(
        g,
        &b("l5"),
        "Basis available for 2025 distributions",
        BASIS,
        &b("l3"),
        &b("l4"),
    )?;
    for (n, field) in [
        (6, "account_value"),
        (7, "distributions"),
        (8, "conversions"),
        (16, "conversions"),
    ] {
        copy(g, &b(&format!("l{n}")), &i(field), BASIS)?;
    }
    sum(
        g,
        &b("l9"),
        "IRA values and distributions",
        BASIS,
        &[&b("l6"), &b("l7"), &b("l8")],
    )?;
    let deps = [
        b("l5"),
        b("l9"),
        b("l1"),
        b("l2"),
        b("l7"),
        b("l8"),
        i("prior_basis"),
        i("account_value"),
        i("contributions_in_2026"),
        i("year_end_value"),
        format!("us.documents.{person}.ira_year_end_value"),
    ];
    node(
        g,
        &b("l10"),
        "IRA nontaxable ratio",
        "min(1,line5/line9), six decimal places",
        BASIS,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let gross = c.get_money(&line("f8606", person, "l7"))
                + c.get_money(&line("f8606", person, "l8"));
            if gross > Money::ZERO
                && (c.get(&id(person, "prior_basis")).is_absent()
                    || (c.get(&id(person, "year_end_value")).is_absent()
                        && c.get_money(&format!("us.documents.{person}.ira_year_end_value"))
                            .is_zero()))
            {
                c.emit_error("Confirm aggregate prior IRA basis and year-end account value, including explicit zero",vec![id(person,"prior_basis"),id(person,"account_value")],Some(BASIS.into()));
            }
            if c.get_money(&id(person, "contributions_in_2026"))
                > c.get_money(&line("f8606", person, "l1"))
            {
                c.emit_error("2026 nondeductible contribution portion exceeds total nondeductible contributions",vec![id(person,"contributions_in_2026")],Some(BASIS.into()));
            }
            Value::Rate(ratio(
                c.get_money(&line("f8606", person, "l5")),
                c.get_money(&line("f8606", person, "l9")),
            ))
        },
    )?;
    // Override comparison is required only for deductible current contributions with distributions.
    let deps = [
        b("l5"),
        i("valid_contributions"),
        i("deduction"),
        i("preliminary_taxable"),
        i("distributions"),
        i("conversions"),
    ];
    node(
        g,
        &i("worksheet_override"),
        "Pub 590-B Worksheet 1-1 applies",
        "Current contribution/distribution and Form 8606 line5 >= worksheet nontaxable portion",
        BASIS,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let gross =
                c.get_money(&id(person, "distributions")) + c.get_money(&id(person, "conversions"));
            Value::Bool(
                c.get_money(&id(person, "valid_contributions")) > Money::ZERO
                    && c.get_money(&id(person, "deduction")) > Money::ZERO
                    && gross > Money::ZERO
                    && c.get_money(&line("f8606", person, "l5"))
                        >= gross - c.get_money(&id(person, "preliminary_taxable")),
            )
        },
    )?;
    for (n, dep) in [(11, 8), (12, 7)] {
        let input = b(&format!("l{dep}"));
        let ratio_id = b("l10");
        money(
            g,
            &b(&format!("l{n}")),
            "Pro-rata nontaxable IRA amount",
            "Distribution × line10",
            BASIS,
            &[&input.clone(), &ratio_id.clone()],
            move |c| {
                c.get_money(&input)
                    .mul_rate(c.get_rate(&ratio_id).expect("ratio"))
            },
        )?;
    }
    let deps = [
        b("l11"),
        b("l12"),
        i("worksheet_override"),
        i("preliminary_taxable"),
        i("distributions"),
        i("conversions"),
    ];
    money(
        g,
        &b("l13"),
        "Total nontaxable IRA amount",
        "Lines11+12, or Worksheet1-1 line8 when comparison applies",
        BASIS,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            if c.get_bool(&id(person, "worksheet_override")) {
                c.get_money(&id(person, "distributions")) + c.get_money(&id(person, "conversions"))
                    - c.get_money(&id(person, "preliminary_taxable"))
            } else {
                c.get_money(&line("f8606", person, "l11"))
                    + c.get_money(&line("f8606", person, "l12"))
            }
        },
    )?;
    difference(
        g,
        &b("l14"),
        "Traditional IRA basis carried forward",
        BASIS,
        &b("l3"),
        &b("l13"),
    )?;
    let deps = [
        b("l7"),
        b("l8"),
        b("l12"),
        i("worksheet_override"),
        i("preliminary_taxable"),
    ];
    money(
        g,
        &b("l15a"),
        "Taxable traditional IRA distributions",
        "Line7-line12 or Worksheet1-1 taxable amount allocated to nonconversion distributions",
        BASIS,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let dist = c.get_money(&line("f8606", person, "l7"));
            if c.get_bool(&id(person, "worksheet_override")) {
                c.get_money(&id(person, "preliminary_taxable"))
                    .mul_rate(ratio(
                        dist,
                        dist + c.get_money(&line("f8606", person, "l8")),
                    ))
            } else {
                (dist - c.get_money(&line("f8606", person, "l12"))).non_negative()
            }
        },
    )?;
    boundary(
        g,
        &b("l15b"),
        "Qualified disaster distribution allocation",
        BASIS,
        &[&i("disaster_distributions")],
    )?;
    difference(
        g,
        &b("l15c"),
        "Taxable traditional IRA distributions",
        BASIS,
        &b("l15a"),
        &b("l15b"),
    )?;
    let deps = [
        b("l8"),
        b("l11"),
        i("worksheet_override"),
        i("preliminary_taxable"),
        b("l7"),
    ];
    money(
        g,
        &b("l18"),
        "Taxable Roth conversions",
        "Line16-line17 or Worksheet1-1 taxable portion allocated to conversions",
        BASIS,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let conversion = c.get_money(&line("f8606", person, "l8"));
            if c.get_bool(&id(person, "worksheet_override")) {
                c.get_money(&id(person, "preliminary_taxable"))
                    .mul_rate(ratio(
                        conversion,
                        conversion + c.get_money(&line("f8606", person, "l7")),
                    ))
            } else {
                (conversion - c.get_money(&line("f8606", person, "l11"))).non_negative()
            }
        },
    )?;
    difference(
        g,
        &b("l17"),
        "Nontaxable conversion",
        BASIS,
        &b("l16"),
        &b("l18"),
    )?;
    sum(
        g,
        &i("gross"),
        "Gross IRA distributions",
        BASIS,
        &[
            &i("distributions"),
            &i("conversions"),
            &i("roth_distributions"),
            &i("roth_qualified_distributions"),
        ],
    )?;
    // Roth ordering is supported once the recipient is at least 59 1/2 and histories are explicit.
    for (n, field) in [
        (19, "roth_distributions"),
        (22, "roth_contribution_basis"),
        (24, "roth_conversion_basis"),
    ] {
        copy(g, &b(&format!("l{n}")), &i(field), BASIS)?;
    }
    boundary(
        g,
        &b("l20"),
        "Roth first-home lifetime election",
        BASIS,
        &[&i("roth_first_home")],
    )?;
    difference(
        g,
        &b("l21"),
        "Roth distributions less first-home election",
        BASIS,
        &b("l19"),
        &b("l20"),
    )?;
    difference(
        g,
        &b("l23"),
        "Roth distributions after regular contribution basis",
        BASIS,
        &b("l21"),
        &b("l22"),
    )?;
    difference(
        g,
        &b("l25a"),
        "Roth earnings distributed",
        BASIS,
        &b("l23"),
        &b("l24"),
    )?;
    let deps = [
        b("l25a"),
        b("l19"),
        i("roth_history_confirmed"),
        i("roth_is_age_59_half"),
        i("has_unsupported_situation"),
        i("roth_disaster_distributions"),
    ];
    money(
        g,
        &b("l25c"),
        "Taxable Roth IRA earnings",
        "Earnings after regular contributions and conversion basis; early Roth histories unsupported",
        BASIS,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            if !c
                .get(&id(person, "roth_disaster_distributions"))
                .is_absent()
            {
                unsupported(c, &id(person, "roth_disaster_distributions"), BASIS);
            }
            if c.get_bool(&id(person, "has_unsupported_situation")) {
                unsupported(c, &id(person, "has_unsupported_situation"), BASIS);
            }
            if c.get_money(&line("f8606", person, "l19")) > Money::ZERO
                && (!c.get_bool(&id(person, "roth_history_confirmed"))
                    || !c.get_bool(&id(person, "roth_is_age_59_half")))
            {
                unsupported(c, &id(person, "roth_history_confirmed"), BASIS);
            }
            c.get_money(&line("f8606", person, "l25a"))
        },
    )?;
    let qcd_excluded_id = i("qcd_excluded");
    let dob_id = format!("us.{person}.dob");
    let l15c_id = b("l15c");
    let l15c_clone = l15c_id.clone();
    let dob_clone = dob_id.clone();
    money(
        g,
        &qcd_excluded_id,
        "Qualified charitable distributions (QCDs) excluded",
        "Owner IRA 1099-R direct charity transfers up to $108,000 for owners age 70 1/2+ (IRC § 408(d)(8))",
        "irs.n-24-80.2024 p.5; irs.i1040gi.2025 p.27; IRC § 408(d)(8)",
        &["us.1099-r.*.**", &dob_id, &l15c_id],
        move |c| {
            let mut requested = Money::ZERO;
            let mut seen = BTreeSet::new();
            for (k, _) in c.query("us.1099-r.*.**") {
                if let Some(idx) = k.split('.').nth(2)
                    && idx.parse::<usize>().is_ok()
                {
                    seen.insert(format!("us.1099-r.{idx}"));
                }
            }
            for base in seen {
                let owner = c.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
                if owner != person
                    || !c.get_bool(&format!("{base}.box7.ira_sep_simple"))
                    || c.get_bool(&format!("{base}.is_conversion"))
                {
                    continue;
                }
                let has_qcd = c.get_bool(&format!("{base}.has_qcd"));
                let qcd_amt = c.get(&format!("{base}.qcd_amount")).as_money();
                if !has_qcd && qcd_amt.is_none_or(|m| m <= Money::ZERO) {
                    continue;
                }
                if let Some(m) = qcd_amt {
                    if m < Money::ZERO {
                        c.emit_error(
                            "Qualified charitable distribution (QCD) amount cannot be negative",
                            vec![format!("{base}.qcd_amount")],
                            Some("irs.i1040gi.2025 p.27".into()),
                        );
                        continue;
                    }
                    requested += m;
                } else {
                    requested += c.get_money(&format!("{base}.box1")).non_negative();
                }
            }
            if requested.is_zero() {
                return Money::ZERO;
            }
            if let Some(dob) = c.get_date(&dob_clone)
                && dob > t4a_graph::Date::from_ymd(1955, 6, 30).expect("valid cutoff date")
            {
                c.emit_error(
                    "Qualified charitable distributions (QCDs) require the IRA owner to be at least age 70½ in 2025",
                    vec![dob_clone.clone()],
                    Some("irs.i1040gi.2025 p.27; IRC § 408(d)(8)".into()),
                );
                return Money::ZERO;
            }
            requested
                .min(c.get_money(&l15c_clone).non_negative())
                .min(params().qcd_limit)
        },
    )?;
    let l18_id = b("l18");
    let l25c_id = b("l25c");
    let qcd_ex_clone = qcd_excluded_id.clone();
    let l15c_tax = b("l15c");
    money(
        g,
        &i("taxable"),
        "Taxable IRA distributions",
        "Form 8606 lines 15c + 18 + 25c less excluded QCDs",
        BASIS,
        &[
            &l15c_tax.clone(),
            &qcd_ex_clone.clone(),
            &l18_id.clone(),
            &l25c_id.clone(),
        ],
        move |c| {
            (c.get_money(&l15c_tax) - c.get_money(&qcd_ex_clone)).non_negative()
                + c.get_money(&l18_id)
                + c.get_money(&l25c_id)
        },
    )?;
    let deps = [
        i("total_contributions"),
        i("roth_contributions"),
        i("contribution_limit"),
        i("distributions"),
        i("conversions"),
        i("worksheet_override"),
    ];
    node(
        g,
        &i("scope_checked"),
        "IRA coordinated allocation scope",
        "Shared excess allocation and mixed conversion/distribution worksheet overrides require additional detail",
        BASIS,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let traditional = c.get_money(&id(person, "total_contributions"));
            let roth = c.get_money(&id(person, "roth_contributions"));
            if traditional > Money::ZERO
                && roth > Money::ZERO
                && traditional + roth > c.get_money(&id(person, "contribution_limit"))
            {
                unsupported(c, &id(person, "combined_excess_allocation"), IRA);
            }
            if c.get_bool(&id(person, "worksheet_override"))
                && c.get_money(&id(person, "distributions")) > Money::ZERO
                && c.get_money(&id(person, "conversions")) > Money::ZERO
            {
                unsupported(c, &id(person, "mixed_worksheet_override"), BASIS);
            }
            Value::Bool(true)
        },
    )?;
    let w = |n: u32| line("f8606", person, &format!("ws.taxableira.l{n}"));
    for (n, source) in [
        (1, i("prior_basis")),
        (2, i("valid_contributions")),
        (4, i("account_value")),
        (9, i("preliminary_taxable")),
    ] {
        copy(g, &w(n), &source, BASIS)?;
    }
    sum(
        g,
        &w(3),
        "Worksheet1-1 total contributions and prior basis",
        BASIS,
        &[&w(1), &w(2)],
    )?;
    sum(
        g,
        &w(5),
        "Worksheet1-1 gross traditional distributions",
        BASIS,
        &[&i("distributions"), &i("conversions")],
    )?;
    sum(g, &w(6), "Worksheet1-1 total value", BASIS, &[&w(4), &w(5)])?;
    let deps = [w(3), w(6)];
    node(
        g,
        &w(7),
        "Worksheet1-1 basis fraction",
        "min(1,line3/line6), six decimal places",
        BASIS,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            Value::Rate(ratio(
                c.get_money(&line("f8606", person, "ws.taxableira.l3")),
                c.get_money(&line("f8606", person, "ws.taxableira.l6")),
            ))
        },
    )?;
    difference(
        g,
        &w(8),
        "Worksheet1-1 nontaxable distribution",
        BASIS,
        &w(5),
        &w(9),
    )?;
    let deps = [w(9), w(5), i("conversions")];
    money(
        g,
        &w(10),
        "Worksheet1-1 taxable conversion",
        "Line9 × conversion / total distributions",
        BASIS,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            c.get_money(&line("f8606", person, "ws.taxableira.l9"))
                .mul_rate(ratio(
                    c.get_money(&id(person, "conversions")),
                    c.get_money(&line("f8606", person, "ws.taxableira.l5")),
                ))
        },
    )?;
    difference(
        g,
        &w(11),
        "Worksheet1-1 taxable ordinary distributions",
        BASIS,
        &w(9),
        &w(10),
    )?;
    register_penalties(g, person)
}
fn register_penalties(g: &mut Graph, person: &'static str) -> Result<(), GraphError> {
    let q = |s: &str| line("f5329", person, s);
    let i = |s: &str| id(person, s);
    let r = |s: &str| format!("us.retirement.{person}.{s}");
    let deps = [
        "us.1099-r.*.box7".into(),
        "us.1099-r.*.owner".into(),
        "us.1099-r.*.box1".into(),
        "us.1099-r.*.box2a".into(),
        "us.1099-r.*.ira".into(),
        "us.1099-r.*.is_ira".into(),
        "us.1099-r.*.box7.ira_sep_simple".into(),
        i("distributions"),
        line("f8606", person, "l15c"),
        r("early_taxable"),
        r("simple_early_taxable"),
    ];
    for simple in [false, true] {
        money(
            g,
            &r(if simple {
                "simple_tax_base"
            } else {
                "ordinary_tax_base"
            }),
            "Early retirement distribution taxable amount",
            "Code1 taxable amount, IRA pro-rata taxable fraction; codeS first-two-years SIMPLE separately",
            PENALTY,
            &deps.iter().map(String::as_str).collect::<Vec<_>>(),
            move |c| {
                let mut total = c.get_money(&format!(
                    "us.retirement.{person}.{}",
                    if simple {
                        "simple_early_taxable"
                    } else {
                        "early_taxable"
                    }
                ));
                for (key, value) in c.query("us.1099-r.*.box7") {
                    let code = value.as_str().unwrap_or("");
                    if code != if simple { "S" } else { "1" } {
                        continue;
                    }
                    let prefix = key.trim_end_matches("box7");
                    if c.get_str(&format!("{prefix}owner")).unwrap_or("taxpayer") != person {
                        continue;
                    }
                    let ira = c.get_bool(&format!("{prefix}ira"))
                        || c.get_bool(&format!("{prefix}is_ira"))
                        || c.get_bool(&format!("{prefix}box7.ira_sep_simple"))
                        || simple;
                    total += if ira {
                        c.get_money(&format!("{prefix}box1")).mul_rate(ratio(
                            c.get_money(&line("f8606", person, "l15c")),
                            c.get_money(&id(person, "distributions")),
                        ))
                    } else {
                        c.get_money(&format!("{prefix}box2a"))
                    };
                }
                total
            },
        )?;
    }
    sum(
        g,
        &q("l1"),
        "Early distributions subject to additional tax",
        PENALTY,
        &[&r("ordinary_tax_base"), &r("simple_tax_base")],
    )?;
    let deps = [
        r("exception_amount"),
        r("exception_confirmed"),
        r("exception_code"),
        q("l1"),
    ];
    money(
        g,
        &q("l2"),
        "Documented early distribution exceptions",
        "Confirmed exception amount capped at early distributions; specialty exceptions remain unsupported",
        PENALTY,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let amount = c.get_money(&format!("us.retirement.{person}.exception_amount"));
            if amount > Money::ZERO {
                let code = c
                    .get_str(&format!("us.retirement.{person}.exception_code"))
                    .unwrap_or("");
                if !c.get_bool(&format!("us.retirement.{person}.exception_confirmed"))
                    || !matches!(code, "03" | "10" | "12" | "15" | "18" | "21")
                {
                    unsupported(
                        c,
                        &format!("us.retirement.{person}.exception_amount"),
                        PENALTY,
                    );
                    return Money::ZERO;
                }
            }
            amount.min(c.get_money(&line("f5329", person, "l1")))
        },
    )?;
    difference(
        g,
        &q("l3"),
        "Early distributions after exceptions",
        PENALTY,
        &q("l1"),
        &q("l2"),
    )?;
    let deps = [
        q("l3"),
        q("l2"),
        r("ordinary_tax_base"),
        r("simple_tax_base"),
    ];
    money(
        g,
        &q("l4"),
        "Additional tax on early distributions",
        "10% of ordinary taxable early distribution; 25% SIMPLE first-two-years; mixed-rate exceptions require allocation",
        PENALTY,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let ordinary = c.get_money(&format!("us.retirement.{person}.ordinary_tax_base"));
            let simple = c.get_money(&format!("us.retirement.{person}.simple_tax_base"));
            let exception = c.get_money(&line("f5329", person, "l2"));
            if ordinary > Money::ZERO && simple > Money::ZERO && exception > Money::ZERO {
                unsupported(
                    c,
                    &format!("us.retirement.{person}.mixed_rate_exception_allocation"),
                    PENALTY,
                );
            }
            (ordinary - exception)
                .non_negative()
                .mul_rate(Params::load().core.early_distribution_rate)
                + (simple - (exception - ordinary).non_negative())
                    .non_negative()
                    .mul_rate(params().simple_early_rate)
        },
    )?;
    for (n, field) in [
        (9, "prior_traditional_excess"),
        (18, "prior_roth_excess"),
        (42, "prior_hsa_excess"),
    ] {
        let prior = r(field);
        let taxed = r(&format!("{field}_tax_paid"));
        money(
            g,
            &q(&format!("l{n}")),
            "Prior excess subject to excise",
            "Prior excess only when previous year Form5329 excise was positive",
            PENALTY,
            &[&prior.clone(), &taxed.clone()],
            move |c| {
                if c.get_money(&taxed) > Money::ZERO {
                    c.get_money(&prior)
                } else {
                    Money::ZERO
                }
            },
        )?;
    }
    let deps = [
        i("contribution_limit"),
        id(person, "total_contributions"),
        i("roth_contributions"),
    ];
    money(
        g,
        &q("l10"),
        "Unused traditional IRA contribution capacity",
        "max(0, contribution limit minus traditional and Roth contributions)",
        PENALTY,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            (c.get_money(&id(person, "contribution_limit"))
                - c.get_money(&id(person, "total_contributions"))
                - c.get_money(&id(person, "roth_contributions")))
            .non_negative()
        },
    )?;
    copy(g, &q("l11"), &line("f8606", person, "l15c"), PENALTY)?;
    boundary(
        g,
        &q("l12"),
        "Historical excess returned",
        PENALTY,
        &[&r("historical_traditional_excess_returned")],
    )?;
    sum(
        g,
        &q("l13"),
        "Traditional excess offsets",
        PENALTY,
        &[&q("l10"), &q("l11"), &q("l12")],
    )?;
    difference(
        g,
        &q("l14"),
        "Prior traditional excess remaining",
        PENALTY,
        &q("l9"),
        &q("l13"),
    )?;
    difference(
        g,
        &q("l15"),
        "New traditional IRA excess",
        PENALTY,
        &id(person, "total_contributions"),
        &i("valid_contributions"),
    )?;
    sum(
        g,
        &q("l16"),
        "Total traditional excess",
        PENALTY,
        &[&q("l14"), &q("l15")],
    )?;
    // Prior excess absorbed this year must also be considered for the IRA deduction.
    let deps = [q("l9"), q("l10"), q("l11"), q("l12")];
    money(
        g,
        &r("traditional_excess_absorbed"),
        "Prior traditional excess absorbed",
        "min(unused contribution capacity, prior excess less withdrawals)",
        PENALTY,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            c.get_money(&line("f5329", person, "l10")).min(
                (c.get_money(&line("f5329", person, "l9"))
                    - c.get_money(&line("f5329", person, "l11"))
                    - c.get_money(&line("f5329", person, "l12")))
                .non_negative(),
            )
        },
    )?;
    let deps = [
        "us.ira.magi".into(),
        i("preliminary_taxable"),
        i("taxable"),
        line("f8606", person, "l18"),
        line(
            "f8606",
            if person == "taxpayer" {
                "spouse"
            } else {
                "taxpayer"
            },
            "l18",
        ),
        i("contribution_limit"),
        i("total_contributions"),
        "us.filing_status".into(),
        "us.spouse.lived_apart_all_year".into(),
        "us.f1040.l6b".into(),
    ];
    money(
        g,
        &i("roth_capacity"),
        "Roth contribution capacity",
        "Pub590-A Worksheets2-1/2-2: income excluding conversions; phaseout rounded upward $10 with $200 minimum; shared traditional contribution cap",
        "Pub 590-A (2025) pp.41-43, Worksheets 2-1 and 2-2",
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let fs = status(c);
            let effective =
                if fs == FilingStatus::Mfs && c.get_bool("us.spouse.lived_apart_all_year") {
                    FilingStatus::Single
                } else {
                    fs
                };
            let range = Params::load().ira.roth_phaseout.get(effective);

            // Traditional IRA MAGI already adds back the IRA and student-interest deductions.
            let magi = c.get_money("us.ira.magi")
                - c.get_money(&line("f8606", person, "l18"))
                - c.get_money(&line(
                    "f8606",
                    if person == "taxpayer" {
                        "spouse"
                    } else {
                        "taxpayer"
                    },
                    "l18",
                ))
                + c.get_money("us.f1040.l6b");
            let cap = c.get_money(&id(person, "contribution_limit"));
            let reduced = if magi >= range.end {
                Money::ZERO
            } else if magi <= range.start {
                cap
            } else {
                let fraction = (magi - range.start)
                    .ratio(range.end - range.start)
                    .expect("Roth phaseout")
                    .round_places(params().ratio_places)
                    .clamp_unit();
                let raw = cap - cap.mul_rate(fraction);
                times(
                    Params::load().core.ira_round_step,
                    ceil_steps(raw, Params::load().core.ira_round_step),
                )
                .max(Params::load().core.ira_minimum)
                .min(cap)
            };
            reduced.min((cap - c.get_money(&id(person, "total_contributions"))).non_negative())
        },
    )?;
    difference(
        g,
        &q("l19"),
        "Unused Roth capacity",
        PENALTY,
        &i("roth_capacity"),
        &i("roth_contributions"),
    )?;
    let deps = [
        i("roth_distributions"),
        i("roth_qualified_distributions"),
        i("roth_full_liquidation_confirmed"),
        q("l18"),
    ];
    money(
        g,
        &q("l20"),
        "Roth distributions offsetting prior excess",
        "Nonqualified plus qualified distributions; full liquidation at least prior excess",
        PENALTY,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            let dist = c.get_money(&id(person, "roth_distributions"))
                + c.get_money(&id(person, "roth_qualified_distributions"));
            if c.get_bool(&id(person, "roth_full_liquidation_confirmed")) {
                dist.max(c.get_money(&line("f5329", person, "l18")))
            } else {
                dist
            }
        },
    )?;
    sum(
        g,
        &q("l21"),
        "Roth excess offsets",
        PENALTY,
        &[&q("l19"), &q("l20")],
    )?;
    difference(
        g,
        &q("l22"),
        "Prior Roth excess remaining",
        PENALTY,
        &q("l18"),
        &q("l21"),
    )?;
    difference(
        g,
        &q("l23"),
        "New Roth excess",
        PENALTY,
        &i("roth_contributions"),
        &i("roth_capacity"),
    )?;
    sum(
        g,
        &q("l24"),
        "Total Roth excess",
        PENALTY,
        &[&q("l22"), &q("l23")],
    )?;
    difference(
        g,
        &q("l43"),
        "Unused HSA capacity",
        PENALTY,
        &line("f8889", person, "l12"),
        &line("f8889", person, "l2"),
    )?;
    copy(g, &q("l44"), &line("f8889", person, "l16"), PENALTY)?;
    sum(
        g,
        &q("l45"),
        "HSA excess offsets",
        PENALTY,
        &[&q("l43"), &q("l44")],
    )?;
    difference(
        g,
        &q("l46"),
        "Prior HSA excess remaining",
        PENALTY,
        &q("l42"),
        &q("l45"),
    )?;
    copy(
        g,
        &q("l47"),
        &line("f8889", person, "excess_contributions"),
        PENALTY,
    )?;
    sum(
        g,
        &q("l48"),
        "Total HSA excess",
        PENALTY,
        &[&q("l46"), &q("l47")],
    )?;
    for (out, excess, value, doc_value) in [
        (
            17,
            16,
            i("excise_year_end_value"),
            format!("us.documents.{person}.ira_year_end_value"),
        ),
        (
            25,
            24,
            i("roth_year_end_value"),
            format!("us.documents.{person}.roth_year_end_value"),
        ),
        (
            49,
            48,
            format!("us.hsa.{person}.year_end_value"),
            format!("us.documents.{person}.hsa_year_end_value"),
        ),
    ] {
        let excess_id = q(&format!("l{excess}"));
        let deps = [
            excess_id.clone(),
            value.clone(),
            doc_value.clone(),
            i("year_end_value"),
            i("account_value"),
            i("all_contributions_in_2026"),
        ];
        money(
            g,
            &q(&format!("l{out}")),
            "Excise tax on excess contributions",
            "6% times smaller of excess and account year-end value including tax-year contributions made next year",
            PENALTY,
            &deps.iter().map(String::as_str).collect::<Vec<_>>(),
            move |c| {
                let excess = c.get_money(&excess_id);
                let (fmv, confirmed) = if !c.get(&value).is_absent() {
                    (c.get_money(&value), true)
                } else if out == 17 {
                    (
                        c.get_money(&id(person, "account_value"))
                            + c.get_money(&id(person, "all_contributions_in_2026")),
                        !c.get(&id(person, "year_end_value")).is_absent()
                            || c.get_money(&doc_value) > Money::ZERO,
                    )
                } else {
                    (
                        c.get_money(&doc_value),
                        c.get_money(&doc_value) > Money::ZERO,
                    )
                };
                if excess > Money::ZERO && !confirmed {
                    c.emit_error(
                        "Year-end account value required for excess contribution excise",
                        vec![value.clone()],
                        Some(PENALTY.into()),
                    );
                }
                excess.min(fmv).mul_rate(params().excess_rate)
            },
        )?;
    }
    let deps = [r("unsupported_parts"), r("has_unsupported_parts")];
    node(
        g,
        &r("supported_scope"),
        "Retirement unsupported scope check",
        "PartsII,V,VI,VIII,IX and specialized history require separate implementation",
        PENALTY,
        &deps.iter().map(String::as_str).collect::<Vec<_>>(),
        move |c| {
            if !c
                .get(&format!("us.retirement.{person}.unsupported_parts"))
                .is_absent()
                || c.get_bool(&format!("us.retirement.{person}.has_unsupported_parts"))
            {
                unsupported(
                    c,
                    &format!("us.retirement.{person}.unsupported_parts"),
                    PENALTY,
                );
            }
            Value::Bool(true)
        },
    )?;
    Ok(())
}
