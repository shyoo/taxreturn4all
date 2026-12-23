//! Curated TY2026 Federal interview catalog (`t4a-model::InterviewRegistry`).
//!
//! Preserves canonical fact IDs across TY2025/TY2026 while adding TY2026 inputs
//! (Schedule A, Form 2441, Form 8863, split-year Standard Mileage, Schedule E / Form 8582,
//! Form 4562, `us.charity.non_itemizer_cash`, Form 8839, Form 461, Form 8814, Forms 8995-A/8615/2555,
//! Form 8962 / 1095-A, W-2 codes `T`/`TP`/`TT`, and `box14b`)
//! and excluding unsupported forms (Form 8995-A Sch B aggregation, Form 8283 >$500, etc.).

use t4a_graph::Graph;
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, RepeatGroupDef};

struct QuestionSpec<'a> {
    fact: &'a str,
    kind: QuestionKind,
    section: &'a str,
    stage: &'a str,
    topic: &'a str,
    order: u32,
    label: &'a str,
    help: &'a str,
    citation: &'a str,
}

fn add_q(reg: &mut InterviewRegistry, spec: QuestionSpec<'_>) {
    reg.register_question(
        QuestionDef::new(spec.fact, spec.kind, spec.section, spec.label)
            .with_help(spec.help)
            .with_citation(spec.citation)
            .with_stage(spec.stage)
            .with_topic(spec.topic)
            .with_order(spec.order),
    );
}

fn married_cond(g: &Graph) -> bool {
    matches!(
        g.get_value("us.filing_status").as_str(),
        Some("mfj" | "mfs")
    )
}

/// Populates the TY2026 interview sections and questions.
pub fn register_interview(reg: &mut InterviewRegistry) {
    reg.add_section("household", "Filing Status & Household (2026)");
    reg.add_section("income", "Income & Business (2026)");
    reg.add_section("adjustments", "Adjustments & Deductions (2026)");
    reg.add_section("credits", "Credits & Other Taxes (2026)");
    reg.add_section("payments", "Payments & Refund (2026)");

    reg.register_question(
        QuestionDef::new(
            "us.filing_status",
            QuestionKind::Choice,
            "household",
            "Filing status for 2026",
        )
        .with_choices(vec![
            Choice::new("single", "Single"),
            Choice::new("mfj", "Married Filing Jointly"),
            Choice::new("mfs", "Married Filing Separately"),
            Choice::new("hoh", "Head of Household"),
            Choice::new("qss", "Qualifying Surviving Spouse"),
        ])
        .with_required(true)
        .with_stage("setup")
        .with_topic("filing_status")
        .with_order(10)
        .with_citation("irs.f1040.2025, p. 1; irs.p501.2025"),
    );

    add_q(
        reg,
        QuestionSpec {
            fact: "us.taxpayer.dob",
            kind: QuestionKind::Date,
            section: "household",
            stage: "setup",
            topic: "taxpayer",
            order: 20,
            label: "Taxpayer date of birth",
            help: "Controls TY2026 age 65+ (born before 1962-01-02), HSA 55+ (< 1972-01-02), and IRA 50+ (< 1977-01-02).",
            citation: "congress.usc26.2026 §§ 63(f), 219(b)(5), 223(b)(3)",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.taxpayer.ssn_valid_for_employment",
            kind: QuestionKind::Bool,
            section: "household",
            stage: "setup",
            topic: "taxpayer",
            order: 30,
            label: "Does the taxpayer have an SSN valid for employment?",
            help: "Required for Child Tax Credit, EITC, and Schedule 1-A deductions.",
            citation: "congress.usc26.2026 §§ 24(h)(7), 32(m)",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.taxpayer.is_blind",
            kind: QuestionKind::Bool,
            section: "household",
            stage: "setup",
            topic: "taxpayer",
            order: 40,
            label: "Was the taxpayer legally blind at the end of 2026?",
            help: "Adds $2,050 (Single/HOH) or $1,650 (married) to the 2026 standard deduction.",
            citation: "irs.rp-25-32.2025 § 4.14, p. 18",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.taxpayer.can_be_claimed_as_dependent",
            kind: QuestionKind::Bool,
            section: "household",
            stage: "setup",
            topic: "taxpayer",
            order: 50,
            label: "Can someone else claim the taxpayer as a dependent?",
            help: "Applies dependent standard deduction limits (§ 63(c)(5)) and Saver's Credit exclusion.",
            citation: "irs.rp-25-32.2025 § 4.14, p. 18",
        },
    );

    reg.register_question(
        QuestionDef::new(
            "us.spouse.dob",
            QuestionKind::Date,
            "household",
            "Spouse date of birth",
        )
        .with_stage("setup")
        .with_topic("spouse")
        .with_order(60)
        .with_condition(married_cond)
        .with_citation("irs.f1040.2025, p. 1"),
    );
    reg.register_question(
        QuestionDef::new(
            "us.spouse.ssn_valid_for_employment",
            QuestionKind::Bool,
            "household",
            "Does the spouse have an SSN valid for employment?",
        )
        .with_stage("setup")
        .with_topic("spouse")
        .with_order(70)
        .with_condition(married_cond)
        .with_citation("congress.usc26.2026 § 24(h)(7)"),
    );
    reg.register_question(
        QuestionDef::new(
            "us.spouse.itemizes_separate",
            QuestionKind::Bool,
            "household",
            "Does your spouse itemize deductions on a separate 2026 return?",
        )
        .with_stage("setup")
        .with_topic("spouse")
        .with_order(80)
        .with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfs"))
        .with_citation("congress.usc26.2026 § 63(c)(6)(A)"),
    );

    for (suffix, kind, label, order) in [
        (
            "relationship",
            QuestionKind::Text,
            "Dependent * relationship",
            100,
        ),
        ("dob", QuestionKind::Date, "Dependent * date of birth", 101),
        (
            "months_lived_with_taxpayer",
            QuestionKind::Count,
            "Dependent * months lived with taxpayer in 2026",
            102,
        ),
        (
            "ssn_valid_for_employment",
            QuestionKind::Bool,
            "Dependent * SSN valid for employment",
            103,
        ),
        (
            "has_valid_tin",
            QuestionKind::Bool,
            "Dependent * has a valid TIN",
            104,
        ),
        (
            "gross_income",
            QuestionKind::Money,
            "Dependent * 2026 gross income",
            105,
        ),
        (
            "taxpayer_provided_over_half_support",
            QuestionKind::Bool,
            "Taxpayer provided over half of Dependent *'s support",
            106,
        ),
    ] {
        reg.register_question(
            QuestionDef::new(format!("us.person.*.{suffix}"), kind, "household", label)
                .with_stage("setup")
                .with_topic("dependents")
                .with_order(order)
                .with_citation("irs.rp-25-32.2025 §§ 4.05, 4.23; Rev. Rul. 2003-72"),
        );
    }

    for (suffix, kind, label, help, order) in [
        (
            "box1",
            QuestionKind::Money,
            "W-2 * Box 1 wages, tips, other compensation",
            "Taxable wages from Form W-2 box 1.",
            200,
        ),
        (
            "box2",
            QuestionKind::Money,
            "W-2 * Box 2 federal income tax withheld",
            "Withholding from Form W-2 box 2.",
            201,
        ),
        (
            "box12a.code",
            QuestionKind::Text,
            "W-2 * Box 12a code",
            "Supported 2026 codes include W (HSA), D/E/F/G/S/AA/BB/EE (deferrals), Q (combat pay), TP (qualified tips), and TT (qualified overtime).",
            202,
        ),
        (
            "box12a.amount",
            QuestionKind::Money,
            "W-2 * Box 12a amount",
            "Dollar amount for W-2 box 12a.",
            203,
        ),
        (
            "box14b_treasury_tipped_occupation_code",
            QuestionKind::Text,
            "W-2 * Box 14b Treasury tipped occupation code",
            "Reported for TY2026 IRC § 224 qualified tips.",
            204,
        ),
    ] {
        add_q(
            reg,
            QuestionSpec {
                fact: &format!("us.w2.*.{suffix}"),
                kind,
                section: "income",
                stage: "documents",
                topic: "w2",
                order,
                label,
                help,
                citation: "irs.f1040es.2026, p. 3; irs.p505.2026, p. 2",
            },
        );
    }

    add_q(
        reg,
        QuestionSpec {
            fact: "us.schc.*.gross_receipts",
            kind: QuestionKind::Money,
            section: "income",
            stage: "income",
            topic: "business",
            order: 250,
            label: "Schedule C * gross receipts or sales",
            help: "Business gross receipts before expenses.",
            citation: "irs.i1040sc.2025",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.schc.*.materially_participated",
            kind: QuestionKind::Bool,
            section: "income",
            stage: "income",
            topic: "business",
            order: 251,
            label: "Schedule C * active trade or business (§ 469(h) material participation)",
            help: "Required to unlock the TY2026 $400 minimum QBI deduction (`IRC § 199A(i)`) when active QBI >= $1,000.",
            citation: "congress.pl119-21.2025 § 70105; congress.usc26.2026 § 199A(i)",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.schc.*.excluded_section_224_qualified_tips",
            kind: QuestionKind::Money,
            section: "income",
            stage: "income",
            topic: "business",
            order: 252,
            label: "Schedule C * IRC § 224 qualified tips excluded from QBI",
            help: "Qualified tips deducted on Schedule 1-A are excluded from QBI under § 199A(c)(4)(D).",
            citation: "congress.usc26.2026 § 199A(c)(4)(D)",
        },
    );

    for (suffix, label, order) in [
        (
            "taxable_income",
            "Prior-year Form 1040 line 15 (before zero floor)",
            270,
        ),
        (
            "schd_l7",
            "Prior-year Schedule D line 7 net short-term gain/loss",
            271,
        ),
        (
            "schd_l15",
            "Prior-year Schedule D line 15 net long-term gain/loss",
            272,
        ),
        (
            "schd_l16",
            "Prior-year Schedule D line 16 combined gain/loss",
            273,
        ),
        (
            "schd_l21",
            "Prior-year Schedule D line 21 allowed loss deduction",
            274,
        ),
    ] {
        add_q(
            reg,
            QuestionSpec {
                fact: &format!("us.capital_loss.prior.{suffix}"),
                kind: QuestionKind::Money,
                section: "income",
                stage: "income",
                topic: "capital_gains",
                order,
                label,
                help: "Prior-year capital loss carryover worksheet inputs (auto-populated by t4a-import).",
                citation: "irs.i1040sd.2025, p. 10",
            },
        );
    }

    add_q(
        reg,
        QuestionSpec {
            fact: "us.charity.non_itemizer_cash",
            kind: QuestionKind::Money,
            section: "adjustments",
            stage: "deductions",
            topic: "charitable_giving",
            order: 300,
            label: "Non-itemizer cash charitable contributions (IRC § 170(p))",
            help: "Enter qualifying 2026 cash/check/card gifts to IRC § 170(b)(1)(A) public charities (deductible up to $1,000, or $2,000 MFJ, when taking the standard deduction; excludes noncash gifts, supporting organizations, and donor-advised funds).",
            citation: "congress.pl119-21.2025 §§ 70424, 70425(a)(3), pp. 165-166; congress.usc26.2026 §§ 63(b)(4), 170(p)",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.hsa.taxpayer.contributions",
            kind: QuestionKind::Money,
            section: "adjustments",
            stage: "deductions",
            topic: "hsa",
            order: 310,
            label: "Taxpayer direct HSA contributions in 2026",
            help: "2026 HSA limits: $4,400 self-only / $8,750 family (+$1,000 if born before 1972-01-02).",
            citation: "irs.rp-25-19.2025; congress.usc26.2026 § 223(b)(3)",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.hsa.taxpayer.family_allocation",
            kind: QuestionKind::Money,
            section: "adjustments",
            stage: "deductions",
            topic: "hsa",
            order: 312,
            label: "Your share of shared family HSA limit (Form 8889 Line 6)",
            help: "Married spouses who both have eligible HDHP coverage during a family-coverage month share one family HSA limit ($8,750 for 2026). Enter the portion allocated to you.",
            citation: "congress.usc26.2026 § 223(b)(5); irs.i8889.2025 p. 7",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.hsa.taxpayer.is_family_allocation_confirmed",
            kind: QuestionKind::Bool,
            section: "adjustments",
            stage: "deductions",
            topic: "hsa",
            order: 313,
            label: "Both spouses agree to your family HSA limit share",
            help: "Confirm that you and your spouse agree on how to divide the shared family HSA contribution limit on Form 8889 Line 6.",
            citation: "congress.usc26.2026 § 223(b)(5); irs.i8889.2025 p. 7",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.hsa.spouse.family_allocation",
            kind: QuestionKind::Money,
            section: "adjustments",
            stage: "deductions",
            topic: "hsa",
            order: 314,
            label: "Spouse's share of shared family HSA limit (Form 8889 Line 6)",
            help: "Married spouses who both have eligible HDHP coverage during a family-coverage month share one family HSA limit ($8,750 for 2026). Enter the portion allocated to your spouse.",
            citation: "congress.usc26.2026 § 223(b)(5); irs.i8889.2025 p. 7",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.hsa.spouse.is_family_allocation_confirmed",
            kind: QuestionKind::Bool,
            section: "adjustments",
            stage: "deductions",
            topic: "hsa",
            order: 315,
            label: "Both spouses agree to spouse's family HSA limit share",
            help: "Confirm that you and your spouse agree on how to divide the shared family HSA contribution limit on Form 8889 Line 6.",
            citation: "congress.usc26.2026 § 223(b)(5); irs.i8889.2025 p. 7",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.ira.taxpayer.traditional_contribution",
            kind: QuestionKind::Money,
            section: "adjustments",
            stage: "deductions",
            topic: "retirement",
            order: 320,
            label: "Taxpayer 2026 Traditional IRA contributions",
            help: "2026 limit: $7,500 (+$1,100 catch-up if born before 1977-01-02).",
            citation: "irs.n-25-67.2025, pp. 1, 4-5; congress.usc26.2026 § 219(b)(5)(B)",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.taxpayer.educator_expenses",
            kind: QuestionKind::Money,
            section: "adjustments",
            stage: "deductions",
            topic: "adjustments",
            order: 330,
            label: "Taxpayer qualifying educator expenses",
            help: "Up to $350 above-the-line in 2026 (`Rev. Proc. 2025-32 § 4.12`).",
            citation: "irs.rp-25-32.2025 § 4.12, p. 17",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.car_loan.interest_paid",
            kind: QuestionKind::Money,
            section: "adjustments",
            stage: "deductions",
            topic: "sch1a",
            order: 340,
            label: "Qualified U.S.-assembled vehicle loan interest paid",
            help: "Up to $10,000, phased out above $100k ($200k MFJ) under IRC § 163(h)(4).",
            citation: "congress.pl119-21.2025 § 70203, pp. 106-109",
        },
    );

    add_q(
        reg,
        QuestionSpec {
            fact: "us.eic.opt_out",
            kind: QuestionKind::Bool,
            section: "credits",
            stage: "credits",
            topic: "eitc",
            order: 400,
            label: "Opt out of claiming Earned Income Credit (EITC)",
            help: "Check if you choose not to claim EITC for 2026.",
            citation: "irs.rp-25-32.2025 § 4.06",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.main_home_in_us_over_half_year",
            kind: QuestionKind::Bool,
            section: "credits",
            stage: "credits",
            topic: "eitc",
            order: 401,
            label: "Was your main home in the U.S. for more than half of 2026?",
            help: "Required for taxpayers without a qualifying child claiming EITC (§ 32(c)(1)(A)(ii)(I)).",
            citation: "congress.usc26.2026 § 32(c)(1)",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.estimated_payments_made",
            kind: QuestionKind::Money,
            section: "payments",
            stage: "payments",
            topic: "estimated_tax",
            order: 500,
            label: "2026 Federal estimated tax payments made",
            help: "Total quarterly Form 1040-ES payments made for TY2026.",
            citation: "irs.f1040es.2026",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.payment_with_extension",
            kind: QuestionKind::Money,
            section: "payments",
            stage: "payments",
            topic: "estimated_tax",
            order: 501,
            label: "Amount paid with Form 4868 extension request",
            help: "Carried to Schedule 3 line 10.",
            citation: "irs.f1040s3.2025, line 10",
        },
    );
    add_q(
        reg,
        QuestionSpec {
            fact: "us.refund.apply_to_estimated_tax",
            kind: QuestionKind::Money,
            section: "payments",
            stage: "payments",
            topic: "refund",
            order: 502,
            label: "Amount of 2026 overpayment to apply to 2027 estimated tax",
            help: "Carried to Form 1040 line 36.",
            citation: "irs.f1040.2025, line 36",
        },
    );

    register_phase2_interview(reg);
    register_phase3_interview(reg);
    register_phase4_interview(reg);
    register_phase5_interview(reg);
    register_phase6_interview(reg);
    register_phase7_interview(reg);
    register_f8962_interview(reg);
    register_repeat_groups(reg);
}

fn register_phase2_interview(reg: &mut InterviewRegistry) {
    // --- Split-Year Business Mileage (Schedule C vehicles) ---
    for n in 0..5 {
        for (field, kind, label, help) in [
            (
                "miles_h1",
                QuestionKind::Count,
                "H1 business miles (Jan 1 - Jun 30, 2026 @ $0.725/mi)",
                "Business miles driven during 2026-01-01..=2026-06-30.",
            ),
            (
                "miles_h2",
                QuestionKind::Count,
                "H2 business miles (Jul 1 - Dec 31, 2026 @ $0.76/mi)",
                "Business miles driven during 2026-07-01..=2026-12-31.",
            ),
            (
                "parking_tolls",
                QuestionKind::Money,
                "Business parking fees and tolls",
                "Allowable parking fees and tolls added to Schedule C line 9.",
            ),
        ] {
            reg.register_question(
                QuestionDef::new(
                    format!("us.schc.{n}.vehicle.0.{field}"),
                    kind,
                    "income",
                    format!("Business {}: {label}", n + 1),
                )
                .with_help(help)
                .with_citation("irs.n-26-10.2026; irs.irb-26-29.2026")
                .with_stage("income")
                .with_topic("schc"),
            );
        }
    }

    // --- Schedule A (Itemized Deductions) ---
    for (fact, kind, label, help, cite) in [
        (
            "us.scha.medical_expenses",
            QuestionKind::Money,
            "Medical and dental expenses (before mileage & 7.5% AGI floor)",
            "Qualified unreimbursed medical and dental expenses paid in 2026.",
            "irs.dft.f1040sa.2026 line 1",
        ),
        (
            "us.scha.medical_miles_h1",
            QuestionKind::Count,
            "Medical miles H1 (Jan 1 - Jun 30, 2026 @ $0.205/mi)",
            "Miles driven for medical care during 2026-01-01..=2026-06-30.",
            "irs.n-26-10.2026",
        ),
        (
            "us.scha.medical_miles_h2",
            QuestionKind::Count,
            "Medical miles H2 (Jul 1 - Dec 31, 2026 @ $0.235/mi)",
            "Miles driven for medical care during 2026-07-01..=2026-12-31.",
            "irs.irb-26-29.2026",
        ),
        (
            "us.scha.salt_state_income_tax",
            QuestionKind::Money,
            "State and local income or general sales taxes",
            "Schedule A line 5a before $40,400 ($20,200 MFS) SALT cap.",
            "congress.pl119-21.2025 § 70120; irs.dft.f1040sa.2026 line 5a",
        ),
        (
            "us.scha.salt_real_estate_tax",
            QuestionKind::Money,
            "State and local real estate taxes",
            "Schedule A line 5b.",
            "irs.dft.f1040sa.2026 line 5b",
        ),
        (
            "us.scha.salt_personal_property_tax",
            QuestionKind::Money,
            "State and local personal property taxes",
            "Schedule A line 5c.",
            "irs.dft.f1040sa.2026 line 5c",
        ),
        (
            "us.scha.mortgage_interest_1098",
            QuestionKind::Money,
            "Home mortgage interest reported on Form 1098",
            "Schedule A line 8a (subject to $750k/$1M debt limit).",
            "irs.dft.f1040sa.2026 line 8a",
        ),
        (
            "us.scha.mortgage_interest_unreported",
            QuestionKind::Money,
            "Home mortgage interest not reported on Form 1098",
            "Schedule A line 8b.",
            "irs.dft.f1040sa.2026 line 8b",
        ),
        (
            "us.scha.mortgage_points",
            QuestionKind::Money,
            "Deductible points not reported on Form 1098",
            "Schedule A line 8c.",
            "irs.dft.f1040sa.2026 line 8c",
        ),
        (
            "us.scha.mortgage_insurance_premiums",
            QuestionKind::Money,
            "Qualified mortgage insurance premiums (MIP)",
            "Restored for TY2026 under § 70108, phased out $100k-$110k ($50k-$55k MFS).",
            "congress.pl119-21.2025 § 70108; irs.dft.f1040sa.2026 line 8d",
        ),
        (
            "us.scha.charity_cash",
            QuestionKind::Money,
            "Charitable gifts by cash or check (itemized)",
            "Schedule A line 11 (subject to 0.5% AGI floor and 60%/50%/30% limits).",
            "congress.pl119-21.2025 § 70425; irs.dft.f1040sa.2026 line 11",
        ),
        (
            "us.scha.charity_miles",
            QuestionKind::Count,
            "Charitable service miles (@ $0.14/mi)",
            "Statutory $0.14/mile charitable mileage added to Schedule A line 11.",
            "congress.usc26.2026 § 170(i); irs.n-26-10.2026",
        ),
        (
            "us.scha.charity_noncash",
            QuestionKind::Money,
            "Other than by cash or check charitable gifts (<= $500)",
            "Noncash gifts above $500 require Form 8283 (unsupported).",
            "irs.dft.f1040sa.2026 line 12",
        ),
        (
            "us.scha.gambling_losses",
            QuestionKind::Money,
            "Gambling losses (limited to 90% of losses & gambling winnings)",
            "Schedule A line 17a per P.L. 119-21 § 70114 / IRC § 165(d)(1).",
            "congress.pl119-21.2025 § 70114; irs.dft.f1040sa.2026 line 17a",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, "adjustments", label)
                .with_help(help)
                .with_citation(cite)
                .with_stage("deductions")
                .with_topic("scha"),
        );
    }

    // --- Form 2441 (Child & Dependent Care) ---
    for (fact, kind, label, help) in [
        (
            "us.dcare.qualifying_persons_count",
            QuestionKind::Count,
            "Number of qualifying persons for dependent care",
            "$3,000 limit for 1 qualifying person; $6,000 for 2 or more.",
        ),
        (
            "us.dcare.expenses_paid_2026",
            QuestionKind::Money,
            "Qualifying care expenses paid in 2026 (net of excluded benefits)",
            "Used for Form 2441 line 30.",
        ),
        (
            "us.dcare.expenses_incurred_2026",
            QuestionKind::Money,
            "Qualifying care expenses incurred in 2026 (for Part III)",
            "Used for Form 2441 line 16 when employer dependent care benefits (box 10) apply.",
        ),
        (
            "us.dcare.provider_count",
            QuestionKind::Count,
            "Number of care providers",
            "Count of care providers listed on Form 2441 line 1.",
        ),
        (
            "us.dcare.plan_max",
            QuestionKind::Money,
            "Employer dependent care FSA plan maximum",
            "Up to $7,500 ($3,750 MFS) statutory exclusion under IRC § 129.",
        ),
        (
            "us.taxpayer.dcare.benefits_in_box1",
            QuestionKind::Money,
            "Taxpayer W-2 box 10 benefits already included in box 1",
            "Amount from W-2 box 10 already included in wages.",
        ),
        (
            "us.spouse.dcare.benefits_in_box1",
            QuestionKind::Money,
            "Spouse W-2 box 10 benefits already included in box 1",
            "Amount from spouse W-2 box 10 already included in wages.",
        ),
        (
            "us.dcare.qualifying_persons_confirmed",
            QuestionKind::Bool,
            "Confirm qualifying persons meet Form 2441 eligibility",
            "Under age 13 or spouse/dependent incapable of self-care.",
        ),
        (
            "us.dcare.providers_eligible_confirmed",
            QuestionKind::Bool,
            "Confirm care providers are eligible",
            "Provider is not spouse, parent of qualifying child, or your dependent.",
        ),
        (
            "us.dcare.work_related_confirmed",
            QuestionKind::Bool,
            "Confirm care expenses enabled you (and spouse) to work or look for work",
            "Required work-related care test for Form 2441.",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, "credits", label)
                .with_help(help)
                .with_citation("congress.pl119-21.2025 §§ 70404-70405; irs.dft.f2441.2026")
                .with_stage("credits")
                .with_topic("f2441"),
        );
    }

    // --- Form 8863 (Education Credits) ---
    for (fact, kind, label, help) in [
        (
            "us.edu.filer_not_claimed_confirmed",
            QuestionKind::Bool,
            "Confirm you (and spouse) cannot be claimed as a dependent on another return",
            "Required to claim AOTC or LLC.",
        ),
        (
            "us.edu.residency_confirmed",
            QuestionKind::Bool,
            "Confirm residency status meets education credit rules",
            "Neither filer nor spouse was a nonresident alien for any part of 2026 (unless electing resident treatment).",
        ),
        (
            "us.edu.filer_tin_confirmed",
            QuestionKind::Bool,
            "Confirm valid work-authorized SSN issued by return due date",
            "P.L. 119-21 § 70606 requires valid SSN for taxpayer (or >=1 MFJ spouse) for both AOTC and LLC.",
        ),
        (
            "us.taxpayer.ssn_valid_for_employment",
            QuestionKind::Bool,
            "Does taxpayer have a valid work-authorized SSN?",
            "Required for CTC (§ 24(h)(7)), EITC, and education credits (§ 25A(g)(1)).",
        ),
        (
            "us.spouse.ssn_valid_for_employment",
            QuestionKind::Bool,
            "Does spouse have a valid work-authorized SSN?",
            "On MFJ, at least one spouse must have a valid work-authorized SSN for education credits (§ 70606).",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, "credits", label)
                .with_help(help)
                .with_citation("congress.pl119-21.2025 § 70606; irs.dft.f8863.2026")
                .with_stage("credits")
                .with_topic("f8863"),
        );
    }
    for s in 0..5 {
        for (field, kind, label) in [
            ("is_dependent", QuestionKind::Bool, "Student is a dependent"),
            (
                "person_index",
                QuestionKind::Count,
                "Household person index",
            ),
            (
                "qee_paid_2026",
                QuestionKind::Money,
                "Qualified education expenses paid in 2026",
            ),
            (
                "tax_free_assistance_2026",
                QuestionKind::Money,
                "Tax-free scholarships / educational assistance",
            ),
            (
                "aotc_prior_years",
                QuestionKind::Count,
                "Prior tax years AOTC was claimed for this student",
            ),
            (
                "half_time_degree",
                QuestionKind::Bool,
                "Enrolled at least half-time in a degree program",
            ),
            (
                "completed_4_years_before_2026",
                QuestionKind::Bool,
                "Completed first 4 years before 2026",
            ),
            (
                "felony_drug",
                QuestionKind::Bool,
                "Convicted of felony drug offense before end of 2026",
            ),
            (
                "eligible_person_confirmed",
                QuestionKind::Bool,
                "Confirm student is taxpayer, spouse, or claimed dependent",
            ),
            (
                "tin_by_due_date_confirmed",
                QuestionKind::Bool,
                "Confirm student valid SSN/TIN issued by due date",
            ),
            (
                "institution_eligible_confirmed",
                QuestionKind::Bool,
                "Confirm eligible educational institution",
            ),
            (
                "form_1098t_requirement_confirmed",
                QuestionKind::Bool,
                "Confirm Form 1098-T requirement or exception met",
            ),
            (
                "aotc_ein_confirmed",
                QuestionKind::Bool,
                "Confirm institution EIN reported for AOTC (§ 70606)",
            ),
        ] {
            reg.register_question(
                QuestionDef::new(
                    format!("us.edu.student.{s}.{field}"),
                    kind,
                    "credits",
                    format!("Student {}: {label}", s + 1),
                )
                .with_citation("congress.pl119-21.2025 § 70606; irs.dft.f8863.2026")
                .with_stage("credits")
                .with_topic("f8863"),
            );
        }
        reg.register_question(
            QuestionDef::new(
                format!("us.edu.student.{s}.credit_choice"),
                QuestionKind::Choice,
                "credits",
                format!("Student {}: Credit choice", s + 1),
            )
            .with_choices(vec![
                Choice::new("aotc", "American Opportunity Tax Credit (AOTC)"),
                Choice::new("llc", "Lifetime Learning Credit (LLC)"),
            ])
            .with_citation("irs.dft.f8863.2026")
            .with_stage("credits")
            .with_topic("f8863"),
        );
    }

    // --- Schedule E / Form 8582 / Form 4562 ---
    for p in 0..3 {
        let prop_label = ["A", "B", "C"][p];
        for (field, kind, label) in [
            ("address.street", QuestionKind::Text, "Street address"),
            ("address.city", QuestionKind::Text, "City"),
            ("address.state", QuestionKind::Text, "State"),
            ("address.zip", QuestionKind::Text, "ZIP"),
            (
                "property_type",
                QuestionKind::Count,
                "Property type (1=SFH, 2=MFH)",
            ),
            ("fair_rental_days", QuestionKind::Count, "Fair rental days"),
            (
                "personal_use_days",
                QuestionKind::Count,
                "Personal use days (0 supported)",
            ),
            ("qjv", QuestionKind::Bool, "Qualified Joint Venture"),
            (
                "active_participation",
                QuestionKind::Bool,
                "Active participation",
            ),
            (
                "prior_unallowed_loss",
                QuestionKind::Money,
                "Prior-year unallowed passive loss",
            ),
            (
                "building_basis",
                QuestionKind::Money,
                "Depreciable building basis",
            ),
            (
                "prior_depreciation",
                QuestionKind::Money,
                "Prior allowed/allowable depreciation",
            ),
            (
                "placed_in_service_year",
                QuestionKind::Count,
                "Year placed in service",
            ),
            (
                "placed_in_service_month",
                QuestionKind::Count,
                "Month placed in service (1-12)",
            ),
            (
                "is_foreign",
                QuestionKind::Bool,
                "Foreign rental property (30-yr ADS)",
            ),
            ("l3", QuestionKind::Money, "Rents received"),
            ("l5", QuestionKind::Money, "Advertising"),
            ("l6", QuestionKind::Money, "Auto and travel"),
            ("l7", QuestionKind::Money, "Cleaning and maintenance"),
            ("l8", QuestionKind::Money, "Commissions"),
            ("l9", QuestionKind::Money, "Insurance"),
            (
                "l10",
                QuestionKind::Money,
                "Legal and other professional fees",
            ),
            ("l11", QuestionKind::Money, "Management fees"),
            (
                "l12",
                QuestionKind::Money,
                "Mortgage interest paid to banks (Form 1098)",
            ),
            (
                "l13a",
                QuestionKind::Money,
                "Other interest: qualified passenger vehicle loan",
            ),
            (
                "l13b",
                QuestionKind::Money,
                "Other interest: non-vehicle interest",
            ),
            ("l14", QuestionKind::Money, "Repairs"),
            ("l15", QuestionKind::Money, "Supplies"),
            ("l16", QuestionKind::Money, "Taxes"),
            ("l17", QuestionKind::Money, "Utilities"),
            (
                "l18_user",
                QuestionKind::Money,
                "Manual depreciation expense (line 18)",
            ),
            ("l19_user", QuestionKind::Money, "Other expenses (line 19)"),
            (
                "other_expenses",
                QuestionKind::Money,
                "Additional other expenses",
            ),
        ] {
            reg.register_question(
                QuestionDef::new(
                    format!("us.rental.property.{p}.{field}"),
                    kind,
                    "income",
                    format!("Rental Property {prop_label}: {label}"),
                )
                .with_citation("irs.dft.f1040se.2026; irs.dft.f8582.2026")
                .with_stage("income")
                .with_topic("sche"),
            );
        }
    }
    for k in 0..super::k1::MAX_K1_FORMS {
        let slot = k + 1;
        let k1_cite = "irs.dft.i1065sk1.2026; irs.dft.i1120ssk.2026; irs.dft.i1041sk1.2026";
        reg.register_question(
            QuestionDef::new(
                format!("us.k1.{k}.entity_type"),
                QuestionKind::Choice,
                "income",
                format!("Schedule K-1 #{slot}: Entity type"),
            )
            .with_choices(vec![
                Choice::new("1065", "Partnership (Form 1065)"),
                Choice::new("1120s", "S Corporation (Form 1120-S)"),
                Choice::new("1041", "Estate or Trust (Form 1041)"),
            ])
            .with_citation(k1_cite)
            .with_stage("income")
            .with_topic("sche"),
        );
        reg.register_question(
            QuestionDef::new(
                format!("us.k1.{k}.owner"),
                QuestionKind::Choice,
                "income",
                format!("Schedule K-1 #{slot}: Recipient owner"),
            )
            .with_choices(vec![
                Choice::new("taxpayer", "Taxpayer"),
                Choice::new("spouse", "Spouse"),
            ])
            .with_citation(k1_cite)
            .with_stage("income")
            .with_topic("sche"),
        );
        for (field, kind, label) in [
            ("entity_name", QuestionKind::Text, "Entity name"),
            ("ein", QuestionKind::Text, "Entity EIN"),
            (
                "materially_participated",
                QuestionKind::Bool,
                "Materially participated (§ 469(h))",
            ),
            (
                "basis_at_risk_confirmed",
                QuestionKind::Bool,
                "Confirmed tax basis and at-risk amount (§§ 704(d), 1366(d), 465)",
            ),
            (
                "ordinary_income",
                QuestionKind::Money,
                "Ordinary business income or (loss) (Box 1 / 1041 Box 6)",
            ),
            (
                "net_rental_real_estate",
                QuestionKind::Money,
                "Net rental real estate income or (loss) (Box 2 / 1041 Box 7)",
            ),
            (
                "other_rental_income",
                QuestionKind::Money,
                "Other net rental income or (loss) (Box 3 / 1041 Box 8)",
            ),
            (
                "guaranteed_payments",
                QuestionKind::Money,
                "Guaranteed payments (1065 Box 4c only)",
            ),
            (
                "royalties",
                QuestionKind::Money,
                "Royalties (1065 Box 7 / 1120-S Box 6) or portfolio income (1041 Box 5)",
            ),
            (
                "interest",
                QuestionKind::Money,
                "Taxable interest income (1065 Box 5 / 1120-S Box 4 / 1041 Box 1)",
            ),
            (
                "tax_exempt_interest",
                QuestionKind::Money,
                "Tax-exempt interest (1065 Box 18A / 1120-S Box 16A / 1041 Box 14A)",
            ),
            (
                "ordinary_dividends",
                QuestionKind::Money,
                "Ordinary dividends (1065 Box 6a / 1120-S Box 5a / 1041 Box 2a)",
            ),
            (
                "qualified_dividends",
                QuestionKind::Money,
                "Qualified dividends (1065 Box 6b / 1120-S Box 5b / 1041 Box 2b)",
            ),
            (
                "st_cap_gain",
                QuestionKind::Money,
                "Net short-term capital gain or (loss) (Box 8/7/3)",
            ),
            (
                "lt_cap_gain",
                QuestionKind::Money,
                "Net long-term capital gain or (loss) (Box 9a/8a/4a)",
            ),
            (
                "se_earnings",
                QuestionKind::Money,
                "Self-employment earnings (loss) (1065 Box 14 Code A only)",
            ),
            (
                "qbi_income",
                QuestionKind::Money,
                "Section 199A QBI income or (loss) (1065 Box 20Z / 1120-S Box 17V / 1041 Box 14I)",
            ),
            (
                "qbi_w2_wages",
                QuestionKind::Money,
                "Section 199A allocable W-2 wages",
            ),
            (
                "qbi_ubia",
                QuestionKind::Money,
                "Section 199A allocable UBIA of qualified property",
            ),
            (
                "qbi_is_sstb",
                QuestionKind::Bool,
                "Section 199A specified service trade or business (SSTB)",
            ),
            (
                "reit_dividends",
                QuestionKind::Money,
                "Section 199A qualified REIT dividends",
            ),
        ] {
            reg.register_question(
                QuestionDef::new(
                    format!("us.k1.{k}.{field}"),
                    kind,
                    "income",
                    format!("Schedule K-1 #{slot}: {label}"),
                )
                .with_citation(k1_cite)
                .with_stage("income")
                .with_topic("sche"),
            );
        }
    }
    reg.register_question(
        QuestionDef::new(
            "us.mfs_lived_apart_all_year",
            QuestionKind::Bool,
            "income",
            "MFS: lived apart from spouse at all times during 2026",
        )
        .with_help("Determines $12,500 passive rental loss allowance eligibility for MFS returns.")
        .with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfs"))
        .with_citation("irs.dft.f8582.2026")
        .with_stage("income")
        .with_topic("sche"),
    );
}

fn register_phase3_interview(reg: &mut InterviewRegistry) {
    // --- Form 5329 (Additional Taxes on Retirement / HSA / ABLE Accounts) ---
    for (fact, kind, label, help) in [
        (
            "us.f5329.taxpayer.dec31_trad_fmv",
            QuestionKind::Money,
            "Taxpayer Dec 31, 2026 Traditional IRA fair market value",
            "Used to cap the 6% Form 5329 Part III excess contribution tax.",
        ),
        (
            "us.f5329.taxpayer.dec31_roth_fmv",
            QuestionKind::Money,
            "Taxpayer Dec 31, 2026 Roth IRA fair market value",
            "Used to cap the 6% Form 5329 Part IV excess contribution tax.",
        ),
        (
            "us.f5329.taxpayer.dec31_hsa_fmv",
            QuestionKind::Money,
            "Taxpayer Dec 31, 2026 HSA fair market value",
            "Used to cap the 6% Form 5329 Part VII excess contribution tax.",
        ),
        (
            "us.able.taxpayer.contributions",
            QuestionKind::Money,
            "Taxpayer 2026 ABLE account contributions",
            "2026 base limit is $20,000 (§ 529A(b)(2)(B)(i)); excess taxed at 6% on Form 5329 Part VIII.",
        ),
        (
            "us.f5329.taxpayer.l52a",
            QuestionKind::Money,
            "Required Minimum Distribution (corrected within window, 10%)",
            "Form 5329 Part IX Line 52a.",
        ),
        (
            "us.f5329.taxpayer.l53a",
            QuestionKind::Money,
            "Amount actually distributed for corrected RMD plans",
            "Form 5329 Part IX Line 53a.",
        ),
        (
            "us.f5329.taxpayer.l52b",
            QuestionKind::Money,
            "Required Minimum Distribution (other plans, 25%)",
            "Form 5329 Part IX Line 52b.",
        ),
        (
            "us.f5329.taxpayer.l53b",
            QuestionKind::Money,
            "Amount actually distributed for other RMD plans",
            "Form 5329 Part IX Line 53b.",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, "credits", label)
                .with_help(help)
                .with_citation("irs.f5329.2026; irs.dft.i5329.2026")
                .with_stage("credits")
                .with_topic("f5329"),
        );
    }

    // --- Form 2210 (Underpayment of Estimated Tax) ---
    for (fact, kind, label, help) in [
        (
            "us.prior.tax_2025",
            QuestionKind::Money,
            "2025 total tax (for Form 2210 prior-year safe harbor)",
            "Form 2210 Line 8 baseline (100%, or 110% if 2025 AGI > $150,000 / $75,000 MFS).",
        ),
        (
            "us.prior.agi_2025",
            QuestionKind::Money,
            "2025 adjusted gross income (AGI)",
            "Determines whether 110% high-AGI safe harbor applies.",
        ),
        (
            "us.prior.no_tax_liability_2025",
            QuestionKind::Bool,
            "Did you have zero tax liability for all of 2025?",
            "Qualifies for Form 2210 Exception 1 when full-year U.S. citizen/resident.",
        ),
        (
            "us.f2210.compute_regular_penalty",
            QuestionKind::Bool,
            "Compute Form 2210 Part III Regular Method penalty on return",
            "Applies 6% / 7% / 7% / 8% quarterly IRC § 6621 rates to Form 1040 line 38.",
        ),
        (
            "us.f2210.prior_overpayment_applied",
            QuestionKind::Money,
            "2025 overpayment applied to 2026 estimated tax",
            "Credited on 2026-04-15 unless a different date is specified.",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, "payments", label)
                .with_help(help)
                .with_citation("irs.dft.f2210.2026; irs.irb-26-08.2026; irs.irb-26-22.2026; irs.rr-26-15.2026; irs.rr-26-25.2026")
                .with_stage("payments")
                .with_topic("f2210"),
        );
    }

    // --- Form 1116 (Foreign Tax Credit) ---
    for (fact, kind, label, help) in [
        (
            "us.f1116.passive.gross_foreign_income",
            QuestionKind::Money,
            "Passive category foreign-source gross income",
            "Form 1116 (Passive) Part I Line 1a.",
        ),
        (
            "us.f1116.passive.tax_paid",
            QuestionKind::Money,
            "Passive category foreign taxes paid or accrued (USD)",
            "Form 1116 (Passive) Part II Line 8.",
        ),
        (
            "us.f1116.general.gross_foreign_income",
            QuestionKind::Money,
            "General category foreign-source gross income",
            "Form 1116 (General) Part I Line 1a.",
        ),
        (
            "us.f1116.general.tax_paid",
            QuestionKind::Money,
            "General category foreign taxes paid or accrued (USD)",
            "Form 1116 (General) Part II Line 8.",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, "credits", label)
                .with_help(help)
                .with_citation("irs.dft.f1116.2026; irs.dft.i1116.2026")
                .with_stage("credits")
                .with_topic("f1116"),
        );
    }
}

fn register_phase4_interview(reg: &mut InterviewRegistry) {
    // --- Form 8829 & Schedule C Line 30 Home Office ---
    for n in 0..5 {
        reg.register_question(
            QuestionDef::new(
                format!("us.schc.{n}.home.method"),
                QuestionKind::Choice,
                "income",
                format!("Business {}: Home office deduction method", n + 1),
            )
            .with_choices(vec![
                Choice::new("none", "No home office deduction"),
                Choice::new("simplified", "Simplified method ($5/sq ft up to 300 sq ft)"),
                Choice::new("form8829", "Regular method (Form 8829)"),
            ])
            .with_citation("irs.f8829.2026; irs.rp-13-13.2013; irs.f1040sc.2026 line 30")
            .with_stage("income")
            .with_topic("f8829"),
        );
        for (field, kind, label, help) in [
            (
                "total_sqft",
                QuestionKind::Count,
                "Total home square footage (Line 30a)",
                "Used for Schedule C Line 30 simplified method.",
            ),
            (
                "area_sqft",
                QuestionKind::Count,
                "Business home office square footage (Line 30b)",
                "Up to 300 sq ft at $5/sq ft ($1,500 maximum).",
            ),
        ] {
            reg.register_question(
                QuestionDef::new(
                    format!("us.schc.{n}.home.{field}"),
                    kind,
                    "income",
                    format!("Business {}: {label}", n + 1),
                )
                .with_help(help)
                .with_citation("irs.rp-13-13.2013; irs.dft.i1040sc.2026")
                .with_stage("income")
                .with_topic("f8829"),
            );
        }
    }

    for (field, kind, label, help) in [
        (
            "business_sqft",
            QuestionKind::Count,
            "Form 8829: Business square footage (Line 1)",
            "Area used regularly and exclusively for business.",
        ),
        (
            "total_sqft",
            QuestionKind::Count,
            "Form 8829: Total area of home (Line 2)",
            "Total square footage of your home.",
        ),
        (
            "mortgage_interest_home_total",
            QuestionKind::Money,
            "Form 8829: Total home mortgage interest",
            "Business portion flows to Line 10b/16b; personal portion feeds Schedule A Line 8a.",
        ),
        (
            "mip_home_total",
            QuestionKind::Money,
            "Form 8829: Total home mortgage insurance premiums",
            "Restored for TY2026 under P.L. 119-21 § 70108.",
        ),
        (
            "real_estate_taxes_home_total",
            QuestionKind::Money,
            "Form 8829: Total home real estate taxes",
            "Applies TY2026 $40,400 ($20,200 MFS) SALT cap Line 11 Worksheet.",
        ),
        (
            "utilities_b",
            QuestionKind::Money,
            "Form 8829: Indirect home utilities (Line 21b)",
            "Total home utilities multiplied by business percentage.",
        ),
        (
            "insurance_b",
            QuestionKind::Money,
            "Form 8829: Indirect home insurance (Line 18b)",
            "Homeowner's insurance multiplied by business percentage.",
        ),
        (
            "home_adjusted_basis",
            QuestionKind::Money,
            "Form 8829: Adjusted basis of home (Line 37)",
            "Cost plus improvements (excluding land on Line 38).",
        ),
        (
            "land_value_at_first_use",
            QuestionKind::Money,
            "Form 8829: Value of land (Line 38)",
            "Land basis excluded from 39-year MACRS home depreciation.",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(format!("us.f8829.0.{field}"), kind, "income", label)
                .with_help(help)
                .with_citation("irs.f8829.2026; irs.dft.i8829.2026")
                .with_stage("income")
                .with_topic("f8829"),
        );
    }

    // --- Schedule H (Household Employment Taxes) ---
    for (fact, kind, label, help) in [
        (
            "us.schh.taxpayer.employees.0.cash_wages",
            QuestionKind::Money,
            "Household employee 1 cash wages paid in 2026",
            "TY2026 Social Security/Medicare threshold is $3,000 ($184,500 SS wage base).",
        ),
        (
            "us.schh.taxpayer.employees.0.fit_withheld",
            QuestionKind::Money,
            "Household employee 1 federal income tax withheld",
            "Schedule H Line 7.",
        ),
        (
            "us.schh.taxpayer.suta_state",
            QuestionKind::Text,
            "Household employer state unemployment (SUTA) 2-letter code",
            "Schedule H Line 13.",
        ),
        (
            "us.schh.taxpayer.suta_paid",
            QuestionKind::Money,
            "State unemployment (SUTA) contributions paid by 2027-04-15",
            "Schedule H Line 14.",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, "credits", label)
                .with_help(help)
                .with_citation("irs.dft.f1040sh.2026; irs.p926.2026; irs.p15.2026")
                .with_stage("credits")
                .with_topic("schh"),
        );
    }

    // --- Form 5695 (Carryforward of Residential Energy Credit) ---
    reg.register_question(
        QuestionDef::new(
            "us.f5695.carryforward_2025",
            QuestionKind::Money,
            "credits",
            "2025 Form 5695 line 16 residential clean energy credit carryforward",
        )
        .with_help("P.L. 119-21 §§ 70505-70506 terminated §§ 25C and new 25D outlays after 2025-12-31 while preserving § 25D(c) carryforwards from 2025.")
        .with_citation("irs.dft.f5695.2026; congress.pl119-21.2025 §§ 70505-70506")
        .with_stage("credits")
        .with_topic("f5695"),
    );

    // --- Form 2210 Schedule AI (Annualized Income Installment Method) ---
    reg.register_question(
        QuestionDef::new(
            "us.f2210.boxC",
            QuestionKind::Bool,
            "payments",
            "Use Form 2210 Schedule AI annualized income installment method (Box C)",
        )
        .with_help("Computes quarterly installments for uneven or seasonal 2026 income across Jan-Mar, Jan-May, Jan-Aug, and Jan-Dec.")
        .with_citation("irs.dft.f2210.2026, p. 3; irs.p505.2026")
        .with_stage("payments")
        .with_topic("f2210"),
    );
    for (col, span) in [
        ("a", "Jan 1 - Mar 31, 2026"),
        ("b", "Jan 1 - May 31, 2026"),
        ("c", "Jan 1 - Aug 31, 2026"),
        ("d", "Jan 1 - Dec 31, 2026"),
    ] {
        for (field, label) in [
            ("wages", "Cumulative wages"),
            ("se_net_profit", "Cumulative SE net profit"),
            ("ss_wages", "Cumulative Social Security wages"),
        ] {
            reg.register_question(
                QuestionDef::new(
                    format!("us.f2210.sch_ai.period.{col}.{field}"),
                    QuestionKind::Money,
                    "payments",
                    format!("Schedule AI ({span}): {label}"),
                )
                .with_citation("irs.dft.f2210.2026, p. 3; irs.p505.2026")
                .with_stage("payments")
                .with_topic("f2210"),
            );
        }
    }
}

fn register_phase5_interview(reg: &mut InterviewRegistry) {
    // --- Form 1116 Multi-Basket (§ 951A NCTI, Foreign Branch) & AMTFTC ---
    for (fact, kind, section, stage, topic, label, help, cite) in [
        (
            "us.sch1.l8o",
            QuestionKind::Money,
            "income",
            "income",
            "f1116",
            "Form 8992 § 951A(a) Net CFC Tested Income (NCTI) inclusion (Schedule 1 Line 8o)",
            "Individual U.S. shareholder § 951A(a) inclusion reported on Schedule 1 Line 8o.",
            "irs.dft.f1040s1.2026, Line 8o; congress.pl119-21.2025 § 70323",
        ),
        (
            "us.f1116.section_951a.gross_foreign_income",
            QuestionKind::Money,
            "credits",
            "credits",
            "f1116",
            "Section 951A NCTI gross foreign-source income",
            "Form 1116 Category a (§ 951A) Line 1a (defaults from Schedule 1 Line 8o if omitted).",
            "irs.dft.f1116.2026; irs.dft.i1116.2026",
        ),
        (
            "us.f1116.section_951a.ptep_post_062825_tax_paid",
            QuestionKind::Money,
            "credits",
            "credits",
            "f1116",
            "Post-6/28/2025 § 951A PTEP withholding taxes paid (10% disallowed)",
            "IRC § 960(d)(4) / P.L. 119-21 § 70312 disallows 10% (90% creditable in Form 1116 Part II).",
            "irs.dft.f1116.2026, Part II; congress.pl119-21.2025 § 70312",
        ),
        (
            "us.f1116.section_951a.tax_paid",
            QuestionKind::Money,
            "credits",
            "credits",
            "f1116",
            "Other § 951A category creditable foreign taxes paid",
            "Form 1116 Category a Part II Line 8 (no carryover/carryback allowed under IRC § 904(c)).",
            "irs.dft.f1116.2026; congress.usc26.2026 § 904(c)",
        ),
        (
            "us.f1116.branch.gross_foreign_income",
            QuestionKind::Money,
            "credits",
            "credits",
            "f1116",
            "Foreign branch category gross foreign-source income",
            "Form 1116 Category b (Foreign Branch QBU) Line 1a.",
            "irs.dft.f1116.2026; irs.dft.i1116.2026",
        ),
        (
            "us.f1116.branch.l2_input",
            QuestionKind::Money,
            "credits",
            "credits",
            "f1116",
            "Foreign branch category directly allocable expenses (Line 2)",
            "Deductions definitely related to foreign branch gross income.",
            "irs.dft.f1116.2026; irs.dft.i1116.2026",
        ),
        (
            "us.f1116.branch.tax_paid",
            QuestionKind::Money,
            "credits",
            "credits",
            "f1116",
            "Foreign branch category foreign taxes paid or accrued",
            "Form 1116 Category b Part II Line 8.",
            "irs.dft.f1116.2026; irs.dft.i1116.2026",
        ),
        (
            "us.f6251.amt_ftc_simplified",
            QuestionKind::Bool,
            "credits",
            "credits",
            "f6251",
            "Elect IRC § 59(a)(3) Simplified Limitation Election for AMTFTC",
            "Uses regular Form 1116 Line 17 foreign taxable income divided by AMTI on Form 6251 Line 8.",
            "irs.dft.i6251.2026, pp. 11-12; congress.usc26.2026 § 59(a)(3)",
        ),
        (
            "us.f4797.nonrecaptured_1231_prior_5yr",
            QuestionKind::Money,
            "income",
            "income",
            "f4797",
            "Nonrecaptured net § 1231 losses from prior 5 tax years (2021-2025)",
            "Form 4797 Line 9 lookback amount recaptured as ordinary income before Schedule D Line 11.",
            "irs.dft.f4797.2026, Line 9; congress.usc26.2026 § 1231(c)",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, section, label)
                .with_help(help)
                .with_citation(cite)
                .with_stage(stage)
                .with_topic(topic),
        );
    }

    // --- Form 4797 Sales of Business Property ---
    for (suffix, kind, label, help) in [
        (
            "description",
            QuestionKind::Text,
            "Business property * description",
            "Form 4797 description of property sold.",
        ),
        (
            "date_acquired",
            QuestionKind::Date,
            "Business property * date acquired",
            "Date property was acquired (or INHERITED).",
        ),
        (
            "date_sold",
            QuestionKind::Date,
            "Business property * date sold",
            "Date property was sold or disposed of in 2026.",
        ),
        (
            "held_over_1_year",
            QuestionKind::Bool,
            "Business property * held more than 1 year",
            "Determines Part I/III (§ 1231/recapture) vs Part II (short-term ordinary).",
        ),
        (
            "property_type",
            QuestionKind::Text,
            "Business property * type (sec1245 / sec1250 / nondepreciable_1231 / ordinary)",
            "Recapture / asset classification for Form 4797 Parts I–III.",
        ),
        (
            "gross_sales_price",
            QuestionKind::Money,
            "Business property * gross sales price",
            "Gross proceeds received.",
        ),
        (
            "cost_basis",
            QuestionKind::Money,
            "Business property * cost or other basis",
            "Original unadjusted cost or basis.",
        ),
        (
            "improvements",
            QuestionKind::Money,
            "Business property * improvements",
            "Capital improvements added to basis.",
        ),
        (
            "expense_of_sale",
            QuestionKind::Money,
            "Business property * expense of sale",
            "Selling commissions and closing costs.",
        ),
        (
            "depreciation_allowed",
            QuestionKind::Money,
            "Business property * depreciation allowed or allowable",
            "Total depreciation, amortization, § 179, and bonus depreciation.",
        ),
        (
            "additional_depreciation_post1975",
            QuestionKind::Money,
            "Business property * § 1250 post-1975 additional depreciation (Line 28a)",
            "$0 for post-1986 straight-line MACRS real property.",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(format!("us.f4797.sale.*.{suffix}"), kind, "income", label)
                .with_help(help)
                .with_citation("irs.dft.f4797.2026; irs.i4797.2025")
                .with_stage("income")
                .with_topic("f4797"),
        );
    }
}

fn register_phase6_interview(reg: &mut InterviewRegistry) {
    // --- Form 8839 Adoption Expenses & Schedule 3-A ---
    for (fact, kind, section, stage, topic, label, help, cite) in [
        (
            "us.f8839.more_than_three_children",
            QuestionKind::Bool,
            "credits",
            "credits",
            "f8839",
            "Claiming Form 8839 for more than three eligible children",
            "Triggers multi-form Form 8839 scope notice when more than 3 children apply.",
            "irs.dft.i8839.2026, p. 5",
        ),
        (
            "us.f8839.mfs_considered_unmarried",
            QuestionKind::Bool,
            "credits",
            "credits",
            "f8839",
            "MFS taxpayer considered unmarried for adoption benefits (IRC §§ 23(f)(1), 7703(b))",
            "Permits Form 8839 credit and exclusion for separated spouses meeting § 7703(b) tests.",
            "irs.dft.i8839.2026, pp. 3-4",
        ),
        (
            "us.f8839.scorp_over_2pct_owner",
            QuestionKind::Bool,
            "credits",
            "credits",
            "f8839",
            "Owns more than 2% of S corporation employer stock",
            "More-than-2% S-corp shareholders are ineligible for the Part III employer adoption exclusion.",
            "irs.dft.i8839.2026, p. 2",
        ),
        (
            "us.f8839.employer_has_qualified_plan",
            QuestionKind::Bool,
            "credits",
            "credits",
            "f8839",
            "Employer maintains a written qualified adoption assistance program (§ 137)",
            "Required to exclude up to $17,670 for a 2026 special-needs adoption without full W-2 code T benefits.",
            "irs.dft.i8839.2026, p. 11",
        ),
        (
            "us.f8839.foreign_magi_addback",
            QuestionKind::Money,
            "credits",
            "credits",
            "f8839",
            "Form 2555 / 4563 / Puerto Rico exclusions added back to Form 8839 MAGI",
            "Added to AGI on Form 8839 lines 7 and 25 for MAGI phaseout.",
            "irs.dft.i8839.2026, p. 11",
        ),
        (
            "us.f8839.l15_input",
            QuestionKind::Money,
            "credits",
            "credits",
            "f8839",
            "Prior-year nonrefundable adoption credit carryforward (Form 8839 line 15)",
            "Optional total carryforward override when 2021-2025 buckets are not entered individually.",
            "irs.dft.f8839.2026, Line 15",
        ),
        (
            "us.f8839.cf_2021",
            QuestionKind::Money,
            "credits",
            "credits",
            "f8839",
            "Unused 2021 adoption credit carryforward",
            "Used first in 2026; any unabsorbed portion expires after 2026.",
            "irs.dft.i8839.2026, p. 9",
        ),
        (
            "us.f8839.cf_2022",
            QuestionKind::Money,
            "credits",
            "credits",
            "f8839",
            "Unused 2022 adoption credit carryforward",
            "Applied FIFO after 2021 carryforward.",
            "irs.dft.i8839.2026, p. 9",
        ),
        (
            "us.f8839.cf_2023",
            QuestionKind::Money,
            "credits",
            "credits",
            "f8839",
            "Unused 2023 adoption credit carryforward",
            "Applied FIFO after 2022 carryforward.",
            "irs.dft.i8839.2026, p. 9",
        ),
        (
            "us.f8839.cf_2024",
            QuestionKind::Money,
            "credits",
            "credits",
            "f8839",
            "Unused 2024 adoption credit carryforward",
            "Applied FIFO after 2023 carryforward.",
            "irs.dft.i8839.2026, p. 9",
        ),
        (
            "us.f8839.cf_2025",
            QuestionKind::Money,
            "credits",
            "credits",
            "f8839",
            "Unused 2025 adoption credit carryforward",
            "Applied FIFO after 2024 carryforward.",
            "irs.dft.i8839.2026, p. 9",
        ),
        (
            "us.sch3a.want_benefit",
            QuestionKind::Bool,
            "credits",
            "credits",
            "sch3a",
            "Schedule 3-A line 7: Elect to receive refundable federal public benefit",
            "If false, net refundable credits in excess of tax are excluded on Form 1040 line 32b.",
            "irs.dft.f1040s3a.2026, Line 7",
        ),
        (
            "us.sch3a.ssn_citizenship_verified",
            QuestionKind::Bool,
            "credits",
            "credits",
            "sch3a",
            "Schedule 3-A line 8: U.S. citizen, U.S. national, or qualified alien verified",
            "Required under 8 U.S.C. § 1611 when claiming refundable adoption credit exceeding tax.",
            "irs.dft.f1040s3a.2026, Line 8; 8 U.S.C. § 1611",
        ),
        // --- Form 461 Excess Business Losses ---
        (
            "us.f461.l6_farm",
            QuestionKind::Money,
            "income",
            "income",
            "f461",
            "Farm income or (loss) for Form 461 line 6",
            "Schedule F net profit or (loss) included in Form 461 trade/business loss aggregation.",
            "irs.dft.f461.2026, Line 6",
        ),
        (
            "us.f461.l8_other",
            QuestionKind::Money,
            "income",
            "income",
            "f461",
            "Other trade or business income, gain, or (loss) (Form 461 line 8)",
            "Other active business income or loss not reported on Form 461 lines 1-7.",
            "irs.dft.f461.2026, Line 8",
        ),
        (
            "us.f461.business_capital_gain",
            QuestionKind::Money,
            "income",
            "income",
            "f461",
            "Net capital gain attributable to a trade or business (Form 461 Part II)",
            "Upper limit on business capital gains offsetting business losses under § 461(l).",
            "irs.dft.i461.2026, pp. 2-3",
        ),
        (
            "us.f461.nonbusiness_income",
            QuestionKind::Money,
            "income",
            "income",
            "f461",
            "Non-business income or gain reported on Form 461 Part I lines 1-8 (other than line 3)",
            "Backed out on Form 461 line 10.",
            "irs.dft.f461.2026, Line 10",
        ),
        (
            "us.f461.nonbusiness_losses",
            QuestionKind::Money,
            "income",
            "income",
            "f461",
            "Non-business losses reported on Form 461 Part I lines 1-8 (other than line 3; positive)",
            "Added back on Form 461 line 11.",
            "irs.dft.f461.2026, Line 11",
        ),
        // --- Form 8814 Parents' Election ---
        (
            "us.f8814.parent_qualifies",
            QuestionKind::Bool,
            "income",
            "income",
            "f8814",
            "Taxpayer meets Form 8814 qualifying-parent requirements",
            "Parent must satisfy IRC § 1(g)(7) filing/support rules to include child unearned income.",
            "irs.dft.i8814.2026, pp. 2-3",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, section, label)
                .with_help(help)
                .with_citation(cite)
                .with_stage(stage)
                .with_topic(topic),
        );
    }

    for idx in 0..3 {
        let n = idx + 1;
        for (suffix, kind, label, help) in [
            (
                "special_needs",
                QuestionKind::Bool,
                format!("Adopted child {n}: special needs determination"),
                "State/DC or Indian tribal special-needs adoption determination.",
            ),
            (
                "foreign_child",
                QuestionKind::Bool,
                format!("Adopted child {n}: foreign child"),
                "Foreign adoptions are claimed only in the year final or later.",
            ),
            (
                "final_in_2026",
                QuestionKind::Bool,
                format!("Adopted child {n}: adoption became final in 2026"),
                "Enables 2025+2026 qualified expenses (and special-needs full limit).",
            ),
            (
                "final_before_2026",
                QuestionKind::Bool,
                format!("Adopted child {n}: adoption became final before 2026"),
                "Allows 2026 post-finalization qualified expenses.",
            ),
            (
                "shared_credit_limit",
                QuestionKind::Money,
                format!("Adopted child {n}: divided Form 8839 line 2 credit limit"),
                "Optional per-child dollar cap when dividing the $17,670 limit.",
            ),
            (
                "shared_exclusion_limit",
                QuestionKind::Money,
                format!("Adopted child {n}: divided Form 8839 line 19 exclusion limit"),
                "Optional per-child dollar cap when dividing the $17,670 exclusion limit.",
            ),
            (
                "l3",
                QuestionKind::Money,
                format!("Adopted child {n}: prior-year expenses claimed (line 3)"),
                "Sum of Form 8839 lines 3 and 6 from prior returns for this child.",
            ),
            (
                "qualified_expenses",
                QuestionKind::Money,
                format!("Adopted child {n}: unreimbursed qualified adoption expenses"),
                "Direct Form 8839 line 5 qualified expenses when not entered by year.",
            ),
            (
                "expenses_paid_2025",
                QuestionKind::Money,
                format!("Adopted child {n}: qualified adoption expenses paid in 2025"),
                "2025 payments eligible for the 2026 Form 8839.",
            ),
            (
                "expenses_paid_2026",
                QuestionKind::Money,
                format!("Adopted child {n}: qualified adoption expenses paid in 2026"),
                "2026 payments (eligible when adoption finalized in or before 2026).",
            ),
            (
                "expenses_paid_prior_foreign",
                QuestionKind::Money,
                format!("Adopted child {n}: pre-2026 foreign adoption expenses"),
                "Accumulated prior-year foreign expenses allowed upon 2026 finalization.",
            ),
            (
                "l20",
                QuestionKind::Money,
                format!("Adopted child {n}: prior-year employer adoption benefits (line 20)"),
                "Sum of Form 8839 lines 20 and 24 from prior returns.",
            ),
            (
                "l22",
                QuestionKind::Money,
                format!("Adopted child {n}: 2026 employer adoption benefits (W-2 code T)"),
                "Employer adoption benefits allocated to this child.",
            ),
            (
                "prior_year_foreign_benefits",
                QuestionKind::Money,
                format!("Adopted child {n}: prior-year foreign employer benefits"),
                "Triggers Exclusion of Prior Year Benefits Worksheet boundary check.",
            ),
        ] {
            reg.register_question(
                QuestionDef::new(
                    format!("us.f8839.child.{idx}.{suffix}"),
                    kind,
                    "credits",
                    label,
                )
                .with_help(help)
                .with_citation("irs.dft.f8839.2026; irs.dft.i8839.2026")
                .with_stage("credits")
                .with_topic("f8839"),
            );
        }

        for (suffix, kind, label, help) in [
            (
                "elected",
                QuestionKind::Bool,
                format!("Form 8814 child {n}: elect to report child's income on parent return"),
                "Includes child's interest and dividends on parent's Form 1040.",
            ),
            (
                "l1a",
                QuestionKind::Money,
                format!("Form 8814 child {n}: taxable interest (line 1a)"),
                "Child's 2026 taxable interest from Forms 1099-INT.",
            ),
            (
                "l1b",
                QuestionKind::Money,
                format!("Form 8814 child {n}: tax-exempt interest (line 1b)"),
                "Child's 2026 tax-exempt interest.",
            ),
            (
                "l2a",
                QuestionKind::Money,
                format!("Form 8814 child {n}: ordinary dividends (line 2a)"),
                "Child's 2026 ordinary dividends from Forms 1099-DIV.",
            ),
            (
                "l2b",
                QuestionKind::Money,
                format!("Form 8814 child {n}: qualified dividends (line 2b)"),
                "Qualified dividends included in line 2a.",
            ),
            (
                "l3",
                QuestionKind::Money,
                format!("Form 8814 child {n}: capital gain distributions (line 3)"),
                "Capital gain distributions from Forms 1099-DIV Box 2a.",
            ),
            (
                "alaska_pfd",
                QuestionKind::Money,
                format!("Form 8814 child {n}: Alaska Permanent Fund dividends included in line 2a"),
                "Excluded from parent's Form 8960 net investment income.",
            ),
            (
                "private_activity_bond_amt",
                QuestionKind::Money,
                format!("Form 8814 child {n}: specified private activity bond interest"),
                "Flows to parent's Form 6251 line 2g AMT preference.",
            ),
            (
                "special_cap_gain_dist",
                QuestionKind::Money,
                format!("Form 8814 child {n}: 28% / § 1250 / § 1202 capital gain distributions"),
                "Triggers Schedule D rate-group boundary check.",
            ),
            (
                "has_special_cap_gain_dist",
                QuestionKind::Bool,
                format!("Form 8814 child {n}: has 28% / § 1250 / § 1202 distributions"),
                "Triggers Schedule D rate-group boundary check.",
            ),
            (
                "child_has_foreign_account_or_trust",
                QuestionKind::Bool,
                format!("Form 8814 child {n}: foreign financial account or foreign trust"),
                "Requires Schedule B Part III / Form 8938 attribution check.",
            ),
            (
                "age_eligible",
                QuestionKind::Bool,
                format!("Form 8814 child {n}: under age 19 or full-time student under age 24"),
                "Child age requirement under IRC § 1(g)(7).",
            ),
            (
                "files_joint_return",
                QuestionKind::Bool,
                format!("Form 8814 child {n}: files a joint return"),
                "Child filing jointly is ineligible for Form 8814.",
            ),
            (
                "not_joint_return",
                QuestionKind::Bool,
                format!("Form 8814 child {n}: does not file a joint return"),
                "Confirms child does not file a joint return for 2026.",
            ),
            (
                "no_withholding_or_est_tax",
                QuestionKind::Bool,
                format!("Form 8814 child {n}: no federal withholding or estimated tax paid"),
                "Confirms child had no withholding or estimated tax payments.",
            ),
        ] {
            reg.register_question(
                QuestionDef::new(
                    format!("us.f8814.child.{idx}.{suffix}"),
                    kind,
                    "income",
                    label,
                )
                .with_help(help)
                .with_citation("irs.dft.f8814.2026; irs.dft.i8814.2026")
                .with_stage("income")
                .with_topic("f8814"),
            );
        }
    }
}

fn register_phase7_interview(reg: &mut InterviewRegistry) {
    // --- Form 8995-A: Qualified Business Income Deduction ---
    for (id, kind, label, help, cit) in [
        (
            "us.f8995a.prior_loss",
            QuestionKind::Money,
            "Form 8995-A Schedule C line 2: Prior-year qualified business net loss carryforward",
            "Negative amount or loss carryforward entered on Schedule C (Form 8995-A) line 2.",
            "irs.dft.f8995a.2026; irs.dft.i8995a.2026",
        ),
        (
            "us.f8995a.reit_ptp",
            QuestionKind::Money,
            "Form 8995-A line 28: Qualified REIT dividends and PTP income or (loss)",
            "Total qualified REIT dividends and publicly traded partnership income or loss.",
            "irs.dft.f8995a.2026, line 28",
        ),
        (
            "us.f8995a.reit_prior_loss",
            QuestionKind::Money,
            "Form 8995-A line 29: Prior-year qualified REIT/PTP loss carryforward",
            "Qualified REIT dividends and PTP net loss carryforward from prior years.",
            "irs.dft.f8995a.2026, line 29",
        ),
        (
            "us.f8995a.uses_aggregation",
            QuestionKind::Bool,
            "Form 8995-A Schedule B: Electing to aggregate multiple trades or businesses",
            "Marks whether multiple businesses are aggregated under § 1.199A-4.",
            "irs.dft.f8995a.2026; irs.dft.i8995a.2026",
        ),
        (
            "us.f8995a.coop_reduction",
            QuestionKind::Money,
            "Form 8995-A line 14: Schedule D cooperative patron reduction",
            "Agricultural or horticultural cooperative patron reduction under § 199A(b)(7).",
            "irs.dft.f8995a.2026, line 14",
        ),
        (
            "us.f8995a.dpad_199a_g",
            QuestionKind::Money,
            "Form 8995-A line 38: Domestic production activities deduction (§ 199A(g))",
            "Specified agricultural or horticultural cooperative DPAD passed through on Form 1099-PATR.",
            "irs.dft.f8995a.2026, line 38",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(id, kind, "deductions", label)
                .with_help(help)
                .with_citation(cit)
                .with_stage("deductions")
                .with_topic("f8995a"),
        );
    }

    for idx in 0..5 {
        let n = idx + 1;
        for (suffix, kind, label, help) in [
            (
                "qbi_input",
                QuestionKind::Money,
                format!("Form 8995-A business {n}: Qualified business income or (loss)"),
                "Optional explicit QBI override; slot 0 defaults from Schedule C total when omitted.",
            ),
            (
                "is_sstb",
                QuestionKind::Bool,
                format!("Form 8995-A business {n}: Specified service trade or business (SSTB)"),
                "Indicates whether this business is an SSTB subject to § 199A(d)(3) phase-out.",
            ),
            (
                "w2_wages",
                QuestionKind::Money,
                format!("Form 8995-A business {n}: Allocable W-2 wages"),
                "W-2 wages properly allocable to the trade or business (Form 8995-A line 4).",
            ),
            (
                "ubia",
                QuestionKind::Money,
                format!(
                    "Form 8995-A business {n}: Unadjusted basis immediately after acquisition (UBIA)"
                ),
                "UBIA of qualified property held at close of tax year (Form 8995-A line 7).",
            ),
            (
                "is_active",
                QuestionKind::Bool,
                format!(
                    "Form 8995-A business {n}: Material participation (§ 469(h)) for $400 active minimum"
                ),
                "Indicates material participation for the 2026 OBBBA § 199A(i) $400 active QBI minimum.",
            ),
        ] {
            reg.register_question(
                QuestionDef::new(
                    format!("us.f8995a.biz.{idx}.{suffix}"),
                    kind,
                    "deductions",
                    label,
                )
                .with_help(help)
                .with_citation("irs.dft.f8995a.2026; irs.dft.i8995a.2026")
                .with_stage("deductions")
                .with_topic("f8995a"),
            );
        }
    }

    // --- Form 8615: Tax for Certain Children Who Have Unearned Income ---
    for (id, kind, label, help, cit) in [
        (
            "us.f8615.force_apply",
            QuestionKind::Bool,
            "Form 8615: Explicitly compute kiddie tax",
            "Forces Form 8615 computation when age/support inputs are omitted.",
            "irs.dft.f8615.2026; irs.dft.i8615.2026",
        ),
        (
            "us.f8615.both_parents_deceased",
            QuestionKind::Bool,
            "Form 8615: Both parents deceased before end of 2026",
            "Form 8615 does not apply if neither parent was alive at year-end.",
            "irs.dft.i8615.2026, p. 1",
        ),
        (
            "us.f8615.unearned_input",
            QuestionKind::Money,
            "Form 8615 line 1: Child's unearned income override",
            "Optional override for Form 8615 line 1; defaults to Alternate Worksheet computation.",
            "irs.dft.f8615.2026, line 1; irs.dft.i8615.2026, p. 5",
        ),
        (
            "us.f8615.total_support",
            QuestionKind::Money,
            "Form 8615: Child's total support for 2026",
            "Total support received in 2026 used for the IRC § 1(g)(2)(A) half-support test.",
            "irs.dft.i8615.2026, p. 1",
        ),
        (
            "us.f8615.directly_connected_itemized",
            QuestionKind::Money,
            "Form 8615 line 2: Itemized deductions directly connected with unearned income",
            "Used in Form 8615 line 2 ($1,350 + directly connected itemized vs. $2,700).",
            "irs.dft.f8615.2026, line 2",
        ),
        (
            "us.f8615.parent_taxable_income",
            QuestionKind::Money,
            "Form 8615 line 6: Parent's taxable income (Form 1040 line 15)",
            "Required when Form 8615 applies.",
            "irs.dft.f8615.2026, line 6",
        ),
        (
            "us.f8615.parent_filing_status",
            QuestionKind::Text,
            "Form 8615: Parent's filing status (single / mfj / mfs / hoh / qss)",
            "Required to compute parent's hypothetical tax on combined net unearned income.",
            "irs.dft.i8615.2026, line 9",
        ),
        (
            "us.f8615.parent_regular_tax_override",
            QuestionKind::Money,
            "Form 8615 line 10: Parent's regular tax override",
            "Optional override for Form 8615 line 10 when parent's tax uses special schedules.",
            "irs.dft.f8615.2026, line 10",
        ),
        (
            "us.f8615.parent_qdcg",
            QuestionKind::Money,
            "Form 8615: Parent's qualified dividends and net capital gains",
            "Marks presence of parent QDCG/capital gains requiring Qualified Dividends & Capital Gain Worksheet.",
            "irs.dft.i8615.2026, p. 6",
        ),
        (
            "us.f8615.sibling_line5_total",
            QuestionKind::Money,
            "Form 8615 line 7: Total Form 8615 line 5 from all other children",
            "Net unearned income of siblings also filing Form 8615 under the same parent return.",
            "irs.dft.f8615.2026, line 7",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(id, kind, "taxes", label)
                .with_help(help)
                .with_citation(cit)
                .with_stage("taxes")
                .with_topic("f8615"),
        );
    }

    // --- Form 2555: Foreign Earned Income ---
    for (id, kind, label, help, cit) in [
        (
            "us.f2555.elected",
            QuestionKind::Bool,
            "Form 2555: Electing foreign earned income and/or housing exclusion",
            "Explicitly marks Form 2555 as elected even when income lines are zero.",
            "irs.dft.f2555.2026; irs.dft.i2555.2026",
        ),
        (
            "us.f2555.qualifies_test",
            QuestionKind::Bool,
            "Form 2555: Satisfies bona fide residence or physical presence (330-day) test",
            "Confirm taxpayer meets IRC § 911(d)(1) bona fide residence or physical presence test.",
            "irs.dft.f2555.2026, Parts II-III",
        ),
        (
            "us.f2555.qualifying_days",
            QuestionKind::Count,
            "Form 2555 lines 31/38: Days in qualifying period falling within 2026",
            "Number of qualifying days in 2026 (defaults to 365 when omitted).",
            "irs.dft.f2555.2026, lines 31 & 38",
        ),
        (
            "us.f2555.l19",
            QuestionKind::Money,
            "Form 2555 line 19: Foreign wages, salaries, and bonuses",
            "Total foreign wages/salaries earned while bona fide resident or physically present.",
            "irs.dft.f2555.2026, line 19",
        ),
        (
            "us.f2555.l20a",
            QuestionKind::Money,
            "Form 2555 line 20a: Business or farm personal service share",
            "Allowable share of income for personal services performed in a business or farm.",
            "irs.dft.f2555.2026, line 20a",
        ),
        (
            "us.f2555.l20b",
            QuestionKind::Money,
            "Form 2555 line 20b: Partnership personal service share",
            "Allowable share of partnership income for personal services.",
            "irs.dft.f2555.2026, line 20b",
        ),
        (
            "us.f2555.l21a",
            QuestionKind::Money,
            "Form 2555 line 21a: Noncash home (lodging) furnished",
            "Fair market value of employer-provided lodging.",
            "irs.dft.f2555.2026, line 21a",
        ),
        (
            "us.f2555.l21b",
            QuestionKind::Money,
            "Form 2555 line 21b: Noncash meals furnished",
            "Fair market value of employer-provided meals.",
            "irs.dft.f2555.2026, line 21b",
        ),
        (
            "us.f2555.l21c",
            QuestionKind::Money,
            "Form 2555 line 21c: Noncash car furnished",
            "Fair market value of employer-provided automobile.",
            "irs.dft.f2555.2026, line 21c",
        ),
        (
            "us.f2555.l21d",
            QuestionKind::Money,
            "Form 2555 line 21d: Other noncash foreign earned income",
            "Other noncash property or facilities furnished by employer.",
            "irs.dft.f2555.2026, line 21d",
        ),
        (
            "us.f2555.l22g_input",
            QuestionKind::Money,
            "Form 2555 line 22g: Foreign allowances and reimbursements",
            "Cost-of-living, overseas differential, housing, education, and home leave allowances.",
            "irs.dft.f2555.2026, line 22g",
        ),
        (
            "us.f2555.l23",
            QuestionKind::Money,
            "Form 2555 line 23: Other foreign earned income",
            "Other qualifying foreign earned income not listed on lines 19-22.",
            "irs.dft.f2555.2026, line 23",
        ),
        (
            "us.f2555.l25",
            QuestionKind::Money,
            "Form 2555 line 25: § 119 excludable employer meals and lodging",
            "Portion of meals/lodging excluded under IRC § 119.",
            "irs.dft.f2555.2026, line 25",
        ),
        (
            "us.f2555.claiming_housing",
            QuestionKind::Bool,
            "Form 2555 Part VI/IX: Claiming foreign housing exclusion or deduction",
            "Enable Part VI foreign housing exclusion / Part IX foreign housing deduction.",
            "irs.dft.f2555.2026, Part VI",
        ),
        (
            "us.f2555.l28",
            QuestionKind::Money,
            "Form 2555 line 28: Qualified foreign housing expenses",
            "Reasonable foreign housing expenses paid or incurred for 2026.",
            "irs.dft.f2555.2026, line 28",
        ),
        (
            "us.f2555.l29b_override",
            QuestionKind::Money,
            "Form 2555 line 29b: Notice 2026-25 high-cost locality housing limit override",
            "Optional annualized high-cost locality limit; defaults to $39,870 general limit.",
            "irs.dft.f2555.2026, line 29b; irs.dft.i2555.2026",
        ),
        (
            "us.f2555.l34",
            QuestionKind::Money,
            "Form 2555 line 34: Employer-provided foreign earned amounts",
            "Total employer-provided amounts used to split housing between exclusion and deduction.",
            "irs.dft.f2555.2026, line 34",
        ),
        (
            "us.f2555.l44",
            QuestionKind::Money,
            "Form 2555 line 44: Deductions allowed in figuring AGI allocable to excluded income",
            "Schedule 1 / business deductions allocable to excluded income that reduce line 43.",
            "irs.dft.f2555.2026, line 44",
        ),
        (
            "us.f2555.l49_prior_carryover",
            QuestionKind::Money,
            "Form 2555 line 49: Unabsorbed 2025 foreign housing deduction carryover",
            "1-year carryover of unused 2025 foreign housing deduction (subject to line 47 limit).",
            "irs.dft.f2555.2026, line 49",
        ),
        (
            "us.f2555.feitw_disallowed_itemized",
            QuestionKind::Money,
            "FEITW line 2b: Disallowed itemized deductions/exclusions related to excluded income",
            "Line 2b reduction on Form 1040 Foreign Earned Income Tax Worksheet.",
            "irs.i1040gi.2026, p. 41",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(id, kind, "income", label)
                .with_help(help)
                .with_citation(cit)
                .with_stage("income")
                .with_topic("f2555"),
        );
    }
}

fn register_f8962_interview(reg: &mut InterviewRegistry) {
    for (fact, kind, label, help, cite) in [
        (
            "us.f8962.filed",
            QuestionKind::Bool,
            "Enrolled in Health Insurance Marketplace coverage (Form 1095-A / Form 8962)",
            "Check Yes if you received a non-VOID Form 1095-A or are reconciling APTC / claiming PTC.",
            "irs.dft.i8962.2026, pp. 2-3",
        ),
        (
            "us.f8962.state",
            QuestionKind::Text,
            "Form 8962 FPL state (AK, HI, or other 2-letter code)",
            "Determines Table 1-1 (48 states & DC), Table 1-2 (Alaska), or Table 1-3 (Hawaii) Federal Poverty Line.",
            "irs.dft.i8962.2026, p. 10",
        ),
        (
            "us.f8962.l2b",
            QuestionKind::Money,
            "Form 8962 line 2b: Dependents' modified AGI",
            "Include modified AGI of claimed dependents who are required to file a 2026 tax return.",
            "irs.dft.i8962.2026, p. 9",
        ),
        (
            "us.f8962.mfs_exception",
            QuestionKind::Bool,
            "Form 8962 Box A: MFS victim of domestic abuse or spousal abandonment exception",
            "Allows eligible Married Filing Separately taxpayers to claim PTC without filing jointly.",
            "irs.dft.i8962.2026, p. 7",
        ),
        (
            "us.f8962.estimated_100_fpl_exception",
            QuestionKind::Bool,
            "Form 8962 <100% FPL exception: Marketplace estimated >=100% FPL at enrollment and paid APTC",
            "Applies only if APTC was paid for at least 1 month and all 5 conditions on p. 10 are met.",
            "irs.dft.i8962.2026, pp. 10-11",
        ),
        (
            "us.1095a.*.annual.a",
            QuestionKind::Money,
            "Form 1095-A * Line 33 Col A: Annual enrollment premiums",
            "Use Annual totals only when monthly amounts are identical across all 12 months; otherwise enter monthly amounts.",
            "irs.f1095a.2025, p. 1; irs.dft.i8962.2026, p. 15",
        ),
        (
            "us.1095a.*.annual.b",
            QuestionKind::Money,
            "Form 1095-A * Line 33 Col B: Annual applicable SLCSP premium",
            "Second lowest cost silver plan annual total from Form 1095-A Line 33 Column B.",
            "irs.f1095a.2025, p. 1",
        ),
        (
            "us.1095a.*.annual.c",
            QuestionKind::Money,
            "Form 1095-A * Line 33 Col C: Annual advance PTC (APTC)",
            "Total advance credit payments from Form 1095-A Line 33 Column C.",
            "irs.f1095a.2025, p. 1",
        ),
    ] {
        reg.register_question(
            QuestionDef::new(fact, kind, "credits", label)
                .with_help(help)
                .with_citation(cite)
                .with_stage("credits")
                .with_topic("f8962"),
        );
    }
}

fn register_repeat_groups(reg: &mut InterviewRegistry) {
    reg.register_group(
        RepeatGroupDef::new("us.person", "us.person", "household", "Household person", 4)
            .owning("us.person.{i}.")
            .owning("id.dependent.{i}.")
            .with_help("Add each dependent or qualifying person in your household (up to 4).")
            .with_citation("irs.f1040.2025, Dependents"),
    );
    reg.register_group(
        RepeatGroupDef::new("us.edu.student", "us.edu.student", "credits", "Student", 5)
            .owning("us.edu.student.{i}.")
            .owning("id.edu.student.{i}.")
            .with_help("Add each student for whom you claim Form 8863 education credits (up to 5).")
            .with_citation("irs.dft.i8863.2026"),
    );
    reg.register_group(
        RepeatGroupDef::new("us.schc", "us.schc", "income", "Business", 5)
            .owning("us.schc.{i}.")
            .owning("us.f7206.{i}.")
            .referenced_by("us.1099-nec.*.box1", "us.1099-nec.*.schc")
            .referenced_by("us.1099-k.*.box1a", "us.1099-k.*.schc")
            .with_help("Add each sole-proprietor business reported on Schedule C (up to 5).")
            .with_citation("irs.i1040sc.2025"),
    );
    reg.register_group(
        RepeatGroupDef::new(
            "us.schc.vehicle",
            "us.schc.{p}.vehicle",
            "income",
            "Vehicle",
            1,
        )
        .with_parent("us.schc")
        .owning("us.schc.{p}.vehicle.{i}.")
        .with_help("Add the vehicle used in this business (1 per Schedule C business).")
        .with_citation("irs.i1040sc.2025"),
    );
    reg.register_group(
        RepeatGroupDef::new(
            "us.rental.property",
            "us.rental.property",
            "income",
            "Rental property",
            super::sche::MAX_RENTAL_PROPERTIES,
        )
        .owning("us.rental.property.{i}.")
        .with_direct_set_compat()
        .with_help("Add each residential rental real estate property reported on Schedule E Part I (up to 3).")
        .with_citation("irs.dft.f1040se.2026"),
    );
    reg.register_group(
        RepeatGroupDef::new(
            "us.k1",
            "us.k1",
            "income",
            "Schedule K-1",
            super::k1::MAX_K1_FORMS,
        )
        .owning("us.k1.{i}.")
        .with_direct_set_compat()
        .with_help("Add each Schedule K-1 from a Partnership (1065), S Corporation (1120-S), or Estate/Trust (1041) (up to 5).")
        .with_citation("irs.dft.i1065sk1.2026; irs.dft.i1120ssk.2026; irs.dft.i1041sk1.2026"),
    );
    reg.register_group(
        RepeatGroupDef::new(
            "us.1095a",
            "us.1095a",
            "credits",
            "Form 1095-A Policy",
            super::f8962::MAX_1095A,
        )
        .owning("us.1095a.{i}.")
        .with_direct_set_compat()
        .with_help("Add each Health Insurance Marketplace Form 1095-A statement (up to 5).")
        .with_citation("irs.f1095a.2025; irs.dft.i8962.2026"),
    );
}
