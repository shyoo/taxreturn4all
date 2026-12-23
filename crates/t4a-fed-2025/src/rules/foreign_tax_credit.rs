//! The affirmative no-Form-1116 election; full Form 1116 is deliberately unsupported.
use super::*;
use serde::Deserialize;
use std::sync::OnceLock;

const C: &str = "i1116 (2025) pp.1-3,19-20,25; Schedule 3 (2025) line 1";
const CONFIRMATIONS: &[&str] = &[
    "us.foreign_tax.is_eligible_individual",
    "us.foreign_tax.has_only_passive_foreign_income",
    "us.foreign_tax.has_all_income_on_qualified_statements",
    "us.foreign_tax.has_no_line12_reductions",
    "us.foreign_tax.has_no_special_cases",
];

#[derive(Deserialize)]
struct ElectionParams {
    source: String,
    single_limit: Money,
    joint_limit: Money,
}

fn params() -> &'static ElectionParams {
    static P: OnceLock<ElectionParams> = OnceLock::new();
    P.get_or_init(|| {
        let p: ElectionParams = toml::from_str(include_str!("../../foreign-tax-params.toml"))
            .expect("verified election parameters");
        assert!(!p.source.is_empty());
        p
    })
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "us.foreign_tax.full_form_review",
        "Review unsupported Form 1116 inputs",
        "Allow direct § 904(j) election and supported Form 1116 passive/general/branch baskets; flag unimplemented special Form 1116 facts",
        C,
        &["us.f1116.**"],
        |c| {
            let mut supported = true;
            for (id, _) in c.query("us.f1116.**") {
                if id.starts_with("us.f1116.ws.election.")
                    || id.starts_with("us.f1116.passive.")
                    || id.starts_with("us.f1116.general.")
                    || id.starts_with("us.f1116.branch.")
                    || id.starts_with("us.f1116.amt.")
                    || matches!(
                        id,
                        "us.f1116.elect_full_form"
                            | "us.f1116.gross_worldwide_income"
                            | "us.f1116.full_form_active"
                            | "us.f1116.l18"
                            | "us.f1116.l20"
                            | "us.f1116.l25"
                            | "us.f1116.l26"
                            | "us.f1116.l27"
                            | "us.f1116.l32"
                            | "us.f1116.l33"
                            | "us.f1116.l34"
                            | "us.f1116.l35"
                    )
                {
                    continue;
                }
                c.emit_unsupported(
                    "Specialized Form 1116 inputs require computation outside supported passive/general/branch baskets",
                    vec![id.into()],
                    Some(C.into()),
                );
                supported = false;
            }
            Value::Bool(supported)
        },
    )?;
    let mut eligibility_deps = vec![
        "us.foreign_tax.elect_without_1116",
        "us.foreign_tax.has_other_foreign_taxes",
        "us.foreign_tax.has_redetermination",
        "us.f1116.elect_full_form",
        "us.f1116.passive.gross_foreign_income",
        "us.f1116.passive.l1a_input",
        "us.f1116.general.gross_foreign_income",
        "us.f1116.general.tax_paid",
        "us.f1116.branch.gross_foreign_income",
        "us.f1116.branch.tax_paid",
        "us.f2555.l43",
        "us.f8978.l14",
        "us.scha.taxes.foreign_income",
        "us.1099-div.*.box7",
        "us.1099-int.*.box6",
        "us.1099-div.*.foreign_tax.*",
        "us.1099-int.*.foreign_tax.*",
        "us.f1116.ws.election.l1",
        "us.f1116.ws.election.l2",
    ];
    eligibility_deps.extend_from_slice(CONFIRMATIONS);
    for kind in ["1099-div", "1099-int"] {
        // Each statement must establish creditability; withholding alone is insufficient.
        let tax_box = if kind == "1099-div" { "box7" } else { "box6" };
        let tax_pattern = format!("us.{kind}.*.{tax_box}");
        let refund_pattern = format!("us.{kind}.*.foreign_tax.refundable_excess");
        let related_pattern = format!("us.{kind}.*.foreign_tax.related_payment_tax");
        let eligible_pattern = format!("us.{kind}.*.foreign_tax.is_eligible");
        let node_id = format!("us.foreign_tax.{kind}.creditable");
        let query_pattern = tax_pattern.clone();
        node(
            g,
            &node_id,
            "Creditable statement foreign taxes",
            "sum(max(0, withholding - refundable excess - related-payment withholding)); require complete factual creditability review",
            C,
            &[
                &tax_pattern,
                &refund_pattern,
                &related_pattern,
                &eligible_pattern,
            ],
            move |c| {
                let mut total = Money::ZERO;
                for (id, val) in c.query(&query_pattern) {
                    let prefix = id.trim_end_matches(tax_box);
                    let eligibility = format!("{prefix}foreign_tax.is_eligible");
                    let refund = format!("{prefix}foreign_tax.refundable_excess");
                    let related = format!("{prefix}foreign_tax.related_payment_tax");
                    let amount = val.as_money().unwrap_or(Money::ZERO);
                    if amount < Money::ZERO
                        || c.get_money(&refund) < Money::ZERO
                        || c.get_money(&related) < Money::ZERO
                    {
                        c.emit_error(
                            "Foreign tax amounts and disallowances must be nonnegative",
                            vec![id.into()],
                            Some(C.into()),
                        );
                        continue;
                    }
                    if c.get(&eligibility).as_bool() != Some(true)
                        || c.get(&refund).as_money().is_none()
                        || c.get(&related).as_money().is_none()
                    {
                        c.emit_unsupported("Confirm statement creditability, holding period, country eligibility, and all disallowances; enter refundable excess and related-payment withholding explicitly", vec![eligibility, refund, related], Some(C.into()));
                        continue;
                    }
                    if c.get_money(&refund) + c.get_money(&related) > amount {
                        c.emit_error(
                            "Foreign tax disallowances exceed withholding",
                            vec![id.into()],
                            Some(C.into()),
                        );
                        continue;
                    }
                    total += (amount - c.get_money(&refund) - c.get_money(&related)).non_negative();
                }
                Value::Money(total)
            },
        )?;
    }
    sum(
        g,
        "us.f1116.ws.election.l1",
        "Creditable foreign taxes",
        C,
        &[
            "us.foreign_tax.1099-div.creditable",
            "us.foreign_tax.1099-int.creditable",
        ],
    )?;
    money(
        g,
        "us.f1116.ws.election.l2",
        "No-Form-1116 election threshold",
        "600 if MFJ; 300 otherwise",
        C,
        &["us.filing_status"],
        |c| {
            if status(c) == FilingStatus::Mfj {
                params().joint_limit
            } else {
                params().single_limit
            }
        },
    )?;
    node(
        g,
        "us.f1116.ws.election.l3",
        "No-Form-1116 election eligibility",
        "affirmative election plus every eligibility confirmation and creditable tax within threshold",
        C,
        &eligibility_deps,
        |c| {
            let active = c.get_bool("us.foreign_tax.elect_without_1116")
                || !c.query("us.1099-div.*.box7").is_empty()
                || !c.query("us.1099-int.*.box6").is_empty()
                || c.get_bool("us.foreign_tax.has_other_foreign_taxes")
                || c.get_bool("us.foreign_tax.has_redetermination");
            if !active {
                return Value::Bool(false);
            }
            let full_form_requested = c.get_bool("us.f1116.elect_full_form")
                || c.get_money("us.f1116.general.gross_foreign_income") > Money::ZERO
                || c.get_money("us.f1116.general.tax_paid") > Money::ZERO
                || c.get_money("us.f1116.branch.gross_foreign_income") > Money::ZERO
                || c.get_money("us.f1116.branch.tax_paid") > Money::ZERO
                || c.get_money("us.f1116.passive.gross_foreign_income") > Money::ZERO
                || c.get_money("us.f1116.passive.l1a_input") > Money::ZERO;
            if full_form_requested {
                return Value::Bool(false);
            }
            let mut eligible = true;
            for (pattern, tax_box) in [
                ("us.1099-div.*.box7", "box7"),
                ("us.1099-int.*.box6", "box6"),
            ] {
                for (id, amount) in c.query(pattern) {
                    let prefix = id.trim_end_matches(tax_box);
                    if c.get(&format!("{prefix}foreign_tax.is_eligible")).as_bool() != Some(true)
                        || c.get(&format!("{prefix}foreign_tax.refundable_excess"))
                            .as_money()
                            .is_none()
                        || c.get(&format!("{prefix}foreign_tax.related_payment_tax"))
                            .as_money()
                            .is_none()
                        || amount.as_money().is_none_or(|m| m < Money::ZERO)
                    {
                        eligible = false;
                    }
                }
            }
            if c.get_money("us.f1116.ws.election.l1") > c.get_money("us.f1116.ws.election.l2") {
                return Value::Bool(false);
            }
            for id in CONFIRMATIONS
                .iter()
                .copied()
                .chain(["us.foreign_tax.elect_without_1116"])
            {
                if c.get(id).as_bool() != Some(true) {
                    c.emit_unsupported("The no-Form-1116 election requires an affirmative answer to every eligibility condition; full Form 1116 and deduction alternatives require separate support", vec![id.into()], Some(C.into()));
                    eligible = false;
                }
            }
            for id in [
                "us.foreign_tax.has_other_foreign_taxes",
                "us.foreign_tax.has_redetermination",
            ] {
                if c.get_bool(id) {
                    unsupported(c, id, C);
                    eligible = false;
                }
            }
            if c.get_money("us.f2555.l43") > Money::ZERO {
                unsupported(c, "us.f2555.l43", C);
                eligible = false;
            }
            for id in ["us.f8978.l14", "us.scha.taxes.foreign_income"] {
                if !c.get(id).is_absent() {
                    unsupported(c, id, C);
                    eligible = false;
                }
            }
            Value::Bool(eligible)
        },
    )?;
    money(
        g,
        "us.f1116.ws.election.l4",
        "Regular income tax for foreign tax election",
        "max(0, Form 1040 line 16 + Schedule 2 line 1z - Form 4972 tax)",
        C,
        &["us.f1040.l16", "us.sch2.l1z", "us.f4972.l30"],
        |c| {
            (c.get_money("us.f1040.l16") + c.get_money("us.sch2.l1z") - c.get_money("us.f4972.l30"))
                .non_negative()
        },
    )?;
    money(
        g,
        "us.foreign_tax.credit",
        "Foreign tax credit (Schedule 3 line 1)",
        "Direct § 904(j) election credit when eligible; otherwise Form 1116 line 35",
        C,
        &[
            "us.f1116.ws.election.l1",
            "us.f1116.ws.election.l3",
            "us.f1116.ws.election.l4",
            "us.f1116.full_form_active",
            "us.f1116.l35",
            "us.foreign_tax.full_form_review",
        ],
        |c| {
            if !c.get_bool("us.foreign_tax.full_form_review") {
                return Money::ZERO;
            }
            if c.get_bool("us.f1116.ws.election.l3") {
                c.get_money("us.f1116.ws.election.l1")
                    .min(c.get_money("us.f1116.ws.election.l4"))
            } else if c.get_bool("us.f1116.full_form_active") {
                c.get_money("us.f1116.l35")
            } else {
                Money::ZERO
            }
        },
    )
}

pub fn register_interview(interview: &mut InterviewRegistry) {
    let mut questions: Vec<(String, QuestionKind, String, &str)> = CONFIRMATIONS.iter().map(|id| ((*id).into(), QuestionKind::Bool, input_label(id), match *id {
        "us.foreign_tax.is_eligible_individual" => "Confirm a US individual resident/citizen return, with no estate, trust, nonresident or territorial special circumstances.",
        "us.foreign_tax.has_only_passive_foreign_income" => "Confirm every item of foreign-source gross income, including income with no foreign withholding, is passive category income for this election.",
        "us.foreign_tax.has_all_income_on_qualified_statements" => "Confirm all foreign-source income and taxes appear on ordinary Forms 1099-DIV/1099-INT qualified payee statements; K-1/K-3 and substitute-statement classification are unsupported.",
        "us.foreign_tax.has_no_line12_reductions" => "Confirm none of Form 1116 line 12 reductions apply: excluded income, territories, oil/gas, minerals, reporting failures, boycott or tax splitting.",
        _ => "Confirm no CFC/PTEP, section 962, treaty resourcing, special preferred-stock holding period, foreign currency conversion, or other specialized foreign tax situations.",
    })).collect();
    questions.push(("us.foreign_tax.elect_without_1116".into(), QuestionKind::Bool, input_label("us.foreign_tax.elect_without_1116"), "Elect the credit without Form 1116 for this year. No current-year excess carryover is created and prior-year carryovers cannot be used this year; their original expiration remains unchanged."));
    questions.push(("us.foreign_tax.has_other_foreign_taxes".into(), QuestionKind::Bool, input_label("us.foreign_tax.has_other_foreign_taxes"), "Were foreign taxes paid outside the entered ordinary Forms 1099-DIV and 1099-INT? Such taxes require separate Form 1116 support."));
    questions.push(("us.foreign_tax.has_redetermination".into(), QuestionKind::Bool, input_label("us.foreign_tax.has_redetermination"), "Did any prior-year foreign tax change? Foreign tax redeterminations require Form 1116 Schedule C support."));
    questions.push(("us.f1116.passive.gross_foreign_income".into(), QuestionKind::Money, "Foreign-source gross passive income (dividends & interest)".into(), "Enter total foreign-source gross passive income (such as foreign-source dividends and interest shown on your brokerage foreign-tax supplement) when claiming Form 1116.\nExample: If your ETF foreign-tax statement reports $4,500 of foreign-source dividends and $450 of foreign tax withheld, enter 4500.00."));
    questions.push(("us.f1116.elect_full_form".into(), QuestionKind::Bool, "Compute Form 1116 even if under the $300 / $600 direct limit".into(), "Check Yes if you want to compute Form 1116 even when total creditable foreign taxes are $300 or less ($600 MFJ) — for example, to claim a prior-year carryover or build a carryforward."));
    questions.push(("us.f1116.passive.l10_input".into(), QuestionKind::Money, "Prior-year passive foreign tax credit carryover (Form 1116 Line 10)".into(), "Enter any unused passive-category foreign tax credit carried forward from prior years (Form 1116 Schedule B, line 10).\nExample: Enter 0.00 if you have no prior-year foreign tax credit carryover."));
    questions.push(("us.f1116.general.gross_foreign_income".into(), QuestionKind::Money, "Foreign-source gross general category income (foreign wages / business)".into(), "Enter foreign-source gross general category income (such as foreign wages or active business income) if filing Form 1116 for the general basket.\nExample: Leave blank if all your foreign taxes are from dividends or interest."));
    questions.push(("us.f1116.general.tax_paid".into(), QuestionKind::Money, "Foreign income tax paid on general category income".into(), "Enter foreign income taxes paid or accrued on general category income.\nExample: Leave blank if you only have passive investment foreign taxes."));
    for kind in ["1099-div", "1099-int"] {
        for (field, kind_of_question, help) in [
            (
                "is_eligible",
                QuestionKind::Bool,
                "Confirm income-tax creditability, eligible country, the ordinary 16-day holding requirement in the 31-day window, and no subsidy, contingent tax, disallowed tax, interest or penalties. Amounts excluded for refund or related payments are entered separately.",
            ),
            (
                "refundable_excess",
                QuestionKind::Money,
                "Foreign withholding above legal liability, including refunds available whether or not requested. Enter zero explicitly if none.",
            ),
            (
                "related_payment_tax",
                QuestionKind::Money,
                "Foreign withholding attributable to related payments on substantially similar property. Enter zero explicitly if none.",
            ),
        ] {
            let id = format!("us.{kind}.*.foreign_tax.{field}");
            let label = input_label(&id);
            questions.push((id, kind_of_question, label, help));
        }
    }
    for (id, kind, label, help) in questions {
        interview.register_question(
            QuestionDef::new(&id, kind, "federal", &label)
                .with_help(help)
                .with_citation(C)
                .with_condition(|_| true),
        );
    }
}
