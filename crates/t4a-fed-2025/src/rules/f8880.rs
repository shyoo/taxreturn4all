//! Form 8880 (2025), including the instructions printed on page 2.
use super::*;
const C: &str = "irs.f8880.2025 pp.1-2, lines 1-12 and Credit Limit Worksheet";
const W: &str = "irs.f8880.2025 p.2 line 2; irs.iw2w3.2025 pp.19-22, box 12 codes";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (person, other, col) in [("taxpayer", "spouse", "a"), ("spouse", "taxpayer", "b")] {
        let p = |s: &str| format!("us.{person}.{s}");
        let l = |n: u8| format!("us.f8880.l{n}.{col}");
        let trad = format!("us.ira.{person}.valid_contributions");
        let roth = format!("us.ira.{person}.roth_contributions");
        let able = p("able_contrib_2025");
        let mut deps = vec![
            trad.clone(),
            roth.clone(),
            able.clone(),
            "us.filing_status".into(),
        ];
        deps.push(p("able_designated_beneficiary_confirmed"));
        money(
            g,
            &l(1),
            "IRA and ABLE contributions",
            "Permitted traditional IRA contributions + Roth contribution ledger + confirmed beneficiary ABLE contributions",
            C,
            &deps.iter().map(String::as_str).collect::<Vec<_>>(),
            move |c| {
                if person == "spouse" && status(c) != FilingStatus::Mfj {
                    return Money::ZERO;
                }
                let a = c.get_money(&able);
                if !a.is_zero()
                    && !c.get_bool(&format!(
                        "us.{person}.able_designated_beneficiary_confirmed"
                    ))
                {
                    unsupported(c, &able, C);
                    return c.get_money(&trad) + c.get_money(&roth);
                }
                c.get_money(&trad) + c.get_money(&roth) + a
            },
        )?;
        let voluntary = p("voluntary_employee_contrib");
        let c18 = p("c18d_contrib");
        let mut deps = vec![
            voluntary.clone(),
            c18.clone(),
            "us.filing_status".into(),
            "us.w2.*.owner".into(),
        ];
        for slot in ["a", "b", "c", "d"] {
            for field in ["code", "amount", "year", "saver_eligible_amount"] {
                deps.push(format!("us.w2.*.box12{slot}.{field}"));
            }
        }
        money(
            g,
            &l(2),
            "Qualified employer plan contributions",
            "Owned W-2 D/E/F/H/S/AA/BB/EE deferrals + verified governmental employee G portion + additional voluntary contributions",
            W,
            &deps.iter().map(String::as_str).collect::<Vec<_>>(),
            move |c| {
                if person == "spouse" && status(c) != FilingStatus::Mfj {
                    return Money::ZERO;
                }
                let mut total = c.get_money(&voluntary) + c.get_money(&c18);
                for slot in ["a", "b", "c", "d"] {
                    for (id, value) in c.query(&format!("us.w2.*.box12{slot}.code")) {
                        let prefix = id.trim_end_matches(".code");
                        let doc = prefix.rsplit_once('.').unwrap().0;
                        if c.get_str(&format!("{doc}.owner")).unwrap_or("taxpayer") != person {
                            continue;
                        }
                        let code = value.as_str().unwrap_or("");
                        if !matches!(code, "D" | "E" | "F" | "G" | "H" | "S" | "AA" | "BB" | "EE") {
                            continue;
                        }
                        let year = c.get(&format!("{prefix}.year"));
                        if !year.is_absent() {
                            unsupported(c, &format!("{prefix}.year"), W);
                            continue;
                        }
                        let amount = c.get_money(&format!("{prefix}.amount"));
                        if code == "G" {
                            let selected = format!("{prefix}.saver_eligible_amount");
                            if c.get(&selected).is_absent() {
                                unsupported(c, &selected, W);
                            }
                            let eligible = c.get_money(&selected);
                            if eligible < Money::ZERO || eligible > amount {
                                c.emit_error("Eligible governmental employee deferrals must be between zero and W-2 code G amount",vec![selected],Some(W.into()));
                            }
                            total += eligible.non_negative().min(amount);
                        } else {
                            total += amount;
                        }
                    }
                }
                total
            },
        )?;
        sum(g, &l(3), "Total contributions", C, &[&l(1), &l(2)])?;
        let own = p("saver_distributions");
        let theirs = format!("us.{other}.saver_distributions");
        let nonjoint = format!("us.{other}.saver_distributions_non_joint_years");
        money(
            g,
            &l(4),
            "Look-back distributions",
            "Own distributions plus joint-year spouse distributions (after 2022 through filing due date including extensions)",
            C,
            &[
                &own.clone(),
                &theirs.clone(),
                &nonjoint.clone(),
                "us.filing_status",
            ],
            move |c| {
                if person == "spouse" && status(c) != FilingStatus::Mfj {
                    return Money::ZERO;
                }
                let own_amount = c.get_money(&own);
                if status(c) != FilingStatus::Mfj {
                    return own_amount;
                }
                if c.get_money(&nonjoint) > c.get_money(&theirs)
                    || c.get_money(&nonjoint) < Money::ZERO
                {
                    c.emit_error("Non-joint-year distributions must be within the spouse's total distributions", vec![nonjoint.clone()],Some(C.into()));
                }
                own_amount + (c.get_money(&theirs) - c.get_money(&nonjoint)).non_negative()
            },
        )?;
        difference(g, &l(5), "Net contributions", C, &l(3), &l(4))?;
        let dob = p("dob");
        let dependent = p("claimed_as_dependent");
        let student = p("is_student_5_months");
        let net = l(5);
        money(
            g,
            &l(6),
            "Eligible capped contributions",
            "If contributor eligible, min(line 5, annual contribution cap); else zero",
            C,
            &[
                &net.clone(),
                &dob.clone(),
                &dependent.clone(),
                &student.clone(),
                "us.filing_status",
            ],
            move |c| {
                let amount = c.get_money(&net);
                if amount <= Money::ZERO || (person == "spouse" && status(c) != FilingStatus::Mfj) {
                    return Money::ZERO;
                }
                if c.get_bool(&dependent) || c.get_bool(&student) {
                    return Money::ZERO;
                }
                let Some(birth) = c.get_date(&dob) else {
                    c.emit_error(
                        "Date of birth required for saver's credit",
                        vec![dob.clone()],
                        Some(C.into()),
                    );
                    return Money::ZERO;
                };
                let params = &Params::load().savers_credit;
                if birth
                    > params
                        .latest_birth_date
                        .parse()
                        .expect("saver birth cutoff")
                {
                    return Money::ZERO;
                }
                amount.min(params.max_contribution)
            },
        )?;
    }
    sum(
        g,
        "us.f8880.l7",
        "Total eligible contributions",
        C,
        &["us.f8880.l6.a", "us.f8880.l6.b"],
    )?;
    money(
        g,
        "us.f8880.l8",
        "Saver adjusted gross income",
        "1040 line 11a; foreign and territory adjustments unsupported",
        C,
        &["us.f1040.l11a", "us.f8880.has_foreign_agi_adjustment"],
        |c| {
            if c.get_bool("us.f8880.has_foreign_agi_adjustment") {
                unsupported(c, "us.f8880.has_foreign_agi_adjustment", C);
            }
            c.get_money("us.f1040.l11a")
        },
    )?;
    node(
        g,
        "us.f8880.l9",
        "Saver credit rate",
        "Printed line 9 table, inclusive upper thresholds",
        C,
        &["us.f8880.l8", "us.filing_status"],
        |c| {
            let p = &Params::load().savers_credit;
            let agi = c.get_money("us.f8880.l8");
            let s = status(c);
            Value::Rate(if agi <= *p.half_limit.get(s) {
                p.half_rate
            } else if agi <= *p.fifth_limit.get(s) {
                p.fifth_rate
            } else if agi <= *p.tenth_limit.get(s) {
                p.tenth_rate
            } else {
                Rate::new(0, 1)
            })
        },
    )?;
    money(
        g,
        "us.f8880.l10",
        "Tentative saver credit",
        "Line 7 times line 9",
        C,
        &["us.f8880.l7", "us.f8880.l9"],
        |c| {
            c.get_money("us.f8880.l7")
                .mul_rate(c.get("us.f8880.l9").as_rate().unwrap_or(Rate::new(0, 1)))
        },
    )?;
    sum(
        g,
        "us.f8880.ws.cl.l1",
        "Tax before credits",
        C,
        &["us.f1040.l18"],
    )?;
    sum(
        g,
        "us.f8880.ws.cl.l2",
        "Prior credits",
        C,
        &[
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l3",
            "us.sch3.l6d",
            "us.sch3.l6l",
        ],
    )?;
    difference(
        g,
        "us.f8880.ws.cl.l3",
        "Available tax liability",
        C,
        "us.f8880.ws.cl.l1",
        "us.f8880.ws.cl.l2",
    )?;
    sum(g, "us.f8880.l11", "Credit limit", C, &["us.f8880.ws.cl.l3"])?;
    minimum(
        g,
        "us.f8880.l12",
        "Retirement savings credit",
        C,
        "us.f8880.l10",
        "us.f8880.l11",
    )
}
