//! Iowa tax year 2026 module (`Form IA 1040`, `Schedule 1`, `Schedule IA 126`, `Schedule IA 130`).
//!
//! Implements Tier 1 full-year resident and Tier 2 PY/NR + OSTC Iowa individual income tax per
//! `research/specs/2026/ia/resident.md`, `research/specs/2026/ia/phase2.md`, and `params/ia.toml`:
//! - TY2026 `3.8%` flat rate (`Iowa Code § 422.5(1)(a)`, `ia-leg.code-422-5.2026`,
//!   `ia-dor.wh-formula.2026`, `ia-dor.ia1040es.2026`)
//! - Federal Taxable Income starting point (`ia.ia1040.l2`) under rolling IRC conformity to
//!   TY2026 federal standard deductions (`$16,100`/`$24,150`/`$32,200` + `$1,650`/`$2,050`),
//!   P.L. 119-21 Schedule 1-A deductions (incl. `us.sch1a.l37` enhanced senior deduction), and
//!   `IRC § 170(p)` non-itemizer charitable deduction (`us.f1040.charity_non_itemizer`)
//! - Schedule 1 subtractions (`ia.sch1.l1b` U.S. government securities interest, `ia.sch1.l5b`
//!   Social Security, `ia.sch1.l7b` age 55+/disabled/surviving spouse retirement income exclusion)
//! - Step 3 exemption credits (`$40`/`$80` personal, `$40` dependent, `$20` age 65+ or blind),
//!   applied in full prior to Schedule IA 126 proration (`Iowa Code § 422.5(1)(b)(1)`)
//! - Schedule IA 126 (`ia.ia126.*`) nonresident & part-year resident credit using 6-decimal
//!   (`xxx.xxxx %`) ratio (`ROUND_HALF_UP`), `< $1,000` Iowa-source net income exemption, and
//!   Iowa–Illinois W-2 wage reciprocity (`is_wage_reciprocal("ia", "il")`)
//! - Schedule IA 130 (`ia.ia130.*`) out-of-state tax credit for full-year and part-year residents
//!   (including out-of-state local and direct foreign taxes; blocking nonresidents, no-tax states,
//!   `IA 134` double-dipping, and reciprocal `IL` employee wages)
//! - Explicit `Unsupported` boundaries for School District / EMS Surtax
//!   (`ia.school_district_surtax`), MFJ mixed residency (`ia.nr.joint_mixed_residency`),
//!   low-income exemption / `4.3%` alternate tax (`ia.alternate_tax`), and `ia.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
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

/// The Iowa TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ia.toml");

const IA_RATIO_DECIMAL_PLACES: u32 = 6;
const NR_EXEMPTION_THRESHOLD_DOLLARS: i64 = 1_000;

const IA1040_CITE: &str = "Iowa Code § 422.5, § 422.7 (ia-leg.code-422-5.2026, ia-leg.code-422-7.2026); 2026 IA 1040ES (ia-dor.ia1040es.2026); IA 1040 (2025) baseline";
const IA1040_SCH1_CITE: &str =
    "Iowa Code § 422.7(1), (8), (19) (ia-leg.code-422-7.2026); IA 1040 Schedule 1 (2025) baseline";
const IA1040_STEP3_CITE: &str = "Iowa Code § 422.12(2)(a) (ia-leg.code-422-12.2026); 2026 IA Withholding Formula (ia-dor.wh-formula.2026)";
const IA126_CITE: &str = "Iowa Code § 422.5(1)(b)(1) (ia-leg.code-422-5.2026); IA 126 / IA 1040 Instructions pp.18-24, 87-88, 96 (2025) baseline (ia-dor.ia126.2025, ia-dor.ia1040-instructions.2025)";
const IA130_CITE: &str = "IA 130 / IA 1040 Instructions pp.24-30, 87 (2025) baseline (ia-dor.ia130.2025, ia-dor.ia1040-instructions.2025)";
const IA1040_PMT_CITE: &str =
    "2026 IA 1040ES (ia-dor.ia1040es.2026); IA 1040 lines 28-37 (2025) baseline";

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
pub struct ExemptionCreditsParams {
    pub source: String,
    pub personal_single_mfs_qss: Money,
    pub personal_mfj_hoh: Money,
    pub age_65_or_blind_each: Money,
    pub dependent_each: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationsParams {
    pub source: String,
    pub social_security_exempt: bool,
    pub us_govt_interest_exempt: bool,
    pub retirement_exclusion_age_min: i32,
    pub retirement_exclusion_full: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LowIncomeThresholdsParams {
    pub source: String,
    pub single_mfs: Money,
    pub single_mfs_65_plus: Money,
    pub mfj_hoh_qss: Money,
    pub mfj_hoh_qss_65_plus: Money,
    pub dependent_filer_single: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub alternate_tax_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalSurtaxParams {
    pub source: String,
    pub tier1_supported: bool,
}

/// Verified TY2026 Iowa tax parameters from `params/ia.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub flat_tax: FlatTaxParams,
    pub exemption_credits: ExemptionCreditsParams,
    pub modifications: ModificationsParams,
    pub low_income_thresholds: LowIncomeThresholdsParams,
    pub local_surtax: LocalSurtaxParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ia.toml"))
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
    ctx.get_str("us.filing_status").unwrap_or("single")
}

/// Iowa Step 3b checks age 65+ on or before January 1, 2027 (`dob <= 1962-01-01`).
fn is_age_65_by_jan1_2027(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob.age_on(2027, 1, 1) >= 65)
}

fn federal_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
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

fn qualifies_for_retirement_exclusion(
    ctx: &EvalContext,
    person: &str,
    age_min: i32,
    is_surviving_spouse: bool,
) -> bool {
    let age_ok = ctx
        .get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob.age_on(2026, 12, 31) >= age_min);
    let disabled = ctx.get_bool(&format!("us.{person}.is_disabled"));
    age_ok || disabled || is_surviving_spouse
}

fn compute_retirement_exclusion(ctx: &EvalContext, age_min: i32) -> Money {
    let is_mfj = filing_status(ctx) == "mfj";
    let surviving_spouse =
        ctx.get_bool("ia.taxpayer.is_surviving_spouse") || filing_status(ctx) == "qss";

    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "1099-r") {
        let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("").trim();
        if code.to_ascii_uppercase().contains('D') {
            continue;
        }
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        let eligible = match owner {
            "taxpayer" => {
                qualifies_for_retirement_exclusion(ctx, "taxpayer", age_min, surviving_spouse)
            }
            "spouse" if is_mfj => {
                qualifies_for_retirement_exclusion(ctx, "spouse", age_min, surviving_spouse)
            }
            _ => false,
        };
        if eligible {
            total += ctx.get_money(&format!("{base}.box2a")).non_negative();
        }
    }
    total += ctx.get_money("ia.rrb_benefits").non_negative();
    total.round_dollars()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("ia.residency").map(str::trim) {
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
    s_corp_ia134: bool,
    no_tax_jurisdiction: bool,
    reciprocal_wage: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("ia.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let nonresident = Residency::from_ctx(ctx) == Residency::Nonresident;
        let s_corp_ia134 = ctx.get_bool("ia.ostc.s_corp_ia134_claimed");
        let is_local_or_foreign = ctx.get_bool("ia.ostc.is_local_or_foreign");
        // IA 130 allows out-of-state local jurisdictions and direct foreign income taxes, while
        // barring nonresidents, S-corp IA 134 double-dipping, no-tax states, and IL employee wages.
        let no_tax_jurisdiction = !is_local_or_foreign
            && matches!(
                other_upper.as_str(),
                "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "IA"
            );
        let reciprocal_wage = !is_local_or_foreign
            && !other_state.is_empty()
            && is_wage_reciprocal("ia", &other_state)
            && !ctx.get_bool("ia.ostc.non_wage_income");
        Self {
            nonresident,
            s_corp_ia134,
            no_tax_jurisdiction,
            reciprocal_wage,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.nonresident || self.s_corp_ia134 || self.no_tax_jurisdiction || self.reciprocal_wage
    }
}

fn ia_ratio_6(num: Money, den: Money) -> Rate {
    compute_apportionment_ratio(
        num,
        den,
        ApportionmentRatioConfig {
            decimal_places: IA_RATIO_DECIMAL_PLACES,
            cap_at_one: true,
        },
    )
}

fn eligible_ostc_money(ctx: &EvalContext, fact: &str) -> Money {
    if !ctx.get_bool("ia.other_state_credit_claimed") || OstcEligibility::from_ctx(ctx).is_blocked()
    {
        return Money::ZERO;
    }
    ctx.get_money(fact).non_negative().round_dollars()
}

fn emit_ostc_errors(ctx: &EvalContext, elig: &OstcEligibility) {
    if elig.nonresident {
        ctx.emit_error(
            "Iowa Schedule IA 130 Out-of-State Tax Credit is available only to full-year and part-year residents, not nonresidents",
            vec![
                "ia.other_state_credit_claimed".into(),
                "ia.residency".into(),
            ],
            Some(IA130_CITE.into()),
        );
    }
    if elig.s_corp_ia134 {
        ctx.emit_error(
            "Iowa Schedule IA 130 Out-of-State Tax Credit cannot be claimed on S corporation income for which IA 134 Apportionment Tax Credit is claimed",
            vec![
                "ia.ostc.s_corp_ia134_claimed".into(),
                "ia.other_state_credit_claimed".into(),
            ],
            Some(IA130_CITE.into()),
        );
    }
    if elig.no_tax_jurisdiction {
        ctx.emit_error(
            format!(
                "Iowa Schedule IA 130 does not allow a credit for {} because it does not impose a qualifying state income tax",
                elig.other_state
            ),
            vec![
                "ia.ostc.other_state".into(),
                "ia.other_state_credit_claimed".into(),
            ],
            Some(IA130_CITE.into()),
        );
    }
    if elig.reciprocal_wage {
        ctx.emit_error(
            format!(
                "Iowa has a reciprocal wage agreement with {}; Schedule IA 130 is disallowed for IL employee wages unless ia.ostc.non_wage_income is true",
                elig.other_state
            ),
            vec![
                "ia.ostc.other_state".into(),
                "ia.other_state_credit_claimed".into(),
            ],
            Some(IA130_CITE.into()),
        );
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

/// Iowa TY2026 [`StateModule`] (`Form IA 1040`, `Schedule IA 126`, `Schedule IA 130`).
#[derive(Debug, Clone, Default)]
pub struct Iowa2026;

impl StateModule for Iowa2026 {
    fn state_code(&self) -> &str {
        "ia"
    }

    fn display_name(&self) -> &str {
        "Iowa"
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
        Some("ia.ia1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ia.ia1040",
                "Form IA 1040 — Iowa Individual Income Tax Return",
            ),
            StateFormMeta::new("ia.sch1", "IA 1040 Schedule 1 — Iowa Modifications"),
            StateFormMeta::new(
                "ia.ia126",
                "Schedule IA 126 — Iowa Nonresident and Part-Year Resident Credit",
            ),
            StateFormMeta::new(
                "ia.ia130",
                "Schedule IA 130 — Iowa Out-of-State Tax Credit Schedule",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ia.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ia.summary.refund_or_owed".to_string()),
            agi_line: Some("ia.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form IA 1040 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ia.ia1040.l34")
            .as_money()
            .unwrap_or(Money::ZERO);
        // ia-dor.ia1040-instructions.2025 p.95 carried pending 2026 Form IA 1040 release.
        let mailing_address = vec![
            "Iowa Income Tax - Document Processing".into(),
            "P.O. Box 9187".into(),
            "Des Moines, IA 50306-9187".into(),
        ];
        let mut attachments = vec![
            "TY2026 paper Form IA 1040 PDF export is disabled pending final 2026 Iowa DOR forms."
                .into(),
            "Attach copies of all W-2 and 1099 statements showing Iowa tax withheld.".into(),
            "Mailing address carried from ia-dor.ia1040-instructions.2025 pending 2026 IA 1040."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Iowa Department of Revenue\" with Form IA 1040V."
                    .into(),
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
        let ec = p.exemption_credits.clone();
        let ret_age_min = p.modifications.retirement_exclusion_age_min;
        let low_inc = p.low_income_thresholds.clone();
        let surtax_cite = p.local_surtax.source.clone();

        graph.register_batch(|g| {
            // Lines 1a-1f, 2: Federal income, deductions, and FTI starting point
            money_node(
                g,
                "ia.ia1040.l1a",
                "Federal total income",
                "us.f1040.l9",
                IA1040_CITE,
                &["us.f1040.l9"],
                |ctx| ctx.get_money("us.f1040.l9").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1b",
                "Federal adjustments to income",
                "us.f1040.l10",
                IA1040_CITE,
                &["us.f1040.l10"],
                |ctx| ctx.get_money("us.f1040.l10").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1c",
                "Federal adjusted gross income",
                "us.f1040.l11b if present, else us.f1040.l11a",
                IA1040_CITE,
                &["us.f1040.l11b", "us.f1040.l11a"],
                |ctx| federal_agi(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1d",
                "Standard or itemized deductions",
                "us.f1040.l12e",
                IA1040_CITE,
                &["us.f1040.l12e"],
                |ctx| ctx.get_money("us.f1040.l12e").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1e",
                "Qualified business income deduction",
                "us.f1040.l13a",
                IA1040_CITE,
                &["us.f1040.l13a"],
                |ctx| ctx.get_money("us.f1040.l13a").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l1f",
                "Enhanced Deduction for Seniors (Schedule 1-A line 37)",
                "us.sch1a.l37",
                IA1040_CITE,
                &["us.sch1a.l37"],
                |ctx| ctx.get_money("us.sch1a.l37").round_dollars(),
            )?;

            money_node(
                g,
                "ia.ia1040.l2",
                "Federal taxable income",
                "us.f1040.l15 if > 0, else us.f1040.l11b - l12e - l13a - l13b - us.f1040.charity_non_itemizer",
                IA1040_CITE,
                &[
                    "us.f1040.l15",
                    "us.f1040.l11b",
                    "us.f1040.l11a",
                    "us.f1040.l12e",
                    "us.f1040.l13a",
                    "us.f1040.l13b",
                    "us.f1040.charity_non_itemizer",
                ],
                |ctx| {
                    let l15 = ctx.get_money("us.f1040.l15");
                    if l15 > Money::ZERO {
                        l15.round_dollars()
                    } else {
                        (federal_agi(ctx)
                            - ctx.get_money("us.f1040.l12e")
                            - ctx.get_money("us.f1040.l13a")
                            - ctx.get_money("us.f1040.l13b")
                            - ctx.get_money("us.f1040.charity_non_itemizer"))
                        .round_dollars()
                    }
                },
            )?;

            // Schedule 1 modifications
            money_node(
                g,
                "ia.sch1.l1b",
                "U.S. government securities interest subtraction",
                "sum(us.1099-int.*.box3) net of us.schb.l3",
                IA1040_SCH1_CITE,
                &["us.1099-int.*.box3", "us.schb.l3"],
                |ctx| {
                    (ctx.sum_money("us.1099-int.*.box3") - ctx.get_money("us.schb.l3"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.sch1.l5b",
                "Social Security benefits subtraction",
                "us.f1040.l6b",
                IA1040_SCH1_CITE,
                &["us.f1040.l6b"],
                |ctx| ctx.get_money("us.f1040.l6b").non_negative().round_dollars(),
            )?;

            money_node(
                g,
                "ia.sch1.l7b",
                "IRA/Pension/Railroad Retirement exclusion",
                "Qualifying 1099-R box 2a (excl. code D) for age 55+/disabled/surviving spouse + RRB",
                IA1040_SCH1_CITE,
                &[
                    "us.filing_status",
                    "us.1099-r.*.**",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.is_disabled",
                    "us.spouse.is_disabled",
                    "ia.taxpayer.is_surviving_spouse",
                    "ia.rrb_benefits",
                ],
                move |ctx| compute_retirement_exclusion(ctx, ret_age_min),
            )?;

            money_node(
                g,
                "ia.sch1.l13",
                "Net modifications to federal total income",
                "-(ia.sch1.l1b + ia.sch1.l5b + ia.sch1.l7b)",
                IA1040_SCH1_CITE,
                &["ia.sch1.l1b", "ia.sch1.l5b", "ia.sch1.l7b"],
                |ctx| {
                    -(ctx.get_money("ia.sch1.l1b")
                        + ctx.get_money("ia.sch1.l5b")
                        + ctx.get_money("ia.sch1.l7b"))
                },
            )?;

            money_node(
                g,
                "ia.sch1.l21",
                "Net Iowa modifications",
                "ia.sch1.l13",
                IA1040_SCH1_CITE,
                &["ia.sch1.l13"],
                |ctx| ctx.get_money("ia.sch1.l13"),
            )?;

            money_node(
                g,
                "ia.ia1040.l3",
                "Net Iowa modifications",
                "ia.sch1.l21",
                IA1040_CITE,
                &["ia.sch1.l21"],
                |ctx| ctx.get_money("ia.sch1.l21"),
            )?;

            money_node(
                g,
                "ia.ia1040.l4",
                "Iowa taxable income",
                "ia.ia1040.l2 + ia.ia1040.l3",
                IA1040_CITE,
                &["ia.ia1040.l2", "ia.ia1040.l3"],
                |ctx| ctx.get_money("ia.ia1040.l2") + ctx.get_money("ia.ia1040.l3"),
            )?;

            money_node(
                g,
                "ia.ia1040.l5",
                "Iowa tax (3.8%)",
                "round_dollars(max(0, ia.ia1040.l4) * 3.8%)",
                rate_cite,
                &["ia.ia1040.l4"],
                move |ctx| {
                    let taxable = (ctx.get_money("ia.ia1040.l4") - flat_over).non_negative();
                    eval_flat_tax(taxable, rate).round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l6",
                "Iowa lump-sum tax",
                "$0 in Tier 1",
                IA1040_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l7",
                "Total tax",
                "ia.ia1040.l5 + ia.ia1040.l6",
                IA1040_CITE,
                &["ia.ia1040.l5", "ia.ia1040.l6"],
                |ctx| ctx.get_money("ia.ia1040.l5") + ctx.get_money("ia.ia1040.l6"),
            )?;

            // Step 3 exemption credits
            let p_single = ec.personal_single_mfs_qss;
            let p_mfj_hoh = ec.personal_mfj_hoh;
            money_node(
                g,
                "ia.step3.a",
                "Personal exemption credit",
                "$80 if mfj or hoh, else $40",
                IA1040_STEP3_CITE,
                &["us.filing_status"],
                move |ctx| {
                    if matches!(filing_status(ctx), "mfj" | "hoh") {
                        p_mfj_hoh
                    } else {
                        p_single
                    }
                },
            )?;

            let age_blind_each = ec.age_65_or_blind_each;
            money_node(
                g,
                "ia.step3.b",
                "Additional 65+ or blind exemption credit",
                "$20 * count of (age 65+ on/before Jan 1, 2027 or blind)",
                IA1040_STEP3_CITE,
                &[
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.is_blind",
                    "us.spouse.is_blind",
                ],
                move |ctx| {
                    let is_mfj = filing_status(ctx) == "mfj";
                    let count = i64::from(is_age_65_by_jan1_2027(ctx, "taxpayer"))
                        + i64::from(ctx.get_bool("us.taxpayer.is_blind"))
                        + if is_mfj {
                            i64::from(is_age_65_by_jan1_2027(ctx, "spouse"))
                                + i64::from(ctx.get_bool("us.spouse.is_blind"))
                        } else {
                            0
                        };
                    Money::from_cents(count * age_blind_each.cents())
                },
            )?;

            let dep_each = ec.dependent_each;
            money_node(
                g,
                "ia.step3.c",
                "Dependent exemption credit",
                "$40 * dependent count (us.dependents.total, fallback us.dependents.count)",
                IA1040_STEP3_CITE,
                &["us.dependents.total", "us.dependents.count"],
                move |ctx| {
                    let count = if !ctx.get("us.dependents.total").is_absent() {
                        ctx.get_integer("us.dependents.total")
                    } else {
                        ctx.get_integer("us.dependents.count")
                    }
                    .max(0);
                    Money::from_cents(count * dep_each.cents())
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l8",
                "Total exemption credit",
                "ia.step3.a + ia.step3.b + ia.step3.c",
                IA1040_STEP3_CITE,
                &["ia.step3.a", "ia.step3.b", "ia.step3.c"],
                |ctx| {
                    ctx.get_money("ia.step3.a")
                        + ctx.get_money("ia.step3.b")
                        + ctx.get_money("ia.step3.c")
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l9",
                "Tuition and textbook credit",
                "$0 in Tier 1",
                IA1040_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l10",
                "Other nonrefundable Iowa credits",
                "$0 in Tier 1",
                IA1040_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l11",
                "Total Credits",
                "ia.ia1040.l8 + ia.ia1040.l9 + ia.ia1040.l10",
                IA1040_CITE,
                &["ia.ia1040.l8", "ia.ia1040.l9", "ia.ia1040.l10"],
                |ctx| {
                    ctx.get_money("ia.ia1040.l8")
                        + ctx.get_money("ia.ia1040.l9")
                        + ctx.get_money("ia.ia1040.l10")
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l12",
                "Balance after nonrefundable credits",
                "max(0, ia.ia1040.l7 - ia.ia1040.l11)",
                IA1040_CITE,
                &["ia.ia1040.l7", "ia.ia1040.l11"],
                |ctx| (ctx.get_money("ia.ia1040.l7") - ctx.get_money("ia.ia1040.l11")).non_negative(),
            )?;

            // Schedule IA 126 — Nonresident & Part-Year Resident Credit
            let mut ia126_l13_deps = vec![
                "ia.residency",
                "ia.nr.domicile_state",
                "ia.ia126.ia_wages",
                "ia.ia126.ia_other_income",
                "us.f1040.l1z",
            ];
            ia126_l13_deps.extend_from_slice(STATE_W2_WAGES_DEPS);
            money_node(
                g,
                "ia.ia126.l13",
                "Iowa-source gross income (Schedule IA 126 Line 13)",
                "PY/NR: round_dollars(effective_ia_wages + ia.ia126.ia_other_income) with IA-IL wage reciprocity; FY: $0",
                IA126_CITE,
                &ia126_l13_deps,
                |ctx| {
                    let residency = Residency::from_ctx(ctx);
                    if !residency.is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let effective_ia_wages = if !ctx.get("ia.ia126.ia_wages").is_absent() {
                        ctx.get_money("ia.ia126.ia_wages").non_negative()
                    } else {
                        match residency {
                            Residency::FullYear => Money::ZERO,
                            Residency::Nonresident => {
                                let domicile =
                                    ctx.get_str("ia.nr.domicile_state").unwrap_or("").trim();
                                if is_wage_reciprocal("ia", domicile) {
                                    Money::ZERO
                                } else {
                                    sum_state_w2_wages(ctx, "IA").non_negative()
                                }
                            }
                            Residency::PartYear => {
                                if has_any_w2_state_code(ctx) {
                                    sum_state_w2_wages(ctx, "IA").non_negative()
                                } else {
                                    ctx.get_money("us.f1040.l1z").non_negative()
                                }
                            }
                        }
                    };
                    (effective_ia_wages + ctx.get_money("ia.ia126.ia_other_income")).round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.ia126.l14",
                "Federal total income (Schedule IA 126 Line 14)",
                "ia.ia1040.l1a",
                IA126_CITE,
                &["ia.ia1040.l1a"],
                |ctx| ctx.get_money("ia.ia1040.l1a"),
            )?;

            money_node(
                g,
                "ia.ia126.l15",
                "Iowa modifications to FTI (Schedule IA 126 Line 15)",
                "ia.sch1.l13",
                IA126_CITE,
                &["ia.sch1.l13"],
                |ctx| ctx.get_money("ia.sch1.l13"),
            )?;

            money_node(
                g,
                "ia.ia126.l16",
                "All-source modified total income (Schedule IA 126 Line 16)",
                "ia.ia126.l14 + ia.ia126.l15",
                IA126_CITE,
                &["ia.ia126.l14", "ia.ia126.l15"],
                |ctx| ctx.get_money("ia.ia126.l14") + ctx.get_money("ia.ia126.l15"),
            )?;

            money_node(
                g,
                "ia.ia126.l26a",
                "All-source adjustments (Schedule IA 126 Line 26 Col A)",
                "ia.ia1040.l1b",
                IA126_CITE,
                &["ia.ia1040.l1b"],
                |ctx| ctx.get_money("ia.ia1040.l1b"),
            )?;

            money_node(
                g,
                "ia.ia126.l26b",
                "Iowa-source adjustments (Schedule IA 126 Line 26 Col B)",
                "round_dollars(max(0, ia.ia126.ia_adjustments))",
                IA126_CITE,
                &["ia.ia126.ia_adjustments"],
                |ctx| {
                    ctx.get_money("ia.ia126.ia_adjustments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.ia126.l27",
                "Iowa-source net income (Schedule IA 126 Line 27)",
                "round_dollars(ia.ia126.l13 - ia.ia126.l26b)",
                IA126_CITE,
                &["ia.ia126.l13", "ia.ia126.l26b"],
                |ctx| {
                    (ctx.get_money("ia.ia126.l13") - ctx.get_money("ia.ia126.l26b")).round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.ia126.l28",
                "All-source net income (Schedule IA 126 Line 28)",
                "round_dollars(ia.ia126.l16 - ia.ia126.l26a)",
                IA126_CITE,
                &["ia.ia126.l16", "ia.ia126.l26a"],
                |ctx| {
                    (ctx.get_money("ia.ia126.l16") - ctx.get_money("ia.ia126.l26a")).round_dollars()
                },
            )?;

            node(
                g,
                "ia.ia126.l29",
                "Iowa income percentage (Schedule IA 126 Line 29)",
                "FY: 1.000000; PY/NR: 0.000000 if l27 <= 0 or (l27 < $1,000 && l6 == $0), 1.000000 if l28 <= 0 or l27 >= l28, else clamp_unit(round_6(l27 / l28))",
                IA126_CITE,
                &["ia.residency", "ia.ia126.l27", "ia.ia126.l28", "ia.ia1040.l6"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ONE);
                    }
                    let l27 = ctx.get_money("ia.ia126.l27");
                    let l6 = ctx.get_money("ia.ia1040.l6");
                    let threshold = Money::from_dollars(NR_EXEMPTION_THRESHOLD_DOLLARS);
                    if l27 <= Money::ZERO || (l27 < threshold && l6 == Money::ZERO) {
                        return Value::Rate(Rate::ZERO);
                    }
                    let l28 = ctx.get_money("ia.ia126.l28");
                    if l28 <= Money::ZERO || l27 >= l28 {
                        return Value::Rate(Rate::ONE);
                    }
                    Value::Rate(ia_ratio_6(l27, l28))
                },
            )?;

            node(
                g,
                "ia.ia126.l30",
                "Nonresident / part-year credit percentage (Schedule IA 126 Line 30)",
                "FY: 0.000000; PY/NR: 1.000000 - ia.ia126.l29",
                IA126_CITE,
                &["ia.residency", "ia.ia126.l29"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ZERO);
                    }
                    let l29 = ctx
                        .get_rate("ia.ia126.l29")
                        .unwrap_or(Rate::ZERO)
                        .clamp_unit();
                    Value::Rate(Rate::new(
                        l29.denominator() - l29.numerator(),
                        l29.denominator(),
                    ))
                },
            )?;

            money_node(
                g,
                "ia.ia126.l31",
                "Iowa tax on total income (Schedule IA 126 Line 31)",
                "ia.ia1040.l5",
                IA126_CITE,
                &["ia.ia1040.l5"],
                |ctx| ctx.get_money("ia.ia1040.l5"),
            )?;

            money_node(
                g,
                "ia.ia126.l32",
                "Total credits (Schedule IA 126 Line 32)",
                "ia.ia1040.l11 (unprorated Step 3 exemption credits + l9 + l10)",
                IA126_CITE,
                &["ia.ia1040.l11"],
                |ctx| ctx.get_money("ia.ia1040.l11"),
            )?;

            money_node(
                g,
                "ia.ia126.l33",
                "Tax after credits (Schedule IA 126 Line 33)",
                "max(0, ia.ia126.l31 - ia.ia126.l32)",
                IA126_CITE,
                &["ia.ia126.l31", "ia.ia126.l32"],
                |ctx| {
                    (ctx.get_money("ia.ia126.l31") - ctx.get_money("ia.ia126.l32")).non_negative()
                },
            )?;

            money_node(
                g,
                "ia.ia126.l34",
                "Nonresident or part-year resident credit (Schedule IA 126 Line 34)",
                "PY/NR: round_dollars(ia.ia126.l33 * ia.ia126.l30); FY: $0",
                IA126_CITE,
                &["ia.residency", "ia.ia126.l33", "ia.ia126.l30"],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let l33 = ctx.get_money("ia.ia126.l33").non_negative();
                    let l30 = ctx.get_rate("ia.ia126.l30").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(l33, l30, true)
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l13",
                "Nonresident or part-year resident credit",
                "ia.ia126.l34",
                IA126_CITE,
                &["ia.ia126.l34"],
                |ctx| ctx.get_money("ia.ia126.l34"),
            )?;

            money_node(
                g,
                "ia.ia1040.l14",
                "Balance after nonresident/part-year resident credit",
                "max(0, ia.ia1040.l12 - ia.ia1040.l13)",
                IA1040_CITE,
                &["ia.ia1040.l12", "ia.ia1040.l13"],
                |ctx| {
                    (ctx.get_money("ia.ia1040.l12") - ctx.get_money("ia.ia1040.l13")).non_negative()
                },
            )?;

            // Schedule IA 130 — Out-of-State Tax Credit
            money_node(
                g,
                "ia.ia130.l14",
                "Federal total income (Schedule IA 130 Line 14)",
                "ia.ia1040.l1a",
                IA130_CITE,
                &["ia.ia1040.l1a"],
                |ctx| ctx.get_money("ia.ia1040.l1a"),
            )?;

            money_node(
                g,
                "ia.ia130.l15",
                "Iowa modifications to FTI (Schedule IA 130 Line 15)",
                "ia.sch1.l13",
                IA130_CITE,
                &["ia.sch1.l13"],
                |ctx| ctx.get_money("ia.sch1.l13"),
            )?;

            money_node(
                g,
                "ia.ia130.l16",
                "Total Iowa income (Schedule IA 130 Line 16)",
                "Full-year: ia.ia130.l14 + ia.ia130.l15; Part-year: ia.ia126.l13; Nonresident: $0",
                IA130_CITE,
                &[
                    "ia.residency",
                    "ia.ia130.l14",
                    "ia.ia130.l15",
                    "ia.ia126.l13",
                ],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => {
                        ctx.get_money("ia.ia130.l14") + ctx.get_money("ia.ia130.l15")
                    }
                    Residency::PartYear => ctx.get_money("ia.ia126.l13"),
                    Residency::Nonresident => Money::ZERO,
                },
            )?;

            money_node(
                g,
                "ia.ia130.l13",
                "Iowa gross income taxed by other jurisdiction (Schedule IA 130 Line 13)",
                "Eligible min(max(0, ia.ostc.qualifying_income), max(0, ia.ia130.l16)); else $0",
                IA130_CITE,
                &[
                    "ia.residency",
                    "ia.other_state_credit_claimed",
                    "ia.ostc.other_state",
                    "ia.ostc.non_wage_income",
                    "ia.ostc.is_local_or_foreign",
                    "ia.ostc.s_corp_ia134_claimed",
                    "ia.ostc.qualifying_income",
                    "ia.ia130.l16",
                ],
                |ctx| {
                    let cap = ctx.get_money("ia.ia130.l16").non_negative();
                    eligible_ostc_money(ctx, "ia.ostc.qualifying_income").min(cap)
                },
            )?;

            node(
                g,
                "ia.ia130.l17",
                "Iowa share percentage (Schedule IA 130 Line 17)",
                "clamp_unit(round_6(ia.ia130.l13 / ia.ia130.l16))",
                IA130_CITE,
                &["ia.ia130.l13", "ia.ia130.l16"],
                |ctx| {
                    Value::Rate(ia_ratio_6(
                        ctx.get_money("ia.ia130.l13"),
                        ctx.get_money("ia.ia130.l16"),
                    ))
                },
            )?;

            money_node(
                g,
                "ia.ia130.l18",
                "Iowa tax after NR/PY credit (Schedule IA 130 Line 18)",
                "max(0, ia.ia1040.l14 - ia.ia1040.l6)",
                IA130_CITE,
                &["ia.ia1040.l14", "ia.ia1040.l6"],
                |ctx| {
                    (ctx.get_money("ia.ia1040.l14") - ctx.get_money("ia.ia1040.l6")).non_negative()
                },
            )?;

            money_node(
                g,
                "ia.ia130.l19",
                "Iowa proportional tax limit (Schedule IA 130 Line 19)",
                "round_dollars(ia.ia130.l18 * ia.ia130.l17)",
                IA130_CITE,
                &["ia.ia130.l18", "ia.ia130.l17"],
                |ctx| {
                    prorate_by_ratio(
                        ctx.get_money("ia.ia130.l18").non_negative(),
                        ctx.get_rate("ia.ia130.l17").unwrap_or(Rate::ZERO),
                        true,
                    )
                },
            )?;

            let ostc_gate_deps = [
                "ia.residency",
                "ia.other_state_credit_claimed",
                "ia.ostc.other_state",
                "ia.ostc.non_wage_income",
                "ia.ostc.is_local_or_foreign",
                "ia.ostc.s_corp_ia134_claimed",
            ];
            let mut l20_deps = ostc_gate_deps.to_vec();
            l20_deps.push("ia.ostc.tax_paid");
            money_node(
                g,
                "ia.ia130.l20",
                "Other-jurisdiction income tax paid (Schedule IA 130 Line 20)",
                "Eligible max(0, ia.ostc.tax_paid); else $0",
                IA130_CITE,
                &l20_deps,
                |ctx| eligible_ostc_money(ctx, "ia.ostc.tax_paid"),
            )?;

            let mut l21_deps = ostc_gate_deps.to_vec();
            l21_deps.push("ia.ostc.pte_tax_paid");
            money_node(
                g,
                "ia.ia130.l21",
                "Other-jurisdiction PTE / mutual fund tax paid (Schedule IA 130 Line 21)",
                "Eligible max(0, ia.ostc.pte_tax_paid); else $0",
                IA130_CITE,
                &l21_deps,
                |ctx| eligible_ostc_money(ctx, "ia.ostc.pte_tax_paid"),
            )?;

            money_node(
                g,
                "ia.ia130.l22",
                "Total other-jurisdiction tax paid (Schedule IA 130 Line 22)",
                "ia.ia130.l20 + ia.ia130.l21",
                IA130_CITE,
                &["ia.ia130.l20", "ia.ia130.l21"],
                |ctx| ctx.get_money("ia.ia130.l20") + ctx.get_money("ia.ia130.l21"),
            )?;

            money_node(
                g,
                "ia.ia130.l23",
                "Out-of-State Tax Credit — Full-Year (Schedule IA 130 Line 23)",
                "Full-year: min(ia.ia130.l19, ia.ia130.l22); PY/NR: $0",
                IA130_CITE,
                &["ia.residency", "ia.ia130.l19", "ia.ia130.l22"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::FullYear {
                        ctx.get_money("ia.ia130.l19")
                            .min(ctx.get_money("ia.ia130.l22"))
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "ia.ia130.l24",
                "Total gross income taxed by other jurisdiction (Schedule IA 130 Line 24)",
                "Part-year: max(0, ia.ostc.other_state_total_income) if present else ia.ia130.l13; FY/NR: $0",
                IA130_CITE,
                &[
                    "ia.residency",
                    "ia.ostc.other_state_total_income",
                    "ia.ia130.l13",
                ],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear {
                        return Money::ZERO;
                    }
                    if !ctx.get("ia.ostc.other_state_total_income").is_absent() {
                        ctx.get_money("ia.ostc.other_state_total_income")
                            .non_negative()
                            .round_dollars()
                    } else {
                        ctx.get_money("ia.ia130.l13")
                    }
                },
            )?;

            node(
                g,
                "ia.ia130.l25",
                "Other-jurisdiction residency overlap percentage (Schedule IA 130 Line 25)",
                "Part-year: clamp_unit(round_6(ia.ia130.l13 / ia.ia130.l24)); FY/NR: 0.000000",
                IA130_CITE,
                &["ia.residency", "ia.ia130.l13", "ia.ia130.l24"],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear {
                        return Value::Rate(Rate::ZERO);
                    }
                    Value::Rate(ia_ratio_6(
                        ctx.get_money("ia.ia130.l13"),
                        ctx.get_money("ia.ia130.l24"),
                    ))
                },
            )?;

            money_node(
                g,
                "ia.ia130.l26",
                "Prorated other-jurisdiction tax (Schedule IA 130 Line 26)",
                "Part-year: round_dollars(ia.ia130.l22 * ia.ia130.l25); FY/NR: $0",
                IA130_CITE,
                &["ia.residency", "ia.ia130.l22", "ia.ia130.l25"],
                |ctx| {
                    if Residency::from_ctx(ctx) != Residency::PartYear {
                        return Money::ZERO;
                    }
                    prorate_by_ratio(
                        ctx.get_money("ia.ia130.l22").non_negative(),
                        ctx.get_rate("ia.ia130.l25").unwrap_or(Rate::ZERO),
                        true,
                    )
                },
            )?;

            money_node(
                g,
                "ia.ia130.l27",
                "Out-of-State Tax Credit — Part-Year (Schedule IA 130 Line 27)",
                "Part-year: min(ia.ia130.l19, ia.ia130.l26); FY/NR: $0",
                IA130_CITE,
                &["ia.residency", "ia.ia130.l19", "ia.ia130.l26"],
                |ctx| {
                    if Residency::from_ctx(ctx) == Residency::PartYear {
                        ctx.get_money("ia.ia130.l19")
                            .min(ctx.get_money("ia.ia130.l26"))
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            let mut l15_deps = ostc_gate_deps.to_vec();
            l15_deps.extend(["ia.ia130.l23", "ia.ia130.l27"]);
            money_node(
                g,
                "ia.ia1040.l15",
                "Out-of-State Tax Credit",
                "Full-year: ia.ia130.l23; Part-year: ia.ia130.l27; Nonresident: $0 ($0 with Error if ineligible)",
                IA130_CITE,
                &l15_deps,
                |ctx| {
                    if !ctx.get_bool("ia.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    emit_ostc_errors(ctx, &elig);
                    if elig.is_blocked() {
                        return Money::ZERO;
                    }
                    match Residency::from_ctx(ctx) {
                        Residency::FullYear => ctx.get_money("ia.ia130.l23"),
                        Residency::PartYear => ctx.get_money("ia.ia130.l27"),
                        Residency::Nonresident => Money::ZERO,
                    }
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l16",
                "Balance after Out-of-State Tax Credit",
                "max(0, ia.ia1040.l14 - ia.ia1040.l15)",
                IA1040_CITE,
                &["ia.ia1040.l14", "ia.ia1040.l15"],
                |ctx| {
                    (ctx.get_money("ia.ia1040.l14") - ctx.get_money("ia.ia1040.l15")).non_negative()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l17",
                "Other credits from IA 148",
                "$0 in Tier 1/2",
                IA1040_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l18",
                "Balance after out-of-state and IA 148 credits",
                "max(0, ia.ia1040.l16 - ia.ia1040.l17)",
                IA1040_CITE,
                &["ia.ia1040.l16", "ia.ia1040.l17"],
                |ctx| {
                    (ctx.get_money("ia.ia1040.l16") - ctx.get_money("ia.ia1040.l17")).non_negative()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l19",
                "School district / EMS surtax",
                "$0 when Tier 1/2 in scope (local surtax Unsupported for FY or Dec 31 PY residents)",
                surtax_cite.clone(),
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l20",
                "Total state tax and local surtax",
                "ia.ia1040.l18 + ia.ia1040.l19",
                IA1040_CITE,
                &["ia.ia1040.l18", "ia.ia1040.l19"],
                |ctx| ctx.get_money("ia.ia1040.l18") + ctx.get_money("ia.ia1040.l19"),
            )?;

            money_node(
                g,
                "ia.ia1040.l21",
                "Contributions",
                "$0 in Tier 1",
                IA1040_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;

            money_node(
                g,
                "ia.ia1040.l22",
                "Total state tax, local tax, and contributions",
                "ia.ia1040.l20 + ia.ia1040.l21",
                IA1040_CITE,
                &["ia.ia1040.l20", "ia.ia1040.l21"],
                |ctx| ctx.get_money("ia.ia1040.l20") + ctx.get_money("ia.ia1040.l21"),
            )?;

            // Payments & Balance
            let mut wh_deps: Vec<&str> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
            money_node(
                g,
                "ia.ia1040.l28",
                "Iowa income tax withheld",
                "sum of W-2 box 17 and 1099/W-2G IA state withholding",
                IA1040_PMT_CITE,
                &wh_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "IA") + sum_state_1099_withholding(ctx, "IA"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l29",
                "Estimated and other payments",
                "ia.estimated_payments",
                IA1040_PMT_CITE,
                &["ia.estimated_payments"],
                |ctx| {
                    ctx.get_money("ia.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l30",
                "Total refundable credits and payments",
                "ia.ia1040.l28 + ia.ia1040.l29",
                IA1040_PMT_CITE,
                &["ia.ia1040.l28", "ia.ia1040.l29"],
                |ctx| ctx.get_money("ia.ia1040.l28") + ctx.get_money("ia.ia1040.l29"),
            )?;

            money_node(
                g,
                "ia.ia1040.l31a",
                "Amount overpaid",
                "max(0, ia.ia1040.l30 - ia.ia1040.l22)",
                IA1040_PMT_CITE,
                &["ia.ia1040.l30", "ia.ia1040.l22"],
                |ctx| {
                    (ctx.get_money("ia.ia1040.l30") - ctx.get_money("ia.ia1040.l22")).non_negative()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l32",
                "Amount refunded",
                "ia.ia1040.l31a",
                IA1040_PMT_CITE,
                &["ia.ia1040.l31a"],
                |ctx| ctx.get_money("ia.ia1040.l31a"),
            )?;

            money_node(
                g,
                "ia.ia1040.l34",
                "Amount of tax you owe",
                "max(0, ia.ia1040.l22 - ia.ia1040.l30)",
                IA1040_PMT_CITE,
                &["ia.ia1040.l22", "ia.ia1040.l30"],
                |ctx| {
                    (ctx.get_money("ia.ia1040.l22") - ctx.get_money("ia.ia1040.l30")).non_negative()
                },
            )?;

            money_node(
                g,
                "ia.ia1040.l37",
                "Total amount due",
                "ia.ia1040.l34",
                IA1040_PMT_CITE,
                &["ia.ia1040.l34"],
                |ctx| ctx.get_money("ia.ia1040.l34"),
            )?;

            // Summary nodes
            money_node(
                g,
                "ia.summary.agi",
                "Iowa Federal AGI reference",
                "ia.ia1040.l1c",
                IA1040_CITE,
                &["ia.ia1040.l1c"],
                |ctx| ctx.get_money("ia.ia1040.l1c"),
            )?;

            money_node(
                g,
                "ia.summary.taxable_income",
                "Iowa taxable income",
                "max(0, ia.ia1040.l4)",
                IA1040_CITE,
                &["ia.ia1040.l4"],
                |ctx| ctx.get_money("ia.ia1040.l4").non_negative(),
            )?;

            money_node(
                g,
                "ia.summary.total_tax",
                "Iowa total tax after credits",
                "ia.ia1040.l20",
                IA1040_CITE,
                &["ia.ia1040.l20"],
                |ctx| ctx.get_money("ia.ia1040.l20"),
            )?;

            money_node(
                g,
                "ia.summary.refund_or_owed",
                "Iowa refund or amount owed",
                "ia.ia1040.l30 - ia.ia1040.l22",
                IA1040_PMT_CITE,
                &["ia.ia1040.l30", "ia.ia1040.l22"],
                |ctx| ctx.get_money("ia.ia1040.l30") - ctx.get_money("ia.ia1040.l22"),
            )?;

            // Scope gate
            let low_inc_cite = low_inc.source.clone();
            node(
                g,
                "ia.scope",
                "Iowa Tier 2 scope validation",
                "Validates residency values, MFJ mixed residency, surtax boundary, low-income alternate tax boundary, and unsupported flags",
                IA1040_CITE,
                &[
                    "ia.residency",
                    "ia.nr.joint_mixed_residency",
                    "ia.local_tax_applicable",
                    "ia.unsupported.*",
                    "ia.ia1040.l14",
                    "ia.ia1040.l12",
                    "ia.ia1040.l4",
                    "ia.ia1040.l1d",
                    "ia.ia1040.l1e",
                    "ia.ia1040.l1f",
                    "us.f1040.l13b",
                    "us.f1040.charity_non_itemizer",
                    "ia.sch1.l5b",
                    "ia.sch1.l7b",
                    "us.filing_status",
                    "us.taxpayer.dob",
                    "us.spouse.dob",
                    "us.taxpayer.can_be_claimed_as_dependent",
                ],
                move |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("ia.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res.trim(),
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            "Unrecognized Iowa residency status (expected full_year_resident, part_year_resident, or nonresident)",
                            vec!["ia.residency".to_string()],
                            Some(IA126_CITE.to_string()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ia.nr.joint_mixed_residency") {
                        ctx.emit_unsupported(
                            "Married Filing Jointly returns where spouses have different Iowa residency statuses require per-spouse IA 126 allocation and are outside Tier 2 scope",
                            vec!["ia.nr.joint_mixed_residency".to_string()],
                            Some(IA126_CITE.to_string()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ia.local_tax_applicable")
                        && Residency::from_ctx(ctx) != Residency::Nonresident
                    {
                        ctx.emit_unsupported(
                            "Iowa School District Surtax and county EMS Surtax (IA 1040 line 19) are outside Tier 1/2 scope",
                            vec!["ia.school_district_surtax".to_string()],
                            Some(surtax_cite.clone()),
                        );
                        in_scope = false;
                    }

                    let tax_after_ia126 = ctx.get_money("ia.ia1040.l14");
                    let reg_tax = ctx.get_money("ia.ia1040.l12");
                    if tax_after_ia126 > Money::ZERO && reg_tax > Money::ZERO {
                        let status = filing_status(ctx);
                        let is_65_plus = is_age_65_by_jan1_2027(ctx, "taxpayer")
                            || (status == "mfj" && is_age_65_by_jan1_2027(ctx, "spouse"));
                        // Iowa Code § 422.5(2)-(3) adds back SS, retirement exclusions, QBI,
                        // std/itemized deduction, Schedule 1-A, and non-itemizer charity.
                        let sch1a_addback = ctx
                            .get_money("us.f1040.l13b")
                            .max(ctx.get_money("ia.ia1040.l1f"));
                        let ia_net_for_alt = ctx.get_money("ia.ia1040.l4")
                            + ctx.get_money("ia.ia1040.l1d")
                            + ctx.get_money("ia.ia1040.l1e")
                            + sch1a_addback
                            + ctx.get_money("us.f1040.charity_non_itemizer")
                            + ctx.get_money("ia.sch1.l5b")
                            + ctx.get_money("ia.sch1.l7b");

                        let dependent_exempt =
                            ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                                && ctx.get_money("ia.ia1040.l4") < low_inc.dependent_filer_single;

                        let alt_reduces_tax = if dependent_exempt {
                            true
                        } else if status == "single" {
                            let threshold = if is_65_plus {
                                low_inc.single_mfs_65_plus
                            } else {
                                low_inc.single_mfs
                            };
                            ia_net_for_alt <= threshold
                                || (ia_net_for_alt - threshold).non_negative() < reg_tax
                        } else {
                            let threshold = if status == "mfs" {
                                if is_65_plus {
                                    low_inc.single_mfs_65_plus
                                } else {
                                    low_inc.single_mfs
                                }
                            } else if is_65_plus {
                                low_inc.mfj_hoh_qss_65_plus
                            } else {
                                low_inc.mfj_hoh_qss
                            };
                            ia_net_for_alt <= threshold
                                || eval_flat_tax(
                                    (ia_net_for_alt - threshold).non_negative(),
                                    low_inc.alternate_tax_rate,
                                )
                                .round_dollars()
                                    < reg_tax
                        };

                        if alt_reduces_tax {
                            ctx.emit_unsupported(
                                "Iowa low-income exemption, Tax Reduction Worksheet, or 4.3% alternate tax may reduce tax and is outside Tier 1/2 scope",
                                vec!["ia.alternate_tax".to_string()],
                                Some(low_inc_cite.clone()),
                            );
                            in_scope = false;
                        }
                    }

                    for (key, val) in ctx.query("ia.unsupported.*") {
                        if is_triggered_unsupported(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Iowa Tier 1/2 scope"),
                                vec![key.to_string()],
                                Some(IA1040_CITE.to_string()),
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
        register_tier1_resident_interview(registry, "ia", "Iowa", IA1040_CITE, true);
        register_tier2_ostc_interview(registry, "ia", "Iowa", IA130_CITE);

        fn is_nonresident(g: &Graph) -> bool {
            g.get_value("ia.residency").as_str() == Some("nonresident")
        }
        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("ia.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ia.other_state_credit_claimed").as_bool() == Some(true)
        }
        fn is_part_year_ostc(g: &Graph) -> bool {
            g.get_value("ia.residency").as_str() == Some("part_year_resident") && is_ostc_claimed(g)
        }
        fn is_mfj(g: &Graph) -> bool {
            g.get_value("us.filing_status").as_str() == Some("mfj")
        }

        registry.register_question(
            QuestionDef::new(
                "ia.nr.domicile_state",
                QuestionKind::Text,
                "ia",
                "Nonresident domicile state (two-letter USPS code)",
            )
            .with_topic("state_nonresident")
            .with_help("Nonresidents domiciled in Illinois (IL) are exempt from Iowa tax on Iowa W-2 wages under the Iowa-Illinois reciprocal agreement.")
            .with_condition(is_nonresident)
            .with_citation(IA126_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.ia126.ia_wages",
                QuestionKind::Money,
                "ia",
                "Iowa-source W-2 wages override (Schedule IA 126 Line 1 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Iowa-source W-2 wages. Defaults to $0 for IL-domiciled nonresidents under reciprocity, else IA W-2 wages.")
            .with_condition(is_pynr)
            .with_citation(IA126_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.ia126.ia_other_income",
                QuestionKind::Money,
                "ia",
                "Iowa-source non-wage gross income (Schedule IA 126 Lines 2-12 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Iowa-source non-wage gross income net of Schedule 1 Iowa-exempt exclusions (for part-year residents, all non-exempt income received while an IA resident plus NR IA-source income).")
            .with_condition(is_pynr)
            .with_citation(IA126_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.ia126.ia_adjustments",
                QuestionKind::Money,
                "ia",
                "Iowa-source adjustments to income (Schedule IA 126 Line 26 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Iowa-source adjustments (Schedule IA 126 Lines 17-25 Col B; excludes federal Schedule 1-A deductions).")
            .with_condition(is_pynr)
            .with_citation(IA126_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.nr.joint_mixed_residency",
                QuestionKind::Bool,
                "ia",
                "Married Filing Jointly spouses have different Iowa residency statuses",
            )
            .with_topic("state_nonresident")
            .with_help("True when filing MFJ and spouses have different Iowa residency statuses (full-year, part-year, or nonresident) requiring a per-spouse IA 126 split.")
            .with_condition(is_mfj)
            .with_citation(IA126_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.ostc.other_state_total_income",
                QuestionKind::Money,
                "ia",
                "Total gross income taxed by other jurisdiction (Schedule IA 130 Line 24)",
            )
            .with_topic("state_credits")
            .with_help("Required for part-year residents to prorate the other jurisdiction's tax; defaults to qualifying income if omitted.")
            .with_condition(is_part_year_ostc)
            .with_citation(IA130_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.ostc.pte_tax_paid",
                QuestionKind::Money,
                "ia",
                "Other-jurisdiction income tax paid by pass-through entity or mutual fund (IA 130 Line 21)",
            )
            .with_topic("state_credits")
            .with_help("Qualifying income tax imposed by the other jurisdiction and paid by your pass-through entity or mutual fund.")
            .with_condition(is_ostc_claimed)
            .with_citation(IA130_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.ostc.non_wage_income",
                QuestionKind::Bool,
                "ia",
                "Illinois income is non-wage income (business/rental/gambling)",
            )
            .with_topic("state_credits")
            .with_help("Required to claim Schedule IA 130 on Illinois-taxed non-wage income; Illinois employee W-2 wages are barred under IA-IL reciprocity.")
            .with_condition(is_ostc_claimed)
            .with_citation(IA130_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "ia",
                "Tax was paid to an out-of-state local jurisdiction or directly to a foreign country",
            )
            .with_topic("state_credits")
            .with_help("Iowa Schedule IA 130 allows out-of-state local income taxes and direct foreign income taxes (not IRC § 902/960 deemed-paid taxes).")
            .with_condition(is_ostc_claimed)
            .with_citation(IA130_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.ostc.s_corp_ia134_claimed",
                QuestionKind::Bool,
                "ia",
                "Claimed IA 134 S Corporation Apportionment Tax Credit on the same S-corp income",
            )
            .with_topic("state_credits")
            .with_help("Schedule IA 130 cannot be claimed on S corporation income for which Form IA 134 is claimed.")
            .with_condition(is_ostc_claimed)
            .with_citation(IA130_CITE),
        );

        registry.register_question(
            QuestionDef::new(
                "ia.taxpayer.is_surviving_spouse",
                QuestionKind::Bool,
                "ia",
                "Qualifying surviving spouse eligible for Iowa retirement income exclusion",
            )
            .with_citation(IA1040_SCH1_CITE),
        );
        registry.register_question(
            QuestionDef::new(
                "ia.rrb_benefits",
                QuestionKind::Money,
                "ia",
                "Taxable U.S. Railroad Retirement Board benefits included in federal taxable income",
            )
            .with_citation(IA1040_SCH1_CITE),
        );
    }
}

/// Builds the Iowa TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Iowa2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Date, Diagnostic, Severity};
    use t4a_model::Scenario;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_ia_graph() -> Graph {
        crate::cached_fed_state_graph("ia", module().as_ref()).0
    }

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let (mut graph, interview) = crate::cached_fed_state_graph("ia", module().as_ref());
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

    #[test]
    fn params_load_and_verify_ty2026_rate() {
        let p = Params::load();
        assert_eq!(p.flat_tax.over, Money::ZERO);
        assert_eq!(p.flat_tax.rate, Rate::percent("3.8").unwrap());
        assert_eq!(
            p.exemption_credits.personal_single_mfs_qss,
            Money::from_dollars(40)
        );
        assert_eq!(
            p.exemption_credits.personal_mfj_hoh,
            Money::from_dollars(80)
        );
        assert_eq!(p.modifications.retirement_exclusion_age_min, 55);
        assert_eq!(
            p.low_income_thresholds.alternate_tax_rate,
            Rate::percent("4.3").unwrap()
        );
        assert!(!p.local_surtax.tier1_supported);

        let bad = PARAMS_TOML.replace("dependent_each", "dep_each");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn surtax_boundary_triggers_unsupported() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("ia.ia1040", &Graph::new()), Some(false));

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("ia.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ia.local_tax_applicable", Value::Bool(true));

        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ia.school_district_surtax")
        }));

        // Nonresidents owe $0 Line 19 surtax and do not trigger ia.school_district_surtax.
        g.set_value("ia.residency", Value::Enum("nonresident".into()));
        assert!(!g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ia.school_district_surtax")
        }));
    }

    #[test]
    fn fixtures_tier1_and_tier2_all_pass() {
        for fixture in [
            include_str!("../../../fixtures/states/2026/ia/ia-single-w2.toml"),
            include_str!("../../../fixtures/states/2026/ia/ia-mfj-dependents.toml"),
            include_str!("../../../fixtures/states/2026/ia/ia-senior-retirement-ss.toml"),
            include_str!("../../../fixtures/states/2026/ia/ia-investor-treasury-interest.toml"),
            include_str!("../../../fixtures/states/2026/ia/ia-resident-ostc-ne.toml"),
            include_str!("../../../fixtures/states/2026/ia/ia-part-year-resident-ia126-ia130.toml"),
            include_str!("../../../fixtures/states/2026/ia/ia-nonresident-mixed-ia126.toml"),
            include_str!("../../../fixtures/states/2026/ia/ia-nonresident-reciprocity-il.toml"),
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
            "../../../fixtures/states/2026/ia/ia-high-earner-surtax-boundary.toml"
        ));
        assert_expected_lines(&sc_unsup, &gr_unsup);
        assert!(diags_unsup.iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ia.school_district_surtax")
        }));
    }

    #[test]
    fn phase2_worked_examples_and_exact_rate_assertions() {
        // Worked Example 1: IA Nonresident (zero IA source, TX W-2 $100,000)
        let mut g1 = setup_ia_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("ia.residency", Value::Enum("nonresident".into()));
        g1.set_value("ia.nr.domicile_state", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(g1.get_value("ia.ia1040.l2").as_money(), Some(d(83_900)));
        assert_eq!(g1.get_value("ia.ia1040.l5").as_money(), Some(d(3_188)));
        assert_eq!(g1.get_value("ia.ia1040.l12").as_money(), Some(d(3_148)));
        assert_eq!(g1.get_value("ia.ia126.l27").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ia.ia126.l29").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("ia.ia126.l30").as_rate(), Some(Rate::ONE));
        assert_eq!(g1.get_value("ia.ia1040.l13").as_money(), Some(d(3_148)));
        assert_eq!(g1.get_value("ia.ia1040.l14").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("ia.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g1.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 2: IA Nonresident (IL Reciprocity Exemption, $60k IA W-2, $2,200 WH)
        let mut g2 = setup_ia_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("ia.residency", Value::Enum("nonresident".into()));
        g2.set_value("ia.nr.domicile_state", Value::Text("IL".into()));
        g2.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g2.set_value("us.w2.0.box15", Value::Text("IA".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g2.set_value("us.w2.0.box17", Value::Money(d(2_200)));
        assert_eq!(g2.get_value("ia.ia1040.l2").as_money(), Some(d(43_900)));
        assert_eq!(g2.get_value("ia.ia1040.l5").as_money(), Some(d(1_668)));
        assert_eq!(g2.get_value("ia.ia1040.l12").as_money(), Some(d(1_628)));
        assert_eq!(g2.get_value("ia.ia126.l13").as_money(), Some(Money::ZERO));
        assert_eq!(g2.get_value("ia.ia126.l29").as_rate(), Some(Rate::ZERO));
        assert_eq!(g2.get_value("ia.ia126.l30").as_rate(), Some(Rate::ONE));
        assert_eq!(g2.get_value("ia.ia1040.l13").as_money(), Some(d(1_628)));
        assert_eq!(g2.get_value("ia.ia1040.l14").as_money(), Some(Money::ZERO));
        assert_eq!(
            g2.get_value("ia.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g2.get_value("ia.summary.refund_or_owed").as_money(),
            Some(d(2_200))
        );
        // Explicit ia.ia126.ia_wages override applies even for IL nonresident
        g2.set_value("ia.ia126.ia_wages", Value::Money(d(30_000)));
        assert_eq!(g2.get_value("ia.ia126.l13").as_money(), Some(d(30_000)));
        assert_eq!(
            g2.get_value("ia.ia126.l29").as_rate(),
            Some(Rate::decimal("0.500000").unwrap())
        );

        // Worked Example 3: IA Nonresident (mixed TX $60k + IA $40k)
        let mut g3 = setup_ia_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("ia.residency", Value::Enum("nonresident".into()));
        g3.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g3.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g3.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g3.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g3.set_value("us.w2.1.box15", Value::Text("IA".into()));
        g3.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g3.set_value("us.w2.1.box17", Value::Money(d(1_200)));
        assert_eq!(
            g3.get_value("ia.ia126.l29").as_rate(),
            Some(Rate::decimal("0.400000").unwrap())
        );
        assert_eq!(
            g3.get_value("ia.ia126.l30").as_rate(),
            Some(Rate::decimal("0.600000").unwrap())
        );
        assert_eq!(g3.get_value("ia.ia126.l34").as_money(), Some(d(1_889)));
        assert_eq!(g3.get_value("ia.ia1040.l14").as_money(), Some(d(1_259)));
        assert_eq!(
            g3.get_value("ia.summary.refund_or_owed").as_money(),
            Some(d(-59))
        );

        // Worked Example 4: IA Part-Year Resident + IA 130 (MO)
        let mut g4 = setup_ia_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("ia.residency", Value::Enum("part_year_resident".into()));
        g4.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g4.set_value("us.w2.0.box15", Value::Text("MO".into()));
        g4.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g4.set_value("us.1099-int.0.box1", Value::Money(d(20_000)));
        g4.set_value("ia.ia126.ia_wages", Value::Money(d(30_000)));
        g4.set_value("ia.ia126.ia_other_income", Value::Money(d(20_000)));
        g4.set_value("ia.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("ia.ostc.other_state", Value::Text("MO".into()));
        g4.set_value("ia.ostc.qualifying_income", Value::Money(d(30_000)));
        g4.set_value("ia.ostc.other_state_total_income", Value::Money(d(60_000)));
        g4.set_value("ia.ostc.tax_paid", Value::Money(d(2_000)));
        assert_eq!(g4.get_value("ia.ia1040.l2").as_money(), Some(d(63_900)));
        assert_eq!(g4.get_value("ia.ia1040.l5").as_money(), Some(d(2_428)));
        assert_eq!(g4.get_value("ia.ia1040.l12").as_money(), Some(d(2_388)));
        assert_eq!(g4.get_value("ia.ia126.l13").as_money(), Some(d(50_000)));
        assert_eq!(
            g4.get_value("ia.ia126.l29").as_rate(),
            Some(Rate::decimal("0.625000").unwrap())
        );
        assert_eq!(
            g4.get_value("ia.ia126.l30").as_rate(),
            Some(Rate::decimal("0.375000").unwrap())
        );
        assert_eq!(g4.get_value("ia.ia1040.l13").as_money(), Some(d(896)));
        assert_eq!(g4.get_value("ia.ia1040.l14").as_money(), Some(d(1_492)));
        assert_eq!(g4.get_value("ia.ia130.l16").as_money(), Some(d(50_000)));
        assert_eq!(
            g4.get_value("ia.ia130.l17").as_rate(),
            Some(Rate::decimal("0.600000").unwrap())
        );
        assert_eq!(g4.get_value("ia.ia130.l19").as_money(), Some(d(895)));
        assert_eq!(
            g4.get_value("ia.ia130.l25").as_rate(),
            Some(Rate::decimal("0.500000").unwrap())
        );
        assert_eq!(g4.get_value("ia.ia130.l26").as_money(), Some(d(1_000)));
        assert_eq!(g4.get_value("ia.ia1040.l15").as_money(), Some(d(895)));
        assert_eq!(
            g4.get_value("ia.summary.total_tax").as_money(),
            Some(d(597))
        );

        // Worked Example 5: IA Full-Year Resident IA 130 (NE)
        let mut g5 = setup_ia_graph();
        g5.set_value("us.filing_status", Value::Enum("single".into()));
        g5.set_value("ia.residency", Value::Enum("full_year_resident".into()));
        g5.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        g5.set_value("us.w2.0.box15", Value::Text("IA".into()));
        g5.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g5.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        g5.set_value("us.w2.1.box15", Value::Text("NE".into()));
        g5.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g5.set_value("ia.other_state_credit_claimed", Value::Bool(true));
        g5.set_value("ia.ostc.other_state", Value::Text("NE".into()));
        g5.set_value("ia.ostc.qualifying_income", Value::Money(d(40_000)));
        g5.set_value("ia.ostc.tax_paid", Value::Money(d(2_500)));
        assert_eq!(g5.get_value("ia.ia126.l29").as_rate(), Some(Rate::ONE));
        assert_eq!(g5.get_value("ia.ia126.l30").as_rate(), Some(Rate::ZERO));
        assert_eq!(g5.get_value("ia.ia1040.l12").as_money(), Some(d(3_148)));
        assert_eq!(g5.get_value("ia.ia1040.l14").as_money(), Some(d(3_148)));
        assert_eq!(g5.get_value("ia.ia130.l16").as_money(), Some(d(100_000)));
        assert_eq!(
            g5.get_value("ia.ia130.l17").as_rate(),
            Some(Rate::decimal("0.400000").unwrap())
        );
        assert_eq!(g5.get_value("ia.ia130.l19").as_money(), Some(d(1_259)));
        assert_eq!(g5.get_value("ia.ia130.l23").as_money(), Some(d(1_259)));
        assert_eq!(g5.get_value("ia.ia1040.l15").as_money(), Some(d(1_259)));
        assert_eq!(
            g5.get_value("ia.summary.total_tax").as_money(),
            Some(d(1_889))
        );

        // Exact 6-decimal Rate precision: 15,432 / 125,000 = 0.123456 (12.3456%) -> l30 = 0.876544
        let mut g6 = setup_ia_graph();
        g6.set_value("us.filing_status", Value::Enum("single".into()));
        g6.set_value("ia.residency", Value::Enum("nonresident".into()));
        g6.set_value("us.w2.0.box1", Value::Money(d(109_568)));
        g6.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g6.set_value("us.w2.0.box16", Value::Money(d(109_568)));
        g6.set_value("us.w2.1.box1", Value::Money(d(15_432)));
        g6.set_value("us.w2.1.box15", Value::Text("IA".into()));
        g6.set_value("us.w2.1.box16", Value::Money(d(15_432)));
        assert_eq!(
            g6.get_value("ia.ia126.l29").as_rate(),
            Some(Rate::decimal("0.123456").unwrap())
        );
        assert_eq!(
            g6.get_value("ia.ia126.l30").as_rate(),
            Some(Rate::decimal("0.876544").unwrap())
        );

        // ROUND_HALF_UP check: 1 / 3 -> 0.333333; 2 / 3 -> 0.666667 -> l30 = 0.333333
        g6.set_value("us.w2.0.box1", Value::Money(d(10_000)));
        g6.set_value("us.w2.0.box16", Value::Money(d(10_000)));
        g6.set_value("us.w2.1.box1", Value::Money(d(20_000)));
        g6.set_value("us.w2.1.box16", Value::Money(d(20_000)));
        assert_eq!(
            g6.get_value("ia.ia126.l29").as_rate(),
            Some(Rate::decimal("0.666667").unwrap())
        );
        assert_eq!(
            g6.get_value("ia.ia126.l30").as_rate(),
            Some(Rate::decimal("0.333333").unwrap())
        );
    }

    #[test]
    fn ia126_threshold_1000_unprorated_exemptions_and_fallback() {
        // < $1,000 Iowa-source net income exempts NR/PY (Line 29 = 0.000000, Line 30 = 1.000000)
        let mut g = setup_ia_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ia.residency", Value::Enum("nonresident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(80_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(80_000)));
        g.set_value("us.w2.1.box1", Value::Money(d(999)));
        g.set_value("us.w2.1.box15", Value::Text("IA".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(999)));
        assert_eq!(g.get_value("ia.ia126.l27").as_money(), Some(d(999)));
        assert_eq!(g.get_value("ia.ia126.l29").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("ia.ia126.l30").as_rate(), Some(Rate::ONE));
        assert_eq!(g.get_value("ia.ia1040.l14").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("ia.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );

        // Exactly $1,000 is NOT exempt
        g.set_value("us.w2.1.box1", Value::Money(d(1_000)));
        g.set_value("us.w2.1.box16", Value::Money(d(1_000)));
        assert_eq!(g.get_value("ia.ia126.l27").as_money(), Some(d(1_000)));
        assert!(g.get_value("ia.ia126.l29").as_rate().unwrap() > Rate::ZERO);
        assert!(g.get_value("ia.ia1040.l14").as_money().unwrap() > Money::ZERO);

        // Adjustments reducing l27 below $1,000 also trigger the exemption
        g.set_value("ia.ia126.ia_wages", Value::Money(d(1_500)));
        g.set_value("ia.ia126.ia_adjustments", Value::Money(d(600)));
        assert_eq!(g.get_value("ia.ia126.l27").as_money(), Some(d(900)));
        assert_eq!(g.get_value("ia.ia126.l29").as_rate(), Some(Rate::ZERO));
        assert_eq!(g.get_value("ia.ia1040.l14").as_money(), Some(Money::ZERO));

        // Full unprorated Step 3 exemption credits ($80 MFJ + $40 dep = $120) before IA 126
        let mut gm = setup_ia_graph();
        gm.set_value("us.filing_status", Value::Enum("mfj".into()));
        gm.set_value("us.dependents.total", Value::Integer(1));
        gm.set_value("ia.residency", Value::Enum("nonresident".into()));
        gm.set_value("us.w2.0.box1", Value::Money(d(60_000)));
        gm.set_value("us.w2.0.box15", Value::Text("TX".into()));
        gm.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        gm.set_value("us.w2.1.box1", Value::Money(d(40_000)));
        gm.set_value("us.w2.1.box15", Value::Text("IA".into()));
        gm.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        // FTI = 100,000 - 32,200 = 67,800; tax = 2,576; Step 3 = $120 -> l12 / l33 = 2,456; credit = 2,456 * 0.6 = 1,474; l14 = 982
        assert_eq!(gm.get_value("ia.ia1040.l8").as_money(), Some(d(120)));
        assert_eq!(gm.get_value("ia.ia126.l32").as_money(), Some(d(120)));
        assert_eq!(gm.get_value("ia.ia126.l33").as_money(), Some(d(2_456)));
        assert_eq!(gm.get_value("ia.ia126.l34").as_money(), Some(d(1_474)));
        assert_eq!(gm.get_value("ia.ia1040.l14").as_money(), Some(d(982)));

        // Part-year fallback to us.f1040.l1z when no W-2 state codes present + all-source l28 <= 0 cap
        let mut gp = setup_ia_graph();
        gp.set_value("us.filing_status", Value::Enum("single".into()));
        gp.set_value("ia.residency", Value::Enum("part_year_resident".into()));
        gp.set_value("us.w2.0.box1", Value::Money(d(30_000)));
        assert_eq!(gp.get_value("ia.ia126.l13").as_money(), Some(d(30_000)));
        gp.set_value("us.f1040.l10", Value::Money(d(35_000)));
        gp.set_value("ia.ia126.ia_wages", Value::Money(d(20_000)));
        assert_eq!(gp.get_value("ia.ia126.l28").as_money(), Some(d(-5_000)));
        assert_eq!(gp.get_value("ia.ia126.l29").as_rate(), Some(Rate::ONE));
    }

    #[test]
    fn ia130_eligibility_local_foreign_pte_and_guards() {
        let mut g = setup_ia_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ia.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("IA".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        g.set_value("ia.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ia.ostc.other_state", Value::Text("NYC".into()));
        g.set_value("ia.ostc.is_local_or_foreign", Value::Bool(true));
        g.set_value("ia.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ia.ostc.tax_paid", Value::Money(d(1_000)));
        g.set_value("ia.ostc.pte_tax_paid", Value::Money(d(300)));

        // Local tax + PTE tax ARE allowed on Schedule IA 130 ($1,000 + $300 = $1,300 > limit $1,259 -> $1,259)
        assert_eq!(g.get_value("ia.ia130.l22").as_money(), Some(d(1_300)));
        assert_eq!(g.get_value("ia.ia1040.l15").as_money(), Some(d(1_259)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Direct foreign income tax is also allowed
        g.set_value("ia.ostc.other_state", Value::Text("FOREIGN".into()));
        g.set_value("ia.ostc.pte_tax_paid", Value::Money(Money::ZERO));
        assert_eq!(g.get_value("ia.ia1040.l15").as_money(), Some(d(1_000)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Nonresident claiming IA 130 emits Error + $0
        g.set_value("ia.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("ia.ia1040.l15").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ia.other_state_credit_claimed")
        }));

        // S-corp IA 134 double-dipping emits Error + $0
        g.set_value("ia.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ia.ostc.is_local_or_foreign", Value::Bool(false));
        g.set_value("ia.ostc.other_state", Value::Text("NE".into()));
        g.set_value("ia.ostc.s_corp_ia134_claimed", Value::Bool(true));
        assert_eq!(g.get_value("ia.ia1040.l15").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ia.ostc.s_corp_ia134_claimed")
        }));
        g.set_value("ia.ostc.s_corp_ia134_claimed", Value::Bool(false));

        // No-tax state (TX) emits Error + $0
        g.set_value("ia.ostc.other_state", Value::Text("TX".into()));
        assert_eq!(g.get_value("ia.ia1040.l15").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ia.ostc.other_state")
        }));

        // Reciprocal IL employee wages emit Error + $0 unless non_wage_income = true
        g.set_value("ia.ostc.other_state", Value::Text("IL".into()));
        assert_eq!(g.get_value("ia.ia1040.l15").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "ia.ostc.other_state")
        }));

        g.set_value("ia.ostc.non_wage_income", Value::Bool(true));
        assert_eq!(g.get_value("ia.ia1040.l15").as_money(), Some(d(1_000)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn tier2_conformance_invariants_and_incremental_parity() {
        let mut live = setup_ia_graph();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        live.set_value("us.taxpayer.dob", Value::Date(Date::new(1988, 5, 1)));
        live.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        live.set_value("us.eic.opt_out", Value::Bool(true));
        live.set_value("ia.residency", Value::Enum("full_year_resident".into()));
        live.set_value("ia.local_tax_applicable", Value::Bool(false));
        live.set_value("ia.other_state_credit_claimed", Value::Bool(false));
        live.set_value("us.w2.0.owner", Value::Text("taxpayer".into()));
        live.set_value("us.w2.0.box1", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("IA".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));

        let assert_parity = |g: &Graph, label: &str| {
            let mut cold = g.clone();
            cold.recompute_all();
            assert_eq!(
                g.get_value("ia.summary.total_tax"),
                cold.get_value("ia.summary.total_tax"),
                "incremental vs cold mismatch at {label}"
            );
            assert!(
                !g.get_diagnostics()
                    .iter()
                    .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported)),
                "unexpected diagnostics at {label}: {:?}",
                g.get_diagnostics()
            );
        };

        assert_parity(&live, "full_year baseline");
        let resident_tax = live.get_value("ia.summary.total_tax").as_money().unwrap();
        assert!(resident_tax > Money::ZERO);

        live.set_value("ia.residency", Value::Enum("nonresident".into()));
        assert_parity(&live, "nonresident 100k IA");
        let nr_full_tax = live.get_value("ia.summary.total_tax").as_money().unwrap();
        assert!(nr_full_tax > Money::ZERO && nr_full_tax <= resident_tax);

        live.set_value("ia.residency", Value::Enum("part_year_resident".into()));
        assert_parity(&live, "part_year transition");

        live.set_value("ia.residency", Value::Enum("full_year_resident".into()));
        live.set_value("ia.other_state_credit_claimed", Value::Bool(true));
        live.set_value("ia.ostc.other_state", Value::Text("NY".into()));
        live.set_value("ia.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("ia.ostc.tax_paid", Value::Money(d(3_000)));
        assert_parity(&live, "resident ostc NY");
        let net_with_ostc = live.get_value("ia.summary.total_tax").as_money().unwrap();
        assert!(net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax);

        live.set_value("ia.other_state_credit_claimed", Value::Bool(false));
        assert_parity(&live, "ostc cleared");
        assert_eq!(
            live.get_value("ia.summary.total_tax").as_money(),
            Some(resident_tax)
        );
    }

    #[test]
    fn scope_gates_forms_mixed_residency_and_alternate_tax() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        for expected in ["ia.ia1040", "ia.sch1", "ia.ia126", "ia.ia130"] {
            assert!(
                form_ids.iter().any(|id| id == expected),
                "missing form {expected} in {form_ids:?}"
            );
        }

        let mut g = setup_ia_graph();
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("ia.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ia.nr.joint_mixed_residency", Value::Bool(true));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ia.nr.joint_mixed_residency")
        }));
        g.set_value("ia.nr.joint_mixed_residency", Value::Bool(false));

        // Low-income alternate tax boundary triggers when l14 > 0 and net income is in the zone,
        // and clears when IA 126 reduces l14 to $0.
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1958, 5, 1)));
        g.set_value("us.w2.0.box1", Value::Money(d(23_000)));
        g.set_value("us.w2.0.box15", Value::Text("IA".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(23_000)));
        g.set_value("ia.residency", Value::Enum("full_year_resident".into()));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "ia.alternate_tax")
        }));

        g.set_value("ia.residency", Value::Enum("nonresident".into()));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        assert!(!g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "ia.alternate_tax")
        }));
    }

    #[test]
    fn interview_registers_nonresident_and_ostc_topics_and_conditions() {
        let mut reg = InterviewRegistry::new();
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        m.register_interview(&mut reg);

        g.set_value("ia.residency", Value::Enum("full_year_resident".into()));
        let fy_page = reg.get_page(Some("ia"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"ia.nr.domicile_state"));
        assert!(!fy_facts.contains(&"ia.ia126.ia_wages"));
        assert!(!fy_facts.contains(&"ia.ostc.non_wage_income"));

        g.set_value("ia.residency", Value::Enum("nonresident".into()));
        let nr_page = reg.get_page(Some("ia"), &g).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"ia.nr.domicile_state"));
        assert!(nr_facts.contains(&"ia.ia126.ia_wages"));
        assert!(nr_facts.contains(&"ia.ia126.ia_other_income"));
        assert!(nr_facts.contains(&"ia.ia126.ia_adjustments"));
        for q in nr_page.questions.iter().filter(|q| {
            matches!(
                q.fact.as_str(),
                "ia.nr.domicile_state"
                    | "ia.ia126.ia_wages"
                    | "ia.ia126.ia_other_income"
                    | "ia.ia126.ia_adjustments"
            )
        }) {
            assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
        }

        g.set_value("ia.residency", Value::Enum("part_year_resident".into()));
        g.set_value("ia.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("ia"), &g).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        for expected in [
            "ia.ostc.other_state",
            "ia.ostc.qualifying_income",
            "ia.ostc.tax_paid",
            "ia.ostc.other_state_total_income",
            "ia.ostc.pte_tax_paid",
            "ia.ostc.non_wage_income",
            "ia.ostc.is_local_or_foreign",
            "ia.ostc.s_corp_ia134_claimed",
        ] {
            assert!(ostc_facts.contains(&expected), "missing {expected}");
        }
        for q in ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("ia.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }
    }
}
