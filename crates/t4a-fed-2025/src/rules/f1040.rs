use super::*;
const C: &str = "Form 1040 (2025) pp.1-2; i1040 (2025) pp.22-40,60-65";
const C_GROSS_DISTRIBUTIONS: &str = "Form 1040 (2025) p.1 lines 4a-5b; i1040gi (2025) p.27 Lines 4a and 4b, p.28 Fully Taxable Pensions and Annuities";
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "us.f1040.itemizes",
        "Itemized deductions selected",
        "Taxpayer election or Schedule A deductions greater than standard deduction",
        "i1040 (2025) p.34, Line 12e",
        &[
            "us.itemizes_deductions",
            "us.scha.itemize_election",
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "us.scha.l17",
            "us.std_deduction.total",
        ],
        |c| {
            Value::Bool(
                c.get_bool("us.itemizes_deductions")
                    || c.get_bool("us.scha.itemize_election")
                    || (status(c) == FilingStatus::Mfs
                        && c.get_bool("us.spouse.itemizes_separate"))
                    || c.get_money("us.scha.l17") > c.get_money("us.std_deduction.total"),
            )
        },
    )?;
    for (id, label, input) in [
        (
            "us.f1040.l12a.taxpayer",
            "Taxpayer can be claimed as dependent",
            "us.taxpayer.can_be_claimed_as_dependent",
        ),
        (
            "us.f1040.l12c",
            "Dual-status alien",
            "us.taxpayer.is_dual_status",
        ),
        (
            "us.f1040.l12d.taxpayer.age",
            "Taxpayer age 65",
            "us.std_ded.taxpayer_65_or_older",
        ),
        (
            "us.f1040.l12d.taxpayer.blind",
            "Taxpayer is blind",
            "us.taxpayer.is_blind",
        ),
        (
            "us.f1040.l27c",
            "Decline earned income credit",
            "us.eic.opt_out",
        ),
        (
            "us.f1040.l28.decline",
            "Decline additional child tax credit",
            "us.actc.opt_out",
        ),
    ] {
        node(
            g,
            id,
            label,
            "Corresponding taxpayer eligibility/election fact",
            C,
            &[input],
            move |c| Value::Bool(c.get_bool(input)),
        )?;
    }
    for (id, label, input, spouse_mfs_allowed) in [
        (
            "us.f1040.l12a.spouse",
            "Spouse can be claimed as dependent",
            "us.spouse.can_be_claimed_as_dependent",
            false,
        ),
        (
            "us.f1040.l12d.spouse.age",
            "Spouse age 65",
            "us.std_ded.spouse_65_or_older",
            true,
        ),
        (
            "us.f1040.l12d.spouse.blind",
            "Spouse is blind",
            "us.spouse.is_blind",
            true,
        ),
    ] {
        node(
            g,
            id,
            label,
            "Spouse fact when eligible for this filing status",
            C,
            &[
                input,
                "us.filing_status",
                "us.spouse.mfs_no_income_not_dependent",
            ],
            move |c| {
                Value::Bool(
                    c.get_bool(input)
                        && (status(c) == FilingStatus::Mfj
                            || (spouse_mfs_allowed
                                && status(c) == FilingStatus::Mfs
                                && c.get_bool("us.spouse.mfs_no_income_not_dependent"))),
                )
            },
        )?;
    }
    node(
        g,
        "us.f1040.l12b",
        "Spouse itemizes separately",
        "MFS spouse itemizes",
        C,
        &["us.filing_status", "us.spouse.itemizes_separate"],
        |c| {
            Value::Bool(status(c) == FilingStatus::Mfs && c.get_bool("us.spouse.itemizes_separate"))
        },
    )?;
    for (suffix, selected) in [
        ("single", FilingStatus::Single),
        ("mfj", FilingStatus::Mfj),
        ("mfs", FilingStatus::Mfs),
        ("hoh", FilingStatus::Hoh),
        ("qss", FilingStatus::Qss),
    ] {
        node(
            g,
            &format!("us.f1040.l0.filing.{suffix}"),
            "Filing status checkbox",
            "Selected filing status",
            C,
            &["us.filing_status"],
            move |c| Value::Bool(status(c) == selected),
        )?;
    }
    for (line, label, dep) in [
        ("1a", "W-2 wages", "us.w2.*.box1"),
        (
            "1b",
            "Household wages without W-2",
            "us.household_employee_wages",
        ),
        ("1c", "Unreported tips", "us.tips_not_on_w2"),
        (
            "1d",
            "Medicaid waiver payments",
            "us.medicaid_waiver_payments_not_on_w2",
        ),
        ("1h", "Other earned income", "us.other_earned_income"),
        ("8", "Additional income", "us.sch1.l10"),
        ("10", "Adjustments to income", "us.sch1.l26"),
        (
            "11b",
            "Adjusted gross income carried forward",
            "us.f1040.l11a",
        ),
        ("13b", "Additional deductions", "us.sch1a.l38"),
        ("17", "Schedule 2 tax", "us.sch2.l3"),
        ("19", "Child and other dependent credits", "us.sch8812.l14"),
        ("20", "Additional credits", "us.sch3.l8"),
        ("23", "Other taxes", "us.sch2.l21"),
        ("25a", "W-2 income tax withholding", "us.w2.*.box2"),
        ("31", "Other payments and credits", "us.sch3.l15"),
    ] {
        sum(g, &format!("us.f1040.l{line}"), label, C, &[dep])?;
    }
    money(
        g,
        "us.f1040.l26",
        "Estimated payments and prior-year overpayment",
        "us.estimated_payments_made or sum of dated us.estimated_payment.*.amount + prior_overpayment_applied",
        C,
        &[
            "us.estimated_payments_made",
            "us.estimated_payment.**",
            "us.f2210.prior_overpayment_applied",
        ],
        |c| {
            if !c.get("us.estimated_payments_made").is_absent() {
                c.get_money("us.estimated_payments_made")
            } else {
                super::f2210::collect_fed_estimated_payments(c)
            }
        },
    )?;
    for (line, label, deps) in [
        (
            "1e",
            "Taxable dependent care benefits",
            vec!["us.f2441.l26"],
        ),
        ("1f", "Taxable adoption benefits", vec!["us.f8839.l31"]),
        ("1g", "Wages from Form 8919", vec!["us.f8919.l6"]),
        (
            "4b",
            "Taxable IRA distributions",
            vec!["us.f8606.ira_taxable"],
        ),
        (
            "5b",
            "Taxable pensions and annuities",
            vec!["us.pension.taxable"],
        ),
        (
            "6a",
            "Gross Social Security benefits",
            vec!["us.f1040.ws.ssbenefits.l1"],
        ),
        (
            "6b",
            "Taxable Social Security benefits",
            vec!["us.f1040.ws.ssb.l20"],
        ),
        (
            "29",
            "Refundable American opportunity credit",
            vec!["us.f8863.l8"],
        ),
        ("30", "Refundable adoption credit", vec!["us.f8839.l13"]),
    ] {
        if matches!(line, "1e" | "1f" | "4b" | "5b" | "6a" | "6b" | "29" | "30") {
            sum(g, &format!("us.f1040.l{line}"), label, C, &deps)?;
        } else {
            boundary(g, &format!("us.f1040.l{line}"), label, C, &deps)?;
        }
    }
    // Lines 4a and 5a: a fully taxable distribution goes on line 4b or 5b only; "don't make an
    // entry on line 4a" (i1040gi (2025) p.27) or 5a (p.28). The gross amount prints only when
    // part of it is not taxable.
    for (line, label, gross, taxable) in [
        (
            "4a",
            "Gross IRA distributions",
            "us.f8606.ira_gross",
            "us.f8606.ira_taxable",
        ),
        (
            "5a",
            "Gross pensions and annuities",
            "us.pension.gross",
            "us.pension.taxable",
        ),
    ] {
        money(
            g,
            &format!("us.f1040.l{line}"),
            label,
            "Gross distributions unless fully taxable",
            C_GROSS_DISTRIBUTIONS,
            &[gross, taxable],
            move |c| {
                let total = c.get_money(gross);
                if total == c.get_money(taxable) {
                    Money::ZERO
                } else {
                    total
                }
            },
        )?;
    }
    sum(
        g,
        "us.f1040.l1i",
        "Nontaxable combat pay",
        C,
        &["us.nontaxable_combat_pay", "us.documents.combat_pay"],
    )?;
    sum(
        g,
        "us.f1040.l13a",
        "Qualified business income deduction",
        C,
        &["us.f8995.l15"],
    )?;
    sum(
        g,
        "us.f1040.l38",
        "Estimated tax penalty",
        C,
        &["us.f2210.penalty"],
    )?;
    sum(
        g,
        "us.f1040.l1z",
        "Total wages and earned income",
        C,
        &[
            "us.f1040.l1a",
            "us.f1040.l1b",
            "us.f1040.l1c",
            "us.f1040.l1d",
            "us.f1040.l1e",
            "us.f1040.l1f",
            "us.f1040.l1g",
            "us.f1040.l1h",
        ],
    )?;
    for (line, label, deps) in [
        (
            "2a",
            "Tax-exempt interest",
            vec![
                "us.documents.tax_exempt_interest",
                "us.k1.total_tax_exempt_interest",
            ],
        ),
        ("2b", "Taxable interest", vec!["us.schb.l4"]),
        (
            "3a",
            "Qualified dividends",
            vec![
                "us.documents.qualified_dividends",
                "us.k1.total_qualified_dividends",
                "us.f8814.total_l9",
            ],
        ),
        ("3b", "Ordinary dividends", vec!["us.schb.l6"]),
        (
            "25b",
            "1099 income tax withholding",
            vec![
                "us.1099-int.*.box4",
                "us.1099-oid.*.box4",
                "us.documents.ssa_withholding",
                "us.1099-div.*.box4",
                "us.1099-r.*.box4",
                "us.1099-g.*.box4",
                "us.1099-nec.*.box4",
                "us.1099-misc.*.box4",
                "us.1099-b.*.box4",
            ],
        ),
        (
            "25c",
            "Other income tax withholding",
            vec![
                "us.f8959.l24",
                "us.w2g.*.box4",
                "us.other_federal_withholding",
            ],
        ),
    ] {
        sum(g, &format!("us.f1040.l{line}"), label, C, &deps)?;
    }
    money(
        g,
        "us.f1040.l7a",
        "Capital gain or loss",
        "Schedule D line 16 if supplied, capped net loss; otherwise 1099-DIV capital gain distributions",
        C,
        &[
            "us.filing_status",
            "us.schd.l16",
            "us.1099-div.*.box2a",
            "us.f8814.total_l10",
        ],
        |c| {
            if !c.get("us.schd.l16").is_absent() {
                c.get_money("us.schd.l16")
                    .max(-*Params::load().capital_loss.limit.get(status(c)))
            } else {
                c.sum_money("us.1099-div.*.box2a") + c.get_money("us.f8814.total_l10")
            }
        },
    )?;
    node(
        g,
        "us.f1040.l7b.noschd",
        "Schedule D not required",
        "No supplied Schedule D and direct capital gain distributions",
        C,
        &["us.capital.schedule_required", "us.1099-div.*.box2a"],
        |c| {
            Value::Bool(
                !c.get_bool("us.capital.schedule_required")
                    && c.sum_money("us.1099-div.*.box2a") > Money::ZERO,
            )
        },
    )?;
    sum(
        g,
        "us.f1040.l9",
        "Total income",
        C,
        &[
            "us.f1040.l1z",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.l6b",
            "us.f1040.l7a",
            "us.f1040.l8",
        ],
    )?;
    money(
        g,
        "us.f1040.l11a",
        "Adjusted gross income",
        "line 9 - line 10 (may be negative)",
        C,
        &["us.f1040.l9", "us.f1040.l10"],
        |c| c.get_money("us.f1040.l9") - c.get_money("us.f1040.l10"),
    )?;
    money(
        g,
        "us.f1040.l12e",
        "Standard or itemized deductions",
        "Larger deduction unless taxpayer elects itemizing or standard deduction is prohibited",
        C,
        &["us.std_deduction.total", "us.scha.l17", "us.f1040.itemizes"],
        |c| {
            if c.get_bool("us.f1040.itemizes") {
                c.get_money("us.scha.l17")
            } else {
                c.get_money("us.std_deduction.total")
                    .max(c.get_money("us.scha.l17"))
            }
        },
    )?;
    sum(
        g,
        "us.f1040.l14",
        "Total deductions",
        C,
        &["us.f1040.l12e", "us.f1040.l13a", "us.f1040.l13b"],
    )?;
    difference(
        g,
        "us.f1040.l15",
        "Taxable income",
        C,
        "us.f1040.l11b",
        "us.f1040.l14",
    )?;
    money(
        g,
        "us.f1040.l16",
        "Income tax",
        "Form 8615 line 18 when active; else FEITW if Form 2555 filed; else Schedule D/QDCGT/regular tax, plus Form 8814 line 15",
        C,
        &[
            "us.filing_status",
            "us.f1040.l15",
            "us.f1040.ws.qdcgt.l4",
            "us.f1040.ws.qdcgt.l25",
            "us.tax_calc.needs_schd_ws",
            "us.schd.ws.tax.l47",
            "us.f8615.active",
            "us.f8615.l18",
            "us.f8814.total_l15",
            "us.f8814.l12",
            "us.f4972.l30",
            "us.f8978.l14",
            "us.f2555.filed",
            "us.f2555.feiw_tax",
        ],
        |c| {
            for id in ["us.f8814.l12", "us.f4972.l30", "us.f8978.l14"] {
                if !c.get(id).is_absent() {
                    unsupported(c, id, C);
                }
            }
            let base = if c.get_bool("us.f8615.active") {
                c.get_money("us.f8615.l18")
            } else if c.get_bool("us.f2555.filed") {
                c.get_money("us.f2555.feiw_tax")
            } else if c.get_bool("us.tax_calc.needs_schd_ws") {
                c.get_money("us.schd.ws.tax.l47")
            } else if c.get_money("us.f1040.ws.qdcgt.l4") > Money::ZERO {
                c.get_money("us.f1040.ws.qdcgt.l25")
            } else {
                crate::tax_computation::regular_tax(status(c), c.get_money("us.f1040.l15"))
            };
            base + c.get_money("us.f8814.total_l15")
                + c.get_money("us.f8814.l12")
                + c.get_money("us.f4972.l30")
                + c.get_money("us.f8978.l14").non_negative()
        },
    )?;
    for (line, label, deps) in [
        (
            "18",
            "Tax before credits",
            vec!["us.f1040.l16", "us.f1040.l17"],
        ),
        (
            "21",
            "Total nonrefundable credits",
            vec!["us.f1040.l19", "us.f1040.l20"],
        ),
        ("24", "Total tax", vec!["us.f1040.l22", "us.f1040.l23"]),
        (
            "25d",
            "Total withholding",
            vec!["us.f1040.l25a", "us.f1040.l25b", "us.f1040.l25c"],
        ),
        (
            "32",
            "Other payments and refundable credits",
            vec![
                "us.f1040.l27a",
                "us.f1040.l28",
                "us.f1040.l29",
                "us.f1040.l30",
                "us.f1040.l31",
            ],
        ),
        (
            "33",
            "Total payments",
            vec!["us.f1040.l25d", "us.f1040.l26", "us.f1040.l32"],
        ),
    ] {
        sum(g, &format!("us.f1040.l{line}"), label, C, &deps)?;
    }
    for (line, label, a, b) in [
        ("22", "Tax after credits", "us.f1040.l18", "us.f1040.l21"),
        ("34", "Overpayment", "us.f1040.l33", "us.f1040.l24"),
    ] {
        difference(g, &format!("us.f1040.l{line}"), label, C, a, b)?;
    }
    money(
        g,
        "us.f1040.l36",
        "Apply overpayment to next year",
        "Requested nonnegative amount, limited to max(0, Line 34 - Line 38)",
        C,
        &[
            "us.refund.apply_to_estimated_tax",
            "us.f1040.l34",
            "us.f1040.l38",
        ],
        |c| {
            let requested = c.get_money("us.refund.apply_to_estimated_tax");
            let available =
                (c.get_money("us.f1040.l34") - c.get_money("us.f1040.l38")).non_negative();
            if requested.is_negative() || requested > available {
                c.emit_error(
                    "Estimated-tax allocation must be between zero and the overpayment",
                    vec!["us.refund.apply_to_estimated_tax".into()],
                    Some(C.into()),
                );
            }
            requested.non_negative().min(available)
        },
    )?;
    money(
        g,
        "us.f1040.l35a",
        "Refund",
        "max(0, Line 34 - Line 38 - Line 36)",
        C,
        &["us.f1040.l34", "us.f1040.l38", "us.f1040.l36"],
        |c| {
            (c.get_money("us.f1040.l34")
                - c.get_money("us.f1040.l38")
                - c.get_money("us.f1040.l36"))
            .non_negative()
        },
    )?;
    money(
        g,
        "us.f1040.l37",
        "Amount owed",
        "max(0, Line 24 + Line 38 - Line 33)",
        C,
        &["us.f1040.l24", "us.f1040.l38", "us.f1040.l33"],
        |c| {
            (c.get_money("us.f1040.l24") + c.get_money("us.f1040.l38")
                - c.get_money("us.f1040.l33"))
            .non_negative()
        },
    )?;
    sum(
        g,
        "us.f1040.l27a",
        "Earned income credit",
        C,
        &["us.eic.credit"],
    )?;
    money(
        g,
        "us.f1040.l28",
        "Additional child tax credit",
        "Schedule 8812 line 27 unless taxpayer elects out",
        C,
        &["us.sch8812.l27", "us.actc.opt_out"],
        |c| {
            if c.get_bool("us.actc.opt_out") {
                Money::ZERO
            } else {
                c.get_money("us.sch8812.l27")
            }
        },
    )?;
    node(
        g,
        "us.f1040v.l3",
        "Payment enclosed with Form 1040-V",
        "Amount paid by check or money order, independently of the balance owed",
        "Form 1040-V (2025) p.1, Line 3",
        &["us.payment.amount_enclosed"],
        // A payment is the actual amount enclosed, including cents.
        |c| Value::Money(c.get_money("us.payment.amount_enclosed")),
    )?;
    // Detect unimplemented forms even when only a non-transferred line is supplied.
    node(
        g,
        "us.federal.unsupported_inputs",
        "Unimplemented form inputs",
        "Any supplied upstream form fact blocks filing",
        C,
        &[],
        |_c| Value::Bool(true),
    )
}
