//! Aggregates TY2026 W-2 and 1099 source documents into canonical `us.documents.*` nodes.

use super::document_fields::{
    W2_ELECTIVE_DEFERRAL_CODES, sum_w2_box12_by_codes, validate_w2_documents,
};
use super::{doc_owner_matches, money};
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_money::Money;
use t4a_tax_kernel::penalties_and_intake::{
    aggregate_other_withholding_cents, aggregate_qualified_overtime_cents,
    aggregate_qualified_tips_cents, aggregate_ssa_benefits_cents,
    aggregate_tax_exempt_interest_cents, aggregate_taxable_interest_cents,
    aggregate_w2_ss_wages_cents, sum_document_cents, sum_document_cents_filtered,
};

const CITE: &str =
    "irs.f1040.2025, p. 1; irs.f1040es.2026, p. 3; irs.p505.2026, p. 2; irs.fw2.2025";

fn collect_money_cents(c: &EvalContext, pattern: &str) -> Vec<i64> {
    c.query(pattern)
        .into_iter()
        .filter_map(|(_, val)| val.as_money().map(Money::cents))
        .collect()
}

fn sum_for_owner_cents(c: &EvalContext, pattern: &str, person: Option<&str>) -> i64 {
    if let Some(p) = person {
        let mut amounts = Vec::new();
        let mut include = Vec::new();
        for (id, val) in c.query(pattern) {
            if let Some(m) = val.as_money() {
                let prefix = id.rsplit_once('.').map_or("", |(head, _)| head);
                amounts.push(m.cents());
                include.push(doc_owner_matches(c, prefix, p));
            }
        }
        sum_document_cents_filtered(&amounts, &include)
    } else {
        let amounts = collect_money_cents(c, pattern);
        sum_document_cents(&amounts)
    }
}

fn sum_for_owner(c: &EvalContext, pattern: &str, person: Option<&str>) -> Money {
    Money::from_cents(sum_for_owner_cents(c, pattern, person))
}

/// Registers derived `us.documents.*` totals from W-2 and 1099 forms.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "us.documents.wages",
        "Total W-2 box 1 wages",
        "Sum of W-2 box 1 wages across all forms; validates W-2 box 10 and box 12 codes",
        CITE,
        &[
            "us.w2.count",
            "us.1099-int.count",
            "us.1099-oid.count",
            "us.1099-div.count",
            "us.1099-r.count",
            "us.1099-sa.count",
            "us.5498-sa.count",
            "us.ssa-1099.count",
            "us.1099-b.count",
            "us.1099-nec.count",
            "us.1099-misc.count",
            "us.1099-k.count",
            "us.1099-g.count",
            "us.1098-e.count",
            "us.1098.count",
            "us.w2.*.box1",
            "us.w2.*.box8",
            "us.w2.*.box10",
            "us.w2.*.box11",
            "us.w2.*.box12a.code",
            "us.w2.*.box12a.amount",
            "us.w2.*.box12a.year",
            "us.w2.*.box12b.code",
            "us.w2.*.box12b.amount",
            "us.w2.*.box12b.year",
            "us.w2.*.box12c.code",
            "us.w2.*.box12c.amount",
            "us.w2.*.box12c.year",
            "us.w2.*.box12d.code",
            "us.w2.*.box12d.amount",
            "us.w2.*.box12d.year",
            "us.w2.*.box12.*.code",
            "us.w2.*.box12.*.amount",
            "us.w2.*.box12.*.year",
            "us.w2.*.box13.*",
            "us.w2.*.box14",
            "us.w2.*.box14a.*",
            "us.w2.*.box14b.*",
            "us.w2.*.box14c.*",
            "us.w2.*.box14d.*",
            "us.w2.*.box14.*.label",
            "us.w2.*.box14.*.code",
            "us.w2.*.box14.*.amount",
            "us.w2.*.box14b_treasury_tipped_occupation_code",
            "us.w2.*.box15",
            "us.w2.*.box16",
            "us.w2.*.box17",
            "us.w2.*.box18",
            "us.w2.*.box19",
            "us.w2.*.box20",
            "us.w2.*.employer_key",
            "us.1099-int.*.owner",
            "us.1099-int.*.payer",
            "us.1099-oid.*.owner",
            "us.1099-oid.*.payer",
            "us.1099-div.*.owner",
            "us.1099-div.*.payer",
            "us.1099-r.*.owner",
            "us.1099-r.*.box2b_total_distribution",
            "us.ssa-1099.*.owner",
            "us.1099-g.*.owner",
            "us.1098-e.*.owner",
            "us.1099-nec.*.owner",
            "us.1099-nec.*.box1",
            "us.1099-misc.*.owner",
            "us.1099-k.*.owner",
            "us.1099-k.*.box1a",
            "us.1099-sa.*.box2",
            "us.1099-sa.*.box3",
            "us.1099-sa.*.box5",
            "us.1099-sa.*.box5.hsa",
            "us.1099-sa.*.box5.archer_msa",
            "us.1099-sa.*.box5.ma_msa",
            "us.5498-sa.*.owner",
            "us.5498-sa.*.box1",
            "us.5498-sa.*.box2",
            "us.5498-sa.*.box3",
            "us.5498-sa.*.box4",
            "us.5498-sa.*.box5",
            "us.5498-sa.*.box6",
            "us.5498-sa.*.box6.hsa",
            "us.5498-sa.*.box6.archer_msa",
            "us.5498-sa.*.box6.ma_msa",
        ],
        |c| {
            validate_w2_documents(c);
            for (kind, box_num) in [("1099-sa", "5"), ("5498-sa", "6")] {
                for (id, val) in c.query(&format!("us.{kind}.*.box{box_num}.archer_msa")) {
                    if val.as_bool() == Some(true) {
                        c.emit_unsupported(
                            format!("Form {} Archer MSA is outside TY2026 core scope (Form 8853 required)", kind.to_uppercase()),
                            vec![id.to_string()],
                            Some("irs.f1099sa.2025; irs.f5498sa.2025".into()),
                        );
                    }
                }
                for (id, val) in c.query(&format!("us.{kind}.*.box{box_num}.ma_msa")) {
                    if val.as_bool() == Some(true) {
                        c.emit_unsupported(
                            format!("Form {} Medicare Advantage MSA is outside TY2026 core scope (Form 8853 required)", kind.to_uppercase()),
                            vec![id.to_string()],
                            Some("irs.f1099sa.2025; irs.f5498sa.2025".into()),
                        );
                    }
                }
            }
            Money::from_cents(sum_document_cents(&collect_money_cents(c, "us.w2.*.box1")))
        },
    )?;

    for person in ["taxpayer", "spouse"] {
        let p = person.to_string();
        money(
            g,
            &format!("us.documents.wages.{person}"),
            &format!("{person} W-2 wages"),
            "W-2 box 1 wages by owner",
            CITE,
            &["us.w2.*.box1", "us.w2.*.owner"],
            move |c| sum_for_owner(c, "us.w2.*.box1", Some(&p)),
        )?;

        let p = person.to_string();
        money(
            g,
            &format!("us.documents.w2_ss_wages.{person}"),
            &format!("{person} W-2 Social Security wages"),
            "W-2 box 3 Social Security wages plus box 7 tips by owner",
            CITE,
            &["us.w2.*.box3", "us.w2.*.box7", "us.w2.*.owner"],
            move |c| {
                let box3 = collect_money_cents(c, "us.w2.*.box3");
                let box3_flags: Vec<bool> = c
                    .query("us.w2.*.box3")
                    .into_iter()
                    .filter(|(_, val)| val.as_money().is_some())
                    .map(|(id, _)| {
                        let prefix = id.rsplit_once('.').map_or("", |(head, _)| head);
                        doc_owner_matches(c, prefix, &p)
                    })
                    .collect();
                let box7 = collect_money_cents(c, "us.w2.*.box7");
                let box7_flags: Vec<bool> = c
                    .query("us.w2.*.box7")
                    .into_iter()
                    .filter(|(_, val)| val.as_money().is_some())
                    .map(|(id, _)| {
                        let prefix = id.rsplit_once('.').map_or("", |(head, _)| head);
                        doc_owner_matches(c, prefix, &p)
                    })
                    .collect();
                Money::from_cents(aggregate_w2_ss_wages_cents(
                    &[sum_document_cents_filtered(&box3, &box3_flags)],
                    &[sum_document_cents_filtered(&box7, &box7_flags)],
                ))
            },
        )?;

        let p = person.to_string();
        money(
            g,
            &format!("us.documents.w2_ss_tax.{person}"),
            &format!("{person} W-2 Social Security tax withheld"),
            "W-2 box 4 Social Security tax withheld by owner",
            CITE,
            &["us.w2.*.box4", "us.w2.*.owner"],
            move |c| sum_for_owner(c, "us.w2.*.box4", Some(&p)),
        )?;
    }

    money(
        g,
        "us.documents.w2_withholding",
        "Federal income tax withheld from W-2",
        "Sum of W-2 box 2",
        CITE,
        &["us.w2.*.box2"],
        |c| Money::from_cents(sum_document_cents(&collect_money_cents(c, "us.w2.*.box2"))),
    )?;

    money(
        g,
        "us.documents.other_withholding",
        "Federal income tax withheld from Forms 1099 and SSA-1099",
        "Sum of box 4 across 1099-INT, 1099-OID, 1099-DIV, 1099-R, 1099-B, 1099-NEC, 1099-MISC, 1099-K, 1099-G and SSA-1099 box 6",
        CITE,
        &[
            "us.1099-int.*.box4",
            "us.1099-oid.*.box4",
            "us.1099-div.*.box4",
            "us.1099-r.*.box4",
            "us.1099-b.*.box4",
            "us.1099-nec.*.box4",
            "us.1099-misc.*.box4",
            "us.1099-k.*.box4",
            "us.1099-g.*.box4",
            "us.ssa-1099.*.box6",
        ],
        |c| {
            Money::from_cents(aggregate_other_withholding_cents(&[
                c.sum_money("us.1099-int.*.box4").cents(),
                c.sum_money("us.1099-oid.*.box4").cents(),
                c.sum_money("us.1099-div.*.box4").cents(),
                c.sum_money("us.1099-r.*.box4").cents(),
                c.sum_money("us.1099-b.*.box4").cents(),
                c.sum_money("us.1099-nec.*.box4").cents(),
                c.sum_money("us.1099-misc.*.box4").cents(),
                c.sum_money("us.1099-k.*.box4").cents(),
                c.sum_money("us.1099-g.*.box4").cents(),
                c.sum_money("us.ssa-1099.*.box6").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.documents.medicare_wages",
        "Total Medicare wages and tips",
        "Sum of W-2 box 5 across all forms",
        CITE,
        &["us.w2.*.box5"],
        |c| Money::from_cents(sum_document_cents(&collect_money_cents(c, "us.w2.*.box5"))),
    )?;

    money(
        g,
        "us.documents.medicare_tax_withheld",
        "Total Medicare tax withheld",
        "Sum of W-2 box 6 across all forms",
        CITE,
        &["us.w2.*.box6"],
        |c| Money::from_cents(sum_document_cents(&collect_money_cents(c, "us.w2.*.box6"))),
    )?;

    money(
        g,
        "us.documents.combat_pay",
        "Nontaxable combat pay (W-2 box 12 code Q)",
        "Sum of W-2 box 12 code Q across all forms",
        CITE,
        &[
            "us.w2.*.box12a.code",
            "us.w2.*.box12a.amount",
            "us.w2.*.box12b.code",
            "us.w2.*.box12b.amount",
            "us.w2.*.box12c.code",
            "us.w2.*.box12c.amount",
            "us.w2.*.box12d.code",
            "us.w2.*.box12d.amount",
            "us.w2.*.box12.*.code",
            "us.w2.*.box12.*.amount",
        ],
        |c| sum_w2_box12_by_codes(c, &["Q"], None),
    )?;

    money(
        g,
        "us.documents.adoption_benefits",
        "Employer-provided adoption benefits (W-2 box 12 code T)",
        "Sum of W-2 box 12 code T across all forms (-> Form 8839 line 22)",
        CITE,
        &[
            "us.w2.*.box12a.code",
            "us.w2.*.box12a.amount",
            "us.w2.*.box12b.code",
            "us.w2.*.box12b.amount",
            "us.w2.*.box12c.code",
            "us.w2.*.box12c.amount",
            "us.w2.*.box12d.code",
            "us.w2.*.box12d.amount",
            "us.w2.*.box12.*.code",
            "us.w2.*.box12.*.amount",
        ],
        |c| sum_w2_box12_by_codes(c, &["T"], None),
    )?;

    money(
        g,
        "us.documents.elective_deferrals",
        "W-2 elective retirement deferrals",
        "Sum of W-2 box 12 codes D, E, F, G, S, AA, BB, EE",
        CITE,
        &[
            "us.w2.*.box12a.code",
            "us.w2.*.box12a.amount",
            "us.w2.*.box12b.code",
            "us.w2.*.box12b.amount",
            "us.w2.*.box12c.code",
            "us.w2.*.box12c.amount",
            "us.w2.*.box12d.code",
            "us.w2.*.box12d.amount",
            "us.w2.*.box12.*.code",
            "us.w2.*.box12.*.amount",
        ],
        |c| sum_w2_box12_by_codes(c, W2_ELECTIVE_DEFERRAL_CODES, None),
    )?;

    money(
        g,
        "us.documents.w2_qualified_tips",
        "W-2 qualified tips (box 7 / box 12 code TP)",
        "Sum of W-2 box 7 qualified tips and TY2026 box 12 code TP",
        CITE,
        &[
            "us.w2.*.box7_qualified_tips",
            "us.w2.*.box12a.code",
            "us.w2.*.box12a.amount",
            "us.w2.*.box12b.code",
            "us.w2.*.box12b.amount",
            "us.w2.*.box12c.code",
            "us.w2.*.box12c.amount",
            "us.w2.*.box12d.code",
            "us.w2.*.box12d.amount",
            "us.w2.*.box12.*.code",
            "us.w2.*.box12.*.amount",
        ],
        |c| {
            Money::from_cents(aggregate_qualified_tips_cents(&[
                c.sum_money("us.w2.*.box7_qualified_tips").cents(),
                sum_w2_box12_by_codes(c, &["TP"], None).cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.documents.w2_qualified_overtime",
        "W-2 qualified overtime compensation (box 12 code TT)",
        "Sum of TY2026 W-2 box 12 code TT",
        CITE,
        &[
            "us.w2.*.box12a.code",
            "us.w2.*.box12a.amount",
            "us.w2.*.box12b.code",
            "us.w2.*.box12b.amount",
            "us.w2.*.box12c.code",
            "us.w2.*.box12c.amount",
            "us.w2.*.box12d.code",
            "us.w2.*.box12d.amount",
            "us.w2.*.box12.*.code",
            "us.w2.*.box12.*.amount",
        ],
        |c| sum_w2_box12_by_codes(c, &["TT"], None),
    )?;

    money(
        g,
        "us.documents.other_qualified_tips",
        "1099 qualified tips (1099-NEC 1b/1c, 1099-MISC 13a/13b, 1099-K 1c/1d)",
        "Sum of TY2026 1099 tip boxes",
        CITE,
        &[
            "us.1099-nec.*.box1b",
            "us.1099-nec.*.box1c",
            "us.1099-misc.*.box13a",
            "us.1099-misc.*.box13b",
            "us.1099-k.*.box1c",
            "us.1099-k.*.box1d",
        ],
        |c| {
            Money::from_cents(aggregate_qualified_tips_cents(&[
                c.sum_money("us.1099-nec.*.box1b").cents(),
                c.sum_money("us.1099-nec.*.box1c").cents(),
                c.sum_money("us.1099-misc.*.box13a").cents(),
                c.sum_money("us.1099-misc.*.box13b").cents(),
                c.sum_money("us.1099-k.*.box1c").cents(),
                c.sum_money("us.1099-k.*.box1d").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.documents.other_qualified_overtime",
        "1099 qualified overtime (1099-NEC 1d, 1099-MISC 14)",
        "Sum of TY2026 1099 overtime boxes",
        CITE,
        &["us.1099-nec.*.box1d", "us.1099-misc.*.box14"],
        |c| {
            Money::from_cents(aggregate_qualified_overtime_cents(&[
                c.sum_money("us.1099-nec.*.box1d").cents(),
                c.sum_money("us.1099-misc.*.box14").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.documents.taxable_interest",
        "Taxable interest from 1099-INT and 1099-OID",
        "Sum of 1099-INT box 1 + box 3 and 1099-OID box 1 + box 2 + box 8",
        CITE,
        &[
            "us.1099-int.*.box1",
            "us.1099-int.*.box3",
            "us.1099-oid.*.box1",
            "us.1099-oid.*.box2",
            "us.1099-oid.*.box8",
        ],
        |c| {
            Money::from_cents(aggregate_taxable_interest_cents(&[
                c.sum_money("us.1099-int.*.box1").cents(),
                c.sum_money("us.1099-int.*.box3").cents(),
                c.sum_money("us.1099-oid.*.box1").cents(),
                c.sum_money("us.1099-oid.*.box2").cents(),
                c.sum_money("us.1099-oid.*.box8").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.documents.tax_exempt_interest",
        "Tax-exempt interest from 1099-INT, 1099-OID, and 1099-DIV",
        "Sum of tax-exempt interest and exempt-interest dividends",
        CITE,
        &[
            "us.1099-int.*.box8",
            "us.1099-oid.*.box11",
            "us.1099-div.*.box12",
        ],
        |c| {
            Money::from_cents(aggregate_tax_exempt_interest_cents(&[
                c.sum_money("us.1099-int.*.box8").cents(),
                c.sum_money("us.1099-oid.*.box11").cents(),
                c.sum_money("us.1099-div.*.box12").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.documents.private_activity_bond_interest",
        "Specified private activity bond interest",
        "Sum of 1099-INT box 9 and 1099-DIV box 13",
        CITE,
        &["us.1099-int.*.box9", "us.1099-div.*.box13"],
        |c| {
            Money::from_cents(sum_document_cents(&[
                c.sum_money("us.1099-int.*.box9").cents(),
                c.sum_money("us.1099-div.*.box13").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.documents.ordinary_dividends",
        "Ordinary dividends from 1099-DIV box 1a",
        "Sum of 1099-DIV box 1a",
        CITE,
        &["us.1099-div.*.box1a"],
        |c| {
            Money::from_cents(sum_document_cents(&collect_money_cents(
                c,
                "us.1099-div.*.box1a",
            )))
        },
    )?;

    money(
        g,
        "us.documents.qualified_dividends",
        "Qualified dividends from 1099-DIV box 1b",
        "Sum of 1099-DIV box 1b",
        CITE,
        &["us.1099-div.*.box1b"],
        |c| {
            Money::from_cents(sum_document_cents(&collect_money_cents(
                c,
                "us.1099-div.*.box1b",
            )))
        },
    )?;

    money(
        g,
        "us.documents.capital_gain_distributions",
        "Capital gain distributions from 1099-DIV box 2a",
        "Sum of 1099-DIV box 2a",
        CITE,
        &["us.1099-div.*.box2a"],
        |c| {
            Money::from_cents(sum_document_cents(&collect_money_cents(
                c,
                "us.1099-div.*.box2a",
            )))
        },
    )?;

    money(
        g,
        "us.documents.early_withdrawal_penalty",
        "Penalty on early withdrawal of savings",
        "Sum of 1099-INT box 2 and 1099-OID box 3",
        CITE,
        &["us.1099-int.*.box2", "us.1099-oid.*.box3"],
        |c| {
            Money::from_cents(sum_document_cents(&[
                c.sum_money("us.1099-int.*.box2").cents(),
                c.sum_money("us.1099-oid.*.box3").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.documents.ssa_benefits",
        "Gross Social Security benefits",
        "Sum of SSA-1099 box 5 plus direct us.ssa1099.benefits",
        CITE,
        &["us.ssa-1099.*.box5", "us.ssa1099.benefits"],
        |c| {
            Money::from_cents(aggregate_ssa_benefits_cents(
                &collect_money_cents(c, "us.ssa-1099.*.box5"),
                c.get_money("us.ssa1099.benefits").cents(),
            ))
        },
    )?;

    Ok(())
}
