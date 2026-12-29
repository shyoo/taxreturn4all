//! Registers known TY2026 document box patterns and validates W-2 box 12 / box 14 / box 10 boundaries.

use std::collections::BTreeSet;
use t4a_graph::{EvalContext, Graph};
use t4a_model::document::{W2Box14Category, classify_w2_box14_label};
use t4a_money::Money;
use t4a_tax_kernel::penalties_and_intake::{
    Box14AmountValidation, is_w2_active_retirement_participant, is_w2_box12_unsupported_triggered,
    is_w2_box14_raw_nonzero, is_w2_box14_unclassified_triggered, sum_document_cents_non_negative,
    sum_non_negative_selected_cents, validate_w2_box14_amount,
};

/// Recognized W-2 box 12 codes (`irs.fw2.2025`, `irs.f1040es.2026`, p. 3; `irs.p505.2026`, p. 2).
pub const W2_ELECTIVE_DEFERRAL_CODES: &[&str] = &["D", "E", "F", "G", "S", "AA", "BB", "EE"];
pub const W2_SUPPORTED_OTHER_CODES: &[&str] = &["C", "DD", "Q", "T", "TP", "TT", "V", "W"];
pub const W2_UNSUPPORTED_CODES: &[&str] = &[
    "A", "B", "J", "K", "L", "M", "N", "P", "R", "Y", "Z", "FF", "GG", "HH", "II",
];

/// Registers wildcard input patterns for TY2026 source documents and schedules so `t4a-model`
/// never flags valid boxes as unread.
pub fn register_inputs(g: &mut Graph) {
    let patterns = [
        ("us.w2.count", "Count of W-2 documents"),
        ("us.1099-int.count", "Count of 1099-INT documents"),
        ("us.1099-oid.count", "Count of 1099-OID documents"),
        ("us.1099-div.count", "Count of 1099-DIV documents"),
        ("us.1099-r.count", "Count of 1099-R documents"),
        ("us.1099-sa.count", "Count of 1099-SA documents"),
        ("us.5498-sa.count", "Count of 5498-SA documents"),
        ("us.ssa-1099.count", "Count of SSA-1099 documents"),
        ("us.1099-b.count", "Count of 1099-B documents"),
        ("us.1099-nec.count", "Count of 1099-NEC documents"),
        ("us.1099-misc.count", "Count of 1099-MISC documents"),
        ("us.1099-k.count", "Count of 1099-K documents"),
        ("us.1099-g.count", "Count of 1099-G documents"),
        ("us.1098-e.count", "Count of 1098-E documents"),
        ("us.1098.count", "Count of 1098 documents"),
        // Form 1098 Mortgage Interest
        ("us.1098.*.owner", "1098 owner"),
        ("us.1098.*.box1", "1098 box 1 mortgage interest received"),
        (
            "us.1098.*.box2",
            "1098 box 2 outstanding mortgage principal",
        ),
        ("us.1098.*.box3", "1098 box 3 mortgage origination date"),
        ("us.1098.*.box4", "1098 box 4 refund of overpaid interest"),
        ("us.1098.*.box5", "1098 box 5 mortgage insurance premiums"),
        ("us.1098.*.box6", "1098 box 6 points paid on purchase"),
        (
            "us.1098.*.box7",
            "1098 box 7 property address same as borrower",
        ),
        ("us.1098.*.box9", "1098 box 9 number of securing properties"),
        ("us.1098.*.box10", "1098 box 10 other information"),
        ("us.1098.*.box11", "1098 box 11 mortgage acquisition date"),
        // 1099-B state tax withheld
        ("us.1099-b.*.box16", "1099-B box 16 state tax withheld"),
        // W-2
        ("us.w2.*.owner", "W-2 owner"),
        ("us.w2.*.employer_key", "W-2 employer identifier"),
        ("us.w2.*.box1", "W-2 box 1 wages"),
        ("us.w2.*.box2", "W-2 box 2 federal withholding"),
        ("us.w2.*.box3", "W-2 box 3 Social Security wages"),
        ("us.w2.*.box4", "W-2 box 4 Social Security tax withheld"),
        ("us.w2.*.box5", "W-2 box 5 Medicare wages"),
        ("us.w2.*.box6", "W-2 box 6 Medicare tax withheld"),
        ("us.w2.*.box7", "W-2 box 7 Social Security tips"),
        ("us.w2.*.box7_qualified_tips", "W-2 box 7 qualified tips"),
        ("us.w2.*.box8", "W-2 box 8 allocated tips"),
        ("us.w2.*.box10", "W-2 box 10 dependent care benefits"),
        ("us.w2.*.box11", "W-2 box 11 nonqualified plans"),
        ("us.w2.*.box12a.code", "W-2 box 12a code"),
        ("us.w2.*.box12a.amount", "W-2 box 12a amount"),
        ("us.w2.*.box12a.year", "W-2 box 12a prior year"),
        (
            "us.w2.*.box12a.saver_eligible_amount",
            "W-2 box 12a Saver's Credit eligible amount",
        ),
        ("us.w2.*.box12b.code", "W-2 box 12b code"),
        ("us.w2.*.box12b.amount", "W-2 box 12b amount"),
        ("us.w2.*.box12b.year", "W-2 box 12b prior year"),
        (
            "us.w2.*.box12b.saver_eligible_amount",
            "W-2 box 12b Saver's Credit eligible amount",
        ),
        ("us.w2.*.box12c.code", "W-2 box 12c code"),
        ("us.w2.*.box12c.amount", "W-2 box 12c amount"),
        ("us.w2.*.box12c.year", "W-2 box 12c prior year"),
        (
            "us.w2.*.box12c.saver_eligible_amount",
            "W-2 box 12c Saver's Credit eligible amount",
        ),
        ("us.w2.*.box12d.code", "W-2 box 12d code"),
        ("us.w2.*.box12d.amount", "W-2 box 12d amount"),
        ("us.w2.*.box12d.year", "W-2 box 12d prior year"),
        (
            "us.w2.*.box12d.saver_eligible_amount",
            "W-2 box 12d Saver's Credit eligible amount",
        ),
        ("us.w2.*.box12.*.code", "W-2 additional box 12 code"),
        ("us.w2.*.box12.*.amount", "W-2 additional box 12 amount"),
        ("us.w2.*.box12.*.year", "W-2 additional box 12 prior year"),
        (
            "us.w2.*.box12.*.saver_eligible_amount",
            "W-2 additional box 12 Saver's Credit eligible amount",
        ),
        ("us.w2.*.box13.statutory", "W-2 box 13 statutory employee"),
        ("us.w2.*.box13.retirement", "W-2 box 13 retirement plan"),
        ("us.w2.*.box13.sick_pay", "W-2 box 13 third-party sick pay"),
        (
            "us.w2.*.box14b_treasury_tipped_occupation_code",
            "W-2 box 14b Treasury tipped occupation code",
        ),
        ("us.w2.*.box14", "W-2 box 14 other"),
        ("us.w2.*.box14a.label", "W-2 box 14a label"),
        ("us.w2.*.box14a.code", "W-2 box 14a code"),
        ("us.w2.*.box14a.amount", "W-2 box 14a amount"),
        ("us.w2.*.box14b.label", "W-2 box 14b label"),
        ("us.w2.*.box14b.code", "W-2 box 14b code"),
        ("us.w2.*.box14b.amount", "W-2 box 14b amount"),
        ("us.w2.*.box14c.label", "W-2 box 14c label"),
        ("us.w2.*.box14c.code", "W-2 box 14c code"),
        ("us.w2.*.box14c.amount", "W-2 box 14c amount"),
        ("us.w2.*.box14d.label", "W-2 box 14d label"),
        ("us.w2.*.box14d.code", "W-2 box 14d code"),
        ("us.w2.*.box14d.amount", "W-2 box 14d amount"),
        ("us.w2.*.box14.*.label", "W-2 box 14 item label"),
        ("us.w2.*.box14.*.code", "W-2 box 14 item code"),
        ("us.w2.*.box14.*.amount", "W-2 box 14 item amount"),
        ("us.w2.*.box15", "W-2 box 15 state"),
        ("us.w2.*.box16", "W-2 box 16 state wages"),
        ("us.w2.*.box17", "W-2 box 17 state tax withheld"),
        ("us.w2.*.box18", "W-2 box 18 local wages"),
        ("us.w2.*.box19", "W-2 box 19 local tax withheld"),
        ("us.w2.*.box20", "W-2 box 20 locality name"),
        // 1099-INT / 1099-OID / 1099-DIV
        ("us.1099-int.*.owner", "1099-INT owner"),
        ("us.1099-int.*.payer", "1099-INT payer"),
        ("us.1099-int.*.box1", "1099-INT box 1 interest income"),
        (
            "us.1099-int.*.box2",
            "1099-INT box 2 early withdrawal penalty",
        ),
        ("us.1099-int.*.box3", "1099-INT box 3 U.S. savings bonds"),
        ("us.1099-int.*.box4", "1099-INT box 4 federal withholding"),
        ("us.1099-int.*.box6", "1099-INT box 6 foreign tax paid"),
        ("us.1099-int.*.box8", "1099-INT box 8 tax-exempt interest"),
        (
            "us.1099-int.*.box9",
            "1099-INT box 9 specified private activity bond interest",
        ),
        ("us.1099-oid.*.owner", "1099-OID owner"),
        ("us.1099-oid.*.payer", "1099-OID payer"),
        (
            "us.1099-oid.*.box1",
            "1099-OID box 1 original issue discount",
        ),
        (
            "us.1099-oid.*.box2",
            "1099-OID box 2 other periodic interest",
        ),
        (
            "us.1099-oid.*.box3",
            "1099-OID box 3 early withdrawal penalty",
        ),
        ("us.1099-oid.*.box4", "1099-OID box 4 federal withholding"),
        ("us.1099-oid.*.box8", "1099-OID box 8 U.S. Treasury OID"),
        ("us.1099-oid.*.box11", "1099-OID box 11 tax-exempt OID"),
        ("us.1099-div.*.owner", "1099-DIV owner"),
        ("us.1099-div.*.payer", "1099-DIV payer"),
        (
            "us.1099-div.*.box1a",
            "1099-DIV box 1a total ordinary dividends",
        ),
        ("us.1099-div.*.box1b", "1099-DIV box 1b qualified dividends"),
        (
            "us.1099-div.*.box2a",
            "1099-DIV box 2a total capital gain distributions",
        ),
        (
            "us.1099-div.*.box2b",
            "1099-DIV box 2b unrecaptured section 1250 gain",
        ),
        ("us.1099-div.*.box2c", "1099-DIV box 2c section 1202 gain"),
        (
            "us.1099-div.*.box2d",
            "1099-DIV box 2d collectibles (28%) gain",
        ),
        ("us.1099-div.*.box4", "1099-DIV box 4 federal withholding"),
        (
            "us.1099-div.*.box5",
            "1099-DIV box 5 section 199A dividends",
        ),
        ("us.1099-div.*.box7", "1099-DIV box 7 foreign tax paid"),
        (
            "us.1099-div.*.box12",
            "1099-DIV box 12 exempt-interest dividends",
        ),
        (
            "us.1099-div.*.box13",
            "1099-DIV box 13 specified private activity bond dividends",
        ),
        (
            "us.1099-div.*.foreign_tax.is_eligible",
            "1099-DIV foreign tax credit eligible",
        ),
        // 1099-R / SSA-1099 / 1099-SA / 5498-SA / 1099-G / 1098-E / 1099-NEC / 1099-MISC / 1099-K
        ("us.1099-r.*.owner", "1099-R owner"),
        ("us.1099-r.*.box1", "1099-R box 1 gross distribution"),
        ("us.1099-r.*.box2a", "1099-R box 2a taxable amount"),
        (
            "us.1099-r.*.box2b_not_determined",
            "1099-R box 2b taxable amount not determined",
        ),
        (
            "us.1099-r.*.box2b_total_distribution",
            "1099-R box 2b total distribution",
        ),
        ("us.1099-r.*.box4", "1099-R box 4 federal withholding"),
        ("us.1099-r.*.box5", "1099-R box 5 employee contributions"),
        ("us.1099-r.*.box7", "1099-R box 7 distribution code"),
        (
            "us.1099-r.*.ira_sep_simple",
            "1099-R IRA/SEP/SIMPLE checked",
        ),
        ("us.1099-r.*.has_qcd", "1099-R QCD flag"),
        ("us.1099-r.*.qcd_amount", "1099-R QCD amount"),
        ("us.ssa-1099.*.owner", "SSA-1099 owner"),
        ("us.ssa-1099.*.box5", "SSA-1099 box 5 net benefits"),
        ("us.ssa-1099.*.box6", "SSA-1099 box 6 voluntary withholding"),
        ("us.1099-sa.*.owner", "1099-SA owner"),
        ("us.1099-sa.*.box1", "1099-SA box 1 gross HSA distribution"),
        ("us.1099-sa.*.box2", "1099-SA box 2 earnings on excess"),
        ("us.1099-sa.*.box3", "1099-SA box 3 distribution code"),
        ("us.1099-sa.*.box5", "1099-SA box 5 HSA/MSA indicator"),
        ("us.1099-sa.*.box5.hsa", "1099-SA box 5 HSA"),
        ("us.1099-sa.*.box5.archer_msa", "1099-SA box 5 Archer MSA"),
        ("us.1099-sa.*.box5.ma_msa", "1099-SA box 5 MA MSA"),
        (
            "us.1099-sa.*.qualified_medical_expenses",
            "1099-SA qualified medical expenses",
        ),
        ("us.5498-sa.*.owner", "5498-SA owner"),
        (
            "us.5498-sa.*.box1",
            "5498-SA box 1 Archer MSA contributions",
        ),
        ("us.5498-sa.*.box2", "5498-SA box 2 total HSA contributions"),
        (
            "us.5498-sa.*.box3",
            "5498-SA box 3 prior-year contributions",
        ),
        ("us.5498-sa.*.box4", "5498-SA box 4 rollover contributions"),
        ("us.5498-sa.*.box5", "5498-SA box 5 year-end FMV"),
        ("us.5498-sa.*.box6", "5498-SA box 6 account type"),
        ("us.5498-sa.*.box6.hsa", "5498-SA box 6 HSA"),
        ("us.5498-sa.*.box6.archer_msa", "5498-SA box 6 Archer MSA"),
        ("us.5498-sa.*.box6.ma_msa", "5498-SA box 6 MA MSA"),
        ("us.1099-g.*.owner", "1099-G owner"),
        ("us.1099-g.*.box1", "1099-G box 1 unemployment compensation"),
        ("us.1099-g.*.box4", "1099-G box 4 federal withholding"),
        ("us.1098-e.*.owner", "1098-E owner"),
        (
            "us.1098-e.*.box1",
            "1098-E box 1 student loan interest paid",
        ),
        ("us.1099-nec.*.owner", "1099-NEC owner"),
        (
            "us.1099-nec.*.box1",
            "1099-NEC box 1 nonemployee compensation",
        ),
        ("us.1099-nec.*.box1b", "1099-NEC box 1b qualified cash tips"),
        (
            "us.1099-nec.*.box1c",
            "1099-NEC box 1c qualified noncash tips",
        ),
        ("us.1099-nec.*.box1d", "1099-NEC box 1d qualified overtime"),
        ("us.1099-nec.*.box4", "1099-NEC box 4 federal withholding"),
        ("us.1099-misc.*.owner", "1099-MISC owner"),
        ("us.1099-misc.*.box3", "1099-MISC box 3 other income"),
        ("us.1099-misc.*.box4", "1099-MISC box 4 federal withholding"),
        (
            "us.1099-misc.*.box13a",
            "1099-MISC box 13a qualified cash tips",
        ),
        (
            "us.1099-misc.*.box13b",
            "1099-MISC box 13b qualified noncash tips",
        ),
        (
            "us.1099-misc.*.box14",
            "1099-MISC box 14 qualified overtime",
        ),
        ("us.1099-k.*.owner", "1099-K owner"),
        ("us.1099-k.*.box1a", "1099-K box 1a gross payments"),
        ("us.1099-k.*.box1c", "1099-K box 1c qualified cash tips"),
        ("us.1099-k.*.box1d", "1099-K box 1d qualified noncash tips"),
        ("us.1099-k.*.box4", "1099-K box 4 federal withholding"),
    ];
    for (id, label) in patterns {
        g.register_input(id, label);
    }
}

/// Iterates over all W-2 box 12 slots (`box12a`–`box12d` and overflow `box12.<n>`) present in
/// the graph, returning `(code_node_id, doc_prefix, slot_prefix, upper_code)`.
pub fn iter_w2_box12_slots(c: &EvalContext) -> Vec<(String, String, String, String)> {
    let mut entries = Vec::new();
    for slot in ["box12a", "box12b", "box12c", "box12d"] {
        let suffix = format!(".{slot}.code");
        for (id, val) in c.query(&format!("us.w2.*.{slot}.code")) {
            let Some(code) = val.as_str().map(|s| s.trim().to_ascii_uppercase()) else {
                continue;
            };
            if code.is_empty() {
                continue;
            }
            let doc_prefix = id.strip_suffix(&suffix).unwrap_or("").to_string();
            let slot_prefix = id.trim_end_matches(".code").to_string();
            entries.push((id.to_string(), doc_prefix, slot_prefix, code));
        }
    }
    for (id, val) in c.query("us.w2.*.box12.*.code") {
        let Some(code) = val.as_str().map(|s| s.trim().to_ascii_uppercase()) else {
            continue;
        };
        if code.is_empty() {
            continue;
        }
        let slot_prefix = id.trim_end_matches(".code").to_string();
        let doc_prefix = slot_prefix
            .split(".box12.")
            .next()
            .unwrap_or("")
            .to_string();
        entries.push((id.to_string(), doc_prefix, slot_prefix, code));
    }
    entries
}

/// Iterates over all populated W-2 Box 14 slots (`box14a`–`box14d` and `box14.<n>`), returning
/// sorted `(doc_prefix, slot_prefix)` pairs.
pub fn iter_w2_box14_slots(c: &EvalContext) -> Vec<(String, String)> {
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
pub fn sum_w2_box14_mandatory_salt(c: &EvalContext) -> Money {
    let mut amounts = Vec::new();
    let mut selected = Vec::new();
    for (doc_prefix, slot_prefix) in iter_w2_box14_slots(c) {
        let state_box15 = c.get(&format!("{doc_prefix}.box15")).as_str();
        let (category, _) = classify_w2_box14_slot(c, &slot_prefix, state_box15);
        amounts.push(c.get_money(&format!("{slot_prefix}.amount")).cents());
        selected.push(category == W2Box14Category::CaliforniaMandatorySdi);
    }
    Money::from_cents(sum_non_negative_selected_cents(&amounts, &selected))
}

/// Validates W-2 box 12 codes (`TP`, `TT`, `W`, deferrals, etc.) and W-2 box 14 entries
/// (`VPDI`, `CA SDI`, `414(h)`, or unrecognized). Box 10 is handled by Form 2441.
pub fn validate_w2_documents(c: &EvalContext) {
    for (id, _doc_prefix, slot_prefix, code) in iter_w2_box12_slots(c) {
        if W2_UNSUPPORTED_CODES.contains(&code.as_str()) {
            let amt_id = format!("{slot_prefix}.amount");
            if is_w2_box12_unsupported_triggered(c.get_money(&amt_id).cents()) {
                c.emit_unsupported(
                    format!("W-2 box 12 code {code} requires specialized rules outside TY2026 core Form 1040 scope"),
                    vec![id, amt_id],
                    Some("irs.fw2.2025, Box 12 codes".into()),
                );
            }
        } else if !W2_ELECTIVE_DEFERRAL_CODES.contains(&code.as_str())
            && !W2_SUPPORTED_OTHER_CODES.contains(&code.as_str())
        {
            c.emit_unsupported(
                format!("Unrecognized W-2 box 12 code '{code}'"),
                vec![id],
                Some("irs.fw2.2025; irs.f1040es.2026, p. 3".into()),
            );
        }
    }

    for (id, val) in c.query("us.w2.*.box14") {
        if val.is_absent()
            || val
                .as_money()
                .is_some_and(|m| !is_w2_box14_raw_nonzero(m.cents()))
            || val.as_str().is_some_and(|s| s.trim().is_empty())
        {
            continue;
        }
        c.emit_unsupported(
            "W-2 box 14 entry requires a recognized description (such as VPDI, CA SDI, or 414(h))",
            vec![id.to_string()],
            Some("irs.fw2.2025, p. 9".into()),
        );
    }

    for (doc_prefix, slot_prefix) in iter_w2_box14_slots(c) {
        let state_box15 = c.get(&format!("{doc_prefix}.box15")).as_str();
        let (category, display_label) = classify_w2_box14_slot(c, &slot_prefix, state_box15);
        let amt_id = format!("{slot_prefix}.amount");
        let amt_val = c.get(&amt_id);
        let is_absent = amt_val.is_absent();
        let money_opt = amt_val.as_money();
        let is_money = money_opt.is_some();
        let amount_cents = money_opt.map_or(0, Money::cents);

        match validate_w2_box14_amount(is_absent, is_money, amount_cents) {
            Box14AmountValidation::NegativeAmount => {
                c.emit_error(
                    "W-2 box 14 amount cannot be negative",
                    vec![format!("{doc_prefix}.box14"), amt_id],
                    Some("irs.fw2.2025, p. 9".into()),
                );
                continue;
            }
            Box14AmountValidation::NotMoney => {
                c.emit_error(
                    "W-2 box 14 amount must be a dollar value",
                    vec![format!("{doc_prefix}.box14"), amt_id],
                    Some("irs.fw2.2025, p. 9".into()),
                );
                continue;
            }
            Box14AmountValidation::Valid => {}
        }

        if is_w2_box14_unclassified_triggered(
            category == W2Box14Category::Unclassified,
            is_absent,
            is_money,
            amount_cents,
        ) {
            let mut ids = vec![format!("{doc_prefix}.box14")];
            for field in ["label", "code", "amount"] {
                let candidate = format!("{slot_prefix}.{field}");
                if !c.get(&candidate).is_absent() {
                    ids.push(candidate);
                }
            }
            let msg = match display_label {
                Some(lbl) => format!(
                    "W-2 box 14 item '{lbl}' is not automatically classified and requires manual review"
                ),
                None => "W-2 box 14 amount is missing a recognized description".to_string(),
            };
            c.emit_unsupported(
                msg,
                ids,
                Some("irs.fw2.2025, p. 9; irs.i1040sca.2025, p. 3".into()),
            );
        }
    }
}

/// Returns total W-2 box 12 amounts matching any code in `codes`, filtered optionally by `owner`.
pub fn sum_w2_box12_by_codes(c: &EvalContext, codes: &[&str], owner: Option<&str>) -> Money {
    let mut amounts = Vec::new();
    for (_id, doc_prefix, slot_prefix, code) in iter_w2_box12_slots(c) {
        if !codes.contains(&code.as_str()) {
            continue;
        }
        if let Some(target_owner) = owner
            && !super::doc_owner_matches(c, &doc_prefix, target_owner)
        {
            continue;
        }
        amounts.push(c.get_money(&format!("{slot_prefix}.amount")).cents());
    }
    Money::from_cents(sum_document_cents_non_negative(&amounts))
}

/// Returns true if any W-2 for `person` has box 13 retirement plan checked, or box 12 deferral > 0.
pub fn w2_active_retirement_participant(c: &EvalContext, person: &str) -> bool {
    let mut has_box13 = false;
    for (id, val) in c.query("us.w2.*.box13.retirement") {
        if val.as_bool() == Some(true) {
            let prefix = id.strip_suffix(".box13.retirement").unwrap_or("");
            if super::doc_owner_matches(c, prefix, person) {
                has_box13 = true;
                break;
            }
        }
    }
    is_w2_active_retirement_participant(
        has_box13,
        sum_w2_box12_by_codes(c, W2_ELECTIVE_DEFERRAL_CODES, Some(person)).cents(),
    )
}
