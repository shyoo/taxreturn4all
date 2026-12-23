//! Full-year resident California Form 540 and Schedule CA (2025).
//! Rules were checked against the cached FTB 540 booklet, including its revised Schedule CA.
use crate::{FilingStatus, Params};
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};

const F540: &str = "FTB 540 Booklet (2025) pp.12-21, Form 540 lines 6-115";
const LINE_71: &str = "FTB 540 Booklet (2025) p.16, Line 71: W-2, W-2G, 1099-DIV, 1099-INT, 1099-K, 1099-MISC, 1099-NEC, 1099-OID, 1099-R";
const SCHCA: &str = "FTB 540 Booklet (2025) pp.58-68, Schedule CA (540) instructions";
pub(crate) const STATUS: &[&str] = &["ca.filing_status", "us.filing_status"];

/// California TY2025 full-year resident module. Form 540NR is explicitly unsupported.
pub struct California2025;

impl StateModule for California2025 {
    fn state_code(&self) -> &str {
        "ca"
    }
    fn display_name(&self) -> &str {
        "California"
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
        Some("ca.f540")
    }
    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ca.f540",
                "Form 540 — California Resident Income Tax Return",
            ),
            StateFormMeta::new("ca.schca", "Schedule CA (540) — California Adjustments"),
            StateFormMeta::new(
                "ca.f540nr",
                "Form 540NR — California Nonresident or Part-Year Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "ca.schcanr",
                "Schedule CA (540NR) — California Adjustments — Nonresidents or Part-Year Residents",
            ),
            StateFormMeta::new(
                "ca.f3801",
                "Form FTB 3801 — Passive Activity Loss Limitations",
            ),
            StateFormMeta::new(
                "ca.f3885a",
                "Form FTB 3885A — Depreciation and Amortization Adjustments",
            ),
            StateFormMeta::new(
                "ca.schp",
                "Schedule P (540) — Alternative Minimum Tax and Credit Limitations",
            ),
            StateFormMeta::new(
                "ca.schd",
                "Schedule D (540) — California Capital Gain or Loss Adjustment",
            ),
        ]
    }
    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        graph.register_batch(register)
    }
    fn register_interview(&self, registry: &mut InterviewRegistry) {
        registry.add_section("california", "California resident return");
        crate::hoh::interview(registry);
        crate::rental::interview(registry);
        crate::charity::interview(registry);
        crate::schd::interview(registry);
        // Derive the input catalog from the same dependency declarations used by recomputation.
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
                    id.starts_with("ca.")
                        && !id.contains('*')
                        && !catalog.derived_defs().contains_key(*id)
                })
                // FTB 3532 inputs carry their own kinds, choices and help (crate::hoh).
                .filter(|id| !id.starts_with("ca.ftb3532."))
                .filter(|id| {
                    !id.starts_with("ca.rental.")
                        && !id.starts_with("ca.ftb3885a.")
                        && !id.starts_with("ca.ftb3801.")
                        && !id.starts_with("ca.charity.")
                        && !id.starts_with("ca.charity_carryover.")
                        && !id.starts_with("ca.schd.")
                        && !id.starts_with("ca.capital_loss.")
                        && !id.starts_with("ca.capital_sales.")
                        && *id != "ca.hsa.capital_gain"
                        && *id != "ca.hsa.capital_loss"
                })
                .cloned()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect()
        });
        for id in ids {
            let kind = if id.ends_with("count")
                || id.ends_with("days_in_ca")
                || id.ends_with("months_in_ca")
            {
                QuestionKind::Count
            } else if id.ends_with("from") || id.ends_with("to") || id.contains("date_") {
                QuestionKind::Date
            } else if id.ends_with("domicile_state")
                || id.ends_with("military_state")
                || id.contains("nonresident_state")
            {
                QuestionKind::Text
            } else if [
                "confirmed",
                "qualifies",
                "eligible",
                "opt_out",
                "full_year",
                "calculate_",
                "is_",
                "has_",
                "paid_rent",
                "claimed_",
                "lived_",
                "itemizes",
                "zero_income",
                "full_year_filed",
                "disallowance",
                "owned_ca_real_property",
                "prior_ca_resident",
                "military",
                "apportionment_required",
                "nonresident_election",
                "ftb3840_required",
                "credit.joint_custody_hoh",
                "credit.dependent_parent",
                "credit.senior_hoh",
            ]
            .iter()
            .any(|part| id.contains(part))
            {
                QuestionKind::Bool
            } else if id.ends_with("filing_status")
                || id.ends_with("residency")
                || id.ends_with("residency_status")
                || id.ends_with("status")
                || id.ends_with("method")
            {
                QuestionKind::Choice
            } else {
                QuestionKind::Money
            };
            let label = id.replace(['.', '_'], " ");
            registry.register_question(california_question(id.clone(), kind, label));
        }
        for (id, kind, label) in [
            (
                "ca.residency",
                QuestionKind::Choice,
                "California residency (full_year_resident, part_year_resident, nonresident)",
            ),
            (
                "ca.health_coverage.full_year",
                QuestionKind::Bool,
                "Entire tax household had qualifying health coverage all year",
            ),
            (
                "ca.renters.paid_rent_half_year",
                QuestionKind::Bool,
                "Paid rent on California principal home for at least half the year",
            ),
            (
                "ca.hsa.interest",
                QuestionKind::Money,
                "Interest earned inside HSA",
            ),
            (
                "ca.hsa.dividends",
                QuestionKind::Money,
                "Taxable dividends earned inside HSA",
            ),
            (
                "ca.dependents.count",
                QuestionKind::Count,
                "Number of qualifying California dependents",
            ),
            (
                "ca.use_tax.method",
                QuestionKind::Choice,
                "Use tax method: none, lookup_table, worksheet",
            ),
        ] {
            registry.register_question(california_question(id, kind, label));
        }
        crate::f540nr::interview(registry);
        crate::interview_catalog::apply(registry);
    }
    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ca.summary.total_tax".into()),
            refund_or_owed_line: Some("ca.summary.refund_or_owed".into()),
            agi_line: Some("ca.summary.agi".into()),
        }
    }
    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        let b = |id: &str| graph.get_value(id).as_bool().unwrap_or(false);
        let is_540nr = b("ca.f540nr.required")
            || graph
                .get_value("ca.residency.status")
                .as_str()
                .is_some_and(|s| matches!(s, "nonresident" | "part_year" | "part_year_resident"));
        match form {
            "f540" => Some(!is_540nr),
            "schca" => Some(
                !is_540nr
                    && (m("ca.f540.l14") != Money::ZERO
                        || m("ca.f540.l16") != Money::ZERO
                        || m("ca.f540.l18") > m("ca.standard_deduction")),
            ),
            "schd" => Some(!is_540nr && b("ca.schd.required")),
            "f540nr" => Some(is_540nr),
            "schcanr" => Some(is_540nr),
            "f3506" => Some(!is_540nr && m("ca.f540.l40") > Money::ZERO),
            "f3514" => {
                Some(!is_540nr && (m("ca.f540.l75") > Money::ZERO || b("ca.f3514.eligible")))
            }
            // FTB 540 Booklet (2025) p.5: without a completed FTB 3532 the FTB denies HOH.
            "f3532" => Some(b("ca.f3532.required")),
            "f5805" => Some(
                !is_540nr
                    && (m("ca.f540.l114") > Money::ZERO || m("ca.f5805.penalty") > Money::ZERO),
            ),
            "f3801" => Some(
                m("ca.ftb3801.l1b") != Money::ZERO
                    || m("ca.ftb3801.l1c") != Money::ZERO
                    || m("ca.ftb3801.l3") < Money::ZERO
                    || m("ca.schca.s1.l5.b") > Money::ZERO
                    || m("ca.schca.s1.l5.c") > Money::ZERO,
            ),
            "f3885a" => Some((0..3).any(|p| {
                m(&format!("ca.ftb3885a.{p}.l8a")) > Money::ZERO
                    || m(&format!("ca.ftb3885a.{p}.l8b")) > Money::ZERO
            })),
            _ => None,
        }
    }
    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let is_540nr = graph
            .get_value("ca.f540nr.required")
            .as_bool()
            .unwrap_or(false)
            || graph
                .get_value("ca.residency.status")
                .as_str()
                .is_some_and(|s| matches!(s, "nonresident" | "part_year" | "part_year_resident"));
        let is_ca_balance_due = if is_540nr {
            graph
                .get_value("ca.f540nr.l124")
                .as_money()
                .unwrap_or(Money::ZERO)
                > Money::ZERO
        } else {
            graph
                .get_value("ca.f540.l111")
                .as_money()
                .unwrap_or(Money::ZERO)
                > Money::ZERO
        };
        let ca_address = if is_ca_balance_due {
            vec![
                "Franchise Tax Board".into(),
                "PO Box 942867".into(),
                "Sacramento CA 94267-0001".into(),
            ]
        } else {
            vec![
                "Franchise Tax Board".into(),
                "PO Box 942840".into(),
                "Sacramento CA 94240-0001".into(),
            ]
        };
        let attachments = if is_540nr {
            vec![
                "Attach Copy B of California Form(s) W-2 to Form 540NR Side 1.".into(),
                "Attach Schedule CA (540NR) and a copy of your federal return (Form 1040 and schedules).".into(),
                "Sign and date Form 540NR Side 5 in ink before mailing.".into(),
                "Keep a copy of this return for your records.".into(),
            ]
        } else {
            let mut att = vec![
                "Attach Copy B of California Form(s) W-2 to Form 540 Side 1.".into(),
                "Sign and date Form 540 Side 6 in ink before mailing.".into(),
                "Keep a copy of this return for your records.".into(),
            ];
            let schp_amt = graph
                .get_value("ca.schp.l26")
                .as_money()
                .unwrap_or(Money::ZERO);
            let f540_l40 = graph
                .get_value("ca.f540.l40")
                .as_money()
                .unwrap_or(Money::ZERO);
            if schp_amt > Money::ZERO || f540_l40 > Money::ZERO {
                att.push(
                    "Attach Schedule P (540) (computed values are shown in Forms View -> CA Schedule P (540))."
                        .into(),
                );
            }
            att
        };
        Some(StateCover {
            mailing_address: ca_address,
            attachments,
        })
    }
}

// Keep selectable values aligned with the existing rules; unsupported residency
// choices still reach their explicit diagnostic rather than disappearing in the UI.
fn california_question(
    id: impl Into<String>,
    kind: QuestionKind,
    label: impl Into<String>,
) -> QuestionDef {
    let id = id.into();
    let choices = match id.as_str() {
        "ca.residency" => vec![
            Choice::new("full_year_resident", "Full-year resident"),
            Choice::new("part_year_resident", "Part-year resident (not supported)"),
            Choice::new("nonresident", "Nonresident (not supported)"),
        ],
        "ca.use_tax.method" => vec![
            Choice::new("none", "No use tax due"),
            Choice::new("lookup_table", "Lookup table"),
            Choice::new("worksheet", "Use tax worksheet"),
        ],
        "ca.filing_status" => vec![
            Choice::new("single", "Single"),
            Choice::new("mfj", "Married/RDP filing jointly"),
            Choice::new("mfs", "Married/RDP filing separately"),
            Choice::new("hoh", "Head of household"),
            Choice::new("qss", "Qualifying surviving spouse/RDP"),
        ],
        _ => vec![],
    };
    let citation = if id.starts_with("ca.ftb3514.") {
        "FTB 3514 Booklet (2025) pp.3-10, eligibility and specific instructions"
    } else if id.starts_with("ca.ftb3506.") {
        "FTB 3506 instructions (2025), eligibility and specific instructions"
    } else {
        F540
    };
    let mut q = QuestionDef::new(id, kind, "california", label).with_citation(citation);
    if !choices.is_empty() {
        q = q.with_choices(choices);
    }
    q
}

pub(crate) fn status(c: &EvalContext) -> FilingStatus {
    let raw = c
        .get_str("ca.filing_status")
        .or_else(|| c.get_str("us.filing_status"));
    match raw {
        Some("single") => FilingStatus::Single,
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        _ => {
            c.emit_error(
                "Select a valid California filing status",
                vec!["ca.filing_status".into()],
                Some(F540.into()),
            );
            FilingStatus::Single
        }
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
pub(crate) fn sum(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    deps: &[&str],
) -> Result<(), GraphError> {
    let owned: Vec<String> = deps.iter().map(|s| (*s).to_owned()).collect();
    money(g, id, label, &deps.join(" + "), cite, deps, move |c| {
        owned
            .iter()
            .map(|s| {
                if s.contains('*') {
                    c.sum_money(s)
                } else {
                    c.get_money(s)
                }
            })
            .sum()
    })
}
pub(crate) fn difference(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    a: &str,
    b: &str,
) -> Result<(), GraphError> {
    let (aa, bb) = (a.to_owned(), b.to_owned());
    money(
        g,
        id,
        label,
        &format!("max(0, {a} - {b})"),
        cite,
        &[a, b],
        move |c| (c.get_money(&aa) - c.get_money(&bb)).non_negative(),
    )
}
fn times(m: Money, n: i64) -> Money {
    m.mul_rate(Rate::new(i128::from(n), 1))
}
pub(crate) fn transfer(
    g: &mut Graph,
    id: &str,
    upstream: &str,
    cite: &str,
) -> Result<(), GraphError> {
    sum(g, id, id, cite, &[upstream])
}
fn boundary(g: &mut Graph, id: &str, input: &str, cite: &str) -> Result<(), GraphError> {
    let (key, citation) = (input.to_owned(), cite.to_owned());
    money(
        g,
        id,
        id,
        "unsupported when supplied; absent = zero",
        cite,
        &[input],
        move |c| {
            if !c.get(&key).is_absent() {
                c.emit_unsupported(
                    format!("{key} requires a California form not implemented"),
                    vec![key.clone()],
                    Some(citation.clone()),
                );
            }
            c.get_money(&key)
        },
    )
}

fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (id, selected) in [
        ("ca.f540.l1.single", FilingStatus::Single),
        ("ca.f540.l2.joint", FilingStatus::Mfj),
        ("ca.f540.l3.separate", FilingStatus::Mfs),
        ("ca.f540.l4.hoh", FilingStatus::Hoh),
        ("ca.f540.l5.survivor", FilingStatus::Qss),
    ] {
        node(
            g,
            id,
            "Filing status checkbox",
            "checked for the one California filing status that applies",
            "FTB 540 Booklet (2025) p.11, Line 1 through Line 5 - Filing Status",
            STATUS,
            move |c| Value::Bool(status(c) == selected),
        )?;
    }
    node(
        g,
        "ca.scope",
        "California support boundaries",
        "full-year residents on Form 540 or part-year/nonresidents on Form 540NR; specialized differences require separate forms",
        SCHCA,
        &[
            "ca.residency",
            "ca.f540nr.required",
            "ca.filing_status",
            "us.filing_status",
            "ca.is_registered_domestic_partner",
            "ca.unsupported.*",
            "ca.hsa.archer_msa_rollover",
            "ca.business.has_depreciation_difference",
            "ca.retirement.has_basis_difference",
        ],
        |c| {
            if let (Some(ca), Some(us)) =
                (c.get_str("ca.filing_status"), c.get_str("us.filing_status"))
                && ca != us
            {
                c.emit_unsupported(
                    "Different federal/California filing statuses require a pro forma return and allocation not implemented",
                    vec!["ca.filing_status".into(), "us.filing_status".into()],
                    Some("FTB 540 Booklet (2025) pp.11-13, Filing Status".into()),
                );
            }
            if !c.get_bool("ca.f540nr.required")
                && c.get_str("ca.residency")
                    .is_some_and(|s| !matches!(s, "full_year_resident" | "full_year"))
            {
                c.emit_unsupported(
                    "California Form 540NR part-year/nonresident returns are unsupported",
                    vec!["ca.residency".into()],
                    Some(F540.into()),
                );
            }
            if c.get_bool("ca.is_registered_domestic_partner") {
                c.emit_unsupported(
                    "RDP pro forma federal return adjustments require FTB Pub 737",
                    vec!["ca.is_registered_domestic_partner".into()],
                    Some(F540.into()),
                );
            }
            for key in [
                "ca.hsa.archer_msa_rollover",
                "ca.business.has_depreciation_difference",
                "ca.retirement.has_basis_difference",
            ] {
                if !c.get(key).is_absent() {
                    c.emit_unsupported(format!("{key} requires Schedule D, FTB 3805P, 3885A or separate basis calculation"),vec![key.into()],Some(SCHCA.into()));
                }
            }
            for (key, _) in c.query("ca.unsupported.*") {
                c.emit_unsupported(
                    format!("{key} is outside the resident core"),
                    vec![key.into()],
                    Some(SCHCA.into()),
                );
            }
            Value::Bool(true)
        },
    )?;
    adjustments(g)?;
    exemptions(g)?;
    itemized(g)?;
    crate::credits::register(g)?;
    crate::hoh::register(g)?;
    crate::rental::register(g)?;
    sum(g, "ca.f540.l12", "State wages", F540, &["us.w2.*.box16"])?;
    transfer(g, "ca.f540.l13", "us.f1040.l11b", F540)?;
    money(
        g,
        "ca.f540.l14",
        "California subtractions",
        "positive column B plus negative column C",
        SCHCA,
        &["ca.schca.s1.l27.b", "ca.schca.s1.l27.c"],
        |c| {
            c.get_money("ca.schca.s1.l27.b").non_negative()
                + (-c.get_money("ca.schca.s1.l27.c")).non_negative()
        },
    )?;
    money(
        g,
        "ca.f540.l16",
        "California additions",
        "positive column C plus negative column B",
        SCHCA,
        &["ca.schca.s1.l27.b", "ca.schca.s1.l27.c"],
        |c| {
            c.get_money("ca.schca.s1.l27.c").non_negative()
                + (-c.get_money("ca.schca.s1.l27.b")).non_negative()
        },
    )?;
    money(
        g,
        "ca.f540.l15",
        "Income after subtractions",
        "line 13 - line 14",
        F540,
        &["ca.f540.l13", "ca.f540.l14"],
        |c| c.get_money("ca.f540.l13") - c.get_money("ca.f540.l14"),
    )?;
    sum(
        g,
        "ca.f540.l17",
        "California AGI",
        F540,
        &["ca.f540.l15", "ca.f540.l16"],
    )?;
    transfer(g, "ca.f540.l18", "ca.schca.s2.l30", F540)?;
    difference(
        g,
        "ca.f540.l19",
        "California taxable income",
        F540,
        "ca.f540.l17",
        "ca.f540.l18",
    )?;
    money(
        g,
        "ca.f540.l31",
        "California tax",
        "published Tax Table through $100,000; rate schedule above",
        "FTB 540 Booklet (2025) pp.14,69-75, line 31",
        &["ca.f540.l19", "ca.filing_status", "us.filing_status"],
        |c| crate::california_tax(status(c), c.get_money("ca.f540.l19")),
    )?;
    difference(
        g,
        "ca.f540.l33",
        "Tax less exemptions",
        F540,
        "ca.f540.l31",
        "ca.f540.l32",
    )?;
    boundary(g, "ca.f540.l34", "ca.additional_tax.g1_5870a", F540)?;
    sum(
        g,
        "ca.f540.l35",
        "Tax before credits",
        F540,
        &["ca.f540.l33", "ca.f540.l34"],
    )?;
    money(
        g,
        "ca.f540.l40",
        "Child and dependent care credit after tentative minimum tax limit",
        "min(FTB3506 line12, max(0, Form540 line35 - ScheduleP line24))",
        "FTB Schedule P (540) (2025) Part III Section A1, credit code 232; Form 540 line 40",
        &["ca.f3506.l12", "ca.f540.l35", "ca.schp.l24"],
        |c| {
            c.get_money("ca.f3506.l12")
                .min((c.get_money("ca.f540.l35") - c.get_money("ca.schp.l24")).non_negative())
        },
    )?;
    for n in [43, 44, 45] {
        boundary(
            g,
            &format!("ca.f540.l{n}"),
            &format!("ca.special_credit.l{n}"),
            F540,
        )?;
    }
    renters(g)?;
    sum(
        g,
        "ca.f540.l47",
        "Total nonrefundable credits",
        F540,
        &[
            "ca.f540.l40",
            "ca.f540.l43",
            "ca.f540.l44",
            "ca.f540.l45",
            "ca.f540.l46",
        ],
    )?;
    difference(
        g,
        "ca.f540.l48",
        "Tax less credits",
        F540,
        "ca.f540.l35",
        "ca.f540.l47",
    )?;
    crate::amt::register(g)?;
    money(
        g,
        "ca.mental_health.excess",
        "Taxable income exceeding behavioral health threshold",
        "max(0,line 19 - threshold)",
        &Params::load().mental_health_tax.source,
        &["ca.f540.l19"],
        |c| {
            (c.get_money("ca.f540.l19") - Params::load().mental_health_tax.threshold).non_negative()
        },
    )?;
    money(
        g,
        "ca.f540.l62",
        "Behavioral Health Services Tax",
        "excess taxable income × 1%",
        &Params::load().mental_health_tax.source,
        &["ca.mental_health.excess"],
        |c| {
            c.get_money("ca.mental_health.excess")
                .mul_rate(Params::load().mental_health_tax.rate)
        },
    )?;
    boundary(g, "ca.f540.l63", "ca.other_taxes", F540)?;
    sum(
        g,
        "ca.f540.l64",
        "Total California tax",
        F540,
        &["ca.f540.l48", "ca.f540.l61", "ca.f540.l62", "ca.f540.l63"],
    )?;
    money(
        g,
        "ca.f540.l71",
        "California withholding",
        "Total California income tax withheld from Form W-2, W-2G, and Forms 1099",
        LINE_71,
        &[
            "us.w2.*.box17",
            "us.w2.*.box15",
            "us.w2g.*.box15",
            "us.w2g.*.box13",
            "us.1099-r.*.box14",
            "us.1099-r.*.box15",
            "us.1099-int.*.box17",
            "us.1099-int.*.box15",
            "us.1099-div.*.box16",
            "us.1099-div.*.box14",
            "us.1099-misc.*.box16",
            "us.1099-misc.*.box17",
            "us.1099-nec.*.box5",
            "us.1099-nec.*.box6",
            "us.1099-oid.*.box14",
            "us.1099-oid.*.box12",
            "us.1099-k.*.box8",
            "us.1099-k.*.box6",
            "ca.1099.*.ca_withheld",
            "ca.f540nr.required",
        ],
        |c| {
            let mut withheld = c.sum_money("ca.1099.*.ca_withheld");
            let doc_specs = [
                ("W-2", "us.w2.*.box17", ".box17", ".box15", "box 15"),
                ("W-2G", "us.w2g.*.box15", ".box15", ".box13", "box 13"),
                ("1099-R", "us.1099-r.*.box14", ".box14", ".box15", "box 15"),
                (
                    "1099-INT",
                    "us.1099-int.*.box17",
                    ".box17",
                    ".box15",
                    "box 15",
                ),
                (
                    "1099-DIV",
                    "us.1099-div.*.box16",
                    ".box16",
                    ".box14",
                    "box 14",
                ),
                (
                    "1099-MISC",
                    "us.1099-misc.*.box16",
                    ".box16",
                    ".box17",
                    "box 17",
                ),
                ("1099-NEC", "us.1099-nec.*.box5", ".box5", ".box6", "box 6"),
                (
                    "1099-OID",
                    "us.1099-oid.*.box14",
                    ".box14",
                    ".box12",
                    "box 12",
                ),
                ("1099-K", "us.1099-k.*.box8", ".box8", ".box6", "box 6"),
            ];
            for (doc_name, pattern, tax_box, state_box, box_label) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    let state_id = tax_id.replace(tax_box, state_box);
                    match c.get_str(&state_id) {
                        Some(s) if s.eq_ignore_ascii_case("CA") => {
                            withheld += v.as_money().unwrap_or(Money::ZERO)
                        }
                        None if v.as_money().is_some_and(|m| !m.is_zero())
                            && !c.get_bool("ca.f540nr.required") =>
                        {
                            c.emit_unsupported(
                                format!("{doc_name} state withholding requires {box_label} to identify California"),
                                vec![state_id],
                                Some(LINE_71.into()),
                            )
                        }
                        _ => {}
                    }
                }
            }
            withheld
        },
    )?;
    transfer(g, "ca.f540.l72", "ca.estimated_payments_made", F540)?;
    transfer(g, "ca.f540.l73", "ca.withholding_592b_593", F540)?;
    boundary(g, "ca.f540.l74", "ca.refundable_credit.other", F540)?;
    for (n, upstream) in [
        (75, "ca.f3514.l20"),
        (76, "ca.f3514.l28"),
        (77, "ca.f3514.l39"),
    ] {
        transfer(g, &format!("ca.f540.l{n}"), upstream, F540)?;
    }
    sum(
        g,
        "ca.f540.l78",
        "Total California payments",
        F540,
        &[
            "ca.f540.l71",
            "ca.f540.l72",
            "ca.f540.l73",
            "ca.f540.l74",
            "ca.f540.l75",
            "ca.f540.l76",
            "ca.f540.l77",
        ],
    )?;
    use_tax(g)?;
    money(
        g,
        "ca.f540.l92",
        "Individual shared responsibility penalty",
        "zero for confirmed full-year household coverage; otherwise FTB3853 unsupported",
        F540,
        &["ca.health_coverage.full_year", "ca.f540nr.required"],
        |c| {
            if !c.get_bool("ca.f540nr.required") && !c.get_bool("ca.health_coverage.full_year") {
                c.emit_unsupported(
                    "Confirm full-year household health coverage or complete unsupported FTB 3853",
                    vec!["ca.health_coverage.full_year".into()],
                    Some(F540.into()),
                );
            }
            Money::ZERO
        },
    )?;
    for (n, a, b) in [
        (93, 78, 91),
        (94, 91, 78),
        (95, 93, 92),
        (96, 92, 93),
        (97, 95, 64),
        (100, 64, 95),
    ] {
        difference(
            g,
            &format!("ca.f540.l{n}"),
            "Payment/tax balance",
            F540,
            &format!("ca.f540.l{a}"),
            &format!("ca.f540.l{b}"),
        )?;
    }
    money(
        g,
        "ca.f540.l98",
        "Apply overpayment to 2026 estimated tax",
        "elected amount cannot exceed line 97",
        F540,
        &["ca.refund.apply_to_estimated_tax", "ca.f540.l97"],
        |c| {
            let elected = c.get_money("ca.refund.apply_to_estimated_tax");
            let available = c.get_money("ca.f540.l97");
            if elected < Money::ZERO || elected > available {
                c.emit_error(
                    "Estimated-tax election exceeds available overpayment",
                    vec!["ca.refund.apply_to_estimated_tax".into()],
                    Some(F540.into()),
                );
            }
            elected.non_negative().min(available)
        },
    )?;
    difference(
        g,
        "ca.f540.l99",
        "Available overpayment",
        F540,
        "ca.f540.l97",
        "ca.f540.l98",
    )?;
    sum(
        g,
        "ca.f540.l110",
        "Voluntary contributions",
        F540,
        &["ca.contributions.*"],
    )?;
    money(
        g,
        "ca.f540.l111",
        "Amount owed",
        "max(0, use-tax balance + ISR balance + tax due + contributions - available overpayment)",
        F540,
        &[
            "ca.f540.l94",
            "ca.f540.l96",
            "ca.f540.l100",
            "ca.f540.l110",
            "ca.f540.l99",
        ],
        |c| {
            (c.get_money("ca.f540.l94")
                + c.get_money("ca.f540.l96")
                + c.get_money("ca.f540.l100")
                + c.get_money("ca.f540.l110")
                - c.get_money("ca.f540.l99"))
            .non_negative()
        },
    )?;
    boundary(g, "ca.f540.l112", "ca.late_penalties_interest", F540)?;
    transfer(g, "ca.f540.l113", "ca.f5805.penalty", F540)?;
    // The printed form directs penalties against an available refund before a balance is due.
    money(
        g,
        "ca.f540.l114",
        "Total amount due",
        "max(0, line111 + penalties - remaining overpayment)",
        F540,
        &[
            "ca.f540.l111",
            "ca.f540.l112",
            "ca.f540.l113",
            "ca.f540.l99",
            "ca.f540.l110",
        ],
        |c| {
            (c.get_money("ca.f540.l111")
                + c.get_money("ca.f540.l112")
                + c.get_money("ca.f540.l113")
                - (c.get_money("ca.f540.l99") - c.get_money("ca.f540.l110")).non_negative())
            .non_negative()
        },
    )?;
    money(
        g,
        "ca.f540.l115",
        "Refund",
        "max(0, line99 - contributions - penalties)",
        F540,
        &[
            "ca.f540.l99",
            "ca.f540.l110",
            "ca.f540.l112",
            "ca.f540.l113",
        ],
        |c| {
            (c.get_money("ca.f540.l99")
                - c.get_money("ca.f540.l110")
                - c.get_money("ca.f540.l112")
                - c.get_money("ca.f540.l113"))
            .non_negative()
        },
    )?;
    money(
        g,
        "ca.f540.refund_or_owed",
        "California refund or amount owed",
        "line115 - line114",
        F540,
        &["ca.f540.l115", "ca.f540.l114"],
        |c| c.get_money("ca.f540.l115") - c.get_money("ca.f540.l114"),
    )?;
    crate::schd::register(g)?;
    crate::f540nr::register(g)?;
    Ok(())
}

/// Schedule CA (540) Part I. Ids follow the printed form and `forms/2025/schca.fields.toml`:
/// Section A (federal Form 1040 lines) is `ca.schca.l{line}.{col}`; Sections B and C (federal
/// Schedule 1 lines) and the totals on lines 10, 26 and 27 are `ca.schca.s1.l{line}.{col}`.
fn adjustments(g: &mut Graph) -> Result<(), GraphError> {
    const COL_A: &str = "FTB 540 Booklet (2025) p.58, Schedule CA (540) Part I Column A";
    const LINE_1Z: &str = "Schedule CA (540) (2025) Part I, Section A line 1z";
    const LINE_9A: &str = "Schedule CA (540) (2025) Part I, Section B line 9a";
    const LINE_10: &str =
        "Schedule CA (540) (2025) Part I line 10; FTB 540 Booklet (2025) p.58 and p.64, Line 10";
    const LINE_26: &str =
        "Schedule CA (540) (2025) Part I line 26; FTB 540 Booklet (2025) p.58 and p.66, Line 26";
    const LINE_27: &str =
        "Schedule CA (540) (2025) Part I line 27; FTB 540 Booklet (2025) p.58 and p.66, Line 27";

    // Column A repeats the federal return: Section A from Form 1040 lines 1a-7a, Section B from
    // Schedule 1 lines 1-9 and Section C from Schedule 1 lines 11-25 (Booklet p.58).
    for line in [
        "1a", "1b", "1c", "1d", "1e", "1f", "1g", "1h", "1z", "2b", "3b", "4b", "5b", "6b", "7a",
    ] {
        transfer(
            g,
            &format!("ca.schca.l{line}.a"),
            &format!("us.f1040.l{line}"),
            COL_A,
        )?;
    }
    // The amounts printed beside lines 2-6 after "a" (tax-exempt interest, qualified dividends,
    // gross distributions and benefits) repeat Form 1040 lines 2a-6a.
    for line in ["2a", "3a", "4a", "5a", "6a"] {
        transfer(
            g,
            &format!("ca.schca.l{line}"),
            &format!("us.f1040.l{line}"),
            COL_A,
        )?;
    }
    let section_b_lines: Vec<String> = ["1", "2a", "3", "4", "5", "6", "7"]
        .into_iter()
        .map(str::to_owned)
        .chain("abcdefghijklmnopqrstuvz".chars().map(|l| format!("8{l}")))
        .collect();
    let section_c_lines: Vec<String> = (11..=21)
        .map(|n| {
            if n == 19 {
                "19a".to_owned()
            } else {
                n.to_string()
            }
        })
        .chain(["23".to_owned()])
        .chain("abcdefghijkz".chars().map(|l| format!("24{l}")))
        .chain(["25".to_owned()])
        .collect();
    for line in section_b_lines.iter().chain(&section_c_lines) {
        transfer(
            g,
            &format!("ca.schca.s1.l{line}.a"),
            &format!("us.sch1.l{line}"),
            COL_A,
        )?;
    }
    transfer(g, "ca.schca.s1.l9a.a", "us.sch1.l9", COL_A)?;

    // Section A, columns B and C.
    money(
        g,
        "ca.schca.l1h.c",
        "Employer HSA contributions",
        "sum W-2 box 12 code W",
        "FTB 540 Booklet (2025) p.59, Schedule CA line 1h",
        &["us.w2.**"],
        |c| {
            c.query("us.w2.**")
                .iter()
                .filter(|(id, v)| {
                    id.contains(".box12") && id.ends_with(".code") && v.as_str() == Some("W")
                })
                .map(|(id, _)| c.get_money(&id.replace(".code", ".amount")))
                .sum()
        },
    )?;
    node(
        g,
        "ca.schca.l1h.description",
        "Type of other earned income",
        "named when line 1h carries the employer HSA contribution",
        "FTB 540 Booklet (2025) p.59, Line 1h: identify the type of other earned income",
        &["ca.schca.l1h.c"],
        |c| {
            if c.get_money("ca.schca.l1h.c").is_zero() {
                Value::Absent
            } else {
                Value::Text("Employer HSA contribution".into())
            }
        },
    )?;
    sum(
        g,
        "ca.schca.l1z.c",
        "Wage and earned income additions",
        LINE_1Z,
        &["ca.schca.l1h.c"],
    )?;
    sum(
        g,
        "ca.schca.l2b.b",
        "US obligation interest subtraction",
        SCHCA,
        &[
            "us.1099-int.*.box3",
            "ca.interest.us_obligations_excluded_from_box3",
        ],
    )?;
    sum(
        g,
        "ca.schca.l2b.c",
        "California taxable interest additions",
        SCHCA,
        &["ca.hsa.interest", "ca.interest.other_state_municipal"],
    )?;
    transfer(
        g,
        "ca.schca.l3b.c",
        "ca.hsa.dividends",
        "FTB Pub 1001 (2025) p.9, HSA interest/dividend income",
    )?;
    transfer(g, "ca.schca.l6b.b", "us.f1040.l6b", SCHCA)?;

    // Section B, columns B and C.
    for (id, upstream) in [
        ("ca.schca.s1.l1.b", "us.sch1.l1"),
        ("ca.schca.s1.l7.b", "us.sch1.l7"),
        ("ca.schca.s1.l8f.b", "us.sch1.l8f"),
    ] {
        transfer(g, id, upstream, SCHCA)?;
    }
    // Named facts represent amounts established under the cited instructions, never an arbitrary net adjustment.
    transfer(
        g,
        "ca.schca.s1.l2a.c",
        "ca.alimony.received_post2018_pre2026",
        SCHCA,
    )?;
    sum(
        g,
        "ca.schca.s1.l9a.b",
        "Other income subtractions",
        LINE_9A,
        &["ca.schca.s1.l8f.b"],
    )?;

    // Line 10 combines Section A line 1z through line 7a with Section B line 1 through line 7
    // and line 9a (and, in column B, lines 9b1-9b3, none of which the engine produces).
    let line_10_a: Vec<String> = ["1z", "2b", "3b", "4b", "5b", "6b", "7a"]
        .iter()
        .map(|l| format!("ca.schca.l{l}.a"))
        .chain(
            ["1", "2a", "3", "4", "5", "6", "7", "9a"]
                .iter()
                .map(|l| format!("ca.schca.s1.l{l}.a")),
        )
        .collect();
    let line_10_a: Vec<&str> = line_10_a.iter().map(String::as_str).collect();
    sum(
        g,
        "ca.schca.s1.l10.a",
        "Federal income",
        LINE_10,
        &line_10_a,
    )?;
    sum(
        g,
        "ca.schca.s1.l10.b",
        "Income subtractions",
        LINE_10,
        &[
            "ca.schca.l2b.b",
            "ca.schca.l6b.b",
            "ca.schca.l7a.b",
            "ca.schca.s1.l1.b",
            "ca.schca.s1.l5.b",
            "ca.schca.s1.l7.b",
            "ca.schca.s1.l9a.b",
        ],
    )?;
    sum(
        g,
        "ca.schca.s1.l10.c",
        "Income additions",
        LINE_10,
        &[
            "ca.schca.l1z.c",
            "ca.schca.l2b.c",
            "ca.schca.l3b.c",
            "ca.schca.l7a.c",
            "ca.schca.s1.l2a.c",
            "ca.schca.s1.l5.c",
        ],
    )?;

    // Section C, columns B and C.
    for (id, upstream) in [
        ("ca.schca.s1.l11.b", "us.sch1.l11"),
        ("ca.schca.s1.l13.b", "us.sch1.l13"),
    ] {
        transfer(g, id, upstream, SCHCA)?;
    }
    transfer(
        g,
        "ca.schca.s1.l19a.c",
        "ca.alimony.paid_post2018_pre2026",
        SCHCA,
    )?;
    // Line 26 adds line 11 through line 23 and line 25; line 25 already totals lines 24a-24z.
    let line_26_a: Vec<String> = section_c_lines
        .iter()
        .filter(|l| !l.starts_with("24"))
        .map(|l| format!("ca.schca.s1.l{l}.a"))
        .collect();
    let line_26_a: Vec<&str> = line_26_a.iter().map(String::as_str).collect();
    sum(
        g,
        "ca.schca.s1.l26.a",
        "Federal adjustments to income",
        LINE_26,
        &line_26_a,
    )?;
    sum(
        g,
        "ca.schca.s1.l26.b",
        "Disallowed federal adjustments",
        LINE_26,
        &["ca.schca.s1.l11.b", "ca.schca.s1.l13.b"],
    )?;
    sum(
        g,
        "ca.schca.s1.l26.c",
        "Additional California adjustments",
        LINE_26,
        &["ca.schca.s1.l19a.c"],
    )?;
    for col in ["a", "b", "c"] {
        let (a, b) = (
            format!("ca.schca.s1.l10.{col}"),
            format!("ca.schca.s1.l26.{col}"),
        );
        let (aa, bb) = (a.clone(), b.clone());
        money(
            g,
            &format!("ca.schca.s1.l27.{col}"),
            "Net California adjustment",
            "line 10 - line 26 (signed)",
            LINE_27,
            &[&a, &b],
            move |c| c.get_money(&aa) - c.get_money(&bb),
        )?;
    }
    Ok(())
}

fn exemptions(g: &mut Graph) -> Result<(), GraphError> {
    for person in ["taxpayer", "spouse"] {
        for field in ["can_be_claimed_as_dependent", "is_blind", "is_senior"] {
            let (ca, us) = (
                format!("ca.{person}.{field}"),
                format!("us.{person}.{field}"),
            );
            let dob = format!("us.{person}.dob");
            let (cc, uu, dd) = (ca.clone(), us.clone(), dob.clone());
            let senior = field == "is_senior";
            node(
                g,
                &format!("ca.exemptions.{person}.{field}"),
                field,
                "California answer, otherwise federal fact",
                F540,
                &[&ca, &us, &dob],
                move |c| {
                    let answer = c
                        .get(&cc)
                        .as_bool()
                        .or_else(|| c.get(&uu).as_bool())
                        .unwrap_or_else(|| {
                            senior
                                && c.get_date(&dd)
                                    .is_some_and(|d| d <= t4a_graph::Date::new(1961, 1, 1))
                        });
                    Value::Bool(answer)
                },
            )?;
        }
    }
    for (n, selected) in [
        (1, FilingStatus::Single),
        (2, FilingStatus::Mfj),
        (3, FilingStatus::Mfs),
        (4, FilingStatus::Hoh),
        (5, FilingStatus::Qss),
    ] {
        node(
            g,
            &format!("ca.f540.l{n}"),
            "Filing status",
            "selected California filing status",
            F540,
            STATUS,
            move |c| Value::Bool(status(c) == selected),
        )?;
    }
    node(
        g,
        "ca.f540.l6",
        "Claimable dependent",
        "taxpayer or joint spouse claimable",
        F540,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.exemptions.taxpayer.can_be_claimed_as_dependent",
            "ca.exemptions.spouse.can_be_claimed_as_dependent",
        ],
        |c| {
            Value::Bool(
                c.get_bool("ca.exemptions.taxpayer.can_be_claimed_as_dependent")
                    || (status(c) == FilingStatus::Mfj
                        && c.get_bool("ca.exemptions.spouse.can_be_claimed_as_dependent")),
            )
        },
    )?;
    node(
        g,
        "ca.f540.l7.count",
        "Personal exemption count",
        "one; joint/QSS two; exclude claimable persons",
        F540,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.exemptions.taxpayer.can_be_claimed_as_dependent",
            "ca.exemptions.spouse.can_be_claimed_as_dependent",
        ],
        |c| {
            let claimed = c.get_bool("ca.exemptions.taxpayer.can_be_claimed_as_dependent");
            let s = status(c);
            let count = if s == FilingStatus::Mfj {
                i64::from(!claimed)
                    + i64::from(!c.get_bool("ca.exemptions.spouse.can_be_claimed_as_dependent"))
            } else if claimed {
                0
            } else if s == FilingStatus::Qss {
                2
            } else {
                1
            };
            Value::Integer(count)
        },
    )?;
    for (n, field) in [(8, "is_blind"), (9, "is_senior")] {
        let (tp, sp) = (
            format!("ca.exemptions.taxpayer.{field}"),
            format!("ca.exemptions.spouse.{field}"),
        );
        let (t, s) = (tp.clone(), sp.clone());
        node(
            g,
            &format!("ca.f540.l{n}.count"),
            field,
            "qualifying taxpayer plus joint spouse, excluding persons claimable by others",
            F540,
            &[
                "ca.filing_status",
                "us.filing_status",
                &tp,
                &sp,
                "ca.exemptions.taxpayer.can_be_claimed_as_dependent",
                "ca.exemptions.spouse.can_be_claimed_as_dependent",
            ],
            move |c| {
                Value::Integer(
                    i64::from(
                        c.get_bool(&t)
                            && !c.get_bool("ca.exemptions.taxpayer.can_be_claimed_as_dependent"),
                    ) + i64::from(
                        status(c) == FilingStatus::Mfj
                            && c.get_bool(&s)
                            && !c.get_bool("ca.exemptions.spouse.can_be_claimed_as_dependent"),
                    ),
                )
            },
        )?;
    }
    node(
        g,
        "ca.f540.l10.count",
        "Dependent exemption count",
        "California count or federal dependent count",
        F540,
        &["ca.dependents.count", "us.dependents.count"],
        |c| {
            Value::Integer(
                c.get("ca.dependents.count")
                    .as_integer()
                    .unwrap_or_else(|| c.get_integer("us.dependents.count"))
                    .max(0),
            )
        },
    )?;
    for (n, amount) in [
        (7, Params::load().exemption_credits.personal),
        (8, Params::load().exemption_credits.blind),
        (9, Params::load().exemption_credits.senior),
        (10, Params::load().exemption_credits.dependent),
    ] {
        let count = format!("ca.f540.l{n}.count");
        let key = count.clone();
        money(
            g,
            &format!("ca.f540.l{n}"),
            "Exemption amount",
            "count × annual credit",
            &Params::load().exemption_credits.source,
            &[&count],
            move |c| times(amount, c.get_integer(&key)),
        )?;
    }
    sum(
        g,
        "ca.f540.l11",
        "Total exemption amount",
        F540,
        &["ca.f540.l7", "ca.f540.l8", "ca.f540.l9", "ca.f540.l10"],
    )?;
    money(
        g,
        "ca.f540.l32",
        "Exemption credit after AGI phaseout",
        "separate personal/blind/senior and dependent groups less $6 per exemption per ceiling step",
        &Params::load().exemption_credits.source,
        &[
            "ca.f540.l13",
            "ca.filing_status",
            "us.filing_status",
            "ca.f540.l7",
            "ca.f540.l8",
            "ca.f540.l9",
            "ca.f540.l10",
            "ca.f540.l7.count",
            "ca.f540.l8.count",
            "ca.f540.l9.count",
            "ca.f540.l10.count",
        ],
        |c| {
            let p = &Params::load().exemption_credits;
            let s = status(c);
            let excess = (c.get_money("ca.f540.l13") - *p.phaseout_threshold.get(s)).non_negative();
            let step = if s == FilingStatus::Mfs {
                p.phaseout_step_mfs
            } else {
                p.phaseout_step_single
            };
            let steps = (excess.cents() + step.cents() - 1) / step.cents();
            let reduction = times(p.reduction_per_step, steps);
            let count = c.get_integer("ca.f540.l7.count")
                + c.get_integer("ca.f540.l8.count")
                + c.get_integer("ca.f540.l9.count");
            (c.get_money("ca.f540.l7") + c.get_money("ca.f540.l8") + c.get_money("ca.f540.l9")
                - times(reduction, count))
            .non_negative()
                + (c.get_money("ca.f540.l10")
                    - times(reduction, c.get_integer("ca.f540.l10.count")))
                .non_negative()
        },
    )?;
    Ok(())
}

fn itemized(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "ca.standard_deduction",
        "California standard deduction",
        "status basic; dependents min(basic,max(minimum,federal dependent worksheet line2))",
        &Params::load().standard_deduction.source,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.f540.l6",
            "us.f1040.ws.std_ded_dep.earned_income",
            "ca.spouse.itemizes",
        ],
        |c| {
            let p = &Params::load().standard_deduction;
            let s = status(c);
            let basic = *p.basic.get(s);
            if s == FilingStatus::Mfs && c.get_bool("ca.spouse.itemizes") {
                return Money::ZERO;
            }
            if c.get_bool("ca.f540.l6") {
                basic.min(p.dependent_min.max(
                    c.get_money("us.f1040.ws.std_ded_dep.earned_income") + p.dependent_earned_add,
                ))
            } else {
                basic
            }
        },
    )?;
    transfer(g, "ca.schca.s2.l5a.b", "us.scha.l5a", SCHCA)?;
    for (n, upstream) in [
        ("1", "us.scha.l1"),
        ("4", "us.scha.l4"),
        ("5a", "us.scha.l5a"),
        ("5b", "us.scha.l5b"),
        ("5c", "us.scha.l5c"),
        ("5e", "us.scha.l5e"),
        ("8e", "us.scha.l8e"),
        ("9", "us.scha.l9"),
        ("11", "us.scha.l11"),
        ("12", "us.scha.l12"),
        ("13", "us.scha.l13"),
        ("15", "us.scha.l15"),
        ("16", "us.scha.l16"),
    ] {
        transfer(g, &format!("ca.schca.s2.l{n}.a"), upstream, SCHCA)?;
    }
    money(
        g,
        "ca.schca.s2.l4",
        "California medical deduction",
        "max(0, federal medical expenses + HSA medical expenses - 7.5% federal AGI)",
        "FTB 540 Booklet (2025) p.66, Schedule CA Part II line 4",
        &[
            "us.scha.l1",
            "ca.itemized.medical_expenses",
            "ca.hsa.medical_expenses",
            "ca.f540.l13",
        ],
        |c| {
            let medical = c
                .get("ca.itemized.medical_expenses")
                .as_money()
                .unwrap_or_else(|| c.get_money("us.scha.l1"));
            (medical + c.get_money("ca.hsa.medical_expenses")
                - c.get_money("ca.f540.l13")
                    .non_negative()
                    .mul_rate(Rate::new(75, 1000)))
            .non_negative()
        },
    )?;
    money(
        g,
        "ca.schca.s2.l4.c",
        "Additional California medical deduction",
        "max(0, CA medical deduction - federal medical deduction)",
        SCHCA,
        &["ca.schca.s2.l4", "us.scha.l4"],
        |c| (c.get_money("ca.schca.s2.l4") - c.get_money("us.scha.l4")).non_negative(),
    )?;
    money(
        g,
        "ca.schca.s2.l7",
        "California deductible taxes",
        "property taxes without federal SALT cap; state income and sales taxes excluded",
        SCHCA,
        &[
            "us.scha.l5b",
            "us.scha.l5c",
            "ca.itemized.property_taxes",
            "ca.itemized.foreign_property_taxes",
        ],
        |c| {
            c.get("ca.itemized.property_taxes")
                .as_money()
                .unwrap_or_else(|| c.get_money("us.scha.l5b") + c.get_money("us.scha.l5c"))
                + c.get_money("ca.itemized.foreign_property_taxes")
        },
    )?;
    money(
        g,
        "ca.schca.s2.l10",
        "California deductible interest",
        "CA-qualified mortgage interest plus investment interest",
        SCHCA,
        &[
            "us.scha.l8e",
            "us.scha.l9",
            "ca.itemized.mortgage_interest",
            "ca.itemized.investment_interest",
            "ca.itemized.mortgage_eligibility_confirmed",
            "ca.itemized.investment_interest_difference",
        ],
        |c| {
            if !c.get("ca.itemized.mortgage_interest").is_absent()
                && !c.get_bool("ca.itemized.mortgage_eligibility_confirmed")
            {
                c.emit_unsupported(
                    "Confirm mortgage interest meets California acquisition/equity debt limits",
                    vec!["ca.itemized.mortgage_eligibility_confirmed".into()],
                    Some(SCHCA.into()),
                );
            }
            if !c
                .get("ca.itemized.investment_interest_difference")
                .is_absent()
            {
                c.emit_unsupported(
                    "Investment interest differences require FTB 3526",
                    vec!["ca.itemized.investment_interest_difference".into()],
                    Some(SCHCA.into()),
                );
            }
            c.get("ca.itemized.mortgage_interest")
                .as_money()
                .unwrap_or_else(|| c.get_money("us.scha.l8e"))
                + c.get("ca.itemized.investment_interest")
                    .as_money()
                    .unwrap_or_else(|| c.get_money("us.scha.l9"))
        },
    )?;
    crate::charity::register(g)?;
    transfer(g, "ca.schca.s2.l15", "us.scha.l15", SCHCA)?;
    boundary(
        g,
        "ca.schca.s2.l15.adjustment",
        "ca.itemized.casualty_difference",
        SCHCA,
    )?;
    money(
        g,
        "ca.schca.s2.l16",
        "Other itemized deductions",
        "federal other deductions, with unsupported CA lottery/estate differences",
        SCHCA,
        &["us.scha.l16", "ca.itemized.other_difference"],
        |c| {
            if !c.get("ca.itemized.other_difference").is_absent() {
                c.emit_unsupported("California lottery losses and federal estate tax deductions require separate adjustment",vec!["ca.itemized.other_difference".into()],Some(SCHCA.into()));
            }
            c.get_money("us.scha.l16")
        },
    )?;
    sum(
        g,
        "ca.schca.s2.l18",
        "Adjusted federal itemized deductions",
        SCHCA,
        &[
            "ca.schca.s2.l4",
            "ca.schca.s2.l7",
            "ca.schca.s2.l10",
            "ca.schca.s2.l14",
            "ca.schca.s2.l15",
            "ca.schca.s2.l16",
        ],
    )?;
    for (n, upstream) in [
        (19, "ca.itemized.employee_expenses"),
        (20, "ca.itemized.tax_preparation_fees"),
        (21, "ca.itemized.investment_fees"),
    ] {
        transfer(g, &format!("ca.schca.s2.l{n}"), upstream, SCHCA)?;
    }
    sum(
        g,
        "ca.schca.s2.l22",
        "Miscellaneous expenses",
        SCHCA,
        &["ca.schca.s2.l19", "ca.schca.s2.l20", "ca.schca.s2.l21"],
    )?;
    transfer(g, "ca.schca.s2.l23", "ca.f540.l13", SCHCA)?;
    money(
        g,
        "ca.schca.s2.l24",
        "Miscellaneous deduction floor",
        "2% federal AGI",
        SCHCA,
        &["ca.schca.s2.l23"],
        |c| {
            c.get_money("ca.schca.s2.l23")
                .non_negative()
                .mul_rate(Rate::new(2, 100))
        },
    )?;
    difference(
        g,
        "ca.schca.s2.l25",
        "Allowed miscellaneous expenses",
        SCHCA,
        "ca.schca.s2.l22",
        "ca.schca.s2.l24",
    )?;
    sum(
        g,
        "ca.schca.s2.l26",
        "Total itemized deductions",
        SCHCA,
        &["ca.schca.s2.l18", "ca.schca.s2.l25"],
    )?;
    boundary(g, "ca.schca.s2.l27", "ca.itemized.other_adjustments", SCHCA)?;
    sum(
        g,
        "ca.schca.s2.l28",
        "Itemized deductions before limitation",
        SCHCA,
        &["ca.schca.s2.l26", "ca.schca.s2.l27"],
    )?;
    money(
        g,
        "ca.schca.s2.l29",
        "California itemized deductions",
        "line28 - min(80% unprotected deductions, 6% federal AGI over status threshold)",
        &Params::load().itemized_deductions_limitation.source,
        &[
            "ca.schca.s2.l28",
            "ca.f540.l13",
            "ca.filing_status",
            "us.filing_status",
            "us.scha.l4",
            "us.scha.l9",
            "us.scha.l15",
            "ca.itemized.gambling_losses",
        ],
        |c| {
            let p = &Params::load().itemized_deductions_limitation;
            let total = c.get_money("ca.schca.s2.l28");
            let protected = c.get_money("us.scha.l4")
                + c.get_money("us.scha.l9")
                + c.get_money("us.scha.l15")
                + c.get_money("ca.itemized.gambling_losses");
            let reduction = (total - protected)
                .non_negative()
                .mul_rate(p.max_reduction_rate)
                .min(
                    (c.get_money("ca.f540.l13") - *p.threshold.get(status(c)))
                        .non_negative()
                        .mul_rate(p.reduction_rate),
                );
            total - reduction
        },
    )?;
    money(
        g,
        "ca.schca.s2.l30",
        "California deduction",
        "max(itemized,standard); MFS spouse itemizes forces itemized",
        SCHCA,
        &[
            "ca.schca.s2.l29",
            "ca.standard_deduction",
            "ca.spouse.itemizes",
            "ca.filing_status",
            "us.filing_status",
        ],
        |c| {
            if status(c) == FilingStatus::Mfs && c.get_bool("ca.spouse.itemizes") {
                c.get_money("ca.schca.s2.l29")
            } else {
                c.get_money("ca.schca.s2.l29")
                    .max(c.get_money("ca.standard_deduction"))
            }
        },
    )?;
    Ok(())
}

fn renters(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "ca.f540.l46",
        "Nonrefundable renter's credit",
        "qualification record, status credit and California AGI limit",
        &Params::load().renters_credit.source,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.f540.l17",
            "ca.residency",
            "ca.renters.paid_rent_half_year",
            "ca.renters.lived_with_claiming_person",
            "ca.renters.property_tax_exempt",
            "ca.renters.claimed_homeowners_exemption",
            "ca.renters.spouse_claimed_homeowners_exemption",
            "ca.renters.spouses_lived_apart_all_year",
            "ca.renters.mfs_lived_together",
            "ca.renters.mfs_claim_full",
            "ca.renters.mfs_spouse_qualifies",
            "ca.renters.mfs_spouse_claims_zero",
        ],
        |c| {
            let p = &Params::load().renters_credit;
            let s = status(c);
            if !c.get_bool("ca.renters.paid_rent_half_year")
                || c.get_money("ca.f540.l17") > p.agi_limit(s)
                || c.get_bool("ca.renters.lived_with_claiming_person")
                || c.get_bool("ca.renters.property_tax_exempt")
                || c.get_bool("ca.renters.claimed_homeowners_exemption")
                || c.get_str("ca.residency")
                    .is_some_and(|r| !matches!(r, "full_year" | "full_year_resident"))
            {
                return Money::ZERO;
            }
            if c.get_bool("ca.renters.spouse_claimed_homeowners_exemption") {
                if !c.get_bool("ca.renters.spouses_lived_apart_all_year") {
                    return Money::ZERO;
                }
                if s == FilingStatus::Mfj {
                    return p.amount_single;
                }
            }
            if s == FilingStatus::Mfs && c.get_bool("ca.renters.mfs_claim_full") {
                if c.get_bool("ca.renters.mfs_lived_together")
                    && c.get_bool("ca.renters.mfs_spouse_qualifies")
                    && c.get_bool("ca.renters.mfs_spouse_claims_zero")
                {
                    return p.amount_mfj;
                }
                c.emit_error("Full MFS renter credit requires both spouses qualify, shared rental and spouse claims zero",vec!["ca.renters.mfs_claim_full".into()],Some(p.source.clone()));
            }
            p.standard_amount(s)
        },
    )
}

fn use_tax(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "ca.f540.l91",
        "Use tax",
        "lookup for eligible small purchases; worksheet actual purchase tax plus lookup less tax paid elsewhere",
        &Params::load().use_tax.source,
        &[
            "ca.use_tax.method",
            "ca.use_tax.paid_directly_to_cdtfa",
            "ca.use_tax.purchases_1000_or_more",
            "ca.use_tax.purchases_under_1000",
            "ca.use_tax.local_rate",
            "ca.use_tax.other_state_tax_paid",
            "ca.f540.l17",
            "ca.use_tax.excluded_items",
        ],
        |c| {
            if c.get_bool("ca.use_tax.excluded_items") {
                c.emit_unsupported("Vehicles, vessels, aircraft and registered-business use tax must be reported to CDTFA",vec!["ca.use_tax.excluded_items".into()],Some(Params::load().use_tax.source.clone()));
            }
            if c.get_bool("ca.use_tax.paid_directly_to_cdtfa") {
                return Money::ZERO;
            }
            let method = c.get_str("ca.use_tax.method").unwrap_or("none");
            for id in [
                "ca.use_tax.purchases_1000_or_more",
                "ca.use_tax.other_state_tax_paid",
            ] {
                if c.get_money(id) < Money::ZERO {
                    c.emit_error(
                        "Use-tax purchases and tax paid cannot be negative",
                        vec![id.into()],
                        Some(Params::load().use_tax.source.clone()),
                    );
                    return Money::ZERO;
                }
            }
            if method == "none"
                && (!c.get_money("ca.use_tax.purchases_1000_or_more").is_zero()
                    || c.get_bool("ca.use_tax.purchases_under_1000"))
            {
                c.emit_error(
                    "Supplied untaxed purchases require a use-tax computation method",
                    vec!["ca.use_tax.method".into()],
                    Some(Params::load().use_tax.source.clone()),
                );
            }
            let lookup = Params::load()
                .use_tax
                .lookup_tax(c.get_money("ca.f540.l17"));
            match method {
                "none" => Money::ZERO,
                "lookup_table" => {
                    if !c.get_money("ca.use_tax.purchases_1000_or_more").is_zero() {
                        c.emit_unsupported(
                            "Items $1,000 or more require use-tax worksheet",
                            vec!["ca.use_tax.purchases_1000_or_more".into()],
                            Some(SCHCA.into()),
                        );
                    }
                    lookup
                }
                "worksheet" => {
                    let rate = c.get_rate("ca.use_tax.local_rate").or_else(|| {
                        c.get_str("ca.use_tax.local_rate")
                            .and_then(|s| Rate::percent(s).ok())
                    });
                    let Some(rate) = rate else {
                        c.emit_error(
                            "Enter verified locality use-tax percentage",
                            vec!["ca.use_tax.local_rate".into()],
                            Some(Params::load().use_tax.source.clone()),
                        );
                        return Money::ZERO;
                    };
                    if rate < Rate::ZERO || rate > Rate::ONE {
                        c.emit_error("Use-tax locality rate must be a nonnegative percentage no greater than 100",vec!["ca.use_tax.local_rate".into()],Some(Params::load().use_tax.source.clone()));
                        return Money::ZERO;
                    }
                    let actual = c
                        .get_money("ca.use_tax.purchases_1000_or_more")
                        .mul_rate(rate);
                    let paid = c.get_money("ca.use_tax.other_state_tax_paid");
                    if paid > actual {
                        c.emit_error("Other-state tax credit cannot exceed California tax on those purchases",vec!["ca.use_tax.other_state_tax_paid".into()],Some(Params::load().use_tax.source.clone()));
                    }
                    actual - paid.min(actual)
                        + if c.get_bool("ca.use_tax.purchases_under_1000") {
                            lookup
                        } else {
                            Money::ZERO
                        }
                }
                _ => {
                    c.emit_error(
                        "Unknown California use-tax method",
                        vec!["ca.use_tax.method".into()],
                        Some(Params::load().use_tax.source.clone()),
                    );
                    Money::ZERO
                }
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(n: i64) -> Value {
        Value::Money(Money::from_dollars(n))
    }
    fn graph(status: &str, agi: i64, facts: &[(&str, Value)]) -> Graph {
        let mut g = Graph::new();
        California2025.register_rules(&mut g).unwrap();
        for (id, v) in [
            ("us.filing_status", Value::Text(status.into())),
            ("us.f1040.l11b", d(agi)),
            ("ca.health_coverage.full_year", Value::Bool(true)),
            ("ca.ftb3514.opt_out", Value::Bool(true)),
        ]
        .into_iter()
        .chain(facts.iter().cloned())
        {
            g.set_value(id, v);
        }
        g.recompute_all();
        g
    }
    fn dollars(g: &Graph, id: &str) -> Money {
        g.get_value(id).as_money().unwrap()
    }
    #[test]
    fn synthetic_form540_mfj_worked_return() {
        let g = graph(
            "mfj",
            130000,
            &[
                ("ca.dependents.count", Value::Integer(2)),
                ("us.w2.0.box16", d(85000)),
                ("us.w2.1.box16", d(45000)),
                ("us.w2.0.box15", Value::Text("CA".into())),
                ("us.w2.1.box15", Value::Text("CA".into())),
                ("us.w2.0.box17", d(3200)),
                ("us.w2.1.box17", d(1400)),
                ("ca.use_tax.method", Value::Text("lookup_table".into())),
            ],
        );
        for (id, n) in [
            ("ca.f540.l12", 130000),
            ("ca.f540.l18", 11412),
            ("ca.f540.l19", 118588),
            ("ca.f540.l31", 4255),
            ("ca.f540.l32", 1256),
            ("ca.f540.l64", 2999),
            ("ca.f540.l91", 14),
            ("ca.f540.l115", 1587),
        ] {
            assert_eq!(dollars(&g, id), Money::from_dollars(n), "{id}");
        }
    }
    #[test]
    fn synthetic_exemption_examples_and_phaseout_edges() {
        let g = graph(
            "mfj",
            150000,
            &[
                ("ca.taxpayer.is_senior", Value::Bool(true)),
                ("ca.dependents.count", Value::Integer(2)),
            ],
        );
        assert_eq!(dollars(&g, "ca.f540.l32"), Money::from_dollars(1409));
        for (income, credit) in [
            (252203, 153),
            (252204, 147),
            (254703, 147),
            (254704, 141),
            (260000, 129),
            (320000, 0),
        ] {
            assert_eq!(
                dollars(&graph("single", income, &[]), "ca.f540.l32"),
                Money::from_dollars(credit)
            );
        }
        for (income, credit) in [(252203, 153), (252204, 147), (253453, 147), (253454, 141)] {
            assert_eq!(
                dollars(&graph("mfs", income, &[]), "ca.f540.l32"),
                Money::from_dollars(credit)
            );
        }
    }
    #[test]
    fn claimable_blind_senior_exemptions_and_joint_spouse_counts() {
        let g = graph(
            "single",
            20000,
            &[
                ("ca.taxpayer.can_be_claimed_as_dependent", Value::Bool(true)),
                ("ca.taxpayer.is_blind", Value::Bool(true)),
                ("ca.taxpayer.is_senior", Value::Bool(true)),
            ],
        );
        assert_eq!(dollars(&g, "ca.f540.l11"), Money::ZERO);
        let g = graph(
            "single",
            20000,
            &[
                ("ca.spouse.is_blind", Value::Bool(true)),
                ("ca.spouse.is_senior", Value::Bool(true)),
            ],
        );
        assert_eq!(dollars(&g, "ca.f540.l11"), Money::from_dollars(153));
        let g = graph(
            "single",
            20000,
            &[(
                "us.taxpayer.dob",
                Value::Date(t4a_graph::Date::new(1961, 1, 1)),
            )],
        );
        assert_eq!(dollars(&g, "ca.f540.l9"), Money::from_dollars(153));
    }
    #[test]
    fn synthetic_hsa_employer_interest_and_distribution_examples() {
        let g = graph(
            "single",
            90000,
            &[
                ("us.w2.0.box12a.code", Value::Text("W".into())),
                ("us.w2.0.box12a.amount", d(4150)),
                ("ca.hsa.interest", d(120)),
            ],
        );
        assert_eq!(dollars(&g, "ca.schca.l1h.c"), Money::from_dollars(4150));
        assert_eq!(dollars(&g, "ca.f540.l17"), Money::from_dollars(94270));
        let g = graph("single", 21500, &[("us.sch1.l8f", d(1500))]);
        assert_eq!(dollars(&g, "ca.schca.s1.l8f.b"), Money::from_dollars(1500));
        assert_eq!(dollars(&g, "ca.f540.l17"), Money::from_dollars(20000));
    }
    /// Schedule CA (540) (2025) Part I: Section A lines carry Form 1040 line numbers without
    /// the `s1` segment; line 1z, 9a, 10, 26 and 27 follow the form's own arithmetic, and
    /// column A of line 27 equals federal AGI (Booklet p.58, Line 27).
    #[test]
    fn schedule_ca_part_i_sections_and_totals_follow_the_form() {
        let g = graph(
            "single",
            60800,
            &[
                ("us.f1040.l1a", d(50000)),
                ("us.f1040.l1z", d(50000)),
                ("us.f1040.l2b", d(1200)),
                ("us.1099-int.0.box3", d(400)),
                ("us.f1040.l6b", d(6000)),
                ("us.sch1.l1", d(800)),
                ("us.sch1.l8f", d(500)),
                ("us.sch1.l9", d(500)),
                ("us.sch1.l7", d(3000)),
                ("us.sch1.l13", d(700)),
                ("us.w2.0.box12a.code", Value::Text("W".into())),
                ("us.w2.0.box12a.amount", d(900)),
            ],
        );
        for (id, n) in [
            ("ca.schca.l1a.a", 50000),
            ("ca.schca.l1z.a", 50000),
            ("ca.schca.l1h.c", 900),
            ("ca.schca.l1z.c", 900),
            ("ca.schca.l2b.a", 1200),
            ("ca.schca.l2b.b", 400),
            ("ca.schca.l6b.a", 6000),
            ("ca.schca.l6b.b", 6000),
            ("ca.schca.s1.l1.a", 800),
            ("ca.schca.s1.l1.b", 800),
            ("ca.schca.s1.l7.b", 3000),
            ("ca.schca.s1.l8f.a", 500),
            ("ca.schca.s1.l9a.a", 500),
            ("ca.schca.s1.l9a.b", 500),
            ("ca.schca.s1.l10.a", 61500),
            ("ca.schca.s1.l10.b", 10700),
            ("ca.schca.s1.l10.c", 900),
            ("ca.schca.s1.l13.a", 700),
            ("ca.schca.s1.l26.a", 700),
            ("ca.schca.s1.l26.b", 700),
            ("ca.schca.s1.l27.a", 60800),
            ("ca.schca.s1.l27.b", 10000),
            ("ca.schca.s1.l27.c", 900),
            ("ca.f540.l14", 10000),
            ("ca.f540.l16", 900),
        ] {
            assert_eq!(dollars(&g, id), Money::from_dollars(n), "{id}");
        }
        assert_eq!(
            g.get_value("ca.schca.l1h.description").as_str(),
            Some("Employer HSA contribution")
        );
    }
    #[test]
    fn educator_hsa_disallowance_negative_transfer_and_no_schedule1a_addback() {
        let g = graph(
            "single",
            70000,
            &[
                ("us.sch1.l11", d(300)),
                ("us.sch1.l13", d(2000)),
                ("us.sch1a.l38", d(12000)),
                ("us.f1040.l6b", d(1000)),
                ("us.sch1.l7", d(500)),
            ],
        );
        assert_eq!(dollars(&g, "ca.schca.s1.l27.b"), Money::from_dollars(-800));
        assert_eq!(dollars(&g, "ca.f540.l14"), Money::ZERO);
        assert_eq!(dollars(&g, "ca.f540.l16"), Money::from_dollars(800));
        assert_eq!(dollars(&g, "ca.f540.l17"), Money::from_dollars(70800));
    }
    #[test]
    fn synthetic_scheduleca_full_flow_and_treasury_refund_example() {
        let g = graph(
            "single",
            112000,
            &[
                ("us.w2.0.box12a.code", Value::Text("W".into())),
                ("us.w2.0.box12a.amount", d(3500)),
                ("us.1099-int.0.box3", d(400)),
                ("us.sch1.l1", d(800)),
                ("ca.itemized.property_taxes", d(4000)),
                ("ca.itemized.charity", d(3000)),
                ("ca.itemized.tax_preparation_fees", d(400)),
            ],
        );
        assert_eq!(dollars(&g, "ca.f540.l17"), Money::from_dollars(114300));
        assert_eq!(dollars(&g, "ca.f540.l18"), Money::from_dollars(7000));
        let g = graph(
            "single",
            120000,
            &[
                ("us.sch1.l1", d(1200)),
                ("us.1099-int.0.box3", d(800)),
                ("us.scha.l5a", d(7000)),
            ],
        );
        assert_eq!(dollars(&g, "ca.f540.l17"), Money::from_dollars(118000));
        assert_eq!(dollars(&g, "ca.schca.s2.l5a.b"), Money::from_dollars(7000));
    }
    #[test]
    fn itemized_limitation_protected_federal_deductions_and_mfs_choice() {
        let threshold = Params::load()
            .itemized_deductions_limitation
            .threshold
            .single;
        let income = threshold.cents() / 100;
        for (agi, expected) in [
            (income, 20000),
            (income + 10000, 19400),
            (income + 1000000, 4000),
        ] {
            let g = graph("single", agi, &[("ca.itemized.property_taxes", d(20000))]);
            assert_eq!(
                dollars(&g, "ca.schca.s2.l29"),
                Money::from_dollars(expected)
            );
        }
        let g = graph(
            "single",
            income + 1000000,
            &[
                ("ca.itemized.property_taxes", d(20000)),
                ("us.scha.l9", d(10000)),
            ],
        );
        assert_eq!(dollars(&g, "ca.schca.s2.l29"), Money::from_dollars(14000));
        let g = graph(
            "mfs",
            50000,
            &[
                ("ca.spouse.itemizes", Value::Bool(true)),
                ("ca.itemized.property_taxes", d(1000)),
            ],
        );
        assert_eq!(dollars(&g, "ca.f540.l18"), Money::from_dollars(1000));
    }
    #[test]
    fn hsa_medical_uses_federal_agi_and_general_sales_tax_excluded() {
        let g = graph(
            "single",
            100000,
            &[
                ("us.scha.l1", d(6000)),
                ("ca.hsa.medical_expenses", d(5000)),
                ("us.scha.l5a", d(8000)),
                ("us.scha.l5b", d(10000)),
                ("us.scha.l5c", d(2000)),
                ("us.sch1.l13", d(5000)),
            ],
        );
        assert_eq!(dollars(&g, "ca.schca.s2.l4"), Money::from_dollars(3500));
        assert_eq!(dollars(&g, "ca.schca.s2.l7"), Money::from_dollars(12000));
    }
    #[test]
    fn synthetic_renter_examples_and_inclusive_limits() {
        for (s, income, credit) in [
            ("single", 42000, 60),
            ("single", 53994, 60),
            ("single", 53995, 0),
            ("mfj", 107988, 120),
            ("mfj", 107989, 0),
            ("mfj", 115000, 0),
        ] {
            let g = graph(
                s,
                income,
                &[("ca.renters.paid_rent_half_year", Value::Bool(true))],
            );
            assert_eq!(dollars(&g, "ca.f540.l46"), Money::from_dollars(credit));
        }
        let g = graph(
            "mfj",
            50000,
            &[
                ("ca.renters.paid_rent_half_year", Value::Bool(true)),
                (
                    "ca.renters.spouse_claimed_homeowners_exemption",
                    Value::Bool(true),
                ),
                ("ca.renters.spouses_lived_apart_all_year", Value::Bool(true)),
            ],
        );
        assert_eq!(dollars(&g, "ca.f540.l46"), Money::from_dollars(60));
    }
    #[test]
    fn synthetic_behavioral_health_tax_examples_and_threshold() {
        for (taxable, tax) in [(950000, 0), (1000000, 0), (1000100, 1), (1500000, 5000)] {
            let g = graph("single", taxable + 5706, &[]);
            assert_eq!(dollars(&g, "ca.f540.l62"), Money::from_dollars(tax));
        }
    }
    #[test]
    fn use_tax_synthetic_examples_and_ftb540_purchase_examples() {
        for (agi, expected) in [(65000, 6), (350000, 35), (0, 1), (-1000, 1)] {
            let g = graph(
                "single",
                agi,
                &[("ca.use_tax.method", Value::Text("lookup_table".into()))],
            );
            assert_eq!(dollars(&g, "ca.f540.l91"), Money::from_dollars(expected));
        }
        // FTB p.17 examples 1/3: television >= $1,000 uses worksheet. Example 2's
        // $300/$500/$250 purchases may use the lookup despite their $1,050 total.
        let worksheet = |purchase, small| {
            graph(
                "single",
                65000,
                &[
                    ("ca.use_tax.method", Value::Text("worksheet".into())),
                    ("ca.use_tax.purchases_1000_or_more", d(purchase)),
                    ("ca.use_tax.local_rate", Value::Text("9.25".into())),
                    ("ca.use_tax.purchases_under_1000", Value::Bool(small)),
                ],
            )
        };
        assert_eq!(
            dollars(&worksheet(2000, false), "ca.f540.l91"),
            Money::from_dollars(185)
        );
        assert_eq!(
            dollars(&worksheet(1000, true), "ca.f540.l91"),
            Money::from_dollars(99)
        );
        assert_eq!(
            dollars(&worksheet(2300, false), "ca.f540.l91"),
            Money::from_dollars(213)
        );
    }
    #[test]
    fn withholding_only_ca_and_use_tax_other_state_credit_capped() {
        let g = graph(
            "single",
            50000,
            &[
                ("us.w2.0.box15", Value::Text("NV".into())),
                ("us.w2.0.box17", d(500)),
                ("us.w2.1.box15", Value::Text("CA".into())),
                ("us.w2.1.box17", d(1000)),
                ("ca.use_tax.method", Value::Text("worksheet".into())),
                ("ca.use_tax.purchases_1000_or_more", d(2000)),
                ("ca.use_tax.local_rate", Value::Text("9.25".into())),
                ("ca.use_tax.other_state_tax_paid", d(185)),
                ("ca.use_tax.purchases_under_1000", Value::Bool(true)),
            ],
        );
        assert_eq!(dollars(&g, "ca.f540.l71"), Money::from_dollars(1000));
        assert_eq!(dollars(&g, "ca.f540.l91"), Money::from_dollars(5));
    }

    #[test]
    fn unsupported_residency_filing_status_and_special_forms_are_explicit() {
        for fact in [
            ("ca.residency", Value::Text("part_year_resident".into())),
            ("ca.filing_status", Value::Text("mfj".into())),
            ("ca.hsa.archer_msa_rollover", d(1000)),
        ] {
            let g = graph("single", 50000, &[fact]);
            assert!(
                g.get_diagnostics()
                    .iter()
                    .any(|diag| diag.severity == t4a_graph::Severity::Unsupported)
            );
        }
    }

    #[test]
    fn hsa_capital_gain_flows_through_schedule_d_into_schca_l7a_and_l10() {
        let g = graph("single", 50_000, &[("ca.hsa.capital_gain", d(1000))]);
        assert_eq!(g.get_value("ca.schd.required"), &Value::Bool(true));
        assert_eq!(dollars(&g, "ca.schd.l1.e"), Money::from_dollars(1000));
        assert_eq!(dollars(&g, "ca.schd.l11"), Money::from_dollars(1000));
        assert_eq!(dollars(&g, "ca.schd.l12b"), Money::from_dollars(1000));
        assert_eq!(dollars(&g, "ca.schca.l7a.c"), Money::from_dollars(1000));
        assert_eq!(dollars(&g, "ca.schca.s1.l10.c"), Money::from_dollars(1000));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == t4a_graph::Severity::Unsupported),
            "unexpected unsupported diagnostics: {:?}",
            g.get_diagnostics()
        );
    }

    #[test]
    fn ca_charitable_deduction_limits_and_boundaries() {
        // Cash gifts <= 50% CA AGI (e.g. 40,000 on 100,000 CA AGI) pass without unsupported diagnostic.
        let clean = graph("single", 100_000, &[("us.scha.l11", d(40_000))]);
        assert_eq!(
            dollars(&clean, "ca.schca.s2.l14"),
            Money::from_dollars(40_000)
        );
        assert!(
            !clean
                .get_diagnostics()
                .iter()
                .any(|diag| diag.ids.contains(&"ca.itemized.charity".into()))
        );

        // Cash gifts > 50% CA AGI (e.g. 55,000 on 100,000 CA AGI) require CA-specific worksheet.
        let over_limit = graph("single", 100_000, &[("us.scha.l11", d(55_000))]);
        assert_eq!(
            dollars(&over_limit, "ca.schca.s2.l14"),
            Money::from_dollars(55_000)
        );
        assert!(
            over_limit
                .get_diagnostics()
                .iter()
                .any(|diag| diag.ids.contains(&"ca.itemized.charity".into())
                    && diag.message.contains("California-specific worksheet"))
        );

        // Noncash gifts present (us.scha.l12 > 0) require CA-specific worksheet.
        let noncash = graph(
            "single",
            100_000,
            &[("us.scha.l11", d(1_000)), ("us.scha.l12", d(200))],
        );
        assert!(
            noncash
                .get_diagnostics()
                .iter()
                .any(|diag| diag.ids.contains(&"ca.itemized.charity".into())
                    && diag.message.contains("California-specific worksheet"))
        );

        // Prior-year carryovers present (us.scha.l13 > 0) require CA-specific worksheet.
        let carryover = graph(
            "single",
            100_000,
            &[("us.scha.l11", d(1_000)), ("us.scha.l13", d(500))],
        );
        assert!(
            carryover
                .get_diagnostics()
                .iter()
                .any(|diag| diag.ids.contains(&"ca.itemized.charity".into())
                    && diag.message.contains("California-specific worksheet"))
        );
    }
}
