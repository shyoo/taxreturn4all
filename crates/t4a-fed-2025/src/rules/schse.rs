//! Schedule SE (Form 1040): Self-Employment Tax — TY2025
use super::*;

const C: &str = "Schedule SE (2025) lines 1a-13; i1040sse (2025) pp.1-5; Pub 334 (2025) pp.45-47";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_person_se(g, "taxpayer")?;
    register_person_se(g, "spouse")?;

    // Aggregate self-employment tax (Schedule 2 line 4)
    money(
        g,
        "us.schse.l12",
        "Total self-employment tax",
        "us.schse.taxpayer.l12 + (if MFJ) us.schse.spouse.l12",
        C,
        &[
            "us.filing_status",
            "us.schse.taxpayer.l12",
            "us.schse.spouse.l12",
        ],
        |c| {
            let taxpayer = c.get_money("us.schse.taxpayer.l12");
            let spouse = if status(c) == FilingStatus::Mfj {
                c.get_money("us.schse.spouse.l12")
            } else {
                Money::ZERO
            };
            taxpayer + spouse
        },
    )?;

    // Aggregate deduction for one-half of self-employment tax (Schedule 1 line 15)
    money(
        g,
        "us.schse.l13",
        "Total deductible part of self-employment tax",
        "us.schse.taxpayer.l13 + (if MFJ) us.schse.spouse.l13",
        C,
        &[
            "us.filing_status",
            "us.schse.taxpayer.l13",
            "us.schse.spouse.l13",
        ],
        |c| {
            let taxpayer = c.get_money("us.schse.taxpayer.l13");
            let spouse = if status(c) == FilingStatus::Mfj {
                c.get_money("us.schse.spouse.l13")
            } else {
                Money::ZERO
            };
            taxpayer + spouse
        },
    )?;

    // Aggregate net SE earnings (Form 8959 line 8)
    money(
        g,
        "us.schse.l6",
        "Total net self-employment earnings for Additional Medicare Tax",
        "us.schse.taxpayer.l6 + (if MFJ) us.schse.spouse.l6",
        C,
        &[
            "us.filing_status",
            "us.schse.taxpayer.l6",
            "us.schse.spouse.l6",
        ],
        |c| {
            let taxpayer = c.get_money("us.schse.taxpayer.l6");
            let spouse = if status(c) == FilingStatus::Mfj {
                c.get_money("us.schse.spouse.l6")
            } else {
                Money::ZERO
            };
            taxpayer + spouse
        },
    )?;

    Ok(())
}

fn register_person_se(g: &mut Graph, person: &str) -> Result<(), GraphError> {
    let p = format!("us.schse.{person}");

    // Unsupported exemptions/methods check
    node(
        g,
        &format!("{p}.unsupported_check"),
        "Schedule SE unsupported options check",
        "Optional methods, ministerial exemptions and church employee income unsupported",
        C,
        &[
            &format!("us.{person}.se.optional_method"),
            &format!("us.{person}.se.exempt_4361_4029"),
            &format!("us.{person}.se.church_employee_income"),
        ],
        {
            let person = person.to_string();
            move |c| {
                if c.get_bool(&format!("us.{person}.se.optional_method")) {
                    unsupported(c, &format!("us.{person}.se.optional_method"), C);
                }
                if c.get_bool(&format!("us.{person}.se.exempt_4361_4029")) {
                    unsupported(c, &format!("us.{person}.se.exempt_4361_4029"), C);
                }
                if !c
                    .get_money(&format!("us.{person}.se.church_employee_income"))
                    .is_zero()
                {
                    unsupported(c, &format!("us.{person}.se.church_employee_income"), C);
                }
                Value::Bool(true)
            }
        },
    )?;

    // Line 2: Net profit or loss from Schedule C plus Form 1065 Box 14A K-1 SE earnings
    let k1_se_id = format!("us.k1.se_earnings.{person}");
    money(
        g,
        &format!("{p}.l2"),
        "Net profit or loss from Schedule C and Schedule K-1",
        "Sum of Schedule C net profits/losses plus Form 1065 Box 14A SE earnings owned by this person",
        C,
        &[
            "us.schc.0.l31",
            "us.schc.1.l31",
            "us.schc.2.l31",
            "us.schc.3.l31",
            "us.schc.4.l31",
            "us.schc.0.owner",
            "us.schc.1.owner",
            "us.schc.2.owner",
            "us.schc.3.owner",
            "us.schc.4.owner",
            &k1_se_id,
        ],
        {
            let person = person.to_string();
            let k1_se_id = k1_se_id.clone();
            move |c| {
                let mut sum = c.get_money(&k1_se_id);
                for n in 0..5 {
                    let owner = c
                        .get_str(&format!("us.schc.{n}.owner"))
                        .unwrap_or("taxpayer");
                    if owner == person {
                        sum += c.get_money(&format!("us.schc.{n}.l31"));
                    }
                }
                sum
            }
        },
    )?;

    // Line 3: Combine lines 1a, 1b, and 2
    money(
        g,
        &format!("{p}.l3"),
        "Combined SE earnings",
        "Line 2 (nonfarm SE income)",
        C,
        &[&format!("{p}.l2")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.l2"))
        },
    )?;

    // Line 4a: Multiply line 3 by 92.35% if > 0
    money(
        g,
        &format!("{p}.l4a"),
        "Net earnings after 92.35% factor",
        "if line 3 > 0: line 3 * 92.35% else line 3",
        C,
        &[&format!("{p}.l3")],
        {
            let p = p.clone();
            move |c| {
                let l3 = c.get_money(&format!("{p}.l3"));
                if l3 > Money::ZERO {
                    let factor = Params::load().self_employment.net_earnings_factor;
                    l3.mul_rate(factor)
                } else {
                    l3
                }
            }
        },
    )?;

    // Line 4c: Combine 4a and 4b
    money(
        g,
        &format!("{p}.l4c"),
        "Combined net earnings",
        "Line 4a (optional methods unsupported)",
        C,
        &[&format!("{p}.l4a")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.l4a"))
        },
    )?;

    // Line 6: Add lines 4c and 5b
    money(
        g,
        &format!("{p}.l6"),
        "Net self-employment earnings",
        "Line 4c if >= $400 else 0",
        C,
        &[&format!("{p}.l4c")],
        {
            let p = p.clone();
            move |c| {
                let l4c = c.get_money(&format!("{p}.l4c"));
                let min_earnings = Params::load().self_employment.min_net_earnings; // $400
                if l4c < min_earnings { Money::ZERO } else { l4c }
            }
        },
    )?;

    // Line 7: SS wage base ($176,100)
    money(
        g,
        &format!("{p}.l7"),
        "Maximum social security wage base",
        "Params.self_employment.ss_wage_base",
        C,
        &[],
        |_| Params::load().self_employment.ss_wage_base,
    )?;

    // Line 8a: W-2 Social Security wages and tips for this person
    money(
        g,
        &format!("{p}.l8a"),
        "Total W-2 social security wages and tips",
        "W-2 boxes 3 and 7 for this person",
        C,
        &["us.w2.*.box3", "us.w2.*.box7", "us.w2.*.owner"],
        {
            let person = person.to_string();
            move |c| {
                let mut sum = Money::ZERO;
                for (id, val) in c.query("us.w2.*.box3") {
                    let prefix = id.trim_end_matches("box3");
                    let owner = c.get_str(&format!("{prefix}owner")).unwrap_or("taxpayer");
                    if owner == person {
                        sum += val.as_money().unwrap_or(Money::ZERO);
                    }
                }
                for (id, val) in c.query("us.w2.*.box7") {
                    let prefix = id.trim_end_matches("box7");
                    let owner = c.get_str(&format!("{prefix}owner")).unwrap_or("taxpayer");
                    if owner == person {
                        sum += val.as_money().unwrap_or(Money::ZERO);
                    }
                }
                sum
            }
        },
    )?;

    // Line 9: Subtract line 8a from line 7
    money(
        g,
        &format!("{p}.l9"),
        "Remaining social security wage base",
        "max(0, Line 7 - Line 8a)",
        C,
        &[&format!("{p}.l7"), &format!("{p}.l8a")],
        {
            let p = p.clone();
            move |c| {
                let l7 = c.get_money(&format!("{p}.l7"));
                let l8a = c.get_money(&format!("{p}.l8a"));
                (l7 - l8a).non_negative()
            }
        },
    )?;

    // Line 10: Social security tax (12.4%)
    money(
        g,
        &format!("{p}.l10"),
        "Social security self-employment tax",
        "min(line 6, line 9) * 12.4%",
        C,
        &[
            &format!("{p}.l6"),
            &format!("{p}.l7"),
            &format!("{p}.l8a"),
            &format!("{p}.l9"),
        ],
        {
            let p = p.clone();
            move |c| {
                let l6 = c.get_money(&format!("{p}.l6"));
                if l6.is_zero() {
                    return Money::ZERO;
                }
                let l7 = c.get_money(&format!("{p}.l7"));
                let l8a = c.get_money(&format!("{p}.l8a"));
                if l8a >= l7 {
                    return Money::ZERO;
                }
                let l9 = c.get_money(&format!("{p}.l9"));
                let ss_rate = Params::load().self_employment.ss_rate; // 12.4%
                l6.min(l9).mul_rate(ss_rate)
            }
        },
    )?;

    // Line 11: Medicare tax (2.9%)
    money(
        g,
        &format!("{p}.l11"),
        "Medicare self-employment tax",
        "line 6 * 2.9%",
        C,
        &[&format!("{p}.l6")],
        {
            let p = p.clone();
            move |c| {
                let l6 = c.get_money(&format!("{p}.l6"));
                if l6.is_zero() {
                    return Money::ZERO;
                }
                let med_rate = Params::load().self_employment.medicare_rate; // 2.9%
                l6.mul_rate(med_rate)
            }
        },
    )?;

    // Line 12: Total self-employment tax (line 10 + line 11)
    money(
        g,
        &format!("{p}.l12"),
        "Self-employment tax",
        "Line 10 + Line 11",
        C,
        &[&format!("{p}.l10"), &format!("{p}.l11")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.l10")) + c.get_money(&format!("{p}.l11"))
        },
    )?;

    // Line 13: Deduction for one-half of self-employment tax (line 12 * 50%)
    money(
        g,
        &format!("{p}.l13"),
        "Deduction for one-half of self-employment tax",
        "Line 12 * 50%",
        C,
        &[&format!("{p}.l12")],
        {
            let p = p.clone();
            move |c| {
                let l12 = c.get_money(&format!("{p}.l12"));
                l12.mul_rate(Params::load().self_employment.deduction_rate)
            }
        },
    )?;

    Ok(())
}
