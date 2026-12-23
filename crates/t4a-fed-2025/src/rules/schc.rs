//! Schedule C (Form 1040): Profit or Loss From Business (Sole Proprietorship) — TY2025
use super::*;

const C: &str = "Schedule C (2025) lines 1-31; i1040sc (2025) pp.1-16; Pub 334 (2025) pp.15-47";

/// Part II expense lines entered directly, with the form's line titles (Schedule C (2025) p.1).
const DIRECT_EXPENSE_LINES: [(&str, &str); 20] = [
    ("l8", "Advertising"),
    ("l10", "Commissions and fees"),
    ("l11", "Contract labor"),
    ("l12", "Depletion"),
    ("l14", "Employee benefit programs"),
    ("l15", "Insurance (other than health)"),
    ("l16a", "Interest: mortgage (paid to banks, etc.)"),
    ("l16b", "Interest: other"),
    ("l17", "Legal and professional services"),
    ("l18", "Office expense"),
    ("l19", "Pension and profit-sharing plans"),
    ("l20a", "Rent or lease: vehicles, machinery, and equipment"),
    ("l20b", "Rent or lease: other business property"),
    ("l21", "Repairs and maintenance"),
    ("l22", "Supplies"),
    ("l23", "Taxes and licenses"),
    ("l24a", "Travel"),
    ("l25", "Utilities"),
    ("l26", "Wages (less employment credits)"),
    ("l27a", "Energy efficient commercial buildings deduction"),
];

/// Every line that Schedule C (2025) p.1 line 28 adds: lines 8 through 27b.
const EXPENSE_LINES: [&str; 24] = [
    "l8", "l9", "l10", "l11", "l12", "l13", "l14", "l15", "l16a", "l16b", "l17", "l18", "l19",
    "l20a", "l20b", "l21", "l22", "l23", "l24a", "l24b", "l25", "l26", "l27a", "l27b",
];

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for n in 0..5 {
        register_business(g, n)?;
    }

    // Aggregate Schedule C net profit or (loss) across all businesses
    money(
        g,
        "us.schc.l31",
        "Total Schedule C net profit or loss",
        "us.schc.0.l31 + us.schc.1.l31 + us.schc.2.l31 + us.schc.3.l31 + us.schc.4.l31",
        C,
        &[
            "us.schc.0.l31",
            "us.schc.1.l31",
            "us.schc.2.l31",
            "us.schc.3.l31",
            "us.schc.4.l31",
        ],
        |c| {
            (0..5)
                .map(|n| c.get_money(&format!("us.schc.{n}.l31")))
                .sum()
        },
    )?;

    Ok(())
}

fn register_business(g: &mut Graph, n: usize) -> Result<(), GraphError> {
    let p = format!("us.schc.{n}");

    // Accounting method and material participation checks
    node(
        g,
        &format!("{p}.compliance"),
        "Schedule C eligibility and accounting method check",
        "Cash method and material participation required for supported sole proprietorship",
        C,
        &[
            &format!("{p}.accounting_method"),
            &format!("{p}.materially_participated"),
        ],
        {
            let p = p.clone();
            move |c| {
                if let Some(m) = c.get_str(&format!("{p}.accounting_method")) {
                    if m != "cash" {
                        unsupported(c, &format!("{p}.accounting_method"), C);
                    }
                }
                if let Value::Bool(false) = c.get(&format!("{p}.materially_participated")) {
                    unsupported(c, &format!("{p}.materially_participated"), C);
                }
                Value::Bool(true)
            }
        },
    )?;

    // Line 1: Gross receipts or sales
    money(
        g,
        &format!("{p}.l1"),
        "Gross receipts or sales",
        "1099-NEC + 1099-K (net of non-receipts) + other receipts",
        C,
        &[
            "us.1099-nec.*.box1",
            "us.1099-nec.*.schc",
            "us.1099-k.*.box1a",
            "us.1099-k.*.not_receipts",
            "us.1099-k.*.schc",
            &format!("{p}.other_receipts"),
            &format!("{p}.gross_receipts"),
        ],
        {
            let p = p.clone();
            move |c| {
                let mut total = c.get_money(&format!("{p}.other_receipts"))
                    + c.get_money(&format!("{p}.gross_receipts"));

                // 1099-NEC box 1
                for (id, val) in c.query("us.1099-nec.*.box1") {
                    let prefix = id.trim_end_matches("box1");
                    let assigned_schc = c.get_integer(&format!("{prefix}schc")).max(
                        c.get_str(&format!("{prefix}schc"))
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0),
                    );
                    if assigned_schc as usize == n {
                        total += val.as_money().unwrap_or(Money::ZERO);
                    }
                }

                // 1099-K box 1a minus not_receipts
                for (id, val) in c.query("us.1099-k.*.box1a") {
                    let prefix = id.trim_end_matches("box1a");
                    let assigned_schc = c.get_integer(&format!("{prefix}schc")).max(
                        c.get_str(&format!("{prefix}schc"))
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0),
                    );
                    if assigned_schc as usize == n {
                        let gross = val.as_money().unwrap_or(Money::ZERO);
                        let not_receipts = c.get_money(&format!("{prefix}not_receipts"));
                        total += (gross - not_receipts).non_negative();
                    }
                }

                total
            }
        },
    )?;

    // Line 2: Returns and allowances
    money(
        g,
        &format!("{p}.l2"),
        "Returns and allowances",
        "Returns and allowances",
        C,
        &[
            &format!("{p}.returns_allowances"),
            &format!("{p}.returns_and_allowances"),
        ],
        {
            let p = p.clone();
            move |c| {
                c.get_money(&format!("{p}.returns_allowances"))
                    + c.get_money(&format!("{p}.returns_and_allowances"))
            }
        },
    )?;

    // Line 3: Subtract line 2 from line 1
    money(
        g,
        &format!("{p}.l3"),
        "Gross receipts minus returns",
        "Line 1 - Line 2",
        C,
        &[&format!("{p}.l1"), &format!("{p}.l2")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.l1")) - c.get_money(&format!("{p}.l2"))
        },
    )?;

    // Line 4: Cost of goods sold
    money(
        g,
        &format!("{p}.l4"),
        "Cost of goods sold",
        "Cost of goods sold",
        C,
        &[
            &format!("{p}.cogs_entered"),
            &format!("{p}.cost_of_goods_sold"),
            &format!("{p}.cogs_inventory"),
        ],
        {
            let p = p.clone();
            move |c| {
                if !c.get_money(&format!("{p}.cogs_inventory")).is_zero() {
                    unsupported(c, &format!("{p}.cogs_inventory"), C);
                }
                c.get_money(&format!("{p}.cogs_entered"))
                    + c.get_money(&format!("{p}.cost_of_goods_sold"))
            }
        },
    )?;

    // Line 5: Gross profit (line 3 minus line 4)
    money(
        g,
        &format!("{p}.l5"),
        "Gross profit",
        "Line 3 - Line 4",
        C,
        &[&format!("{p}.l3"), &format!("{p}.l4")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.l3")) - c.get_money(&format!("{p}.l4"))
        },
    )?;

    // Line 6: Other income
    money(
        g,
        &format!("{p}.l6"),
        "Other income",
        "Other income",
        C,
        &[&format!("{p}.other_income")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.other_income"))
        },
    )?;

    // Line 7: Gross income (line 5 plus line 6)
    money(
        g,
        &format!("{p}.l7"),
        "Gross income",
        "Line 5 + Line 6",
        C,
        &[&format!("{p}.l5"), &format!("{p}.l6")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.l5")) + c.get_money(&format!("{p}.l6"))
        },
    )?;

    // Line 9: Car and truck expenses (standard mileage rate + parking/tolls, or direct)
    money(
        g,
        &format!("{p}.l9"),
        "Car and truck expenses",
        "Business miles * 0.70 + parking and tolls",
        C,
        &[
            &format!("{p}.exp.l9"),
            &format!("{p}.vehicle.0.miles_business"),
            &format!("{p}.car_and_truck_standard_miles"),
            &format!("{p}.vehicle.0.parking_tolls"),
            &format!("{p}.vehicle.0.used_actual_first_year"),
        ],
        {
            let p = p.clone();
            move |c| {
                if c.get_bool(&format!("{p}.vehicle.0.used_actual_first_year")) {
                    unsupported(c, &format!("{p}.vehicle.0.used_actual_first_year"), C);
                }
                let entered = c.get_money(&format!("{p}.exp.l9"));
                if !entered.is_zero() {
                    return entered;
                }
                let miles = c
                    .get_integer(&format!("{p}.vehicle.0.miles_business"))
                    .max(c.get_integer(&format!("{p}.car_and_truck_standard_miles")));
                let rate = Params::load().mileage.business; // $0.70
                let miles_money = rate.mul_rate(Rate::new(i128::from(miles), 1));
                let tolls = c.get_money(&format!("{p}.vehicle.0.parking_tolls"));
                miles_money + tolls
            }
        },
    )?;

    // Line 13: Depreciation and section 179 (from Form 4562 or pre-2025 non-listed property without Form 4562)
    money(
        g,
        &format!("{p}.l13"),
        "Depreciation and section 179 expense deduction",
        "Form 4562 Line 22 + depreciation not requiring Form 4562",
        C,
        &[
            &format!("{p}.exp.l13"),
            &format!("{p}.depreciation_no_4562"),
            &format!("{p}.depreciation_without_4562"),
            &format!("{p}.requires_form_4562"),
            &format!("us.f4562.schc.{n}.l22"),
        ],
        {
            let p = p.clone();
            move |c| {
                c.get_money(&format!("{p}.exp.l13"))
                    + c.get_money(&format!("{p}.depreciation_no_4562"))
                    + c.get_money(&format!("{p}.depreciation_without_4562"))
                    + c.get_money(&format!("us.f4562.schc.{n}.l22"))
            }
        },
    )?;

    // Line 24b: Deductible meals (50% of actual)
    money(
        g,
        &format!("{p}.l24b"),
        "Deductible meals",
        "50% of business meals",
        C,
        &[
            &format!("{p}.exp.l24b"),
            &format!("{p}.meals_actual"),
            &format!("{p}.meals_total"),
        ],
        {
            let p = p.clone();
            move |c| {
                let entered = c.get_money(&format!("{p}.exp.l24b"));
                if !entered.is_zero() {
                    return entered;
                }
                let actual = c.get_money(&format!("{p}.meals_actual"))
                    + c.get_money(&format!("{p}.meals_total"));
                actual.mul_rate(Params::load().business_meals.rate)
            }
        },
    )?;

    // Part V Line 48: Total other expenses (including Form 4562 Part VI Line 44 amortization)
    money(
        g,
        &format!("{p}.l48"),
        "Total other expenses (Part V)",
        "Other expenses + Form 4562 Line 44 amortization",
        C,
        &[
            &format!("{p}.other_expenses"),
            &format!("{p}.other_expenses.*.amount"),
            &format!("us.f4562.schc.{n}.l44"),
        ],
        {
            let p = p.clone();
            move |c| {
                c.get_money(&format!("{p}.other_expenses"))
                    + c.sum_money(&format!("{p}.other_expenses.*.amount"))
                    + c.get_money(&format!("us.f4562.schc.{n}.l44"))
            }
        },
    )?;

    // Line 27b: Other expenses
    money(
        g,
        &format!("{p}.l27b"),
        "Other expenses",
        "Other expenses from Part V line 48",
        C,
        &[&format!("{p}.exp.l27b"), &format!("{p}.l48")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.exp.l27b")) + c.get_money(&format!("{p}.l48"))
        },
    )?;

    // Unsupported expense checks: depletion l12, energy efficient l27a
    node(
        g,
        &format!("{p}.unsupported_expenses"),
        "Schedule C unsupported expense check",
        "Depletion and Form 7205 energy deductions unsupported",
        C,
        &[&format!("{p}.exp.l12"), &format!("{p}.exp.l27a")],
        {
            let p = p.clone();
            move |c| {
                if !c.get_money(&format!("{p}.exp.l12")).is_zero() {
                    unsupported(c, &format!("{p}.exp.l12"), C);
                }
                if !c.get_money(&format!("{p}.exp.l27a")).is_zero() {
                    unsupported(c, &format!("{p}.exp.l27a"), C);
                }
                Value::Bool(true)
            }
        },
    )?;

    // Lines 8, 10-12, 14-23, 24a, 25, 26 and 27a are entered amounts that print on their own
    // line of Part II (Schedule C (2025) p.1). Lines 9, 13, 24b and 27b are figured above.
    for (line, title) in DIRECT_EXPENSE_LINES {
        let fact = format!("{p}.exp.{line}");
        money(
            g,
            &format!("{p}.{line}"),
            title,
            "Entered expense",
            C,
            &[&fact.clone()],
            move |c| c.get_money(&fact),
        )?;
    }

    // Line 28: Total expenses before home office
    let expense_lines: Vec<String> = EXPENSE_LINES
        .iter()
        .map(|line| format!("{p}.{line}"))
        .collect();
    let inputs: Vec<&str> = expense_lines.iter().map(String::as_str).collect();
    money(
        g,
        &format!("{p}.l28"),
        "Total expenses before home office",
        "Add lines 8 through 27b",
        C,
        &inputs,
        {
            let expense_lines = expense_lines.clone();
            move |c| expense_lines.iter().map(|id| c.get_money(id)).sum()
        },
    )?;

    // Line 29: Tentative profit or loss (line 7 minus line 28)
    money(
        g,
        &format!("{p}.l29"),
        "Tentative profit or loss",
        "Line 7 - Line 28",
        C,
        &[&format!("{p}.l7"), &format!("{p}.l28")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.l7")) - c.get_money(&format!("{p}.l28"))
        },
    )?;

    // Simplified Home Office Worksheet line 2: allowable square footage
    node(
        g,
        &format!("{p}.ws.sm.l2"),
        "Simplified home office allowable square footage",
        "Average monthly allowable square feet (max 300 per month and average)",
        C,
        &[
            &format!("{p}.home.method"),
            &format!("{p}.home_office_use_simplified"),
            &format!("{p}.home.sqft"),
            &format!("{p}.home.business_sqft"),
            &format!("{p}.home_office_sqft"),
            &format!("{p}.home.monthly_sqft.*"),
        ],
        {
            let p = p.clone();
            move |c| {
                let use_simplified = c.get_bool(&format!("{p}.home_office_use_simplified"))
                    || c.get_str(&format!("{p}.home.method")) == Some("simplified");
                if let Some(method) = c.get_str(&format!("{p}.home.method")) {
                    if method == "form8829" {
                        return Value::Integer(0);
                    }
                    if method != "simplified" && !use_simplified {
                        return Value::Integer(0);
                    }
                } else if !use_simplified
                    && c.get(&format!("{p}.home.sqft")).is_absent()
                    && c.get(&format!("{p}.home.business_sqft")).is_absent()
                    && c.get(&format!("{p}.home_office_sqft")).is_absent()
                    && c.query(&format!("{p}.home.monthly_sqft.*")).is_empty()
                {
                    return Value::Integer(0);
                }

                // Check monthly square footage query
                let monthly = c.query(&format!("{p}.home.monthly_sqft.*"));
                if !monthly.is_empty() {
                    let mut sum_capped = 0i64;
                    for (_, val) in monthly {
                        let sqft = val.as_integer().unwrap_or(0).max(0);
                        sum_capped += sqft.min(300);
                    }
                    let avg = sum_capped / 12;
                    return Value::Integer(avg.min(300));
                }

                let sqft = c
                    .get_integer(&format!("{p}.home.business_sqft"))
                    .max(c.get_integer(&format!("{p}.home.sqft")))
                    .max(c.get_integer(&format!("{p}.home_office_sqft")));
                Value::Integer(sqft.clamp(0, 300))
            }
        },
    )?;

    // Simplified Home Office Worksheet line 3: square feet * $5 rate
    money(
        g,
        &format!("{p}.ws.sm.l3"),
        "Simplified home office gross amount",
        "Allowable sqft * $5 per sqft",
        C,
        &[&format!("{p}.ws.sm.l2")],
        {
            let p = p.clone();
            move |c| {
                let sqft = c.get_integer(&format!("{p}.ws.sm.l2"));
                if sqft <= 0 {
                    return Money::ZERO;
                }
                let rate = Params::load().home_office_simplified.rate_per_sqft;
                rate.mul_rate(Rate::new(i128::from(sqft), 1))
            }
        },
    )?;

    // Line 30: Expenses for business use of home (Form 8829 or simplified method)
    money(
        g,
        &format!("{p}.l30"),
        "Business use of home",
        "Form 8829 line 36, explicit entry, or simplified method (max $1,500 bounded by line 29)",
        C,
        &[
            &format!("{p}.exp.l30"),
            &format!("{p}.home.method"),
            &format!("{p}.l29"),
            &format!("{p}.ws.sm.l2"),
            &format!("us.f8829.for_schc.{n}.l36"),
        ],
        {
            let p = p.clone();
            move |c| {
                if c.get_str(&format!("{p}.home.method"))
                    .is_some_and(|m| m.eq_ignore_ascii_case("form8829"))
                {
                    return c.get_money(&format!("us.f8829.for_schc.{n}.l36"));
                }
                let entered = c.get_money(&format!("{p}.exp.l30"));
                if !entered.is_zero() {
                    return entered;
                }
                let sqft = c.get_integer(&format!("{p}.ws.sm.l2"));
                if sqft <= 0 {
                    return Money::ZERO;
                }
                let rate = Params::load().home_office_simplified.rate_per_sqft; // $5
                let expense = rate.mul_rate(Rate::new(i128::from(sqft), 1));
                let gross_limit = c.get_money(&format!("{p}.l29")).non_negative();
                expense.min(gross_limit)
            }
        },
    )?;

    // Line 31: Net profit or (loss)
    money(
        g,
        &format!("{p}.l31"),
        "Net profit or loss",
        "Line 29 - Line 30",
        C,
        &[
            &format!("{p}.l29"),
            &format!("{p}.l30"),
            &format!("{p}.at_risk_all"),
        ],
        {
            let p = p.clone();
            move |c| {
                let profit = c.get_money(&format!("{p}.l29")) - c.get_money(&format!("{p}.l30"));
                if profit < Money::ZERO {
                    if let Value::Bool(false) = c.get(&format!("{p}.at_risk_all")) {
                        unsupported(c, &format!("{p}.at_risk_all"), C);
                    }
                }
                profit
            }
        },
    )?;

    Ok(())
}
