//! Kentucky tax year 2025 module (`Form 740`, `Schedule M`, `Schedule P`, `Schedule ITC`).
//!
//! Implements Tier 1 full-year resident Kentucky individual income tax (`4.0%` flat rate on
//! `ky.f740.l11`, `KRS 141.020(2)`) with Schedule M additions/subtractions (U.S. government
//! bond interest, Social Security, and `$31,110` per-taxpayer pension income exclusion), `$3,270`
//! standard deduction (`KRS 141.081`), Schedule ITC Section B personal tax credits (`$40` age 65+,
//! `$40` blind, `$20` KY National Guard), Schedule ITC Section C Family Size Tax Credit
//! (`KRS 141.066`), and mandatory `Unsupported` boundary guards for local occupational taxes
//! (`ky.local_tax`), part-year/nonresident returns (`ky.nonresident`), and other-state tax
//! credits (`ky.other_state_credit`).

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Deserializer};
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_flat_tax, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Kentucky TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ky.toml");

const F740_CITE: &str = "ky-dor.f740.2025; ky-dor.f740-instructions.2025 pp.1, 11";
const SCHM_CITE: &str = "ky-dor.sch-m.2025; ky-dor.sch-p.2025; ky-leg.krs141-019.2025";
const STD_DED_CITE: &str =
    "ky-dor.f740.2025 line 10; ky-dor.std-deduction.2025; ky-leg.krs141-081.2025";
const SCH_ITC_B_CITE: &str = "ky-dor.sch-itc.2025 Section B; ky-leg.krs141-020.2025";
const SCH_ITC_C_CITE: &str = "ky-dor.sch-itc.2025 Section C pp.2, 8; ky-leg.krs141-066.2025";
const F740_PMT_CITE: &str = "ky-dor.f740.2025 lines 31-41; ky-dor.f740-instructions.2025 p.14";

fn percent_vec<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Rate>, D::Error> {
    let items = Vec::<String>::deserialize(d)?;
    items
        .into_iter()
        .map(|s| Rate::percent(&s).map_err(serde::de::Error::custom))
        .collect()
}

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
    pub fpl_size_1: Money,
    pub fpl_size_2: Money,
    pub fpl_size_3: Money,
    pub fpl_size_4_plus: Money,
    pub max_mgi_size_1: Money,
    pub max_mgi_size_2: Money,
    pub max_mgi_size_3: Money,
    pub max_mgi_size_4_plus: Money,
    pub brackets_size_1: Vec<Money>,
    pub brackets_size_2: Vec<Money>,
    pub brackets_size_3: Vec<Money>,
    pub brackets_size_4_plus: Vec<Money>,
    #[serde(deserialize_with = "percent_vec")]
    pub percentages: Vec<Rate>,
}

impl FamilySizeTaxCreditParams {
    pub fn credit_rate(&self, family_size: i64, mgi: Money) -> Rate {
        let thresholds = match family_size {
            ..=1 => &self.brackets_size_1,
            2 => &self.brackets_size_2,
            3 => &self.brackets_size_3,
            _ => &self.brackets_size_4_plus,
        };
        for (bound, &pct) in thresholds.iter().zip(self.percentages.iter()) {
            if mgi <= *bound {
                return pct;
            }
        }
        Rate::ZERO
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalTaxParams {
    pub source: String,
    pub tier1_supported: bool,
}

/// Verified TY2025 Kentucky tax parameters from `params/ky.toml`.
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
    ctx.get_str("us.filing_status").unwrap_or("single")
}

fn is_age_65_by_year_end(ctx: &EvalContext, person: &str) -> bool {
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob.age_on(2025, 12, 31) >= 65)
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
        let age = dob.age_on(2025, 12, 31);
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

/// Kentucky TY2025 [`StateModule`] (`Form 740`).
#[derive(Debug, Clone, Default)]
pub struct Kentucky2025;

impl StateModule for Kentucky2025 {
    fn state_code(&self) -> &str {
        "ky"
    }

    fn display_name(&self) -> &str {
        "Kentucky"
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
                "ky.schm",
                "Schedule M — Kentucky Federal Adjusted Gross Income Modifications",
            ),
            StateFormMeta::new("ky.schp", "Schedule P — Kentucky Pension Income Exclusion"),
            StateFormMeta::new("ky.schitc", "Schedule ITC — Individual Tax Credits"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ky.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ky.summary.refund_or_owed".to_string()),
            agi_line: Some("ky.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "f740" | "ky740" | "ky.f740" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("ky.f740.l36")
            .as_money()
            .unwrap_or(Money::ZERO);
        // ky-dor.f740-instructions.2025 pp.10, 14, 16 (PDF pp.12, 16, 18) & ky-dor.f740.2025 p.3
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
            "Enclose Schedule KW-2 if claiming Kentucky income tax withholding (do not submit Forms W-2, 1099, or W-2G; retain them for your records).".into(),
            "Enclose required Kentucky schedules (Schedule M, Schedule P, Schedule ITC).".into(),
            "Enclose federal Form 1040 if you have farm, business, or rental income/loss (else check box on Form 740 p.3).".into(),
            "Sign and date Form 740 page 3 in ink (both spouses must sign if filing a joint or combined return).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Include check or money order payable to \"Kentucky State Treasurer\" with \"KY Income Tax-2025\" and your SSN on the face of your payment.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();
        let rate = p.flat_tax.rate;
        let rate_cite = p.flat_tax.source.clone();
        let std_ded = p.standard_deduction.amount_per_column;
        let pension_cap = p.modifications.pension_exclusion_per_taxpayer;
        let ptc = p.personal_tax_credits.clone();
        let fstc = p.family_size_tax_credit.clone();
        let local_cite = p.local_tax.source.clone();

        graph.register_batch(|g| {
            // Line 5: Federal AGI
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
                &["us.filing_status", "us.1099-r.*.**"],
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

            money_node(
                g,
                "ky.f740.l9",
                "Kentucky Adjusted Gross Income",
                "ky.f740.l7 - ky.f740.l8",
                F740_CITE,
                &["ky.f740.l7", "ky.f740.l8"],
                |ctx| ctx.get_money("ky.f740.l7") - ctx.get_money("ky.f740.l8"),
            )?;

            money_node(
                g,
                "ky.f740.l10",
                "Kentucky standard deduction",
                "$3,270 per column",
                STD_DED_CITE,
                &[],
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
                "Tax Computation (4.0%)",
                "max(0, ky.f740.l11) * 4.0%",
                rate_cite,
                &["ky.f740.l11"],
                move |ctx| eval_flat_tax(ctx.get_money("ky.f740.l11"), rate).round_dollars(),
            )?;

            money_node(
                g,
                "ky.f740.l13",
                "Lump-sum / farm income averaging tax",
                "$0 in Tier 1",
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

            money_node(
                g,
                "ky.f740.l15",
                "Schedule ITC Section A credits",
                "$0 in Tier 1",
                F740_CITE,
                &[],
                |_ctx| Money::ZERO,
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
                "$40 age 65+ + $40 blind + $20 KY National Guard per spouse (capped at $100/$200)",
                SCH_ITC_B_CITE,
                &[
                    "us.filing_status",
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
                    if is_mfj {
                        total.min(ptc.mfj_cap)
                    } else {
                        total.min(ptc.per_person_cap)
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
                SCH_ITC_C_CITE,
                &[
                    "us.filing_status",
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

            let fstc_calc = fstc.clone();
            money_node(
                g,
                "ky.f740.l21",
                "Family Size Tax Credit",
                "round(ky.f740.l19 * family_size_pct(l20, MGI))",
                SCH_ITC_C_CITE,
                &["ky.f740.l19", "ky.f740.l20", "ky.f740.l5", "ky.schm.l1", "ky.f740.l9"],
                move |ctx| {
                    let tax = ctx.get_money("ky.f740.l19");
                    if tax <= Money::ZERO {
                        return Money::ZERO;
                    }
                    let size = ctx.get_integer("ky.f740.l20");
                    let mgi = (ctx.get_money("ky.f740.l5").non_negative()
                        + ctx.get_money("ky.schm.l1"))
                    .max(ctx.get_money("ky.f740.l9").non_negative());
                    let pct = fstc_calc.credit_rate(size, mgi);
                    tax.mul_rate(pct).round_dollars()
                },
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

            // Printed Form 740 checkboxes and transfer lines
            node(
                g,
                "ky.f740.l0.filing.single",
                "Filing status checkbox 1: Single",
                "us.filing_status in [single, hoh, qss]",
                F740_CITE,
                &["us.filing_status"],
                |ctx| Value::Bool(matches!(filing_status(ctx), "" | "single" | "hoh" | "qss")),
            )?;
            node(
                g,
                "ky.f740.l0.filing.combined",
                "Filing status checkbox 2: Married, filing separately on this combined return",
                "false in Tier 1",
                F740_CITE,
                &[],
                |_ctx| Value::Bool(false),
            )?;
            node(
                g,
                "ky.f740.l0.filing.joint",
                "Filing status checkbox 3: Married, filing joint return",
                "us.filing_status == \"mfj\"",
                F740_CITE,
                &["us.filing_status"],
                |ctx| Value::Bool(filing_status(ctx) == "mfj"),
            )?;
            node(
                g,
                "ky.f740.l0.filing.separate",
                "Filing status checkbox 4: Married, filing separate returns",
                "us.filing_status == \"mfs\"",
                F740_CITE,
                &["us.filing_status"],
                |ctx| Value::Bool(filing_status(ctx) == "mfs"),
            )?;

            for n in 1..=4_i64 {
                node(
                    g,
                    format!("ky.f740.l20.s{n}"),
                    format!("Family size checkbox {n}"),
                    format!("ky.f740.l20 == {n}"),
                    SCH_ITC_C_CITE,
                    &["ky.f740.l20"],
                    move |ctx| Value::Bool(ctx.get_integer("ky.f740.l20") == n),
                )?;
            }

            let fstc_dec = fstc.clone();
            node(
                g,
                "ky.f740.l21.decimal",
                "Family Size Tax Credit decimal factor",
                "decimal representation of Schedule ITC credit_rate",
                SCH_ITC_C_CITE,
                &["ky.f740.l19", "ky.f740.l20", "ky.f740.l5", "ky.schm.l1", "ky.f740.l9"],
                move |ctx| {
                    let tax = ctx.get_money("ky.f740.l19");
                    let pct = if tax <= Money::ZERO {
                        Rate::ZERO
                    } else {
                        let size = ctx.get_integer("ky.f740.l20");
                        let mgi = (ctx.get_money("ky.f740.l5").non_negative()
                            + ctx.get_money("ky.schm.l1"))
                        .max(ctx.get_money("ky.f740.l9").non_negative());
                        fstc_dec.credit_rate(size, mgi)
                    };
                    let whole = (pct.numerator() * 100 + pct.denominator() / 2) / pct.denominator();
                    Value::Text(format!("{}.{:02}", whole / 100, whole % 100))
                },
            )?;
            let fstc_pct = fstc.clone();
            node(
                g,
                "ky.f740.l21.pct",
                "Family Size Tax Credit percentage",
                "whole percentage integer of Schedule ITC credit_rate",
                SCH_ITC_C_CITE,
                &["ky.f740.l19", "ky.f740.l20", "ky.f740.l5", "ky.schm.l1", "ky.f740.l9"],
                move |ctx| {
                    let tax = ctx.get_money("ky.f740.l19");
                    let pct = if tax <= Money::ZERO {
                        Rate::ZERO
                    } else {
                        let size = ctx.get_integer("ky.f740.l20");
                        let mgi = (ctx.get_money("ky.f740.l5").non_negative()
                            + ctx.get_money("ky.schm.l1"))
                        .max(ctx.get_money("ky.f740.l9").non_negative());
                        fstc_pct.credit_rate(size, mgi)
                    };
                    let whole = (pct.numerator() * 100 + pct.denominator() / 2) / pct.denominator();
                    Value::Text(format!("{whole}"))
                },
            )?;

            money_node(
                g,
                "ky.f740.l35",
                "Total penalties, interest, and checkoff contributions",
                "$0 in Tier 1",
                F740_PMT_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "ky.f740.l39",
                "Total fund contributions from overpayment",
                "$0 in Tier 1",
                F740_PMT_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;
            money_node(
                g,
                "ky.f740.l40",
                "Overpayment credited to 2026 estimated tax",
                "$0 in Tier 1",
                F740_PMT_CITE,
                &[],
                |_ctx| Money::ZERO,
            )?;
            node(
                g,
                "ky.f740.l0.no_fed_copy",
                "Check if not required to enclose complete copy of federal Form 1040",
                "no farm, business, or rental income or loss (us.sch1.l3 == 0 && l5 == 0 && l6 == 0)",
                F740_PMT_CITE,
                &["us.sch1.l3", "us.sch1.l5", "us.sch1.l6"],
                |ctx| {
                    Value::Bool(
                        ctx.get_money("us.sch1.l3").is_zero()
                            && ctx.get_money("us.sch1.l5").is_zero()
                            && ctx.get_money("us.sch1.l6").is_zero(),
                    )
                },
            )?;

            // Scope gate
            node(
                g,
                "ky.scope",
                "Kentucky Tier 1 scope validation",
                "Validates full-year resident status, local occupational tax boundary, other-state credits, and unsupported flags",
                F740_CITE,
                &[
                    "ky.residency",
                    "ky.local_tax_applicable",
                    "ky.other_state_credit_claimed",
                    "ky.itemizes_deductions",
                    "ky.pre1998_gov_pension",
                    "ky.tier2_rrb",
                    "ky.unsupported.*",
                    "us.w2.*.box15",
                    "us.w2.*.box19",
                ],
                move |ctx| {
                    if let Some(res) = ctx.get_str("ky.residency")
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            "Part-year resident and nonresident Kentucky returns (Form 740-NP) are outside Tier 1 scope",
                            vec!["ky.nonresident".to_string()],
                            Some("ky-dor.f740-np-instructions.2025".to_string()),
                        );
                    }

                    if ctx.get_bool("ky.local_tax_applicable")
                        || sum_kentucky_local_withholding(ctx) > Money::ZERO
                    {
                        ctx.emit_unsupported(
                            "Kentucky local occupational/license taxes are outside Tier 1 scope",
                            vec!["ky.local_tax".to_string()],
                            Some(local_cite.clone()),
                        );
                    }

                    if ctx.get_bool("ky.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Kentucky Schedule ITC Section A credit for taxes paid to another state is outside Tier 1 scope",
                            vec!["ky.other_state_credit".to_string()],
                            Some("ky-dor.sch-itc.2025 p.4".to_string()),
                        );
                    }

                    if ctx.get_bool("ky.itemizes_deductions") {
                        ctx.emit_unsupported(
                            "Kentucky Schedule A itemized deductions are outside Tier 1 scope",
                            vec!["ky.schedule_a".to_string()],
                            Some(F740_CITE.to_string()),
                        );
                    }

                    if ctx.get_bool("ky.pre1998_gov_pension") || ctx.get_bool("ky.tier2_rrb") {
                        ctx.emit_unsupported(
                            "Kentucky Schedule P pre-1998 government pension exemption and Tier 2 RRB exclusion are outside Tier 1 scope",
                            vec!["ky.schedule_p".to_string()],
                            Some(SCHM_CITE.to_string()),
                        );
                    }

                    for (key, _) in ctx.query("ky.unsupported.*") {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Kentucky Tier 1 scope"),
                            vec![key.to_string()],
                            Some(F740_CITE.to_string()),
                        );
                    }

                    Value::Bool(true)
                },
            )?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "ky", "Kentucky", F740_CITE, true);
        for (fact, kind, label, cite) in [
            (
                "ky.oos_muni_interest",
                QuestionKind::Money,
                "Interest on municipal bonds issued by other states",
                SCHM_CITE,
            ),
            (
                "ky.taxpayer.ky_national_guard",
                QuestionKind::Bool,
                "Taxpayer was a member of the Kentucky National Guard on Dec. 31, 2025",
                SCH_ITC_B_CITE,
            ),
            (
                "ky.spouse.ky_national_guard",
                QuestionKind::Bool,
                "Spouse was a member of the Kentucky National Guard on Dec. 31, 2025",
                SCH_ITC_B_CITE,
            ),
            (
                "ky.itemizes_deductions",
                QuestionKind::Bool,
                "Elect Kentucky Schedule A itemized deductions instead of $3,270 standard deduction",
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
        ] {
            registry
                .register_question(QuestionDef::new(fact, kind, "ky", label).with_citation(cite));
        }
    }
}

/// Builds the Kentucky TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Kentucky2025)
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
        m.register_rules(&mut graph).expect("ky register_rules");
        m.register_interview(&mut interview);
        scenario.populate_graph(&mut graph);

        let mut diags = graph.get_diagnostics();
        let behind_boundary = |id: &str| {
            scenario
                .meta
                .expected_unsupported
                .iter()
                .any(|e| id.starts_with(&format!("{e}.")))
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
            let matched = if let Ok(expected_money) = expected_str.parse::<Money>()
                && val.as_money() == Some(expected_money)
            {
                true
            } else if let Ok(expected_int) = expected_str.parse::<i64>()
                && val.as_integer() == Some(expected_int)
            {
                true
            } else {
                false
            };
            assert!(
                matched,
                "line {line_id} mismatch in {}: expected {expected_str:?}, got {val:?}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.flat_tax.rate, Rate::percent("4").unwrap());
        assert_eq!(
            p.standard_deduction.amount_per_column,
            Money::from_dollars(3_270)
        );
        assert_eq!(
            p.modifications.pension_exclusion_per_taxpayer,
            Money::from_dollars(31_110)
        );
        assert_eq!(p.family_size_tax_credit.brackets_size_1.len(), 10);
        assert_eq!(p.family_size_tax_credit.brackets_size_2.len(), 10);
        assert_eq!(p.family_size_tax_credit.brackets_size_3.len(), 10);
        assert_eq!(p.family_size_tax_credit.brackets_size_4_plus.len(), 10);
        assert_eq!(p.family_size_tax_credit.percentages.len(), 10);
        assert!(!p.local_tax.tier1_supported);

        let bad = PARAMS_TOML.replace("amount_per_column", "std_ded");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ky/ky-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents_family_credit() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ky/ky-mfj-dependents-family-credit.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_pension_exclusion() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ky/ky-senior-pension-exclusion.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_interest() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ky/ky-investor-treasury-interest.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_local_boundary() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ky/ky-high-earner-local-boundary.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["ky.local_tax".to_string()]);
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }
}
