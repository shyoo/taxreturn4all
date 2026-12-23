use super::*;
const C: &str = "i1040 (2025) pp.33-35, line 12e and Standard Deduction Worksheet for Dependents";

/// A deceased person must actually have reached age 65 at death (day before birthday).
pub(super) fn aged(c: &EvalContext, person: &str) -> bool {
    let Some(dob) = c.get_date(&format!("us.{person}.dob")) else {
        return false;
    };
    let cutoff: t4a_graph::Date = Params::load()
        .standard_deduction
        .aged_born_before
        .parse()
        .expect("parameter date");
    if dob >= cutoff {
        return false;
    }
    if let Some(death) = c.get_date(&format!("us.{person}.date_of_death")) {
        // Compare tomorrow to the 65th birthday without subtracting a calendar day.
        let age = dob.age_on(death.year, death.month, death.day);
        return age >= 65
            || (age == 64
                && next_day(death).is_some_and(|d| (d.month, d.day) == (dob.month, dob.day)));
    }
    true
}
fn next_day(d: t4a_graph::Date) -> Option<t4a_graph::Date> {
    t4a_graph::Date::from_ymd(d.year, d.month, d.day + 1)
        .ok()
        .or_else(|| t4a_graph::Date::from_ymd(d.year, d.month + 1, 1).ok())
        .or_else(|| t4a_graph::Date::from_ymd(d.year + 1, 1, 1).ok())
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for person in ["taxpayer", "spouse"] {
        let p = person.to_owned();
        node(
            g,
            &format!("us.std_ded.{person}_65_or_older"),
            "Age 65 condition",
            "Born before parameter cutoff and reached 65 by death, if deceased",
            C,
            &[
                &format!("us.{person}.dob"),
                &format!("us.{person}.date_of_death"),
            ],
            move |c| Value::Bool(aged(c, &p)),
        )?;
    }
    node(
        g,
        "us.std_ded.num_age_blind_conditions",
        "Age and blindness count",
        "Taxpayer boxes + eligible spouse boxes",
        C,
        &[
            "us.filing_status",
            "us.std_ded.taxpayer_65_or_older",
            "us.std_ded.spouse_65_or_older",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "us.spouse.mfs_no_income_not_dependent",
        ],
        |c| {
            let spouse = status(c) == FilingStatus::Mfj
                || (status(c) == FilingStatus::Mfs
                    && c.get_bool("us.spouse.mfs_no_income_not_dependent"));
            Value::Integer(
                i64::from(c.get_bool("us.std_ded.taxpayer_65_or_older"))
                    + i64::from(c.get_bool("us.taxpayer.is_blind"))
                    + if spouse {
                        i64::from(c.get_bool("us.std_ded.spouse_65_or_older"))
                            + i64::from(c.get_bool("us.spouse.is_blind"))
                    } else {
                        0
                    },
            )
        },
    )?;
    money(
        g,
        "us.std_ded.basic_amount",
        "Basic standard deduction",
        "Params.standard_deduction.basic[status]",
        C,
        &["us.filing_status"],
        |c| *Params::load().standard_deduction.basic.get(status(c)),
    )?;
    money(
        g,
        "us.std_ded.additional_per_condition",
        "Additional standard deduction per box",
        "Single/HOH unmarried additional amount; otherwise married amount",
        C,
        &["us.filing_status"],
        |c| {
            let p = &Params::load().standard_deduction;
            if matches!(status(c), FilingStatus::Single | FilingStatus::Hoh) {
                p.additional_unmarried
            } else {
                p.additional_married
            }
        },
    )?;
    node(
        g,
        "us.f1040.ws.std_ded_dep.l1",
        "Dependent worksheet box count",
        "Age/blindness count",
        C,
        &["us.std_ded.num_age_blind_conditions"],
        |c| c.get("us.std_ded.num_age_blind_conditions").clone(),
    )?;
    money(
        g,
        "us.f1040.ws.std_ded_dep.earned_income",
        "Dependent earned income",
        "Wages + net business/farm income + scholarships + NQDC + incarcerated wages - deductible SE tax; floor at zero",
        C,
        &[
            "us.f1040.l1z",
            "us.sch1.l3",
            "us.sch1.l6",
            "us.sch1.l8r",
            "us.sch1.l8t",
            "us.sch1.l8u",
            "us.sch1.l15",
        ],
        |c| {
            (c.get_money("us.f1040.l1z")
                + c.get_money("us.sch1.l3")
                + c.get_money("us.sch1.l6")
                + c.get_money("us.sch1.l8r")
                + c.get_money("us.sch1.l8t")
                + c.get_money("us.sch1.l8u")
                - c.get_money("us.sch1.l15"))
            .non_negative()
        },
    )?;
    money(
        g,
        "us.f1040.ws.std_ded_dep.l2",
        "Dependent worksheet earned income floor",
        "max(dependent minimum, earned income + dependent increment)",
        C,
        &["us.f1040.ws.std_ded_dep.earned_income"],
        |c| {
            let p = &Params::load().standard_deduction;
            p.dependent_min
                .max(c.get_money("us.f1040.ws.std_ded_dep.earned_income") + p.dependent_earned_add)
        },
    )?;
    sum(
        g,
        "us.f1040.ws.std_ded_dep.l3",
        "Basic deduction limit",
        C,
        &["us.std_ded.basic_amount"],
    )?;
    minimum(
        g,
        "us.f1040.ws.std_ded_dep.l4a",
        "Dependent basic deduction",
        C,
        "us.f1040.ws.std_ded_dep.l2",
        "us.f1040.ws.std_ded_dep.l3",
    )?;
    money(
        g,
        "us.f1040.ws.std_ded_dep.l4b",
        "Additional deduction",
        "Box count × additional amount",
        C,
        &[
            "us.std_ded.num_age_blind_conditions",
            "us.std_ded.additional_per_condition",
        ],
        |c| {
            times(
                c.get_money("us.std_ded.additional_per_condition"),
                c.get_integer("us.std_ded.num_age_blind_conditions"),
            )
        },
    )?;
    sum(
        g,
        "us.f1040.ws.std_ded_dep.l4c",
        "Dependent total standard deduction",
        C,
        &["us.f1040.ws.std_ded_dep.l4a", "us.f1040.ws.std_ded_dep.l4b"],
    )?;
    sum(
        g,
        "us.std_ded.regular_amount",
        "Regular standard deduction",
        C,
        &["us.std_ded.basic_amount", "us.f1040.ws.std_ded_dep.l4b"],
    )?;
    money(
        g,
        "us.std_deduction.total",
        "Allowable standard deduction",
        "Zero if MFS spouse itemizes or dual status; dependent worksheet if claimable; otherwise regular",
        C,
        &[
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "us.taxpayer.is_dual_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.f1040.ws.std_ded_dep.l4c",
            "us.std_ded.regular_amount",
        ],
        |c| {
            if c.get_bool("us.taxpayer.is_dual_status") {
                unsupported(c, "us.taxpayer.is_dual_status", C);
                return Money::ZERO;
            }
            if status(c) == FilingStatus::Mfs && c.get_bool("us.spouse.itemizes_separate") {
                return Money::ZERO;
            }
            if c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (status(c) == FilingStatus::Mfj
                    && c.get_bool("us.spouse.can_be_claimed_as_dependent"))
            {
                c.get_money("us.f1040.ws.std_ded_dep.l4c")
            } else {
                c.get_money("us.std_ded.regular_amount")
            }
        },
    )
}
