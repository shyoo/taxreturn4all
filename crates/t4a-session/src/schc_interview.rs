//! Plain-English Schedule C (`us.schc.*` / `us.f7206.*`) interview question enrichment.
//!
//! Applied in `t4a-session` after federal rule registration so both immutable TY2025
//! (`t4a-fed-2025`) and mutable TY2026 (`t4a-fed-2026`) returns present human-readable,
//! properly typed Schedule C questions (owner, business activity/NAICS code, income,
//! Part II expenses, home office, Form 7206 health insurance, and compliance checks)
//! instead of raw auto-generated `Schedule C 0 exp l19` money inputs.

use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind};

const SCHC_CITE: &str = "Schedule C (Form 1040) instructions";
const F7206_CITE: &str = "Form 7206 (Self-Employed Health Insurance Deduction)";

pub(crate) const QBI_F8995A_ZERO_CONFIRMED_FACT: &str = "us.qbi.f8995a_zero_deduction_confirmed";

/// Enriches Schedule C (`us.schc.0..5.*` and `us.f7206.0..5.*`) question definitions in place.
pub(crate) fn enrich_schedule_c_questions(interview: &mut InterviewRegistry, tax_year: u32) {
    let business_limit = interview
        .groups()
        .iter()
        .find(|g| g.kind == "us.schc")
        .map_or(5, |g| g.max);

    for i in 0..business_limit {
        let p = format!("us.schc.{i}");
        let f7206 = format!("us.f7206.{i}");

        // 1. Business details & owner (Schedule C Header Lines A–D)
        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.owner"),
                QuestionKind::Choice,
                "federal",
                "Business owner (Belongs to)",
            )
            .with_choices(vec![
                Choice {
                    value: "taxpayer".into(),
                    label: "You (Taxpayer)".into(),
                },
                Choice {
                    value: "spouse".into(),
                    label: "Spouse".into(),
                },
            ])
            .with_help(
                "Choose who owns and operates this sole proprietorship. On a joint return, this assigns the Schedule C profit to the right person's Schedule SE (self-employment tax).",
            )
            .with_citation("Schedule C (Form 1040), Name of proprietor; Schedule SE")
            .with_order(10),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.l0.business.activity"),
                QuestionKind::Text,
                "federal",
                "Type of business or profession (Line A)",
            )
            .with_help(
                "Describe the main service or product (for example, Private music instruction, Software consulting, or Graphic design). Prints on Schedule C Line A.",
            )
            .with_citation("Schedule C (Form 1040), Line A")
            .with_order(20),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.business_name"),
                QuestionKind::Text,
                "federal",
                "Business name (Line C, optional)",
            )
            .with_help(
                "Enter a separate business name if you use one; leave blank if operating under your own name.",
            )
            .with_citation("Schedule C (Form 1040), Line C")
            .with_order(30),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.l0.business.code"),
                QuestionKind::Text,
                "federal",
                "Principal business code (Line B, 6-digit NAICS)",
            )
            .with_help(
                "Optional 6-digit IRS business code from Schedule C instructions (for example, 611000 for educational services / private music instruction, 541511 for software consulting).",
            )
            .with_citation("Schedule C (Form 1040), Line B")
            .with_order(40),
        );

        // 2. Income (Schedule C Part I)
        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.gross_receipts"),
                QuestionKind::Money,
                "federal",
                "Gross receipts, tuition, or sales not on a 1099 (Line 1)",
            )
            .with_help(
                "Total business income received directly (cash, checks, Zelle/Venmo, student tuition, client invoices) that is NOT already entered on a Form 1099-NEC or 1099-K in Tax Documents.",
            )
            .with_citation("Schedule C (Form 1040), Part I, Line 1")
            .with_order(100),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.returns_and_allowances"),
                QuestionKind::Money,
                "federal",
                "Returns, refunds, and allowances (Line 2)",
            )
            .with_help("Refunds or credits given back to customers or students.")
            .with_citation("Schedule C (Form 1040), Part I, Line 2")
            .with_order(110),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.other_income"),
                QuestionKind::Money,
                "federal",
                "Other business income (Line 6)",
            )
            .with_help("Any other business income not reported in Line 1 (for example, recovered bad debts).")
            .with_citation("Schedule C (Form 1040), Part I, Line 6")
            .with_order(120),
        );

        // 3. Common business expenses (Schedule C Part II)
        let common_expenses: &[(&str, &str, &str, &str, u32)] = &[
            (
                "exp.l22",
                "Supplies, textbooks & teaching materials (Line 22)",
                "Consumable supplies, textbooks, sheet music, teaching materials, and small tools or accessories used in your work.",
                "Schedule C (Form 1040), Part II, Line 22",
                200,
            ),
            (
                "exp.l18",
                "Office expense & software (Line 18)",
                "Office supplies, postage, scheduling/accounting software, and small office equipment.",
                "Schedule C (Form 1040), Part II, Line 18",
                210,
            ),
            (
                "exp.l8",
                "Advertising & marketing (Line 8)",
                "Website hosting, online ads, flyers, business cards, and promotional costs.",
                "Schedule C (Form 1040), Part II, Line 8",
                220,
            ),
            (
                "exp.l21",
                "Repairs & equipment maintenance (Line 21)",
                "Routine repairs and servicing for business equipment (for example, piano tuning or instrument repairs).",
                "Schedule C (Form 1040), Part II, Line 21",
                230,
            ),
            (
                "exp.l20a",
                "Rent or lease — vehicles, machinery & equipment (Line 20a)",
                "Rental or lease payments for instruments, audio gear, machinery, or business vehicles.",
                "Schedule C (Form 1040), Part II, Line 20a",
                240,
            ),
            (
                "exp.l20b",
                "Rent or lease — studio or office space (Line 20b)",
                "Rent paid for a teaching studio, rehearsal space, or commercial office (do not include home office here).",
                "Schedule C (Form 1040), Part II, Line 20b",
                250,
            ),
            (
                "exp.l17",
                "Legal & professional services (Line 17)",
                "Fees paid to accountants, tax preparers (business portion), attorneys, or consultants.",
                "Schedule C (Form 1040), Part II, Line 17",
                260,
            ),
            (
                "exp.l15",
                "Business insurance (Line 15)",
                "Business liability or equipment insurance (do not include personal health insurance here).",
                "Schedule C (Form 1040), Part II, Line 15",
                270,
            ),
            (
                "exp.l25",
                "Utilities (Line 25)",
                "Business phone, internet, or utility bills for a separate business location.",
                "Schedule C (Form 1040), Part II, Line 25",
                280,
            ),
            (
                "exp.l24a",
                "Business travel (Line 24a)",
                "Airfare, lodging, and transit for overnight business trips away from home.",
                "Schedule C (Form 1040), Part II, Line 24a",
                290,
            ),
            (
                "meals_actual",
                "Business meals — total spent (Line 24b, 50% deductible)",
                "Enter 100% of qualifying business meal costs; Tax Return 4 All automatically deducts 50% on Line 24b.",
                "Schedule C (Form 1040), Part II, Line 24b",
                300,
            ),
            (
                "other_expenses",
                "Other business expenses (Line 27b / Part V)",
                "Ordinary and necessary business expenses that don't fit above (for example, music association dues, continuing education, or payment processing fees).",
                "Schedule C (Form 1040), Part II, Line 27b & Part V",
                310,
            ),
        ];

        for &(suffix, label, help, citation, order) in common_expenses {
            register_schc(
                interview,
                QuestionDef::new(
                    format!("{p}.{suffix}"),
                    QuestionKind::Money,
                    "federal",
                    label,
                )
                .with_help(help)
                .with_citation(citation)
                .with_order(order),
            );
        }

        // 4. Additional / specialized expenses, home office, Form 7206 & compliance
        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.home.method"),
                QuestionKind::Choice,
                "federal",
                "Home office deduction method (Line 30)",
            )
            .with_choices(vec![
                Choice {
                    value: "none".into(),
                    label: "No home office deduction".into(),
                },
                Choice {
                    value: "simplified".into(),
                    label: "Simplified method ($5/sq ft, max 300 sq ft)".into(),
                },
                Choice {
                    value: "form8829".into(),
                    label: "Actual expenses (Form 8829 — unsupported)".into(),
                },
            ])
            .with_help(
                "Choose Simplified method if you use part of your home regularly and exclusively for this business.",
            )
            .with_citation("Schedule C (Form 1040), Line 30")
            .with_order(400),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.home.business_sqft"),
                QuestionKind::Count,
                "federal",
                "Home office square footage (max 300 sq ft)",
            )
            .with_help("Square feet of your home used regularly and exclusively for this business (capped at 300 sq ft under the simplified method).")
            .with_citation("Schedule C (Form 1040), Line 30")
            .with_bounds(Some(0), Some(300))
            .with_order(410),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.car_and_truck_standard_miles"),
                QuestionKind::Count,
                "federal",
                "Business miles driven (standard mileage rate, Line 9)",
            )
            .with_help("Total qualifying business miles driven during the year (multiplied by the IRS standard mileage rate on Line 9).")
            .with_citation("Schedule C (Form 1040), Part II, Line 9")
            .with_bounds(Some(0), None)
            .with_order(420),
        );

        let extra_money_expenses: &[(&str, &str, &str, &str, u32)] = &[
            (
                "exp.l9",
                "Car & truck expenses — direct amount (Line 9)",
                "Enter only if overriding standard mileage with a direct car/truck expense total.",
                "Schedule C (Form 1040), Part II, Line 9",
                430,
            ),
            (
                "exp.l10",
                "Commissions and fees (Line 10)",
                "Commissions or marketplace/referral fees paid to non-employees.",
                "Schedule C (Form 1040), Part II, Line 10",
                440,
            ),
            (
                "exp.l11",
                "Contract labor (Line 11)",
                "Payments to independent contractors or accompanists (not employees).",
                "Schedule C (Form 1040), Part II, Line 11",
                450,
            ),
            (
                "exp.l13",
                "Depreciation & Section 179 (Line 13)",
                "Depreciation or Section 179 expense for major long-lived business equipment (such as a piano or computer).",
                "Schedule C (Form 1040), Part II, Line 13",
                460,
            ),
            (
                "exp.l14",
                "Employee benefit programs (Line 14)",
                "Benefit program contributions for your employees (not yourself).",
                "Schedule C (Form 1040), Part II, Line 14",
                470,
            ),
            (
                "exp.l16a",
                "Mortgage interest — business property (Line 16a)",
                "Mortgage interest paid to banks on real property used in this business.",
                "Schedule C (Form 1040), Part II, Line 16a",
                480,
            ),
            (
                "exp.l16b",
                "Other business interest (Line 16b)",
                "Interest paid on business loans or business credit cards.",
                "Schedule C (Form 1040), Part II, Line 16b",
                490,
            ),
            (
                "exp.l19",
                "Pension and profit-sharing plans (Line 19)",
                "Employer contributions to pension or profit-sharing plans for your employees (not your own SEP/Solo 401(k)).",
                "Schedule C (Form 1040), Part II, Line 19",
                500,
            ),
            (
                "exp.l23",
                "Taxes and licenses (Line 23)",
                "Business licenses, local business taxes, and employer payroll taxes.",
                "Schedule C (Form 1040), Part II, Line 23",
                510,
            ),
            (
                "exp.l26",
                "Wages paid to employees (Line 26)",
                "W-2 wages paid to employees of this business (do not include payments to yourself).",
                "Schedule C (Form 1040), Part II, Line 26",
                520,
            ),
            (
                "cost_of_goods_sold",
                "Cost of goods sold (Line 4)",
                "Direct cost of inventory or merchandise you resold to customers.",
                "Schedule C (Form 1040), Part I, Line 4",
                530,
            ),
            (
                "exp.l12",
                "Depletion (Line 12 — unsupported)",
                "Natural resource depletion (unsupported in Tax Return 4 All; leave blank unless applicable).",
                "Schedule C (Form 1040), Part II, Line 12",
                540,
            ),
            (
                "exp.l27a",
                "Energy efficient commercial buildings deduction (Line 27a — unsupported)",
                "Form 7205 energy deduction (unsupported in Tax Return 4 All; leave blank unless applicable).",
                "Schedule C (Form 1040), Part II, Line 27a",
                550,
            ),
            (
                "cogs_inventory",
                "Inventory-based cost of goods sold (unsupported)",
                "Part III inventory accounting (unsupported in Tax Return 4 All; leave blank unless applicable).",
                "Schedule C (Form 1040), Part III",
                560,
            ),
        ];

        for &(suffix, label, help, citation, order) in extra_money_expenses {
            register_schc(
                interview,
                QuestionDef::new(
                    format!("{p}.{suffix}"),
                    QuestionKind::Money,
                    "federal",
                    label,
                )
                .with_help(help)
                .with_citation(citation)
                .with_order(order),
            );
        }

        // Form 7206 self-employed health insurance tied to this business
        register_schc(
            interview,
            QuestionDef::new(
                format!("{f7206}.health_premiums"),
                QuestionKind::Money,
                "federal",
                "Self-employed health insurance premiums (Form 7206)",
            )
            .with_help("Health insurance premiums paid for yourself and your family under a plan established for this business (only if ineligible for employer-subsidized coverage).")
            .with_citation(F7206_CITE)
            .with_order(570),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{f7206}.ltc_premiums"),
                QuestionKind::Money,
                "federal",
                "Self-employed long-term care insurance premiums (Form 7206)",
            )
            .with_help(
                "Qualifying long-term care insurance premiums associated with this business.",
            )
            .with_citation(F7206_CITE)
            .with_order(580),
        );

        // Compliance / accounting questions
        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.accounting_method"),
                QuestionKind::Choice,
                "federal",
                "Accounting method (Line F)",
            )
            .with_choices(vec![
                Choice {
                    value: "cash".into(),
                    label: "Cash (most sole proprietors)".into(),
                },
                Choice {
                    value: "accrual".into(),
                    label: "Accrual (unsupported)".into(),
                },
                Choice {
                    value: "other".into(),
                    label: "Other (unsupported)".into(),
                },
            ])
            .with_help("Most individual freelancers and private instructors use the Cash method (report income when received and expenses when paid).")
            .with_citation("Schedule C (Form 1040), Line F")
            .with_order(600),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.materially_participated"),
                QuestionKind::Bool,
                "federal",
                "Did you materially participate in this business? (Line G)",
            )
            .with_help("Answer Yes if you actively ran or worked in this business on a regular, continuous, and substantial basis.")
            .with_citation("Schedule C (Form 1040), Line G")
            .with_order(610),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.at_risk_all"),
                QuestionKind::Bool,
                "federal",
                "Is all investment in this business at risk? (Line 32a)",
            )
            .with_help("Only needed if the business has a net loss. Answer Yes if all amounts invested are personally at risk.")
            .with_citation("Schedule C (Form 1040), Line 32a")
            .with_order(620),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.started_or_acquired"),
                QuestionKind::Bool,
                "federal",
                "Did you start or acquire this business during 2025? (Line H)",
            )
            .with_help("Check Yes if this is the first year you started or acquired this business.")
            .with_citation("Schedule C (Form 1040), Line H")
            .with_order(622),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.made_1099_payments"),
                QuestionKind::Bool,
                "federal",
                "Did you make any payments in 2025 that would require you to file Form(s) 1099? (Line I)",
            )
            .with_help("For example, payments of $600 or more to an unincorporated contractor for services.")
            .with_citation("Schedule C (Form 1040), Line I")
            .with_order(624),
        );

        register_schc(
            interview,
            QuestionDef::new(
                format!("{p}.filed_1099"),
                QuestionKind::Bool,
                "federal",
                "If Yes to Line I, did you or will you file required Form(s) 1099? (Line J)",
            )
            .with_help("Only answer if you answered Yes to Line I.")
            .with_citation("Schedule C (Form 1040), Line J")
            .with_order(626),
        );

        // Additional optional Schedule C / QBI / SEHI fields (only enrich if registered in the graph)
        let extra_schc_fields: &[(&str, &str, &str, &str, u32)] = &[
            (
                "qbi_adjustments",
                "QBI deduction adjustments (Form 8995)",
                "Optional adjustment to qualified business income for the Section 199A QBI deduction.",
                "Form 8995 instructions",
                630,
            ),
            (
                "suspended_losses",
                "Prior-year suspended business losses",
                "Prior-year passive or at-risk losses carried forward to this business.",
                SCHC_CITE,
                640,
            ),
            (
                "sehi.premiums",
                "Self-employed health insurance premiums (legacy input)",
                "Total medical/dental premiums paid for self-employed health insurance (prefer Form 7206 fields above).",
                F7206_CITE,
                650,
            ),
            (
                "sehi.ltc_deductible",
                "Deductible long-term care insurance premiums (legacy input)",
                "Age-limited deductible portion of qualified long-term care insurance premiums.",
                F7206_CITE,
                660,
            ),
            (
                "sehi.retirement_plan_deduction",
                "Self-employed retirement plan deduction (SEP/SIMPLE/Solo 401(k))",
                "Employer contribution to a SEP-IRA, SIMPLE IRA, or Solo 401(k) tied to this business (reduces SEHI net profit limit).",
                F7206_CITE,
                670,
            ),
        ];
        for &(suffix, label, help, cite, order) in extra_schc_fields {
            let fact = format!("{p}.{suffix}");
            if interview.get_question_mut(&fact).is_some() {
                register_schc(
                    interview,
                    QuestionDef::new(fact, QuestionKind::Money, "federal", label)
                        .with_help(help)
                        .with_citation(cite)
                        .with_order(order),
                );
            }
        }

        // Nested business vehicles (Schedule C Part IV / Line 9 standard mileage)
        let vehicle_limit = interview
            .groups()
            .iter()
            .find(|g| g.kind == "us.schc.vehicle")
            .map_or(1, |g| g.max);
        for v in 0..vehicle_limit {
            let vp = format!("{p}.vehicle.{v}");
            if interview
                .get_question_mut(&format!("{vp}.miles_business"))
                .is_some()
            {
                register_schc(
                    interview,
                    QuestionDef::new(
                        format!("{vp}.miles_business"),
                        QuestionKind::Count,
                        "federal",
                        "Business miles driven (Part IV, Line 44a)",
                    )
                    .with_bounds(Some(0), None)
                    .with_help("Total miles driven strictly for this business during the tax year (excluding commuting). Multiplied by the IRS standard mileage rate.")
                    .with_citation("Schedule C (Form 1040), Part IV, Line 44a")
                    .with_order(700),
                );
            }
            if interview
                .get_question_mut(&format!("{vp}.parking_tolls"))
                .is_some()
            {
                register_schc(
                    interview,
                    QuestionDef::new(
                        format!("{vp}.parking_tolls"),
                        QuestionKind::Money,
                        "federal",
                        "Parking and tolls (business)",
                    )
                    .with_help("Business-related parking fees and tolls (deductible in addition to the standard mileage rate).")
                    .with_citation("Schedule C (Form 1040), Line 9; IRS Pub. 463")
                    .with_order(710),
                );
            }
            if interview
                .get_question_mut(&format!("{vp}.used_actual_first_year"))
                .is_some()
            {
                register_schc(
                    interview,
                    QuestionDef::new(
                        format!("{vp}.used_actual_first_year"),
                        QuestionKind::Bool,
                        "federal",
                        "Did you use actual expenses in the first year this vehicle was placed in service?",
                    )
                    .with_help("IRS rules require using the standard mileage rate in the first year a vehicle is available for business to continue using standard mileage in later years.")
                    .with_citation("IRS Pub. 463, Standard Mileage Rate")
                    .with_order(720),
                );
            }
        }

        // Mark duplicate internal/legacy alias facts as advanced so the guided Schedule C form
        // stays clean while keeping them valid if loaded from legacy saves or scenarios.
        let legacy_aliases: &[(&str, QuestionKind, &str)] = &[
            (
                "other_receipts",
                QuestionKind::Money,
                "Other gross receipts (alias for Line 1)",
            ),
            (
                "returns_allowances",
                QuestionKind::Money,
                "Returns and allowances (alias for Line 2)",
            ),
            (
                "cogs_entered",
                QuestionKind::Money,
                "Cost of goods sold (alias for Line 4)",
            ),
            (
                "depreciation_no_4562",
                QuestionKind::Money,
                "Depreciation without Form 4562 (Line 13)",
            ),
            (
                "depreciation_without_4562",
                QuestionKind::Money,
                "Depreciation without Form 4562 (alias)",
            ),
            (
                "requires_form_4562",
                QuestionKind::Bool,
                "Requires Form 4562",
            ),
            (
                "meals_total",
                QuestionKind::Money,
                "Business meals total (alias for Line 24b)",
            ),
            (
                "exp.l24b",
                QuestionKind::Money,
                "Deductible meals override (Line 24b)",
            ),
            (
                "exp.l27b",
                QuestionKind::Money,
                "Other expenses direct override (Line 27b)",
            ),
            (
                "exp.l30",
                QuestionKind::Money,
                "Home office direct override (Line 30)",
            ),
            (
                "home.sqft",
                QuestionKind::Count,
                "Home office square footage (alias)",
            ),
            (
                "home_office_sqft",
                QuestionKind::Count,
                "Home office square footage (alias)",
            ),
            (
                "home_office_use_simplified",
                QuestionKind::Bool,
                "Use simplified home office method (alias)",
            ),
        ];

        for &(suffix, kind, label) in legacy_aliases {
            let fact = format!("{p}.{suffix}");
            if interview.get_question_mut(&fact).is_some() {
                register_schc(
                    interview,
                    QuestionDef::new(fact, kind, "federal", label)
                        .with_citation(SCHC_CITE)
                        .with_order(900)
                        .with_advanced(true),
                );
            }
        }
        // 5. High-income QBI details (Form 8995-A, Parts I–III & Schedule A)
        register_schc(
            interview,
            QuestionDef::new(
                format!("us.f8995a.biz.{i}.is_sstb"),
                QuestionKind::Bool,
                "federal",
                "Specified service trade or business (SSTB — Form 8995-A)?",
            )
            .with_help(
                "Answer Yes only if this business is a Specified Service Trade or Business (health, law, accounting, consulting, performing arts, athletics, financial services, brokerage, or investing) and your taxable income exceeds the Form 8995 threshold.\nExample: A CPA firm or law practice is an SSTB; a bakery or retail shop is not.",
            )
            .with_citation("Form 8995-A (2025) instructions pp. 2–3, Schedule A; IRC §199A(d)(2)")
            .with_order(810)
            .with_advanced(true),
        );
        register_schc(
            interview,
            QuestionDef::new(
                format!("us.f8995a.biz.{i}.w2_wages"),
                QuestionKind::Money,
                "federal",
                "W-2 employee wages for QBI limit (Form 8995-A Line 4)",
            )
            .with_help(
                "Optional override for W-2 wages paid to employees of this business (defaults to Schedule C Line 26 wages). Leave blank if you have no W-2 employees.",
            )
            .with_citation("Form 8995-A (2025) instructions p. 4, Determining your W-2 wages")
            .with_order(820)
            .with_advanced(true),
        );
        register_schc(
            interview,
            QuestionDef::new(
                format!("us.f8995a.biz.{i}.ubia"),
                QuestionKind::Money,
                "federal",
                "UBIA of qualified depreciable property (Form 8995-A Line 7)",
            )
            .with_help(
                "Unadjusted basis immediately after acquisition (original purchase cost) of depreciable tangible property used in this business whose depreciable period has not ended. Leave blank ($0) if none.",
            )
            .with_citation("Form 8995-A (2025) instructions p. 5, Determining your UBIA")
            .with_order(830)
            .with_advanced(true),
        );
    }

    if tax_year <= 2025 {
        // Legacy compatibility fact for returns saved before real TY2025 Form 8995-A existed.
        interview.register_question(
            QuestionDef::new(
                QBI_F8995A_ZERO_CONFIRMED_FACT,
                QuestionKind::Bool,
                "federal",
                "Legacy QBI $0 confirmation (superseded by Form 8995-A)",
            )
            .with_stage("income")
            .with_topic("self_employment")
            .with_order(999)
            .with_advanced(true)
            .with_condition(|_| false)
            .with_citation("Form 8995-A (2025) instructions pp. 1–7; IRC §199A"),
        );
    }
}

fn register_schc(interview: &mut InterviewRegistry, def: QuestionDef) {
    interview.register_question(
        def.with_stage("income")
            .with_topic("Self-Employment & Freelance (Schedule C)"),
    );
}
