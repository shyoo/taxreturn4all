//! Kentucky tax year 2026 module (`Form 740`, `Form 740-NP`, `Form 740-NP-R`, `Schedule M`, `Schedule P`, `Schedule ITC`).
//!
//! Implements Tier 1 full-year resident and Tier 2 PY/NR + OSTC Kentucky individual income tax per
//! `research/specs/2026/ky/resident.md`, `research/specs/2026/ky/phase2.md`, and `params/ky.toml`:
//! - TY2026 flat `3.5%` rate (`KRS 141.020(2)(f)`, `ky-leg.krs141-020.2026`)
//! - TY2026 `$3,360` Kentucky standard deduction (`ky-dor.std-deduction.2026`, `KRS 141.081`),
//!   unprorated for full-year, part-year, and nonresident returns
//! - Federal AGI starting point (`us.f1040.l11b`, fallback `l11a`) under `HB 757` (`Dec. 31, 2025`
//!   IRC conformity date; below-AGI OBBBA deductions do not enter `ky.f740.l5`)
//! - Form 740-NP (`ky.f740np.*`) part-year / nonresident income allocation, 4-decimal Line 7
//!   percentage (`ky.f740np.pct`), and prorated Schedule ITC Section B personal tax credits
//! - 7-state wage reciprocity (`IL, IN, MI, OH, VA, WI, WV` via `Form 740-NP-R`) with `> 183`-day
//!   statutory residency and explicit `ky.f740np.ky_wages` override exceptions
//! - Schedule ITC Section A Worksheet A (`ky.ostc.ws.*`) incremental-tax-savings OSTC for
//!   full-year and part-year residents (blocking nonresidents and reciprocal-state wages)
//! - Schedule M core additions (`ky.schm.l1` other-state muni interest) and subtractions (`l7`
//!   state tax refund, `l8` U.S. government bond interest, `l9` `$31,110` per-spouse pension
//!   exclusion, `l10` Social Security / Tier 1 RRB exclusion)
//! - Schedule ITC Section B personal tax credits (`$40` age 65+, `$40` blind, `$20` KY National
//!   Guard, capped at `$100`/`$200`, prorated by `ky.f740np.pct` for PY/NR)
//! - Conservative `Unsupported` boundary for Schedule ITC Section C Family Size Tax Credit
//!   (`ky.family_size_credit` when `ky.f740.l19 > $0 && MGI <= $45,000` pending 2026 Schedule ITC),
//!   plus local occupational taxes (`ky.local_tax`), Schedule A itemized deductions
//!   (`ky.itemized_deductions`), Schedule P pre-1998/Tier 2 RRB (`ky.schedule_p`), Status 2
//!   combined returns (`ky.status2_combined`), and `ky.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_flat_tax, is_wage_reciprocal, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The Kentucky TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ky.toml");

const RATIO_DECIMAL_PLACES: u32 = 4;

const F740_CITE: &str =
    "HB 757 § 6 (ky-leg.hb757.2026); KY Form 740 / Instructions (2025) baseline (ky-dor.f740.2025)";
const F740NP_CITE: &str = "HB 757 § 6 (ky-leg.hb757.2026); KY Form 740-NP Instructions pp.7, 9-12, 21 (2025) baseline (ky-dor.f740-np-instructions.2025)";
const F740NPR_CITE: &str = "KY Form 740-NP-R pp.1-2 (2025) baseline (ky-dor.f740-np-r.2025); KY Form 740-NP Instructions p.7 (ky-dor.f740-np-instructions.2025)";
const SCHM_CITE: &str =
    "HB 757 § 7, KRS 141.019 (ky-leg.hb757.2026); KY Schedule M / Schedule P (2025) baseline";
const STD_DED_CITE: &str = "KY DOR 2026 Standard Deduction (ky-dor.std-deduction.2026); KRS 141.081 (ky-leg.krs141-081.2026)";
const SCH_ITC_A_CITE: &str = "KRS 141.070(3); KY Form 740 Instructions pp.20-21 Worksheet A (ky-dor.f740-instructions.2025); KY Form 740-NP Instructions pp.16-17 (ky-dor.f740-np-instructions.2025)";
const SCH_ITC_B_CITE: &str = "KRS 141.020(3)(a)4-8 (ky-leg.krs141-020.2026); KY Schedule ITC Section B (2025) baseline; KY Form 740-NP Instructions p.12";
const SCH_ITC_C_CITE: &str =
    "KRS 141.066 (ky-leg.krs141-066.2026); KY Schedule ITC Section C (2025) baseline";
const F740_PMT_CITE: &str =
    "KY Form 740 lines 31-41 / Instructions p.14 (2025) baseline (ky-dor.f740.2025)";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub starting_point: String,
    pub filing_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    pub over: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub amount_per_column: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    pub irc_conformity_date: String,
    pub pension_exclusion_per_taxpayer: Money,
    pub social_security_exempt: bool,
    pub us_govt_interest_exempt: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalTaxCreditsParams {
    pub source: String,
    pub base_personal_credit: Money,
    pub age_65_plus: Money,
    pub blind: Money,
    pub ky_national_guard: Money,
    pub per_person_cap: Money,
    pub mfj_cap: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FamilySizeTaxCreditParams {
    pub source: String,
    pub note: String,
    pub conservative_mgi_upper_bound: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalTaxParams {
    pub source: String,
    pub tier1_supported: bool,
}

/// Verified TY2026 Kentucky tax parameters from `params/ky.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub modifications: ModificationsParams,
    pub personal_tax_credits: PersonalTaxCreditsParams,
    pub family_size_tax_credit: FamilySizeTaxCreditParams,
    pub local_tax: LocalTaxParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ky.toml"))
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

fn filing_status<'a>(ctx: &'a EvalContext<'_>) -> &'a str {
    ctx.get_str("ky.filing_status")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| ctx.get_str("us.filing_status").unwrap_or("single"))
}

fn is_age_65_by_year_end(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob <= Date::new(1962, 1, 1))
}

fn doc_bases(ctx: &EvalContext, kind: &str) -> BTreeSet<String> {
    ctx.query(&format!("us.{kind}.*.**"))
        .into_iter()
        .filter_map(|(id, _)| {
            let idx = id.split('.').nth(2)?;
            idx.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
}

fn compute_pension_exclusion(ctx: &EvalContext, cap_per_person: Money) -> Money {
    let is_mfj = filing_status(ctx) == "mfj";
    let mut taxpayer_pension = Money::ZERO;
    let mut spouse_pension = Money::ZERO;
    for base in doc_bases(ctx, "1099-r") {
        let amt = ctx.get_money(&format!("{base}.box2a")).non_negative();
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner == "spouse" {
            if is_mfj {
                spouse_pension += amt;
            }
        } else {
            taxpayer_pension += amt;
        }
    }
    let tp_excl = taxpayer_pension.min(cap_per_person);
    let sp_excl = spouse_pension.min(cap_per_person);
    (tp_excl + sp_excl).round_dollars()
}

fn count_qualifying_children(ctx: &EvalContext) -> i64 {
    let is_mfj = filing_status(ctx) == "mfj";
    if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (is_mfj && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
    {
        return 0;
    }

    let mut count = 0i64;
    for (id, _) in ctx.query("us.person.*.relationship") {
        let prefix = id.trim_end_matches("relationship");
        let s = |f: &str| ctx.get_str(&format!("{prefix}{f}"));
        let b = |f: &str| ctx.get_bool(&format!("{prefix}{f}"));
        let n = |f: &str| ctx.get_integer(&format!("{prefix}{f}"));

        let child_rel = matches!(
            s("relationship"),
            Some(
                "son"
                    | "daughter"
                    | "stepchild"
                    | "stepson"
                    | "stepdaughter"
                    | "foster_child"
                    | "brother"
                    | "sister"
                    | "half_sibling"
                    | "step_sibling"
                    | "grandchild"
                    | "niece"
                    | "nephew"
            )
        );
        if !child_rel {
            continue;
        }

        let citizen = matches!(
            s("citizenship"),
            Some("us_citizen" | "us_national" | "us_resident_alien" | "canada_mexico_resident")
        );
        let joint = !b("files_joint_return") || b("joint_return_filed_only_for_refund");
        let Some(dob) = ctx.get_date(&format!("{prefix}dob")) else {
            continue;
        };
        let age = dob.age_on(2026, 12, 31);
        let younger = ctx.get_date("us.taxpayer.dob").is_some_and(|d| dob > d)
            || (is_mfj && ctx.get_date("us.spouse.dob").is_some_and(|d| dob > d));
        let age_test = b("is_permanently_totally_disabled")
            || (younger && (age < 19 || (age < 24 && b("is_full_time_student"))));

        let residency = if let Some(val) = ctx
            .get(&format!("{prefix}lived_with_taxpayer_more_than_half_year"))
            .as_bool()
        {
            val
        } else if b("residency_birth_death_exception_confirmed") {
            true
        } else {
            n("months_lived_with_taxpayer") > 6
        };

        if citizen && joint && age_test && residency && !b("provided_over_half_own_support") {
            count += 1;
        }
    }
    count
}

fn sum_kentucky_local_withholding(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for (id, value) in ctx.query("us.w2.*.box19") {
        let Some(prefix) = id.strip_suffix(".box19") else {
            continue;
        };
        if ctx
            .get_str(&format!("{prefix}.box15"))
            .is_some_and(|st| st.trim().eq_ignore_ascii_case("KY"))
        {
            total += value.as_money().unwrap_or(Money::ZERO);
        }
    }
    total
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("ky.residency").map(str::trim) {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYear,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYear | Self::Nonresident)
    }
}

fn has_any_w2_state_code(ctx: &EvalContext) -> bool {
    ctx.query("us.w2.*.box15")
        .into_iter()
        .any(|(_, val)| val.as_str().is_some_and(|s| !s.trim().is_empty()))
}

struct OstcEligibility {
    nonresident: bool,
    local_or_foreign_flag: bool,
    foreign_code: bool,
    no_tax_jurisdiction: bool,
    reciprocal_wage: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("ky.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let nonresident = Residency::from_ctx(ctx) == Residency::Nonresident;
        let local_or_foreign_flag = ctx.get_bool("ky.ostc.is_local_or_foreign");
        // KRS 141.070(3) allows other U.S. states, D.C., Puerto Rico, and U.S. territories/possessions,
        // while excluding foreign countries and local/city occupational taxes.
        let foreign_code = other_upper == "FOREIGN";
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "KY"
        );
        let reciprocal_wage = !other_state.is_empty()
            && is_wage_reciprocal("ky", &other_state)
            && !ctx.get_bool("ky.ostc.non_wage_income");
        Self {
            nonresident,
            local_or_foreign_flag,
            foreign_code,
            no_tax_jurisdiction,
            reciprocal_wage,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.nonresident
            || self.local_or_foreign_flag
            || self.foreign_code
            || self.no_tax_jurisdiction
            || self.reciprocal_wage
    }
}

fn is_triggered_unsupported(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
    }
}

/// Kentucky TY2026 [`StateModule`] (`Form 740` & `Form 740-NP`).
#[derive(Debug, Clone, Default)]
pub struct Kentucky2026;

impl StateModule for Kentucky2026 {
    fn state_code(&self) -> &str {
        "ky"
    }

    fn display_name(&self) -> &str {
        "Kentucky"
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
        Some("ky.f740")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ky.f740",
                "Form 740 — Kentucky Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "ky.f740np",
                "Form 740-NP — Kentucky Individual Income Tax Return Nonresident or Part-Year Resident",
            ),
            StateFormMeta::new(
                "ky.f740npr",
                "Form 740-NP-R — Kentucky Income Tax Return Nonresident — Reciprocal State",
            ),
            StateFormMeta::new(
                "ky.schm",
                "Schedule M — Kentucky Federal Adjusted Gross Income Modifications",
            ),
            StateFormMeta::new("ky.schp", "Schedule P — Kentucky Pension Income Exclusion"),
            StateFormMeta::new("ky.schitc", "Schedule ITC — Individual Tax Credits"),
            StateFormMeta::new(
                "ky.sch_itc",
                "Schedule ITC Section A / Worksheet A — Credit for Taxes Paid to Other State",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ky.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ky.summary.refund_or_owed".to_string()),
            agi_line: Some("ky.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form 740 / Schedule M / Schedule ITC release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ky.f740.l36")
            .as_money()
            .unwrap_or(Money::ZERO);
        // ky-dor.f740-instructions.2025 pp.10, 14, 16 carried pending 2026 Form 740 release.
        let mailing_address = if due > Money::ZERO {
            vec![
                "Kentucky Department of Revenue".into(),
                "Frankfort, KY 40619-0008".into(),
            ]
        } else {
            vec![
                "Kentucky Department of Revenue".into(),
                "Frankfort, KY 40618-0006".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form 740 PDF export is disabled pending final 2026 Kentucky DOR forms."
                .into(),
            "Enclose Schedule KW-2 if claiming Kentucky income tax withholding (retain W-2/1099)."
                .into(),
            "Mailing addresses carried from ky-dor.f740-instructions.2025 pending 2026 Form 740."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Include check or money order payable to \"Kentucky State Treasurer\".".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();
        let flat_over = p.flat_tax.over;
        let rate = p.flat_tax.rate;
        let rate_cite = p.flat_tax.source.clone();
        let std_ded = p.standard_deduction.amount_per_column;
        let std_ded_cite = p.standard_deduction.source.clone();
        let pension_cap = p.modifications.pension_exclusion_per_taxpayer;
        let ptc = p.personal_tax_credits.clone();
        let fstc_bound = p.family_size_tax_credit.conservative_mgi_upper_bound;
        let fstc_cite = p.family_size_tax_credit.source.clone();
        let local_cite = p.local_tax.source.clone();

        graph.register_batch(|g| {
            // Line 5: Federal AGI (HB 757 § 6 Dec. 31, 2025 IRC reference date)
            money_node(
                g,
                "ky.f740.l5",
                "Federal Adjusted Gross Income",
                "us.f1040.l11b if present, else us.f1040.l11a",
                F740_CITE,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| {
                    let agi = if !ctx.get("us.f1040.l11b").is_absent() {
                        ctx.get_money("us.f1040.l11b")
                    } else {
                        ctx.get_money("us.f1040.l11a")
                    };
                    agi.round_dollars()
                },
            )?;

            // Schedule M Additions
            money_node(
                g,
                "ky.schm.l1",
                "Other states' municipal bond interest",
                "ky.oos_muni_interest",
                SCHM_CITE,
                &["ky.oos_muni_interest"],
                |ctx| {
                    ctx.get_money("ky.oos_muni_interest")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ky.schm.l6",
                "Total Additions",
                "ky.schm.l1",
                SCHM_CITE,
                &["ky.schm.l1"],
                |ctx| ctx.get_money("ky.schm.l1"),
            )?;

            money_node(
                g,
                "ky.f740.l6",
                "Additions from Schedule M",
                "ky.schm.l6",
                F740_CITE,
                &["ky.schm.l6"],
                |ctx| ctx.get_money("ky.schm.l6"),
            )?;

            money_node(
                g,
                "ky.f740.l7",
                "Federal AGI plus additions",
                "ky.f740.l5 + ky.f740.l6",
                F740_CITE,
                &["ky.f740.l5", "ky.f740.l6"],
                |ctx| ctx.get_money("ky.f740.l5") + ctx.get_money("ky.f740.l6"),
            )?;

            // Schedule M Subtractions
            money_node(
                g,
                "ky.schm.l7",
                "State income tax refund",
                "us.sch1.l1",
                SCHM_CITE,
                &["us.sch1.l1"],
                |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "ky.schm.l8",
                "U.S. government bond interest",
                "sum(us.1099-int.*.box3) net of us.schb.l3",
                SCHM_CITE,
                &["us.1099-int.*.box3", "us.schb.l3"],
                |ctx| {
                    (ctx.sum_money("us.1099-int.*.box3") - ctx.get_money("us.schb.l3"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ky.schm.l9",
                "Pension Income Exclusion",
                "Per-spouse min(taxable_retirement_income, $31,110)",
                SCHM_CITE,
                &["us.filing_status", "ky.filing_status", "us.1099-r.*.**"],
                move |ctx| compute_pension_exclusion(ctx, pension_cap),
            )?;

            money_node(
                g,
                "ky.schm.l10",
                "Social Security and RRB Tier 1 benefits",
                "us.f1040.l6b",
                SCHM_CITE,
                &["us.f1040.l6b"],
                |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "ky.schm.l17",
                "Total Subtractions",
                "ky.schm.l7 + ky.schm.l8 + ky.schm.l9 + ky.schm.l10",
                SCHM_CITE,
                &["ky.schm.l7", "ky.schm.l8", "ky.schm.l9", "ky.schm.l10"],
                |ctx| {
                    ctx.get_money("ky.schm.l7")
                        + ctx.get_money("ky.schm.l8")
                        + ctx.get_money("ky.schm.l9")
                        + ctx.get_money("ky.schm.l10")
                },
            )?;

            money_node(
                g,
                "ky.f740.l8",
                "Subtractions from Schedule M",
                "ky.schm.l17",
                F740_CITE,
                &["ky.schm.l17"],
                |ctx| ctx.get_money("ky.schm.l17"),
            )?;

            // Form 740-NP Part-Year / Nonresident KY AGI & Line 7 Percentage
            let mut ky_agi_deps = vec![
                "ky.residency",
                "ky.f740.l7",
                "ky.f740.l8",
                "ky.nr.domicile_state",
                "ky.nr.more_than_183_days",
                "ky.f740np.ky_wages",
                "ky.f740np.ky_other_income",
                "us.f1040.l1z",
            ];
            ky_agi_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "ky.f740np.ky_agi",
                "Kentucky Adjusted Gross Income (Form 740-NP Line 9 / Sec B)",
                "Full-year: ky.f740.l7 - ky.f740.l8; PY/NR: round_dollars(effective_ky_wages + ky.f740np.ky_other_income) with 7-state reciprocity exemption",
                F740NP_CITE,
                &ky_agi_deps,
                |ctx| {
                    let residency = Residency::from_ctx(ctx);
                    if !residency.is_py_or_nr() {
                        return (ctx.get_money("ky.f740.l7") - ctx.get_money("ky.f740.l8"))
                            .round_dollars();
                    }
                    let effective_ky_wages = if !ctx.get("ky.f740np.ky_wages").is_absent() {
                        ctx.get_money("ky.f740np.ky_wages").non_negative()
                    } else {
                        match residency {
                            Residency::FullYear => Money::ZERO,
                            Residency::Nonresident => {
                                let domicile =
                                    ctx.get_str("ky.nr.domicile_state").unwrap_or("").trim();
                                let reciprocal = is_wage_reciprocal("ky", domicile)
                                    && !ctx.get_bool("ky.nr.more_than_183_days");
                                if reciprocal {
                                    Money::ZERO
                                } else {
                                    sum_state_w2_wages(ctx, "KY").non_negative()
                                }
                            }
                            Residency::PartYear => {
                                if has_any_w2_state_code(ctx) {
                                    sum_state_w2_wages(ctx, "KY").non_negative()
                                } else {
                                    ctx.get_money("us.f1040.l1z").non_negative()
                                }
                            }
                        }
                    };
                    (effective_ky_wages + ctx.get_money("ky.f740np.ky_other_income")).round_dollars()
                },
            )?;

            node(
                g,
                "ky.f740np.pct",
                "Percentage of KY AGI to Federal AGI (Form 740-NP Line 7)",
                "For PY/NR: 0.0000 if ky_agi <= 0, 1.0000 if ky_agi >= us_agi (or us_agi <= 0 < ky_agi), else round_4(ky_agi / us_agi); 1.0000 for FY",
                F740NP_CITE,
                &["ky.residency", "ky.f740np.ky_agi", "ky.f740.l5"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ONE);
                    }
                    let ky_agi = ctx.get_money("ky.f740np.ky_agi");
                    if ky_agi <= Money::ZERO {
                        return Value::Rate(Rate::ZERO);
                    }
                    let us_agi = ctx.get_money("ky.f740.l5");
                    if us_agi <= Money::ZERO || ky_agi >= us_agi {
                        return Value::Rate(Rate::ONE);
                    }
                    Value::Rate(compute_apportionment_ratio(
                        ky_agi,
                        us_agi,
                        ApportionmentRatioConfig {
                            decimal_places: RATIO_DECIMAL_PLACES,
                            cap_at_one: true,
                        },
                    ))
                },
            )?;

            money_node(
                g,
                "ky.f740.l9",
                "Kentucky Adjusted Gross Income",
                "ky.f740np.ky_agi (full-year everywhere KY AGI or Form 740-NP Line 9 KY-source AGI)",
                F740_CITE,
                &["ky.f740np.ky_agi"],
                |ctx| ctx.get_money("ky.f740np.ky_agi"),
            )?;

            money_node(
                g,
                "ky.f740.l10",
                "Kentucky standard deduction",
                "$3,360 for TY2026 (unprorated for full-year, part-year, and nonresident)",
                std_ded_cite,
                &["ky.residency", "us.filing_status", "ky.f740.l9"],
                move |_ctx| std_ded,
            )?;

            money_node(
                g,
                "ky.f740.l11",
                "Kentucky Taxable Income",
                "max(0, ky.f740.l9 - ky.f740.l10)",
                F740_CITE,
                &["ky.f740.l9", "ky.f740.l10"],
                |ctx| (ctx.get_money("ky.f740.l9") - ctx.get_money("ky.f740.l10")).non_negative(),
            )?;

            money_node(
                g,
                "ky.f740.l12",
                "Tax Computation (3.5%)",
                "round_dollars(max(0, ky.f740.l11) * 3.5%)",
                rate_cite,
                &["ky.f740.l11"],
                move |ctx| {
                    let taxable = (ctx.get_money("ky.f740.l11") - flat_over).non_negative();
                    eval_flat_tax(taxable, rate).round_dollars()
                },
            )?;

            money_node(
                g,
                "ky.f740.l13",
                "Lump-sum / farm income averaging tax",
                "$0 in Tier 1/2",
                F740_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ky.f740.l14",
                "Total before credits",
                "ky.f740.l12 + ky.f740.l13",
                F740_CITE,
                &["ky.f740.l12", "ky.f740.l13"],
                |ctx| ctx.get_money("ky.f740.l12") + ctx.get_money("ky.f740.l13"),
            )?;

            // Schedule ITC Section A Worksheet A — Credit for Taxes Paid to Other State
            money_node(
                g,
                "ky.ostc.ws.l1",
                "KY taxable income (Schedule ITC Worksheet A Line 1)",
                "ky.f740.l11",
                SCH_ITC_A_CITE,
                &["ky.f740.l11"],
                |ctx| ctx.get_money("ky.f740.l11").non_negative(),
            )?;

            money_node(
                g,
                "ky.ostc.ws.l4",
                "Qualifying income taxed by other state (Schedule ITC Worksheet A Line 4)",
                "Eligible min(max(0, ky.ostc.qualifying_income), ky.ostc.ws.l1); $0 if NR, no-tax/foreign/local, or reciprocal wage without non_wage_income",
                SCH_ITC_A_CITE,
                &[
                    "ky.residency",
                    "ky.other_state_credit_claimed",
                    "ky.ostc.other_state",
                    "ky.ostc.non_wage_income",
                    "ky.ostc.is_local_or_foreign",
                    "ky.ostc.qualifying_income",
                    "ky.ostc.ws.l1",
                ],
                |ctx| {
                    if !ctx.get_bool("ky.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("ky.ostc.qualifying_income")
                        .non_negative()
                        .min(ctx.get_money("ky.ostc.ws.l1"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ky.ostc.ws.l7",
                "KY taxable income if other state's income is ignored (Worksheet A Line 7)",
                "max(0, ky.ostc.ws.l1 - ky.ostc.ws.l4)",
                SCH_ITC_A_CITE,
                &["ky.ostc.ws.l1", "ky.ostc.ws.l4"],
                |ctx| {
                    (ctx.get_money("ky.ostc.ws.l1") - ctx.get_money("ky.ostc.ws.l4")).non_negative()
                },
            )?;

            money_node(
                g,
                "ky.ostc.ws.l8",
                "KY tax without other state's income (Worksheet A Line 8)",
                "round_dollars(ky.ostc.ws.l7 * 3.5%)",
                SCH_ITC_A_CITE,
                &["ky.ostc.ws.l7"],
                move |ctx| {
                    let taxable = (ctx.get_money("ky.ostc.ws.l7") - flat_over).non_negative();
                    eval_flat_tax(taxable, rate).round_dollars()
                },
            )?;

            money_node(
                g,
                "ky.ostc.ws.l9",
                "KY tax with other state's income (Worksheet A Line 9)",
                "ky.f740.l12",
                SCH_ITC_A_CITE,
                &["ky.f740.l12"],
                |ctx| ctx.get_money("ky.f740.l12"),
            )?;

            money_node(
                g,
                "ky.ostc.ws.l10",
                "KY tax savings from excluding other state's income (Worksheet A Line 10)",
                "max(0, ky.ostc.ws.l9 - ky.ostc.ws.l8)",
                SCH_ITC_A_CITE,
                &["ky.ostc.ws.l9", "ky.ostc.ws.l8"],
                |ctx| {
                    (ctx.get_money("ky.ostc.ws.l9") - ctx.get_money("ky.ostc.ws.l8")).non_negative()
                },
            )?;

            money_node(
                g,
                "ky.ostc.ws.l12",
                "Credit for taxes paid to other state (Worksheet A Line 12)",
                "min(ky.ostc.ws.l10, max(0, ky.ostc.tax_paid)); $0 with Error if nonresident, reciprocal wage, foreign/local, or no-tax state",
                SCH_ITC_A_CITE,
                &[
                    "ky.residency",
                    "ky.other_state_credit_claimed",
                    "ky.ostc.other_state",
                    "ky.ostc.non_wage_income",
                    "ky.ostc.is_local_or_foreign",
                    "ky.ostc.ws.l10",
                    "ky.ostc.tax_paid",
                ],
                |ctx| {
                    if !ctx.get_bool("ky.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.nonresident {
                        ctx.emit_error(
                            "Kentucky Schedule ITC Worksheet A credit for taxes paid to another state is available only to full-year and part-year residents, not nonresidents",
                            vec![
                                "ky.other_state_credit_claimed".into(),
                                "ky.residency".into(),
                            ],
                            Some(SCH_ITC_A_CITE.into()),
                        );
                        return Money::ZERO;
                    }
                    if elig.local_or_foreign_flag || elig.foreign_code {
                        let mut ids = vec!["ky.other_state_credit_claimed".into()];
                        if elig.local_or_foreign_flag {
                            ids.push("ky.ostc.is_local_or_foreign".into());
                        }
                        if elig.foreign_code {
                            ids.push("ky.ostc.other_state".into());
                        }
                        ctx.emit_error(
                            "Kentucky Schedule ITC Worksheet A (KRS 141.070(3)) applies only to income taxes paid to another U.S. state, D.C., Puerto Rico, or U.S. territory, not foreign countries or local/city occupational taxes",
                            ids,
                            Some(SCH_ITC_A_CITE.into()),
                        );
                    }
                    if elig.no_tax_jurisdiction {
                        ctx.emit_error(
                            format!(
                                "Kentucky Schedule ITC Worksheet A does not allow a credit for {} because it does not impose a qualifying individual income tax",
                                elig.other_state
                            ),
                            vec![
                                "ky.ostc.other_state".into(),
                                "ky.other_state_credit_claimed".into(),
                            ],
                            Some(SCH_ITC_A_CITE.into()),
                        );
                    }
                    if elig.reciprocal_wage {
                        ctx.emit_error(
                            format!(
                                "Kentucky has an interstate wage reciprocity agreement with {} (IL, IN, MI, OH, VA, WI, WV); Schedule ITC Worksheet A is disallowed for wage income unless ky.ostc.non_wage_income is true",
                                elig.other_state
                            ),
                            vec![
                                "ky.ostc.other_state".into(),
                                "ky.other_state_credit_claimed".into(),
                            ],
                            Some(SCH_ITC_A_CITE.into()),
                        );
                    }
                    if elig.is_blocked() {
                        return Money::ZERO;
                    }
                    ctx.get_money("ky.ostc.ws.l10")
                        .min(ctx.get_money("ky.ostc.tax_paid").non_negative())
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ky.f740.l15",
                "Schedule ITC Section A credits",
                "ky.ostc.ws.l12",
                SCH_ITC_A_CITE,
                &["ky.ostc.ws.l12"],
                |ctx| ctx.get_money("ky.ostc.ws.l12"),
            )?;

            money_node(
                g,
                "ky.f740.l16",
                "Balance after Section A credits",
                "max(0, ky.f740.l14 - ky.f740.l15)",
                F740_CITE,
                &["ky.f740.l14", "ky.f740.l15"],
                |ctx| (ctx.get_money("ky.f740.l14") - ctx.get_money("ky.f740.l15")).non_negative(),
            )?;

            // Schedule ITC Section B Personal Tax Credits
            money_node(
                g,
                "ky.f740.l17",
                "Personal tax credits (Schedule ITC Section B)",
                "Resident: $40 age 65+ + $40 blind + $20 KY National Guard per spouse (capped at $100/$200); PY/NR: round_dollars(base_ptc * ky.f740np.pct)",
                SCH_ITC_B_CITE,
                &[
                    "ky.residency",
                    "ky.f740np.pct",
                    "us.filing_status",
                    "ky.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.is_blind",
                    "us.spouse.is_blind",
                    "ky.taxpayer.ky_national_guard",
                    "ky.spouse.ky_national_guard",
                ],
                move |ctx| {
                    let tp = (if is_age_65_by_year_end(ctx, "taxpayer") {
                        ptc.age_65_plus
                    } else {
                        Money::ZERO
                    } + if ctx.get_bool("us.taxpayer.is_blind") {
                        ptc.blind
                    } else {
                        Money::ZERO
                    } + if ctx.get_bool("ky.taxpayer.ky_national_guard") {
                        ptc.ky_national_guard
                    } else {
                        Money::ZERO
                    })
                    .min(ptc.per_person_cap);

                    let is_mfj = filing_status(ctx) == "mfj";
                    let sp = if is_mfj {
                        (if is_age_65_by_year_end(ctx, "spouse") {
                            ptc.age_65_plus
                        } else {
                            Money::ZERO
                        } + if ctx.get_bool("us.spouse.is_blind") {
                            ptc.blind
                        } else {
                            Money::ZERO
                        } + if ctx.get_bool("ky.spouse.ky_national_guard") {
                            ptc.ky_national_guard
                        } else {
                            Money::ZERO
                        })
                        .min(ptc.per_person_cap)
                    } else {
                        Money::ZERO
                    };

                    let total = ptc.base_personal_credit + tp + sp;
                    let base_ptc = if is_mfj {
                        total.min(ptc.mfj_cap)
                    } else {
                        total.min(ptc.per_person_cap)
                    };

                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        let pct = ctx.get_rate("ky.f740np.pct").unwrap_or(Rate::ZERO);
                        prorate_by_ratio(base_ptc, pct, true)
                    } else {
                        base_ptc
                    }
                },
            )?;

            money_node(
                g,
                "ky.f740.l18",
                "Tax after personal credits",
                "max(0, ky.f740.l16 - ky.f740.l17)",
                F740_CITE,
                &["ky.f740.l16", "ky.f740.l17"],
                |ctx| (ctx.get_money("ky.f740.l16") - ctx.get_money("ky.f740.l17")).non_negative(),
            )?;

            money_node(
                g,
                "ky.f740.l19",
                "Combined line 18 tax",
                "ky.f740.l18",
                F740_CITE,
                &["ky.f740.l18"],
                |ctx| ctx.get_money("ky.f740.l18"),
            )?;

            // Schedule ITC Section C Family Size Tax Credit
            node(
                g,
                "ky.f740.l20",
                "Family Size",
                "1 (single/hoh/qss/mfs) or 2 (mfj) + qualifying children under IRC § 152(c), capped at 4",
                SCH_ITC_C_CITE.to_string(),
                &[
                    "us.filing_status",
                    "ky.filing_status",
                    "us.taxpayer.can_be_claimed_as_dependent",
                    "us.spouse.can_be_claimed_as_dependent",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.person.*.**",
                ],
                |ctx| {
                    let adults = if filing_status(ctx) == "mfj" { 2 } else { 1 };
                    let kids = count_qualifying_children(ctx);
                    Value::Integer((adults + kids).clamp(1, 4))
                },
            )?;

            money_node(
                g,
                "ky.f740.l21",
                "Family Size Tax Credit",
                "$0 when ky.f740.l19 == $0 or MGI > $45,000 (Unsupported ky.family_size_credit otherwise pending 2026 Schedule ITC table)",
                fstc_cite.clone(),
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ky.f740.l22",
                "Tax after Family Size Credit",
                "max(0, ky.f740.l19 - ky.f740.l21)",
                F740_CITE,
                &["ky.f740.l19", "ky.f740.l21"],
                |ctx| (ctx.get_money("ky.f740.l19") - ctx.get_money("ky.f740.l21")).non_negative(),
            )?;

            money_node(
                g,
                "ky.f740.l23",
                "Education Tuition Tax Credit",
                "$0 in Tier 1",
                F740_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ky.f740.l24",
                "Child and Dependent Care Credit",
                "$0 in Tier 1",
                F740_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ky.f740.l26",
                "Income Tax Liability",
                "max(0, ky.f740.l22 - ky.f740.l23 - ky.f740.l24)",
                F740_CITE,
                &["ky.f740.l22", "ky.f740.l23", "ky.f740.l24"],
                |ctx| {
                    (ctx.get_money("ky.f740.l22")
                        - ctx.get_money("ky.f740.l23")
                        - ctx.get_money("ky.f740.l24"))
                    .non_negative()
                },
            )?;

            money_node(
                g,
                "ky.f740.l27",
                "Kentucky Use Tax",
                "$0 in Tier 1",
                F740_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ky.f740.l28",
                "Total Tax Liability",
                "ky.f740.l26 + ky.f740.l27",
                F740_CITE,
                &["ky.f740.l26", "ky.f740.l27"],
                |ctx| ctx.get_money("ky.f740.l26") + ctx.get_money("ky.f740.l27"),
            )?;

            money_node(
                g,
                "ky.f740.l30",
                "Total tax due before payments",
                "ky.f740.l28",
                F740_CITE,
                &["ky.f740.l28"],
                |ctx| ctx.get_money("ky.f740.l28"),
            )?;

            // Payments & Balance
            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "ky.f740.l31a",
                "Kentucky income tax withheld",
                "sum of W-2 box 17 and 1099/W-2G KY state withholding (excludes local box 19)",
                F740_PMT_CITE,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "KY") + sum_state_1099_withholding(ctx, "KY"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ky.f740.l31b",
                "Estimated tax and extension payments",
                "ky.estimated_payments",
                F740_PMT_CITE,
                &["ky.estimated_payments"],
                |ctx| {
                    ctx.get_money("ky.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ky.f740.l32",
                "Total payments and refundable credits",
                "ky.f740.l31a + ky.f740.l31b",
                F740_PMT_CITE,
                &["ky.f740.l31a", "ky.f740.l31b"],
                |ctx| ctx.get_money("ky.f740.l31a") + ctx.get_money("ky.f740.l31b"),
            )?;

            money_node(
                g,
                "ky.f740.l33",
                "Additional tax due",
                "max(0, ky.f740.l30 - ky.f740.l32)",
                F740_PMT_CITE,
                &["ky.f740.l30", "ky.f740.l32"],
                |ctx| {
                    (ctx.get_money("ky.f740.l30") - ctx.get_money("ky.f740.l32")).non_negative()
                },
            )?;

            money_node(
                g,
                "ky.f740.l36",
                "Amount You Owe",
                "ky.f740.l33",
                F740_PMT_CITE,
                &["ky.f740.l33"],
                |ctx| ctx.get_money("ky.f740.l33"),
            )?;

            money_node(
                g,
                "ky.f740.l37",
                "Amount Overpaid",
                "max(0, ky.f740.l32 - ky.f740.l30)",
                F740_PMT_CITE,
                &["ky.f740.l32", "ky.f740.l30"],
                |ctx| {
                    (ctx.get_money("ky.f740.l32") - ctx.get_money("ky.f740.l30")).non_negative()
                },
            )?;

            money_node(
                g,
                "ky.f740.l41",
                "Refund",
                "ky.f740.l37",
                F740_PMT_CITE,
                &["ky.f740.l37"],
                |ctx| ctx.get_money("ky.f740.l37"),
            )?;

            // Summary nodes
            money_node(
                g,
                "ky.summary.agi",
                "Kentucky AGI",
                "ky.f740.l9",
                F740_CITE,
                &["ky.f740.l9"],
                |ctx| ctx.get_money("ky.f740.l9"),
            )?;

            money_node(
                g,
                "ky.summary.taxable_income",
                "Kentucky taxable income",
                "max(0, ky.f740.l11)",
                F740_CITE,
                &["ky.f740.l11"],
                |ctx| ctx.get_money("ky.f740.l11").non_negative(),
            )?;

            money_node(
                g,
                "ky.summary.total_tax",
                "Kentucky total tax liability",
                "ky.f740.l28",
                F740_CITE,
                &["ky.f740.l28"],
                |ctx| ctx.get_money("ky.f740.l28"),
            )?;

            money_node(
                g,
                "ky.summary.refund_or_owed",
                "Kentucky refund or amount owed",
                "ky.f740.l32 - ky.f740.l30",
                F740_PMT_CITE,
                &["ky.f740.l32", "ky.f740.l30"],
                |ctx| ctx.get_money("ky.f740.l32") - ctx.get_money("ky.f740.l30"),
            )?;

            // Scope gate
            node(
                g,
                "ky.scope",
                "Kentucky Tier 2 scope validation",
                "Validates residency values, Family Size Credit MGI boundary ($45,000), local occupational tax, itemized deductions, and unsupported flags",
                F740_CITE,
                &[
                    "ky.residency",
                    "ky.filing_status",
                    "ky.local_tax_applicable",
                    "ky.itemizes_deductions",
                    "ky.itemized.*",
                    "ky.pre1998_gov_pension",
                    "ky.tier2_rrb",
                    "ky.schm.other_additions",
                    "ky.hb757_decoupling",
                    "ky.unsupported.*",
                    "us.w2.*.box15",
                    "us.w2.*.box19",
                    "ky.f740.l19",
                    "ky.f740.l5",
                    "ky.schm.l1",
                    "ky.f740.l9",
                ],
                move |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("ky.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res.trim(),
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            "Unrecognized Kentucky residency status (expected full_year_resident, part_year_resident, or nonresident)",
                            vec!["ky.residency".to_string()],
                            Some(F740NP_CITE.to_string()),
                        );
                        in_scope = false;
                    }

                    if matches!(ctx.get_str("ky.filing_status"), Some("combined" | "status2")) {
                        ctx.emit_unsupported(
                            "Kentucky Status 2 Married Filing Separately on Combined Return dual-column optimization is outside Tier 1/2 scope",
                            vec!["ky.status2_combined".to_string()],
                            Some(F740_CITE.to_string()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ky.local_tax_applicable")
                        || sum_kentucky_local_withholding(ctx) > Money::ZERO
                    {
                        ctx.emit_unsupported(
                            "Kentucky local occupational/license taxes are outside Tier 1/2 scope",
                            vec!["ky.local_tax".to_string()],
                            Some(local_cite.clone()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ky.itemizes_deductions")
                        || ctx
                            .query("ky.itemized.*")
                            .into_iter()
                            .any(|(_, val)| is_triggered_unsupported(val))
                    {
                        ctx.emit_unsupported(
                            "Kentucky Schedule A itemized deductions are outside Tier 1/2 scope",
                            vec!["ky.itemized_deductions".to_string()],
                            Some(F740_CITE.to_string()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ky.pre1998_gov_pension") || ctx.get_bool("ky.tier2_rrb") {
                        ctx.emit_unsupported(
                            "Kentucky Schedule P pre-1998 government pension exemption and Tier 2 RRB exclusion are outside Tier 1/2 scope",
                            vec!["ky.schedule_p".to_string()],
                            Some(SCHM_CITE.to_string()),
                        );
                        in_scope = false;
                    }

                    if !ctx.get_money("ky.schm.other_additions").is_zero() {
                        ctx.emit_unsupported(
                            "Other Kentucky Schedule M additions are outside Tier 1/2 scope",
                            vec!["ky.schm.other_additions".to_string()],
                            Some(SCHM_CITE.to_string()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ky.hb757_decoupling") {
                        ctx.emit_unsupported(
                            "Kentucky HB 757 business/depreciation/§ 174A/§ 181/§ 139L decoupling adjustments are outside Tier 1/2 scope",
                            vec!["ky.hb757_decoupling".to_string()],
                            Some(SCHM_CITE.to_string()),
                        );
                        in_scope = false;
                    }

                    let tax_l19 = ctx.get_money("ky.f740.l19");
                    let mgi = (ctx.get_money("ky.f740.l5").non_negative()
                        + ctx.get_money("ky.schm.l1"))
                    .max(ctx.get_money("ky.f740.l9").non_negative());
                    if tax_l19 > Money::ZERO && mgi <= fstc_bound {
                        ctx.emit_unsupported(
                            "Kentucky Schedule ITC Section C Family Size Tax Credit (MGI <= $45,000 with positive tax) is outside TY2026 Tier 1/2 scope pending publication of the 2026 HHS FPL-rounded Schedule ITC table",
                            vec!["ky.family_size_credit".to_string()],
                            Some(fstc_cite.clone()),
                        );
                        in_scope = false;
                    }

                    for (key, val) in ctx.query("ky.unsupported.*") {
                        if is_triggered_unsupported(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Kentucky Tier 1/2 scope"),
                                vec![key.to_string()],
                                Some(F740_CITE.to_string()),
                            );
                            in_scope = false;
                        }
                    }

                    Value::Bool(in_scope)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ky", "Kentucky", F740_CITE, true);
        register_tier2_ostc_interview(registry, "ky", "Kentucky", SCH_ITC_A_CITE);

        fn is_nonresident(g: &Graph) -> bool {
            g.get_value("ky.residency").as_str() == Some("nonresident")
        }
        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("ky.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ky.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "ky.nr.domicile_state",
                QuestionKind::Text,
                "ky",
                "Nonresident domicile state (two-letter USPS code)",
            )
            .with_topic("state_nonresident")
            .with_help("Nonresidents domiciled in reciprocal states (IL, IN, MI, OH, VA, WI, WV) are exempt from Kentucky tax on KY W-2 wages (Form 740-NP-R) unless physically present in KY > 183 days.")
            .with_condition(is_nonresident)
            .with_citation(F740NPR_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ky.nr.more_than_183_days",
                QuestionKind::Bool,
                "ky",
                "Physically present in Kentucky for more than 183 days in 2026",
            )
            .with_topic("state_nonresident")
            .with_help("Check if you maintained a place of abode or were present in Kentucky > 183 days; reciprocal wage exemption does not apply.")
            .with_condition(is_nonresident)
            .with_citation(F740NP_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ky.f740np.ky_wages",
                QuestionKind::Money,
                "ky",
                "Kentucky-sourced W-2 wages override (Form 740-NP Sec B Line 1 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Kentucky-sourced W-2 wages (e.g., VA non-daily commuter or OH 20%+ S-corp shareholder exception). Defaults to $0 for reciprocal nonresidents, else KY W-2 wages.")
            .with_condition(is_pynr)
            .with_citation(F740NP_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ky.f740np.ky_other_income",
                QuestionKind::Money,
                "ky",
                "Kentucky-sourced non-wage income net of adjustments (Form 740-NP Sec B Lines 2-31 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Kentucky-sourced interest, dividends, capital gains, business/rental income net of KY-sourced federal/KY adjustments and Section B modifications (signed).")
            .with_condition(is_pynr)
            .with_citation(F740NP_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ky.ostc.non_wage_income",
                QuestionKind::Bool,
                "ky",
                "Other-state income from reciprocal state is non-wage income (business/rental/gambling)",
            )
            .with_topic("state_credits")
            .with_help("Required to claim Schedule ITC Worksheet A for non-wage income taxed by a reciprocal state (IL, IN, MI, OH, VA, WI, WV); employee wages in those states are barred.")
            .with_condition(is_ostc_claimed)
            .with_citation(SCH_ITC_A_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ky.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "ky",
                "Tax was paid to a foreign country or local/city occupational tax",
            )
            .with_topic("state_credits")
            .with_help("KRS 141.070(3) allows Schedule ITC Worksheet A only for income taxes paid to another U.S. state, D.C., Puerto Rico, or U.S. territory, not foreign countries or local/city taxes.")
            .with_condition(is_ostc_claimed)
            .with_citation(SCH_ITC_A_CITE),
        );

        for (fact, kind, label, cite) in [
            (
                "ky.oos_muni_interest",
                QuestionKind::Money,
                "Interest on municipal bonds issued by other states",
                SCHM_CITE,
            ),
            (
                "ky.filing_status",
                QuestionKind::Text,
                "Optional Kentucky filing status override (leave blank to match federal)",
                F740_CITE,
            ),
            (
                "ky.taxpayer.ky_national_guard",
                QuestionKind::Bool,
                "Taxpayer was a member of the Kentucky National Guard on Dec. 31, 2026",
                SCH_ITC_B_CITE,
            ),
            (
                "ky.spouse.ky_national_guard",
                QuestionKind::Bool,
                "Spouse was a member of the Kentucky National Guard on Dec. 31, 2026",
                SCH_ITC_B_CITE,
            ),
            (
                "ky.itemizes_deductions",
                QuestionKind::Bool,
                "Elect Kentucky Schedule A itemized deductions instead of $3,360 standard deduction",
                STD_DED_CITE,
            ),
            (
                "ky.itemized.mortgage_interest",
                QuestionKind::Money,
                "Kentucky Schedule A qualified home mortgage interest",
                STD_DED_CITE,
            ),
            (
                "ky.itemized.property_taxes",
                QuestionKind::Money,
                "Kentucky Schedule A property taxes",
                STD_DED_CITE,
            ),
            (
                "ky.itemized.charity",
                QuestionKind::Money,
                "Kentucky Schedule A charitable contributions",
                STD_DED_CITE,
            ),
            (
                "ky.pre1998_gov_pension",
                QuestionKind::Bool,
                "Pension includes federal/KY government service credits earned before Jan. 1, 1998",
                SCHM_CITE,
            ),
            (
                "ky.tier2_rrb",
                QuestionKind::Bool,
                "Received taxable Tier 2 Railroad Retirement benefits",
                SCHM_CITE,
            ),
            (
                "ky.schm.other_additions",
                QuestionKind::Money,
                "Other Kentucky Schedule M additions to federal AGI",
                SCHM_CITE,
            ),
            (
                "ky.hb757_decoupling",
                QuestionKind::Bool,
                "Has Kentucky HB 757 business/depreciation/§ 174A/§ 181/§ 139L decoupling adjustments",
                SCHM_CITE,
            ),
        ] {
            registry
                .register_question(QuestionDef::new(fact, kind, "ky", label).with_citation(cite));
        }
    }
}

/// Builds the Kentucky TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Kentucky2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_ky_graph() -> Graph {
        crate::cached_fed_state_graph("ky", module().as_ref()).0
    }

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("ky", module().as_ref());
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
            let val = graph.get_value(line_id);
            if let Value::Integer(actual) = val {
                let expected_int: i64 = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad int {expected_str:?} for {line_id}: {e}"));
                assert_eq!(
                    *actual, expected_int,
                    "line {line_id} mismatch in {}",
                    scenario.meta.id
                );
            } else {
                let expected_money: Money = expected_str
                    .parse()
                    .unwrap_or_else(|e| panic!("bad money {expected_str:?} for {line_id}: {e}"));
                assert_eq!(
                    val.as_money(),
                    Some(expected_money),
                    "line {line_id} mismatch in {}",
                    scenario.meta.id
                );
            }
        }
    }

    #[test]
    fn params_load_and_verify_ty2026_updates() {
        let p = Params::load();
        assert_eq!(p.flat_tax.over, Money::ZERO);
        assert_eq!(p.flat_tax.rate, Rate::percent("3.5").unwrap());
        assert_eq!(
            p.standard_deduction.amount_per_column,
            Money::from_dollars(3_360)
        );
        assert_eq!(
            p.modifications.pension_exclusion_per_taxpayer,
            Money::from_dollars(31_110)
        );
        assert_eq!(
            p.family_size_tax_credit.conservative_mgi_upper_bound,
            Money::from_dollars(45_000)
        );
        assert!(!p.local_tax.tier1_supported);

        let bad = PARAMS_TOML.replace("amount_per_column", "std_ded");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixtures_tier1_and_tier2_all_pass() {
        for fixture in [
            include_str!("../../../fixtures/states/2026/ky/ky-zero-income.toml"),
            include_str!("../../../fixtures/states/2026/ky/ky-single-w2.toml"),
            include_str!("../../../fixtures/states/2026/ky/ky-investor-treasury-interest.toml"),
            include_str!("../../../fixtures/states/2026/ky/ky-senior-pension-exclusion.toml"),
            include_str!("../../../fixtures/states/2026/ky/ky-nonresident-zero-source.toml"),
            include_str!("../../../fixtures/states/2026/ky/ky-nonresident-reciprocity-oh.toml"),
            include_str!("../../../fixtures/states/2026/ky/ky-part-year-resident.toml"),
            include_str!("../../../fixtures/states/2026/ky/ky-resident-ostc-ny.toml"),
        ] {
            let (scenario, graph, diags) = run_fixture(fixture);
            assert!(
                !diags
                    .iter()
                    .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
                "unexpected error/unsupported in {}: {diags:?}",
                scenario.meta.id
            );
            assert_expected_lines(&scenario, &graph);
        }

        let (sc_unsup, gr_unsup, diags_unsup) = run_fixture(include_str!(
            "../../../fixtures/states/2026/ky/ky-family-size-unsupported.toml"
        ));
        assert_expected_lines(&sc_unsup, &gr_unsup);
        assert!(diags_unsup.iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ky.family_size_credit")
        }));
    }

    #[test]
    fn phase2_worked_examples_and_exact_rate_assertions() {
        // Worked Example 1: KY Nonresident (zero KY source, TX W-2 $100,000)
        let mut g1 = setup_ky_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("ky.residency", Value::Enum("nonresident".into()));
        g1.set_value("ky.nr.domicile_state", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(g1.get_value("ky.f740.l9").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ky.f740np.pct").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("ky.f740.l10").as_money(), Some(d(3_360)));
        assert_eq!(g1.get_value("ky.f740.l11").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ky.f740.l12").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("ky.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g1.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 2: KY Nonresident (OH Reciprocity Exemption, $60k KY W-2, $2,400 WH)
        let mut g2 = setup_ky_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("ky.residency", Value::Enum("nonresident".into()));
        g2.set_value("ky.nr.domicile_state", Value::Text("OH".into()));
        g2.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g2.set_value("us.w2.0.box15", Value::Text("KY".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g2.set_value("us.w2.0.box17", Value::Money(d(2_400)));
        assert_eq!(
            g2.get_value("ky.f740np.ky_agi").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(g2.get_value("ky.f740np.pct").as_rate(), Some(Rate::ZERO));
        assert_eq!(g2.get_value("ky.f740.l12").as_money(), Some(Money::ZERO));
        assert_eq!(
            g2.get_value("ky.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g2.get_value("ky.summary.refund_or_owed").as_money(),
            Some(d(2_400))
        );

        // Worked Example 3: KY Part-Year Resident ($40k KY + $60k TN)
        let mut g3 = setup_ky_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("ky.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.w2.0.box1", Value::Money(d(40_000)));
        g3.set_value("us.w2.0.box15", Value::Text("KY".into()));
        g3.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g3.set_value("us.w2.1.box1", Value::Money(d(60_000)));
        g3.set_value("us.w2.1.box15", Value::Text("TN".into()));
        g3.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        assert_eq!(g3.get_value("ky.f740.l9").as_money(), Some(d(40_000)));
        assert_eq!(
            g3.get_value("ky.f740np.pct").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g3.get_value("ky.f740.l10").as_money(), Some(d(3_360)));
        assert_eq!(g3.get_value("ky.f740.l11").as_money(), Some(d(36_640)));
        assert_eq!(g3.get_value("ky.f740.l12").as_money(), Some(d(1_282)));
        assert_eq!(
            g3.get_value("ky.summary.total_tax").as_money(),
            Some(d(1_282))
        );
        // Age 65+ personal credit prorates by Line 7 percentage: $40 * 0.4000 = $16
        g3.set_value("us.taxpayer.dob", Value::Date(Date::new(1958, 5, 1)));
        assert_eq!(g3.get_value("ky.f740.l17").as_money(), Some(d(16)));
        assert_eq!(
            g3.get_value("ky.summary.total_tax").as_money(),
            Some(d(1_266))
        );

        // Worked Example 4: KY Resident Schedule ITC Worksheet A (NY $40k, $3k paid)
        let mut g4 = setup_ky_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("ky.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g4.set_value("us.w2.0.box15", Value::Text("KY".into()));
        g4.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g4.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g4.set_value("us.w2.1.box15", Value::Text("NY".into()));
        g4.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g4.set_value("ky.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("ky.ostc.other_state", Value::Text("NY".into()));
        g4.set_value("ky.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("ky.ostc.tax_paid", Value::Money(d(3_000)));
        assert_eq!(g4.get_value("ky.f740np.pct").as_rate(), Some(Rate::ONE));
        assert_eq!(g4.get_value("ky.f740.l11").as_money(), Some(d(96_640)));
        assert_eq!(g4.get_value("ky.f740.l12").as_money(), Some(d(3_382)));
        assert_eq!(g4.get_value("ky.ostc.ws.l7").as_money(), Some(d(56_640)));
        assert_eq!(g4.get_value("ky.ostc.ws.l8").as_money(), Some(d(1_982)));
        assert_eq!(g4.get_value("ky.ostc.ws.l10").as_money(), Some(d(1_400)));
        assert_eq!(g4.get_value("ky.f740.l15").as_money(), Some(d(1_400)));
        assert_eq!(
            g4.get_value("ky.summary.total_tax").as_money(),
            Some(d(1_982))
        );
        // When tax_paid < savings ($900 < $1,400), credit caps at $900
        g4.set_value("ky.ostc.tax_paid", Value::Money(d(900)));
        assert_eq!(g4.get_value("ky.f740.l15").as_money(), Some(d(900)));
        assert_eq!(
            g4.get_value("ky.summary.total_tax").as_money(),
            Some(d(2_482))
        );
        // Clearing OSTC resets credit cleanly
        g4.set_value("ky.other_state_credit_claimed", Value::Bool(false));
        assert_eq!(g4.get_value("ky.f740.l15").as_money(), Some(Money::ZERO));
        assert_eq!(
            g4.get_value("ky.summary.total_tax").as_money(),
            Some(d(3_382))
        );
    }

    #[test]
    fn reciprocity_all_7_states_183_day_override_and_pct_edge_cases() {
        for dom in ["IL", "IN", "MI", "OH", "VA", "WI", "WV"] {
            let mut g = setup_ky_graph();
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("ky.residency", Value::Enum("nonresident".into()));
            g.set_value("ky.nr.domicile_state", Value::Text(dom.into()));
            g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
            g.set_value("us.w2.0.box15", Value::Text("KY".into()));
            g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
            assert_eq!(
                g.get_value("ky.f740np.ky_agi").as_money(),
                Some(Money::ZERO),
                "reciprocity should exempt KY wages for {dom}"
            );
            assert_eq!(
                g.get_value("ky.summary.total_tax").as_money(),
                Some(Money::ZERO)
            );

            // > 183 days physical presence in KY negates reciprocity
            g.set_value("ky.nr.more_than_183_days", Value::Bool(true));
            assert_eq!(
                g.get_value("ky.f740np.ky_agi").as_money(),
                Some(d(60_000)),
                "> 183 days should negate reciprocity for {dom}"
            );
            assert_eq!(
                g.get_value("ky.summary.total_tax").as_money(),
                Some(d(1_982))
            );

            // Explicit ky.f740np.ky_wages override applies even when <= 183 days
            g.set_value("ky.nr.more_than_183_days", Value::Bool(false));
            g.set_value("ky.f740np.ky_wages", Value::Money(d(50_000)));
            assert_eq!(
                g.get_value("ky.f740np.ky_agi").as_money(),
                Some(d(50_000)),
                "explicit override should apply for {dom}"
            );
        }

        // Part-year fallback to us.f1040.l1z when no W-2 state codes present + pct rounding & caps
        let mut gp = setup_ky_graph();
        gp.set_value("us.filing_status", Value::Enum("single".into()));
        gp.set_value("ky.residency", Value::Enum("part_year_resident".into()));
        gp.set_value("us.f1040.l1z", Value::Money(d(20_000)));
        gp.set_value("us.f1040.l11b", Value::Money(d(30_000)));
        assert_eq!(gp.get_value("ky.f740np.ky_agi").as_money(), Some(d(20_000)));
        assert_eq!(
            gp.get_value("ky.f740np.pct").as_rate(),
            Some(Rate::decimal("0.6667").unwrap())
        );

        // us_agi <= 0 < ky_agi caps pct at 1.0000 without Unsupported
        gp.set_value("ky.f740np.ky_wages", Value::Money(d(50_000)));
        gp.set_value("us.f1040.l11b", Value::Money(d(-5_000)));
        assert_eq!(gp.get_value("ky.f740np.pct").as_rate(), Some(Rate::ONE));
        assert!(
            !gp.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Negative ky_agi floors pct at 0.0000
        gp.set_value("ky.f740np.ky_wages", Value::Money(Money::ZERO));
        gp.set_value("ky.f740np.ky_other_income", Value::Money(d(-10_000)));
        assert_eq!(gp.get_value("ky.f740np.pct").as_rate(), Some(Rate::ZERO));
    }

    #[test]
    fn ostc_guards_nonresident_reciprocity_territory_foreign_local_and_part_year() {
        let mut g = setup_ky_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ky.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("ky.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ky.ostc.other_state", Value::Text("NY".into()));
        g.set_value("ky.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ky.ostc.tax_paid", Value::Money(d(3_000)));

        // Part-year resident IS allowed on Schedule ITC Worksheet A
        g.set_value("ky.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ky.f740np.ky_wages", Value::Money(d(60_000)));
        g.set_value("ky.f740np.ky_other_income", Value::Money(d(20_000)));
        // KY AGI = 80,000 -> TI = 76,640 (tax = 2,682); excl 40,000 -> 36,640 (tax = 1,282) -> savings 1,400
        assert_eq!(g.get_value("ky.ostc.ws.l12").as_money(), Some(d(1_400)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Nonresident claiming OSTC emits Error + $0
        g.set_value("ky.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("ky.ostc.ws.l12").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ky.other_state_credit_claimed")
        }));

        // Full-year resident with reciprocal state wages (all 7 states) emits Error + $0
        g.set_value("ky.residency", Value::Enum("full_year_resident".into()));
        for st in ["IL", "IN", "MI", "OH", "VA", "WI", "WV"] {
            g.set_value("ky.ostc.non_wage_income", Value::Bool(false));
            g.set_value("ky.ostc.other_state", Value::Text(st.into()));
            assert_eq!(
                g.get_value("ky.ostc.ws.l12").as_money(),
                Some(Money::ZERO),
                "reciprocal wage OSTC should be barred for {st}"
            );
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Error
                    && diag.ids.iter().any(|id| id == "ky.ostc.other_state")
            }));

            // Setting non_wage_income = true allows Schedule ITC Worksheet A
            g.set_value("ky.ostc.non_wage_income", Value::Bool(true));
            assert_eq!(
                g.get_value("ky.ostc.ws.l12").as_money(),
                Some(d(1_400)),
                "non-wage OSTC should be allowed for {st}"
            );
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
            );
        }

        // Puerto Rico (PR) is eligible under KRS 141.070(3)
        g.set_value("ky.ostc.non_wage_income", Value::Bool(false));
        g.set_value("ky.ostc.other_state", Value::Text("PR".into()));
        assert_eq!(g.get_value("ky.ostc.ws.l12").as_money(), Some(d(1_400)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // FOREIGN, local/city tax, and no-tax state (TX) emit Error + $0
        g.set_value("ky.ostc.other_state", Value::Text("FOREIGN".into()));
        assert_eq!(g.get_value("ky.ostc.ws.l12").as_money(), Some(Money::ZERO));
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Error)
        );

        g.set_value("ky.ostc.other_state", Value::Text("NY".into()));
        g.set_value("ky.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("ky.ostc.ws.l12").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ky.ostc.is_local_or_foreign")
        }));

        g.set_value("ky.ostc.is_local_or_foreign", Value::Bool(false));
        g.set_value("ky.ostc.other_state", Value::Text("TX".into()));
        assert_eq!(g.get_value("ky.ostc.ws.l12").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ky.ostc.other_state")
        }));
    }

    #[test]
    fn family_size_credit_boundary_and_tier1_scope_gates_preserved() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("ky.f740", &Graph::new()), Some(false));
        let forms = m.forms();
        let form_ids: Vec<&str> = forms.iter().map(|f| f.id.as_str()).collect();
        for expected_form in ["ky.f740", "ky.f740np", "ky.f740npr", "ky.sch_itc"] {
            assert!(
                form_ids.contains(&expected_form),
                "missing form {expected_form} in {form_ids:?}"
            );
        }

        let mut g = setup_ky_graph();
        g.set_value("ky.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(20_000)));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ky.family_size_credit")
        }));

        // Clear FSTC trigger, test preserved Tier 1 gates
        g.set_value("us.f1040.l11b", Value::Money(d(60_000)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        g.set_value("ky.itemizes_deductions", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ky.itemized_deductions")
        }));
        g.set_value("ky.itemizes_deductions", Value::Bool(false));

        g.set_value("ky.local_tax_applicable", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "ky.local_tax")
        }));
        g.set_value("ky.local_tax_applicable", Value::Bool(false));

        g.set_value("ky.filing_status", Value::Text("status2".into()));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ky.status2_combined")
        }));
        g.set_value("ky.filing_status", Value::Text(String::new()));

        g.set_value("ky.unsupported.custom", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ky.unsupported.custom")
        }));
    }

    #[test]
    fn interview_registers_nonresident_and_ostc_topics_and_conditions() {
        let mut reg = InterviewRegistry::new();
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        m.register_interview(&mut reg);

        // Full-year resident without OSTC hides NR and conditional OSTC questions
        g.set_value("ky.residency", Value::Enum("full_year_resident".into()));
        let fy_page = reg.get_page(Some("ky"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"ky.nr.domicile_state"));
        assert!(!fy_facts.contains(&"ky.f740np.ky_wages"));
        assert!(!fy_facts.contains(&"ky.ostc.non_wage_income"));

        // Nonresident shows NR + PYNR questions under state_nonresident topic
        g.set_value("ky.residency", Value::Enum("nonresident".into()));
        let nr_page = reg.get_page(Some("ky"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"ky.nr.domicile_state"));
        assert!(nr_facts.contains(&"ky.nr.more_than_183_days"));
        assert!(nr_facts.contains(&"ky.f740np.ky_wages"));
        assert!(nr_facts.contains(&"ky.f740np.ky_other_income"));
        for q in nr_page.questions.iter().filter(|q| {
            matches!(
                q.fact.as_str(),
                "ky.nr.domicile_state"
                    | "ky.nr.more_than_183_days"
                    | "ky.f740np.ky_wages"
                    | "ky.f740np.ky_other_income"
            )
        }) {
            assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
        }

        // OSTC claimed reveals OSTC conditional questions under state_credits topic
        g.set_value("ky.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ky.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("ky"), &g).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"ky.ostc.other_state"));
        assert!(ostc_facts.contains(&"ky.ostc.qualifying_income"));
        assert!(ostc_facts.contains(&"ky.ostc.tax_paid"));
        assert!(ostc_facts.contains(&"ky.ostc.non_wage_income"));
        assert!(ostc_facts.contains(&"ky.ostc.is_local_or_foreign"));
        for q in ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("ky.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }
    }
}
