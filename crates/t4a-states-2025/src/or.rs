//! Oregon tax year 2025 module (`or` — Form OR-40 & Schedule OR-ASC, full-year resident Tier 1).
//!
//! Implements the verified TY2025 Oregon full-year resident individual income tax rules from
//! `research/specs/2025/or/resident.md` and `crates/t4a-states-2025/params/or.toml`:
//! - Federal AGI (`us.f1040.l11a`) starting point (`Form OR-40` line 7)
//! - 2025 Federal Tax Liability Subtraction (`line 10`) with Table 4 AGI phaseout (`$8,500` / `$4,250` MFS cap)
//! - Social Security 100% subtraction (`line 11`), Oregon refund subtraction (`line 12`), and
//!   U.S. government obligations interest (`Schedule OR-ASC` code `315` -> `line 13`)
//! - Oregon standard deduction (`line 17`: `$2,835`/`$5,670`/`$4,560`, age 65+/blind additions, dependent cap, MFS spouse itemizing rule)
//! - 2025 Tax Tables (`< $50,000`) & Tax Rate Charts S/J (`>= $50,000`) (`line 20`)
//! - Exemption Credit (`$256` per exemption with `$100,000`/`$200,000` AGI cliffs, `line 25`)
//! - Political Contribution Credit (`line 26`, `$50`/`$100` MFJ within AGI limit)
//! - 2025 Oregon Surplus "Kicker" Credit (`9.863%` of TY2024 OR tax liability, `line 32` / `line 55b` School Fund election)
//! - Oregon EIC (`12%` child `< 3` / `9%` other, `line 37`) and Oregon W-2/1099/W-2G withholding (`line 33`)
//! - Explicit `Unsupported` scope gates (`or.scope`) for non-full-year residency, local Metro/Multnomah/transit taxes,
//!   other-state tax credits, itemized deductions, Oregon Kids Credit, unallocated state tax refunds, and `or.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    register_tier1_resident_interview, sum_state_1099_withholding, sum_state_w2_withholding,
};

/// The Oregon TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/or.toml");

const CITE_OR40: &str = "or-dor.or40.2025; or-dor.or40-inst.2025 pp.5-7, 13-23";
const CITE_OR40_TAX: &str = "or-dor.or40-inst.2025 pp.17, 30-32 (2025 Tax Tables and Charts S/J); or-dor.pub-or17.2025 p.143";
const CITE_FED_SUB: &str =
    "or-dor.or40-inst.2025 pp.14-15, Line 10 and Table 4; or-dor.pub-or17.2025 p.143";
const CITE_SCH_OR_ASC: &str = "or-dor.sch-or-asc.2025 p.1, Code 315; or-dor.pub-or17.2025 p.77";
const CITE_KICKER: &str = "or-dor.or40-inst.2025 pp.18-20, Line 32; or-dor.kicker.2025";
const CITE_EIC: &str = "or-dor.or40-inst.2025 p.22, Line 37 and Table 9";

const TREASURY_INT_DEPS: &[&str] = &[
    "us.1099-int.*.box3",
    "us.1099-int.*.box12",
    "us.1099-int.*.is_interest_net_of_premium",
    "us.1099-int.*.is_amortization_elected",
    "us.1099-int.*.previously_reported_interest",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
}

impl FilingStatus {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("us.filing_status") {
            Some("mfj") => Self::Mfj,
            Some("mfs") => Self::Mfs,
            Some("hoh") => Self::Hoh,
            Some("qss") => Self::Qss,
            _ => Self::Single,
        }
    }

    fn is_single_chart(self) -> bool {
        matches!(self, Self::Single | Self::Mfs)
    }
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
pub struct TaxBracketsParams {
    pub source: String,
    pub note: String,
    pub single: Vec<Bracket>,
    pub mfj: Vec<Bracket>,
    pub mfs: Vec<Bracket>,
    pub hoh: Vec<Bracket>,
    pub qss: Vec<Bracket>,
}

impl TaxBracketsParams {
    fn for_status(&self, status: FilingStatus) -> &[Bracket] {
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
pub struct TaxTableParams {
    pub source: String,
    pub note: String,
    pub use_table_below: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub note: String,
    pub basic: ByStatus<Money>,
    pub additional_unmarried: Money,
    pub additional_married: Money,
    pub aged_born_before: String,
    pub dependent_min: Money,
    pub dependent_earned_add: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgiTier {
    pub agi_below: Money,
    pub max_subtraction: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FederalTaxSubtractionParams {
    pub source: String,
    pub note: String,
    pub max_cap: ByStatus<Money>,
    pub single_tiers: Vec<AgiTier>,
    pub mfs_tiers: Vec<AgiTier>,
    pub joint_hoh_qss_tiers: Vec<AgiTier>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionCreditParams {
    pub source: String,
    pub note: String,
    pub amount: Money,
    pub agi_limit_regular: ByStatus<Money>,
    pub agi_limit_disability: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoliticalContributionCreditParams {
    pub source: String,
    pub max_credit: ByStatus<Money>,
    pub agi_limit: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KickerParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub prior_tax_year: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EarnedIncomeCreditParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate_young_child_under_3: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate_other: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OregonKidsCreditParams {
    pub source: String,
    pub max_per_child: Money,
    pub max_children: i64,
    pub max_child_age: i32,
    pub phaseout_start: Money,
    pub phaseout_end: Money,
    pub phaseout_divisor: Money,
}

/// Verified TY2025 Oregon tax parameters from `params/or.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub tax_table: TaxTableParams,
    pub standard_deduction: StandardDeductionParams,
    pub federal_tax_subtraction: FederalTaxSubtractionParams,
    pub exemption_credit: ExemptionCreditParams,
    pub political_contribution_credit: PoliticalContributionCreditParams,
    pub kicker: KickerParams,
    pub earned_income_credit: EarnedIncomeCreditParams,
    pub oregon_kids_credit: OregonKidsCreditParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/or.toml"))
    }
}

fn node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Value + Send + Sync + 'static,
) -> Result<(), GraphError> {
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(citation)],
        deps.iter().map(|&s| s.to_string()).collect(),
        compute,
    ))
}

fn money_node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Money(compute(ctx))
    })
}

fn int_node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> i64 + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Integer(compute(ctx))
    })
}

fn is_born_before(ctx: &EvalContext, dob_id: &str, cutoff_str: &str) -> bool {
    let cutoff: Date = cutoff_str.parse().expect("valid cutoff date");
    ctx.get_date(dob_id).is_some_and(|dob| dob < cutoff)
}

fn sum_us_treasury_interest(ctx: &EvalContext) -> Money {
    let mut bases = BTreeSet::new();
    for (id, _) in ctx.query("us.1099-int.*.box3") {
        if let Some(base) = id.strip_suffix(".box3") {
            bases.insert(base.to_string());
        }
    }
    let mut total = Money::ZERO;
    for base in bases {
        let gross = ctx.get_money(&format!("{base}.box3")).non_negative();
        let premium = ctx.get_money(&format!("{base}.box12")).non_negative();
        let net_of_premium = ctx.get_bool(&format!("{base}.is_interest_net_of_premium"));
        let elected = ctx.get_bool(&format!("{base}.is_amortization_elected"));
        let adjusted = if !premium.is_zero() && !net_of_premium && elected {
            (gross - premium).non_negative()
        } else {
            gross
        };
        let prior = ctx
            .get_money(&format!("{base}.previously_reported_interest"))
            .non_negative();
        total += (adjusted - prior).non_negative();
    }
    total
}

fn table_4_cap(params: &FederalTaxSubtractionParams, status: FilingStatus, agi: Money) -> Money {
    let tiers = match status {
        FilingStatus::Single => &params.single_tiers,
        FilingStatus::Mfs => &params.mfs_tiers,
        FilingStatus::Mfj | FilingStatus::Hoh | FilingStatus::Qss => &params.joint_hoh_qss_tiers,
    };
    for tier in tiers {
        if agi < tier.agi_below {
            return tier.max_subtraction.min(*params.max_cap.get(status));
        }
    }
    Money::ZERO
}

/// Computes Form OR-40 line 20 using the 2025 Oregon Tax Tables (`< $50,000`) and
/// Tax Rate Charts S/J (`>= $50,000`) with OR DOR's printed rounded bracket bases.
fn compute_or_tax(params: &Params, status: FilingStatus, taxable_income: Money) -> Money {
    let ti = taxable_income.non_negative().round_dollars();
    if ti <= Money::ZERO {
        return Money::ZERO;
    }

    let brackets = params.tax_brackets.for_status(status);
    let r1 = brackets[0].rate; // 4.75%
    let r2 = brackets[1].rate; // 6.75%
    let r3 = brackets[2].rate; // 8.75%
    let r4 = brackets[3].rate; // 9.9%

    let t1 = brackets[1].over; // $4,400 S / $8,800 J
    let t2 = brackets[2].over; // $11,100 S / $22,200 J
    let t3 = brackets[3].over; // $125,000 S / $250,000 J
    let table_limit = params.tax_table.use_table_below; // $50,000

    // Printed rounded bracket bases per Form OR-40 Instructions (2025) pp.30-32:
    // Chart S (Single/MFS): $209 at $4,400; $661 at $11,100; $4,065 at $50,000; $10,627 at $125,000.
    // Chart J (MFJ/HOH/QSS): $418 at $8,800; $1,323 at $22,200; $3,756 at $50,000; $21,256 at $250,000.
    let (base_t1, base_t2, base_50k, base_t3) = if status.is_single_chart() {
        (
            Money::from_dollars(209),
            Money::from_dollars(661),
            Money::from_dollars(4_065),
            Money::from_dollars(10_627),
        )
    } else {
        (
            Money::from_dollars(418),
            Money::from_dollars(1_323),
            Money::from_dollars(3_756),
            Money::from_dollars(21_256),
        )
    };

    if ti < table_limit {
        let dollars = ti.whole_dollars().unwrap_or(0);
        let mid = if dollars < 20 {
            Money::from_dollars(10)
        } else if dollars < 50 {
            Money::from_dollars(35)
        } else if dollars < 100 {
            Money::from_dollars(75)
        } else {
            let bucket_lo = (dollars / 100) * 100;
            Money::from_dollars(bucket_lo + 50)
        };

        let raw = if mid <= t1 {
            mid.mul_rate(r1)
        } else if mid <= t2 {
            base_t1 + (mid - t1).mul_rate(r2)
        } else {
            base_t2 + (mid - t2).mul_rate(r3)
        };
        raw.round_dollars()
    } else if ti <= t3 {
        (base_50k + (ti - table_limit).mul_rate(r3)).round_dollars()
    } else {
        (base_t3 + (ti - t3).mul_rate(r4)).round_dollars()
    }
}

fn has_child_under_age(ctx: &EvalContext, max_age_inclusive: i32) -> bool {
    for (id, _) in ctx.query("us.person.*.dob") {
        let Some(prefix) = id.strip_suffix("dob") else {
            continue;
        };
        let rel = ctx.get_str(&format!("{prefix}relationship")).unwrap_or("");
        let is_child_rel = matches!(
            rel,
            "son"
                | "daughter"
                | "stepchild"
                | "foster_child"
                | "brother"
                | "sister"
                | "half_sibling"
                | "step_sibling"
                | "grandchild"
                | "niece"
                | "nephew"
        );
        if !is_child_rel {
            continue;
        }
        if let Some(dob) = ctx.get_date(id) {
            let age = dob.age_on(2025, 12, 31);
            if age >= 0 && age <= max_age_inclusive {
                return true;
            }
        }
    }
    false
}

/// Oregon TY2025 [`StateModule`] (`Form OR-40` full-year resident core).
#[derive(Debug, Clone, Copy, Default)]
pub struct Oregon2025;

impl StateModule for Oregon2025 {
    fn state_code(&self) -> &str {
        "or"
    }

    fn display_name(&self) -> &str {
        "Oregon"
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
        Some("or.or40")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "or.or40",
                "Form OR-40 — Oregon Individual Income Tax Return for Full-Year Residents",
            ),
            StateFormMeta::new(
                "or.schorasc",
                "Schedule OR-ASC — Oregon Adjustments for Form OR-40",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("or.summary.total_tax".to_string()),
            refund_or_owed_line: Some("or.summary.refund_or_owed".to_string()),
            agi_line: Some("or.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "or40" | "or.or40" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("or.or40.l42")
            .as_money()
            .unwrap_or(Money::ZERO);
        // or-dor.or40-inst.2025 p.29 ("Tax return mailing addresses", non-2-D barcode) & or-dor.or40.2025 p.7
        let mailing_address = if due > Money::ZERO {
            vec![
                "Oregon Department of Revenue".into(),
                "PO Box 14555".into(),
                "Salem, OR 97309-0940".into(),
            ]
        } else {
            vec![
                "Oregon Department of Revenue".into(),
                "PO Box 14700".into(),
                "Salem, OR 97309-0930".into(),
            ]
        };
        // or-dor.or40-inst.2025 p.29 ("Avoid processing delays")
        let mut attachments = vec![
            "Place legible copies of all W-2 and 1099 forms showing Oregon tax withheld on top of Form OR-40.".into(),
            "Include a copy of your federal Form 1040 (front and back) and Schedules 1, 1-A, 2, and 3 (if applicable) behind all Oregon forms.".into(),
            "Do not use staples, paper clips, tape, or other fasteners; sign and date Form OR-40 in ink.".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Place check, cashier's check, or money order payable to Oregon Department of Revenue on top of Form OR-40 (do not use a voucher).".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();

        graph.register_batch(|g| {
            // Filing status radio checkboxes (Form OR-40 page 1)
            for (suffix, status_key, label) in [
                ("single", "single", "Single"),
                ("mfj", "mfj", "Married filing jointly"),
                ("mfs", "mfs", "Married filing separately"),
                ("hoh", "hoh", "Head of household"),
                ("qss", "qss", "Qualifying surviving spouse"),
            ] {
                node(
                    g,
                    format!("or.or40.l0.filing.{suffix}"),
                    format!("Form OR-40 filing status checkbox: {label}"),
                    format!("FilingStatus == {status_key}"),
                    CITE_OR40,
                    &["us.filing_status"],
                    move |ctx| {
                        let actual = match FilingStatus::from_ctx(ctx) {
                            FilingStatus::Single => "single",
                            FilingStatus::Mfj => "mfj",
                            FilingStatus::Mfs => "mfs",
                            FilingStatus::Hoh => "hoh",
                            FilingStatus::Qss => "qss",
                        };
                        Value::Bool(actual == status_key)
                    },
                )?;
            }

            // Exemptions (Form OR-40 lines 6a-6e)
            int_node(
                g,
                "or.or40.l6a",
                "Exemptions for yourself",
                "1 unless claimable as dependent, plus 1 if severe disability",
                CITE_OR40,
                &[
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "or.taxpayer.severe_disability",
                ],
                |ctx| {
                    let regular = i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"));
                    let disability = i64::from(ctx.get_bool("or.taxpayer.severe_disability"));
                    regular + disability
                },
            )?;

            int_node(
                g,
                "or.or40.l6b",
                "Exemptions for your spouse",
                "If MFJ: 1 unless claimable as dependent, plus 1 if severe disability",
                CITE_OR40,
                &[
                    "us.filing_status",
                    "us.spouse.can_be_claimed_as_dependent",
                    "or.spouse.severe_disability",
                ],
                |ctx| {
                    if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                        return 0;
                    }
                    let regular = i64::from(!ctx.get_bool("us.spouse.can_be_claimed_as_dependent"));
                    let disability = i64::from(ctx.get_bool("or.spouse.severe_disability"));
                    regular + disability
                },
            )?;

            int_node(
                g,
                "or.or40.l6c",
                "Total number of dependents",
                "or.dependents.count if present, else us.dependents.count",
                CITE_OR40,
                &["or.dependents.count", "us.dependents.count"],
                |ctx| {
                    if !ctx.get("or.dependents.count").is_absent() {
                        ctx.get_integer("or.dependents.count").max(0)
                    } else {
                        ctx.get_integer("us.dependents.count").max(0)
                    }
                },
            )?;

            int_node(
                g,
                "or.or40.l6d",
                "Dependent children with a qualifying disability",
                "or.dependents.disability_count",
                CITE_OR40,
                &["or.dependents.disability_count"],
                |ctx| ctx.get_integer("or.dependents.disability_count").max(0),
            )?;

            int_node(
                g,
                "or.or40.l6e",
                "Total exemptions",
                "l6a + l6b + l6c + l6d",
                CITE_OR40,
                &["or.or40.l6a", "or.or40.l6b", "or.or40.l6c", "or.or40.l6d"],
                |ctx| {
                    ctx.get_integer("or.or40.l6a")
                        + ctx.get_integer("or.or40.l6b")
                        + ctx.get_integer("or.or40.l6c")
                        + ctx.get_integer("or.or40.l6d")
                },
            )?;

            // Taxable income (Form OR-40 lines 7-19)
            money_node(
                g,
                "or.or40.l7",
                "Federal adjusted gross income",
                "us.f1040.l11a rounded to whole dollars",
                CITE_OR40,
                &["us.f1040.l11a"],
                |ctx| ctx.get_money("us.f1040.l11a").round_dollars(),
            )?;

            money_node(
                g,
                "or.or40.l8",
                "Total additions from Schedule OR-ASC",
                "$0 in Tier 1",
                CITE_OR40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "or.or40.l9",
                "Income after additions",
                "or.or40.l7 + or.or40.l8",
                CITE_OR40,
                &["or.or40.l7", "or.or40.l8"],
                |ctx| ctx.get_money("or.or40.l7") + ctx.get_money("or.or40.l8"),
            )?;

            money_node(
                g,
                "or.or40.l10",
                "2025 federal tax liability subtraction",
                "min(max(0, (max(0, us.f1040.l22 - us.sch2.l1a) + sch2.l8 + sch2.l16 + sch2.l18) - (us.f1040.l29 + us.f1040.l30 + us.f8962.l24)), Table4_cap(status, l7))",
                CITE_FED_SUB,
                &[
                    "us.filing_status",
                    "or.or40.l7",
                    "us.f1040.l22",
                    "us.sch2.l1a",
                    "us.sch2.l8",
                    "us.sch2.l16",
                    "us.sch2.l18",
                    "us.f1040.l29",
                    "us.f1040.l30",
                    "us.f8962.l24",
                ],
                |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let agi = ctx.get_money("or.or40.l7");
                    let cap = table_4_cap(&Params::load().federal_tax_subtraction, status, agi);
                    let base_tax = (ctx.get_money("us.f1040.l22") - ctx.get_money("us.sch2.l1a"))
                        .non_negative();
                    let other_income_tax = ctx.get_money("us.sch2.l8")
                        + ctx.get_money("us.sch2.l16")
                        + ctx.get_money("us.sch2.l18");
                    let refundable_reductions = ctx.get_money("us.f1040.l29")
                        + ctx.get_money("us.f1040.l30")
                        + ctx.get_money("us.f8962.l24");
                    let liability =
                        (base_tax + other_income_tax - refundable_reductions).non_negative();
                    liability.min(cap).round_dollars()
                },
            )?;

            money_node(
                g,
                "or.or40.l11",
                "Social Security and Tier 1 Railroad Retirement subtraction",
                "us.f1040.l6b",
                CITE_OR40,
                &["us.f1040.l6b"],
                |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "or.or40.l12",
                "Oregon income tax refund included in federal income",
                "or.or_state_tax_refund",
                CITE_OR40,
                &["or.or_state_tax_refund"],
                |ctx| {
                    ctx.get_money("or.or_state_tax_refund")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "or.schorasc.b.315",
                "Interest and dividends on U.S. bonds and notes (Code 315)",
                "sum(us.1099-int.*.box3) net of amortizable bond premium if elected",
                CITE_SCH_OR_ASC,
                TREASURY_INT_DEPS,
                |ctx| sum_us_treasury_interest(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "or.or40.l13",
                "Total subtractions from Schedule OR-ASC",
                "or.schorasc.b.315",
                CITE_SCH_OR_ASC,
                &["or.schorasc.b.315"],
                |ctx| ctx.get_money("or.schorasc.b.315"),
            )?;

            money_node(
                g,
                "or.or40.l14",
                "Total subtractions",
                "l10 + l11 + l12 + l13",
                CITE_OR40,
                &["or.or40.l10", "or.or40.l11", "or.or40.l12", "or.or40.l13"],
                |ctx| {
                    ctx.get_money("or.or40.l10")
                        + ctx.get_money("or.or40.l11")
                        + ctx.get_money("or.or40.l12")
                        + ctx.get_money("or.or40.l13")
                },
            )?;

            money_node(
                g,
                "or.or40.l15",
                "Income after subtractions",
                "or.or40.l9 - or.or40.l14",
                CITE_OR40,
                &["or.or40.l9", "or.or40.l14"],
                |ctx| ctx.get_money("or.or40.l9") - ctx.get_money("or.or40.l14"),
            )?;

            money_node(
                g,
                "or.or40.l16",
                "Oregon itemized deductions",
                "or.itemized_deductions ($0 in Tier 1)",
                CITE_OR40,
                &["or.itemized_deductions"],
                |ctx| {
                    ctx.get_money("or.itemized_deductions")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let sd_cite = p.standard_deduction.source.clone();
            money_node(
                g,
                "or.or40.l17",
                "Oregon standard deduction",
                "Basic ($2,835/$5,670/$4,560) plus $1,200/$1,000 per age 65+/blind box; dependent cap; $0 if MFS spouse itemizes",
                sd_cite,
                &[
                    "us.filing_status",
                    "or.spouse_itemizes_separately",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.is_blind",
                    "us.spouse.is_blind",
                    "us.spouse.mfs_no_income_not_dependent",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.f1040.ws.std_ded_dep.earned_income",
                    "us.w2.*.box1",
                ],
                |ctx| {
                    let sd = &Params::load().standard_deduction;
                    let status = FilingStatus::from_ctx(ctx);
                    if status == FilingStatus::Mfs
                        && ctx.get_bool("or.spouse_itemizes_separately")
                    {
                        return Money::ZERO;
                    }

                    let basic_for_status = *sd.basic.get(status);
                    let basic = if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent") {
                        let earned = if !ctx
                            .get("us.f1040.ws.std_ded_dep.earned_income")
                            .is_absent()
                        {
                            ctx.get_money("us.f1040.ws.std_ded_dep.earned_income")
                        } else {
                            ctx.sum_money("us.w2.*.box1")
                        }
                        .non_negative();
                        let dep_limit = sd.dependent_min.max(earned + sd.dependent_earned_add);
                        basic_for_status.min(dep_limit)
                    } else {
                        basic_for_status
                    };

                    let tp_65 = is_born_before(ctx, "us.taxpayer.dob", &sd.aged_born_before);
                    let tp_blind = ctx.get_bool("us.taxpayer.is_blind");
                    let include_spouse = status == FilingStatus::Mfj
                        || (status == FilingStatus::Mfs
                            && ctx.get_bool("us.spouse.mfs_no_income_not_dependent"));
                    let sp_65 =
                        include_spouse && is_born_before(ctx, "us.spouse.dob", &sd.aged_born_before);
                    let sp_blind = include_spouse && ctx.get_bool("us.spouse.is_blind");

                    let box_count = i64::from(tp_65)
                        + i64::from(tp_blind)
                        + i64::from(sp_65)
                        + i64::from(sp_blind);
                    let per_box = if matches!(status, FilingStatus::Single | FilingStatus::Hoh) {
                        sd.additional_unmarried
                    } else {
                        sd.additional_married
                    };

                    (basic + Money::from_cents(per_box.cents() * box_count)).round_dollars()
                },
            )?;

            money_node(
                g,
                "or.or40.l18",
                "Larger of itemized or standard deduction",
                "max(or.or40.l16, or.or40.l17)",
                CITE_OR40,
                &["or.or40.l16", "or.or40.l17"],
                |ctx| ctx.get_money("or.or40.l16").max(ctx.get_money("or.or40.l17")),
            )?;

            money_node(
                g,
                "or.or40.l19",
                "Oregon taxable income",
                "max(0, or.or40.l15 - or.or40.l18)",
                CITE_OR40,
                &["or.or40.l15", "or.or40.l18"],
                |ctx| (ctx.get_money("or.or40.l15") - ctx.get_money("or.or40.l18")).non_negative(),
            )?;

            // Tax, credits, kicker, payments & refund (Form OR-40 lines 20-55b)
            money_node(
                g,
                "or.or40.l20",
                "Oregon income tax",
                "2025 Tax Table (< $50,000) or Tax Rate Chart S/J (>= $50,000)",
                CITE_OR40_TAX,
                &["us.filing_status", "or.or40.l19"],
                |ctx| {
                    let status = FilingStatus::from_ctx(ctx);
                    let ti = ctx.get_money("or.or40.l19");
                    compute_or_tax(Params::load(), status, ti)
                },
            )?;

            money_node(
                g,
                "or.or40.l21",
                "Interest on certain installment sales",
                "$0 in Tier 1",
                CITE_OR40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "or.or40.l22",
                "Total tax recaptures from Schedule OR-ASC",
                "$0 in Tier 1",
                CITE_OR40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "or.or40.l23",
                "Total additions to tax",
                "or.or40.l21 + or.or40.l22",
                CITE_OR40,
                &["or.or40.l21", "or.or40.l22"],
                |ctx| ctx.get_money("or.or40.l21") + ctx.get_money("or.or40.l22"),
            )?;

            money_node(
                g,
                "or.or40.l24",
                "Total tax before credits",
                "or.or40.l20 + or.or40.l23",
                CITE_OR40,
                &["or.or40.l20", "or.or40.l23"],
                |ctx| ctx.get_money("or.or40.l20") + ctx.get_money("or.or40.l23"),
            )?;

            let ec_cite = p.exemption_credit.source.clone();
            money_node(
                g,
                "or.or40.l25",
                "Exemption credit",
                "$256 per qualifying exemption subject to $100k/$200k regular and $100k disability AGI cliffs",
                ec_cite,
                &[
                    "us.filing_status",
                    "or.or40.l7",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "or.taxpayer.severe_disability",
                    "or.spouse.severe_disability",
                    "or.or40.l6c",
                    "or.or40.l6d",
                ],
                |ctx| {
                    let ec = &Params::load().exemption_credit;
                    let status = FilingStatus::from_ctx(ctx);
                    let agi = ctx.get_money("or.or40.l7");

                    let regular_count =
                        i64::from(!ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent"))
                            + if status == FilingStatus::Mfj {
                                i64::from(!ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
                            } else {
                                0
                            }
                            + ctx.get_integer("or.or40.l6c").max(0);

                    let disability_count = i64::from(ctx.get_bool("or.taxpayer.severe_disability"))
                        + if status == FilingStatus::Mfj {
                            i64::from(ctx.get_bool("or.spouse.severe_disability"))
                        } else {
                            0
                        }
                        + ctx.get_integer("or.or40.l6d").max(0);

                    let allowed_regular = if agi <= *ec.agi_limit_regular.get(status) {
                        regular_count
                    } else {
                        0
                    };
                    let allowed_disability = if agi <= ec.agi_limit_disability {
                        disability_count
                    } else {
                        0
                    };

                    Money::from_cents(ec.amount.cents() * (allowed_regular + allowed_disability))
                },
            )?;

            let pol_cite = p.political_contribution_credit.source.clone();
            money_node(
                g,
                "or.or40.l26",
                "Political contribution credit",
                "min(or.political_contributions, $50/$100) if federal AGI within limit",
                pol_cite,
                &["us.filing_status", "or.or40.l7", "or.political_contributions"],
                |ctx| {
                    let pol = &Params::load().political_contribution_credit;
                    let status = FilingStatus::from_ctx(ctx);
                    let agi = ctx.get_money("or.or40.l7");
                    if agi > *pol.agi_limit.get(status) {
                        return Money::ZERO;
                    }
                    ctx.get_money("or.political_contributions")
                        .non_negative()
                        .min(*pol.max_credit.get(status))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "or.or40.l27",
                "Total standard credits from Schedule OR-ASC",
                "$0 in Tier 1",
                CITE_OR40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "or.or40.l28",
                "Total standard credits",
                "l25 + l26 + l27",
                CITE_OR40,
                &["or.or40.l25", "or.or40.l26", "or.or40.l27"],
                |ctx| {
                    ctx.get_money("or.or40.l25")
                        + ctx.get_money("or.or40.l26")
                        + ctx.get_money("or.or40.l27")
                },
            )?;

            money_node(
                g,
                "or.or40.l29",
                "Tax minus standard credits",
                "max(0, or.or40.l24 - or.or40.l28)",
                CITE_OR40,
                &["or.or40.l24", "or.or40.l28"],
                |ctx| (ctx.get_money("or.or40.l24") - ctx.get_money("or.or40.l28")).non_negative(),
            )?;

            money_node(
                g,
                "or.or40.l30",
                "Carryforward credits used",
                "$0 in Tier 1",
                CITE_OR40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "or.or40.l31",
                "Tax after standard and carryforward credits",
                "max(0, or.or40.l29 - or.or40.l30)",
                CITE_OR40,
                &["or.or40.l29", "or.or40.l30"],
                |ctx| (ctx.get_money("or.or40.l29") - ctx.get_money("or.or40.l30")).non_negative(),
            )?;

            money_node(
                g,
                "or.or40.l32",
                "Oregon surplus (kicker) credit",
                "$0 if donated to State School Fund; else round(or.prior_year_tax_liability * 9.863%)",
                CITE_KICKER,
                &[
                    "or.prior_year_tax_liability",
                    "or.kicker_donate_to_school_fund",
                ],
                |ctx| {
                    if ctx.get_bool("or.kicker_donate_to_school_fund") {
                        return Money::ZERO;
                    }
                    ctx.get_money("or.prior_year_tax_liability")
                        .non_negative()
                        .mul_rate_dollars(Params::load().kicker.rate)
                },
            )?;

            money_node(
                g,
                "or.or40.l55b",
                "Oregon surplus kicker donated to State School Fund",
                "round(or.prior_year_tax_liability * 9.863%) if or.kicker_donate_to_school_fund is true",
                CITE_KICKER,
                &[
                    "or.prior_year_tax_liability",
                    "or.kicker_donate_to_school_fund",
                ],
                |ctx| {
                    if !ctx.get_bool("or.kicker_donate_to_school_fund") {
                        return Money::ZERO;
                    }
                    ctx.get_money("or.prior_year_tax_liability")
                        .non_negative()
                        .mul_rate_dollars(Params::load().kicker.rate)
                },
            )?;

            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "or.or40.l33",
                "Oregon income tax withheld",
                "sum of W-2 box 17 and 1099/W-2G Oregon state withholding",
                CITE_OR40,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "OR") + sum_state_1099_withholding(ctx, "OR"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "or.or40.l34",
                "Prior-year refund applied to 2025 estimated tax",
                "Included in or.or40.l35 via or.estimated_payments",
                CITE_OR40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "or.or40.l35",
                "2025 estimated tax payments",
                "or.estimated_payments",
                CITE_OR40,
                &["or.estimated_payments"],
                |ctx| {
                    ctx.get_money("or.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "or.or40.l37",
                "Oregon earned income credit",
                "round(us.f1040.l27a * (12% if youngest dependent < age 3 else 9%))",
                CITE_EIC,
                &[
                    "us.f1040.l27a",
                    "us.eic.opt_out",
                    "or.dependents.youngest_under_3",
                    "us.person.*.dob",
                    "us.person.*.relationship",
                ],
                |ctx| {
                    if ctx.get_bool("us.eic.opt_out") {
                        return Money::ZERO;
                    }
                    let fed_eic = ctx.get_money("us.f1040.l27a").non_negative();
                    if fed_eic.is_zero() {
                        return Money::ZERO;
                    }
                    let eic_p = &Params::load().earned_income_credit;
                    let under_3 = if !ctx.get("or.dependents.youngest_under_3").is_absent() {
                        ctx.get_bool("or.dependents.youngest_under_3")
                    } else {
                        has_child_under_age(ctx, 2)
                    };
                    let rate = if under_3 {
                        eic_p.rate_young_child_under_3
                    } else {
                        eic_p.rate_other
                    };
                    fed_eic.mul_rate_dollars(rate)
                },
            )?;

            money_node(
                g,
                "or.or40.l38",
                "Oregon Kids Credit",
                "$0 in Tier 1 (Unsupported when eligible)",
                CITE_OR40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "or.or40.l39",
                "Total refundable credits from Schedule OR-ASC",
                "$0 in Tier 1",
                CITE_OR40,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "or.or40.l40",
                "Total payments and refundable credits",
                "l32 + l33 + l34 + l35 + l37 + l38 + l39",
                CITE_OR40,
                &[
                    "or.or40.l32",
                    "or.or40.l33",
                    "or.or40.l34",
                    "or.or40.l35",
                    "or.or40.l37",
                    "or.or40.l38",
                    "or.or40.l39",
                ],
                |ctx| {
                    ctx.get_money("or.or40.l32")
                        + ctx.get_money("or.or40.l33")
                        + ctx.get_money("or.or40.l34")
                        + ctx.get_money("or.or40.l35")
                        + ctx.get_money("or.or40.l37")
                        + ctx.get_money("or.or40.l38")
                        + ctx.get_money("or.or40.l39")
                },
            )?;

            money_node(
                g,
                "or.or40.l41",
                "Overpayment of tax",
                "max(0, or.or40.l40 - or.or40.l31)",
                CITE_OR40,
                &["or.or40.l40", "or.or40.l31"],
                |ctx| (ctx.get_money("or.or40.l40") - ctx.get_money("or.or40.l31")).non_negative(),
            )?;

            money_node(
                g,
                "or.or40.l42",
                "Net tax (amount you owe before penalties)",
                "max(0, or.or40.l31 - or.or40.l40)",
                CITE_OR40,
                &["or.or40.l31", "or.or40.l40"],
                |ctx| (ctx.get_money("or.or40.l31") - ctx.get_money("or.or40.l40")).non_negative(),
            )?;

            money_node(
                g,
                "or.or40.l46",
                "Amount you owe",
                "or.or40.l42",
                CITE_OR40,
                &["or.or40.l42"],
                |ctx| ctx.get_money("or.or40.l42"),
            )?;

            money_node(
                g,
                "or.or40.l47",
                "Refund",
                "or.or40.l41",
                CITE_OR40,
                &["or.or40.l41"],
                |ctx| ctx.get_money("or.or40.l41"),
            )?;

            money_node(
                g,
                "or.or40.l53",
                "Net refund",
                "or.or40.l47",
                CITE_OR40,
                &["or.or40.l47"],
                |ctx| ctx.get_money("or.or40.l47"),
            )?;

            // Summary adapter nodes
            money_node(
                g,
                "or.summary.agi",
                "Oregon federal AGI starting point",
                "or.or40.l7",
                CITE_OR40,
                &["or.or40.l7"],
                |ctx| ctx.get_money("or.or40.l7"),
            )?;

            money_node(
                g,
                "or.summary.taxable_income",
                "Oregon taxable income",
                "or.or40.l19",
                CITE_OR40,
                &["or.or40.l19"],
                |ctx| ctx.get_money("or.or40.l19"),
            )?;

            money_node(
                g,
                "or.summary.total_tax",
                "Oregon total tax after nonrefundable credits",
                "or.or40.l31",
                CITE_OR40,
                &["or.or40.l31"],
                |ctx| ctx.get_money("or.or40.l31"),
            )?;

            money_node(
                g,
                "or.summary.refund_or_owed",
                "Oregon refund (+) or amount owed (-)",
                "or.or40.l40 - or.or40.l31",
                CITE_OR40,
                &["or.or40.l40", "or.or40.l31"],
                |ctx| ctx.get_money("or.or40.l40") - ctx.get_money("or.or40.l31"),
            )?;

            // Scope gate
            let kids_cite = p.oregon_kids_credit.source.clone();
            node(
                g,
                "or.scope",
                "Oregon Tier 1 scope validation",
                "Validates full-year residency, local transit/SHS/PFA taxes, other-state credits, itemized deductions, unallocated refunds, Oregon Kids Credit, and or.unsupported.*",
                CITE_OR40,
                &[
                    "or.residency",
                    "or.local_tax_applicable",
                    "or.other_state_credit_claimed",
                    "or.itemized_deductions",
                    "or.or40.itemizes",
                    "or.or_state_tax_refund",
                    "us.sch1.l1",
                    "or.or40.l7",
                    "us.filing_status",
                    "us.person.*.dob",
                    "us.person.*.relationship",
                    "or.unsupported.*",
                ],
                move |ctx| {
                    if let Some(res) = ctx.get_str("or.residency")
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            "Part-year resident (Form OR-40-P) and nonresident (Form OR-40-N) Oregon returns are outside Tier 1 scope",
                            vec!["or.residency".to_string()],
                            Some(CITE_OR40.to_string()),
                        );
                    }

                    if ctx.get_bool("or.local_tax_applicable") {
                        ctx.emit_unsupported(
                            "Portland Metro Supportive Housing Services (SHS), Multnomah County Preschool for All (PFA), and Oregon transit taxes are outside Tier 1 scope",
                            vec!["or.local_tax_applicable".to_string()],
                            Some(CITE_OR40.to_string()),
                        );
                    }

                    if ctx.get_bool("or.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Oregon credit for income taxes paid to another state (Schedule OR-ASC code 802/815) is outside Tier 1 scope",
                            vec!["or.other_state_credit_claimed".to_string()],
                            Some("or-dor.pub-or17.2025 p.100; or-dor.or40-inst.2025 p.18".to_string()),
                        );
                    }

                    if ctx.get_money("or.itemized_deductions") > Money::ZERO
                        || ctx.get_bool("or.or40.itemizes")
                    {
                        ctx.emit_unsupported(
                            "Oregon Schedule OR-A itemized deductions are outside Tier 1 scope",
                            vec!["or.itemized_deductions".to_string()],
                            Some(CITE_OR40.to_string()),
                        );
                    }

                    if ctx.get_money("us.sch1.l1") > Money::ZERO
                        && ctx.get("or.or_state_tax_refund").is_absent()
                    {
                        ctx.emit_unsupported(
                            "Taxable state/local income tax refund on federal Schedule 1 line 1 requires explicit or.or_state_tax_refund attribution",
                            vec!["us.sch1.l1".to_string()],
                            Some(CITE_OR40.to_string()),
                        );
                    }

                    let kids_p = &Params::load().oregon_kids_credit;
                    let status = FilingStatus::from_ctx(ctx);
                    let agi = ctx.get_money("or.or40.l7");
                    if status != FilingStatus::Mfs
                        && agi < kids_p.phaseout_end
                        && has_child_under_age(ctx, kids_p.max_child_age)
                    {
                        ctx.emit_unsupported(
                            "Oregon Kids Credit (Form OR-40 line 38) eligibility is outside Tier 1 scope",
                            vec!["or.or40.l38".to_string()],
                            Some(kids_cite.clone()),
                        );
                    }

                    for (key, _) in ctx.query("or.unsupported.*") {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Oregon Tier 1 scope"),
                            vec![key.to_string()],
                            Some(CITE_OR40.to_string()),
                        );
                    }

                    Value::Bool(true)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "or", "Oregon", CITE_OR40, true);

        for (fact, kind, label, help, cite) in [
            (
                "or.prior_year_tax_liability",
                QuestionKind::Money,
                "TY2024 Oregon total tax liability before credits (for 2025 kicker)",
                "Enter your 2024 Oregon Form OR-40 tax before credits (other than credit for taxes paid to another state) to compute the 9.863% 2025 surplus kicker.",
                CITE_KICKER,
            ),
            (
                "or.kicker_donate_to_school_fund",
                QuestionKind::Bool,
                "Donate entire 2025 surplus kicker to Oregon State School Fund",
                "Irrevocable election on Form OR-40 line 55 to donate 100% of your 2025 Oregon surplus kicker to the Oregon State School Fund.",
                CITE_KICKER,
            ),
            (
                "or.spouse_itemizes_separately",
                QuestionKind::Bool,
                "Spouse itemizes deductions on separate Oregon return (MFS)",
                "For Married Filing Separately, Oregon standard deduction is $0 if your spouse itemizes deductions on Schedule OR-A.",
                CITE_OR40,
            ),
            (
                "or.taxpayer.severe_disability",
                QuestionKind::Bool,
                "Taxpayer qualifies for Oregon severe disability exemption",
                "Additional Oregon exemption credit for severe disability (Form OR-40 line 6a).",
                CITE_OR40,
            ),
            (
                "or.spouse.severe_disability",
                QuestionKind::Bool,
                "Spouse qualifies for Oregon severe disability exemption",
                "Additional Oregon exemption credit for spouse severe disability (Form OR-40 line 6b).",
                CITE_OR40,
            ),
            (
                "or.dependents.disability_count",
                QuestionKind::Count,
                "Dependent children age <= 21 with qualifying disability",
                "Number of dependent children with a qualifying IDEA disability for Form OR-40 line 6d.",
                CITE_OR40,
            ),
            (
                "or.dependents.count",
                QuestionKind::Count,
                "Oregon dependent count override",
                "Optional override for Form OR-40 line 6c; defaults to federal dependent count.",
                CITE_OR40,
            ),
            (
                "or.dependents.youngest_under_3",
                QuestionKind::Bool,
                "Youngest dependent under age 3 at end of 2025",
                "Used to select 12% vs 9% Oregon Earned Income Credit when federal EIC is claimed (inferred from dependent dates of birth if left blank).",
                CITE_EIC,
            ),
            (
                "or.political_contributions",
                QuestionKind::Money,
                "Cash contributions to qualifying Oregon political candidates or PACs",
                "Eligible for up to $50 ($100 MFJ) credit on Form OR-40 line 26 within AGI limits.",
                CITE_OR40,
            ),
            (
                "or.or_state_tax_refund",
                QuestionKind::Money,
                "Oregon state income tax refund included in federal Schedule 1 line 1",
                "Oregon income tax refund deducted on prior-year federal Schedule A and included in federal AGI.",
                CITE_OR40,
            ),
            (
                "or.itemized_deductions",
                QuestionKind::Money,
                "Oregon itemized deductions from Schedule OR-A line 23",
                "Leave blank or $0 to use the Oregon standard deduction; non-zero itemized deductions trigger an out-of-scope diagnostic.",
                CITE_OR40,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "or", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Oregon TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Oregon2025)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut graph, &mut interview).expect("fed register");
        let m = module();
        m.register_rules(&mut graph).expect("or register_rules");
        m.register_interview(&mut interview);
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
            if let Ok(expected_int) = expected_str.parse::<i64>()
                && graph.get_value(line_id).as_integer().is_some()
            {
                assert_eq!(
                    graph.get_value(line_id).as_integer(),
                    Some(expected_int),
                    "integer line {line_id} mismatch in {}",
                    scenario.meta.id
                );
                continue;
            }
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
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.tax_table.use_table_below, Money::from_dollars(50_000));
        assert_eq!(
            p.standard_deduction.basic.single,
            Money::from_dollars(2_835)
        );
        assert_eq!(p.standard_deduction.basic.mfj, Money::from_dollars(5_670));
        assert_eq!(p.standard_deduction.basic.hoh, Money::from_dollars(4_560));
        assert_eq!(p.exemption_credit.amount, Money::from_dollars(256));
        assert_eq!(p.kicker.rate, Rate::percent("9.863").unwrap());
        assert_eq!(
            p.earned_income_credit.rate_young_child_under_3,
            Rate::percent("12").unwrap()
        );
        assert_eq!(
            p.earned_income_credit.rate_other,
            Rate::percent("9").unwrap()
        );

        let bad = PARAMS_TOML.replace("use_table_below", "table_cap");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn tax_table_and_chart_boundaries() {
        let p = Params::load();
        assert_eq!(
            compute_or_tax(p, FilingStatus::Single, Money::ZERO),
            Money::ZERO
        );
        assert_eq!(
            compute_or_tax(p, FilingStatus::Single, Money::from_dollars(10)),
            Money::ZERO
        );
        assert_eq!(
            compute_or_tax(p, FilingStatus::Single, Money::from_dollars(30)),
            Money::from_dollars(2)
        );
        assert_eq!(
            compute_or_tax(p, FilingStatus::Single, Money::from_dollars(75)),
            Money::from_dollars(4)
        );
        assert_eq!(
            compute_or_tax(p, FilingStatus::Single, Money::from_dollars(28_610)),
            Money::from_dollars(2_197)
        );
        assert_eq!(
            compute_or_tax(p, FilingStatus::Single, Money::from_dollars(49_950)),
            Money::from_dollars(4_060)
        );
        assert_eq!(
            compute_or_tax(p, FilingStatus::Single, Money::from_dollars(50_000)),
            Money::from_dollars(4_065)
        );
        assert_eq!(
            compute_or_tax(p, FilingStatus::Mfj, Money::from_dollars(49_950)),
            Money::from_dollars(3_751)
        );
        assert_eq!(
            compute_or_tax(p, FilingStatus::Mfj, Money::from_dollars(50_000)),
            Money::from_dollars(3_756)
        );
        assert_eq!(
            compute_or_tax(p, FilingStatus::Mfj, Money::from_dollars(344_330)),
            Money::from_dollars(30_595)
        );
    }

    #[test]
    fn kicker_school_fund_donation_moves_line_32_to_55b() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value(
            "or.prior_year_tax_liability",
            Value::Money(Money::from_dollars(6_000)),
        );
        assert_eq!(
            g.get_value("or.or40.l32").as_money(),
            Some(Money::from_dollars(592))
        );
        assert_eq!(g.get_value("or.or40.l55b").as_money(), Some(Money::ZERO));

        g.set_value("or.kicker_donate_to_school_fund", Value::Bool(true));
        assert_eq!(g.get_value("or.or40.l32").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("or.or40.l55b").as_money(),
            Some(Money::from_dollars(592))
        );
    }

    #[test]
    fn fixture_or_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/or/or-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_or_mfj_dependents_kicker() {
        // Upstream fixture line 48 has unquoted `"or.or40.l6e" = 4` while Scenario::expected expects strings.
        let normalized =
            include_str!("../../../fixtures/states/2025/or/or-mfj-dependents-kicker.toml")
                .replace("\"or.or40.l6e\" = 4", "\"or.or40.l6e\" = \"4\"");
        let (scenario, graph, diags) = run_fixture(&normalized);
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_or_senior_ss_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/or/or-senior-ss-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_or_investor_cg_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/or/or-investor-cg-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_or_high_earner_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/or/or-high-earner-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["or.local_tax_applicable".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn exemptions_credits_eic_and_scope_boundaries() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Dependent standard deduction + MFS spouse itemizing
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(1_500)));
        assert_eq!(
            g.get_value("or.or40.l17").as_money(),
            Some(Money::from_dollars(1_950))
        );

        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        g.set_value("or.spouse_itemizes_separately", Value::Bool(true));
        assert_eq!(g.get_value("or.or40.l17").as_money(), Some(Money::ZERO));

        // Disability exemption cliff at $100k while MFJ regular exemption holds up to $200k
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value(
            "us.taxpayer.can_be_claimed_as_dependent",
            Value::Bool(false),
        );
        g.set_value("or.taxpayer.severe_disability", Value::Bool(true));
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(150_000)));
        assert_eq!(g.get_value("or.or40.l6e").as_integer(), Some(3));
        assert_eq!(
            g.get_value("or.or40.l25").as_money(),
            Some(Money::from_dollars(512))
        );

        // Political contribution credit & EIC (12% young child vs 9% other)
        g.set_value("us.f1040.l11a", Value::Money(Money::from_dollars(40_000)));
        g.set_value(
            "or.political_contributions",
            Value::Money(Money::from_dollars(150)),
        );
        assert_eq!(
            g.get_value("or.or40.l26").as_money(),
            Some(Money::from_dollars(100))
        );
        g.set_value("us.eic.opt_out", Value::Bool(false));
        g.set_value("us.f1040.l27a", Value::Money(Money::from_dollars(2_000)));
        g.set_value("or.dependents.youngest_under_3", Value::Bool(true));
        assert_eq!(
            g.get_value("or.or40.l37").as_money(),
            Some(Money::from_dollars(240))
        );
        g.set_value("or.dependents.youngest_under_3", Value::Bool(false));
        assert_eq!(
            g.get_value("or.or40.l37").as_money(),
            Some(Money::from_dollars(180))
        );

        // Scope boundaries: residency, other_state_credit_claimed, itemized_deductions, unallocated refund
        g.set_value("or.residency", Value::Enum("part_year_resident".into()));
        g.set_value("or.other_state_credit_claimed", Value::Bool(true));
        g.set_value(
            "or.itemized_deductions",
            Value::Money(Money::from_dollars(5_000)),
        );
        g.set_value("us.sch1.l1", Value::Money(Money::from_dollars(300)));
        let ids: Vec<String> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        assert!(ids.contains(&"or.residency".to_string()));
        assert!(ids.contains(&"or.other_state_credit_claimed".to_string()));
        assert!(ids.contains(&"or.itemized_deductions".to_string()));
        assert!(ids.contains(&"us.sch1.l1".to_string()));
    }
}
