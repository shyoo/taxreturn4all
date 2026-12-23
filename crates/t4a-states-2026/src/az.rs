//! Arizona tax year 2026 personal income tax module (`az` — Form 140, Form 140PY, Form 140NR, Form 309).
//!
//! Implements Tier 1 & Tier 2 Arizona personal income tax (`StateTaxRegime::Flat`,
//! `2.5%` statutory rate, `azdor.f140es.2026`, `A.R.S. § 43-1011`, H.B. 4168 Laws 2026 Ch. 140)
//! per `research/specs/2026/az/resident.md`, `research/specs/2026/az/phase2.md`, and
//! `crates/t4a-states-2026/params/az.toml`:
//! - Indexed TY2026 standard deduction (`$16,100` Single/MFS, `$24,150` HOH/QSS, `$32,200` MFJ)
//!   — unprorated on Form 140PY, prorated by `Line 27` on Form 140NR
//! - H.B. 4168 § 16 charitable standard deduction increase (`100%` up to `$1,000` Single/MFS
//!   or `$2,000` MFJ; unprorated on Form 140PY, prorated by `Line 27` on Form 140NR; `hoh`/`qss`
//!   guarded `Unsupported` as `az.hoh_charitable_std_ded_2026`)
//! - H.B. 4168 § 18 Dependent Tax Credit (`$125` under age 17, `$25` age `17+`, prorated by
//!   `Line 27` for PY/NR before `$200k/$400k` 5%-per-`$1,000` phaseout)
//! - Age 65+ exemption (`$2,100` for `dob <= 1962-01-01`), blind (`$1,500`), prorated by
//!   `Line 27` for PY/NR; Family Income Tax Credit (`$40`/person, `$0` for NR), and refundable
//!   Increased Excise Tax Credit (`$25`/person, `$100` max, `$0` for NR)
//! - Form 309 Credit for Taxes Paid to Another State or Country (4-decimal Lines 10 & 15 capped
//!   at `1.0000`, applied after all other credits, with reverse-credit rules for `CA/IN/OR/VA`)
//! - Explicit `Unsupported` boundaries for `az.itemized_salt_cap_2026` (`us.scha.l5d > $10,000`),
//!   `az.sch1a_subtractions_2026` (`A.R.S. § 43-1022(31)-(35)` tips/overtime/senior deduction),
//!   `az.hoh_charitable_std_ded_2026`, `az.sbi_elected`, and `az.unsupported.*`.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_flat_tax, is_az_reverse_credit_state, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// Verbatim Arizona TY2026 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/az.toml");

const C_FORM140: &str =
    "AZ H.B. 4168 (Laws 2026, Ch. 140, azleg.hb4168.2026); AZ Form 140 (2025) pp.1-3 baseline";
const C_FORM140NR: &str = "AZ H.B. 4168 (Laws 2026, Ch. 140, azleg.hb4168.2026); AZ Form 140PY / 140NR / i140py / i140nr (2025) baseline";
const C_FORM309: &str = "A.R.S. §§ 43-1071, 43-1096; AZ Form 309 / i309 (2025) baseline";
const C_TAX_RATE: &str =
    "AZ Form 140ES (2026) (azdor.f140es.2026); A.R.S. § 43-1011 (azleg.ars43_1011.2026)";
const C_SUBTRACTIONS: &str = "A.R.S. § 43-1022 (azleg.ars43_1022.2026); H.B. 4168 § 15; AZ Form 140 Instructions (2025) pp.13-16 baseline";
const C_EXEMPTIONS: &str =
    "A.R.S. § 43-1023 (azleg.ars43_1023.2026); AZ Form 140 Instructions (2025) pp.6, 20-21 (+1 yr)";
const C_DEDUCTION: &str =
    "A.R.S. §§ 43-1041, 43-1042 (azleg.ars43_1041.2026, azleg.ars43_1042.2026); H.B. 4168 §§ 16-17";
const C_CREDITS: &str =
    "A.R.S. §§ 43-1073, 43-1073.01, 43-1072.01; H.B. 4168 § 18 (azleg.hb4168.2026)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatus<T> {
    pub single: T,
    pub mfj: T,
    pub mfs: T,
    pub hoh: T,
    pub qss: T,
}

impl<T> ByStatus<T> {
    fn get(&self, status: FilingStatus) -> &T {
        match status {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Qss => &self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxRateParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub flat_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub over: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub note: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub charitable_increase_rate: Rate,
    pub charitable_cap_single_mfs: Money,
    pub charitable_cap_mfj: Money,
}

impl StandardDeductionParams {
    fn for_status(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedDeductionsParams {
    pub source: String,
    pub note: String,
    pub salt_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub note: String,
    pub age_65_born_before: String,
    pub age_65: Money,
    pub blind: Money,
    pub other: Money,
    pub parent_grandparent: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtractionsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub post_2011_ltcg_rate: Rate,
    pub public_pension_max_per_taxpayer: Money,
    pub college_529_limit_single: Money,
    pub college_529_limit_mfj: Money,
    pub able_limit_single: Money,
    pub able_limit_mfj: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentTaxCreditParams {
    pub source: String,
    pub note: String,
    pub under_17: Money,
    pub age_17_and_over: Money,
    pub phaseout_threshold: ByStatus<Money>,
    pub phaseout_step: Money,
    pub phaseout_max_excess: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub phaseout_reduction_rate_per_step: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncomeByDependents {
    pub max_dependents: i64,
    pub income: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FamilyIncomeTaxCreditParams {
    pub source: String,
    pub note: String,
    pub per_person: Money,
    pub max_credit: ByStatus<Money>,
    pub single_mfs_max_income: Money,
    pub mfj_max_income_by_dependents: Vec<IncomeByDependents>,
    pub hoh_max_income_by_dependents: Vec<IncomeByDependents>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncreasedExciseTaxCreditParams {
    pub source: String,
    pub note: String,
    pub per_person: Money,
    pub max_credit: Money,
    pub agi_limit: ByStatus<Money>,
}

/// Verified TY2026 Arizona tax parameters from `params/az.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_rate: TaxRateParams,
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub itemized_deductions: ItemizedDeductionsParams,
    pub exemptions: ExemptionsParams,
    pub subtractions: SubtractionsParams,
    pub dependent_tax_credit: DependentTaxCreditParams,
    pub family_income_tax_credit: FamilyIncomeTaxCreditParams,
    pub increased_excise_tax_credit: IncreasedExciseTaxCreditParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/az.toml"))
    }
}

/// Arizona TY2026 [`StateModule`] (Form 140 full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Arizona2026;

impl StateModule for Arizona2026 {
    fn state_code(&self) -> &str {
        "az"
    }

    fn display_name(&self) -> &str {
        "Arizona"
    }

    fn tax_year(&self) -> u32 {
        2026
    }

    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        &[
            ResidencyKind::FullYearResident,
            ResidencyKind::PartYearResident,
            ResidencyKind::Nonresident,
        ]
    }

    fn tax_regime(&self) -> StateTaxRegime {
        StateTaxRegime::Flat
    }

    fn primary_form(&self) -> Option<&str> {
        Some("az.f140")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "az.f140",
                "Form 140 — Arizona Resident Personal Income Tax Return",
            ),
            StateFormMeta::new(
                "az.f140py",
                "Form 140PY — Arizona Part-Year Resident Personal Income Tax Return",
            ),
            StateFormMeta::new(
                "az.f140nr",
                "Form 140NR — Arizona Nonresident Personal Income Tax Return",
            ),
            StateFormMeta::new(
                "az.f309",
                "Form 309 — Credit for Taxes Paid to Another State or Country",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("az.summary.total_tax".into()),
            refund_or_owed_line: Some("az.summary.refund_or_owed".into()),
            agi_line: Some("az.summary.agi".into()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form 140 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("az.f140.l80")
            .as_money()
            .unwrap_or(Money::ZERO);
        let mailing_address = if due > Money::ZERO {
            vec![
                "Arizona Department of Revenue".into(),
                "PO Box 52016".into(),
                "Phoenix, AZ 85072-2016".into(),
            ]
        } else {
            vec![
                "Arizona Department of Revenue".into(),
                "PO Box 52138".into(),
                "Phoenix, AZ 85072-2138".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form 140 PDF export is disabled pending 2026 AZDOR Form 140 release."
                .into(),
            "Attach Forms W-2, W-2G, and 1099 showing Arizona income tax withheld.".into(),
            "Mailing addresses carried from azdor.i140.2025 pp.30, 33 pending 2026 Form 140."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Include check or money order payable to \"Arizona Department of Revenue\" with your SSN and tax year written on the front of your payment.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register_az_rules)
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "az", "Arizona", C_FORM140, false);
        register_tier2_ostc_interview(registry, "az", "Arizona", C_FORM309);

        fn is_nonresident(g: &Graph) -> bool {
            g.get_value("az.residency").as_str() == Some("nonresident")
        }
        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("az.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("az.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "az.nr.domicile_state",
                QuestionKind::Text,
                "az",
                "Nonresident domicile state USPS code",
            )
            .with_help("Two-letter USPS postal code of domicile state for Form 140NR (CA, IN, OR, or VA enable Form 309 reverse credit).")
            .with_condition(is_nonresident)
            .with_citation(C_FORM309),
        );
        registry.register_question(
            QuestionDef::new(
                "az.nr.az_wages",
                QuestionKind::Money,
                "az",
                "Arizona-allocated wages (Form 140PY / 140NR Line 15)",
            )
            .with_help("Override for AZ-sourced or resident-period W-2 wages; defaults to AZ W-2 wages (or federal wages on 140PY when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(C_FORM140NR),
        );
        registry.register_question(
            QuestionDef::new(
                "az.nr.az_other_income",
                QuestionKind::Money,
                "az",
                "Net non-wage income allocated to Arizona (Form 140PY / 140NR)",
            )
            .with_help("Net Arizona-sourced or resident-period non-wage income included in Line 26 (may be negative for AZ losses; defaults to $0).")
            .with_condition(is_pynr)
            .with_citation(C_FORM140NR),
        );
        registry.register_question(
            QuestionDef::new(
                "az.nr.az_subtractions",
                QuestionKind::Money,
                "az",
                "Arizona subtractions attributable to AZ-sourced / resident-period income",
            )
            .with_help("Subtractions (such as U.S. government interest included in Line 26) attributable to Arizona-period or Arizona-source income (defaults to $0).")
            .with_condition(is_pynr)
            .with_citation(C_FORM140NR),
        );

        registry.register_question(
            QuestionDef::new(
                "az.ostc.other_state_total_income",
                QuestionKind::Money,
                "az",
                "Entire income upon which the other state's income tax is imposed (Form 309 Line 14)",
            )
            .with_help("Total income taxed by the other jurisdiction; defaults to FAGI for Form 140NR reverse credit or qualifying income for residents.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_FORM309),
        );
        registry.register_question(
            QuestionDef::new(
                "az.ostc.non_wage_income",
                QuestionKind::Bool,
                "az",
                "District of Columbia tax is individual D-30 Unincorporated Business Franchise Tax",
            )
            .with_help("Check only if claiming Form 309 for DC D-30 UBFT (DC Form D-40 individual income tax is not eligible on Form 309).")
            .with_condition(is_ostc_claimed)
            .with_citation(C_FORM309),
        );
        registry.register_question(
            QuestionDef::new(
                "az.ostc.is_local_tax",
                QuestionKind::Bool,
                "az",
                "Other-state tax was paid to a city, county, or local jurisdiction",
            )
            .with_help(
                "City, county, and municipal income taxes are disallowed on Arizona Form 309.",
            )
            .with_condition(is_ostc_claimed)
            .with_citation(C_FORM309),
        );
        registry.register_question(
            QuestionDef::new(
                "az.ostc.is_foreign",
                QuestionKind::Bool,
                "az",
                "Tax was paid to a foreign country (Form 309)",
            )
            .with_help("Check if the Form 309 credit is claimed for national-level income tax paid to a foreign country.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_FORM309),
        );

        for (fact, kind, label, help, cite) in [
            (
                "az.extension_payment",
                QuestionKind::Money,
                "Arizona extension payment (Form 204)",
                "Amount paid with Arizona Form 204 extension request (Line 55).",
                C_FORM140,
            ),
            (
                "az.f140.l13.sbi_elected",
                QuestionKind::Bool,
                "Electing Arizona Small Business Income tax (Form 140-SBI)",
                "Check if electing to report qualifying small business income on Form 140-SBI.",
                C_FORM140,
            ),
            (
                "az.f140.mfs_community_property",
                QuestionKind::Bool,
                "Married Filing Separately community property allocation",
                "Check if MFS return requires Arizona community property income/withholding split.",
                C_FORM140,
            ),
            (
                "az.f140.itemize_election",
                QuestionKind::Bool,
                "Elect Arizona itemized deductions (Line 43I)",
                "Optional election to itemize on Arizona Form 140 even if standard deduction is larger.",
                C_DEDUCTION,
            ),
            (
                "az.f140.l15.non_az_muni_interest",
                QuestionKind::Money,
                "Non-Arizona municipal bond interest",
                "Tax-exempt interest from bonds issued by states or municipalities outside Arizona (Line 15).",
                C_FORM140,
            ),
            (
                "az.f140.l23.post2011_net_ltcg",
                QuestionKind::Money,
                "Net long-term capital gain from assets acquired after 2011-12-31",
                "Eligible net long-term capital gain from post-2011 assets for the 25% Arizona subtraction (Line 23).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l29a.taxpayer_public_pension",
                QuestionKind::Money,
                "Taxpayer federal/Arizona public pension included in federal AGI",
                "Qualifying U.S. government or Arizona state/local pension benefits (up to $2,500 exclusion, Line 29a).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l29a.spouse_public_pension",
                QuestionKind::Money,
                "Spouse federal/Arizona public pension included in federal AGI",
                "Spouse qualifying U.S. government or Arizona state/local pension benefits on MFJ return (up to $2,500, Line 29a).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l29b.military_retirement",
                QuestionKind::Money,
                "Uniformed services retired or retainer pay",
                "100% Arizona subtraction for uniformed services retired/retainer pay in federal AGI (Line 29b).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l34a.529_contributions",
                QuestionKind::Money,
                "Contributions to 529 college savings plans",
                "Eligible 529 contributions for a single beneficiary ($2,000 cap Single/HOH; $4,000 MFJ, Line 34a).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.l34b.able_contributions",
                QuestionKind::Money,
                "Contributions to 529A (ABLE) accounts",
                "Eligible ABLE contributions for a single beneficiary ($2,000 cap Single/HOH; $4,000 MFJ, Line 34b).",
                C_SUBTRACTIONS,
            ),
            (
                "az.f140.charitable_cash",
                QuestionKind::Money,
                "Charitable contributions by cash or check",
                "Cash/check charitable gifts eligible for the 100% standard deduction increase (up to $1,000 Single/MFS; $2,000 MFJ).",
                C_DEDUCTION,
            ),
            (
                "az.f140.charitable_noncash",
                QuestionKind::Money,
                "Charitable contributions other than cash or check",
                "Non-cash charitable gifts (Form 140 p.3 Line 2C).",
                C_DEDUCTION,
            ),
            (
                "az.f140.charitable_carryover",
                QuestionKind::Money,
                "Prior-year charitable contribution carryover",
                "Unused charitable contribution carryover from prior years (Form 140 p.3 Line 3C).",
                C_DEDUCTION,
            ),
            (
                "az.f140.charitable_credit_claimed",
                QuestionKind::Money,
                "Charitable contributions claimed for Arizona tax credits",
                "Portion of charitable gifts claimed as an Arizona credit (excluded from Line 44 bump, Line 5C).",
                C_DEDUCTION,
            ),
            (
                "az.f140.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2027 Arizona estimated tax",
                "Amount of overpayment to carry forward to 2027 estimated tax (Line 62).",
                C_FORM140,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "az", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Arizona TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Arizona2026)
}

fn parse_status(ctx: &EvalContext) -> FilingStatus {
    match ctx.get_str("us.filing_status") {
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        _ => FilingStatus::Single,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

fn parse_residency(ctx: &EvalContext) -> Residency {
    match ctx.get_str("az.residency") {
        Some("part_year_resident") => Residency::PartYear,
        Some("nonresident") => Residency::Nonresident,
        _ => Residency::FullYear,
    }
}

fn has_any_w2_state_code(ctx: &EvalContext) -> bool {
    ctx.query("us.w2.*.box15")
        .into_iter()
        .any(|(_, val)| val.as_str().is_some_and(|s| !s.trim().is_empty()))
}

fn effective_az_wages(ctx: &EvalContext) -> Money {
    if !ctx.get("az.nr.az_wages").is_absent() {
        return ctx
            .get_money("az.nr.az_wages")
            .non_negative()
            .round_dollars();
    }
    if parse_residency(ctx) == Residency::PartYear && !has_any_w2_state_code(ctx) {
        let wages = if !ctx.get("us.f1040.l1z").is_absent() {
            ctx.get_money("us.f1040.l1z")
        } else {
            ctx.sum_money("us.w2.*.box1")
        };
        return wages.non_negative().round_dollars();
    }
    sum_state_w2_wages(ctx, "AZ").non_negative().round_dollars()
}

fn effective_exemptions(ctx: &EvalContext) -> Money {
    let raw = ctx.get_money("az.f140.l38")
        + ctx.get_money("az.f140.l39")
        + ctx.get_money("az.f140.l40")
        + ctx.get_money("az.f140.l41");
    match parse_residency(ctx) {
        Residency::FullYear => raw,
        Residency::PartYear | Residency::Nonresident => {
            let ratio = ctx.get_rate("az.nr.l27").unwrap_or(Rate::ZERO);
            prorate_by_ratio(raw, ratio, true)
        }
    }
}

fn compute_az_nr_l27(l26: Money, l25: Money) -> Rate {
    if (l26.is_zero() && l25.is_zero()) || (l26 > Money::ZERO && l25 <= Money::ZERO) {
        Rate::ONE
    } else if (l26 <= Money::ZERO && l25 > Money::ZERO) || (l26.is_zero() && l25 < Money::ZERO) {
        Rate::ZERO
    } else if l26 < Money::ZERO && l25 < Money::ZERO {
        l26.abs()
            .ratio(l25.abs())
            .expect("non-zero denominator")
            .round_places(3)
            .clamp_unit()
    } else {
        compute_apportionment_ratio(
            l26,
            l25,
            ApportionmentRatioConfig {
                decimal_places: 3,
                cap_at_one: true,
            },
        )
    }
}

fn compute_ostc_other_state_total_income(ctx: &EvalContext, qual: Money) -> Money {
    let explicit = ctx
        .get_money("az.ostc.other_state_total_income")
        .non_negative()
        .round_dollars();
    if explicit > Money::ZERO {
        explicit
    } else if parse_residency(ctx) == Residency::Nonresident {
        ctx.get_money("az.nr.l25").non_negative().round_dollars()
    } else {
        qual
    }
}

fn is_no_income_tax_state(code: &str) -> bool {
    matches!(
        code,
        "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY"
    )
}

fn check_form_309_eligibility(ctx: &EvalContext) -> bool {
    if ctx.get_bool("az.ostc.is_local_tax") {
        ctx.emit_error(
            "Arizona Form 309 does not allow a credit for income taxes paid to a city, county, or local jurisdiction",
            vec!["az.ostc.is_local_tax".into(), "az.other_state_credit_claimed".into()],
            Some(C_FORM309.into()),
        );
        return false;
    }

    let other_state = ctx
        .get_str("az.ostc.other_state")
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let is_foreign = ctx.get_bool("az.ostc.is_foreign");

    match parse_residency(ctx) {
        Residency::Nonresident => {
            if is_foreign {
                ctx.emit_error(
                    "Arizona Form 140NR nonresidents cannot claim a Form 309 credit for foreign taxes; only reverse credits for CA, IN, OR, or VA domiciliaries are eligible",
                    vec![
                        "az.ostc.is_foreign".into(),
                        "az.nr.domicile_state".into(),
                        "az.other_state_credit_claimed".into(),
                    ],
                    Some(C_FORM309.into()),
                );
                return false;
            }
            let domicile = ctx
                .get_str("az.nr.domicile_state")
                .unwrap_or("")
                .trim()
                .to_ascii_uppercase();
            if !is_az_reverse_credit_state(&domicile) {
                ctx.emit_error(
                    "Arizona Form 140NR nonresidents are eligible for Form 309 reverse credit only if domiciled in CA, IN, OR, or VA",
                    vec!["az.nr.domicile_state".into(), "az.other_state_credit_claimed".into()],
                    Some(C_FORM309.into()),
                );
                return false;
            }
            if !other_state.is_empty() && other_state != domicile {
                ctx.emit_error(
                    "Arizona Form 140NR Form 309 reverse credit must match the nonresident's domicile state (CA, IN, OR, or VA)",
                    vec![
                        "az.ostc.other_state".into(),
                        "az.nr.domicile_state".into(),
                        "az.other_state_credit_claimed".into(),
                    ],
                    Some(C_FORM309.into()),
                );
                return false;
            }
            true
        }
        Residency::FullYear | Residency::PartYear => {
            if is_foreign {
                return true;
            }
            if other_state.is_empty() || other_state == "AZ" {
                ctx.emit_error(
                    "Arizona Form 309 requires a valid non-Arizona other_state postal code (or is_foreign = true)",
                    vec!["az.ostc.other_state".into(), "az.other_state_credit_claimed".into()],
                    Some(C_FORM309.into()),
                );
                return false;
            }
            if is_az_reverse_credit_state(&other_state) {
                ctx.emit_error(
                    "Arizona residents and part-year residents cannot claim Form 309 credit for reverse-credit states CA, IN, OR, or VA (claim the credit on the other state's nonresident return instead)",
                    vec!["az.ostc.other_state".into(), "az.other_state_credit_claimed".into()],
                    Some(C_FORM309.into()),
                );
                return false;
            }
            if is_no_income_tax_state(&other_state) {
                ctx.emit_error(
                    "Arizona Form 309 credit cannot be claimed for a state with no individual income tax (AK, FL, NV, NH, SD, TN, TX, WA, WY)",
                    vec!["az.ostc.other_state".into(), "az.other_state_credit_claimed".into()],
                    Some(C_FORM309.into()),
                );
                return false;
            }
            if other_state == "DC" && !ctx.get_bool("az.ostc.non_wage_income") {
                ctx.emit_error(
                    "Arizona residents cannot claim Form 309 credit for District of Columbia Form D-40 individual income tax (only D-30 Unincorporated Business Franchise Tax when non_wage_income is true)",
                    vec![
                        "az.ostc.other_state".into(),
                        "az.ostc.non_wage_income".into(),
                        "az.other_state_credit_claimed".into(),
                    ],
                    Some(C_FORM309.into()),
                );
                return false;
            }
            true
        }
    }
}

fn born_before_cutoff(ctx: &EvalContext, person_dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid parameter cutoff date");
    ctx.get_date(person_dob_id).is_some_and(|dob| dob < cutoff)
}

fn total_dependents(ctx: &EvalContext) -> i64 {
    if !ctx.get("us.dependents.total").is_absent() {
        ctx.get_integer("us.dependents.total").max(0)
    } else {
        ctx.get_integer("us.dependents.count").max(0)
    }
}

fn az_dependent_age_counts(ctx: &EvalContext) -> (i64, i64) {
    let total = total_dependents(ctx);
    if total == 0 {
        return (0, 0);
    }
    let mut under_17 = 0i64;
    let mut age_17_plus = 0i64;
    let mut matched = 0i64;
    for i in 0..4usize {
        let is_dep = ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.ctc"))
            || ctx.get_bool(&format!("us.f1040.l0.dependent.{i}.odc"));
        if is_dep && let Some(dob) = ctx.get_date(&format!("us.person.{i}.dob")) {
            if dob.age_on(2026, 12, 31) < 17 {
                under_17 += 1;
            } else {
                age_17_plus += 1;
            }
            matched += 1;
        }
    }
    if matched < total {
        for (id, val) in ctx.query("us.person.*.dob") {
            if matched >= total {
                break;
            }
            let idx_opt = id
                .strip_prefix("us.person.")
                .and_then(|rest| rest.strip_suffix(".dob"))
                .and_then(|s| s.parse::<usize>().ok());
            if let Some(idx) = idx_opt {
                if ctx.get_bool(&format!("us.person.{idx}.child_for_care_or_hoh_only")) {
                    continue;
                }
                if idx < 4
                    && (ctx.get_bool(&format!("us.f1040.l0.dependent.{idx}.ctc"))
                        || ctx.get_bool(&format!("us.f1040.l0.dependent.{idx}.odc")))
                {
                    continue;
                }
                if let Some(dob) = val.as_date() {
                    if dob.age_on(2026, 12, 31) < 17 {
                        under_17 += 1;
                    } else {
                        age_17_plus += 1;
                    }
                    matched += 1;
                }
            }
        }
    }
    (under_17, age_17_plus)
}

fn is_active_unsupported_value(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
    }
}

fn node(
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

fn money_line(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |ctx| {
        Value::Money(f(ctx).round_dollars())
    })
}

fn boundary_money(
    g: &mut Graph,
    id: &str,
    label: &str,
    input: &str,
    cite: &str,
    msg: &str,
) -> Result<(), GraphError> {
    let key = input.to_owned();
    let cite_owned = cite.to_owned();
    let msg_owned = msg.to_owned();
    money_line(
        g,
        id,
        label,
        "Unsupported boundary ($0 in Tier 1)",
        cite,
        &[input],
        move |ctx| {
            let amount = ctx.get_money(&key);
            if !amount.is_zero() {
                ctx.emit_unsupported(
                    msg_owned.clone(),
                    vec![key.clone()],
                    Some(cite_owned.clone()),
                );
            }
            Money::ZERO
        },
    )
}

fn register_az_rules(g: &mut Graph) -> Result<(), GraphError> {
    let p = Params::load();

    // Scope & Tier 1/2 boundaries
    node(
        g,
        "az.scope",
        "Arizona scope check",
        "Verifies residency status and checks explicit unsupported boundaries (incl. A.R.S. § 43-1022(31)-(35) Schedule 1-A subtractions)",
        C_FORM140,
        &[
            "az.residency",
            "az.unsupported.*",
            "az.f140.l13.sbi_elected",
            "az.f140.mfs_community_property",
            "us.sch1a.l13",
            "us.sch1a.l21",
            "us.sch1a.l37",
        ],
        |ctx| {
            let mut supported = true;
            if let Some(res) = ctx.get_str("az.residency")
                && !res.trim().is_empty()
                && !matches!(
                    res,
                    "full_year_resident" | "part_year_resident" | "nonresident"
                )
            {
                supported = false;
                ctx.emit_unsupported(
                    format!(
                        "Unrecognized Arizona residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"
                    ),
                    vec!["az.residency".into()],
                    Some(C_FORM140.into()),
                );
            }
            if ctx.get_bool("az.f140.l13.sbi_elected") {
                supported = false;
                ctx.emit_unsupported(
                    "Arizona Small Business Income election (Form 140-SBI) is outside Tier 1/2 scope",
                    vec!["az.sbi_elected".into()],
                    Some(C_FORM140.into()),
                );
            }
            if ctx.get_bool("az.f140.mfs_community_property") {
                supported = false;
                ctx.emit_unsupported(
                    "Arizona MFS community property allocation is outside Tier 1/2 scope",
                    vec!["az.f140.mfs_community_property".into()],
                    Some(C_FORM140.into()),
                );
            }
            if ctx.get_money("us.sch1a.l13") > Money::ZERO
                || ctx.get_money("us.sch1a.l21") > Money::ZERO
                || ctx.get_money("us.sch1a.l37") > Money::ZERO
            {
                supported = false;
                ctx.emit_unsupported(
                    "Arizona TY2026 A.R.S. § 43-1022(31)-(35) subtractions (tips, overtime, senior deduction) are outside Tier 1/2 scope pending 2026 Form 140 line numbers",
                    vec!["az.sch1a_subtractions_2026".into()],
                    Some(C_SUBTRACTIONS.into()),
                );
            }
            for (key, val) in ctx.query("az.unsupported.*") {
                if is_active_unsupported_value(val) {
                    supported = false;
                    ctx.emit_unsupported(
                        format!("{key} is outside supported Arizona Tier 1/2 scope"),
                        vec![key.to_string()],
                        Some(C_FORM140.into()),
                    );
                }
            }
            Value::Bool(supported)
        },
    )?;

    // Header checkboxes & counts
    for (id, label, target) in [
        (
            "az.f140.box4",
            "Married filing joint return",
            FilingStatus::Mfj,
        ),
        (
            "az.f140.box6",
            "Married filing separate return",
            FilingStatus::Mfs,
        ),
        ("az.f140.box7", "Single", FilingStatus::Single),
    ] {
        node(
            g,
            id,
            label,
            "Selected filing status on Form 140",
            C_FORM140,
            &["us.filing_status"],
            move |ctx| Value::Bool(parse_status(ctx) == target),
        )?;
    }
    node(
        g,
        "az.f140.box5",
        "Head of household",
        "us.filing_status in [hoh, qss]",
        C_FORM140,
        &["us.filing_status"],
        |ctx| {
            Value::Bool(matches!(
                parse_status(ctx),
                FilingStatus::Hoh | FilingStatus::Qss
            ))
        },
    )?;

    let age65_cutoff = p.exemptions.age_65_born_before.clone();
    node(
        g,
        "az.f140.box8",
        "Age 65 or over count",
        "Count of taxpayer (and spouse if MFJ) born <= 1962-01-01 (before 1962-01-02) and not claimed as dependent",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
        ],
        move |ctx| {
            let mut count = 0i64;
            if born_before_cutoff(ctx, "us.taxpayer.dob", &age65_cutoff)
                && !ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
            {
                count += 1;
            }
            if parse_status(ctx) == FilingStatus::Mfj
                && born_before_cutoff(ctx, "us.spouse.dob", &age65_cutoff)
                && !ctx.get_bool("us.spouse.can_be_claimed_as_dependent")
            {
                count += 1;
            }
            Value::Integer(count)
        },
    )?;

    node(
        g,
        "az.f140.box9",
        "Blind count",
        "Count of blind taxpayer (and eligible spouse)",
        C_EXEMPTIONS,
        &[
            "us.filing_status",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
            "us.spouse.mfs_no_income_not_dependent",
        ],
        |ctx| {
            let st = parse_status(ctx);
            let mut count = i64::from(ctx.get_bool("us.taxpayer.is_blind"));
            let spouse_eligible = st == FilingStatus::Mfj
                || (st == FilingStatus::Mfs
                    && ctx.get_bool("us.spouse.mfs_no_income_not_dependent"));
            if spouse_eligible && ctx.get_bool("us.spouse.is_blind") {
                count += 1;
            }
            Value::Integer(count)
        },
    )?;

    node(
        g,
        "az.f140.box10a",
        "Dependents under age 17",
        "Count of qualifying dependents under age 17 at year-end (2026-12-31)",
        C_EXEMPTIONS,
        &[
            "us.dependents.total",
            "us.dependents.count",
            "us.person.*.dob",
            "us.person.*.child_for_care_or_hoh_only",
            "us.f1040.l0.dependent.**",
        ],
        |ctx| Value::Integer(az_dependent_age_counts(ctx).0),
    )?;

    node(
        g,
        "az.f140.box10b",
        "Dependents age 17 and over",
        "Count of qualifying dependents age 17 and over at year-end (2026-12-31)",
        C_EXEMPTIONS,
        &[
            "us.dependents.total",
            "us.dependents.count",
            "us.person.*.dob",
            "us.person.*.child_for_care_or_hoh_only",
            "us.f1040.l0.dependent.**",
        ],
        |ctx| Value::Integer(az_dependent_age_counts(ctx).1),
    )?;

    node(
        g,
        "az.f140.box11a",
        "Qualifying parents and grandparents",
        "0 in Tier 1; non-zero emits Unsupported",
        C_EXEMPTIONS,
        &["az.f140.box11a.qualifying_parents_count"],
        |ctx| {
            let count = ctx.get_integer("az.f140.box11a.qualifying_parents_count");
            if count != 0 {
                ctx.emit_unsupported(
                    "Arizona Form 140 Box 11a / Line 41 qualifying parent/grandparent exemption is outside Tier 1 scope",
                    vec!["az.f140.box11a.qualifying_parents_count".into()],
                    Some(C_EXEMPTIONS.into()),
                );
            }
            Value::Integer(0)
        },
    )?;

    // Income, additions, subtractions
    money_line(
        g,
        "az.f140.l12",
        "Federal adjusted gross income",
        "us.f1040.l11b (fallback us.f1040.l11a)",
        C_FORM140,
        &["us.f1040.l11b", "us.f1040.l11a"],
        |ctx| {
            if !ctx.get("us.f1040.l11b").is_absent() {
                ctx.get_money("us.f1040.l11b")
            } else {
                ctx.get_money("us.f1040.l11a")
            }
        },
    )?;

    money_line(
        g,
        "az.f140.l13",
        "Small Business Income (Form 140-SBI)",
        "$0 in Tier 1",
        C_FORM140,
        &[],
        |_| Money::ZERO,
    )?;

    money_line(
        g,
        "az.f140.l14",
        "Modified federal adjusted gross income",
        "az.f140.l12 - az.f140.l13",
        C_FORM140,
        &["az.f140.l12", "az.f140.l13"],
        |ctx| ctx.get_money("az.f140.l12") - ctx.get_money("az.f140.l13"),
    )?;

    money_line(
        g,
        "az.f140.l15",
        "Non-Arizona municipal interest",
        "az.f140.l15.non_az_muni_interest",
        C_FORM140,
        &["az.f140.l15.non_az_muni_interest"],
        |ctx| {
            ctx.get_money("az.f140.l15.non_az_muni_interest")
                .non_negative()
        },
    )?;

    boundary_money(
        g,
        "az.f140.l16",
        "Partnership income adjustment (addition)",
        "az.f140.l16.partnership_addition",
        C_FORM140,
        "Arizona Form 140 Line 16 partnership income addition is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l17",
        "Total federal depreciation",
        "az.f140.l17.fed_depreciation",
        C_FORM140,
        "Arizona Form 140 Line 17 federal depreciation addition is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l18",
        "Other additions to income",
        "az.f140.l18.other_additions",
        C_FORM140,
        "Arizona Form 140 Line 18 other additions to income are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l19",
        "Subtotal after additions",
        "l14 + l15 + l16 + l17 + l18",
        C_FORM140,
        &[
            "az.f140.l14",
            "az.f140.l15",
            "az.f140.l16",
            "az.f140.l17",
            "az.f140.l18",
        ],
        |ctx| {
            ctx.get_money("az.f140.l14")
                + ctx.get_money("az.f140.l15")
                + ctx.get_money("az.f140.l16")
                + ctx.get_money("az.f140.l17")
                + ctx.get_money("az.f140.l18")
        },
    )?;

    money_line(
        g,
        "az.f140.l20",
        "Total net capital gain or (loss)",
        "us.f1040.l7a",
        C_SUBTRACTIONS,
        &["us.f1040.l7a"],
        |ctx| ctx.get_money("us.f1040.l7a"),
    )?;
    money_line(
        g,
        "az.f140.l21",
        "Total net short-term capital gain or (loss)",
        "us.schd.l7",
        C_SUBTRACTIONS,
        &["us.schd.l7"],
        |ctx| ctx.get_money("us.schd.l7"),
    )?;
    money_line(
        g,
        "az.f140.l22",
        "Total net long-term capital gain or (loss)",
        "us.schd.l15 (or 1099-DIV box 2a)",
        C_SUBTRACTIONS,
        &["us.schd.l15", "us.1099-div.*.box2a"],
        |ctx| {
            if !ctx.get("us.schd.l15").is_absent() {
                ctx.get_money("us.schd.l15")
            } else {
                ctx.sum_money("us.1099-div.*.box2a")
            }
        },
    )?;
    money_line(
        g,
        "az.f140.l23",
        "Net LTCG from assets acquired after 2011-12-31",
        "max(0, az.f140.l23.post2011_net_ltcg)",
        C_SUBTRACTIONS,
        &["az.f140.l23.post2011_net_ltcg"],
        |ctx| {
            ctx.get_money("az.f140.l23.post2011_net_ltcg")
                .non_negative()
        },
    )?;

    let ltcg_rate = p.subtractions.post_2011_ltcg_rate;
    money_line(
        g,
        "az.f140.l24",
        "25% post-2011 net long-term capital gain subtraction",
        "round_dollars(az.f140.l23 * 25%)",
        C_SUBTRACTIONS,
        &["az.f140.l23"],
        move |ctx| ctx.get_money("az.f140.l23").mul_rate_dollars(ltcg_rate),
    )?;

    boundary_money(
        g,
        "az.f140.l25",
        "Qualified small business net capital gain",
        "az.f140.l25.qsb_capital_gain",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 25 qualified small business capital gain subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l26",
        "Recalculated Arizona depreciation",
        "az.f140.l26.az_depreciation",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 26 Arizona depreciation subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l27",
        "Partnership income adjustment (subtraction)",
        "az.f140.l27.partnership_subtraction",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 27 partnership income subtraction is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l28",
        "Interest on U.S. obligations",
        "sum(us.1099-int.*.box3)",
        C_SUBTRACTIONS,
        &["us.1099-int.*.box3"],
        |ctx| ctx.sum_money("us.1099-int.*.box3").non_negative(),
    )?;

    let pension_cap = p.subtractions.public_pension_max_per_taxpayer;
    money_line(
        g,
        "az.f140.l29a",
        "Exclusion for federal/Arizona/local government pensions",
        "min(taxpayer_public_pension, $2,500) + min(spouse_public_pension, $2,500) if MFJ",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "az.f140.l29a.taxpayer_public_pension",
            "az.f140.l29a.spouse_public_pension",
        ],
        move |ctx| {
            let tp = ctx
                .get_money("az.f140.l29a.taxpayer_public_pension")
                .non_negative()
                .round_dollars()
                .min(pension_cap);
            let sp = if parse_status(ctx) == FilingStatus::Mfj {
                ctx.get_money("az.f140.l29a.spouse_public_pension")
                    .non_negative()
                    .round_dollars()
                    .min(pension_cap)
            } else {
                Money::ZERO
            };
            tp + sp
        },
    )?;

    money_line(
        g,
        "az.f140.l29b",
        "Uniformed services retired or retainer pay",
        "az.f140.l29b.military_retirement",
        C_SUBTRACTIONS,
        &["az.f140.l29b.military_retirement"],
        |ctx| {
            ctx.get_money("az.f140.l29b.military_retirement")
                .non_negative()
        },
    )?;

    money_line(
        g,
        "az.f140.l30",
        "Taxable Social Security and Railroad Retirement benefits",
        "us.f1040.l6b",
        C_SUBTRACTIONS,
        &["us.f1040.l6b"],
        |ctx| ctx.get_money("us.f1040.l6b").non_negative(),
    )?;

    boundary_money(
        g,
        "az.f140.l31",
        "Certain wages of American Indians",
        "az.f140.l31.indian_wages",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 31 American Indian wage subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l32",
        "Active service pay (Reserves/National Guard/Armed Forces)",
        "az.f140.l32.active_service_pay",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 32 active service military pay subtraction is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l33",
        "Net operating loss adjustment",
        "az.f140.l33.nol_adjustment",
        C_SUBTRACTIONS,
        "Arizona Form 140 Line 33 net operating loss subtraction is outside Tier 1 scope",
    )?;

    let c529_single = p.subtractions.college_529_limit_single;
    let c529_mfj = p.subtractions.college_529_limit_mfj;
    money_line(
        g,
        "az.f140.l34a",
        "Contributions to 529 College Savings Plans",
        "min(contribution, per_beneficiary_cap) summed across beneficiaries",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "az.f140.l34a.529_contributions",
            "az.f140.l34a.beneficiary.*.amount",
        ],
        move |ctx| {
            let cap = match parse_status(ctx) {
                FilingStatus::Mfj => c529_mfj,
                _ => c529_single,
            };
            let per_ben: Money = ctx
                .query("az.f140.l34a.beneficiary.*.amount")
                .into_iter()
                .map(|(_, v)| {
                    v.as_money()
                        .unwrap_or(Money::ZERO)
                        .non_negative()
                        .round_dollars()
                        .min(cap)
                })
                .sum();
            let scalar = ctx
                .get_money("az.f140.l34a.529_contributions")
                .non_negative()
                .round_dollars()
                .min(cap);
            per_ben + scalar
        },
    )?;

    let able_single = p.subtractions.able_limit_single;
    let able_mfj = p.subtractions.able_limit_mfj;
    money_line(
        g,
        "az.f140.l34b",
        "Contributions to 529A (ABLE accounts)",
        "min(contribution, per_beneficiary_cap) summed across beneficiaries",
        C_SUBTRACTIONS,
        &[
            "us.filing_status",
            "az.f140.l34b.able_contributions",
            "az.f140.l34b.beneficiary.*.amount",
        ],
        move |ctx| {
            let cap = match parse_status(ctx) {
                FilingStatus::Mfj => able_mfj,
                _ => able_single,
            };
            let per_ben: Money = ctx
                .query("az.f140.l34b.beneficiary.*.amount")
                .into_iter()
                .map(|(_, v)| {
                    v.as_money()
                        .unwrap_or(Money::ZERO)
                        .non_negative()
                        .round_dollars()
                        .min(cap)
                })
                .sum();
            let scalar = ctx
                .get_money("az.f140.l34b.able_contributions")
                .non_negative()
                .round_dollars()
                .min(cap);
            per_ben + scalar
        },
    )?;

    money_line(
        g,
        "az.f140.l34c",
        "Total 529 and 529A contributions subtraction",
        "az.f140.l34a + az.f140.l34b",
        C_SUBTRACTIONS,
        &["az.f140.l34a", "az.f140.l34b"],
        |ctx| ctx.get_money("az.f140.l34a") + ctx.get_money("az.f140.l34b"),
    )?;

    money_line(
        g,
        "az.f140.l35",
        "Subtotal after subtractions",
        "l19 - (l24 + l25 + l26 + l27 + l28 + l29a + l29b + l30 + l31 + l32 + l33 + l34c)",
        C_FORM140,
        &[
            "az.f140.l19",
            "az.f140.l24",
            "az.f140.l25",
            "az.f140.l26",
            "az.f140.l27",
            "az.f140.l28",
            "az.f140.l29a",
            "az.f140.l29b",
            "az.f140.l30",
            "az.f140.l31",
            "az.f140.l32",
            "az.f140.l33",
            "az.f140.l34c",
        ],
        |ctx| {
            let subs = ctx.get_money("az.f140.l24")
                + ctx.get_money("az.f140.l25")
                + ctx.get_money("az.f140.l26")
                + ctx.get_money("az.f140.l27")
                + ctx.get_money("az.f140.l28")
                + ctx.get_money("az.f140.l29a")
                + ctx.get_money("az.f140.l29b")
                + ctx.get_money("az.f140.l30")
                + ctx.get_money("az.f140.l31")
                + ctx.get_money("az.f140.l32")
                + ctx.get_money("az.f140.l33")
                + ctx.get_money("az.f140.l34c");
            ctx.get_money("az.f140.l19") - subs
        },
    )?;

    boundary_money(
        g,
        "az.f140.l36",
        "Other subtractions from income",
        "az.f140.l36.other_subtractions",
        C_FORM140,
        "Arizona Form 140 Line 36 other subtractions from income are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l37",
        "Subtotal before exemptions",
        "az.f140.l35 - az.f140.l36",
        C_FORM140,
        &["az.f140.l35", "az.f140.l36"],
        |ctx| ctx.get_money("az.f140.l35") - ctx.get_money("az.f140.l36"),
    )?;

    let age65_amt = p.exemptions.age_65;
    money_line(
        g,
        "az.f140.l38",
        "Age 65 or over exemption",
        "box8 * $2,100",
        C_EXEMPTIONS,
        &["az.f140.box8"],
        move |ctx| age65_amt.mul_rate(Rate::new(i128::from(ctx.get_integer("az.f140.box8")), 1)),
    )?;

    let blind_amt = p.exemptions.blind;
    money_line(
        g,
        "az.f140.l39",
        "Blind exemption",
        "box9 * $1,500",
        C_EXEMPTIONS,
        &["az.f140.box9"],
        move |ctx| blind_amt.mul_rate(Rate::new(i128::from(ctx.get_integer("az.f140.box9")), 1)),
    )?;

    money_line(
        g,
        "az.f140.l40",
        "Other exemptions",
        "$0 in Tier 1 (Unsupported if box 40E > 0)",
        C_EXEMPTIONS,
        &["az.f140.l40.other_exemptions_count"],
        |ctx| {
            if ctx.get_integer("az.f140.l40.other_exemptions_count") != 0 {
                ctx.emit_unsupported(
                    "Arizona Form 140 Line 40 Other Exemptions are outside Tier 1 scope",
                    vec!["az.f140.l40.other_exemptions_count".into()],
                    Some(C_EXEMPTIONS.into()),
                );
            }
            Money::ZERO
        },
    )?;

    money_line(
        g,
        "az.f140.l41",
        "Qualifying parents and grandparents exemption",
        "box11a * $10,000 ($0 in Tier 1)",
        C_EXEMPTIONS,
        &["az.f140.box11a"],
        |_| Money::ZERO,
    )?;

    // Part-Year & Nonresident apportionment (Form 140PY / 140NR Lines 25-27)
    money_line(
        g,
        "az.nr.l25",
        "Federal AGI (Form 140PY / 140NR Line 25)",
        "az.f140.l12",
        C_FORM140NR,
        &["az.f140.l12"],
        |ctx| ctx.get_money("az.f140.l12"),
    )?;

    let mut l26_deps: Vec<&str> = vec![
        "az.residency",
        "az.nr.az_wages",
        "az.nr.az_other_income",
        "us.f1040.l1z",
        "us.w2.*.box1",
    ];
    l26_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
    money_line(
        g,
        "az.nr.l26",
        "Arizona Gross Income (Form 140PY / 140NR Line 26)",
        "az.nr.az_wages + az.nr.az_other_income",
        C_FORM140NR,
        &l26_deps,
        |ctx| effective_az_wages(ctx) + ctx.get_money("az.nr.az_other_income").round_dollars(),
    )?;

    node(
        g,
        "az.nr.l27",
        "Arizona Income Ratio (Form 140PY / 140NR Line 27)",
        "3-decimal capped ratio per i140nr p.9 / i140py p.10 sign table",
        C_FORM140NR,
        &["az.residency", "az.nr.l25", "az.nr.l26"],
        |ctx| {
            if parse_residency(ctx) == Residency::FullYear {
                return Value::Rate(Rate::ONE);
            }
            let l26 = ctx.get_money("az.nr.l26");
            let l25 = ctx.get_money("az.nr.l25");
            Value::Rate(compute_az_nr_l27(l26, l25))
        },
    )?;

    money_line(
        g,
        "az.f140.l42",
        "Arizona adjusted gross income",
        "Full-year: max(0, l37 - (l38 + l39 + l40 + l41)); PY/NR: max(0, az.nr.l26 - az.nr.az_subtractions - prorated_exemptions)",
        C_FORM140,
        &[
            "az.residency",
            "az.f140.l37",
            "az.nr.l26",
            "az.nr.l27",
            "az.nr.az_subtractions",
            "az.f140.l38",
            "az.f140.l39",
            "az.f140.l40",
            "az.f140.l41",
        ],
        |ctx| {
            let ex = effective_exemptions(ctx);
            match parse_residency(ctx) {
                Residency::FullYear => (ctx.get_money("az.f140.l37") - ex).non_negative(),
                Residency::PartYear | Residency::Nonresident => {
                    let sub = ctx
                        .get_money("az.nr.az_subtractions")
                        .non_negative()
                        .round_dollars();
                    (ctx.get_money("az.nr.l26") - sub - ex).non_negative()
                }
            }
        },
    )?;

    // Deductions & tax
    node(
        g,
        "az.f140.itemizes",
        "Arizona itemized deduction elected",
        "True when AZ itemized deduction exceeds standard deduction (prorated on 140NR) or is explicitly elected",
        C_DEDUCTION,
        &[
            "az.residency",
            "az.nr.l27",
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "us.f1040.itemizes",
            "us.scha.l17",
            "az.f140.itemize_election",
        ],
        move |ctx| {
            let st = parse_status(ctx);
            let res = parse_residency(ctx);
            let ratio = ctx.get_rate("az.nr.l27").unwrap_or(Rate::ZERO);
            let std_ded = if st == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate")
            {
                Money::ZERO
            } else if res == Residency::Nonresident {
                prorate_by_ratio(p.standard_deduction.for_status(st), ratio, true)
            } else {
                p.standard_deduction.for_status(st)
            };
            let fed_itemized = if res == Residency::Nonresident {
                prorate_by_ratio(ctx.get_money("us.scha.l17"), ratio, true)
            } else {
                ctx.get_money("us.scha.l17")
            };
            let itemizes = ctx.get_bool("az.f140.itemize_election")
                || (ctx.get_bool("us.f1040.itemizes") && fed_itemized > std_ded);
            Value::Bool(itemizes)
        },
    )?;

    let salt_cap = p.itemized_deductions.salt_cap;
    money_line(
        g,
        "az.f140.l43",
        "Standard or itemized deduction",
        "Standard deduction ($16,100/$24,150/$32,200 unprorated on 140/140PY; prorated by l27 on 140NR; $0 if MFS spouse itemizes) or AZ itemized deductions (SALT > $10,000 triggers az.itemized_salt_cap_2026)",
        C_DEDUCTION,
        &[
            "az.residency",
            "az.nr.l27",
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "az.f140.itemizes",
            "us.scha.l17",
            "us.scha.l1",
            "us.scha.l5a",
            "us.scha.l5d",
            "az.f140.charitable_credit_claimed",
        ],
        move |ctx| {
            let st = parse_status(ctx);
            let res = parse_residency(ctx);
            let ratio = ctx.get_rate("az.nr.l27").unwrap_or(Rate::ZERO);
            if ctx.get_bool("az.f140.itemizes") {
                if ctx.get_money("us.scha.l5d") > salt_cap
                    || !ctx.get_money("us.scha.l1").is_zero()
                    || !ctx.get_money("us.scha.l5a").is_zero()
                    || !ctx.get_money("az.f140.charitable_credit_claimed").is_zero()
                {
                    ctx.emit_unsupported(
                        "Arizona Form 140 Schedule A itemized deductions (H.B. 4168 $10,000 SALT cap / medical / AZ-credit adjustments) are outside Tier 1/2 scope",
                        vec!["az.itemized_salt_cap_2026".into()],
                        Some(C_DEDUCTION.into()),
                    );
                }
                if res == Residency::Nonresident {
                    prorate_by_ratio(ctx.get_money("us.scha.l17"), ratio, true)
                } else {
                    ctx.get_money("us.scha.l17")
                }
            } else if st == FilingStatus::Mfs && ctx.get_bool("us.spouse.itemizes_separate") {
                Money::ZERO
            } else if res == Residency::Nonresident {
                prorate_by_ratio(p.standard_deduction.for_status(st), ratio, true)
            } else {
                p.standard_deduction.for_status(st)
            }
        },
    )?;

    let charity_rate = p.standard_deduction.charitable_increase_rate;
    let charity_cap_single = p.standard_deduction.charitable_cap_single_mfs;
    let charity_cap_mfj = p.standard_deduction.charitable_cap_mfj;
    money_line(
        g,
        "az.f140.l44",
        "Increased standard deduction for charitable gifts",
        "100% of eligible charitable contributions capped at $1,000 (Single/MFS) or $2,000 (MFJ); unprorated on 140/140PY, prorated by l27 on 140NR; HOH/QSS guarded Unsupported",
        C_DEDUCTION,
        &[
            "az.residency",
            "az.nr.l27",
            "us.filing_status",
            "az.f140.itemizes",
            "az.f140.l43",
            "az.f140.charitable_cash",
            "az.f140.charitable_noncash",
            "az.f140.charitable_carryover",
            "az.f140.charitable_credit_claimed",
            "us.f1040.charity_non_itemizer",
        ],
        move |ctx| {
            if ctx.get_bool("az.f140.itemizes") || ctx.get_money("az.f140.l43").is_zero() {
                return Money::ZERO;
            }
            let az_gifts_absent = ctx.get("az.f140.charitable_cash").is_absent()
                && ctx.get("az.f140.charitable_noncash").is_absent()
                && ctx.get("az.f140.charitable_carryover").is_absent();
            let total_gifts = if az_gifts_absent {
                ctx.get_money("us.f1040.charity_non_itemizer")
                    .non_negative()
            } else {
                ctx.get_money("az.f140.charitable_cash").non_negative()
                    + ctx.get_money("az.f140.charitable_noncash").non_negative()
                    + ctx.get_money("az.f140.charitable_carryover").non_negative()
            };
            let eligible = (total_gifts
                - ctx
                    .get_money("az.f140.charitable_credit_claimed")
                    .non_negative())
            .non_negative();
            if eligible.is_zero() {
                return Money::ZERO;
            }
            let base_bump = match parse_status(ctx) {
                FilingStatus::Single | FilingStatus::Mfs => eligible
                    .mul_rate_dollars(charity_rate)
                    .min(charity_cap_single),
                FilingStatus::Mfj => eligible.mul_rate_dollars(charity_rate).min(charity_cap_mfj),
                FilingStatus::Hoh | FilingStatus::Qss => {
                    ctx.emit_unsupported(
                        "Arizona A.R.S. § 43-1041(I)(2) omits an explicit head of household cap for the TY2026 charitable standard deduction increase pending 2026 Form 140 instructions",
                        vec!["az.hoh_charitable_std_ded_2026".into()],
                        Some(C_DEDUCTION.into()),
                    );
                    return Money::ZERO;
                }
            };
            if parse_residency(ctx) == Residency::Nonresident {
                let ratio = ctx.get_rate("az.nr.l27").unwrap_or(Rate::ZERO);
                prorate_by_ratio(base_bump, ratio, true)
            } else {
                base_bump
            }
        },
    )?;

    money_line(
        g,
        "az.f140.l45",
        "Arizona taxable income",
        "max(0, l42 - l43 - l44)",
        C_FORM140,
        &["az.f140.l42", "az.f140.l43", "az.f140.l44"],
        |ctx| {
            (ctx.get_money("az.f140.l42")
                - ctx.get_money("az.f140.l43")
                - ctx.get_money("az.f140.l44"))
            .non_negative()
        },
    )?;

    let flat_rate = p.tax_rate.flat_rate;
    money_line(
        g,
        "az.f140.l46",
        "Tax (2.5% flat rate)",
        "round_dollars(az.f140.l45 * 2.5%)",
        C_TAX_RATE,
        &["az.f140.l45"],
        move |ctx| eval_flat_tax(ctx.get_money("az.f140.l45"), flat_rate),
    )?;

    boundary_money(
        g,
        "az.f140.l47",
        "Tax from recapture of credits (Form 301)",
        "az.f140.l47.credit_recapture",
        C_CREDITS,
        "Arizona Form 301 credit recapture (Line 47) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l48",
        "Subtotal of tax",
        "az.f140.l46 + az.f140.l47",
        C_FORM140,
        &["az.f140.l46", "az.f140.l47"],
        |ctx| ctx.get_money("az.f140.l46") + ctx.get_money("az.f140.l47"),
    )?;

    // Credits
    money_line(
        g,
        "az.f140.l49",
        "Dependent Tax Credit",
        "min(l48, round_dollars((prorated(box10a * $125 + box10b * $25)) * phaseout_factor))",
        C_CREDITS,
        &[
            "az.residency",
            "az.nr.l27",
            "us.filing_status",
            "az.f140.l12",
            "az.f140.l48",
            "az.f140.box10a",
            "az.f140.box10b",
        ],
        move |ctx| {
            let dtc = &p.dependent_tax_credit;
            let raw_base = dtc
                .under_17
                .mul_rate(Rate::new(i128::from(ctx.get_integer("az.f140.box10a")), 1))
                + dtc
                    .age_17_and_over
                    .mul_rate(Rate::new(i128::from(ctx.get_integer("az.f140.box10b")), 1));
            if raw_base.is_zero() {
                return Money::ZERO;
            }
            let base = match parse_residency(ctx) {
                Residency::FullYear => raw_base,
                Residency::PartYear | Residency::Nonresident => {
                    let ratio = ctx.get_rate("az.nr.l27").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(raw_base, ratio, true)
                }
            };
            if base.is_zero() {
                return Money::ZERO;
            }
            let st = parse_status(ctx);
            let threshold = *dtc.phaseout_threshold.get(st);
            let excess = (ctx.get_money("az.f140.l12") - threshold).non_negative();
            let raw_credit = if excess.is_zero() {
                base
            } else if excess > dtc.phaseout_max_excess {
                Money::ZERO
            } else {
                let step_cents = dtc.phaseout_step.cents();
                let steps = (excess.cents() + step_cents - 1) / step_cents;
                let red = dtc.phaseout_reduction_rate_per_step;
                let factor = Rate::new(
                    (red.denominator() - red.numerator() * i128::from(steps)).max(0),
                    red.denominator(),
                );
                base.mul_rate_dollars(factor)
            };
            raw_credit.min(ctx.get_money("az.f140.l48"))
        },
    )?;

    money_line(
        g,
        "az.f140.l50",
        "Family income tax credit",
        "min($40 * household_size, cap) if FY/PY and income <= threshold ($0 for NR)",
        C_CREDITS,
        &[
            "az.residency",
            "az.nr.l27",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "az.f140.l42",
            "az.f140.l38",
            "az.f140.l39",
            "az.f140.l40",
            "az.f140.l41",
            "az.f140.l13",
            "az.f140.box10a",
            "az.f140.box10b",
        ],
        move |ctx| {
            if parse_residency(ctx) == Residency::Nonresident
                || ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
            {
                return Money::ZERO;
            }
            let fitc = &p.family_income_tax_credit;
            let st = parse_status(ctx);
            let dep_count = ctx.get_integer("az.f140.box10a") + ctx.get_integer("az.f140.box10b");
            let max_income = match st {
                FilingStatus::Single | FilingStatus::Mfs => fitc.single_mfs_max_income,
                FilingStatus::Mfj => fitc
                    .mfj_max_income_by_dependents
                    .iter()
                    .find(|row| dep_count <= row.max_dependents)
                    .map_or(Money::ZERO, |row| row.income),
                FilingStatus::Hoh | FilingStatus::Qss => fitc
                    .hoh_max_income_by_dependents
                    .iter()
                    .find(|row| dep_count <= row.max_dependents)
                    .map_or(Money::ZERO, |row| row.income),
            };
            let income = ctx.get_money("az.f140.l42")
                + effective_exemptions(ctx)
                + ctx.get_money("az.f140.l13");
            if income > max_income {
                return Money::ZERO;
            }
            let people = 1 + i64::from(st == FilingStatus::Mfj) + dep_count;
            let raw = fitc.per_person.mul_rate(Rate::new(i128::from(people), 1));
            raw.min(*fitc.max_credit.get(st))
        },
    )?;

    // Form 309 — Credit for Taxes Paid to Another State or Country
    money_line(
        g,
        "az.f309.l7",
        "Form 309 Line 7 — AZ tax after all other credits",
        "max(0, l48 - l49 - l50 - l56 - other_credits)",
        C_FORM309,
        &[
            "az.f140.l48",
            "az.f140.l49",
            "az.f140.l50",
            "az.f140.l56",
            "az.f140.l51.form301_credits",
        ],
        |ctx| {
            let other_credits = ctx
                .get_money("az.f140.l51.form301_credits")
                .non_negative()
                .round_dollars();
            (ctx.get_money("az.f140.l48")
                - ctx.get_money("az.f140.l49")
                - ctx.get_money("az.f140.l50")
                - ctx.get_money("az.f140.l56")
                - other_credits)
                .non_negative()
        },
    )?;

    money_line(
        g,
        "az.f309.l9",
        "Form 309 Line 9 — Entire income upon which AZ tax is imposed",
        "max(0, az.f140.l42 + effective_exemptions)",
        C_FORM309,
        &[
            "az.residency",
            "az.nr.l27",
            "az.f140.l42",
            "az.f140.l38",
            "az.f140.l39",
            "az.f140.l40",
            "az.f140.l41",
        ],
        |ctx| (ctx.get_money("az.f140.l42") + effective_exemptions(ctx)).non_negative(),
    )?;

    node(
        g,
        "az.f309.l10",
        "Form 309 Line 10 — Arizona share decimal",
        "clamp_unit(round_4(qualifying_income / az.f309.l9))",
        C_FORM309,
        &[
            "az.other_state_credit_claimed",
            "az.ostc.qualifying_income",
            "az.f309.l9",
        ],
        |ctx| {
            if !ctx.get_bool("az.other_state_credit_claimed") {
                return Value::Rate(Rate::ZERO);
            }
            let qual = ctx
                .get_money("az.ostc.qualifying_income")
                .non_negative()
                .round_dollars();
            let l9 = ctx.get_money("az.f309.l9").non_negative();
            Value::Rate(compute_apportionment_ratio(
                qual,
                l9,
                ApportionmentRatioConfig {
                    decimal_places: 4,
                    cap_at_one: true,
                },
            ))
        },
    )?;

    money_line(
        g,
        "az.f309.l11",
        "Form 309 Line 11 — Arizona credit limit",
        "round_dollars(az.f309.l7 * az.f309.l10)",
        C_FORM309,
        &["az.other_state_credit_claimed", "az.f309.l7", "az.f309.l10"],
        |ctx| {
            if !ctx.get_bool("az.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let ratio = ctx.get_rate("az.f309.l10").unwrap_or(Rate::ZERO);
            prorate_by_ratio(ctx.get_money("az.f309.l7"), ratio, true)
        },
    )?;

    node(
        g,
        "az.f309.l15",
        "Form 309 Line 15 — Other state share decimal",
        "clamp_unit(round_4(qualifying_income / other_state_total_income))",
        C_FORM309,
        &[
            "az.other_state_credit_claimed",
            "az.residency",
            "az.ostc.qualifying_income",
            "az.ostc.other_state_total_income",
            "az.nr.l25",
        ],
        |ctx| {
            if !ctx.get_bool("az.other_state_credit_claimed") {
                return Value::Rate(Rate::ZERO);
            }
            let qual = ctx
                .get_money("az.ostc.qualifying_income")
                .non_negative()
                .round_dollars();
            let l14 = compute_ostc_other_state_total_income(ctx, qual);
            Value::Rate(compute_apportionment_ratio(
                qual,
                l14,
                ApportionmentRatioConfig {
                    decimal_places: 4,
                    cap_at_one: true,
                },
            ))
        },
    )?;

    money_line(
        g,
        "az.f309.l16",
        "Form 309 Line 16 — Other state attributable tax limit",
        "round_dollars(az.ostc.tax_paid * az.f309.l15)",
        C_FORM309,
        &[
            "az.other_state_credit_claimed",
            "az.ostc.tax_paid",
            "az.f309.l15",
        ],
        |ctx| {
            if !ctx.get_bool("az.other_state_credit_claimed") {
                return Money::ZERO;
            }
            let tax_paid = ctx
                .get_money("az.ostc.tax_paid")
                .non_negative()
                .round_dollars();
            let ratio = ctx.get_rate("az.f309.l15").unwrap_or(Rate::ZERO);
            prorate_by_ratio(tax_paid, ratio, true)
        },
    )?;

    money_line(
        g,
        "az.f309.l17",
        "Form 309 Line 17 — Allowable credit for taxes paid to another state",
        "min(l11, l16, l7) when eligible; Error/$0 for blocked reverse-credit, no-tax, DC D-40, or local-tax claims",
        C_FORM309,
        &[
            "az.other_state_credit_claimed",
            "az.residency",
            "az.nr.domicile_state",
            "az.ostc.other_state",
            "az.ostc.non_wage_income",
            "az.ostc.is_local_tax",
            "az.ostc.is_foreign",
            "az.f309.l7",
            "az.f309.l11",
            "az.f309.l16",
        ],
        |ctx| {
            if !ctx.get_bool("az.other_state_credit_claimed") {
                return Money::ZERO;
            }
            if !check_form_309_eligibility(ctx) {
                return Money::ZERO;
            }
            ctx.get_money("az.f309.l11")
                .min(ctx.get_money("az.f309.l16"))
                .min(ctx.get_money("az.f309.l7"))
                .non_negative()
        },
    )?;

    money_line(
        g,
        "az.f140.l51",
        "Nonrefundable credits (Form 301 / Form 309)",
        "az.f309.l17 (other Form 301 credits remain Unsupported)",
        C_CREDITS,
        &["az.f309.l17", "az.f140.l51.form301_credits"],
        |ctx| {
            if !ctx.get_money("az.f140.l51.form301_credits").is_zero() {
                ctx.emit_unsupported(
                    "Arizona Form 301 nonrefundable credits other than Form 309 (Line 51) are outside Tier 2 scope",
                    vec!["az.f140.l51.form301_credits".into()],
                    Some(C_CREDITS.into()),
                );
            }
            ctx.get_money("az.f309.l17").non_negative()
        },
    )?;

    money_line(
        g,
        "az.f140.l52",
        "Balance of tax",
        "max(0, l48 - (l49 + l50 + l51))",
        C_FORM140,
        &["az.f140.l48", "az.f140.l49", "az.f140.l50", "az.f140.l51"],
        |ctx| {
            let credits = ctx.get_money("az.f140.l49")
                + ctx.get_money("az.f140.l50")
                + ctx.get_money("az.f140.l51");
            (ctx.get_money("az.f140.l48") - credits).non_negative()
        },
    )?;

    // Payments & refundable credits
    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend_from_slice(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend_from_slice(STATE_1099_WITHHOLDING_DEPS);
    money_line(
        g,
        "az.f140.l53",
        "2026 Arizona income tax withheld",
        "sum_state_w2_withholding(AZ) + sum_state_1099_withholding(AZ)",
        C_FORM140,
        &wh_deps,
        |ctx| sum_state_w2_withholding(ctx, "AZ") + sum_state_1099_withholding(ctx, "AZ"),
    )?;

    money_line(
        g,
        "az.f140.l54a",
        "2026 Arizona estimated tax payments",
        "az.estimated_payments",
        C_FORM140,
        &["az.estimated_payments"],
        |ctx| ctx.get_money("az.estimated_payments").non_negative(),
    )?;

    boundary_money(
        g,
        "az.f140.l54b",
        "Claim of Right",
        "az.f140.l54b.claim_of_right",
        C_FORM140,
        "Arizona Form 140 Box 54b Claim of Right is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l54c",
        "Total estimated payments and Claim of Right",
        "az.f140.l54a + az.f140.l54b",
        C_FORM140,
        &["az.f140.l54a", "az.f140.l54b"],
        |ctx| ctx.get_money("az.f140.l54a") + ctx.get_money("az.f140.l54b"),
    )?;

    money_line(
        g,
        "az.f140.l55",
        "2026 Arizona extension payment (Form 204)",
        "az.extension_payment",
        C_FORM140,
        &["az.extension_payment"],
        |ctx| ctx.get_money("az.extension_payment").non_negative(),
    )?;

    money_line(
        g,
        "az.f140.l56",
        "Increased Excise Tax Credit",
        "min($100, $25 * eligible_persons) if FY/PY and Federal AGI <= limit ($0 for NR)",
        C_CREDITS,
        &[
            "az.residency",
            "us.filing_status",
            "us.taxpayer.ssn_valid_for_employment",
            "us.taxpayer.can_be_claimed_as_dependent",
            "az.f140.l56.incarcerated_60_days",
            "az.f140.l12",
            "az.f140.box10a",
            "az.f140.box10b",
        ],
        move |ctx| {
            let eic = &p.increased_excise_tax_credit;
            if parse_residency(ctx) == Residency::Nonresident
                || !ctx.get_bool("us.taxpayer.ssn_valid_for_employment")
                || ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || ctx.get_bool("az.f140.l56.incarcerated_60_days")
            {
                return Money::ZERO;
            }
            let st = parse_status(ctx);
            if ctx.get_money("az.f140.l12") > *eic.agi_limit.get(st) {
                return Money::ZERO;
            }
            let dep_count = ctx.get_integer("az.f140.box10a") + ctx.get_integer("az.f140.box10b");
            let people = 1 + i64::from(st == FilingStatus::Mfj) + dep_count;
            eic.per_person
                .mul_rate(Rate::new(i128::from(people), 1))
                .min(eic.max_credit)
        },
    )?;

    boundary_money(
        g,
        "az.f140.l57",
        "Property Tax Credit (Form 140PTC)",
        "az.f140.l57.property_tax_credit",
        C_CREDITS,
        "Arizona Property Tax Credit (Form 140PTC, Line 57) is outside Tier 1 scope",
    )?;
    boundary_money(
        g,
        "az.f140.l58",
        "Other refundable credits (308-I/334/349)",
        "az.f140.l58.other_refundable_credits",
        C_CREDITS,
        "Arizona Form 140 Line 58 other refundable credits are outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l59",
        "Total payments and refundable credits",
        "l53 + l54c + l55 + l56 + l57 + l58",
        C_FORM140,
        &[
            "az.f140.l53",
            "az.f140.l54c",
            "az.f140.l55",
            "az.f140.l56",
            "az.f140.l57",
            "az.f140.l58",
        ],
        |ctx| {
            ctx.get_money("az.f140.l53")
                + ctx.get_money("az.f140.l54c")
                + ctx.get_money("az.f140.l55")
                + ctx.get_money("az.f140.l56")
                + ctx.get_money("az.f140.l57")
                + ctx.get_money("az.f140.l58")
        },
    )?;

    money_line(
        g,
        "az.f140.l60",
        "Tax due",
        "max(0, l52 - l59)",
        C_FORM140,
        &["az.f140.l52", "az.f140.l59"],
        |ctx| (ctx.get_money("az.f140.l52") - ctx.get_money("az.f140.l59")).non_negative(),
    )?;

    money_line(
        g,
        "az.f140.l61",
        "Overpayment",
        "max(0, l59 - l52)",
        C_FORM140,
        &["az.f140.l59", "az.f140.l52"],
        |ctx| (ctx.get_money("az.f140.l59") - ctx.get_money("az.f140.l52")).non_negative(),
    )?;

    money_line(
        g,
        "az.f140.l62",
        "Applied to 2027 estimated tax",
        "min(l61, az.f140.apply_to_estimated_tax)",
        C_FORM140,
        &["az.f140.l61", "az.f140.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("az.f140.l61").min(
                ctx.get_money("az.f140.apply_to_estimated_tax")
                    .non_negative(),
            )
        },
    )?;

    money_line(
        g,
        "az.f140.l63",
        "Balance of overpayment",
        "az.f140.l61 - az.f140.l62",
        C_FORM140,
        &["az.f140.l61", "az.f140.l62"],
        |ctx| (ctx.get_money("az.f140.l61") - ctx.get_money("az.f140.l62")).non_negative(),
    )?;

    boundary_money(
        g,
        "az.f140.l76",
        "Estimated payment penalty (Form 221)",
        "az.f140.l76.form221_penalty",
        C_FORM140,
        "Arizona Form 221 estimated payment penalty (Line 76) is outside Tier 1 scope",
    )?;

    money_line(
        g,
        "az.f140.l78",
        "Total voluntary gifts and penalty",
        "az.f140.l76",
        C_FORM140,
        &["az.f140.l76"],
        |ctx| ctx.get_money("az.f140.l76"),
    )?;

    money_line(
        g,
        "az.f140.l79",
        "Refund",
        "max(0, az.f140.l63 - az.f140.l78)",
        C_FORM140,
        &["az.f140.l63", "az.f140.l78"],
        |ctx| (ctx.get_money("az.f140.l63") - ctx.get_money("az.f140.l78")).non_negative(),
    )?;

    money_line(
        g,
        "az.f140.l80",
        "Amount owed",
        "If l60 > 0: l60 + l78; else max(0, l78 - l63)",
        C_FORM140,
        &["az.f140.l60", "az.f140.l63", "az.f140.l78"],
        |ctx| {
            let l60 = ctx.get_money("az.f140.l60");
            let l78 = ctx.get_money("az.f140.l78");
            if l60 > Money::ZERO {
                l60 + l78
            } else {
                (l78 - ctx.get_money("az.f140.l63")).non_negative()
            }
        },
    )?;

    // Dashboard summary lines
    money_line(
        g,
        "az.summary.agi",
        "Arizona Adjusted Gross Income",
        "az.f140.l42",
        C_FORM140,
        &["az.f140.l42"],
        |ctx| ctx.get_money("az.f140.l42"),
    )?;
    money_line(
        g,
        "az.summary.taxable_income",
        "Arizona Taxable Income",
        "az.f140.l45",
        C_FORM140,
        &["az.f140.l45"],
        |ctx| ctx.get_money("az.f140.l45"),
    )?;
    money_line(
        g,
        "az.summary.total_tax",
        "Arizona Total Tax",
        "az.f140.l52",
        C_FORM140,
        &["az.f140.l52"],
        |ctx| ctx.get_money("az.f140.l52"),
    )?;
    money_line(
        g,
        "az.summary.refund_or_owed",
        "Arizona Refund or Amount Owed",
        "az.f140.l59 - az.f140.l52",
        C_FORM140,
        &["az.f140.l59", "az.f140.l52"],
        |ctx| ctx.get_money("az.f140.l59") - ctx.get_money("az.f140.l52"),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("az", module().as_ref());
        scenario.populate_graph(&mut graph);

        let mut diags = graph.get_diagnostics();
        let behind_boundary = |id: &str| {
            scenario
                .meta
                .expected_unsupported
                .iter()
                .any(|e| id == e || id.starts_with(&format!("{e}.")))
        };
        let facts = scenario.to_graph_facts();
        diags.extend(
            interview.unread_fact_errors(&graph, facts.keys().filter(|id| !behind_boundary(id))),
        );
        (scenario, graph, diags)
    }

    fn assert_expected_lines(scenario: &Scenario, graph: &Graph) {
        for (line_id, expected_str) in &scenario.expected {
            let expected_money: Money = expected_str
                .parse()
                .unwrap_or_else(|e| panic!("bad money {expected_str:?} for {line_id}: {e}"));
            assert_eq!(
                graph.get_value(line_id).as_money(),
                Some(expected_money),
                "line {line_id} mismatch in {}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_verify_ty2026_hb4168_updates() {
        let p = Params::load();
        assert_eq!(p.tax_rate.flat_rate, Rate::percent("2.5").unwrap());
        assert_eq!(p.standard_deduction.single, Money::from_dollars(16_100));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(32_200));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(24_150));
        assert_eq!(
            p.standard_deduction.charitable_increase_rate,
            Rate::percent("100").unwrap()
        );
        assert_eq!(
            p.standard_deduction.charitable_cap_single_mfs,
            Money::from_dollars(1_000)
        );
        assert_eq!(
            p.standard_deduction.charitable_cap_mfj,
            Money::from_dollars(2_000)
        );
        assert_eq!(p.itemized_deductions.salt_cap, Money::from_dollars(10_000));
        assert_eq!(p.exemptions.age_65_born_before, "1962-01-02");
        assert_eq!(p.dependent_tax_credit.under_17, Money::from_dollars(125));
        assert_eq!(
            p.dependent_tax_credit.age_17_and_over,
            Money::from_dollars(25)
        );
        let bad = PARAMS_TOML.replace("flat_rate", "bad_rate");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn ty2026_worked_examples_and_hb4168_boundaries() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("az.f140", &Graph::new()), Some(false));

        // Example 1: Single, $65k FAGI, $600 charitable -> $16,100 + $600 -> $48,300 -> $1,208
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g.set_value("az.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(65_000)));
        g.set_value(
            "az.f140.charitable_cash",
            Value::Money(Money::from_dollars(600)),
        );
        assert_eq!(
            g.get_value("az.f140.l43").as_money(),
            Some(Money::from_dollars(16_100))
        );
        assert_eq!(
            g.get_value("az.f140.l44").as_money(),
            Some(Money::from_dollars(600))
        );
        assert_eq!(
            g.get_value("az.summary.total_tax").as_money(),
            Some(Money::from_dollars(1_208))
        );

        // Age 65+ dob <= 1962-01-01 boundary
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 1)));
        assert_eq!(g.get_value("az.f140.box8").as_integer(), Some(1));
        assert_eq!(
            g.get_value("az.f140.l38").as_money(),
            Some(Money::from_dollars(2_100))
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 2)));
        assert_eq!(g.get_value("az.f140.box8").as_integer(), Some(0));

        // HOH with charitable > $0 triggers az.hoh_charitable_std_ded_2026
        g.set_value("us.filing_status", Value::Enum("hoh".into()));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids
                    .iter()
                    .any(|id| id == "az.hoh_charitable_std_ded_2026")
        }));

        // us.sch1a.l30 (vehicle loan interest) expired Dec 31, 2025 -> NO az.sch1a_subtractions_2026
        let mut g2 = Graph::new();
        m.register_rules(&mut g2).unwrap();
        g2.recompute_all();
        g2.set_value("az.residency", Value::Enum("full_year_resident".into()));
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("us.sch1a.l30", Value::Money(Money::from_dollars(1_500)));
        assert!(
            !g2.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );
        g2.set_value("us.sch1a.l13", Value::Money(Money::from_dollars(500)));
        assert!(g2.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "az.sch1a_subtractions_2026")
        }));
    }

    #[test]
    fn az_2026_fixtures_pass() {
        for (src, expected_unsup) in [
            (
                include_str!("../../../fixtures/states/2026/az/az-single-charity.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/az/az-mfj-dependents-charity.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/az/az-high-earner-phaseout.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/az/az-low-income-excise.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/az/az-nonresident-mixed-w2.toml"),
                vec![],
            ),
            (
                include_str!(
                    "../../../fixtures/states/2026/az/az-part-year-unprorated-std-ded.toml"
                ),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/az/az-resident-ostc-ny.toml"),
                vec![],
            ),
            (
                include_str!("../../../fixtures/states/2026/az/az-hoh-charity-boundary.toml"),
                vec!["az.hoh_charitable_std_ded_2026".to_string()],
            ),
            (
                include_str!(
                    "../../../fixtures/states/2026/az/az-sch1a-subtractions-boundary.toml"
                ),
                vec!["az.sch1a_subtractions_2026".to_string()],
            ),
        ] {
            let (scenario, graph, diags) = run_fixture(src);
            assert!(
                !diags.iter().any(|d| d.severity == Severity::Error),
                "errors in {}: {diags:?}",
                scenario.meta.id
            );
            let unsup: Vec<String> = diags
                .iter()
                .filter(|d| d.severity == Severity::Unsupported)
                .flat_map(|d| d.ids.clone())
                .collect();
            assert_eq!(
                unsup, expected_unsup,
                "unsupported mismatch in {}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }
    }

    #[test]
    fn tier2_forms_interview_and_worked_examples() {
        let m = module();
        let forms = m.forms();
        let form_ids: Vec<&str> = forms.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(
            form_ids,
            vec!["az.f140", "az.f140py", "az.f140nr", "az.f309"]
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);

        let mut g_fy = Graph::new();
        m.register_rules(&mut g_fy).unwrap();
        g_fy.set_value("az.residency", Value::Enum("full_year_resident".into()));
        let page_fy = interview.get_page(Some("az"), &g_fy).unwrap();
        assert!(!page_fy.questions.iter().any(|q| q.fact == "az.nr.az_wages"));
        assert!(
            !page_fy
                .questions
                .iter()
                .any(|q| q.fact == "az.ostc.other_state_total_income")
        );

        let mut g_nr = Graph::new();
        m.register_rules(&mut g_nr).unwrap();
        g_nr.set_value("az.residency", Value::Enum("nonresident".into()));
        g_nr.set_value("az.other_state_credit_claimed", Value::Bool(true));
        let page_nr = interview.get_page(Some("az"), &g_nr).unwrap();
        assert!(page_nr.questions.iter().any(|q| q.fact == "az.nr.az_wages"));
        assert!(
            page_nr
                .questions
                .iter()
                .any(|q| q.fact == "az.nr.domicile_state")
        );
        assert!(
            page_nr
                .questions
                .iter()
                .any(|q| q.fact == "az.ostc.is_local_tax")
        );

        // Worked Example 1: Zero-source nonresident (TX $100,000) -> $0 tax
        let mut g1 = Graph::new();
        m.register_rules(&mut g1).unwrap();
        g1.recompute_all();
        g1.set_value("az.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(100_000)));
        assert_eq!(g1.get_value("az.nr.l26").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("az.nr.l27").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("az.f140.l42").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("az.f140.l46").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("az.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(g1.get_diagnostics().is_empty());

        // Worked Example 2 & 3: Mixed TX $60k + AZ $40k -> 140NR vs 140PY std ded asymmetry
        let mut g2 = Graph::new();
        m.register_rules(&mut g2).unwrap();
        g2.recompute_all();
        g2.set_value("az.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(100_000)));
        g2.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g2.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(60_000)));
        g2.set_value("us.w2.1.box15", Value::Text("AZ".into()));
        g2.set_value("us.w2.1.box16", Value::Money(Money::from_dollars(40_000)));
        g2.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(900)));
        assert_eq!(
            g2.get_value("az.nr.l25").as_money(),
            Some(Money::from_dollars(100_000))
        );
        assert_eq!(
            g2.get_value("az.nr.l26").as_money(),
            Some(Money::from_dollars(40_000))
        );
        assert_eq!(
            g2.get_value("az.nr.l27").as_rate(),
            Some(Rate::decimal("0.400").unwrap())
        );
        assert_eq!(
            g2.get_value("az.f140.l43").as_money(),
            Some(Money::from_dollars(6_440))
        );
        assert_eq!(
            g2.get_value("az.f140.l45").as_money(),
            Some(Money::from_dollars(33_560))
        );
        assert_eq!(
            g2.get_value("az.f140.l46").as_money(),
            Some(Money::from_dollars(839))
        );
        assert_eq!(
            g2.get_value("az.summary.refund_or_owed").as_money(),
            Some(Money::from_dollars(61))
        );

        // Toggle same return to part_year_resident -> unprorated $16,100 std ded -> $598 tax
        g2.set_value("az.residency", Value::Enum("part_year_resident".into()));
        assert_eq!(
            g2.get_value("az.nr.l27").as_rate(),
            Some(Rate::decimal("0.400").unwrap())
        );
        assert_eq!(
            g2.get_value("az.f140.l43").as_money(),
            Some(Money::from_dollars(16_100))
        );
        assert_eq!(
            g2.get_value("az.f140.l45").as_money(),
            Some(Money::from_dollars(23_900))
        );
        assert_eq!(
            g2.get_value("az.f140.l46").as_money(),
            Some(Money::from_dollars(598))
        );
        assert_eq!(
            g2.get_value("az.summary.total_tax").as_money(),
            Some(Money::from_dollars(598))
        );

        // Worked Example 4: AZ Resident Form 309 (NY)
        let mut g4 = Graph::new();
        m.register_rules(&mut g4).unwrap();
        g4.recompute_all();
        g4.set_value("az.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(100_000)));
        g4.set_value("az.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("az.ostc.other_state", Value::Text("NY".into()));
        g4.set_value(
            "az.ostc.qualifying_income",
            Value::Money(Money::from_dollars(40_000)),
        );
        g4.set_value("az.ostc.tax_paid", Value::Money(Money::from_dollars(2_500)));
        assert_eq!(
            g4.get_value("az.f309.l10").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(
            g4.get_value("az.f309.l11").as_money(),
            Some(Money::from_dollars(839))
        );
        assert_eq!(g4.get_value("az.f309.l15").as_rate(), Some(Rate::ONE));
        assert_eq!(
            g4.get_value("az.f309.l16").as_money(),
            Some(Money::from_dollars(2_500))
        );
        assert_eq!(
            g4.get_value("az.f309.l17").as_money(),
            Some(Money::from_dollars(839))
        );
        assert_eq!(
            g4.get_value("az.summary.total_tax").as_money(),
            Some(Money::from_dollars(1_259))
        );
        assert!(g4.get_diagnostics().is_empty());
    }

    #[test]
    fn line27_sign_table_and_py_vs_nr_asymmetry() {
        let d = Money::from_dollars;
        // Exact i140nr p.9 / i140py p.10 sign table
        assert_eq!(compute_az_nr_l27(d(0), d(0)), Rate::ONE);
        assert_eq!(compute_az_nr_l27(d(5_000), d(0)), Rate::ONE);
        assert_eq!(compute_az_nr_l27(d(5_000), d(-10_000)), Rate::ONE);
        assert_eq!(compute_az_nr_l27(d(0), d(10_000)), Rate::ZERO);
        assert_eq!(compute_az_nr_l27(d(-5_000), d(10_000)), Rate::ZERO);
        assert_eq!(compute_az_nr_l27(d(0), d(-10_000)), Rate::ZERO);
        assert_eq!(
            compute_az_nr_l27(d(-3_000), d(-10_000)),
            Rate::decimal("0.300").unwrap()
        );
        assert_eq!(compute_az_nr_l27(d(-15_000), d(-10_000)), Rate::ONE);
        assert_eq!(compute_az_nr_l27(d(15_000), d(10_000)), Rate::ONE);

        // Asymmetry with charitable std ded increase, age 65+ exemption, DTC, FITC, Excise Credit
        let setup_return = |residency: &str| {
            let mut g = Graph::new();
            module().register_rules(&mut g).unwrap();
            g.recompute_all();
            g.set_value("az.residency", Value::Enum(residency.into()));
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.taxpayer.dob", Value::Date(Date::new(1960, 5, 1)));
            g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
            g.set_value("us.dependents.total", Value::Integer(1));
            g.set_value("us.person.0.dob", Value::Date(Date::new(2015, 6, 1)));
            g.set_value("us.f1040.l0.dependent.0.ctc", Value::Bool(true));
            g.set_value("us.f1040.l11b", Value::Money(d(10_000)));
            g.set_value("az.nr.az_wages", Value::Money(d(4_000)));
            g.set_value("az.f140.charitable_cash", Value::Money(d(500)));
            g
        };

        let g_py = setup_return("part_year_resident");
        let g_nr = setup_return("nonresident");

        // Both prorate age 65+ exemption: round_dollars(2100 * 0.400) = $840 -> AZ AGI = 4000 - 840 = 3160
        assert_eq!(g_py.get_value("az.f140.l42").as_money(), Some(d(3_160)));
        assert_eq!(g_nr.get_value("az.f140.l42").as_money(), Some(d(3_160)));

        // PY unprorated std ded ($16,100) and charitable bump ($500); NR prorated ($6,440 and $200)
        assert_eq!(g_py.get_value("az.f140.l43").as_money(), Some(d(16_100)));
        assert_eq!(g_py.get_value("az.f140.l44").as_money(), Some(d(500)));
        assert_eq!(g_nr.get_value("az.f140.l43").as_money(), Some(d(6_440)));
        assert_eq!(g_nr.get_value("az.f140.l44").as_money(), Some(d(200)));

        // PY qualifies for Family Income Tax Credit ($80) & Excise Credit ($50); NR gets $0 for both
        assert_eq!(g_py.get_value("az.f140.l50").as_money(), Some(d(80)));
        assert_eq!(g_py.get_value("az.f140.l56").as_money(), Some(d(50)));
        assert_eq!(g_nr.get_value("az.f140.l50").as_money(), Some(Money::ZERO));
        assert_eq!(g_nr.get_value("az.f140.l56").as_money(), Some(Money::ZERO));

        // Dependent Tax Credit prorated by 0.400 before phaseout ($125 * 0.400 = $50)
        let mut g_dtc = Graph::new();
        module().register_rules(&mut g_dtc).unwrap();
        g_dtc.recompute_all();
        g_dtc.set_value("az.residency", Value::Enum("nonresident".into()));
        g_dtc.set_value("us.filing_status", Value::Enum("single".into()));
        g_dtc.set_value("us.dependents.total", Value::Integer(1));
        g_dtc.set_value("us.person.0.dob", Value::Date(Date::new(2015, 6, 1)));
        g_dtc.set_value("us.f1040.l0.dependent.0.ctc", Value::Bool(true));
        g_dtc.set_value("us.f1040.l11b", Value::Money(d(202_000)));
        g_dtc.set_value("az.nr.az_wages", Value::Money(d(80_800)));
        // ratio = 0.400; Table I Line 5 = 125 * 0.400 = $50; excess $2,000 -> 10% reduction -> $45
        assert_eq!(g_dtc.get_value("az.f140.l49").as_money(), Some(d(45)));
    }

    #[test]
    fn form309_reverse_credit_and_blocking_rules() {
        let d = Money::from_dollars;
        let has_error = |g: &Graph| {
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        };

        // 1. AZ Resident blocked on CA/IN/OR/VA, TX (no-tax), DC D-40, and local tax
        for blocked_state in ["CA", "IN", "OR", "VA", "TX", "WA", "DC"] {
            let mut g = Graph::new();
            module().register_rules(&mut g).unwrap();
            g.recompute_all();
            g.set_value("az.residency", Value::Enum("full_year_resident".into()));
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
            g.set_value("az.other_state_credit_claimed", Value::Bool(true));
            g.set_value("az.ostc.other_state", Value::Text(blocked_state.into()));
            g.set_value("az.ostc.qualifying_income", Value::Money(d(40_000)));
            g.set_value("az.ostc.tax_paid", Value::Money(d(2_000)));
            assert!(has_error(&g), "expected Error for resident {blocked_state}");
            assert_eq!(g.get_value("az.f309.l17").as_money(), Some(Money::ZERO));
        }

        // DC D-30 UBFT allowed when non_wage_income = true
        let mut g_dc = Graph::new();
        module().register_rules(&mut g_dc).unwrap();
        g_dc.recompute_all();
        g_dc.set_value("az.residency", Value::Enum("full_year_resident".into()));
        g_dc.set_value("us.filing_status", Value::Enum("single".into()));
        g_dc.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g_dc.set_value("az.other_state_credit_claimed", Value::Bool(true));
        g_dc.set_value("az.ostc.other_state", Value::Text("DC".into()));
        g_dc.set_value("az.ostc.non_wage_income", Value::Bool(true));
        g_dc.set_value("az.ostc.qualifying_income", Value::Money(d(40_000)));
        g_dc.set_value("az.ostc.tax_paid", Value::Money(d(2_000)));
        assert!(!has_error(&g_dc));
        assert_eq!(g_dc.get_value("az.f309.l17").as_money(), Some(d(839)));

        // Local city/county tax always blocked
        g_dc.set_value("az.ostc.is_local_tax", Value::Bool(true));
        assert!(has_error(&g_dc));
        assert_eq!(g_dc.get_value("az.f309.l17").as_money(), Some(Money::ZERO));

        // 2. Nonresident (140NR) reverse credit eligible ONLY for CA/IN/OR/VA domicile
        let mut g_nr_ca = Graph::new();
        module().register_rules(&mut g_nr_ca).unwrap();
        g_nr_ca.recompute_all();
        g_nr_ca.set_value("az.residency", Value::Enum("nonresident".into()));
        g_nr_ca.set_value("us.filing_status", Value::Enum("single".into()));
        g_nr_ca.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g_nr_ca.set_value("az.nr.az_wages", Value::Money(d(40_000)));
        g_nr_ca.set_value("az.nr.domicile_state", Value::Text("CA".into()));
        g_nr_ca.set_value("az.other_state_credit_claimed", Value::Bool(true));
        g_nr_ca.set_value("az.ostc.other_state", Value::Text("CA".into()));
        g_nr_ca.set_value("az.ostc.qualifying_income", Value::Money(d(40_000)));
        g_nr_ca.set_value("az.ostc.tax_paid", Value::Money(d(1_500)));
        assert!(!has_error(&g_nr_ca));
        // l7 = $839, l10 = 1.0000 -> l11 = $839; l14 defaults to FAGI $100k -> l15 = 0.4000 -> l16 = $600; min = $600
        assert_eq!(
            g_nr_ca.get_value("az.f309.l15").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g_nr_ca.get_value("az.f309.l16").as_money(), Some(d(600)));
        assert_eq!(g_nr_ca.get_value("az.f309.l17").as_money(), Some(d(600)));
        assert_eq!(
            g_nr_ca.get_value("az.summary.total_tax").as_money(),
            Some(d(239))
        );

        // Nonresident domiciled in NY is blocked
        g_nr_ca.set_value("az.nr.domicile_state", Value::Text("NY".into()));
        g_nr_ca.set_value("az.ostc.other_state", Value::Text("NY".into()));
        assert!(has_error(&g_nr_ca));
        assert_eq!(
            g_nr_ca.get_value("az.f309.l17").as_money(),
            Some(Money::ZERO)
        );
    }
}
