//! Source-box routing. Source amounts stay in cents until a destination line is rounded.
use super::*;
use t4a_model::document::{W2Box14Category, classify_w2_box14_label};
const W: &str = "irs.fw2.2025 PDF pp.4,7,9, Instructions for Employee";
const R: &str =
    "irs.f1099r.2025 PDF pp.4-5; irs.i1099r.2025 pp.18-20 Table 1; i1040 (2025) pp.28-30";
const A: &str = "irs.f5498.2025 PDF pp.3-4, Instructions for Participant";
const S: &str = "Pub 915 (2025) pp.15,20-22, SSA-1099 boxes 5 and 6";

fn owned(c: &EvalContext, prefix: &str, person: &str) -> bool {
    c.get_str(&format!("{prefix}.owner")).unwrap_or("taxpayer") == person
}
fn bases(c: &EvalContext, kind: &str) -> BTreeSet<String> {
    c.query(&format!("us.{kind}.*.**"))
        .into_iter()
        .filter_map(|(id, _)| {
            let index = id.split('.').nth(2)?;
            index.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
}
fn iter_w2_box14_slots(c: &EvalContext) -> Vec<(String, String)> {
    let mut slots: BTreeSet<(String, String)> = BTreeSet::new();
    for slot in ["box14a", "box14b", "box14c", "box14d"] {
        let suffix = format!(".{slot}");
        for (id, val) in c.query(&format!("us.w2.*.{slot}.*")) {
            if val.is_absent() {
                continue;
            }
            let Some((slot_prefix, field)) = id.rsplit_once('.') else {
                continue;
            };
            if !matches!(field, "label" | "code" | "amount") {
                continue;
            }
            let Some(doc_prefix) = slot_prefix.strip_suffix(&suffix) else {
                continue;
            };
            slots.insert((doc_prefix.to_string(), slot_prefix.to_string()));
        }
    }
    for field in ["label", "code", "amount"] {
        let field_suffix = format!(".{field}");
        for (id, val) in c.query(&format!("us.w2.*.box14.*.{field}")) {
            if val.is_absent() {
                continue;
            }
            let Some(slot_prefix) = id.strip_suffix(&field_suffix) else {
                continue;
            };
            let Some((doc_prefix, idx)) = slot_prefix.split_once(".box14.") else {
                continue;
            };
            if idx.is_empty() || !idx.chars().all(|ch| ch.is_ascii_digit()) {
                continue;
            }
            slots.insert((doc_prefix.to_string(), slot_prefix.to_string()));
        }
    }
    slots.into_iter().collect()
}

fn classify_w2_box14_slot(
    c: &EvalContext,
    slot_prefix: &str,
    state_box15: Option<&str>,
) -> (W2Box14Category, Option<String>) {
    let label_str = c
        .get(&format!("{slot_prefix}.label"))
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let code_str = c
        .get(&format!("{slot_prefix}.code"))
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    match (&label_str, &code_str) {
        (None, None) => (W2Box14Category::Unclassified, None),
        (Some(lbl), None) => (classify_w2_box14_label(lbl, state_box15), Some(lbl.clone())),
        (None, Some(cd)) => (classify_w2_box14_label(cd, state_box15), Some(cd.clone())),
        (Some(lbl), Some(cd)) => {
            let c1 = classify_w2_box14_label(lbl, state_box15);
            let c2 = classify_w2_box14_label(cd, state_box15);
            let category = if c1 == c2 {
                c1
            } else {
                W2Box14Category::Unclassified
            };
            (category, Some(lbl.clone()))
        }
    }
}

/// Sums mandatory California State Disability Insurance / Paid Family Leave (`CASDI` / `CA SDI`
/// / `CA PFL`) reported in W-2 Box 14 across all W-2s for Federal Schedule A Line 5a.
///
/// Citations: `irs.i1040sca.2025`, p. 3 (Line 5a); Rev. Rul. 81-194, 1981-2 C.B. 54.
pub(super) fn sum_w2_box14_mandatory_salt(c: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for (doc_prefix, slot_prefix) in iter_w2_box14_slots(c) {
        let state_box15 = c.get(&format!("{doc_prefix}.box15")).as_str();
        let (category, _) = classify_w2_box14_slot(c, &slot_prefix, state_box15);
        if category == W2Box14Category::CaliforniaMandatorySdi {
            total += c.get_money(&format!("{slot_prefix}.amount")).non_negative();
        }
    }
    total
}

fn code_sum(c: &EvalContext, codes: &[&str], person: Option<&str>) -> Money {
    let mut total = Money::ZERO;
    for b in bases(c, "w2") {
        if person.is_some_and(|p| !owned(c, &b, p)) {
            continue;
        }
        for slot in ["a", "b", "c", "d"] {
            if c.get_str(&format!("{b}.box12{slot}.code"))
                .is_some_and(|s| codes.contains(&s))
            {
                total += c.get_money(&format!("{b}.box12{slot}.amount"));
            }
        }
    }
    total
}

pub(super) fn has_w2_box12_code(c: &EvalContext, code: &str) -> bool {
    code_sum(c, &[code], None) > Money::ZERO
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    raw_money(
        g,
        "us.documents.private_activity_interest",
        "Private activity bond interest",
        "INT box9 plus DIV box13 are subsets of exempt interest; security-specific premium allocation remains unsupported",
        "irs.f1099int.2024 PDF p.5 box9; irs.f1099div.2024 PDF p.5 box13",
        &["us.1099-int.*.**", "us.1099-div.*.box13"],
        |c| {
            for b in bases(c, "1099-int") {
                if !c.get_money(&format!("{b}.box9")).is_zero()
                    && !c.get_money(&format!("{b}.box13")).is_zero()
                {
                    unsupported(
                        c,
                        &format!("{b}.private_activity_premium_allocation"),
                        "irs.f1099int.2024 PDF pp.5,7 boxes9,13",
                    );
                }
            }
            c.sum_money("us.1099-int.*.box9") + c.sum_money("us.1099-div.*.box13")
        },
    )?;
    for (id, codes) in [
        ("us.documents.uncollected_fica", vec!["A", "B", "M", "N"]),
        ("us.documents.uncollected_medicare", vec!["B", "N"]),
        ("us.documents.combat_pay", vec!["Q"]),
        ("us.documents.adoption_benefits", vec!["T"]),
    ] {
        raw_money(
            g,
            id,
            "W-2 coded amount",
            "Sum box 12 amounts paired with the specified codes",
            W,
            &["us.w2.*.**"],
            move |c| code_sum(c, &codes, None),
        )?;
    }
    for person in ["taxpayer", "spouse"] {
        raw_money(
            g,
            &format!("us.documents.{person}.hsa_year_end_value"),
            "HSA source account value",
            "Sum HSA Form 5498-SA box5, exclude Archer/Medicare MSA",
            "irs.f5498sa.2025 PDF pp.3-4 boxes5-6",
            &["us.5498-sa.*.**"],
            move |c| {
                bases(c, "5498-sa")
                    .iter()
                    .filter(|b| owned(c, b, person) && c.get_bool(&format!("{b}.box6.hsa")))
                    .map(|b| c.get_money(&format!("{b}.box5")))
                    .sum()
            },
        )?;
        node(
            g,
            &format!("us.documents.{person}.covered_by_workplace_plan"),
            "Workplace retirement coverage",
            "Any owner W-2 retirement checkbox",
            W,
            &["us.w2.*.**"],
            move |c| {
                Value::Bool(
                    bases(c, "w2").iter().any(|b| {
                        owned(c, b, person) && c.get_bool(&format!("{b}.box13.retirement"))
                    }),
                )
            },
        )?;
        raw_money(
            g,
            &format!("us.hsa.{person}.employer_contributions"),
            "Employer HSA contributions",
            "Owner W-2 code W; includes cafeteria salary reductions",
            W,
            &["us.w2.*.**"],
            move |c| code_sum(c, &["W"], Some(person)),
        )?;
        for (id, box_id) in [("distributions", "1"), ("returned_excess_earnings", "2")] {
            raw_money(
                g,
                &format!("us.hsa.{person}.{id}"),
                "HSA source distribution",
                "Owner HSA 1099-SA boxes 1/2; code 2 excess returns are classified separately by Form 8889",
                "irs.f1099sa.2025 PDF pp.3-4 boxes 1-3,5",
                &["us.1099-sa.*.**"],
                move |c| {
                    bases(c, "1099-sa")
                        .iter()
                        .filter(|b| owned(c, b, person) && c.get_bool(&format!("{b}.box5.hsa")))
                        .map(|b| c.get_money(&format!("{b}.box{box_id}")))
                        .sum()
                },
            )?;
        }
        for (id, conversion) in [("distributions", false), ("conversions", true)] {
            let extra = format!("us.ira.{person}.additional_{id}");
            raw_money(
                g,
                &format!("us.ira.{person}.{id}"),
                "Traditional IRA distribution",
                "Owner IRA/SEP/SIMPLE 1099-R gross classified by conversion confirmation, plus separately documented amounts",
                R,
                &["us.1099-r.*.**", &extra.clone()],
                move |c| {
                    let mut total = c.get_money(&extra);
                    for b in bases(c, "1099-r") {
                        if owned(c, &b, person)
                            && c.get_bool(&format!("{b}.box7.ira_sep_simple"))
                            && c.get_bool(&format!("{b}.is_conversion")) == conversion
                        {
                            let code = c.get_str(&format!("{b}.box7")).unwrap_or("");
                            if matches!(code, "1" | "2" | "7" | "S") {
                                total += c.get_money(&format!("{b}.box1"));
                            }
                        }
                    }
                    total
                },
            )?;
        }
        for (id, box_id) in [("ira_contributions", "1"), ("ira_year_end_value", "5")] {
            raw_money(
                g,
                &format!("us.documents.{person}.{id}"),
                "Traditional IRA source ledger",
                "Owner Form 5498 traditional contributions / aggregate traditional SEP SIMPLE FMV; excludes Roth accounts",
                A,
                &["us.5498.*.**"],
                move |c| {
                    bases(c, "5498")
                        .iter()
                        .filter(|b| {
                            owned(c, b, person)
                                && (c.get_bool(&format!("{b}.box7.ira"))
                                    || (box_id == "5"
                                        && (c.get_bool(&format!("{b}.box7.sep"))
                                            || c.get_bool(&format!("{b}.box7.simple")))))
                                && !c.get_bool(&format!("{b}.box7.roth_ira"))
                        })
                        .map(|b| c.get_money(&format!("{b}.box{box_id}")))
                        .sum()
                },
            )?;
        }
    }
    for (id, taxable) in [("us.pension.gross", false), ("us.pension.taxable", true)] {
        raw_money(
            g,
            id,
            "Pension distribution",
            "Non-IRA 1099-R gross / stated taxable amount for supported codes 1,2,7; unknown taxable amount blocks filing",
            R,
            &["us.1099-r.*.**"],
            move |c| {
                let mut total = Money::ZERO;
                for b in bases(c, "1099-r") {
                    if c.get_bool(&format!("{b}.box7.ira_sep_simple")) {
                        continue;
                    }
                    let code = c.get_str(&format!("{b}.box7")).unwrap_or("");
                    if !matches!(code, "1" | "2" | "7") {
                        continue;
                    }
                    if taxable
                        && (c.get_bool(&format!("{b}.box2b.taxable_not_determined"))
                            || c.get(&format!("{b}.box2a")).is_absent())
                    {
                        unsupported(c, &format!("{b}.box2a"), R);
                    }
                    total += c.get_money(&format!("{b}.box{}", if taxable { "2a" } else { "1" }));
                }
                total
            },
        )?;
    }
    raw_money(
        g,
        "us.ssa1099.benefits",
        "Net Social Security benefits",
        "Sum SSA-1099 box 5 across joint filers; repayments already reflected",
        S,
        &["us.ssa-1099.*.**"],
        |c| {
            for b in bases(c, "ssa-1099") {
                if c.get(&format!("{b}.box5")).is_absent() {
                    unsupported(c, &format!("{b}.box5"), S);
                }
                if c.get_bool(&format!("{b}.has_prior_year_lump_sum")) {
                    unsupported(c, &format!("{b}.has_prior_year_lump_sum"), S);
                }
            }
            // Keep the signed SSA total until the SS worksheet combines any RRB benefits.
            // Pub 915 p.15 permits a negative form to offset another positive form.
            c.sum_money("us.ssa-1099.*.box5")
        },
    )?;
    raw_sum(
        g,
        "us.documents.ssa_withholding",
        "Social Security withholding",
        S,
        &["us.ssa-1099.*.box6"],
    )?;
    raw_sum(
        g,
        "us.documents.rtaa",
        "RTAA payments",
        "irs.f1099g.2024 PDF p.5, box 5",
        &["us.1099-g.*.box5"],
    )?;
    raw_sum(
        g,
        "us.documents.early_savings_penalty",
        "Savings early withdrawal penalty",
        "irs.f1099int.2024 PDF p.5 box 2; irs.f1099oid.2024 PDF p.5 box 3",
        &["us.1099-int.*.box2", "us.1099-oid.*.box3"],
    )?;
    node(
        g,
        "us.documents.unsupported",
        "Document validation",
        "Unsupported source-box transactions require additional computation before filing",
        R,
        &[
            "us.w2.*.**",
            "us.1099-int.*.**",
            "us.1099-oid.*.**",
            "us.ssa-1099.*.**",
            "us.1099-r.*.**",
            "us.1099-g.*.**",
            "us.1099-div.*.**",
            "us.1098.*.**",
            "us.5498.*.**",
            "us.1099-sa.*.**",
            "us.5498-sa.*.**",
            "us.filing_status",
            "us.hsa.taxpayer.returned_excess_distributions",
            "us.hsa.spouse.returned_excess_distributions",
        ],
        |c| {
            for kind in [
                "w2", "1099-int", "1099-div", "1099-oid", "1099-g", "1099-r", "1099-sa",
                "ssa-1099", "1098", "5498", "5498-sa",
            ] {
                for b in bases(c, kind) {
                    if matches!(kind, "1099-int" | "1099-oid")
                        && c.get_bool(&format!("{b}.has_fatca_filing_requirement"))
                    {
                        unsupported(
                            c,
                            &format!("{b}.has_fatca_filing_requirement"),
                            "Form 1099-INT/OID (Rev. January 2024) recipient instructions p.5, FATCA",
                        );
                    }
                    let owner = c.get_str(&format!("{b}.owner")).unwrap_or("taxpayer");
                    if !matches!(owner, "taxpayer" | "spouse")
                        || (owner == "spouse" && status(c) != FilingStatus::Mfj)
                    {
                        unsupported(
                            c,
                            &format!("{b}.owner"),
                            "i1040 (2025) pp.13-16, separate/joint return income",
                        );
                    }
                }
            }
            for b in bases(c, "1099-sa") {
                let code_id = format!("{b}.box3");
                let code = c
                    .get_str(&code_id)
                    .map(str::to_owned)
                    .unwrap_or_else(|| c.get_integer(&code_id).to_string());
                if !matches!(code.as_str(), "1" | "2") {
                    unsupported(c, &code_id, "irs.f1099sa.2025 PDF p.4 box3");
                }
                if code == "2" {
                    let owner = c.get_str(&format!("{b}.owner")).unwrap_or("taxpayer");
                    if c.get(&format!("us.hsa.{owner}.returned_excess_distributions"))
                        .is_absent()
                    {
                        unsupported(
                            c,
                            &format!("us.hsa.{owner}.returned_excess_distributions"),
                            "i8889 (2025) p.7 line14b; code2 classification required",
                        );
                    }
                }
            }
            // Elective deferrals are informational unless they exceed the Line 1h limit,
            // whose excess (net of catch-ups and Roth amounts) is not computed here.
            // F (SARSEP) and G/EE (457(b)) are counted too, so the guard over-flags rather than misses.
            let deferral_codes = ["D", "E", "AA", "BB", "S", "F", "G", "EE"];
            for person in ["taxpayer", "spouse"] {
                let total = code_sum(c, &deferral_codes, Some(person));
                let limit = if code_sum(c, &["S"], Some(person)).is_zero() {
                    Params::load().elective_deferral.limit
                } else {
                    Params::load().elective_deferral.simple_only_limit
                };
                if total > limit {
                    unsupported(
                        c,
                        &format!("us.documents.{person}.excess_elective_deferrals"),
                        "i1040 (2025) p.24, Line 1h, Excess elective deferrals",
                    );
                }
            }
            for b in bases(c, "w2") {
                for field in ["box8", "box9"] {
                    if present(c, &format!("{b}.{field}")) {
                        unsupported(c, &format!("{b}.{field}"), W);
                    }
                }
                let raw_b14 = c.get(&format!("{b}.box14"));
                if !raw_b14.is_absent()
                    && raw_b14.as_money() != Some(Money::ZERO)
                    && !raw_b14.as_str().is_some_and(|s| s.trim().is_empty())
                {
                    unsupported(c, &format!("{b}.box14"), W);
                }
                if c.get_bool(&format!("{b}.box13.statutory")) {
                    unsupported(c, &format!("{b}.box13.statutory"), W);
                }
                for slot in ["a", "b", "c", "d"] {
                    let id = format!("{b}.box12{slot}.code");
                    if let Some(code) = c.get_str(&id) {
                        if !matches!(
                            code,
                            "A" | "B"
                                | "C"
                                | "D"
                                | "E"
                                | "F"
                                | "G"
                                | "J"
                                | "L"
                                | "M"
                                | "N"
                                | "Q"
                                | "S"
                                | "T"
                                | "V"
                                | "W"
                                | "AA"
                                | "BB"
                                | "EE"
                                | "DD"
                        ) {
                            unsupported(c, &id, W);
                        }
                    } else if present(c, &format!("{b}.box12{slot}.amount")) {
                        unsupported(c, &id, W);
                    }
                }
            }
            for (doc_prefix, slot_prefix) in iter_w2_box14_slots(c) {
                let state_box15 = c.get(&format!("{doc_prefix}.box15")).as_str();
                let (category, _display_label) =
                    classify_w2_box14_slot(c, &slot_prefix, state_box15);
                let amt_id = format!("{slot_prefix}.amount");
                let amt_val = c.get(&amt_id);
                if let Some(m) = amt_val.as_money() {
                    if m < Money::ZERO {
                        c.emit_error(
                            "W-2 box 14 amount cannot be negative",
                            vec![format!("{doc_prefix}.box14"), amt_id],
                            Some(W.into()),
                        );
                        continue;
                    }
                } else if !amt_val.is_absent() {
                    c.emit_error(
                        "W-2 box 14 amount must be a dollar value",
                        vec![format!("{doc_prefix}.box14"), amt_id],
                        Some(W.into()),
                    );
                    continue;
                }
                if category == W2Box14Category::Unclassified
                    && (amt_val.is_absent() || amt_val.as_money().is_some_and(|m| m > Money::ZERO))
                {
                    unsupported(c, &format!("{doc_prefix}.box14"), W);
                }
            }
            for b in bases(c, "1099-r") {
                let code = c.get_str(&format!("{b}.box7")).unwrap_or("");
                if !matches!(code, "1" | "2" | "7" | "S") {
                    unsupported(c, &format!("{b}.box7"), R);
                }
                if code == "S" && !c.get_bool(&format!("{b}.box7.ira_sep_simple")) {
                    unsupported(c, &format!("{b}.box7.ira_sep_simple"), R);
                }
                let gross = c.get_money(&format!("{b}.box1"));
                let taxable = c.get_money(&format!("{b}.box2a"));
                if gross < Money::ZERO || taxable < Money::ZERO || taxable > gross {
                    c.emit_error(
                        "Retirement taxable amount must be between zero and gross distribution",
                        vec![format!("{b}.box1"), format!("{b}.box2a")],
                        Some(R.into()),
                    );
                }
                if c.get(&format!("{b}.box7.ira_sep_simple")).is_absent() {
                    unsupported(c, &format!("{b}.box7.ira_sep_simple"), R);
                }
                for field in [
                    "box3",
                    "box6",
                    "box8.amount",
                    "box8.percent",
                    "box9a",
                    "box10",
                    "box12",
                    "box13",
                    "rollover_amount",
                    "is_inherited",
                    "is_roth",
                ] {
                    if present(c, &format!("{b}.{field}")) {
                        unsupported(c, &format!("{b}.{field}"), R);
                    }
                }
                if !c.get_bool(&format!("{b}.box7.ira_sep_simple"))
                    && (c.get_bool(&format!("{b}.has_qcd"))
                        || c.get_money(&format!("{b}.qcd_amount")) > Money::ZERO)
                {
                    c.emit_error(
                        "Qualified charitable distributions (QCDs) only apply to IRAs, not employer pensions or 401(k) plans",
                        vec![format!("{b}.has_qcd"), format!("{b}.box7.ira_sep_simple")],
                        Some("irs.n-24-80.2024 p.5; irs.i1040gi.2025 p.27".into()),
                    );
                }
            }
            for b in bases(c, "ssa-1099") {
                if !c.get(&format!("{b}.box3")).is_absent()
                    && !c.get(&format!("{b}.box4")).is_absent()
                    && !c.get(&format!("{b}.box5")).is_absent()
                    && c.get_money(&format!("{b}.box3")) - c.get_money(&format!("{b}.box4"))
                        != c.get_money(&format!("{b}.box5"))
                {
                    c.emit_error(
                        "SSA-1099 net box 5 must equal benefits box 3 less repayments box 4",
                        vec![format!("{b}.box5")],
                        Some(S.into()),
                    );
                }
            }
            // Boxes 2b-2d belong to the capital rules, box 5 to Form 8995 and box 7 to the
            // foreign tax credit rules.
            for b in bases(c, "1099-div") {
                for field in ["box2e", "box2f", "box3", "box6", "box9", "box10", "box11"] {
                    if present(c, &format!("{b}.{field}")) {
                        unsupported(c, &format!("{b}.{field}"), "irs.f1099div.2024 PDF p.5");
                    }
                }
            }
            for b in bases(c, "1099-g") {
                for field in [
                    "box6",
                    "box7",
                    "box8",
                    "box9",
                    "is_identity_theft",
                    "has_contribution_adjustment",
                ] {
                    if present(c, &format!("{b}.{field}")) {
                        unsupported(c, &format!("{b}.{field}"), "irs.f1099g.2024 PDF p.5");
                    }
                }
            }
            for b in bases(c, "5498") {
                for field in [
                    "box4", "box6", "box8", "box9", "box10", "box13a", "box14a", "box15b",
                ] {
                    if present(c, &format!("{b}.{field}")) {
                        unsupported(c, &format!("{b}.{field}"), A);
                    }
                }
                if (present(c, &format!("{b}.box1")) || present(c, &format!("{b}.box5")))
                    && !["ira", "sep", "simple", "roth_ira"]
                        .iter()
                        .any(|kind| c.get_bool(&format!("{b}.box7.{kind}")))
                {
                    unsupported(c, &format!("{b}.box7"), A);
                }
            }
            for b in bases(c, "1098") {
                for field in ["box1", "box4", "box6", "box10"] {
                    if present(c, &format!("{b}.{field}")) {
                        unsupported(
                            c,
                            &format!("{b}.{field}"),
                            "irs.f1098.2025 PDF pp.3-4; Schedule A qualification/recovery calculation required",
                        );
                    }
                }
            }
            for kind in ["1099-sa", "5498-sa"] {
                for b in bases(c, kind) {
                    if !c.get_bool(&format!(
                        "{b}.box{}.hsa",
                        if kind == "1099-sa" { "5" } else { "6" }
                    )) {
                        unsupported(
                            c,
                            &format!("{b}.account_type"),
                            "irs.f1099sa.2025 PDF pp.3-4; irs.f5498sa.2025 PDF pp.3-4",
                        );
                    }
                }
            }
            Value::Bool(true)
        },
    )
}
fn present(c: &EvalContext, id: &str) -> bool {
    match c.get(id) {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        _ => true,
    }
}

fn raw_money(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |c| {
        Value::Money(f(c))
    })
}

fn raw_sum(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    deps: &[&str],
) -> Result<(), GraphError> {
    let owned: Vec<String> = deps.iter().map(|d| d.to_string()).collect();
    raw_money(g, id, label, &deps.join(" + "), cite, deps, move |c| {
        owned
            .iter()
            .map(|d| {
                if d.contains('*') {
                    c.sum_money(d)
                } else {
                    c.get_money(d)
                }
            })
            .sum()
    })
}
