//! Full-year resident New York State Form IT-201 rules for tax year 2025.
//!
//! Rules follow official NYS-DTF instructions and forms: `nys.it201i.2025`,
//! `nys.taxtables-it201.2025`, and `nys.blank.it201.2025`.

use crate::{FilingStatus, Params, nys_household_credit, nys_tax};
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::Money;
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};

const IT201: &str = "Form IT-201 (2025); IT-201-I (2025)";
const IT201_HEADER: &str = "Form IT-201 Page 1; IT-201-I (2025) pp.4–6";
const IT201_INC: &str = "Form IT-201 Page 2; IT-201-I (2025) p.7";
const IT201_ADD: &str = "Form IT-201 Page 2; IT-201-I (2025) pp.7–8";
const IT201_SUB: &str = "Form IT-201 Page 2; IT-201-I (2025) pp.8–10";
const IT201_DED: &str = "Form IT-201 Page 2; IT-201-I (2025) p.11";
const IT201_TAX: &str =
    "Form IT-201 Page 3; IT-201-I (2025) pp.12–13, 33–39; nys.taxtables-it201.2025";
const IT201_LOCAL: &str = "Form IT-201 Page 3; IT-201-I (2025) pp.13–18";
const IT201_TAXES: &str = "Form IT-201 Page 3; IT-201-I (2025) pp.18–19";
const IT201_PMT: &str = "Form IT-201 Page 4; IT-201-I (2025) pp.21–22";
const IT201_BAL: &str = "Form IT-201 Page 4; IT-201-I (2025) pp.22–25";
const NYC_IT201: &str = "Form IT-201 (2025) Items E, F; IT-201-I (2025) p.5";
const IT213_CITE: &str = "Form IT-213 (2025); IT-213-I (2025) p.1; Tax Law § 606(c-1)";
const IT214_CITE: &str = "Form IT-214 (2025); IT-214-I (2025) p.1; Tax Law § 606(e)";
const IT215_CITE: &str = "Form IT-215 (2025); IT-215-I (2025) p.1; Tax Law §§ 606(d), 1310(f)";
const IT216_CITE: &str = "Form IT-216 (2025); IT-216-I (2025) p.1; Tax Law § 606(c)";
const IT272_CITE: &str = "Form IT-272 (2025); IT-272-I (2025) p.1; Tax Law § 606(t)";
const IT196_CITE: &str = "Form IT-196 (2025); IT-196-I (2025); Tax Law § 615";
const IT225_CITE: &str = "Form IT-225 (2025); IT-225-I (2025); Tax Law § 612";
const IT112R_CITE: &str = "Form IT-112-R (2025); IT-112-R-I (2025)";
const IT201ATT_CITE: &str = "Form IT-201-ATT (2025); IT-201-I (2025) pp. 12–13, 28–30";

/// New York State TY2025 full-year resident module (Form IT-201, NY-1 scope).
pub struct NewYork2025;

impl StateModule for NewYork2025 {
    fn state_code(&self) -> &str {
        "ny"
    }

    fn display_name(&self) -> &str {
        "New York"
    }

    fn tax_year(&self) -> u32 {
        2025
    }

    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        &[
            ResidencyKind::FullYearResident,
            ResidencyKind::PartYearResident,
            ResidencyKind::Nonresident,
        ]
    }

    fn tax_regime(&self) -> StateTaxRegime {
        StateTaxRegime::Progressive
    }

    fn primary_form(&self) -> Option<&str> {
        Some("ny.it201")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ny.it201",
                "Form IT-201 — New York Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "ny.it196",
                "Form IT-196 — New York Resident, Nonresident, and Part-Year Resident Itemized Deductions",
            ),
            StateFormMeta::new("ny.it225", "Form IT-225 — New York State Modifications"),
            StateFormMeta::new(
                "ny.it213",
                "Form IT-213 — Claim for Empire State Child Credit",
            ),
            StateFormMeta::new(
                "ny.it214",
                "Form IT-214 — Claim for Real Property Tax Credit",
            ),
            StateFormMeta::new("ny.it215", "Form IT-215 — Claim for Earned Income Credit"),
            StateFormMeta::new(
                "ny.it216",
                "Form IT-216 — Claim for Child and Dependent Care Credit",
            ),
            StateFormMeta::new(
                "ny.it272",
                "Form IT-272 — Claim for College Tuition Credit or Itemized Deduction",
            ),
            StateFormMeta::new(
                "ny.y203",
                "Form Y-203 — Yonkers Nonresident Earnings Tax Return",
            ),
            StateFormMeta::new(
                "ny.it112r",
                "Form IT-112-R — New York State Resident Credit",
            ),
            StateFormMeta::new(
                "ny.it201att",
                "Form IT-201-ATT — Other Tax Credits and Taxes",
            ),
            StateFormMeta::new(
                "ny.it203",
                "Form IT-203 — Nonresident and Part-Year Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "ny.it203b",
                "Form IT-203-B — Nonresident and Part-Year Resident Income Allocation and College Tuition Itemized Deduction",
            ),
            StateFormMeta::new(
                "ny.it203att",
                "Form IT-203-ATT — Other Tax Credits and Taxes",
            ),
            StateFormMeta::new(
                "ny.it360_1",
                "Form IT-360.1 — Change of City Resident Status",
            ),
            StateFormMeta::new(
                "ny.it2105_9",
                "Form IT-2105.9 — Underpayment of Estimated Tax by Individuals and Fiduciaries",
            ),
            StateFormMeta::new(
                "ny.it209",
                "Form IT-209 — Claim for Noncustodial Parent New York State Earned Income Credit",
            ),
            StateFormMeta::new(
                "ny.it227",
                "Form IT-227 — New York State Voluntary Contributions",
            ),
        ]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        registry.add_section("new_york", "New York resident return");

        static INPUT_IDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        let ids = INPUT_IDS.get_or_init(|| {
            let mut catalog = Graph::new();
            if self.register_rules(&mut catalog).is_err() {
                return Vec::new();
            }
            catalog
                .derived_defs()
                .values()
                .flat_map(|def| def.dependencies.iter())
                .filter(|id| {
                    id.starts_with("ny.")
                        && !id.contains('*')
                        && !catalog.derived_defs().contains_key(*id)
                })
                .cloned()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect()
        });

        for id in ids {
            let kind = if id.ends_with("count")
                || id.ends_with("days_spent")
                || id.contains("months_lived")
            {
                QuestionKind::Count
            } else if id.contains("account_type")
                || id.ends_with("choice")
                || id.ends_with("exception")
                || id.ends_with("residency")
                || id.ends_with("filing_status")
                || id.ends_with("status")
            {
                QuestionKind::Choice
            } else if id.ends_with("name")
                || id.ends_with("code")
                || id.contains("special_condition_code")
            {
                QuestionKind::Text
            } else if id.ends_with("date") {
                QuestionKind::Date
            } else if [
                "can_be_claimed",
                "full_year",
                "is_foreign",
                "living_quarters",
                "pay_by_",
                "worked_in_",
                "foreign_financial_account",
            ]
            .iter()
            .any(|part| id.contains(part))
            {
                QuestionKind::Bool
            } else {
                QuestionKind::Money
            };
            let label = id.replace(['.', '_'], " ");
            registry.register_question(ny_question(id.clone(), kind, label));
        }

        for (id, kind, label) in [
            (
                "ny.county",
                QuestionKind::Text,
                "New York State permanent home county name as of Dec 31, 2025",
            ),
            (
                "ny.school_district.name",
                QuestionKind::Text,
                "School district name",
            ),
            (
                "ny.school_district.code",
                QuestionKind::Text,
                "3-digit school district code",
            ),
            (
                "ny.residency",
                QuestionKind::Choice,
                "New York residency (full_year_resident, part_year_resident, nonresident)",
            ),
            (
                "ny.sales_use_tax",
                QuestionKind::Money,
                "Sales or compensating use tax owed (mandatory entry, enter 0 if none)",
            ),
        ] {
            registry.register_question(ny_question(id, kind, label));
        }

        // NYC residency and verification items (Items E & F)
        for (id, kind, label) in [
            (
                "ny.nyc.full_year_resident",
                QuestionKind::Bool,
                "Were you a New York City resident for all of 2025? (Item E)",
            ),
            (
                "ny.nyc_resident",
                QuestionKind::Choice,
                "New York City residency status (full_year, part_year, nonresident)",
            ),
            (
                "ny.nyc.months_lived_taxpayer",
                QuestionKind::Count,
                "Number of months taxpayer lived in NYC during 2025 (Item F(1))",
            ),
            (
                "ny.nyc.months_lived_spouse",
                QuestionKind::Count,
                "Number of months spouse lived in NYC during 2025 (Item F(2))",
            ),
            (
                "ny.nyc.living_quarters",
                QuestionKind::Bool,
                "Did you or your spouse maintain living quarters in NYC? (Item E(1))",
            ),
            (
                "ny.nyc.days_spent",
                QuestionKind::Count,
                "Number of days spent in NYC during 2025 (Item E(2))",
            ),
            (
                "ny.mfs_spouse_federal_agi",
                QuestionKind::Money,
                "Spouse federal adjusted gross income on separate return",
            ),
            (
                "ny.mfs_spouse_dependents_count",
                QuestionKind::Count,
                "Number of dependents claimed on spouse separate return",
            ),
            (
                "ny.nyc.tax_withheld",
                QuestionKind::Money,
                "Direct New York City tax withheld override",
            ),
            (
                "ny.nyc.part_year_tax_it360_1",
                QuestionKind::Money,
                "Part-year NYC resident tax from Form IT-360.1",
            ),
            (
                "ny.nyc.other_taxes_it201att",
                QuestionKind::Money,
                "Other NYC taxes from Form IT-201-ATT line 34",
            ),
            (
                "ny.nyc.nonrefundable_credits_it201att",
                QuestionKind::Money,
                "NYC nonrefundable credits from Form IT-201-ATT line 10",
            ),
        ] {
            registry.register_question(ny_question_with_citation(id, kind, label, NYC_IT201));
        }

        // Form IT-213: Empire State child credit
        for (id, kind, label) in [
            (
                "ny.it213.claim_credit",
                QuestionKind::Bool,
                "Claim Empire State child credit (Form IT-213)",
            ),
            (
                "ny.it213.l1",
                QuestionKind::Count,
                "Number of qualifying children under age 4 (Form IT-213 line 1)",
            ),
            (
                "ny.it213.l3",
                QuestionKind::Count,
                "Number of qualifying children age 4 to 16 (Form IT-213 line 3)",
            ),
            (
                "ny.empire_state_child_credit_it213",
                QuestionKind::Money,
                "Empire State child credit direct amount override",
            ),
        ] {
            registry.register_question(ny_question_with_citation(id, kind, label, IT213_CITE));
        }
        for i in 0..4 {
            for (sub, kind, label_suf) in [
                ("name.first", QuestionKind::Text, "first name"),
                ("name.mi", QuestionKind::Text, "middle initial"),
                ("name.last", QuestionKind::Text, "last name"),
                ("name.suffix", QuestionKind::Text, "suffix"),
                ("ssn", QuestionKind::Text, "SSN or ITIN"),
                ("dob", QuestionKind::Date, "date of birth"),
                ("age_dec31", QuestionKind::Count, "age on Dec 31, 2025"),
            ] {
                registry.register_question(ny_question_with_citation(
                    format!("ny.it213.child.{i}.{sub}"),
                    kind,
                    format!("Qualifying child {i} {label_suf} (Form IT-213)"),
                    IT213_CITE,
                ));
                registry.register_question(ny_question_with_citation(
                    format!("ny.it213.part2.child.{i}.{sub}"),
                    kind,
                    format!("Part 2 qualifying child {i} {label_suf} (Form IT-213)"),
                    IT213_CITE,
                ));
            }
        }

        // Form IT-214: Real property tax credit
        for (id, kind, label) in [
            (
                "ny.it214.claim_credit",
                QuestionKind::Bool,
                "Claim real property tax credit (Form IT-214)",
            ),
            (
                "ny.it214.residence_same_six_months",
                QuestionKind::Bool,
                "Occupied same NY residence for at least 6 months (Form IT-214 line 2)",
            ),
            (
                "ny.it214.property_value_over_85k",
                QuestionKind::Bool,
                "Real property market value exceeded $85,000 (Form IT-214 line 3)",
            ),
            (
                "ny.it214.claimed_as_dependent",
                QuestionKind::Bool,
                "Can be claimed as a dependent on another return (Form IT-214 line 4)",
            ),
            (
                "ny.it214.exempt_public_housing",
                QuestionKind::Bool,
                "Residence completely exempt from real property taxes (Form IT-214 line 5)",
            ),
            (
                "ny.it214.nursing_home",
                QuestionKind::Bool,
                "Lived in a nursing home during 2025 (Form IT-214 line 6)",
            ),
            (
                "ny.it214.senior_65_or_older",
                QuestionKind::Bool,
                "Taxpayer, spouse, or dependent age 65 or older on Jan 1, 2026 (Form IT-214 line 7)",
            ),
            (
                "ny.it214.occupancy_type",
                QuestionKind::Choice,
                "Occupancy type (homeowner, renter, or both)",
            ),
            (
                "ny.it214.total_rent_paid",
                QuestionKind::Money,
                "Total rent paid during 2025 (Form IT-214 line 11)",
            ),
            (
                "ny.it214.rent_includes_utilities",
                QuestionKind::Choice,
                "Rent included heat, gas, electricity, or furnishings (Form IT-214 line 12)",
            ),
            (
                "ny.it214.months_rent_paid",
                QuestionKind::Count,
                "Number of months rent was paid in 2025 (Form IT-214 line 13)",
            ),
            (
                "ny.it214.real_property_taxes_paid",
                QuestionKind::Money,
                "Real property taxes paid during 2025 less STAR credit (Form IT-214 line 15)",
            ),
            (
                "ny.it214.special_assessments",
                QuestionKind::Money,
                "Special assessments paid during 2025 (Form IT-214 line 16)",
            ),
            (
                "ny.real_property_tax_credit_it214",
                QuestionKind::Money,
                "Real property tax credit direct amount override",
            ),
        ] {
            registry.register_question(ny_question_with_citation(id, kind, label, IT214_CITE));
        }

        // Form IT-215: Earned income credit
        for (id, kind, label) in [
            (
                "ny.it215.claim_credit",
                QuestionKind::Bool,
                "Claim New York State earned income credit (Form IT-215)",
            ),
            (
                "ny.it215.claimed_federal_eic",
                QuestionKind::Bool,
                "Claimed federal EIC on Form 1040 line 27a (Form IT-215 line 1)",
            ),
            (
                "ny.it215.l1",
                QuestionKind::Bool,
                "Claimed federal EIC on Form 1040 line 27a (Form IT-215 line 1)",
            ),
            (
                "ny.it215.l2",
                QuestionKind::Bool,
                "Federal investment income exceeded limit (Form IT-215 line 2)",
            ),
            (
                "ny.it215.mfs_qualifies_unmarried",
                QuestionKind::Bool,
                "MFS qualifies to be treated as unmarried for EIC (Form IT-215 line 1a)",
            ),
            (
                "ny.it215.irs_computing_federal_eic",
                QuestionKind::Bool,
                "Asked IRS to calculate federal EIC",
            ),
            (
                "ny.it215.medicaid_waiver_payments_excluded",
                QuestionKind::Money,
                "Medicaid waiver payments excluded on federal return (Form IT-215 line 7)",
            ),
            (
                "ny.it215.business_income_loss",
                QuestionKind::Money,
                "Net business income or loss from federal EIC Worksheet B (Form IT-215 line 8)",
            ),
            (
                "ny.it215.business_ein",
                QuestionKind::Text,
                "EIN for primary business activity (Form IT-215 line 8)",
            ),
            (
                "ny.it215.wsb.resident_credit",
                QuestionKind::Money,
                "Worksheet B resident credit from Form IT-112-R/IT-112-C",
            ),
            (
                "ny.it215.wsb.accumulation_distribution_credit",
                QuestionKind::Money,
                "Worksheet B accumulation distribution credit",
            ),
            (
                "ny.it215.wsa.l3",
                QuestionKind::Money,
                "Worksheet A line 3 earned income",
            ),
            (
                "ny.nys_earned_income_credit_it215",
                QuestionKind::Money,
                "NYS earned income credit direct amount override",
            ),
            (
                "ny.nyc_earned_income_credit_it215",
                QuestionKind::Money,
                "NYC earned income credit direct amount override",
            ),
        ] {
            registry.register_question(ny_question_with_citation(id, kind, label, IT215_CITE));
        }
        for i in 0..4 {
            for (sub, kind, label_suf) in [
                ("name.first", QuestionKind::Text, "first name"),
                ("name.mi", QuestionKind::Text, "middle initial"),
                ("name.last", QuestionKind::Text, "last name"),
                ("name.suffix", QuestionKind::Text, "suffix"),
                ("relationship", QuestionKind::Text, "relationship"),
                ("ssn", QuestionKind::Text, "SSN"),
                ("dob", QuestionKind::Date, "date of birth"),
                (
                    "months_lived_with_taxpayer",
                    QuestionKind::Count,
                    "months lived with taxpayer",
                ),
                (
                    "full_time_student",
                    QuestionKind::Bool,
                    "was a full-time student",
                ),
                (
                    "person_with_disability",
                    QuestionKind::Bool,
                    "was permanently and totally disabled",
                ),
            ] {
                registry.register_question(ny_question_with_citation(
                    format!("ny.it215.child.{i}.{sub}"),
                    kind,
                    format!("Qualifying child {i} {label_suf} (Form IT-215)"),
                    IT215_CITE,
                ));
            }
        }

        // Form IT-216: Child and dependent care credit
        for (id, kind, label) in [
            (
                "ny.it216.claim_credit",
                QuestionKind::Bool,
                "Claim child and dependent care credit (Form IT-216)",
            ),
            (
                "ny.it216.mfs_separate_head_of_household",
                QuestionKind::Bool,
                "MFS qualifies to be treated as unmarried for child care credit",
            ),
            (
                "ny.it216.l1",
                QuestionKind::Bool,
                "MFS qualifying unmarried check (Form IT-216 line 1)",
            ),
            (
                "ny.it216.l3",
                QuestionKind::Count,
                "Total number of qualifying persons (Form IT-216 line 3)",
            ),
            (
                "ny.it216.l3a",
                QuestionKind::Money,
                "Total qualified expenses paid (Form IT-216 line 3a)",
            ),
            (
                "ny.it216.l3b",
                QuestionKind::Money,
                "Dependent care benefits received from Worksheet 1 line 16 (Form IT-216 line 3b)",
            ),
            (
                "ny.it216.l4",
                QuestionKind::Bool,
                "Exemption claimed for all persons (Form IT-216 line 4)",
            ),
            (
                "ny.it216.has_employer_dependent_care_benefits",
                QuestionKind::Bool,
                "Received employer dependent care benefits in 2025",
            ),
            (
                "ny.it216.ws1.benefits_received",
                QuestionKind::Money,
                "Total dependent care benefits received in 2025 (W-2 Box 10)",
            ),
            (
                "ny.it216.ws1.grace_period_carryover",
                QuestionKind::Money,
                "Prior year benefits carried over and used during grace period",
            ),
            (
                "ny.it216.ws1.forfeited_or_carried_forward",
                QuestionKind::Money,
                "Benefits forfeited or carried forward",
            ),
            (
                "ny.it216.student_or_disabled_spouse_months",
                QuestionKind::Count,
                "Months spouse was full-time student or disabled",
            ),
            (
                "ny.it216.prior_year_expenses_paid_in_2025",
                QuestionKind::Money,
                "Prior year expenses paid in 2025 (PYE)",
            ),
            (
                "ny.child_care_credit_it216",
                QuestionKind::Money,
                "Child and dependent care credit direct amount override",
            ),
        ] {
            registry.register_question(ny_question_with_citation(id, kind, label, IT216_CITE));
        }
        for i in 0..4 {
            for (sub, kind, label_suf) in [
                ("name", QuestionKind::Text, "name"),
                ("street", QuestionKind::Text, "street address"),
                ("city", QuestionKind::Text, "city"),
                ("state", QuestionKind::Text, "state"),
                ("zip", QuestionKind::Text, "ZIP code"),
                ("id_number", QuestionKind::Text, "SSN or EIN"),
                ("amount_paid", QuestionKind::Money, "amount paid"),
            ] {
                registry.register_question(ny_question_with_citation(
                    format!("ny.it216.provider.{i}.{sub}"),
                    kind,
                    format!("Care provider {i} {label_suf} (Form IT-216)"),
                    IT216_CITE,
                ));
            }
            for (sub, kind, label_suf) in [
                ("name.first", QuestionKind::Text, "first name"),
                ("name.mi", QuestionKind::Text, "middle initial"),
                ("name.last", QuestionKind::Text, "last name"),
                ("name.suffix", QuestionKind::Text, "suffix"),
                (
                    "expenses_paid",
                    QuestionKind::Money,
                    "qualified expenses paid",
                ),
                (
                    "is_disabled",
                    QuestionKind::Bool,
                    "was disabled / incapable of self-care",
                ),
                ("ssn", QuestionKind::Text, "SSN"),
                ("dob", QuestionKind::Date, "date of birth"),
                (
                    "under_4_dec31",
                    QuestionKind::Bool,
                    "under age 4 on Dec 31, 2025",
                ),
            ] {
                registry.register_question(ny_question_with_citation(
                    format!("ny.it216.person.{i}.{sub}"),
                    kind,
                    format!("Qualifying person {i} {label_suf} (Form IT-216)"),
                    IT216_CITE,
                ));
            }
        }

        // Form IT-272: College tuition credit
        for (id, kind, label) in [
            (
                "ny.it272.claim_credit",
                QuestionKind::Bool,
                "Claim college tuition credit or itemized deduction (Form IT-272)",
            ),
            (
                "ny.it272.claimed_as_dependent_on_ny",
                QuestionKind::Bool,
                "Claimed as a dependent on another NY return (Form IT-272 line 1)",
            ),
            (
                "ny.it272.full_year_resident",
                QuestionKind::Bool,
                "Full-year New York State resident (Form IT-272 line 2)",
            ),
            (
                "ny.it272.elect_itemized_deduction",
                QuestionKind::Bool,
                "Elect college tuition itemized deduction on Form IT-196 (Form IT-272 line 8)",
            ),
            (
                "ny.it272.l1",
                QuestionKind::Bool,
                "Claimed as a dependent on another NY return (Form IT-272 line 1)",
            ),
            (
                "ny.it272.l2",
                QuestionKind::Bool,
                "Full-year New York State resident (Form IT-272 line 2)",
            ),
            (
                "ny.college_tuition_credit_it272",
                QuestionKind::Money,
                "College tuition credit direct amount override",
            ),
        ] {
            registry.register_question(ny_question_with_citation(id, kind, label, IT272_CITE));
        }
        for i in 0..4 {
            for (sub, kind, label_suf) in [
                ("name.first", QuestionKind::Text, "first name"),
                ("name.mi", QuestionKind::Text, "middle initial"),
                ("name.last", QuestionKind::Text, "last name"),
                ("name.suffix", QuestionKind::Text, "suffix"),
                ("ssn", QuestionKind::Text, "SSN"),
                ("dob", QuestionKind::Date, "date of birth"),
                (
                    "is_dependent",
                    QuestionKind::Bool,
                    "claimed as dependent on NY return",
                ),
                ("college_ein", QuestionKind::Text, "college EIN"),
                ("college_name", QuestionKind::Text, "college name"),
                (
                    "is_undergraduate",
                    QuestionKind::Bool,
                    "undergraduate enrollment expenses",
                ),
                (
                    "tuition_expenses_paid",
                    QuestionKind::Money,
                    "qualified tuition expenses paid",
                ),
                (
                    "scholarships_grants",
                    QuestionKind::Money,
                    "scholarships or grants received",
                ),
            ] {
                registry.register_question(ny_question_with_citation(
                    format!("ny.it272.student.{i}.{sub}"),
                    kind,
                    format!("Eligible student {i} {label_suf} (Form IT-272)"),
                    IT272_CITE,
                ));
            }
        }

        // Form IT-196: Itemized deductions
        for (id, kind, label) in [
            (
                "ny.deduction_choice",
                QuestionKind::Choice,
                "Deduction choice: standard or itemized (Form IT-196)",
            ),
            (
                "ny.it196.l1",
                QuestionKind::Money,
                "Medical and dental expenses (Form IT-196 line 1)",
            ),
            (
                "ny.it196.l2",
                QuestionKind::Money,
                "Federal AGI for medical expense floor (Form IT-196 line 2)",
            ),
            (
                "ny.it196.l5",
                QuestionKind::Money,
                "State and local income or general sales taxes (Form IT-196 line 5)",
            ),
            (
                "ny.it196.l6",
                QuestionKind::Money,
                "State and local real estate taxes (Form IT-196 line 6)",
            ),
            (
                "ny.it196.l7",
                QuestionKind::Money,
                "State and local personal property taxes (Form IT-196 line 7)",
            ),
            (
                "ny.it196.l8",
                QuestionKind::Money,
                "Other deductible taxes (Form IT-196 line 8)",
            ),
            (
                "ny.it196.l10",
                QuestionKind::Money,
                "Home mortgage interest and points reported on Form 1098 (Form IT-196 line 10)",
            ),
            (
                "ny.it196.l11",
                QuestionKind::Money,
                "Home mortgage interest not reported on Form 1098 (Form IT-196 line 11)",
            ),
            (
                "ny.it196.l12",
                QuestionKind::Money,
                "Points not reported on Form 1098 (Form IT-196 line 12)",
            ),
            (
                "ny.it196.l13",
                QuestionKind::Money,
                "Reserved line 13 (Form IT-196 line 13)",
            ),
            (
                "ny.it196.l14",
                QuestionKind::Money,
                "Investment interest expense (Form IT-196 line 14)",
            ),
            (
                "ny.it196.l16",
                QuestionKind::Money,
                "Gifts to charity by cash or check (Form IT-196 line 16)",
            ),
            (
                "ny.it196.l16a",
                QuestionKind::Money,
                "Qualified contributions included in line 16 (Form IT-196 line 16a)",
            ),
            (
                "ny.it196.l17",
                QuestionKind::Money,
                "Gifts to charity other than by cash or check (Form IT-196 line 17)",
            ),
            (
                "ny.it196.l18",
                QuestionKind::Money,
                "Charitable gift carryover from prior year (Form IT-196 line 18)",
            ),
            (
                "ny.it196.l19",
                QuestionKind::Money,
                "Casualty and theft losses (Form IT-196 line 19)",
            ),
            (
                "ny.it196.l21",
                QuestionKind::Money,
                "Unreimbursed employee business expenses (Form IT-196 line 21)",
            ),
            (
                "ny.it196.l22",
                QuestionKind::Money,
                "Job-related education expenses (Form IT-196 line 22)",
            ),
            (
                "ny.it196.l23",
                QuestionKind::Money,
                "Tax preparation fees (Form IT-196 line 23)",
            ),
            (
                "ny.it196.l24",
                QuestionKind::Money,
                "Other expenses for production of income (Form IT-196 line 24)",
            ),
            (
                "ny.it196.union_dues",
                QuestionKind::Money,
                "Union dues included in line 21 subject to addback (Form IT-196)",
            ),
            (
                "ny.it196.l29",
                QuestionKind::Money,
                "Gambling losses (Form IT-196 line 29)",
            ),
            (
                "ny.it196.l30",
                QuestionKind::Money,
                "Casualty and theft losses of income-producing property (Form IT-196 line 30)",
            ),
            (
                "ny.it196.l31",
                QuestionKind::Money,
                "Federal estate tax on income in respect of a decedent (Form IT-196 line 31)",
            ),
            (
                "ny.it196.l32",
                QuestionKind::Money,
                "Deduction for amortizable bond premiums (Form IT-196 line 32)",
            ),
            (
                "ny.it196.l33",
                QuestionKind::Money,
                "Ordinary loss on contingent payment debt instrument (Form IT-196 line 33)",
            ),
            (
                "ny.it196.l34",
                QuestionKind::Money,
                "Deduction for repayment of amounts under claim of right (Form IT-196 line 34)",
            ),
            (
                "ny.it196.l35",
                QuestionKind::Money,
                "Unrecovered investment in pension (Form IT-196 line 35)",
            ),
            (
                "ny.it196.l36",
                QuestionKind::Money,
                "Impairment-related work expenses (Form IT-196 line 36)",
            ),
            (
                "ny.it196.l37",
                QuestionKind::Money,
                "Federal qualified disaster loss (Form IT-196 line 37)",
            ),
            (
                "ny.it196.l38",
                QuestionKind::Money,
                "Other itemized deductions from partnerships (Form IT-196 line 38)",
            ),
            (
                "ny.it196.l41",
                QuestionKind::Money,
                "New York subtraction adjustments to itemized deductions (Form IT-196 line 41)",
            ),
            (
                "ny.it196.l44",
                QuestionKind::Money,
                "New York addition adjustments to itemized deductions (Form IT-196 line 44)",
            ),
            (
                "ny.it196.l48",
                QuestionKind::Money,
                "College tuition itemized deduction (Form IT-196 line 48)",
            ),
        ] {
            registry.register_question(ny_question_with_citation(id, kind, label, IT196_CITE));
        }

        // Form IT-225: New York State Modifications
        for ch in ['a', 'b', 'c', 'd', 'e', 'f', 'g'] {
            // Schedule A Part 1: Individual additions
            registry.register_question(ny_question_with_citation(
                format!("ny.it225.l1{ch}.code"),
                QuestionKind::Text,
                format!("Schedule A Part 1 addition code (Form IT-225 line 1{ch})"),
                IT225_CITE,
            ));
            registry.register_question(ny_question_with_citation(
                format!("ny.it225.l1{ch}.amount"),
                QuestionKind::Money,
                format!("Schedule A Part 1 addition amount (Form IT-225 line 1{ch})"),
                IT225_CITE,
            ));

            // Schedule A Part 2: Entity additions
            registry.register_question(ny_question_with_citation(
                format!("ny.it225.l5{ch}.code"),
                QuestionKind::Text,
                format!("Schedule A Part 2 entity addition code (Form IT-225 line 5{ch})"),
                IT225_CITE,
            ));
            registry.register_question(ny_question_with_citation(
                format!("ny.it225.l5{ch}.amount"),
                QuestionKind::Money,
                format!("Schedule A Part 2 entity addition amount (Form IT-225 line 5{ch})"),
                IT225_CITE,
            ));

            // Schedule B Part 1: Individual subtractions
            registry.register_question(ny_question_with_citation(
                format!("ny.it225.l10{ch}.code"),
                QuestionKind::Text,
                format!("Schedule B Part 1 subtraction code (Form IT-225 line 10{ch})"),
                IT225_CITE,
            ));
            registry.register_question(ny_question_with_citation(
                format!("ny.it225.l10{ch}.amount"),
                QuestionKind::Money,
                format!("Schedule B Part 1 subtraction amount (Form IT-225 line 10{ch})"),
                IT225_CITE,
            ));

            // Schedule B Part 2: Entity subtractions
            registry.register_question(ny_question_with_citation(
                format!("ny.it225.l14{ch}.code"),
                QuestionKind::Text,
                format!("Schedule B Part 2 entity subtraction code (Form IT-225 line 14{ch})"),
                IT225_CITE,
            ));
            registry.register_question(ny_question_with_citation(
                format!("ny.it225.l14{ch}.amount"),
                QuestionKind::Money,
                format!("Schedule B Part 2 entity subtraction amount (Form IT-225 line 14{ch})"),
                IT225_CITE,
            ));
        }

        // Form IT-112-R: New York State Resident Credit
        for (id, kind, label) in [
            (
                "ny.it112r.required",
                QuestionKind::Bool,
                "Claim New York State Resident Credit (Form IT-112-R)",
            ),
            (
                "ny.it112r.other_state",
                QuestionKind::Text,
                "Other state two-letter postal code (Form IT-112-R line 23)",
            ),
            (
                "ny.it112r.locality_name",
                QuestionKind::Text,
                "Other state locality name (Form IT-112-R line 23)",
            ),
            (
                "ny.it112r.col_b.l17",
                QuestionKind::Money,
                "Column B federal adjustments allowed by other jurisdiction (Line 17)",
            ),
            (
                "ny.it112r.col_a.l21",
                QuestionKind::Money,
                "Column A lump-sum capital gain distribution (Line 21)",
            ),
            (
                "ny.it112r.col_b.l21",
                QuestionKind::Money,
                "Column B lump-sum capital gain distribution (Line 21)",
            ),
            (
                "ny.it112r.tax_paid_taxpayer",
                QuestionKind::Money,
                "Income tax imposed on other state return paid by taxpayer (Line 24a)",
            ),
            (
                "ny.it112r.ptet_paid_entity",
                QuestionKind::Money,
                "Pass-through entity tax paid by entity on taxpayer behalf (Line 24b)",
            ),
            (
                "ny.it112r.l29",
                QuestionKind::Money,
                "Total from additional Forms IT-112-R (Line 29)",
            ),
            (
                "ny.it112r.other_credits_before",
                QuestionKind::Money,
                "Other credits applied before resident credit (Line 32)",
            ),
            (
                "ny.it112r.prepayments",
                QuestionKind::Money,
                "Total prepayments made to other state (Line 35)",
            ),
            (
                "ny.it112c.claimed",
                QuestionKind::Bool,
                "Claim credit for taxes paid to Canadian province (Form IT-112-C)",
            ),
            (
                "ny.it112r.dual_residency",
                QuestionKind::Bool,
                "Statutory dual resident of New York and other state",
            ),
        ] {
            registry.register_question(ny_question_with_citation(id, kind, label, IT112R_CITE));
        }
        for i in 1..=15 {
            registry.register_question(ny_question_with_citation(
                format!("ny.it112r.col_b.l{i}"),
                QuestionKind::Money,
                format!("Income sourced to other jurisdiction Line {i} Column B (Form IT-112-R)"),
                IT112R_CITE,
            ));
        }

        // Form IT-201-ATT: Other tax credits and taxes
        for (id, kind, label) in [
            (
                "ny.it201att.required",
                QuestionKind::Bool,
                "Claim other credits or report other taxes on Form IT-201-ATT",
            ),
            (
                "ny.it201att.l7",
                QuestionKind::Money,
                "Total NYS nonrefundable credits used (Form IT-201-ATT line 7)",
            ),
            (
                "ny.it201att.l10",
                QuestionKind::Money,
                "Total other NYC nonrefundable credits used (Form IT-201-ATT line 10)",
            ),
            (
                "ny.it201att.l13",
                QuestionKind::Money,
                "Total other refundable credits for Yonkers Worksheet A (Form IT-201-ATT line 13)",
            ),
            (
                "ny.it201att.l18",
                QuestionKind::Money,
                "Total other refundable credits (Form IT-201-ATT line 18)",
            ),
            (
                "ny.it201att.l21",
                QuestionKind::Money,
                "Other NYS taxes for IT-112-R line 31 (Form IT-201-ATT line 21)",
            ),
            (
                "ny.it201att.l22",
                QuestionKind::Money,
                "Nonrefundable credits limitation base (Form IT-201-ATT line 22)",
            ),
            (
                "ny.it201att.l30",
                QuestionKind::Money,
                "Net other New York State taxes (Form IT-201-ATT line 30)",
            ),
            (
                "ny.it201att.l34",
                QuestionKind::Money,
                "Total other New York City taxes (Form IT-201-ATT line 34)",
            ),
        ] {
            registry.register_question(ny_question_with_citation(id, kind, label, IT201ATT_CITE));
        }

        register_ny6_interview(registry);
        crate::ny7::register_ny7_interview(registry);
        crate::interview_catalog::apply(registry);
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ny.summary.total_tax".into()),
            refund_or_owed_line: Some("ny.summary.refund_or_owed".into()),
            agi_line: Some("ny.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        let is_it203_return = graph
            .get_value("ny.residency")
            .as_str()
            .is_some_and(|s| matches!(s, "part_year_resident" | "nonresident"))
            || graph
                .get_value("ny.it203.required")
                .as_bool()
                .unwrap_or(false);
        match form {
            "it201" => Some(!is_it203_return),
            "it203" => Some(is_it203_return),
            "it203b" => Some(
                is_it203_return
                    && (m("ny.it203b.sch_a.1.l1p") > Money::ZERO
                        || m("ny.it203b.sch_a.1.l1o") > Money::ZERO
                        || m("ny.it203b.sch_a.2.l2o") > Money::ZERO
                        || m("ny.it203b.sch_a.3.l3o") > Money::ZERO
                        || m("ny.it203b.sch_c.l2") > Money::ZERO
                        || graph
                            .get_value("ny.it203.item_h_1.yes")
                            .as_bool()
                            .unwrap_or(false)
                        || graph
                            .get_value("ny.it203b.sch_b.quarters_maintained")
                            .as_bool()
                            .unwrap_or(false)
                        || graph
                            .get_value("ny.it203b.sch_b.days_in_nys")
                            .as_integer()
                            .unwrap_or(0)
                            > 0
                        || graph
                            .get_value("ny.it203b.required")
                            .as_bool()
                            .unwrap_or(false)),
            ),
            "it203att" => Some(
                is_it203_return
                    && (m("ny.it203.l48") > Money::ZERO
                        || m("ny.it203.l49") > Money::ZERO
                        || m("ny.it203.l61") > Money::ZERO
                        || m("ny.it203att.l7") > Money::ZERO
                        || m("ny.it203att.l8") > Money::ZERO
                        || m("ny.it203att.l12") > Money::ZERO
                        || m("ny.it203att.l17") > Money::ZERO
                        || m("ny.it203att.l20") > Money::ZERO
                        || m("ny.it203att.l27") > Money::ZERO
                        || m("ny.it203att.l33") > Money::ZERO
                        || graph
                            .get_value("ny.it203att.required")
                            .as_bool()
                            .unwrap_or(false)),
            ),
            "it360_1" => Some(
                m("ny.it201.l50") > Money::ZERO
                    || m("ny.it201.l57") > Money::ZERO
                    || m("ny.it203.l51") > Money::ZERO
                    || m("ny.it203.l54") > Money::ZERO
                    || m("ny.it360_1.l55") > Money::ZERO
                    || m("ny.it360_1.l77") > Money::ZERO
                    || graph
                        .get_value("ny.it360_1.required")
                        .as_bool()
                        .unwrap_or(false),
            ),
            "it2" => {
                let has_w2_ny = graph.values().iter().any(|(k, v)| {
                    if k.starts_with("us.w2.") && k.ends_with(".box17") {
                        let state_id = k.replace(".box17", ".box15");
                        let is_ny = graph
                            .get_value(&state_id)
                            .as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case("NY"));
                        is_ny && v.as_money().is_some_and(|m| m > Money::ZERO)
                    } else {
                        false
                    }
                }) || m("ny.it2.0.l17a") > Money::ZERO
                    || m("ny.it2.1.l17a") > Money::ZERO;
                Some(
                    m("ny.it201.l1") > Money::ZERO
                        || m("ny.it203.l1.fed") > Money::ZERO
                        || m("ny.it203.l1.nys") > Money::ZERO
                        || has_w2_ny,
                )
            }
            "it1099r" => {
                let has_1099r_ny = graph.values().iter().any(|(k, v)| {
                    if k.starts_with("us.1099-r.") && k.ends_with(".box14") {
                        let state_id = k.replace(".box14", ".box15");
                        let is_ny = graph
                            .get_value(&state_id)
                            .as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case("NY"))
                            || (graph.get_value(&state_id).as_str().is_none()
                                && v.as_money().is_some_and(|m| m > Money::ZERO));
                        is_ny && v.as_money().is_some_and(|m| m > Money::ZERO)
                    } else if k.starts_with("us.1099-r.") && k.ends_with(".box17") {
                        let locality_id = k.replace(".box17", ".box18");
                        let is_nyc = graph.get_value(&locality_id).as_str().is_some_and(|s| {
                            let s = s.trim();
                            s.eq_ignore_ascii_case("nyc") || s.eq_ignore_ascii_case("new york city")
                        }) || (graph.get_value(&locality_id).as_str().is_none()
                            && v.as_money().is_some_and(|m| m > Money::ZERO));
                        is_nyc && v.as_money().is_some_and(|m| m > Money::ZERO)
                    } else {
                        false
                    }
                });
                Some(has_1099r_ny)
            }
            "it196" => Some(
                graph
                    .get_value("ny.it201.l34.itemized")
                    .as_bool()
                    .unwrap_or(false)
                    || graph
                        .get_value("ny.it203.l33.itemized")
                        .as_bool()
                        .unwrap_or(false)
                    || m("ny.it196.l40") > Money::ZERO
                    || m("ny.it196.l49") > Money::ZERO,
            ),
            "it225" => Some(
                m("ny.it225.l9") > Money::ZERO
                    || m("ny.it225.l18") > Money::ZERO
                    || m("ny.it201.l23") > Money::ZERO
                    || m("ny.it201.l31") > Money::ZERO
                    || m("ny.it203.l22.fed") > Money::ZERO
                    || m("ny.it203.l29.fed") > Money::ZERO,
            ),
            "it213" => Some(
                m("ny.it201.l63") > Money::ZERO
                    || m("ny.it213.l14") > Money::ZERO
                    || m("ny.it203att.l9") > Money::ZERO,
            ),
            "it214" => Some(m("ny.it201.l67") > Money::ZERO),
            "it215" => {
                let it209_active = graph
                    .get_value("ny.it209.active")
                    .as_bool()
                    .unwrap_or(false);
                let it215_explicit = graph
                    .get_value("ny.it215.claim_credit")
                    .as_bool()
                    .unwrap_or(false)
                    || graph
                        .get_value("ny.it215.claimed_federal_eic")
                        .as_bool()
                        .unwrap_or(false)
                    || m("ny.eic_it215") > Money::ZERO;
                Some(
                    (!it209_active || it215_explicit)
                        && (m("ny.it201.l65") > Money::ZERO
                            || m("ny.it201.l70") > Money::ZERO
                            || m("ny.it215.l16") > Money::ZERO
                            || m("ny.it215.l27") > Money::ZERO
                            || m("ny.it203att.l10") > Money::ZERO),
                )
            }
            "it209" => Some(
                !is_it203_return
                    && (graph
                        .get_value("ny.it209.active")
                        .as_bool()
                        .unwrap_or(false)
                        || m("ny.it209.l42") > Money::ZERO
                        || m("ny.it209.l43") > Money::ZERO
                        || m("ny.it209.l45") > Money::ZERO
                        || m("ny.it201.l66") > Money::ZERO),
            ),
            "it2105_9" | "it2105-9" => Some(
                m("ny.it2105_9.penalty") > Money::ZERO
                    || m("ny.it2105_9.l24") > Money::ZERO
                    || m("ny.it2105_9.l39") > Money::ZERO
                    || m("ny.it201.l81") > Money::ZERO
                    || m("ny.it203.l71") > Money::ZERO
                    || graph
                        .get_value("ny.it2105_9.waiver_requested")
                        .as_bool()
                        .unwrap_or(false),
            ),
            "it227" => Some(
                m("ny.it227.p2.l1") > Money::ZERO
                    || m("ny.it201.l60") > Money::ZERO
                    || m("ny.it203.l57") > Money::ZERO,
            ),
            "it216" => Some(
                m("ny.it201.l64") > Money::ZERO
                    || m("ny.it216.l14") > Money::ZERO
                    || m("ny.it203att.l5") > Money::ZERO,
            ),
            "it272" => Some(m("ny.it201.l68") > Money::ZERO),
            "y203" => Some(
                m("ny.y203.l6") > Money::ZERO
                    || graph
                        .get_value("ny.y203.required")
                        .as_bool()
                        .unwrap_or(false),
            ),
            "it112r" => Some(
                m("ny.it201.l41") > Money::ZERO
                    || m("ny.it112r.l34") > Money::ZERO
                    || graph
                        .get_value("ny.it112r.required")
                        .as_bool()
                        .unwrap_or(false)
                    || graph
                        .get_value("ny.it112r.other_state")
                        .as_str()
                        .is_some_and(|s| !s.trim().is_empty())
                    || m("ny.resident_credit_it112r") > Money::ZERO
                    || m("ny.it112r.tax_paid_taxpayer") > Money::ZERO
                    || m("ny.it112r.col_b.l1") > Money::ZERO,
            ),
            "it201att" => Some(
                m("ny.it201.l42") > Money::ZERO
                    || m("ny.it201.l45") > Money::ZERO
                    || m("ny.it201.l51") > Money::ZERO
                    || m("ny.it201.l53") > Money::ZERO
                    || m("ny.it201.l71") > Money::ZERO
                    || m("ny.it201att.l7") > Money::ZERO
                    || m("ny.it201att.l10") > Money::ZERO
                    || m("ny.it201att.l13") > Money::ZERO
                    || m("ny.it201att.l18") > Money::ZERO
                    || m("ny.it201att.l21") > Money::ZERO
                    || m("ny.it201att.l30") > Money::ZERO
                    || m("ny.it201att.l34") > Money::ZERO
                    || graph
                        .get_value("ny.it201att.required")
                        .as_bool()
                        .unwrap_or(false),
            ),
            "it201v" => {
                let is_efw = graph
                    .get_value("ny.pay_by_electronic_funds_withdrawal")
                    .as_bool()
                    .unwrap_or(false);
                Some(!is_it203_return && m("ny.it201.l80") > Money::ZERO && !is_efw)
            }
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let is_ny_balance_due = graph
            .get_value("ny.it201.l80")
            .as_money()
            .unwrap_or(Money::ZERO)
            > Money::ZERO
            || graph
                .get_value("ny.it203.l70")
                .as_money()
                .unwrap_or(Money::ZERO)
                > Money::ZERO;
        let is_efw = graph
            .get_value("ny.pay_by_electronic_funds_withdrawal")
            .as_bool()
            .unwrap_or(false);

        let ny_address = if is_ny_balance_due && !is_efw {
            vec![
                "STATE PROCESSING CENTER".into(),
                "PO BOX 15555".into(),
                "ALBANY NY 12212-5555".into(),
            ]
        } else {
            vec![
                "STATE PROCESSING CENTER".into(),
                "PO BOX 61000".into(),
                "ALBANY NY 12261-0001".into(),
            ]
        };

        Some(StateCover {
            mailing_address: ny_address,
            attachments: vec![
                "Do not staple any items to the return.".into(),
                "Enclose check or money order and Form IT-201-V if you owe tax and are not paying by electronic funds withdrawal.".into(),
                "Enclose original, signed Form IT-201.".into(),
                "Enclose Form IT-2 and any Form IT-1099-R, 1099-G, or W-2G showing NY tax withheld. Do not send federal Form W-2 or 1099-R.".into(),
                "Keep a copy of this return for your records.".into(),
            ],
        })
    }
}

fn register_ny6_interview(registry: &mut InterviewRegistry) {
    use crate::it203::{
        IT203_ADDSUB, IT203_BAL, IT203_HEADER, IT203_INC, IT203_LOCAL, IT203_PMT, IT203_TAX,
        IT203ATT_CITE, IT203B_CITE,
    };
    use crate::it360_1::IT360_1_CITE;

    let mut reg = |id: &str, kind: QuestionKind, label: &str, cite: &'static str| {
        registry.register_question(ny_question_with_citation(id, kind, label, cite));
    };

    // Form IT-203: Header & Page 1 Items
    for (id, kind, label) in [
        (
            "ny.it203.required",
            QuestionKind::Bool,
            "File Form IT-203 (Nonresident and Part-Year Resident Income Tax Return)",
        ),
        (
            "ny.it203.item_b",
            QuestionKind::Bool,
            "Did you itemize deductions on your 2025 federal return? (Form IT-203 Item B)",
        ),
        (
            "ny.it203.item_c",
            QuestionKind::Bool,
            "Can you be claimed as a dependent on another taxpayer's federal return? (Form IT-203 Item C)",
        ),
        (
            "ny.it203.item_d1",
            QuestionKind::Bool,
            "Did you have a financial account in a foreign country? (Form IT-203 Item D1)",
        ),
        (
            "ny.it203.item_d2_1",
            QuestionKind::Bool,
            "Maintained living quarters in Yonkers during 2025 (Form IT-203 Item D2(1))",
        ),
        (
            "ny.it203.item_d2_2",
            QuestionKind::Count,
            "Number of months taxpayer lived in Yonkers (Form IT-203 Item D2(2))",
        ),
        (
            "ny.it203.item_d2_3",
            QuestionKind::Count,
            "Number of months spouse lived in Yonkers (Form IT-203 Item D2(3))",
        ),
        (
            "ny.it203.item_d2_4",
            QuestionKind::Bool,
            "Worked in Yonkers while a Yonkers nonresident (Form IT-203 Item D2(4))",
        ),
        (
            "ny.it203.item_e_1",
            QuestionKind::Count,
            "Number of months taxpayer lived in NYC (Form IT-203 Item E(1))",
        ),
        (
            "ny.it203.item_e_2",
            QuestionKind::Count,
            "Number of months spouse lived in NYC (Form IT-203 Item E(2))",
        ),
        (
            "ny.it203.item_f_1",
            QuestionKind::Text,
            "Special condition code 1 (Form IT-203 Item F)",
        ),
        (
            "ny.it203.item_f_2",
            QuestionKind::Text,
            "Special condition code 2 (Form IT-203 Item F)",
        ),
        (
            "ny.it203.item_g_date_tp",
            QuestionKind::Date,
            "Taxpayer move date into or out of NYS (Form IT-203 Item G)",
        ),
        (
            "ny.it203.item_g_status_tp",
            QuestionKind::Choice,
            "Taxpayer NYS residency status on Dec 31, 2025 (Form IT-203 Item G)",
        ),
        (
            "ny.it203.item_g_date_sp",
            QuestionKind::Date,
            "Spouse move date into or out of NYS (Form IT-203 Item G)",
        ),
        (
            "ny.it203.item_g_status_sp",
            QuestionKind::Choice,
            "Spouse NYS residency status on Dec 31, 2025 (Form IT-203 Item G)",
        ),
        (
            "ny.it203.item_g_months_ny_tp",
            QuestionKind::Count,
            "Taxpayer months in NYS during 2025 (Form IT-203 Item G)",
        ),
        (
            "ny.it203.item_g_months_nonny_tp",
            QuestionKind::Count,
            "Taxpayer months outside NYS during 2025 (Form IT-203 Item G)",
        ),
        (
            "ny.it203.item_g_months_ny_sp",
            QuestionKind::Count,
            "Spouse months in NYS during 2025 (Form IT-203 Item G)",
        ),
        (
            "ny.it203.item_g_months_nonny_sp",
            QuestionKind::Count,
            "Spouse months outside NYS during 2025 (Form IT-203 Item G)",
        ),
        (
            "ny.it203.item_h",
            QuestionKind::Bool,
            "Did you or your spouse maintain living quarters in NYS during 2025? (Form IT-203 Item H)",
        ),
        (
            "ny.it203.item_h_days",
            QuestionKind::Count,
            "Days spent in NYS while nonresident (Form IT-203 Item H)",
        ),
    ] {
        reg(id, kind, label, IT203_HEADER);
    }

    // Form IT-203 Page 2: Income & Adjustments (NYS column and Federal/NYS dual-column inputs)
    reg(
        "ny.it203.l1.nys_override",
        QuestionKind::Money,
        "Wages, salaries, tips — New York State amount override (Form IT-203 line 1, NYS column)",
        IT203_INC,
    );
    for (line, desc) in [
        (2, "Taxable interest income"),
        (3, "Ordinary dividends"),
        (
            4,
            "Taxable refunds, credits, or offsets of state and local income taxes",
        ),
        (5, "Alimony received"),
        (6, "Business income or loss (federal Schedule C)"),
        (7, "Capital gain or loss"),
        (8, "Other gains or losses"),
        (9, "Taxable amount of IRA distributions"),
        (10, "Taxable amount of pensions and annuities"),
        (
            11,
            "Rental real estate, royalties, partnerships, S corporations, trusts, etc.",
        ),
        (13, "Farm income or loss"),
        (14, "Unemployment compensation"),
        (15, "Taxable amount of Social Security benefits"),
        (16, "Other income"),
        (18, "Total federal adjustments to income"),
    ] {
        let id = format!("ny.it203.l{line}.nys");
        let label = format!("{desc} — New York State amount (Form IT-203 line {line}, NYS column)");
        reg(&id, QuestionKind::Money, &label, IT203_INC);
    }
    for (line, desc) in [
        (
            20,
            "New York additions: interest income on state and local bonds/obligations",
        ),
        (
            21,
            "New York additions: public employee 414(h) retirement contributions",
        ),
        (
            22,
            "New York additions: other addition adjustments (Form IT-225)",
        ),
        (
            25,
            "New York subtractions: taxable Social Security benefits",
        ),
        (
            27,
            "New York subtractions: pensions of NYS and local governments and the federal government",
        ),
        (
            28,
            "New York subtractions: pension and annuity income exclusion",
        ),
        (
            29,
            "New York subtractions: other subtraction adjustments (Form IT-225)",
        ),
    ] {
        let fed_id = format!("ny.it203.l{line}.fed");
        let fed_label =
            format!("{desc} — Federal amount (Form IT-203 line {line}, Federal column)");
        reg(&fed_id, QuestionKind::Money, &fed_label, IT203_ADDSUB);
        let nys_id = format!("ny.it203.l{line}.nys");
        let nys_label =
            format!("{desc} — New York State amount (Form IT-203 line {line}, NYS column)");
        reg(&nys_id, QuestionKind::Money, &nys_label, IT203_ADDSUB);
    }

    // Form IT-203 Page 3-4: Credits, Taxes, Local Taxes, Payments, and Balance
    for (id, label, cite) in [
        (
            "ny.it203.l41",
            "New York State child and dependent care credit (Form IT-203 line 41)",
            IT203_TAX,
        ),
        (
            "ny.it203.l43",
            "New York State earned income credit (Form IT-203 line 43)",
            IT203_TAX,
        ),
        (
            "ny.it203.l47",
            "Other New York State nonrefundable credits (Form IT-203 line 47)",
            IT203_TAX,
        ),
        (
            "ny.it203.l49",
            "Net other New York State taxes (Form IT-203 line 49)",
            IT203_TAX,
        ),
        (
            "ny.it203.l51",
            "Part-year New York City resident tax (Form IT-203 line 51)",
            IT203_LOCAL,
        ),
        (
            "ny.it203.l52",
            "Part-year New York City child and dependent care credit (Form IT-203 line 52)",
            IT203_LOCAL,
        ),
        (
            "ny.it203.l52b",
            "MCTMT net earnings from self-employment — Zone 1 (Form IT-203 line 52b)",
            IT203_LOCAL,
        ),
        (
            "ny.it203.l52c",
            "MCTMT net earnings from self-employment — Zone 2 (Form IT-203 line 52c)",
            IT203_LOCAL,
        ),
        (
            "ny.it203.l53",
            "Yonkers nonresident earnings tax (Form IT-203 line 53)",
            IT203_LOCAL,
        ),
        (
            "ny.it203.l54",
            "Part-year Yonkers resident income tax surcharge (Form IT-203 line 54)",
            IT203_LOCAL,
        ),
        (
            "ny.it203.l56",
            "Sales or use tax (Form IT-203 line 56)",
            IT203_LOCAL,
        ),
        (
            "ny.it203.l57",
            "Voluntary contributions (Form IT-203 line 57)",
            IT203_LOCAL,
        ),
        (
            "ny.it203.l60",
            "Part-year NYC school tax credit (fixed amount) (Form IT-203 line 60)",
            IT203_PMT,
        ),
        (
            "ny.it203.l60a",
            "NYC school tax credit (rate reduction amount) (Form IT-203 line 60a)",
            IT203_PMT,
        ),
        (
            "ny.it203.l60b",
            "NYC income tax elimination credit (Form IT-203 line 60b)",
            IT203_PMT,
        ),
        (
            "ny.it203.l61",
            "Other refundable credits (Form IT-203 line 61)",
            IT203_PMT,
        ),
        (
            "ny.it203.l62",
            "Total New York State tax withheld override (Form IT-203 line 62)",
            IT203_PMT,
        ),
        (
            "ny.it203.l63",
            "Total New York City tax withheld override (Form IT-203 line 63)",
            IT203_PMT,
        ),
        (
            "ny.it203.l64",
            "Total Yonkers tax withheld override (Form IT-203 line 64)",
            IT203_PMT,
        ),
        (
            "ny.it203.l65",
            "Total estimated tax payments and amount paid with extension IT-370 (Form IT-203 line 65)",
            IT203_PMT,
        ),
        (
            "ny.it203.l68a",
            "Refund amount deposited to NYS 529 college savings account(s) (Form IT-203 line 68a)",
            IT203_BAL,
        ),
        (
            "ny.it203.l69",
            "Amount of line 68 to apply to 2026 estimated tax (Form IT-203 line 69)",
            IT203_BAL,
        ),
        (
            "ny.it203.l71",
            "Estimated tax penalty (Form IT-2105.9) (Form IT-203 line 71)",
            IT203_BAL,
        ),
        (
            "ny.it203.l72",
            "Other penalties and interest (Form IT-203 line 72)",
            IT203_BAL,
        ),
    ] {
        reg(id, QuestionKind::Money, label, cite);
    }

    // Form IT-203-B: Nonresident and Part-Year Resident Income Allocation and College Tuition
    reg(
        "ny.it203b.required",
        QuestionKind::Bool,
        "Attach Form IT-203-B (Income Allocation and College Tuition Itemized Deduction Worksheet)",
        IT203B_CITE,
    );
    for j in 1..=3 {
        for (suffix, desc) in [
            ("a", "Total days in the year or working period (line a)"),
            ("b", "Saturdays and Sundays not worked (line b)"),
            ("c", "Holidays not worked (line c)"),
            ("d", "Sick leave days (line d)"),
            ("e", "Vacation days (line e)"),
            ("f", "Other nonworking days (line f)"),
            ("i", "Days worked outside New York State (line i)"),
            (
                "j",
                "Days worked at home for convenience or employer necessity (line j)",
            ),
        ] {
            let id = format!("ny.it203b.sch_a.{j}.l{j}{suffix}");
            let label = format!("Form IT-203-B Schedule A job {j}: {desc}");
            reg(&id, QuestionKind::Count, &label, IT203B_CITE);
        }
        let id = format!("ny.it203b.sch_a.{j}.l{j}o");
        let label = format!(
            "Form IT-203-B Schedule A job {j}: Wages, salaries, tips, etc. to allocate (line o)"
        );
        reg(&id, QuestionKind::Money, &label, IT203B_CITE);
    }
    reg(
        "ny.it203b.sch_b.quarters_maintained",
        QuestionKind::Bool,
        "Did you or your spouse maintain living quarters in NYS? (Form IT-203-B Schedule B)",
        IT203B_CITE,
    );
    reg(
        "ny.it203b.sch_b.full_year",
        QuestionKind::Bool,
        "Were NYS living quarters maintained for the entire year? (Form IT-203-B Schedule B)",
        IT203B_CITE,
    );
    reg(
        "ny.it203b.sch_b.days_in_nys",
        QuestionKind::Count,
        "Number of days spent in NYS during 2025 (Form IT-203-B Schedule B)",
        IT203B_CITE,
    );
    reg(
        "ny.it203b.sch_c.l1.yes",
        QuestionKind::Bool,
        "Claimed as a dependent on another individual's NYS return (Form IT-203-B Schedule C line 1)",
        IT203B_CITE,
    );
    reg(
        "ny.it203b.sch_c.l2",
        QuestionKind::Money,
        "Qualified college tuition expenses eligible for itemized deduction (Form IT-203-B Schedule C line 2)",
        IT203B_CITE,
    );

    // Form IT-203-ATT: Other Tax Credits and Taxes (Nonresident / Part-Year)
    reg(
        "ny.it203att.required",
        QuestionKind::Bool,
        "Attach Form IT-203-ATT (Other Tax Credits and Taxes)",
        IT203ATT_CITE,
    );
    for (suffix, desc) in [
        (
            "1",
            "NYS accumulation distribution credit (Form IT-203-ATT line 1)",
        ),
        (
            "2",
            "Part-year resident nonrefundable credit carryovers / other credits (Form IT-203-ATT line 2)",
        ),
        (
            "3",
            "Long-term care insurance credit (Form IT-203-ATT line 3)",
        ),
        ("4", "Investment credit (Form IT-203-ATT line 4)"),
        (
            "5",
            "Solar energy system equipment credit (Form IT-203-ATT line 5)",
        ),
        (
            "6",
            "Other nonrefundable NYS credits not limited to allocated tax (Form IT-203-ATT line 6)",
        ),
        (
            "7",
            "Total NYS nonrefundable credits used override (Form IT-203-ATT line 7)",
        ),
        (
            "9",
            "NYC accumulation distribution credit (Form IT-203-ATT line 9)",
        ),
        (
            "9a",
            "Part-year NYC child and dependent care credit (Form IT-203-ATT line 9a)",
        ),
        (
            "10",
            "Total other NYC nonrefundable credits (Form IT-203-ATT line 10)",
        ),
        ("11", "Farmers' school tax credit (Form IT-203-ATT line 11)"),
        (
            "12",
            "Other refundable NYS/NYC credits from IT-203-ATT lines 12a-12l (Form IT-203-ATT line 12)",
        ),
        (
            "14",
            "Credit for tax withheld on NYS lottery / gambling winnings or other (Form IT-203-ATT line 14)",
        ),
        ("15", "NYS claim of right credit (Form IT-203-ATT line 15)"),
        ("16", "NYC claim of right credit (Form IT-203-ATT line 16)"),
        (
            "16a",
            "Yonkers claim of right credit (Form IT-203-ATT line 16a)",
        ),
        (
            "18",
            "Total other refundable credits override (Form IT-203-ATT line 18)",
        ),
        (
            "19",
            "NYS separate tax on lump-sum distributions (Form IT-203-ATT line 19)",
        ),
        (
            "25",
            "Other NYS additions to tax / recapture taxes (Form IT-203-ATT line 25)",
        ),
        (
            "26",
            "Net other NYS taxes override (Form IT-203-ATT line 26)",
        ),
        (
            "28",
            "NYC separate tax on lump-sum distributions (Form IT-203-ATT line 28)",
        ),
        ("30", "Total other NYC taxes (Form IT-203-ATT line 30)"),
        ("32", "Total other Yonkers taxes (Form IT-203-ATT line 32)"),
    ] {
        let id = format!("ny.it203att.l{suffix}");
        reg(&id, QuestionKind::Money, desc, IT203ATT_CITE);
    }

    // Form IT-360.1: Change of City Resident Status
    for (id, kind, label) in [
        (
            "ny.it360_1.required",
            QuestionKind::Bool,
            "File Form IT-360.1 (Change of City Resident Status)",
        ),
        (
            "ny.it360_1.residency_change_box",
            QuestionKind::Choice,
            "City change of residence type (Form IT-360.1 Boxes A, B, C)",
        ),
        (
            "ny.it360_1.l0.box_a",
            QuestionKind::Bool,
            "Box A: Changed New York City resident status",
        ),
        (
            "ny.it360_1.l0.box_b",
            QuestionKind::Bool,
            "Box B: Changed Yonkers resident status",
        ),
        (
            "ny.it360_1.l0.box_c",
            QuestionKind::Bool,
            "Box C: Changed both New York City and Yonkers resident status",
        ),
        (
            "ny.it360_1.from_month",
            QuestionKind::Count,
            "City residence period start month (1-12) (Form IT-360.1)",
        ),
        (
            "ny.it360_1.from_day",
            QuestionKind::Count,
            "City residence period start day (1-31) (Form IT-360.1)",
        ),
        (
            "ny.it360_1.to_month",
            QuestionKind::Count,
            "City residence period end month (1-12) (Form IT-360.1)",
        ),
        (
            "ny.it360_1.to_day",
            QuestionKind::Count,
            "City residence period end day (1-31) (Form IT-360.1)",
        ),
        (
            "ny.it360_1.nyc_residence_from",
            QuestionKind::Date,
            "New York City residence period start date (Form IT-360.1)",
        ),
        (
            "ny.it360_1.nyc_residence_to",
            QuestionKind::Date,
            "New York City residence period end date (Form IT-360.1)",
        ),
        (
            "ny.it360_1.nyc_months",
            QuestionKind::Count,
            "Number of months of NYC residence during 2025 (Form IT-360.1)",
        ),
        (
            "ny.it360_1.yonkers_residence_from",
            QuestionKind::Date,
            "Yonkers residence period start date (Form IT-360.1)",
        ),
        (
            "ny.it360_1.yonkers_residence_to",
            QuestionKind::Date,
            "Yonkers residence period end date (Form IT-360.1)",
        ),
        (
            "ny.it360_1.yonkers_months",
            QuestionKind::Count,
            "Number of months of Yonkers residence during 2025 (Form IT-360.1)",
        ),
        (
            "ny.it360_1.itemizes",
            QuestionKind::Bool,
            "Elect itemized deduction on Form IT-360.1 Part 2",
        ),
        (
            "ny.it360_1.accumulation_credit",
            QuestionKind::Money,
            "NYC accumulation distribution credit (Form IT-360.1)",
        ),
        (
            "ny.it360_1.l51",
            QuestionKind::Money,
            "Part-year NYC separate tax on lump-sum distributions (Form IT-360.1 line 51)",
        ),
        (
            "ny.it360_1.l52",
            QuestionKind::Money,
            "Part-year NYC separate tax on capital gain portion of lump-sum distributions (Form IT-360.1 line 52)",
        ),
        (
            "ny.it360_1.l54",
            QuestionKind::Money,
            "Part-year NYC resident credit for UBT paid (Form IT-360.1 line 54)",
        ),
    ] {
        reg(id, kind, label, IT360_1_CITE);
    }

    for (line, desc) in [
        (1, "Wages, salaries, tips, etc."),
        (2, "Taxable interest income"),
        (3, "Ordinary dividends"),
        (
            4,
            "Taxable refunds, credits, or offsets of state and local income taxes",
        ),
        (5, "Alimony received"),
        (6, "Business income or loss (federal Schedule C)"),
        (7, "Capital gain or loss"),
        (8, "Other gains or losses"),
        (9, "Taxable amount of IRA distributions"),
        (10, "Taxable amount of pensions and annuities"),
        (
            11,
            "Rental real estate, royalties, partnerships, S corporations, trusts, etc.",
        ),
        (12, "Farm income or loss"),
        (13, "Unemployment compensation"),
        (14, "Other income"),
        (
            15,
            "Total lines 1 through 14 / Federal adjustments (line 15)",
        ),
    ] {
        for (col_id, col_label) in [
            ("b", "NYC resident period (Column B)"),
            ("c", "Yonkers resident period (Column C)"),
        ] {
            reg(
                &format!("ny.it360_1.l{line}.col_{col_id}"),
                QuestionKind::Money,
                &format!("Form IT-360.1 line {line} {col_label}: {desc}"),
                IT360_1_CITE,
            );
            reg(
                &format!("ny.it360_1.col_{col_id}.l{line}"),
                QuestionKind::Money,
                &format!("Form IT-360.1 line {line} {col_label} alias: {desc}"),
                IT360_1_CITE,
            );
        }
        reg(
            &format!("ny.it360_1.col_a.l{line}"),
            QuestionKind::Money,
            &format!("Form IT-360.1 line {line} Column A (All sources) override: {desc}"),
            IT360_1_CITE,
        );
    }

    for col in ["a", "b", "c"] {
        let col_upper = col.to_ascii_uppercase();
        for line in 16..=20 {
            reg(
                &format!("ny.it360_1.col_{col}.l{line}"),
                QuestionKind::Money,
                &format!("Form IT-360.1 Part 1 line {line} Column {col_upper} override"),
                IT360_1_CITE,
            );
        }
        reg(
            &format!("ny.it360_1.l20_col_{col}"),
            QuestionKind::Money,
            &format!("Form IT-360.1 Part 1 line 20 Column {col_upper} override"),
            IT360_1_CITE,
        );
    }
    for (line, desc) in [
        (17, "Federal adjustments to income"),
        (19, "Net New York modifications"),
    ] {
        for (col, col_label) in [
            ("b", "NYC resident period (Col B)"),
            ("c", "Yonkers resident period (Col C)"),
        ] {
            reg(
                &format!("ny.it360_1.l{line}.col_{col}"),
                QuestionKind::Money,
                &format!("Form IT-360.1 line {line} {col_label}: {desc}"),
                IT360_1_CITE,
            );
        }
    }

    for line in 21..=27 {
        for (col, col_label) in [
            ("a", "Federal amount (Col A)"),
            ("b", "NYC resident period (Col B)"),
        ] {
            reg(
                &format!("ny.it360_1.l{line}.col_{col}"),
                QuestionKind::Money,
                &format!("Form IT-360.1 Part 2 itemized deduction line {line} {col_label}"),
                IT360_1_CITE,
            );
        }
    }
    for line in 29..=35 {
        for (col, col_label) in [
            ("a", "Federal amount (Col A)"),
            ("b", "NYC resident period (Col B)"),
        ] {
            reg(
                &format!("ny.it360_1.l{line}.col_{col}"),
                QuestionKind::Money,
                &format!(
                    "Form IT-360.1 Part 2 itemized deduction adjustment line {line} {col_label}"
                ),
                IT360_1_CITE,
            );
        }
        reg(
            &format!("ny.it360_1.l{line}"),
            QuestionKind::Money,
            &format!("Form IT-360.1 Part 2 line {line} NYC itemized deduction computation"),
            IT360_1_CITE,
        );
    }
    for line in 66..=72 {
        reg(
            &format!("ny.it360_1.l{line}"),
            QuestionKind::Money,
            &format!("Form IT-360.1 Part 5 Yonkers part-year resident surcharge line {line}"),
            IT360_1_CITE,
        );
    }

    // Form IT-201-ATT sub-schedules (lines 1-34 and lettered sub-lines)
    for (id, kind, label) in [
        (
            "ny.it201att.line_a_convicted",
            QuestionKind::Bool,
            "Public corruption conviction screening question (Form IT-201-ATT Item A)",
        ),
        (
            "ny.it201att.line_a.no",
            QuestionKind::Bool,
            "Affirm no public corruption conviction disqualifying credit (Form IT-201-ATT Item A No)",
        ),
        (
            "ny.it201att.l1",
            QuestionKind::Money,
            "NYS accumulation distribution credit (Form IT-201-ATT line 1)",
        ),
        (
            "ny.it201att.l2a.code",
            QuestionKind::Text,
            "Other NYS nonrefundable credit code (Form IT-201-ATT line 2a)",
        ),
        (
            "ny.it201att.l2a.amount",
            QuestionKind::Money,
            "Other NYS nonrefundable credit amount (Form IT-201-ATT line 2a)",
        ),
        (
            "ny.it201att.l2b.code",
            QuestionKind::Text,
            "Other NYS nonrefundable credit code (Form IT-201-ATT line 2b)",
        ),
        (
            "ny.it201att.l2b.amount",
            QuestionKind::Money,
            "Other NYS nonrefundable credit amount (Form IT-201-ATT line 2b)",
        ),
        (
            "ny.it201att.l3",
            QuestionKind::Money,
            "Long-term care insurance credit (Form IT-201-ATT line 3)",
        ),
        (
            "ny.it201att.l4",
            QuestionKind::Money,
            "Investment credit (Form IT-201-ATT line 4)",
        ),
        (
            "ny.it201att.l5",
            QuestionKind::Money,
            "Solar energy system equipment credit (Form IT-201-ATT line 5)",
        ),
        (
            "ny.it201att.l8",
            QuestionKind::Money,
            "NYC resident unincorporated business tax (UBT) credit (Form IT-201-ATT line 8)",
        ),
        (
            "ny.it201att.l8a",
            QuestionKind::Money,
            "NYC resident credit adjustment (Form IT-201-ATT line 8a)",
        ),
        (
            "ny.it201att.l9",
            QuestionKind::Money,
            "NYC accumulation distribution credit (Form IT-201-ATT line 9)",
        ),
        (
            "ny.it201att.l9a",
            QuestionKind::Money,
            "Part-year NYC resident child and dependent care credit (Form IT-201-ATT line 9a)",
        ),
        (
            "ny.it201att.l11",
            QuestionKind::Money,
            "Farmers' school tax credit (Form IT-201-ATT line 11)",
        ),
        (
            "ny.it201att.l15",
            QuestionKind::Money,
            "NYS claim of right credit (Form IT-201-ATT line 15)",
        ),
        (
            "ny.it201att.l16",
            QuestionKind::Money,
            "NYC claim of right credit (Form IT-201-ATT line 16)",
        ),
        (
            "ny.it201att.l17",
            QuestionKind::Money,
            "Yonkers claim of right credit (Form IT-201-ATT line 17)",
        ),
        (
            "ny.it201att.l17a",
            QuestionKind::Money,
            "MCTMT claim of right credit (Form IT-201-ATT line 17a)",
        ),
        (
            "ny.it201att.l19",
            QuestionKind::Money,
            "NYS separate tax on capital gain portion of lump-sum distributions (Form IT-201-ATT line 19)",
        ),
        (
            "ny.it201att.l26",
            QuestionKind::Money,
            "NYS separate tax on lump-sum distributions (Form IT-201-ATT line 26)",
        ),
        (
            "ny.it201att.l27",
            QuestionKind::Money,
            "Resident credit against separate tax on lump-sum distributions (Form IT-201-ATT line 27)",
        ),
        (
            "ny.it201att.l32",
            QuestionKind::Money,
            "NYC resident separate tax on lump-sum distributions (Form IT-201-ATT line 32)",
        ),
        (
            "ny.it201att.l33",
            QuestionKind::Money,
            "NYC resident separate tax on capital gain portion of lump-sum distributions (Form IT-201-ATT line 33)",
        ),
    ] {
        reg(id, kind, label, IT201ATT_CITE);
    }

    for (line, letters, desc) in [
        ("6", 'a'..='n', "NYS nonrefundable/carryover credit"),
        ("12", 'a'..='l', "Other refundable credit"),
        ("20", 'a'..='l', "Other NYS tax / addition to tax"),
    ] {
        for c in letters {
            reg(
                &format!("ny.it201att.l{line}{c}.code"),
                QuestionKind::Text,
                &format!("{desc} code (Form IT-201-ATT line {line}{c})"),
                IT201ATT_CITE,
            );
            reg(
                &format!("ny.it201att.l{line}{c}.amount"),
                QuestionKind::Money,
                &format!("{desc} amount (Form IT-201-ATT line {line}{c})"),
                IT201ATT_CITE,
            );
        }
    }
}

fn ny_question(id: impl Into<String>, kind: QuestionKind, label: impl Into<String>) -> QuestionDef {
    ny_question_with_citation(id, kind, label, IT201)
}

fn ny_question_with_citation(
    id: impl Into<String>,
    kind: QuestionKind,
    label: impl Into<String>,
    citation: &'static str,
) -> QuestionDef {
    let id = id.into();
    let choices = match id.as_str() {
        "ny.residency" => vec![
            Choice::new("full_year_resident", "Full-year resident"),
            Choice::new("part_year_resident", "Part-year resident"),
            Choice::new("nonresident", "Nonresident"),
        ],
        "ny.nyc_resident" => vec![
            Choice::new("full_year", "Full-year NYC resident"),
            Choice::new("part_year", "Part-year NYC resident"),
            Choice::new("nonresident", "Nonresident"),
        ],
        "ny.it203.item_g_status_tp"
        | "ny.it203.item_g_status_sp"
        | "ny.part_year.last_day_status" => vec![
            Choice::new("1", "Lived in New York State on December 31, 2025 (1)"),
            Choice::new(
                "2",
                "Lived outside NYS on Dec 31, 2025, and received NYS income during nonresident period (2)",
            ),
            Choice::new(
                "3",
                "Lived outside NYS on Dec 31, 2025, with no NYS income during nonresident period (3)",
            ),
        ],
        "ny.it360_1.residency_change_box" => vec![
            Choice::new("nyc", "Box A: NYC change of residence"),
            Choice::new("yonkers", "Box B: Yonkers change of residence"),
            Choice::new("both", "Box C: NYC and Yonkers change of residence"),
        ],
        "ny.it214.occupancy_type" => vec![
            Choice::new("renter", "Renter"),
            Choice::new("homeowner", "Homeowner"),
            Choice::new("both", "Both homeowner and renter"),
        ],
        "ny.it214.rent_includes_utilities" => vec![
            Choice::new("none", "None (rent only)"),
            Choice::new("heat_only", "Heat only"),
            Choice::new("heat_gas_electric", "Heat, gas, and electricity"),
            Choice::new(
                "heat_gas_electric_furnishings",
                "Heat, gas, electricity, and furnishings",
            ),
            Choice::new("all_including_board", "All including board"),
        ],
        "ny.filing_status" => vec![
            Choice::new("single", "Single"),
            Choice::new("mfj", "Married filing jointly"),
            Choice::new("mfs", "Married filing separately"),
            Choice::new("hoh", "Head of household"),
            Choice::new("qss", "Qualifying surviving spouse"),
        ],
        "ny.deduction_choice" => vec![
            Choice::new("standard", "Standard deduction"),
            Choice::new("itemized", "Itemized deduction (Form IT-196)"),
        ],
        "ny.item_a_joint_exception" => vec![
            Choice::new("none", "None"),
            Choice::new(
                "one_spouse_nonresident",
                "One spouse nonresident (not supported)",
            ),
            Choice::new(
                "spouse_whereabouts_unknown",
                "Spouse whereabouts unknown (not supported)",
            ),
            Choice::new(
                "spouse_refuses_to_sign",
                "Spouse refuses to sign (not supported)",
            ),
        ],
        _ => vec![],
    };
    let mut q = QuestionDef::new(id, kind, "new_york", label).with_citation(citation);
    if !choices.is_empty() {
        q = q.with_choices(choices);
    }
    q
}

pub(crate) fn status(c: &EvalContext) -> FilingStatus {
    let raw = c
        .get_str("ny.filing_status")
        .or_else(|| c.get_str("us.filing_status"));
    match raw {
        Some("single") => FilingStatus::Single,
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        _ => FilingStatus::Single,
    }
}

pub(crate) fn node(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Value + Send + Sync + 'static,
) -> Result<(), GraphError> {
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).to_owned()).collect(),
        f,
    ))
}

pub(crate) fn money(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |c| {
        Value::Money(f(c).round_dollars())
    })
}

pub(crate) fn transfer_money(
    g: &mut Graph,
    id: &str,
    label: &str,
    from: &str,
    cite: &str,
) -> Result<(), GraphError> {
    let from_owned = from.to_string();
    money(g, id, label, from, cite, &[from], move |c| {
        c.get_money(&from_owned)
    })
}

fn register(g: &mut Graph) -> Result<(), GraphError> {
    // -----------------------------------------------------------------------------------------
    // Page 1: Items A through H
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.it201.item_a.single",
        "Item A: Single",
        "Selected if filing status is Single",
        IT201_HEADER,
        &["ny.filing_status", "us.filing_status"],
        |c| Value::Bool(status(c) == FilingStatus::Single),
    )?;
    node(
        g,
        "ny.it201.item_a.mfj",
        "Item A: Married filing joint",
        "Selected if filing status is MFJ",
        IT201_HEADER,
        &["ny.filing_status", "us.filing_status"],
        |c| Value::Bool(status(c) == FilingStatus::Mfj),
    )?;
    node(
        g,
        "ny.it201.item_a.mfs",
        "Item A: Married filing separate",
        "Selected if filing status is MFS",
        IT201_HEADER,
        &["ny.filing_status", "us.filing_status"],
        |c| Value::Bool(status(c) == FilingStatus::Mfs),
    )?;
    node(
        g,
        "ny.it201.item_a.hoh",
        "Item A: Head of household",
        "Selected if filing status is HOH",
        IT201_HEADER,
        &["ny.filing_status", "us.filing_status"],
        |c| Value::Bool(status(c) == FilingStatus::Hoh),
    )?;
    node(
        g,
        "ny.it201.item_a.qss",
        "Item A: Qualifying surviving spouse",
        "Selected if filing status is QSS",
        IT201_HEADER,
        &["ny.filing_status", "us.filing_status"],
        |c| Value::Bool(status(c) == FilingStatus::Qss),
    )?;

    node(
        g,
        "ny.it201.item_b.yes",
        "Item B: Federal itemized Yes",
        "True if itemized deductions claimed on federal return",
        IT201_HEADER,
        &["us.f1040.itemizes"],
        |c| Value::Bool(c.get_bool("us.f1040.itemizes")),
    )?;
    node(
        g,
        "ny.it201.item_b.no",
        "Item B: Federal itemized No",
        "True if standard deduction claimed on federal return",
        IT201_HEADER,
        &["us.f1040.itemizes"],
        |c| Value::Bool(!c.get_bool("us.f1040.itemizes")),
    )?;

    node(
        g,
        "ny.it201.item_c.yes",
        "Item C: Dependent on another return Yes",
        "True if taxpayer can be claimed as dependent on another return",
        IT201_HEADER,
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |c| Value::Bool(c.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
    )?;
    node(
        g,
        "ny.it201.item_c.no",
        "Item C: Dependent on another return No",
        "True if taxpayer cannot be claimed as dependent on another return",
        IT201_HEADER,
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |c| Value::Bool(!c.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
    )?;

    node(
        g,
        "ny.it201.item_d1.yes",
        "Item D1: Foreign financial account Yes",
        "True if financial account in foreign country",
        IT201_HEADER,
        &["ny.foreign_financial_account"],
        |c| Value::Bool(c.get_bool("ny.foreign_financial_account")),
    )?;
    node(
        g,
        "ny.it201.item_d1.no",
        "Item D1: Foreign financial account No",
        "True if no financial account in foreign country",
        IT201_HEADER,
        &["ny.foreign_financial_account"],
        |c| Value::Bool(!c.get_bool("ny.foreign_financial_account")),
    )?;

    node(
        g,
        "ny.it201.item_d2_1.yes",
        "Item D2(1): Yonkers living quarters Yes",
        "True if maintained living quarters in Yonkers",
        IT201_HEADER,
        &["ny.yonkers.living_quarters"],
        |c| Value::Bool(c.get_bool("ny.yonkers.living_quarters")),
    )?;
    node(
        g,
        "ny.it201.item_d2_1.no",
        "Item D2(1): Yonkers living quarters No",
        "True if did not maintain living quarters in Yonkers",
        IT201_HEADER,
        &["ny.yonkers.living_quarters"],
        |c| Value::Bool(!c.get_bool("ny.yonkers.living_quarters")),
    )?;

    node(
        g,
        "ny.it201.item_e_1.yes",
        "Item E(1): NYC living quarters Yes",
        "True if maintained living quarters in NYC",
        IT201_HEADER,
        &["ny.nyc.living_quarters"],
        |c| Value::Bool(c.get_bool("ny.nyc.living_quarters")),
    )?;
    node(
        g,
        "ny.it201.item_e_1.no",
        "Item E(1): NYC living quarters No",
        "True if did not maintain living quarters in NYC",
        IT201_HEADER,
        &["ny.nyc.living_quarters"],
        |c| Value::Bool(!c.get_bool("ny.nyc.living_quarters")),
    )?;

    node(
        g,
        "ny.it201.item_g.code1",
        "Item G: Special condition code 1",
        "Special condition code 1",
        IT201_HEADER,
        &["ny.special_condition_code_1"],
        |c| {
            Value::Text(
                c.get_str("ny.special_condition_code_1")
                    .unwrap_or("")
                    .to_string(),
            )
        },
    )?;
    node(
        g,
        "ny.it201.item_g.code2",
        "Item G: Special condition code 2",
        "Special condition code 2",
        IT201_HEADER,
        &["ny.special_condition_code_2"],
        |c| {
            Value::Text(
                c.get_str("ny.special_condition_code_2")
                    .unwrap_or("")
                    .to_string(),
            )
        },
    )?;

    node(
        g,
        "ny.it201.item_h.count",
        "Item H: Dependents count",
        "Total qualifying dependents claimed in Item H",
        IT201_HEADER,
        &["ny.dependents.count", "us.dependents.count"],
        |c| {
            let count = if !c.get("ny.dependents.count").is_absent() {
                c.get_integer("ny.dependents.count")
            } else {
                c.get_integer("us.dependents.count")
            };
            Value::Integer(count.max(0))
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 1: PDF-layer locality and Item A–E line IDs (ny.it201.l0.*)
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.it201.l0.county",
        "County of residence",
        "Permanent home county name as of Dec 31, 2025",
        IT201_HEADER,
        &["ny.county"],
        |c| {
            c.get_str("ny.county")
                .map(|s| {
                    let truncated: String = s.chars().take(25).collect();
                    Value::Text(truncated)
                })
                .unwrap_or(Value::Absent)
        },
    )?;
    node(
        g,
        "ny.it201.l0.school.name",
        "School district name",
        "School district name",
        IT201_HEADER,
        &["ny.school_district.name"],
        |c| {
            c.get_str("ny.school_district.name")
                .map(|s| {
                    let truncated: String = s.chars().take(25).collect();
                    Value::Text(truncated)
                })
                .unwrap_or(Value::Absent)
        },
    )?;
    node(
        g,
        "ny.it201.l0.school.code",
        "School district code",
        "3-digit school district code",
        IT201_HEADER,
        &["ny.school_district.code"],
        |c| {
            c.get_str("ny.school_district.code")
                .map(|s| Value::Text(s.to_string()))
                .unwrap_or(Value::Absent)
        },
    )?;

    for (suffix, item_a_node) in [
        ("single", "ny.it201.item_a.single"),
        ("mfj", "ny.it201.item_a.mfj"),
        ("mfs", "ny.it201.item_a.mfs"),
        ("hoh", "ny.it201.item_a.hoh"),
        ("qss", "ny.it201.item_a.qss"),
    ] {
        let src = item_a_node.to_string();
        node(
            g,
            &format!("ny.it201.l0.itema.{suffix}"),
            &format!("Item A: {suffix}"),
            "Selected filing status",
            IT201_HEADER,
            &[item_a_node],
            move |c| Value::Bool(c.get_bool(&src)),
        )?;
    }

    for (l0_id, label, src_id) in [
        (
            "ny.it201.l0.itemb.yes",
            "Item B: Federal itemized Yes",
            "ny.it201.item_b.yes",
        ),
        (
            "ny.it201.l0.itemb.no",
            "Item B: Federal itemized No",
            "ny.it201.item_b.no",
        ),
        (
            "ny.it201.l0.itemc.yes",
            "Item C: Dependent on another return Yes",
            "ny.it201.item_c.yes",
        ),
        (
            "ny.it201.l0.itemc.no",
            "Item C: Dependent on another return No",
            "ny.it201.item_c.no",
        ),
        (
            "ny.it201.l0.itemd1.yes",
            "Item D1: Foreign financial account Yes",
            "ny.it201.item_d1.yes",
        ),
        (
            "ny.it201.l0.itemd1.no",
            "Item D1: Foreign financial account No",
            "ny.it201.item_d1.no",
        ),
        (
            "ny.it201.l0.itemd2.yes",
            "Item D2(1): Yonkers living quarters Yes",
            "ny.it201.item_d2_1.yes",
        ),
        (
            "ny.it201.l0.itemd2.no",
            "Item D2(1): Yonkers living quarters No",
            "ny.it201.item_d2_1.no",
        ),
        (
            "ny.it201.l0.iteme.yes",
            "Item E(1): NYC living quarters Yes",
            "ny.it201.item_e_1.yes",
        ),
        (
            "ny.it201.l0.iteme.no",
            "Item E(1): NYC living quarters No",
            "ny.it201.item_e_1.no",
        ),
    ] {
        let src = src_id.to_string();
        node(g, l0_id, label, label, IT201_HEADER, &[src_id], move |c| {
            Value::Bool(c.get_bool(&src))
        })?;
    }

    // -----------------------------------------------------------------------------------------
    // Page 2: Federal Income and Adjustments (Lines 1 through 19)
    // -----------------------------------------------------------------------------------------
    transfer_money(
        g,
        "ny.it201.l1",
        "Wages, salaries, tips",
        "us.f1040.l1z",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l2",
        "Taxable interest income",
        "us.f1040.l2b",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l3",
        "Ordinary dividends",
        "us.f1040.l3b",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l4",
        "Taxable state and local refunds",
        "us.sch1.l1",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l5",
        "Alimony received",
        "us.sch1.l2a",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l6",
        "Business income or loss",
        "us.sch1.l3",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l7",
        "Capital gain or loss",
        "us.f1040.l7a",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l8",
        "Other gains or losses",
        "us.sch1.l4",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l9",
        "Taxable IRA distributions",
        "us.f1040.l4b",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l10",
        "Taxable pensions and annuities",
        "us.f1040.l5b",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l11",
        "Rental real estate, royalties, partnerships, etc.",
        "us.sch1.l5",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l12",
        "Rental real estate in line 11 (informational)",
        "ny.rental_real_estate_in_line11",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l13",
        "Farm income or loss",
        "us.sch1.l6",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l14",
        "Unemployment compensation",
        "us.sch1.l7",
        IT201_INC,
    )?;
    transfer_money(
        g,
        "ny.it201.l15",
        "Taxable Social Security benefits",
        "us.f1040.l6b",
        IT201_INC,
    )?;
    transfer_money(g, "ny.it201.l16", "Other income", "us.sch1.l9", IT201_INC)?;

    money(
        g,
        "ny.it201.l17",
        "Total federal income",
        "Add lines 1 through 11 and 13 through 16 (Line 12 excluded)",
        IT201_INC,
        &[
            "ny.it201.l1",
            "ny.it201.l2",
            "ny.it201.l3",
            "ny.it201.l4",
            "ny.it201.l5",
            "ny.it201.l6",
            "ny.it201.l7",
            "ny.it201.l8",
            "ny.it201.l9",
            "ny.it201.l10",
            "ny.it201.l11",
            "ny.it201.l13",
            "ny.it201.l14",
            "ny.it201.l15",
            "ny.it201.l16",
        ],
        |c| {
            let m = |id: &str| c.get_money(id);
            m("ny.it201.l1")
                + m("ny.it201.l2")
                + m("ny.it201.l3")
                + m("ny.it201.l4")
                + m("ny.it201.l5")
                + m("ny.it201.l6")
                + m("ny.it201.l7")
                + m("ny.it201.l8")
                + m("ny.it201.l9")
                + m("ny.it201.l10")
                + m("ny.it201.l11")
                + m("ny.it201.l13")
                + m("ny.it201.l14")
                + m("ny.it201.l15")
                + m("ny.it201.l16")
        },
    )?;

    transfer_money(
        g,
        "ny.it201.l18",
        "Total federal adjustments to income",
        "us.sch1.l26",
        IT201_INC,
    )?;

    money(
        g,
        "ny.it201.l19",
        "Federal adjusted gross income",
        "Line 17 minus Line 18",
        IT201_INC,
        &["ny.it201.l17", "ny.it201.l18", "us.f1040.l11b"],
        |c| {
            if let Some(agi) = c.get("us.f1040.l11b").as_money() {
                agi
            } else {
                let l17 = c.get_money("ny.it201.l17");
                let l18 = c.get_money("ny.it201.l18");
                l17 - l18
            }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 2: New York Additions (Lines 20 through 24)
    // -----------------------------------------------------------------------------------------
    transfer_money(
        g,
        "ny.it201.l20",
        "Interest on state/local bonds (non-NY)",
        "ny.bond_interest_non_ny",
        IT201_ADD,
    )?;

    money(
        g,
        "ny.it201.l21",
        "Public employee 414(h) contributions",
        "Sum of 414(h) retirement contributions from W-2 box 14",
        IT201_ADD,
        &["ny.public_employee_414h", "us.w2.*.box14*"],
        |c| {
            let mut sum_414h = c.get_money("ny.public_employee_414h");
            for (k, v) in c.query("us.w2.*.box14*") {
                if k.contains("414") {
                    sum_414h += v.as_money().unwrap_or(Money::ZERO);
                }
            }
            sum_414h
        },
    )?;

    money(
        g,
        "ny.it201.l22",
        "New York's 529 nonqualified withdrawals",
        "Line 22 worksheet: nonqualified withdrawals minus basis recovery",
        IT201_ADD,
        &[
            "ny.nys_529_nonqualified_withdrawal",
            "ny.529_total_contributions",
            "ny.529_prior_subtractions",
            "ny.529_prior_additions",
            "ny.nys_529_contributions",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            let l1 = c.get_money("ny.nys_529_nonqualified_withdrawal");
            if l1 == Money::ZERO {
                return Money::ZERO;
            }
            let l2 = c.get_money("ny.529_total_contributions");
            let prior_sub = c.get_money("ny.529_prior_subtractions");
            let l5 = c.get_money("ny.529_prior_additions");
            if l2 == Money::ZERO && prior_sub == Money::ZERO && l5 == Money::ZERO {
                return l1;
            }
            let params = Params::load();
            let cap = if status(c) == FilingStatus::Mfj {
                params.modifications.nys_529_deduction_cap_mfj
            } else {
                params.modifications.nys_529_deduction_cap_single
            };
            let cur_sub = c.get_money("ny.nys_529_contributions").min(cap);
            let l3 = cur_sub + prior_sub;
            let l4 = (l2 - l3).non_negative();
            let l6 = l4 + l5;
            (l1 - l6).non_negative()
        },
    )?;
    transfer_money(
        g,
        "ny.it201.l23",
        "Other additions (Form IT-225)",
        "ny.other_additions_it225",
        IT201_ADD,
    )?;

    money(
        g,
        "ny.it201.l24",
        "Total additions",
        "Line 19 plus lines 20 through 23",
        IT201_ADD,
        &[
            "ny.it201.l19",
            "ny.it201.l20",
            "ny.it201.l21",
            "ny.it201.l22",
            "ny.it201.l23",
        ],
        |c| {
            let m = |id: &str| c.get_money(id);
            m("ny.it201.l19")
                + m("ny.it201.l20")
                + m("ny.it201.l21")
                + m("ny.it201.l22")
                + m("ny.it201.l23")
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 2: New York Subtractions (Lines 25 through 33)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l25",
        "State/local tax refund modification",
        "Line 4 plus any NYS inflation refund check in line 19",
        IT201_SUB,
        &["ny.it201.l4", "ny.state_local_tax_refund_in_fed_agi"],
        |c| {
            let l4 = c.get_money("ny.it201.l4");
            let inflation_refund = c.get_money("ny.state_local_tax_refund_in_fed_agi");
            l4 + inflation_refund
        },
    )?;

    transfer_money(
        g,
        "ny.it201.l26",
        "NYS and local government and federal pensions",
        "ny.pension_nys_govt",
        IT201_SUB,
    )?;
    transfer_money(
        g,
        "ny.it201.l27",
        "Taxable Social Security subtraction",
        "ny.it201.l15",
        IT201_SUB,
    )?;

    money(
        g,
        "ny.it201.l28",
        "Interest income on U.S. government bonds",
        "U.S. government bond interest included in federal income",
        IT201_SUB,
        &["ny.us_obligation_interest", "us.1099-int.*.box3"],
        |c| {
            let direct = c.get_money("ny.us_obligation_interest");
            if direct > Money::ZERO {
                direct
            } else {
                c.sum_money("us.1099-int.*.box3")
            }
        },
    )?;

    money(
        g,
        "ny.it201.l29",
        "Pension and annuity income exclusion",
        "Qualifying pension/annuity exclusion up to $20,000 per eligible individual",
        IT201_SUB,
        &[
            "ny.pension_exclusion_taxpayer",
            "ny.pension_exclusion_spouse",
            "ny.beneficiary_pension_exclusion",
            "ny.it201.l9",
            "ny.it201.l10",
            "ny.it201.l26",
        ],
        |c| {
            let params = Params::load();
            let cap = params.modifications.pension_exclusion_cap;
            let taxpayer = c.get_money("ny.pension_exclusion_taxpayer").min(cap);
            let spouse = c.get_money("ny.pension_exclusion_spouse").min(cap);
            let beneficiary = c.get_money("ny.beneficiary_pension_exclusion").min(cap);
            let sum_claimed = taxpayer + spouse + beneficiary;

            // Total Line 29 is capped at taxable IRA + pension income (l9 + l10 - l26)
            let l9 = c.get_money("ny.it201.l9");
            let l10 = c.get_money("ny.it201.l10");
            let l26 = c.get_money("ny.it201.l26");
            let available_pension = ((l9 + l10) - l26).non_negative();
            sum_claimed.min(available_pension)
        },
    )?;

    money(
        g,
        "ny.it201.l30",
        "New York's 529 college savings deduction",
        "Allowable contributions to NY 529 account up to statutory cap",
        IT201_SUB,
        &[
            "ny.nys_529_contributions",
            "ny.529_qualified_earnings_in_fed_agi",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            let params = Params::load();
            let cap = if status(c) == FilingStatus::Mfj {
                params.modifications.nys_529_deduction_cap_mfj
            } else {
                params.modifications.nys_529_deduction_cap_single
            };
            let contrib = c.get_money("ny.nys_529_contributions").min(cap);
            let qtp_earnings = c.get_money("ny.529_qualified_earnings_in_fed_agi");
            contrib + qtp_earnings
        },
    )?;

    transfer_money(
        g,
        "ny.it201.l31",
        "Other subtractions (Form IT-225)",
        "ny.other_subtractions_it225",
        IT201_SUB,
    )?;

    money(
        g,
        "ny.it201.l32",
        "Total New York subtractions",
        "Sum of lines 25 through 31",
        IT201_SUB,
        &[
            "ny.it201.l25",
            "ny.it201.l26",
            "ny.it201.l27",
            "ny.it201.l28",
            "ny.it201.l29",
            "ny.it201.l30",
            "ny.it201.l31",
        ],
        |c| {
            let m = |id: &str| c.get_money(id);
            m("ny.it201.l25")
                + m("ny.it201.l26")
                + m("ny.it201.l27")
                + m("ny.it201.l28")
                + m("ny.it201.l29")
                + m("ny.it201.l30")
                + m("ny.it201.l31")
        },
    )?;

    money(
        g,
        "ny.it201.l33",
        "New York adjusted gross income",
        "Line 24 minus Line 32",
        IT201_SUB,
        &["ny.it201.l24", "ny.it201.l32"],
        |c| {
            let l24 = c.get_money("ny.it201.l24");
            let l32 = c.get_money("ny.it201.l32");
            l24 - l32
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 2: Standard Deduction and Exemptions (Lines 34 through 38)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l34",
        "Standard deduction",
        "New York standard deduction from table",
        IT201_DED,
        &[
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
        ],
        |c| {
            let params = Params::load();
            let is_dep = c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            params.standard_deduction.for_status(status(c), is_dep)
        },
    )?;

    node(
        g,
        "ny.it201.l34.standard",
        "Standard deduction marked",
        "True if standard deduction claimed",
        IT201_DED,
        &[],
        |_| Value::Bool(true),
    )?;

    node(
        g,
        "ny.it201.l34.itemized",
        "Itemized deduction marked",
        "False in NY-1 standard-deduction scope",
        IT201_DED,
        &[],
        |_| Value::Bool(false),
    )?;

    money(
        g,
        "ny.it201.l35",
        "Line 33 minus line 34",
        "Line 33 minus line 34 (if line 34 > line 33, enter 0)",
        IT201_DED,
        &["ny.it201.l33", "ny.it201.l34"],
        |c| {
            let l33 = c.get_money("ny.it201.l33");
            let l34 = c.get_money("ny.it201.l34");
            (l33 - l34).non_negative()
        },
    )?;

    money(
        g,
        "ny.it201.l36",
        "Dependent exemption amount",
        "Item H dependents count multiplied by $1,000",
        IT201_DED,
        &["ny.it201.item_h.count"],
        |c| {
            let params = Params::load();
            let count = c.get_integer("ny.it201.item_h.count").max(0);
            Money::from_cents(params.dependent_exemption.amount_per_dependent.cents() * count)
        },
    )?;

    money(
        g,
        "ny.it201.l37",
        "Taxable income",
        "Line 35 minus line 36 (if line 36 > line 35, enter 0)",
        IT201_DED,
        &["ny.it201.l35", "ny.it201.l36"],
        |c| {
            let l35 = c.get_money("ny.it201.l35");
            let l36 = c.get_money("ny.it201.l36");
            (l35 - l36).non_negative()
        },
    )?;

    transfer_money(
        g,
        "ny.it201.l38",
        "Taxable income from line 37",
        "ny.it201.l37",
        IT201_DED,
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 3: NYS Tax, Credits, and Other NYS Taxes (Lines 39 through 46)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l39",
        "New York State tax",
        "Tax on line 38 taxable income via Tax Table, Rate Schedule, or Worksheets 1–16",
        IT201_TAX,
        &[
            "ny.filing_status",
            "us.filing_status",
            "ny.it201.l33",
            "ny.it201.l38",
        ],
        |c| {
            let ny_agi = c.get_money("ny.it201.l33");
            let ti = c.get_money("ny.it201.l38");
            nys_tax(status(c), ny_agi, ti)
        },
    )?;

    money(
        g,
        "ny.it201.l40",
        "New York State household credit",
        "Lookup from Table 1, 2, or 3 based on federal AGI and dependents count",
        IT201_TAX,
        &[
            "ny.filing_status",
            "us.filing_status",
            "ny.it201.l19",
            "ny.it201.item_h.count",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.mfs_spouse_federal_agi",
            "ny.mfs_spouse_dependents_count",
        ],
        |c| {
            let fed_agi = c.get_money("ny.it201.l19");
            let deps = c.get_integer("ny.it201.item_h.count").max(0) as usize;
            let is_dep = c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            let mfs_spouse_agi = c.get("ny.mfs_spouse_federal_agi").as_money();
            let mfs_spouse_deps = c
                .get("ny.mfs_spouse_dependents_count")
                .as_integer()
                .map(|n| n.max(0) as usize);
            nys_household_credit(
                status(c),
                fed_agi,
                deps,
                is_dep,
                mfs_spouse_agi,
                mfs_spouse_deps,
            )
        },
    )?;

    money(
        g,
        "ny.it201.l41",
        "Resident credit (Form IT-112-R)",
        "Form IT-112-R Line 34 or direct override ny.resident_credit_it112r",
        IT201_TAX,
        &["ny.it112r.l34", "ny.resident_credit_it112r"],
        |c| {
            let direct = c.get_money("ny.resident_credit_it112r");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("ny.it112r.l34")
            }
        },
    )?;
    money(
        g,
        "ny.it201.l42",
        "Other NYS nonrefundable credits (Form IT-201-ATT)",
        "Form IT-201-ATT line 7 or ny.other_nonrefundable_credits_it201att",
        IT201_TAX,
        &["ny.it201att.l7", "ny.other_nonrefundable_credits_it201att"],
        |c| {
            let l7 = c.get_money("ny.it201att.l7");
            if l7 > Money::ZERO {
                l7
            } else {
                c.get_money("ny.other_nonrefundable_credits_it201att")
            }
        },
    )?;

    money(
        g,
        "ny.it201.l43",
        "Total nonrefundable credits",
        "Add lines 40, 41, and 42",
        IT201_TAX,
        &["ny.it201.l40", "ny.it201.l41", "ny.it201.l42"],
        |c| {
            let m = |id: &str| c.get_money(id);
            m("ny.it201.l40") + m("ny.it201.l41") + m("ny.it201.l42")
        },
    )?;

    money(
        g,
        "ny.it201.l44",
        "Line 39 minus line 43",
        "Line 39 minus line 43 (if line 43 > line 39, enter 0)",
        IT201_TAX,
        &["ny.it201.l39", "ny.it201.l43"],
        |c| {
            let l39 = c.get_money("ny.it201.l39");
            let l43 = c.get_money("ny.it201.l43");
            (l39 - l43).non_negative()
        },
    )?;

    money(
        g,
        "ny.it201.l45",
        "Net other New York State taxes (Form IT-201-ATT)",
        "Form IT-201-ATT line 30 or ny.net_other_nys_taxes_it201att",
        IT201_TAX,
        &[
            "ny.it201att.l30",
            "ny.net_other_nys_taxes_it201att",
            "ny.other_nys_taxes_it201att",
        ],
        |c| {
            let l30 = c.get_money("ny.it201att.l30");
            if l30 > Money::ZERO {
                l30
            } else {
                let net = c.get_money("ny.net_other_nys_taxes_it201att");
                if net > Money::ZERO {
                    net
                } else {
                    c.get_money("ny.other_nys_taxes_it201att")
                }
            }
        },
    )?;

    money(
        g,
        "ny.it201.l46",
        "Total New York State taxes",
        "Line 44 plus line 45",
        IT201_TAX,
        &["ny.it201.l44", "ny.it201.l45"],
        |c| {
            let l44 = c.get_money("ny.it201.l44");
            let l45 = c.get_money("ny.it201.l45");
            l44 + l45
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 3: New York City, Yonkers, and MCTMT (Lines 47 through 58)
    // -----------------------------------------------------------------------------------------
    for (line_id, label) in [
        ("ny.it201.l47", "New York City taxable income"),
        ("ny.it201.l47a", "New York City resident tax"),
        ("ny.it201.l48", "New York City household credit"),
        ("ny.it201.l49", "NYC tax minus credit"),
        ("ny.it201.l50", "Part-year NYC resident tax"),
        ("ny.it201.l51", "Other New York City taxes"),
        ("ny.it201.l52", "Total NYC taxes before credits"),
        ("ny.it201.l53", "NYC nonrefundable credits"),
        ("ny.it201.l54", "NYC tax after nonrefundable credits"),
        ("ny.it201.l54a", "MCTMT net earnings base for Zone 1"),
        ("ny.it201.l54b", "MCTMT net earnings base for Zone 2"),
        ("ny.it201.l54c", "MCTMT for Zone 1"),
        ("ny.it201.l54d", "MCTMT for Zone 2"),
        ("ny.it201.l54e", "Total MCTMT"),
        ("ny.it201.l55", "Yonkers resident income tax surcharge"),
        ("ny.it201.l56", "Yonkers nonresident earnings tax"),
        ("ny.it201.l57", "Part-year Yonkers resident surcharge"),
        ("ny.it201.l58", "Total NYC, Yonkers, and MCTMT taxes"),
    ] {
        money(
            g,
            line_id,
            label,
            "$0 in NY-1 scope",
            IT201_LOCAL,
            &[],
            |_| Money::ZERO,
        )?;
    }

    // -----------------------------------------------------------------------------------------
    // Page 3: Sales or Use Tax, Voluntary Contributions, Total Taxes (Lines 59 through 62)
    // -----------------------------------------------------------------------------------------
    transfer_money(
        g,
        "ny.it201.l59",
        "Sales or use tax",
        "ny.sales_use_tax",
        IT201_TAXES,
    )?;
    money(
        g,
        "ny.it201.l60",
        "Voluntary contributions (Form IT-227)",
        "Form IT-227 Part 2 Line 1 or direct override",
        IT201_TAXES,
        &[
            "ny.it227.p2.l1",
            "ny.it201.l60",
            "ny.it201.l60.input",
            "ny.voluntary_contributions_it227",
        ],
        |c| {
            let p2_l1 = c.get_money("ny.it227.p2.l1");
            if p2_l1 > Money::ZERO {
                p2_l1
            } else {
                let d1 = c.get_money("ny.it201.l60");
                if d1 > Money::ZERO {
                    d1
                } else {
                    let d2 = c.get_money("ny.it201.l60.input");
                    if d2 > Money::ZERO {
                        d2
                    } else {
                        c.get_money("ny.voluntary_contributions_it227")
                    }
                }
            }
        },
    )?;

    money(
        g,
        "ny.it201.l61",
        "Total NYS, NYC, Yonkers, sales tax, MCTMT, and contributions",
        "Add lines 46, 58, 59, and 60",
        IT201_TAXES,
        &[
            "ny.it201.l46",
            "ny.it201.l58",
            "ny.it201.l59",
            "ny.it201.l60",
        ],
        |c| {
            let m = |id: &str| c.get_money(id);
            m("ny.it201.l46") + m("ny.it201.l58") + m("ny.it201.l59") + m("ny.it201.l60")
        },
    )?;

    transfer_money(
        g,
        "ny.it201.l62",
        "Total taxes from line 61",
        "ny.it201.l61",
        IT201_TAXES,
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 4: Refundable Credits, Withholding, Payments (Lines 63 through 76)
    // -----------------------------------------------------------------------------------------
    for (line_id, label) in [
        ("ny.it201.l63", "Empire State child credit (Form IT-213)"),
        (
            "ny.it201.l64",
            "NYS/NYC child and dependent care credit (Form IT-216)",
        ),
        ("ny.it201.l65", "NYS earned income credit (Form IT-215)"),
        ("ny.it201.l66", "NYS noncustodial parent EIC (Form IT-209)"),
        ("ny.it201.l67", "Real property tax credit (Form IT-214)"),
        ("ny.it201.l68", "College tuition credit (Form IT-272)"),
        ("ny.it201.l69", "NYC school tax credit (fixed)"),
        ("ny.it201.l69a", "NYC school tax credit (rate reduction)"),
        ("ny.it201.l70", "NYC earned income credit"),
        ("ny.it201.l70a", "NYC income tax elimination credit"),
    ] {
        money(
            g,
            line_id,
            label,
            "$0 in NY-1 scope",
            IT201_PMT,
            &[],
            |_| Money::ZERO,
        )?;
    }

    money(
        g,
        "ny.it201.l71",
        "Other refundable credits (Form IT-201-ATT)",
        "Form IT-201-ATT Line 18 or direct inputs",
        IT201_PMT,
        &[
            "ny.it201att.l18",
            "ny.it201att.l13",
            "ny.claim_of_right_credit_it257",
            "ny.other_refundable_credits_it201att",
        ],
        |c| {
            let l18 = c.get_money("ny.it201att.l18");
            if l18 > Money::ZERO {
                l18
            } else {
                let l13 = c.get_money("ny.it201att.l13");
                let claim = c.get_money("ny.claim_of_right_credit_it257");
                let other = c.get_money("ny.other_refundable_credits_it201att");
                if l13 > Money::ZERO {
                    l13 + claim
                } else {
                    claim + other
                }
            }
        },
    )?;

    money(
        g,
        "ny.it201.l72",
        "Total New York State tax withheld",
        "Sum of NY tax withheld reported on Forms IT-2, IT-1099-R, 1099-G, and W-2G",
        IT201_PMT,
        &[
            "us.w2.*.box17",
            "us.w2.*.box15",
            "us.1099-r.*.box14",
            "us.1099-r.*.box15",
            "us.1099-g.*.box11",
            "us.1099-g.*.box10a",
            "us.w2g.*.box15",
            "us.w2g.*.box13",
            "ny.withholding.taxpayer",
            "ny.withholding.spouse",
        ],
        |c| {
            let mut withheld =
                c.get_money("ny.withholding.taxpayer") + c.get_money("ny.withholding.spouse");

            let doc_specs = [
                ("W-2", "us.w2.*.box17", ".box17", ".box15", "box 15"),
                ("1099-R", "us.1099-r.*.box14", ".box14", ".box15", "box 15"),
                (
                    "1099-G",
                    "us.1099-g.*.box11",
                    ".box11",
                    ".box10a",
                    "box 10a",
                ),
                ("W-2G", "us.w2g.*.box15", ".box15", ".box13", "box 13"),
            ];
            for (doc_name, pattern, tax_box, state_box, box_label) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    let state_id = tax_id.replace(tax_box, state_box);
                    match c.get_str(&state_id) {
                        Some(s) if s.eq_ignore_ascii_case("NY") => {
                            withheld += v.as_money().unwrap_or(Money::ZERO);
                        }
                        None if v.as_money().is_some_and(|m| !m.is_zero()) => {
                            c.emit_unsupported(
                                format!("{doc_name} state withholding requires {box_label} to identify New York"),
                                vec![state_id],
                                Some(IT201_PMT.into()),
                            );
                        }
                        _ => {}
                    }
                }
            }
            withheld
        },
    )?;

    money(
        g,
        "ny.it201.l73",
        "Total NYC tax withheld",
        "$0 in NY-1 scope",
        IT201_PMT,
        &[],
        |_| Money::ZERO,
    )?;
    money(
        g,
        "ny.it201.l74",
        "Total Yonkers tax withheld",
        "$0 in NY-1 scope",
        IT201_PMT,
        &[],
        |_| Money::ZERO,
    )?;

    money(
        g,
        "ny.it201.l75",
        "Total estimated tax and extension payments",
        "2025 estimated tax payments + 2024 applied overpayment + Form IT-370 payment",
        IT201_PMT,
        &[
            "ny.estimated_payments_made",
            "ny.it2105_9.estimated_payment.**",
            "ny.it2105_9.pmt.**",
            "ny.prior_year_overpayment_applied",
            "ny.it2105_9.prior_overpayment_applied",
            "ny.extension_payment_it370",
        ],
        |c| {
            let es = if !c.get("ny.estimated_payments_made").is_absent() {
                c.get_money("ny.estimated_payments_made")
            } else {
                crate::it2105_9_regular::collect_ny_estimated_payments(c)
            };
            let ovp = if !c.get("ny.prior_year_overpayment_applied").is_absent() {
                c.get_money("ny.prior_year_overpayment_applied")
            } else {
                c.get_money("ny.it2105_9.prior_overpayment_applied")
            };
            es + ovp + c.get_money("ny.extension_payment_it370")
        },
    )?;

    money(
        g,
        "ny.it201.l76",
        "Total payments",
        "Sum of lines 63 through 75",
        IT201_PMT,
        &[
            "ny.it201.l63",
            "ny.it201.l64",
            "ny.it201.l65",
            "ny.it201.l66",
            "ny.it201.l67",
            "ny.it201.l68",
            "ny.it201.l69",
            "ny.it201.l69a",
            "ny.it201.l70",
            "ny.it201.l70a",
            "ny.it201.l71",
            "ny.it201.l72",
            "ny.it201.l73",
            "ny.it201.l74",
            "ny.it201.l75",
        ],
        |c| {
            let m = |id: &str| c.get_money(id);
            m("ny.it201.l63")
                + m("ny.it201.l64")
                + m("ny.it201.l65")
                + m("ny.it201.l66")
                + m("ny.it201.l67")
                + m("ny.it201.l68")
                + m("ny.it201.l69")
                + m("ny.it201.l69a")
                + m("ny.it201.l70")
                + m("ny.it201.l70a")
                + m("ny.it201.l71")
                + m("ny.it201.l72")
                + m("ny.it201.l73")
                + m("ny.it201.l74")
                + m("ny.it201.l75")
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 4: Overpayment, Refund, Amount Owed (Lines 77 through 80)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l77",
        "Amount overpaid",
        "Line 76 minus Line 62 (if line 76 > line 62, else 0)",
        IT201_BAL,
        &["ny.it201.l76", "ny.it201.l62"],
        |c| {
            let l76 = c.get_money("ny.it201.l76");
            let l62 = c.get_money("ny.it201.l62");
            (l76 - l62).non_negative()
        },
    )?;

    transfer_money(
        g,
        "ny.it201.l78a",
        "Refund deposit to NYS 529 account (Form IT-195)",
        "ny.refund.apply_to_529",
        IT201_BAL,
    )?;
    transfer_money(
        g,
        "ny.it201.l79",
        "Applied to 2026 estimated tax",
        "ny.refund.apply_to_2026_estimated_tax",
        IT201_BAL,
    )?;

    money(
        g,
        "ny.it201.l78",
        "Amount of line 77 available for refund",
        "Line 77 minus line 79",
        IT201_BAL,
        &["ny.it201.l77", "ny.it201.l79"],
        |c| {
            let l77 = c.get_money("ny.it201.l77");
            let l79 = c.get_money("ny.it201.l79");
            (l77 - l79).non_negative()
        },
    )?;

    money(
        g,
        "ny.it201.l78b",
        "Total refund after NYS 529 deposit",
        "Line 78 minus line 78a",
        IT201_BAL,
        &["ny.it201.l78", "ny.it201.l78a"],
        |c| {
            let l78 = c.get_money("ny.it201.l78");
            let l78a = c.get_money("ny.it201.l78a");
            (l78 - l78a).non_negative()
        },
    )?;

    money(
        g,
        "ny.it201.l81",
        "Estimated tax penalty (Form IT-2105.9)",
        "Form IT-2105.9 penalty (Short or Regular Method) or direct override",
        IT201_BAL,
        &[
            "ny.it2105_9.active",
            "ny.it2105_9.penalty",
            "ny.it201.l81",
            "ny.it201.l81.input",
            "ny.estimated_tax_penalty_it2105_9",
        ],
        |c| {
            if c.get_bool("ny.it2105_9.active") {
                return c.get_money("ny.it2105_9.penalty");
            }
            let d1 = c.get_money("ny.it201.l81");
            if d1 > Money::ZERO {
                return d1;
            }
            let d2 = c.get_money("ny.it201.l81.input");
            if d2 > Money::ZERO {
                return d2;
            }
            c.get_money("ny.estimated_tax_penalty_it2105_9")
        },
    )?;
    transfer_money(
        g,
        "ny.it201.l82",
        "Other penalties and interest",
        "ny.other_penalties_and_interest",
        IT201_BAL,
    )?;

    money(
        g,
        "ny.it201.l80",
        "Amount you owe",
        "Line 62 minus line 76 (plus penalties and interest on lines 81 and 82)",
        IT201_BAL,
        &[
            "ny.it201.l62",
            "ny.it201.l76",
            "ny.it201.l81",
            "ny.it201.l82",
        ],
        |c| {
            let l62 = c.get_money("ny.it201.l62");
            let l76 = c.get_money("ny.it201.l76");
            let l81 = c.get_money("ny.it201.l81");
            let l82 = c.get_money("ny.it201.l82");
            if l76 < l62 + l81 + l82 {
                (l62 + l81 + l82 - l76).non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;

    // Combined refund or owed line for dashboard summary: positive if refund, negative if owed
    money(
        g,
        "ny.it201.refund_or_owed",
        "New York refund or amount owed",
        "Line 78 minus Line 80",
        IT201_BAL,
        &["ny.it201.l78", "ny.it201.l80"],
        |c| {
            let l78 = c.get_money("ny.it201.l78");
            let l80 = c.get_money("ny.it201.l80");
            l78 - l80
        },
    )?;

    node(
        g,
        "ny.it201.l84.amount",
        "Electronic funds withdrawal amount",
        "Payment amount to withdraw (must equal line 80 amount)",
        IT201_BAL,
        &[
            "ny.pay_by_electronic_funds_withdrawal",
            "ny.efw.amount",
            "ny.it201.l80",
        ],
        |c| {
            if c.get_bool("ny.pay_by_electronic_funds_withdrawal") {
                let amt = c
                    .get("ny.efw.amount")
                    .as_money()
                    .unwrap_or_else(|| c.get_money("ny.it201.l80"));
                Value::Money(amt)
            } else {
                Value::Absent
            }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-2 and Form IT-201-V PDF-layer lines
    // -----------------------------------------------------------------------------------------
    for i in 0..2 {
        let b1 = format!("us.w2.{i}.box1");
        let b15 = format!("us.w2.{i}.box15");
        let b16 = format!("us.w2.{i}.box16");
        let b17 = format!("us.w2.{i}.box17");

        let b1_owned = b1.clone();
        let b15_owned1 = b15.clone();
        money(
            g,
            &format!("ny.it2.{i}.l1"),
            &format!("Form IT-2 stub {i} federal wages"),
            "Federal wages from Form W-2 box 1 if state box matches NY",
            "Form IT-2 (2025)",
            &[&b1, &b15],
            move |c| {
                let is_ny = c
                    .get_str(&b15_owned1)
                    .is_some_and(|s| s.eq_ignore_ascii_case("NY"));
                if is_ny {
                    c.get_money(&b1_owned)
                } else {
                    Money::ZERO
                }
            },
        )?;

        let b16_owned = b16.clone();
        let b15_owned2 = b15.clone();
        money(
            g,
            &format!("ny.it2.{i}.l16a"),
            &format!("Form IT-2 stub {i} NY state wages"),
            "NY state wages from Form W-2 box 16",
            "Form IT-2 (2025)",
            &[&b16, &b15],
            move |c| {
                let is_ny = c
                    .get_str(&b15_owned2)
                    .is_some_and(|s| s.eq_ignore_ascii_case("NY"));
                if is_ny {
                    c.get_money(&b16_owned)
                } else {
                    Money::ZERO
                }
            },
        )?;

        let b17_owned = b17.clone();
        let b15_owned3 = b15.clone();
        money(
            g,
            &format!("ny.it2.{i}.l17a"),
            &format!("Form IT-2 stub {i} NY state tax withheld"),
            "NY state tax withheld from Form W-2 box 17",
            "Form IT-2 (2025)",
            &[&b17, &b15],
            move |c| {
                let is_ny = c
                    .get_str(&b15_owned3)
                    .is_some_and(|s| s.eq_ignore_ascii_case("NY"));
                if is_ny {
                    c.get_money(&b17_owned)
                } else {
                    Money::ZERO
                }
            },
        )?;
    }

    transfer_money(
        g,
        "ny.it201v.l1",
        "Form IT-201-V payment amount",
        "ny.it201.l80",
        "Form IT-201-V (2025)",
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-1099-R PDF-layer lines
    // -----------------------------------------------------------------------------------------
    for i in 0..2 {
        let b1 = format!("us.1099-r.{i}.box1");
        let b2a = format!("us.1099-r.{i}.box2a");
        let b4 = format!("us.1099-r.{i}.box4");
        let b14 = format!("us.1099-r.{i}.box14");
        let b15 = format!("us.1099-r.{i}.box15");

        let b1_owned = b1.clone();
        let b14_owned1 = b14.clone();
        let b15_owned1 = b15.clone();
        money(
            g,
            &format!("ny.it1099r.{i}.l1"),
            &format!("Form IT-1099-R stub {i} gross distribution"),
            "Gross distribution from Form 1099-R box 1 if state box matches NY",
            "Form IT-1099-R (2025)",
            &[&b1, &b14, &b15],
            move |c| {
                let is_ny = c
                    .get_str(&b15_owned1)
                    .is_some_and(|s| s.eq_ignore_ascii_case("NY"))
                    || (c.get_str(&b15_owned1).is_none() && c.get_money(&b14_owned1) > Money::ZERO);
                if is_ny {
                    c.get_money(&b1_owned)
                } else {
                    Money::ZERO
                }
            },
        )?;

        let b2a_owned = b2a.clone();
        let b14_owned2 = b14.clone();
        let b15_owned2 = b15.clone();
        money(
            g,
            &format!("ny.it1099r.{i}.l2a"),
            &format!("Form IT-1099-R stub {i} taxable amount"),
            "Taxable amount from Form 1099-R box 2a if state box matches NY",
            "Form IT-1099-R (2025)",
            &[&b2a, &b14, &b15],
            move |c| {
                let is_ny = c
                    .get_str(&b15_owned2)
                    .is_some_and(|s| s.eq_ignore_ascii_case("NY"))
                    || (c.get_str(&b15_owned2).is_none() && c.get_money(&b14_owned2) > Money::ZERO);
                if is_ny {
                    c.get_money(&b2a_owned)
                } else {
                    Money::ZERO
                }
            },
        )?;

        let b4_owned = b4.clone();
        let b14_owned3 = b14.clone();
        let b15_owned3 = b15.clone();
        money(
            g,
            &format!("ny.it1099r.{i}.l4"),
            &format!("Form IT-1099-R stub {i} federal income tax withheld"),
            "Federal income tax withheld from Form 1099-R box 4 if state box matches NY",
            "Form IT-1099-R (2025)",
            &[&b4, &b14, &b15],
            move |c| {
                let is_ny = c
                    .get_str(&b15_owned3)
                    .is_some_and(|s| s.eq_ignore_ascii_case("NY"))
                    || (c.get_str(&b15_owned3).is_none() && c.get_money(&b14_owned3) > Money::ZERO);
                if is_ny {
                    c.get_money(&b4_owned)
                } else {
                    Money::ZERO
                }
            },
        )?;

        let b14_owned4 = b14.clone();
        let b15_owned4 = b15.clone();
        money(
            g,
            &format!("ny.it1099r.{i}.l14"),
            &format!("Form IT-1099-R stub {i} NY state tax withheld"),
            "NY state tax withheld from Form 1099-R box 14 if state box matches NY",
            "Form IT-1099-R (2025)",
            &[&b14, &b15],
            move |c| {
                let is_ny = c
                    .get_str(&b15_owned4)
                    .is_some_and(|s| s.eq_ignore_ascii_case("NY"))
                    || (c.get_str(&b15_owned4).is_none() && c.get_money(&b14_owned4) > Money::ZERO);
                if is_ny {
                    c.get_money(&b14_owned4)
                } else {
                    Money::ZERO
                }
            },
        )?;
    }

    // -----------------------------------------------------------------------------------------
    // Scope and Validation Diagnostics
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.scope",
        "New York scope and validation check",
        "Checks that return is within NY-1 full-year resident scope and valid",
        IT201,
        &[
            "ny.residency",
            "ny.filing_status",
            "us.filing_status",
            "ny.item_a_joint_exception",
            "ny.it201.l57",
            "ny.yonkers.months_lived_taxpayer",
            "ny.yonkers.months_lived_spouse",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.part_year",
            "ny.yonkers.joint_mixed_residency",
            "ny.yonkers.living_quarters",
            "ny.yonkers.worked_in_yonkers",
            "ny.yonkers.resident_surcharge",
            "ny.yonkers.nonresident_earnings_tax_y203",
            "ny.mctmt.zone1_net_earnings",
            "ny.mctmt.zone2_net_earnings",
            "ny.deduction_choice",
            "ny.it196.itemized_deductions",
            "ny.it196.l40",
            "ny.it196.l48",
            "ny.it196.l49",
            "ny.other_additions_it225",
            "ny.other_subtractions_it225",
            "ny.resident_credit_it112r",
            "ny.it112c.claimed",
            "ny.it112r.dual_residency",
            "ny.it112r.required",
            "ny.it112r.tax_paid_taxpayer",
            "ny.it112r.l34",
            "ny.it112r.other_state",
            "ny.it112r.col_b.l22",
            "ny.it112r.col_a.l22",
            "ny.other_nonrefundable_credits_it201att",
            "ny.net_other_nys_taxes_it201att",
            "ny.voluntary_contributions_it227",
            "ny.noncustodial_eic_it209",
            "ny.other_refundable_credits_it201att",
            "ny.estimated_tax_penalty_it2105_9",
            "ny.other_penalties_and_interest",
            "ny.refund.apply_to_529",
            "ny.refund.apply_to_2026_estimated_tax",
            "ny.pay_by_electronic_funds_withdrawal",
            "ny.efw.amount",
            "ny.it201.l77",
            "ny.it201.l80",
            "ny.it201.item_h.count",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.it360_1.l77",
            "ny.it360_1.col_c.l1",
            "ny.it360_1.col_c.l16",
            "ny.it360_1.required",
        ],
        |c| {
            // Residency check
            if let Some(res) = c.get_str("ny.residency") {
                if !matches!(
                    res,
                    "full_year_resident" | "part_year_resident" | "nonresident"
                ) {
                    c.emit_unsupported(
                        "Taxpayer residency status is not recognized",
                        vec!["ny.residency".into()],
                        Some("IT-201-I (2025) p.3".into()),
                    );
                }
            }

            // Item A Joint exception check
            if let Some(exc) = c.get_str("ny.item_a_joint_exception") {
                if exc != "none" {
                    c.emit_unsupported(
                        "Item A joint filing status exceptions are outside NY-1 scope",
                        vec!["ny.item_a_joint_exception".into()],
                        Some("IT-201-I (2025) pp.4–5".into()),
                    );
                }
            }

            // Filing status mismatch
            if let (Some(ny_st), Some(us_st)) =
                (c.get_str("ny.filing_status"), c.get_str("us.filing_status"))
            {
                if ny_st != us_st {
                    c.emit_unsupported(
                        "Filing status on New York return does not match federal return",
                        vec!["ny.filing_status".into(), "us.filing_status".into()],
                        Some("IT-201-I (2025) pp.4–5".into()),
                    );
                }
            }

            // Part-year Yonkers (only unsupported when Form IT-360.1 part-year Yonkers inputs are absent)
            let tp_yonkers_months = c.get_integer("ny.yonkers.months_lived_taxpayer");
            let sp_yonkers_months = c.get_integer("ny.yonkers.months_lived_spouse");
            let has_it360_1_yonkers = c.get_money("ny.it360_1.l77") > Money::ZERO
                || c.get_money("ny.it360_1.col_c.l1") > Money::ZERO
                || c.get_money("ny.it360_1.col_c.l16") > Money::ZERO
                || c.get_bool("ny.it360_1.required");
            let is_part_year_yonkers = (c.get_money("ny.it201.l57") > Money::ZERO
                || (1..=11).contains(&tp_yonkers_months)
                || (status(c) == FilingStatus::Mfj && (1..=11).contains(&sp_yonkers_months))
                || c.get_bool("ny.yonkers.part_year"))
                && !has_it360_1_yonkers;
            if is_part_year_yonkers {
                c.emit_unsupported(
                    "Part-year Yonkers resident income tax surcharge (Form IT-360.1, Line 57) is outside current scope",
                    vec!["ny.it201.l57".into()],
                    Some("IT-201-I (2025) p.18".into()),
                );
            }

            // Mixed-residency MFJ Yonkers
            if status(c) == FilingStatus::Mfj {
                let tp_full = tp_yonkers_months == 12
                    || (tp_yonkers_months == 0 && c.get_bool("ny.yonkers.full_year_resident"));
                let sp_full = sp_yonkers_months == 12
                    || (sp_yonkers_months == 0 && c.get_bool("ny.yonkers.full_year_resident"));
                let sp_specified = !c.get("ny.yonkers.months_lived_spouse").is_absent();
                let tp_specified = !c.get("ny.yonkers.months_lived_taxpayer").is_absent();
                let mixed = c.get_bool("ny.yonkers.joint_mixed_residency")
                    || (tp_full
                        && sp_specified
                        && sp_yonkers_months == 0
                        && !c.get_bool("ny.yonkers.full_year_resident"))
                    || (sp_full
                        && tp_specified
                        && tp_yonkers_months == 0
                        && !c.get_bool("ny.yonkers.full_year_resident"));
                if mixed {
                    c.emit_unsupported(
                        "Joint return with mixed Yonkers residency requires special condition code Y1 and separate return computation",
                        vec!["ny.yonkers.months_lived_taxpayer".into()],
                        Some("IT-201-I (2025) p.5".into()),
                    );
                }
            }

            // Itemized deduction
            if (c
                .get_str("ny.deduction_choice")
                .is_some_and(|s| s == "itemized")
                && c.get_money("ny.it196.l40") == Money::ZERO
                && c.get_money("ny.it196.l48") == Money::ZERO
                && c.get_money("ny.it196.l49") == Money::ZERO)
                || c.get_money("ny.it196.itemized_deductions") > Money::ZERO
            {
                c.emit_unsupported(
                    "New York itemized deductions (Form IT-196) require Form IT-196 schedule inputs",
                    vec!["ny.deduction_choice".into()],
                    Some("IT-201-I (2025) p.11".into()),
                );
            }

            // Form IT-225
            if c.get_money("ny.other_additions_it225") > Money::ZERO {
                c.emit_unsupported(
                    "Form IT-225 additions (Line 23) are outside NY-1 scope",
                    vec!["ny.other_additions_it225".into()],
                    Some("IT-201-I (2025) p.8".into()),
                );
            }
            if c.get_money("ny.other_subtractions_it225") > Money::ZERO {
                c.emit_unsupported(
                    "Form IT-225 subtractions (Line 31) are outside NY-1 scope",
                    vec!["ny.other_subtractions_it225".into()],
                    Some("IT-201-I (2025) p.10".into()),
                );
            }

            // Form IT-112-R and Form IT-112-C scope and validations
            if c.get_bool("ny.it112c.claimed") {
                c.emit_unsupported(
                    "Canadian province credit (Form IT-112-C) is outside NY-5 scope",
                    vec!["ny.it112c.claimed".into()],
                    Some("IT-112-R-I (2025) p. 1".into()),
                );
            }
            if c.get_bool("ny.it112r.dual_residency") {
                c.emit_unsupported(
                    "Dual residency sourcing apportionment under Tax Law § 620(c) is outside NY-5 scope",
                    vec!["ny.it112r.dual_residency".into()],
                    Some("Tax Law § 620(c); IT-112-R-I (2025) p. 2".into()),
                );
            }

            let it112r_claimed = c.get_bool("ny.it112r.required")
                || c.get_money("ny.it112r.tax_paid_taxpayer") > Money::ZERO
                || c.get_money("ny.it112r.l34") > Money::ZERO
                || c.get_money("ny.it112r.col_b.l22") > Money::ZERO;
            if it112r_claimed {
                let state_str = c.get_str("ny.it112r.other_state").unwrap_or("").trim();
                if state_str.is_empty() {
                    c.emit_error(
                        "Form IT-112-R Line 23 must contain a valid 2-letter state postal code",
                        vec!["ny.it112r.other_state".into()],
                        Some("IT-112-R-I (2025) p. 2".into()),
                    );
                }
            }

            let col_b = c.get_money("ny.it112r.col_b.l22");
            let col_a = c.get_money("ny.it112r.col_a.l22");
            if col_b > col_a && col_a > Money::ZERO {
                c.emit_warning(
                    "Form IT-112-R Column B income exceeds Column A total base income",
                    vec!["ny.it112r.col_b.l22".into(), "ny.it112r.col_a.l22".into()],
                    Some("IT-112-R-I (2025) p. 3".into()),
                );
            }

            // Other nonrefundable credits and taxes
            if c.get_money("ny.other_nonrefundable_credits_it201att") > Money::ZERO {
                c.emit_unsupported(
                    "Form IT-201-ATT other nonrefundable credits are outside NY-1 scope",
                    vec!["ny.other_nonrefundable_credits_it201att".into()],
                    Some("IT-201-I (2025) p.13".into()),
                );
            }
            if c.get_money("ny.net_other_nys_taxes_it201att") > Money::ZERO {
                c.emit_unsupported(
                    "Form IT-201-ATT other NYS taxes are outside NY-1 scope",
                    vec!["ny.net_other_nys_taxes_it201att".into()],
                    Some("IT-201-I (2025) p.13".into()),
                );
            }

            // Voluntary contributions
            if c.get_money("ny.voluntary_contributions_it227") > Money::ZERO {
                c.emit_unsupported(
                    "Form IT-227 voluntary contributions (Line 60) are outside NY-1 scope",
                    vec!["ny.voluntary_contributions_it227".into()],
                    Some("IT-201-I (2025) p.19".into()),
                );
            }

            // Out-of-scope refundable credits not in NY-3
            let refundable_credits = [
                (
                    "ny.noncustodial_eic_it209",
                    "Noncustodial parent EIC (Form IT-209)",
                ),
                (
                    "ny.other_refundable_credits_it201att",
                    "Other refundable credits (Form IT-201-ATT)",
                ),
            ];
            for (id, desc) in refundable_credits {
                if c.get_money(id) > Money::ZERO {
                    c.emit_unsupported(
                        format!("{desc} is outside NY-1 scope"),
                        vec![id.into()],
                        Some("IT-201-I (2025) pp.19–21".into()),
                    );
                }
            }

            // Penalties
            if c.get_money("ny.estimated_tax_penalty_it2105_9") > Money::ZERO {
                c.emit_unsupported(
                    "Form IT-2105.9 estimated tax penalty is outside NY-1 scope",
                    vec!["ny.estimated_tax_penalty_it2105_9".into()],
                    Some("IT-201-I (2025) pp.23–24".into()),
                );
            }
            if c.get_money("ny.other_penalties_and_interest") > Money::ZERO {
                c.emit_unsupported(
                    "Late filing or payment penalties and interest are outside NY-1 scope",
                    vec!["ny.other_penalties_and_interest".into()],
                    Some("IT-201-I (2025) p.24".into()),
                );
            }

            // 529 deposit
            if c.get_money("ny.refund.apply_to_529") > Money::ZERO {
                c.emit_unsupported(
                    "Form IT-195 direct deposit into 529 account is outside NY-1 scope",
                    vec!["ny.refund.apply_to_529".into()],
                    Some("IT-201-I (2025) p.23".into()),
                );
            }

            // Validation Errors
            let is_dep = c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            let dep_count = c.get_integer("ny.it201.item_h.count");
            if is_dep && dep_count > 0 {
                c.emit_error(
                    "Taxpayer claimed as dependent cannot claim dependents on Form IT-201 Item H",
                    vec![
                        "us.taxpayer.can_be_claimed_as_dependent".into(),
                        "ny.it201.item_h.count".into(),
                    ],
                    Some("IT-201-I (2025) p.6".into()),
                );
            }

            let l77 = c.get_money("ny.it201.l77");
            let l79 = c.get_money("ny.refund.apply_to_2026_estimated_tax");
            if l79 > l77 {
                c.emit_error(
                    "Amount applied to 2026 estimated tax cannot exceed overpayment",
                    vec![
                        "ny.refund.apply_to_2026_estimated_tax".into(),
                        "ny.it201.l77".into(),
                    ],
                    Some("IT-201-I (2025) p.23".into()),
                );
            }

            let is_efw = c.get_bool("ny.pay_by_electronic_funds_withdrawal");
            if is_efw {
                if let Some(efw_amt) = c.get("ny.efw.amount").as_money() {
                    let l80 = c.get_money("ny.it201.l80");
                    if efw_amt != l80 {
                        c.emit_error(
                            "Electronic funds withdrawal amount must equal amount you owe on line 80",
                            vec!["ny.efw.amount".into(), "ny.it201.l80".into()],
                            Some("IT-201-I (2025) p.25".into()),
                        );
                    }
                }
            }

            Value::Bool(true)
        },
    )?;

    crate::modifications::register(g)?;
    crate::itemized::register(g)?;
    crate::nyc::register(g)?;
    crate::credits::register(g)?;
    crate::yonkers_mctmt::register(g)?;
    crate::it112r::register(g)?;
    crate::it360_1::register(g)?;
    crate::it203::register(g)?;
    crate::ny7::register(g)?;

    node(
        g,
        "ny.summary.total_tax",
        "Total New York State and local taxes",
        "Selects Form IT-203 Line 56 for nonresident/part-year returns, otherwise Form IT-201 Line 61",
        IT201,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it203.l56",
            "ny.it201.l61",
        ],
        |c| {
            let is_it203 = c
                .get_str("ny.residency")
                .is_some_and(|s| matches!(s, "part_year_resident" | "nonresident"))
                || c.get_bool("ny.it203.required");
            if is_it203 {
                c.get("ny.it203.l56").clone()
            } else {
                c.get("ny.it201.l61").clone()
            }
        },
    )?;
    node(
        g,
        "ny.summary.refund_or_owed",
        "New York refund or amount owed",
        "Selects Form IT-203 refund/owed for nonresident/part-year returns, otherwise Form IT-201 refund/owed",
        IT201,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it203.refund_or_owed",
            "ny.it201.refund_or_owed",
        ],
        |c| {
            let is_it203 = c
                .get_str("ny.residency")
                .is_some_and(|s| matches!(s, "part_year_resident" | "nonresident"))
                || c.get_bool("ny.it203.required");
            if is_it203 {
                c.get("ny.it203.refund_or_owed").clone()
            } else {
                c.get("ny.it201.refund_or_owed").clone()
            }
        },
    )?;
    node(
        g,
        "ny.summary.agi",
        "New York adjusted gross income",
        "Selects Form IT-203 Line 31 NYS amount for nonresident/part-year returns, otherwise Form IT-201 Line 33",
        IT201,
        &[
            "ny.residency",
            "ny.it203.required",
            "ny.it203.l31.nys",
            "ny.it201.l33",
        ],
        |c| {
            let is_it203 = c
                .get_str("ny.residency")
                .is_some_and(|s| matches!(s, "part_year_resident" | "nonresident"))
                || c.get_bool("ny.it203.required");
            if is_it203 {
                c.get("ny.it203.l31.nys").clone()
            } else {
                c.get("ny.it201.l33").clone()
            }
        },
    )?;

    Ok(())
}
