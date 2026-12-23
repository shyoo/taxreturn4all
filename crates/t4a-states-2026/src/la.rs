//! Louisiana tax year 2026 module (`la` — Form IT-540, Schedule E, Form IT-540B, and Form R-10606).
//!
//! Implements TY2026 Louisiana full-year resident (`Form IT-540`), nonresident/part-year resident
//! (`Form IT-540B`), and Credit for Taxes Paid to Other States (`Form R-10606 (1/26)` / `Schedule C`
//! Line 1) individual income tax per `research/specs/2026/la/resident.md`,
//! `research/specs/2026/la/phase2.md`, and `crates/t4a-states-2026/params/la.toml`:
//! - Flat `3%` rate (`La. R.S. 47:32(A)`, `IT-540ESi 2026`)
//! - Official TY2026 `2.7%` CPI-U indexed Standard Deduction (`$12,838` Single/MFS;
//!   `$25,676` MFJ/HOH/QSS per `RIB 26-019`) — unprorated on `Form IT-540B Line 10`
//! - Repealed `$1,000` personal/dependent/senior/blind exemptions (`$0`, Act 11 of 2024 3ES)
//! - Excess federal medical/dental itemized deduction (`Lines 9A–9D`, using TY2026 federal
//!   basic standard deduction `$16,100` / `$24,150` / `$32,200`; prorated by `IT-540B Line 9`
//!   ratio on `Line 11E` for PY/NR)
//! - `Form IT-540B` `Line 9` ratio `LA AGI / Fed AGI` **truncated toward zero** to 4 decimal
//!   places ("DO NOT ROUND UP", `1.0000` when `l8 >= l7` including `l7 == 0 < l8`)
//! - Schedule E exemptions (`01E` U.S. government obligations, `02E`–`05E` qualifying public
//!   retirement, `06E` **`$12,324`** age 65+ retirement exemption per qualifying person with
//!   `dob <= 1961-12-31` per `RIB 26-019`, `07E` 100% Social Security)
//! - `Form R-10606 (1/26)` + `Schedule C Line 1` resident-only credit for taxes paid to other
//!   U.S. states (`La. R.S. 47:33`), rounding Col 3 and Col 6 ratios to 4 decimal places
//! - `5%` refundable Louisiana EIC (`La. R.S. 47:297.8`, full-year residents only; `$0` on `IT-540B`)
//! - Explicit `Unsupported` boundaries (`la.sche.other_state_muni_interest`,
//!   `la.child_care_claimed`, `la.use_tax`, `la.ev_road_usage_fee`,
//!   `la.ostc.part_year_requires_resident_schedule_c`, and `la.unsupported.*`).

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, compute_apportionment_ratio_truncated,
    deserialize_percent_rate, eval_flat_tax, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The Louisiana TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/la.toml");

const TAX_YEAR: i32 = 2026;
const RATIO_DECIMAL_PLACES: u32 = 4;
const CITE_IT540: &str = "la-ldor.rib26-019.2026; la-ldor.it540esi.2026; la-ldor.it540.2025 & la-ldor.it540i.2025 baseline";
const CITE_IT540B: &str = "la-ldor.rib26-019.2026; la-leg.rs47-32.2026; la-ldor.it540b.2025 & la-ldor.it540bi.2025 baseline";
const CITE_R10606: &str = "la-ldor.r10606.2026 (Form R-10606 (1/26)); la-ldor.it540.2025 Sch C & la-ldor.it540i.2025 p.5 (La. R.S. 47:33) baseline";
const CITE_SCH_E: &str = "la-ldor.rib26-019.2026 ($12,324 06E); la-leg.rs47-44-1.2026; la-ldor.it540.2025 p.8 & la-ldor.it540i.2025 pp.5-9 baseline";
const CITE_RATE: &str =
    "la-leg.rs47-32.2026 (La. R.S. 47:32(A)); la-ldor.it540esi.2026; la-ldor.r1306.2026";
const CITE_STD_DED: &str = "la-ldor.rib26-019.2026 (RIB 26-019, Sept. 28, 2026)";
const CITE_MED_EXCESS: &str =
    "irs.rp-25-32.2025; la-ldor.it540.2025 & la-ldor.it540i.2025 p.2, Lines 9A-9D baseline";
const CITE_EIC: &str = "la-leg.rs47-297-8.2026 (La. R.S. 47:297.8); la-ldor.it540.2025 p.2 Line 16 & la-ldor.it540i.2025 p.3 baseline";
const CITE_PAYMENTS: &str = "la-ldor.it540esi.2026; la-ldor.it540.2025 pp.3-4 Lines 27-39 & la-ldor.it540i.2025 p.3 baseline";
const CITE_SCOPE: &str = "la-ldor.it540.2025; la-ldor.it540i.2025; la-ldor.it540bi.2025 baseline";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub primary_form: String,
    pub filing_due_date: String,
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
pub struct ByStatusMoney {
    pub source: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl ByStatusMoney {
    pub fn for_status(&self, status: Option<&str>) -> Money {
        match status.unwrap_or("single") {
            "mfj" => self.mfj,
            "mfs" => self.mfs,
            "hoh" => self.hoh,
            "qss" => self.qss,
            _ => self.single,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub personal: Money,
    pub dependent: Money,
    pub age_65_plus: Money,
    pub blind: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementExemptionParams {
    pub source: String,
    pub age_65_plus_min_age: i32,
    pub age_65_plus_max_per_person: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_gov_obligations_exempt_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub la_eic_rate: Rate,
    pub child_care_refundable_agi_cap: Money,
}

/// Verified TY2026 Louisiana tax parameters from `params/la.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: ByStatusMoney,
    pub exemptions: ExemptionsParams,
    pub medical_excess_itemized: ByStatusMoney,
    pub retirement_exemption: RetirementExemptionParams,
    pub credits: CreditsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/la.toml"))
    }
}

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
}

fn doc_bases(ctx: &EvalContext, pattern: &str) -> BTreeSet<String> {
    ctx.query(pattern)
        .into_iter()
        .filter_map(|(id, _)| {
            let index = id.split('.').nth(2)?;
            index.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
}

fn sum_us_treasury_interest(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "us.1099-int.*.box3") {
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

fn taxable_retirement_for_person(ctx: &EvalContext, person: &str) -> Money {
    let r1099_bases = doc_bases(ctx, "us.1099-r.*.**");

    let ira_node = format!("us.ira.{person}.taxable");
    let ira_absent = ctx.get(&ira_node).is_absent();
    let ira_taxable = if !ira_absent {
        ctx.get_money(&ira_node).non_negative()
    } else {
        let mut sum = Money::ZERO;
        for base in &r1099_bases {
            let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
            if owner == person && ctx.get_bool(&format!("{base}.box7.ira_sep_simple")) {
                let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
                if matches!(code, "1" | "2" | "7" | "S") {
                    sum += ctx.get_money(&format!("{base}.box2a")).non_negative();
                }
            }
        }
        sum
    };

    let mut pension_taxable = Money::ZERO;
    for base in &r1099_bases {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner == person && !ctx.get_bool(&format!("{base}.box7.ira_sep_simple")) {
            let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
            if matches!(code, "1" | "2" | "7") {
                pension_taxable += ctx.get_money(&format!("{base}.box2a")).non_negative();
            }
        }
    }

    let standalone_fallback = if person == "taxpayer" && ira_absent && r1099_bases.is_empty() {
        ctx.get_money("us.f1040.l4b").non_negative() + ctx.get_money("us.f1040.l5b").non_negative()
    } else {
        Money::ZERO
    };

    ira_taxable + pension_taxable + standalone_fallback
}

fn is_age_at_least(ctx: &EvalContext, dob_id: &str, min_age: i32) -> bool {
    ctx.get_date(dob_id)
        .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= min_age)
}

fn is_active_unsupported(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(n) => *n != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
    Unrecognized,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("la.residency").map(str::trim) {
            None | Some("" | "full_year_resident") => Self::FullYear,
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            Some(_) => Self::Unrecognized,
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
    residency: Residency,
    local_or_foreign_flag: bool,
    territory_or_foreign_code: bool,
    no_tax_jurisdiction: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("la.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let local_or_foreign_flag = ctx.get_bool("la.ostc.is_local_or_foreign");
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        // Under La. R.S. 47:33 (Form R-10606 (1/26)), Louisiana has no wage reciprocity
        // agreements and bars credit only if the other state imposes no income tax or grants
        // a nonresident reverse credit against taxes payable to Louisiana (none of the U.S.
        // reverse-credit states AZ/CA/IN/OR/VA grant nonresident reverse credit to LA residents).
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "LA"
        );
        Self {
            residency,
            local_or_foreign_flag,
            territory_or_foreign_code,
            no_tax_jurisdiction,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency != Residency::FullYear
            || self.local_or_foreign_flag
            || self.territory_or_foreign_code
            || self.no_tax_jurisdiction
    }
}

fn r10606_income_base(ctx: &EvalContext) -> Money {
    if ctx.get_bool("la.it540.l7.sch_e") {
        ctx.get_money("la.sche.l1").non_negative().round_dollars()
    } else {
        ctx.get_money("la.it540.l7").non_negative().round_dollars()
    }
}

fn money_node(
    graph: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    citation: &str,
    deps: Vec<String>,
    compute: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    graph.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(citation)],
        deps,
        move |ctx| Value::Money(compute(ctx)),
    ))
}

fn rate_node(
    graph: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    citation: &str,
    deps: Vec<String>,
    compute: impl Fn(&EvalContext) -> Rate + Send + Sync + 'static,
) -> Result<(), GraphError> {
    graph.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(citation)],
        deps,
        move |ctx| Value::Rate(compute(ctx)),
    ))
}

/// Louisiana TY2026 [`StateModule`] implementing Form IT-540, Schedule E, Form IT-540B,
/// and Form R-10606 / Schedule C.
#[derive(Debug, Default, Clone, Copy)]
pub struct Louisiana2026;

impl StateModule for Louisiana2026 {
    fn state_code(&self) -> &str {
        "la"
    }

    fn display_name(&self) -> &str {
        "Louisiana"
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
        Some("la.it540")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "la.it540",
                "Form IT-540 — Louisiana Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "la.sche",
                "Schedule E (Form IT-540) — Adjustments to Income",
            ),
            StateFormMeta::new(
                "la.it540b",
                "Form IT-540B — Louisiana Nonresident and Part-Year Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "la.r10606",
                "Form R-10606 / Schedule C — Credit for Taxes Paid to Other States",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("la.summary.total_tax".to_string()),
            refund_or_owed_line: Some("la.summary.refund_or_owed".to_string()),
            agi_line: Some("la.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form IT-540 release.
        Some(false)
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("la.it540.l39")
            .as_money()
            .unwrap_or(Money::ZERO);
        // Mailing addresses carried from la-ldor.it540i.2025 pp.1, 3-4 pending 2026 IT-540 release.
        let mailing_address = if due > Money::ZERO {
            vec![
                "Louisiana Department of Revenue".into(),
                "P.O. Box 3550".into(),
                "Baton Rouge, LA 70821-3550".into(),
            ]
        } else {
            vec![
                "Louisiana Department of Revenue".into(),
                "P.O. Box 3440".into(),
                "Baton Rouge, LA 70821-3440".into(),
            ]
        };
        let mut attachments = vec![
            "TY2026 paper Form IT-540 PDF export is disabled pending final 2026 Louisiana DOR forms.".into(),
            "Attach copies of Forms W-2 and 1099 showing Louisiana tax withheld (paperclip only; do not staple).".into(),
            "Do not submit a copy of your federal return unless requested.".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Include check or money order payable to \"Louisiana Department of Revenue\" with the last 4 digits of your SSN printed on the payment.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let params = Params::load();

        graph.register_batch(|g| {
            // Schedule E — Adjustments to Income
            money_node(
                g,
                "la.sche.l1",
                "Federal Adjusted Gross Income",
                "us.f1040.l11b (fallback us.f1040.l11a), rounded to whole dollars",
                CITE_SCH_E,
                vec!["us.f1040.l11b".into(), "us.f1040.l11a".into()],
                |ctx| fed_agi(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "la.sche.l2a",
                "Interest & dividend income from other states (post-1980)",
                "la.sche.other_state_muni_interest (Tier 1 default $0)",
                CITE_SCH_E,
                vec!["la.sche.other_state_muni_interest".into()],
                |ctx| {
                    ctx.get_money("la.sche.other_state_muni_interest")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.sche.l3",
                "Schedule E Total Income",
                "max(0, la.sche.l1 + la.sche.l2a)",
                CITE_SCH_E,
                vec!["la.sche.l1".into(), "la.sche.l2a".into()],
                |ctx| {
                    (ctx.get_money("la.sche.l1") + ctx.get_money("la.sche.l2a"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let us_gov_rate = params.retirement_exemption.us_gov_obligations_exempt_rate;
            money_node(
                g,
                "la.sche.code_01e",
                "Interest and dividends on U.S. government obligations (Code 01E)",
                "100% of U.S. Savings Bonds & Treasury obligation interest included in AGI",
                CITE_SCH_E,
                vec![
                    "us.1099-int.*.box3".into(),
                    "us.1099-int.*.box12".into(),
                    "us.1099-int.*.is_interest_net_of_premium".into(),
                    "us.1099-int.*.is_amortization_elected".into(),
                    "us.1099-int.*.previously_reported_interest".into(),
                ],
                move |ctx| {
                    sum_us_treasury_interest(ctx)
                        .mul_rate(us_gov_rate)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.sche.code_02e_05e",
                "Louisiana public & federal retirement benefits (Codes 02E-05E)",
                "la.sche.exempt_public_retirement_taxpayer + la.sche.exempt_public_retirement_spouse (if MFJ)",
                CITE_SCH_E,
                vec![
                    "us.filing_status".into(),
                    "la.sche.exempt_public_retirement_taxpayer".into(),
                    "la.sche.exempt_public_retirement_spouse".into(),
                ],
                |ctx| {
                    let tp = ctx
                        .get_money("la.sche.exempt_public_retirement_taxpayer")
                        .non_negative();
                    let sp = if ctx.get_str("us.filing_status") == Some("mfj") {
                        ctx.get_money("la.sche.exempt_public_retirement_spouse")
                            .non_negative()
                    } else {
                        Money::ZERO
                    };
                    (tp + sp).round_dollars()
                },
            )?;

            let min_age = params.retirement_exemption.age_65_plus_min_age;
            let max_per_person = params.retirement_exemption.age_65_plus_max_per_person;
            money_node(
                g,
                "la.sche.code_06e",
                "Annual retirement income exemption for taxpayers 65 or older (Code 06E)",
                "Per-person age >= 65 (dob <= 1961-12-31): min(max(0, taxable 1099-R IRA/pension - Codes 02E-05E), $12,324)",
                CITE_SCH_E,
                vec![
                    "us.filing_status".into(),
                    "us.taxpayer.dob".into(),
                    "us.spouse.dob".into(),
                    "us.ira.taxpayer.taxable".into(),
                    "us.ira.spouse.taxable".into(),
                    "us.f1040.l4b".into(),
                    "us.f1040.l5b".into(),
                    "us.1099-r.*.**".into(),
                    "la.sche.exempt_public_retirement_taxpayer".into(),
                    "la.sche.exempt_public_retirement_spouse".into(),
                ],
                move |ctx| {
                    let tp_exempt = if is_age_at_least(ctx, "us.taxpayer.dob", min_age) {
                        let tp_ret = taxable_retirement_for_person(ctx, "taxpayer");
                        let tp_pub = ctx
                            .get_money("la.sche.exempt_public_retirement_taxpayer")
                            .non_negative();
                        (tp_ret - tp_pub).non_negative().min(max_per_person)
                    } else {
                        Money::ZERO
                    };

                    let sp_exempt = if ctx.get_str("us.filing_status") == Some("mfj")
                        && is_age_at_least(ctx, "us.spouse.dob", min_age)
                    {
                        let sp_ret = taxable_retirement_for_person(ctx, "spouse");
                        let sp_pub = ctx
                            .get_money("la.sche.exempt_public_retirement_spouse")
                            .non_negative();
                        (sp_ret - sp_pub).non_negative().min(max_per_person)
                    } else {
                        Money::ZERO
                    };

                    (tp_exempt + sp_exempt).round_dollars()
                },
            )?;

            let ss_rate = params.retirement_exemption.social_security_exempt_rate;
            money_node(
                g,
                "la.sche.code_07e",
                "Taxable amount of Social Security (Code 07E)",
                "100% of us.f1040.l6b",
                CITE_SCH_E,
                vec!["us.f1040.l6b".into()],
                move |ctx| {
                    ctx.get_money("us.f1040.l6b")
                        .non_negative()
                        .mul_rate(ss_rate)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.sche.l4h",
                "Schedule E Exempt Income Total",
                "code_01e + code_02e_05e + code_06e + code_07e",
                CITE_SCH_E,
                vec![
                    "la.sche.code_01e".into(),
                    "la.sche.code_02e_05e".into(),
                    "la.sche.code_06e".into(),
                    "la.sche.code_07e".into(),
                ],
                |ctx| {
                    (ctx.get_money("la.sche.code_01e")
                        + ctx.get_money("la.sche.code_02e_05e")
                        + ctx.get_money("la.sche.code_06e")
                        + ctx.get_money("la.sche.code_07e"))
                    .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.sche.l5",
                "Louisiana Adjusted Gross Income (Schedule E)",
                "max(0, la.sche.l3 - la.sche.l4h)",
                CITE_SCH_E,
                vec!["la.sche.l3".into(), "la.sche.l4h".into()],
                |ctx| {
                    (ctx.get_money("la.sche.l3") - ctx.get_money("la.sche.l4h"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            // Form IT-540B Nonresident / Part-Year Resident Computation
            money_node(
                g,
                "la.it540b.l7",
                "Federal Adjusted Gross Income (IT-540B Line 7)",
                "max(0, round_dollars(us.f1040.l11b / l11a))",
                CITE_IT540B,
                vec!["us.f1040.l11b".into(), "us.f1040.l11a".into()],
                |ctx| fed_agi(ctx).non_negative().round_dollars(),
            )?;

            let mut it540b_l8_deps = vec![
                "la.residency".into(),
                "la.npr.la_wages".into(),
                "la.npr.la_other_income".into(),
                "us.f1040.l1z".into(),
            ];
            it540b_l8_deps.extend(STATE_W2_WAGES_DEPS.iter().map(|&s| s.to_string()));
            money_node(
                g,
                "la.it540b.l8",
                "Louisiana Adjusted Gross Income (IT-540B Line 8)",
                "For PY/NR: max(0, round_dollars(la_wages + la_other_income)); $0 for full-year",
                CITE_IT540B,
                it540b_l8_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if !res.is_py_or_nr() {
                        return Money::ZERO;
                    }
                    let la_wages = if !ctx.get("la.npr.la_wages").is_absent() {
                        ctx.get_money("la.npr.la_wages").non_negative()
                    } else {
                        match res {
                            Residency::Nonresident => sum_state_w2_wages(ctx, "LA").non_negative(),
                            Residency::PartYear => {
                                if has_any_w2_state_code(ctx) {
                                    sum_state_w2_wages(ctx, "LA").non_negative()
                                } else {
                                    ctx.get_money("us.f1040.l1z").non_negative()
                                }
                            }
                            Residency::FullYear | Residency::Unrecognized => Money::ZERO,
                        }
                    };
                    let la_other = ctx.get_money("la.npr.la_other_income");
                    (la_wages + la_other).non_negative().round_dollars()
                },
            )?;

            rate_node(
                g,
                "la.it540b.l9",
                "Ratio of Louisiana AGI to Federal AGI (IT-540B Line 9)",
                "For PY/NR: 0.0000 if l8 == 0; 1.0000 if l8 >= l7 (incl. l7 == 0 < l8); else truncate_4(l8 / l7). 1.0000 for FY",
                CITE_IT540B,
                vec![
                    "la.residency".into(),
                    "la.it540b.l7".into(),
                    "la.it540b.l8".into(),
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Rate::ONE;
                    }
                    let l8 = ctx.get_money("la.it540b.l8");
                    let l7 = ctx.get_money("la.it540b.l7");
                    if l8 <= Money::ZERO {
                        Rate::ZERO
                    } else if l8 >= l7 {
                        // La. R.S. 47:293(10): ratio is 100% when LA AGI >= Fed AGI (including Fed AGI == 0 < LA AGI).
                        Rate::ONE
                    } else {
                        compute_apportionment_ratio_truncated(
                            l8,
                            l7,
                            ApportionmentRatioConfig {
                                decimal_places: RATIO_DECIMAL_PLACES,
                                cap_at_one: true,
                            },
                        )
                    }
                },
            )?;

            // Form IT-540 / IT-540B Main Return
            money_node(
                g,
                "la.it540.l7",
                "Federal / Louisiana Adjusted Gross Income",
                "PY/NR: la.it540b.l8; FY: la.sche.l5 if Schedule E non-zero else max(0, Federal AGI)",
                CITE_IT540,
                vec![
                    "la.residency".into(),
                    "la.it540b.l8".into(),
                    "la.sche.l2a".into(),
                    "la.sche.l4h".into(),
                    "la.sche.l5".into(),
                    "us.f1040.l11b".into(),
                    "us.f1040.l11a".into(),
                ],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("la.it540b.l8").round_dollars()
                    } else if !ctx.get_money("la.sche.l2a").is_zero()
                        || !ctx.get_money("la.sche.l4h").is_zero()
                    {
                        ctx.get_money("la.sche.l5").round_dollars()
                    } else {
                        fed_agi(ctx).non_negative().round_dollars()
                    }
                },
            )?;

            let std_ded = params.standard_deduction.clone();
            money_node(
                g,
                "la.it540.l8",
                "Louisiana Standard Deduction",
                "$12,838 (Single/MFS) or $25,676 (MFJ/HoH/QSS)",
                CITE_STD_DED,
                vec!["us.filing_status".into()],
                move |ctx| std_ded.for_status(ctx.get_str("us.filing_status")),
            )?;

            money_node(
                g,
                "la.it540.l9a",
                "Federal Itemized Deductions",
                "us.scha.l18 (fallback us.scha.l17) if us.f1040.itemizes, else $0",
                CITE_MED_EXCESS,
                vec![
                    "us.f1040.itemizes".into(),
                    "us.scha.l18".into(),
                    "us.scha.l17".into(),
                ],
                |ctx| {
                    if ctx.get_bool("us.f1040.itemizes") {
                        let total = if !ctx.get("us.scha.l18").is_absent() {
                            ctx.get_money("us.scha.l18")
                        } else {
                            ctx.get_money("us.scha.l17")
                        };
                        total.non_negative().round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "la.it540.l9b",
                "Federal Itemized Deduction for Medical and Dental Expenses",
                "us.scha.l4 if us.f1040.itemizes, else $0",
                CITE_MED_EXCESS,
                vec!["us.f1040.itemizes".into(), "us.scha.l4".into()],
                |ctx| {
                    if ctx.get_bool("us.f1040.itemizes") {
                        ctx.get_money("us.scha.l4").non_negative().round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            let med_std = params.medical_excess_itemized.clone();
            money_node(
                g,
                "la.it540.l9c",
                "Federal Standard Deduction (Medical Excess Base)",
                "TY2026 Federal basic standard deduction ($16,100 Single/MFS; $32,200 MFJ/QSS; $24,150 HoH) if itemizing, else $0",
                CITE_MED_EXCESS,
                vec!["us.f1040.itemizes".into(), "us.filing_status".into()],
                move |ctx| {
                    if ctx.get_bool("us.f1040.itemizes") {
                        med_std.for_status(ctx.get_str("us.filing_status"))
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "la.it540.l9d",
                "Excess Federal Itemized Deductions (Medical/Dental)",
                "FY: max(0, l9b - l9c) if itemizing; PY/NR: round_dollars(max(0, l9b - l9c) * la.it540b.l9)",
                CITE_MED_EXCESS,
                vec![
                    "us.f1040.itemizes".into(),
                    "la.it540.l9b".into(),
                    "la.it540.l9c".into(),
                    "la.residency".into(),
                    "la.it540b.l9".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("us.f1040.itemizes") {
                        return Money::ZERO;
                    }
                    let excess =
                        (ctx.get_money("la.it540.l9b") - ctx.get_money("la.it540.l9c"))
                            .non_negative();
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        let ratio = ctx.get_rate("la.it540b.l9").unwrap_or(Rate::ZERO);
                        prorate_by_ratio(excess, ratio, true)
                    } else {
                        excess.round_dollars()
                    }
                },
            )?;

            money_node(
                g,
                "la.it540.l10",
                "Your Louisiana Taxable Income",
                "max(0, la.it540.l7 - la.it540.l8 - la.it540.l9d)",
                CITE_IT540,
                vec![
                    "la.it540.l7".into(),
                    "la.it540.l8".into(),
                    "la.it540.l9d".into(),
                ],
                |ctx| {
                    (ctx.get_money("la.it540.l7")
                        - ctx.get_money("la.it540.l8")
                        - ctx.get_money("la.it540.l9d"))
                    .non_negative()
                    .round_dollars()
                },
            )?;

            let flat_rate = params.flat_tax.rate;
            money_node(
                g,
                "la.it540.l11",
                "Your Louisiana Income Tax",
                "eval_flat_tax(la.it540.l10, 3%).round_dollars()",
                CITE_RATE,
                vec!["la.it540.l10".into()],
                move |ctx| eval_flat_tax(ctx.get_money("la.it540.l10"), flat_rate).round_dollars(),
            )?;

            // Form R-10606 (1/26) & Schedule C Line 1 — Credit for Taxes Paid to Other States
            money_node(
                g,
                "la.r10606.col2",
                "Income Earned in Other State (R-10606 Col 2)",
                "Eligible FY resident: min(max(0, qualifying_income), max(0, la.sche.l1 if Schedule E completed else la.it540.l7)); else $0",
                CITE_R10606,
                vec![
                    "la.residency".into(),
                    "la.other_state_credit_claimed".into(),
                    "la.ostc.other_state".into(),
                    "la.ostc.is_local_or_foreign".into(),
                    "la.ostc.qualifying_income".into(),
                    "la.it540.l7.sch_e".into(),
                    "la.sche.l1".into(),
                    "la.it540.l7".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("la.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    let base = r10606_income_base(ctx);
                    ctx.get_money("la.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars()
                        .min(base)
                },
            )?;

            rate_node(
                g,
                "la.r10606.col3",
                "Ratio of Income Earned (R-10606 Col 3)",
                "clamp_unit(round_4(la.r10606.col2 / max(0, la.sche.l1 if Schedule E completed else la.it540.l7)))",
                CITE_R10606,
                vec![
                    "la.r10606.col2".into(),
                    "la.it540.l7.sch_e".into(),
                    "la.sche.l1".into(),
                    "la.it540.l7".into(),
                ],
                |ctx| {
                    compute_apportionment_ratio(
                        ctx.get_money("la.r10606.col2"),
                        r10606_income_base(ctx),
                        ApportionmentRatioConfig {
                            decimal_places: RATIO_DECIMAL_PLACES,
                            cap_at_one: true,
                        },
                    )
                },
            )?;

            money_node(
                g,
                "la.r10606.col4",
                "Deductions Attributable to Other State (R-10606 Col 4)",
                "round_dollars((la.it540.l8 + la.it540.l9d) * la.r10606.col3)",
                CITE_R10606,
                vec![
                    "la.it540.l8".into(),
                    "la.it540.l9d".into(),
                    "la.r10606.col3".into(),
                ],
                |ctx| {
                    let ded = (ctx.get_money("la.it540.l8") + ctx.get_money("la.it540.l9d"))
                        .non_negative();
                    let col3 = ctx.get_rate("la.r10606.col3").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ded, col3, true)
                },
            )?;

            money_node(
                g,
                "la.r10606.col5",
                "Taxable Income Attributable to Other State (R-10606 Col 5)",
                "max(0, la.r10606.col2 - la.r10606.col4)",
                CITE_R10606,
                vec!["la.r10606.col2".into(), "la.r10606.col4".into()],
                |ctx| {
                    (ctx.get_money("la.r10606.col2") - ctx.get_money("la.r10606.col4"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            rate_node(
                g,
                "la.r10606.col6",
                "Ratio of Taxable Income Attributable to Other State (R-10606 Col 6)",
                "clamp_unit(round_4(la.r10606.col5 / max(0, la.it540.l10)))",
                CITE_R10606,
                vec!["la.r10606.col5".into(), "la.it540.l10".into()],
                |ctx| {
                    compute_apportionment_ratio(
                        ctx.get_money("la.r10606.col5"),
                        ctx.get_money("la.it540.l10"),
                        ApportionmentRatioConfig {
                            decimal_places: RATIO_DECIMAL_PLACES,
                            cap_at_one: true,
                        },
                    )
                },
            )?;

            money_node(
                g,
                "la.r10606.col7",
                "Louisiana Tax on Income Earned in Other State (R-10606 Col 7)",
                "round_dollars(la.it540.l11 * la.r10606.col6)",
                CITE_R10606,
                vec!["la.it540.l11".into(), "la.r10606.col6".into()],
                |ctx| {
                    let col6 = ctx.get_rate("la.r10606.col6").unwrap_or(Rate::ZERO);
                    prorate_by_ratio(ctx.get_money("la.it540.l11"), col6, true)
                },
            )?;

            money_node(
                g,
                "la.r10606.col8",
                "Net Tax Liability Paid to Other State (R-10606 Col 8 / Sch C Line 1A)",
                "max(0, la.ostc.tax_paid) for eligible FY resident, else $0",
                CITE_R10606,
                vec![
                    "la.residency".into(),
                    "la.other_state_credit_claimed".into(),
                    "la.ostc.other_state".into(),
                    "la.ostc.is_local_or_foreign".into(),
                    "la.ostc.tax_paid".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("la.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Money::ZERO;
                    }
                    ctx.get_money("la.ostc.tax_paid")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.r10606.col9",
                "Credit for Taxes Paid to Other States (R-10606 Col 9 / Sch C Line 1B)",
                "min(la.r10606.col7, la.r10606.col8) for eligible FY residents ($0 with Error/Unsupported if ineligible)",
                CITE_R10606,
                vec![
                    "la.residency".into(),
                    "la.other_state_credit_claimed".into(),
                    "la.ostc.other_state".into(),
                    "la.ostc.is_local_or_foreign".into(),
                    "la.r10606.col7".into(),
                    "la.r10606.col8".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("la.other_state_credit_claimed") {
                        return Money::ZERO;
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    match elig.residency {
                        Residency::Nonresident => {
                            ctx.emit_error(
                                "Louisiana Form IT-540B Schedule C-NR does not allow the Credit for Taxes Paid to Other States (La. R.S. 47:33 is resident-only)",
                                vec![
                                    "la.other_state_credit_claimed".into(),
                                    "la.residency".into(),
                                ],
                                Some(CITE_R10606.into()),
                            );
                            return Money::ZERO;
                        }
                        Residency::PartYear => {
                            ctx.emit_unsupported(
                                "Louisiana part-year residents claiming Credit for Taxes Paid to Other States require separate resident-period Form IT-540 Schedule C split verification",
                                vec!["la.ostc.part_year_requires_resident_schedule_c".into()],
                                Some(CITE_R10606.into()),
                            );
                            return Money::ZERO;
                        }
                        Residency::Unrecognized => return Money::ZERO,
                        Residency::FullYear => {}
                    }
                    if elig.local_or_foreign_flag || elig.territory_or_foreign_code {
                        let mut ids = vec!["la.other_state_credit_claimed".into()];
                        if elig.local_or_foreign_flag {
                            ids.push("la.ostc.is_local_or_foreign".into());
                        }
                        if elig.territory_or_foreign_code {
                            ids.push("la.ostc.other_state".into());
                        }
                        ctx.emit_error(
                            "Louisiana Form R-10606 applies only to income taxes paid to another U.S. state or D.C., not cities, foreign countries, or U.S. territories",
                            ids,
                            Some(CITE_R10606.into()),
                        );
                    }
                    if elig.no_tax_jurisdiction {
                        ctx.emit_error(
                            format!(
                                "Louisiana Form R-10606 does not allow a credit for {} because it does not impose a qualifying individual income tax",
                                elig.other_state
                            ),
                            vec![
                                "la.ostc.other_state".into(),
                                "la.other_state_credit_claimed".into(),
                            ],
                            Some(CITE_R10606.into()),
                        );
                    }
                    if elig.is_blocked() {
                        return Money::ZERO;
                    }
                    ctx.get_money("la.r10606.col7")
                        .min(ctx.get_money("la.r10606.col8"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l12",
                "Nonrefundable Priority 1 Credits (Schedule C Line 6)",
                "la.r10606.col9",
                CITE_R10606,
                vec!["la.r10606.col9".into()],
                |ctx| ctx.get_money("la.r10606.col9").round_dollars(),
            )?;

            money_node(
                g,
                "la.it540.l13",
                "Tax Liability After Nonrefundable Priority 1 Credits",
                "max(0, la.it540.l11 - la.it540.l12)",
                CITE_IT540,
                vec!["la.it540.l11".into(), "la.it540.l12".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l11") - ctx.get_money("la.it540.l12"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let eic_rate = params.credits.la_eic_rate;
            money_node(
                g,
                "la.it540.l16",
                "Louisiana Earned Income Credit",
                "FY: 5% of Federal EIC (us.f1040.l27a), rounded to whole dollars; $0 for PY/NR (IT-540B omits EIC)",
                CITE_EIC,
                vec!["la.residency".into(), "us.f1040.l27a".into()],
                move |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        Money::ZERO
                    } else {
                        ctx.get_money("us.f1040.l27a")
                            .non_negative()
                            .mul_rate(eic_rate)
                            .round_dollars()
                    }
                },
            )?;

            money_node(
                g,
                "la.it540.l18",
                "Total Refundable Priority 2 Credits",
                "la.it540.l16",
                CITE_EIC,
                vec!["la.it540.l16".into()],
                |ctx| ctx.get_money("la.it540.l16").round_dollars(),
            )?;

            money_node(
                g,
                "la.it540.l19",
                "Tax Liability After Refundable Priority 2 Credits",
                "max(0, la.it540.l13 - la.it540.l18)",
                CITE_IT540,
                vec!["la.it540.l13".into(), "la.it540.l18".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l13") - ctx.get_money("la.it540.l18"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l20",
                "Overpayment After Refundable Priority 2 Credits",
                "max(0, la.it540.l18 - la.it540.l13)",
                CITE_IT540,
                vec!["la.it540.l13".into(), "la.it540.l18".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l18") - ctx.get_money("la.it540.l13"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l21",
                "Nonrefundable Priority 3 Credits",
                "$0 in Tier 1 (Schedule J credits trigger Unsupported)",
                CITE_IT540,
                vec![],
                |_| Money::ZERO,
            )?;

            money_node(
                g,
                "la.it540.l22",
                "Adjusted Louisiana Income Tax",
                "max(0, la.it540.l19 - la.it540.l21)",
                CITE_IT540,
                vec!["la.it540.l19".into(), "la.it540.l21".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l19") - ctx.get_money("la.it540.l21"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l24",
                "Total Income Tax, Consumer Use Tax, & EV Road Usage Fee",
                "la.it540.l22",
                CITE_PAYMENTS,
                vec!["la.it540.l22".into()],
                |ctx| ctx.get_money("la.it540.l22").round_dollars(),
            )?;

            money_node(
                g,
                "la.it540.l25",
                "Overpayment of Refundable Priority 2 Credits",
                "la.it540.l20",
                CITE_PAYMENTS,
                vec!["la.it540.l20".into()],
                |ctx| ctx.get_money("la.it540.l20").round_dollars(),
            )?;

            let mut l27_deps = Vec::new();
            l27_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            l27_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            money_node(
                g,
                "la.it540.l27",
                "Amount of Louisiana Tax Withheld for 2026",
                "Sum of W-2 Box 17 + 1099/W-2G withholding where state = \"LA\", rounded to whole dollars",
                CITE_PAYMENTS,
                l27_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "LA") + sum_state_1099_withholding(ctx, "LA"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l28",
                "Credit Carried Forward from 2025",
                "la.credit_forward_2025",
                CITE_PAYMENTS,
                vec!["la.credit_forward_2025".into()],
                |ctx| {
                    ctx.get_money("la.credit_forward_2025")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l29",
                "Estimated Payments Made for 2026",
                "la.estimated_payments",
                CITE_PAYMENTS,
                vec!["la.estimated_payments".into()],
                |ctx| {
                    ctx.get_money("la.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l30",
                "Extension Payment",
                "la.extension_payment",
                CITE_PAYMENTS,
                vec!["la.extension_payment".into()],
                |ctx| {
                    ctx.get_money("la.extension_payment")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l31",
                "Total Refundable Tax Credits and Payments",
                "l25 + l27 + l28 + l29 + l30",
                CITE_PAYMENTS,
                vec![
                    "la.it540.l25".into(),
                    "la.it540.l27".into(),
                    "la.it540.l28".into(),
                    "la.it540.l29".into(),
                    "la.it540.l30".into(),
                ],
                |ctx| {
                    (ctx.get_money("la.it540.l25")
                        + ctx.get_money("la.it540.l27")
                        + ctx.get_money("la.it540.l28")
                        + ctx.get_money("la.it540.l29")
                        + ctx.get_money("la.it540.l30"))
                    .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l32",
                "Overpayment",
                "max(0, la.it540.l31 - la.it540.l24)",
                CITE_PAYMENTS,
                vec!["la.it540.l31".into(), "la.it540.l24".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l31") - ctx.get_money("la.it540.l24"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l38",
                "Amount to be Refunded",
                "la.it540.l32",
                CITE_PAYMENTS,
                vec!["la.it540.l32".into()],
                |ctx| ctx.get_money("la.it540.l32").round_dollars(),
            )?;

            money_node(
                g,
                "la.it540.l39",
                "Amount You Owe",
                "max(0, la.it540.l24 - la.it540.l31)",
                CITE_PAYMENTS,
                vec!["la.it540.l24".into(), "la.it540.l31".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l24") - ctx.get_money("la.it540.l31"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            // Summary nodes
            money_node(
                g,
                "la.summary.agi",
                "Louisiana Adjusted Gross Income summary",
                "la.it540.l7",
                CITE_IT540,
                vec!["la.it540.l7".into()],
                |ctx| ctx.get_money("la.it540.l7"),
            )?;

            money_node(
                g,
                "la.summary.total_tax",
                "Louisiana Total Tax summary",
                "la.it540.l24",
                CITE_IT540,
                vec!["la.it540.l24".into()],
                |ctx| ctx.get_money("la.it540.l24"),
            )?;

            money_node(
                g,
                "la.summary.refund_or_owed",
                "Louisiana Refund (+) or Amount Owed (-)",
                "la.it540.l31 - la.it540.l24",
                CITE_PAYMENTS,
                vec!["la.it540.l31".into(), "la.it540.l24".into()],
                |ctx| ctx.get_money("la.it540.l31") - ctx.get_money("la.it540.l24"),
            )?;

            // Printed Form IT-540 header/checkbox/transfer nodes
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l0.filing_status_code",
                "Filing status code (1 Single, 2 MFJ, 3 MFS, 4 HoH, 5 QSS)",
                "1..5 from us.filing_status",
                vec![Citation::new(CITE_IT540)],
                vec!["us.filing_status".into()],
                |ctx| {
                    let code = match ctx.get_str("us.filing_status") {
                        Some("mfj") => "2",
                        Some("mfs") => "3",
                        Some("hoh") => "4",
                        Some("qss") => "5",
                        _ => "1",
                    };
                    Value::Text(code.into())
                },
            ))?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l6a.tp",
                "Taxpayer 65 or older checkbox",
                "us.taxpayer.dob age_on(2026-12-31) >= 65 (dob <= 1961-12-31)",
                vec![Citation::new(CITE_IT540)],
                vec!["us.taxpayer.dob".into()],
                |ctx| Value::Bool(is_age_at_least(ctx, "us.taxpayer.dob", 65)),
            ))?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l6a.sp",
                "Spouse 65 or older checkbox",
                "mfj && us.spouse.dob age_on(2026-12-31) >= 65 (dob <= 1961-12-31)",
                vec![Citation::new(CITE_IT540)],
                vec!["us.filing_status".into(), "us.spouse.dob".into()],
                |ctx| {
                    Value::Bool(
                        ctx.get_str("us.filing_status") == Some("mfj")
                            && is_age_at_least(ctx, "us.spouse.dob", 65),
                    )
                },
            ))?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l6b",
                "Number of dependents claimed on Federal Form 1040",
                "us.dependents.total (fallback us.dependents.count)",
                vec![Citation::new(CITE_IT540)],
                vec![
                    "us.dependents.total".into(),
                    "us.dependents.count".into(),
                ],
                |ctx| {
                    let count = if !ctx.get("us.dependents.total").is_absent() {
                        ctx.get_integer("us.dependents.total")
                    } else {
                        ctx.get_integer("us.dependents.count")
                    };
                    Value::Integer(count.max(0))
                },
            ))?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l7.sch_e",
                "From Louisiana Schedule E, attached checkbox",
                "!is_py_or_nr && (la.sche.l2a != 0 || la.sche.l4h != 0)",
                vec![Citation::new(CITE_IT540)],
                vec![
                    "la.residency".into(),
                    "la.sche.l2a".into(),
                    "la.sche.l4h".into(),
                ],
                |ctx| {
                    Value::Bool(
                        !Residency::from_ctx(ctx).is_py_or_nr()
                            && (!ctx.get_money("la.sche.l2a").is_zero()
                                || !ctx.get_money("la.sche.l4h").is_zero()),
                    )
                },
            ))?;
            money_node(
                g,
                "la.it540.l23a",
                "Consumer Use Tax",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l23a.no_use_tax",
                "Line 23A No use tax due checkbox",
                "la.use_tax == 0",
                vec![Citation::new(CITE_PAYMENTS)],
                vec!["la.use_tax".into()],
                |ctx| Value::Bool(ctx.get_money("la.use_tax").is_zero()),
            ))?;
            money_node(
                g,
                "la.it540.l23b",
                "Electric and Hybrid Vehicle Road Usage Fee",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l23b.no_ev_fee",
                "Line 23B No usage fee due checkbox",
                "la.ev_road_usage_fee == 0",
                vec![Citation::new(CITE_PAYMENTS)],
                vec!["la.ev_road_usage_fee".into()],
                |ctx| Value::Bool(ctx.get_money("la.ev_road_usage_fee").is_zero()),
            ))?;
            money_node(
                g,
                "la.it540.l33",
                "Underpayment penalty",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            money_node(
                g,
                "la.it540.l34",
                "Adjusted Overpayment",
                "la.it540.l32",
                CITE_PAYMENTS,
                vec!["la.it540.l32".into()],
                |ctx| ctx.get_money("la.it540.l32"),
            )?;
            money_node(
                g,
                "la.it540.l35",
                "Total Donations (Schedule D)",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            money_node(
                g,
                "la.it540.l36",
                "Subtotal overpayment available for credit or refund",
                "la.it540.l34",
                CITE_PAYMENTS,
                vec!["la.it540.l34".into()],
                |ctx| ctx.get_money("la.it540.l34"),
            )?;
            money_node(
                g,
                "la.it540.l37",
                "Overpayment credited to 2027 income tax",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            money_node(
                g,
                "la.it540.l47",
                "Balance Due Louisiana",
                "la.it540.l39",
                CITE_PAYMENTS,
                vec!["la.it540.l39".into()],
                |ctx| ctx.get_money("la.it540.l39"),
            )?;

            // Scope guard
            g.register_derived(DerivedNodeDef::new(
                "la.scope",
                "Louisiana Tier 2 scope boundary check",
                "Validates residency values and preserves Tier 1 Unsupported boundaries (other-state muni interest, child care, use tax, EV fee, la.unsupported.*)",
                vec![Citation::new(CITE_SCOPE)],
                vec![
                    "la.residency".into(),
                    "la.sche.other_state_muni_interest".into(),
                    "la.child_care_claimed".into(),
                    "la.use_tax".into(),
                    "la.ev_road_usage_fee".into(),
                    "la.estimated_payments".into(),
                    "la.credit_forward_2025".into(),
                    "la.extension_payment".into(),
                    "la.sche.exempt_public_retirement_taxpayer".into(),
                    "la.sche.exempt_public_retirement_spouse".into(),
                    "la.unsupported.*".into(),
                ],
                |ctx| {
                    if let Some(res) = ctx.get_str("la.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res.trim(),
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            format!("Unrecognized Louisiana residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                            vec!["la.residency".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_money("la.sche.other_state_muni_interest") > Money::ZERO {
                        ctx.emit_unsupported(
                            "Louisiana Schedule E Line 2A out-of-state municipal bond interest addition is outside Tier 1 scope",
                            vec!["la.sche.other_state_muni_interest".into()],
                            Some(CITE_SCH_E.into()),
                        );
                    }

                    if ctx.get_bool("la.child_care_claimed") {
                        ctx.emit_unsupported(
                            "Louisiana Child Care / School Readiness credits (Lines 14-15, Schedule J) are outside Tier 1 scope",
                            vec!["la.child_care_claimed".into()],
                            Some("la-ldor.it540i.2025 p.15 baseline (La. R.S. 47:297.4)".into()),
                        );
                    }

                    if ctx.get_money("la.use_tax") > Money::ZERO {
                        ctx.emit_unsupported(
                            "Louisiana Consumer Use Tax (Line 23A) is outside Tier 1 scope",
                            vec!["la.use_tax".into()],
                            Some(CITE_PAYMENTS.into()),
                        );
                    }

                    if ctx.get_money("la.ev_road_usage_fee") > Money::ZERO {
                        ctx.emit_unsupported(
                            "Louisiana Electric & Hybrid Vehicle Road Usage Fee (Line 23B / Form R-19000A) is outside Tier 1 scope",
                            vec!["la.ev_road_usage_fee".into()],
                            Some(CITE_PAYMENTS.into()),
                        );
                    }

                    for money_id in [
                        "la.estimated_payments",
                        "la.credit_forward_2025",
                        "la.extension_payment",
                        "la.sche.exempt_public_retirement_taxpayer",
                        "la.sche.exempt_public_retirement_spouse",
                        "la.use_tax",
                        "la.ev_road_usage_fee",
                        "la.sche.other_state_muni_interest",
                    ] {
                        if ctx.get_money(money_id).is_negative() {
                            ctx.emit_error(
                                format!("{money_id} cannot be negative"),
                                vec![money_id.into()],
                                Some(CITE_IT540.into()),
                            );
                        }
                    }

                    for (key, val) in ctx.query("la.unsupported.*") {
                        if is_active_unsupported(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Louisiana Tier 2 scope"),
                                vec![key.to_string()],
                                Some(CITE_SCOPE.into()),
                            );
                        }
                    }

                    Value::Bool(true)
                },
            ))?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        let params = Params::load();
        register_tier1_resident_interview(
            registry,
            "la",
            "Louisiana",
            &params.regime.source,
            false,
        );
        register_tier2_ostc_interview(registry, "la", "Louisiana", CITE_R10606);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("la.residency").as_str(),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("la.other_state_credit_claimed").as_bool() == Some(true)
        }
        fn is_mfj(g: &Graph) -> bool {
            g.get_value("us.filing_status").as_str() == Some("mfj")
        }

        registry.register_question(
            QuestionDef::new(
                "la.npr.la_wages",
                QuestionKind::Money,
                "la",
                "Louisiana-sourced wages (IT-540B NPR Worksheet Line 1)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Louisiana-sourced W-2 wages; defaults to LA W-2 wages (or federal wages for part-year residents when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(CITE_IT540B),
        );

        registry.register_question(
            QuestionDef::new(
                "la.npr.la_other_income",
                QuestionKind::Money,
                "la",
                "Louisiana-sourced non-wage income net of LA adjustments (IT-540B NPR Worksheet Lines 2-20)",
            )
            .with_topic("state_nonresident")
            .with_help("Signed net Louisiana-sourced non-wage income, adjustments, and Schedule E-NR modifications (defaults to $0 for nonresidents).")
            .with_condition(is_pynr)
            .with_citation(CITE_IT540B),
        );

        registry.register_question(
            QuestionDef::new(
                "la.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "la",
                "Tax was paid to a city, county, foreign country, or U.S. territory",
            )
            .with_topic("state_credits")
            .with_help("Louisiana Form R-10606 applies only to income taxes paid to another U.S. state or D.C., not cities or foreign countries.")
            .with_condition(is_ostc_claimed)
            .with_citation(CITE_R10606),
        );

        registry.register_question(
            QuestionDef::new(
                "la.credit_forward_2025",
                QuestionKind::Money,
                "la",
                "2025 Louisiana overpayment credited forward to 2026 (Line 28)",
            )
            .with_citation(CITE_PAYMENTS),
        );

        registry.register_question(
            QuestionDef::new(
                "la.extension_payment",
                QuestionKind::Money,
                "la",
                "2026 Louisiana extension payment made with Form R-2868V (Line 30)",
            )
            .with_citation(CITE_PAYMENTS),
        );

        registry.register_question(
            QuestionDef::new(
                "la.sche.exempt_public_retirement_taxpayer",
                QuestionKind::Money,
                "la",
                "Taxpayer public/federal retirement benefits exempt under Schedule E Codes 02E-05E",
            )
            .with_citation(CITE_SCH_E),
        );

        registry.register_question(
            QuestionDef::new(
                "la.sche.exempt_public_retirement_spouse",
                QuestionKind::Money,
                "la",
                "Spouse public/federal retirement benefits exempt under Schedule E Codes 02E-05E",
            )
            .with_condition(is_mfj)
            .with_citation(CITE_SCH_E),
        );

        registry.register_question(
            QuestionDef::new(
                "la.sche.other_state_muni_interest",
                QuestionKind::Money,
                "la",
                "Post-1980 interest/dividends from non-Louisiana municipal obligations (Schedule E Line 2A)",
            )
            .with_citation(CITE_SCH_E),
        );

        registry.register_question(
            QuestionDef::new(
                "la.child_care_claimed",
                QuestionKind::Bool,
                "la",
                "Claiming Louisiana Child Care or School Readiness credits (Lines 14-15, Schedule J)",
            )
            .with_citation(&params.credits.source),
        );

        registry.register_question(
            QuestionDef::new(
                "la.use_tax",
                QuestionKind::Money,
                "la",
                "Louisiana Consumer Use Tax owed (Line 23A)",
            )
            .with_citation(CITE_PAYMENTS),
        );

        registry.register_question(
            QuestionDef::new(
                "la.ev_road_usage_fee",
                QuestionKind::Money,
                "la",
                "Louisiana Electric & Hybrid Vehicle Road Usage Fee (Line 23B)",
            )
            .with_citation(CITE_PAYMENTS),
        );
    }
}

/// Builds the Louisiana TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Louisiana2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Date, Diagnostic, Severity};
    use t4a_model::Scenario;

    #[test]
    fn params_load_and_verify_ty2026_updates() {
        let p = Params::load();
        assert_eq!(p.regime.regime, "flat_tax");
        assert_eq!(p.regime.primary_form, "IT-540");
        assert_eq!(p.flat_tax.rate, Rate::percent("3").unwrap());
        assert_eq!(p.standard_deduction.single, Money::from_dollars(12_838));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(25_676));
        assert_eq!(p.standard_deduction.mfs, Money::from_dollars(12_838));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(25_676));
        assert_eq!(p.standard_deduction.qss, Money::from_dollars(25_676));
        assert_eq!(
            p.medical_excess_itemized.single,
            Money::from_dollars(16_100)
        );
        assert_eq!(p.medical_excess_itemized.hoh, Money::from_dollars(24_150));
        assert_eq!(p.medical_excess_itemized.mfj, Money::from_dollars(32_200));
        assert_eq!(
            p.retirement_exemption.age_65_plus_max_per_person,
            Money::from_dollars(12_324)
        );
        assert_eq!(p.credits.la_eic_rate, Rate::percent("5").unwrap());

        let bad = PARAMS_TOML.replace("la_eic_rate", "la_eic_ratee");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn ty2026_worked_examples_dob_cutoff_and_boundaries() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("la.it540", &Graph::new()), Some(false));

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Worked Example 2: MFJ Senior (dob 1961-06-15) + Medical Excess ($35,000 - $32,200 = $2,800)
        g.set_value("la.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 6, 15)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(75_000)));
        g.set_value("us.f1040.l6b", Value::Money(Money::from_dollars(20_000)));
        g.set_value("us.1099-r.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.1099-r.0.box7", Value::Text("7".into()));
        g.set_value("us.1099-r.0.box7.ira_sep_simple", Value::Bool(true));
        g.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(15_000)),
        );
        g.set_value("us.f1040.itemizes", Value::Bool(true));
        g.set_value("us.scha.l4", Value::Money(Money::from_dollars(35_000)));

        assert_eq!(
            g.get_value("la.sche.code_06e").as_money(),
            Some(Money::from_dollars(12_324))
        );
        assert_eq!(
            g.get_value("la.sche.code_07e").as_money(),
            Some(Money::from_dollars(20_000))
        );
        assert_eq!(
            g.get_value("la.it540.l7").as_money(),
            Some(Money::from_dollars(42_676))
        );
        assert_eq!(
            g.get_value("la.it540.l9d").as_money(),
            Some(Money::from_dollars(2_800))
        );
        assert_eq!(
            g.get_value("la.it540.l8").as_money(),
            Some(Money::from_dollars(25_676))
        );
        assert_eq!(
            g.get_value("la.it540.l10").as_money(),
            Some(Money::from_dollars(14_200))
        );
        assert_eq!(
            g.get_value("la.it540.l11").as_money(),
            Some(Money::from_dollars(426))
        );

        // DOB cutoff boundary: 1961-12-31 eligible vs 1962-01-01 ineligible
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1961, 12, 31)));
        assert_eq!(
            g.get_value("la.sche.code_06e").as_money(),
            Some(Money::from_dollars(12_324))
        );
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1962, 1, 1)));
        assert_eq!(
            g.get_value("la.sche.code_06e").as_money(),
            Some(Money::ZERO)
        );

        // Unsupported gates: Schedule E muni interest, use tax, EV fee, child care
        g.set_value(
            "la.sche.other_state_muni_interest",
            Value::Money(Money::from_dollars(200)),
        );
        g.set_value("la.use_tax", Value::Money(Money::from_dollars(50)));
        g.set_value(
            "la.ev_road_usage_fee",
            Value::Money(Money::from_dollars(110)),
        );
        g.set_value("la.child_care_claimed", Value::Bool(true));
        let ids: Vec<String> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .flat_map(|d| d.ids)
            .collect();
        for expected in [
            "la.sche.other_state_muni_interest",
            "la.use_tax",
            "la.ev_road_usage_fee",
            "la.child_care_claimed",
        ] {
            assert!(
                ids.iter().any(|id| id == expected),
                "missing {expected} in {ids:?}"
            );
        }

        let _ = Diagnostic::info("", vec![], None);
        let _ = Scenario::from_toml_str("");
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_la_graph() -> Graph {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn phase2_forms_and_interview_registration() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert_eq!(
            form_ids,
            vec!["la.it540", "la.sche", "la.it540b", "la.r10606"]
        );
        let empty = Graph::new();
        for id in &form_ids {
            assert_eq!(m.form_required(id, &empty), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);

        // Full-year resident without OSTC does not see PY/NR or is_local_or_foreign questions
        let mut g_fy = setup_la_graph();
        g_fy.set_value("la.residency", Value::Enum("full_year_resident".into()));
        let fy_page = reg.get_page(Some("la"), &g_fy).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"la.npr.la_wages"));
        assert!(!fy_facts.contains(&"la.npr.la_other_income"));
        assert!(!fy_facts.contains(&"la.ostc.is_local_or_foreign"));

        // Nonresident sees PY/NR questions under state_nonresident topic
        let mut g_nr = setup_la_graph();
        g_nr.set_value("la.residency", Value::Enum("nonresident".into()));
        let nr_page = reg.get_page(Some("la"), &g_nr).unwrap();
        let nr_facts: Vec<&str> = nr_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(nr_facts.contains(&"la.npr.la_wages"));
        assert!(nr_facts.contains(&"la.npr.la_other_income"));
        assert!(
            nr_page
                .questions
                .iter()
                .filter(|q| q.fact.starts_with("la.npr."))
                .all(|q| q.topic.as_deref() == Some("state_nonresident"))
        );

        // Claiming OSTC exposes is_local_or_foreign under state_credits topic
        g_fy.set_value("la.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("la"), &g_fy).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"la.ostc.other_state"));
        assert!(ostc_facts.contains(&"la.ostc.qualifying_income"));
        assert!(ostc_facts.contains(&"la.ostc.tax_paid"));
        assert!(ostc_facts.contains(&"la.ostc.is_local_or_foreign"));
        assert!(
            ostc_page
                .questions
                .iter()
                .filter(|q| q.fact.starts_with("la.ostc."))
                .all(|q| q.topic.as_deref() == Some("state_credits"))
        );
    }

    #[test]
    fn phase2_worked_examples_it540b_and_truncation() {
        // Worked Example 1: LA Nonresident (zero LA source)
        let mut g1 = setup_la_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("la.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        g1.set_value("us.f1040.l27a", Value::Money(d(3_000)));
        assert_eq!(g1.get_value("la.it540b.l7").as_money(), Some(d(100_000)));
        assert_eq!(g1.get_value("la.it540b.l8").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("la.it540b.l9").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("la.it540.l10").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("la.it540.l11").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("la.it540.l16").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("la.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g1.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 2: LA Nonresident (mixed LA $40k + TX $60k, $900 WH)
        let mut g2 = setup_la_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("la.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g2.set_value("us.w2.0.box15", Value::Text("LA".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g2.set_value("us.w2.0.box17", Value::Money(d(900)));
        g2.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        assert_eq!(g2.get_value("la.it540b.l7").as_money(), Some(d(100_000)));
        assert_eq!(g2.get_value("la.it540b.l8").as_money(), Some(d(40_000)));
        assert_eq!(
            g2.get_value("la.it540b.l9").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g2.get_value("la.it540.l8").as_money(), Some(d(12_838)));
        assert_eq!(g2.get_value("la.it540.l10").as_money(), Some(d(27_162)));
        assert_eq!(g2.get_value("la.it540.l11").as_money(), Some(d(815)));
        assert_eq!(
            g2.get_value("la.summary.total_tax").as_money(),
            Some(d(815))
        );
        assert_eq!(
            g2.get_value("la.summary.refund_or_owed").as_money(),
            Some(d(85))
        );

        // Worked Example 3: LA Part-Year Truncated Ratio ($20k LA / $30k Fed = 0.6666, NOT 0.6667)
        let mut g3 = setup_la_graph();
        g3.set_value("us.filing_status", Value::Enum("single".into()));
        g3.set_value("la.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.f1040.l11b", Value::Money(d(30_000)));
        g3.set_value("us.w2.0.box15", Value::Text("LA".into()));
        g3.set_value("us.w2.0.box16", Value::Money(d(20_000)));
        g3.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g3.set_value("us.w2.1.box16", Value::Money(d(10_000)));
        g3.set_value("us.f1040.l27a", Value::Money(d(3_000)));
        assert_eq!(g3.get_value("la.it540b.l7").as_money(), Some(d(30_000)));
        assert_eq!(g3.get_value("la.it540b.l8").as_money(), Some(d(20_000)));
        assert_eq!(
            g3.get_value("la.it540b.l9").as_rate(),
            Some(Rate::new(6_666, 10_000))
        );
        assert_eq!(g3.get_value("la.it540.l10").as_money(), Some(d(7_162)));
        assert_eq!(g3.get_value("la.it540.l11").as_money(), Some(d(215)));
        assert_eq!(g3.get_value("la.it540.l16").as_money(), Some(Money::ZERO));
        assert_eq!(
            g3.get_value("la.summary.total_tax").as_money(),
            Some(d(215))
        );

        // Truncated ratio 0.6666 governs IT-540B Line 11E medical excess proration:
        // $5,000 * 0.6666 = $3,333 (whereas 0.6667 would round to $3,334).
        g3.set_value("us.f1040.itemizes", Value::Bool(true));
        g3.set_value("us.scha.l4", Value::Money(d(21_100)));
        assert_eq!(g3.get_value("la.it540.l9d").as_money(), Some(d(3_333)));

        // La. R.S. 47:293(10): l7 == 0 < l8 => ratio = 1.0000; l8 >= l7 => capped at 1.0000
        let mut g_cap = setup_la_graph();
        g_cap.set_value("us.filing_status", Value::Enum("single".into()));
        g_cap.set_value("la.residency", Value::Enum("part_year_resident".into()));
        g_cap.set_value("us.f1040.l11b", Value::Money(Money::ZERO));
        g_cap.set_value("la.npr.la_wages", Value::Money(d(15_000)));
        assert_eq!(g_cap.get_value("la.it540b.l9").as_rate(), Some(Rate::ONE));

        // Part-year fallback when NO W-2 state codes are present uses us.f1040.l1z
        let mut g_nostate = setup_la_graph();
        g_nostate.set_value("us.filing_status", Value::Enum("single".into()));
        g_nostate.set_value("la.residency", Value::Enum("part_year_resident".into()));
        g_nostate.set_value("us.f1040.l1z", Value::Money(d(45_000)));
        g_nostate.set_value("us.f1040.l11b", Value::Money(d(45_000)));
        assert_eq!(
            g_nostate.get_value("la.it540b.l8").as_money(),
            Some(d(45_000))
        );
    }

    #[test]
    fn phase2_worked_example_4_r10606_and_schedule_e_base() {
        // Worked Example 4: LA Full-Year Resident R-10606 (NY $40k, $3k paid)
        let mut g = setup_la_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("la.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("la.other_state_credit_claimed", Value::Bool(true));
        g.set_value("la.ostc.other_state", Value::Text("NY".into()));
        g.set_value("la.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("la.ostc.tax_paid", Value::Money(d(3_000)));

        assert_eq!(g.get_value("la.it540.l7").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("la.it540.l10").as_money(), Some(d(87_162)));
        assert_eq!(g.get_value("la.it540.l11").as_money(), Some(d(2_615)));
        assert_eq!(g.get_value("la.r10606.col2").as_money(), Some(d(40_000)));
        assert_eq!(
            g.get_value("la.r10606.col3").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("la.r10606.col4").as_money(), Some(d(5_135)));
        assert_eq!(g.get_value("la.r10606.col5").as_money(), Some(d(34_865)));
        assert_eq!(
            g.get_value("la.r10606.col6").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("la.r10606.col7").as_money(), Some(d(1_046)));
        assert_eq!(g.get_value("la.r10606.col9").as_money(), Some(d(1_046)));
        assert_eq!(g.get_value("la.it540.l12").as_money(), Some(d(1_046)));
        assert_eq!(
            g.get_value("la.summary.total_tax").as_money(),
            Some(d(1_569))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // R-10606 Col 3 & Col 6 use ROUND_HALF_UP (20,000 / 30,000 -> 0.6667, not 0.6666)
        g.set_value("us.f1040.l11b", Value::Money(d(30_000)));
        g.set_value("la.ostc.qualifying_income", Value::Money(d(20_000)));
        assert_eq!(
            g.get_value("la.r10606.col3").as_rate(),
            Some(Rate::new(6_667, 10_000))
        );

        // When Schedule E is completed (e.g., $2,000 Code 01E Treasury interest),
        // Col 2 & Col 3 use Schedule E Line 1 ($100,000) rather than IT-540 Line 7 ($98,000).
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("la.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("us.1099-int.0.box3", Value::Money(d(2_000)));
        assert_eq!(g.get_value("la.it540.l7.sch_e").as_bool(), Some(true));
        assert_eq!(g.get_value("la.sche.l1").as_money(), Some(d(100_000)));
        assert_eq!(g.get_value("la.it540.l7").as_money(), Some(d(98_000)));
        assert_eq!(
            g.get_value("la.r10606.col3").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
    }

    #[test]
    fn phase2_ostc_guards_and_unrecognized_residency() {
        let mut g = setup_la_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("la.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("la.other_state_credit_claimed", Value::Bool(true));
        g.set_value("la.ostc.other_state", Value::Text("NY".into()));
        g.set_value("la.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("la.ostc.tax_paid", Value::Money(d(3_000)));

        // Nonresident claiming OSTC emits Error + $0
        g.set_value("la.residency", Value::Enum("nonresident".into()));
        assert_eq!(g.get_value("la.r10606.col9").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "la.other_state_credit_claimed")
        }));

        // Part-year resident claiming OSTC emits Unsupported + $0
        g.set_value("la.residency", Value::Enum("part_year_resident".into()));
        assert_eq!(g.get_value("la.r10606.col9").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "la.ostc.part_year_requires_resident_schedule_c")
        }));

        // City / foreign tax flag emits Error + $0
        g.set_value("la.residency", Value::Enum("full_year_resident".into()));
        g.set_value("la.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("la.r10606.col9").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "la.ostc.is_local_or_foreign")
        }));

        // Foreign / territory code emits Error + $0
        g.set_value("la.ostc.is_local_or_foreign", Value::Bool(false));
        g.set_value("la.ostc.other_state", Value::Text("PR".into()));
        assert_eq!(g.get_value("la.r10606.col9").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "la.ostc.other_state")
        }));

        // No-income-tax state (TX) emits Error + $0
        g.set_value("la.ostc.other_state", Value::Text("TX".into()));
        assert_eq!(g.get_value("la.r10606.col9").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "la.ostc.other_state")
        }));

        // DC is allowed (Revenue Ruling 02-013)
        g.set_value("la.ostc.other_state", Value::Text("DC".into()));
        assert_eq!(g.get_value("la.r10606.col9").as_money(), Some(d(1_046)));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Unrecognized residency triggers Unsupported on la.residency
        g.set_value("la.other_state_credit_claimed", Value::Bool(false));
        g.set_value("la.residency", Value::Enum("foreign_visitor".into()));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "la.residency")
        }));
    }
}
