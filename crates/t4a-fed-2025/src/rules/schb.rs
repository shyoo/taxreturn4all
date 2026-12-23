//! Schedule B and recipient-side interest normalization from the cached 2025 instructions.
use super::*;

const C: &str = "i1040sb (2025) pp.1-3; Form 1099-INT (Rev. January 2024) recipient instructions pp.5,7; Form 1099-OID (Rev. January 2024) recipient instructions pp.5,7";
const INT: &[&str] = &[
    "box1",
    "box3",
    "box5",
    "box6",
    "box8",
    "box10",
    "box11",
    "box12",
    "box13",
    "is_interest_net_of_premium",
    "is_amortization_elected",
    "is_market_discount_elected",
    "previously_reported_interest",
    "has_verified_prior_inclusion",
];
const OID: &[&str] = &[
    "box1",
    "box2",
    "box5",
    "box6",
    "box8",
    "box9",
    "box10",
    "box11",
    "is_tax_exempt",
    "is_interest_net_of_premium",
    "is_oid_net_of_premium",
    "is_amortization_elected",
    "is_market_discount_elected",
    "has_specialty_debt",
];

fn deps(kind: &str, fields: &[&str]) -> Vec<String> {
    fields
        .iter()
        .map(|field| format!("us.{kind}.*.{field}"))
        .collect()
}
fn documents(c: &EvalContext, kind: &str, fields: &[&str]) -> BTreeSet<String> {
    fields
        .iter()
        .flat_map(|field| {
            c.query(&format!("us.{kind}.*.{field}"))
                .into_iter()
                .map(|(id, _)| id.rsplit_once('.').unwrap().0.to_string())
        })
        .collect()
}
fn adjusted(
    c: &EvalContext,
    base: &str,
    gross: Money,
    premium: Money,
    net_flag: &str,
    election: bool,
    exempt: bool,
) -> Money {
    if gross < Money::ZERO || premium < Money::ZERO {
        unsupported(c, base, C);
    }
    if premium.is_zero() {
        return gross;
    }
    let net = format!("{base}.{net_flag}");
    if c.get(&net).is_absent() {
        unsupported(c, &net, C);
        return gross;
    }
    if c.get_bool(&net) {
        return gross;
    }
    if !exempt && !election {
        return gross;
    }
    if premium > gross && !exempt {
        unsupported(c, &format!("{base}.excess_premium"), C);
    }
    (gross - premium).non_negative()
}

fn interest_for_payer(c: &EvalContext, exempt: bool, only: Option<&str>) -> Money {
    let mut total = Money::ZERO;
    for base in documents(c, "1099-int", INT) {
        if only.is_some_and(|selected| selected != base) {
            continue;
        }
        let b = |n| c.get_money(&format!("{base}.box{n}"));
        if !b(5).is_zero() || !b(6).is_zero() {
            unsupported(c, &base, C);
        }
        let election = c.get_bool(&format!("{base}.is_amortization_elected"));
        if !exempt
            && (!b(11).is_zero() || !b(12).is_zero())
            && c.get(&format!("{base}.is_amortization_elected"))
                .is_absent()
        {
            unsupported(c, &format!("{base}.is_amortization_elected"), C);
        }
        if exempt {
            total += adjusted(
                c,
                &base,
                b(8),
                b(13),
                "is_interest_net_of_premium",
                true,
                true,
            );
        } else {
            total += adjusted(
                c,
                &base,
                b(1),
                b(11),
                "is_interest_net_of_premium",
                election,
                false,
            );
            let treasury = adjusted(
                c,
                &base,
                b(3),
                b(12),
                "is_interest_net_of_premium",
                election,
                false,
            );
            let prior = c.get_money(&format!("{base}.previously_reported_interest"));
            if !prior.is_zero() && !c.get_bool(&format!("{base}.has_verified_prior_inclusion")) {
                unsupported(
                    c,
                    &format!("{base}.has_verified_prior_inclusion"),
                    "Pub 550 (2025) pp.25-26",
                );
            }
            if prior < Money::ZERO || prior > treasury {
                unsupported(c, &format!("{base}.previously_reported_interest"), C);
            }
            total += (treasury - prior).non_negative();
            if !b(10).is_zero() {
                if c.get_bool(&format!("{base}.is_market_discount_elected")) {
                    total += b(10);
                } else {
                    unsupported(c, &format!("{base}.box10"), C);
                }
            }
        }
    }
    for base in documents(c, "1099-oid", OID) {
        if only.is_some_and(|selected| selected != base) {
            continue;
        }
        let b = |n| c.get_money(&format!("{base}.box{n}"));
        let tax_exempt = !b(11).is_zero() || c.get_bool(&format!("{base}.is_tax_exempt"));
        if tax_exempt && (!b(1).is_zero() || !b(8).is_zero()) {
            unsupported(c, &base, C);
        }
        if b(6) > if tax_exempt { b(11) } else { b(1) + b(8) } {
            unsupported(c, &format!("{base}.box6"), C);
        }
        let election = c.get_bool(&format!("{base}.is_amortization_elected"));
        if c.get_bool(&format!("{base}.has_specialty_debt"))
            || b(8) < Money::ZERO
            || !b(9).is_zero()
        {
            unsupported(c, &format!("{base}.has_specialty_debt"), C);
        }
        if tax_exempt == exempt {
            let oid = if exempt { b(11) } else { b(1) + b(8) };
            total += adjusted(c, &base, oid, b(6), "is_oid_net_of_premium", true, true);
            if !exempt
                && !b(10).is_zero()
                && c.get(&format!("{base}.is_amortization_elected"))
                    .is_absent()
            {
                unsupported(c, &format!("{base}.is_amortization_elected"), C);
            }
            total += adjusted(
                c,
                &base,
                b(2),
                b(10),
                "is_interest_net_of_premium",
                election,
                exempt,
            );
        }
        if !exempt && !b(5).is_zero() {
            if c.get_bool(&format!("{base}.is_market_discount_elected")) {
                total += b(5);
            } else {
                unsupported(c, &format!("{base}.box5"), C);
            }
        }
    }
    total
}

fn interest(c: &EvalContext, exempt: bool) -> Money {
    interest_for_payer(c, exempt, None)
}

// Document source ids are not names. Identity stays out of derived financial lines.
fn payers(c: &EvalContext, line: u8) -> Vec<(String, Money)> {
    if line == 5 {
        return c
            .query("us.1099-div.*.box1a")
            .into_iter()
            .filter_map(|(id, value)| {
                let amount = value.as_money()?;
                (!amount.is_zero()).then(|| (id.rsplit_once('.').unwrap().0.to_string(), amount))
            })
            .collect();
    }
    let mut rows: Vec<_> = documents(c, "1099-int", INT)
        .into_iter()
        .chain(documents(c, "1099-oid", OID))
        .filter_map(|source| {
            let amount = interest_for_payer(c, false, Some(&source));
            (!amount.is_zero()).then_some((source, amount))
        })
        .collect();
    rows.extend(
        c.query("us.1099-g.*.interest")
            .into_iter()
            .filter_map(|(id, value)| {
                let amount = value.as_money()?;
                (!amount.is_zero()).then(|| (id.rsplit_once('.').unwrap().0.to_string(), amount))
            }),
    );
    let discount = c.get_money("us.capital.market_discount_interest");
    if !discount.is_zero() {
        rows.push(("us.capital.market_discount_interest".into(), discount));
    }
    rows
}

fn cached_payers(c: &EvalContext, line: u8) -> Vec<(String, Money)> {
    let id = format!("us.schb.payers.l{line}");
    match serde_json::from_str(c.get_str(&id).unwrap_or("[]")) {
        Ok(rows) => rows,
        Err(_) => {
            c.emit_error("Invalid Schedule B payer data", vec![id], Some(C.into()));
            Vec::new()
        }
    }
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let dependencies: Vec<String> = deps("1099-int", INT)
        .into_iter()
        .chain(deps("1099-oid", OID))
        .collect();
    let mut refs: Vec<&str> = dependencies.iter().map(String::as_str).collect();
    refs.push("us.1099-g.*.interest");
    let mut exempt_deps = refs.clone();
    refs.push("us.capital.market_discount_interest");
    let mut payer_deps = refs.clone();
    payer_deps.push("us.1099-div.*.box1a");
    // The registered official f1040sb (2025) p.1 has 14 interest and 15 dividend rows.
    for (line, capacity) in [(1, 14), (5, 15)] {
        // Normalize each source once per update. This internal cache contains document
        // ids and exact Money values, never payer names or other identity data.
        let cache = format!("us.schb.payers.l{line}");
        node(
            g,
            &cache,
            "Normalized payer amounts",
            "Existing interest/dividend normalization",
            C,
            &payer_deps,
            move |c| {
                Value::Text(
                    serde_json::to_string(&payers(c, line))
                        .expect("document ids and Money serialize"),
                )
            },
        )?;
        for row in 0..capacity {
            money(
                g,
                &format!("us.schb.l{line}.{row}.amount"),
                "Amount from source payer",
                "Existing document normalization assigned to a Schedule B row",
                C,
                &[&cache],
                move |c| {
                    cached_payers(c, line)
                        .get(row)
                        .map_or(Money::ZERO, |(_, amount)| *amount)
                },
            )?;
            node(
                g,
                &format!("us.schb.l{line}.{row}.source"),
                "Source document for payer identity",
                "Document id only; resolve the name from identity at export",
                C,
                &[&cache],
                move |c| {
                    cached_payers(c, line)
                        .get(row)
                        .map_or(Value::Absent, |(source, _)| Value::Text(source.clone()))
                },
            )?;
        }
    }
    node(
        g,
        "us.schb.payer_rows_supported",
        "Payers fit the supported official page",
        "Additional payer statements are unsupported",
        "f1040sb (2025) p.1, lines 1 and 5",
        &["us.schb.payers.l1", "us.schb.payers.l5"],
        |c| {
            let fits = cached_payers(c, 1).len() <= 14 && cached_payers(c, 5).len() <= 15;
            if !fits {
                c.emit_unsupported(
                    "Schedule B needs an additional payer statement",
                    vec!["us.schb.l1".into(), "us.schb.l5".into()],
                    Some("f1040sb (2025) p.1, lines 1 and 5".into()),
                );
            }
            Value::Bool(fits)
        },
    )?;
    money(
        g,
        "us.schb.l1",
        "Taxable interest by payer",
        "Taxable INT/OID gross less applicable premiums and verified prior inclusions; taxable market discount (including accrued market discount on disposed bonds) and refund interest",
        C,
        &refs,
        |c| {
            interest(c, false)
                + c.sum_money("us.1099-g.*.interest")
                + c.get_money("us.capital.market_discount_interest")
        },
    )?;
    exempt_deps.push("us.1099-div.*.box12");
    money(
        g,
        "us.documents.tax_exempt_interest",
        "Tax-exempt interest",
        "Net INT/OID exempt interest plus exempt-interest dividends; private activity interest is a subset",
        C,
        &exempt_deps,
        |c| interest(c, true) + c.sum_money("us.1099-div.*.box12"),
    )?;
    sum(
        g,
        "us.schb.l2",
        "Total interest",
        C,
        &["us.schb.l1", "us.k1.total_interest"],
    )?;
    money(
        g,
        "us.schb.l3",
        "Savings bond education exclusion",
        "Form 8815 exclusion remains unsupported",
        C,
        &["us.f8815.l14", "us.investment.has_education_exclusion"],
        |c| {
            if !c.get("us.f8815.l14").is_absent()
                || c.get_bool("us.investment.has_education_exclusion")
            {
                unsupported(c, "us.f8815.l14", C);
            }
            c.get_money("us.f8815.l14")
        },
    )?;
    difference(
        g,
        "us.schb.l4",
        "Taxable interest",
        C,
        "us.schb.l2",
        "us.schb.l3",
    )?;
    sum(
        g,
        "us.schb.l5",
        "Ordinary dividends by payer",
        C,
        &["us.1099-div.*.box1a"],
    )?;
    sum(
        g,
        "us.schb.l6",
        "Ordinary dividends",
        C,
        &[
            "us.schb.l5",
            "us.k1.total_ordinary_dividends",
            "us.f8814.total_l9",
        ],
    )?;
    money(
        g,
        "us.documents.qualified_dividends",
        "Qualified dividends",
        "Box 1b less factual nonqualified holding-period/other adjustment; remains a subset of ordinary dividends",
        "Pub 550 (2025) pp.28-29",
        &[
            "us.1099-div.*.box1a",
            "us.1099-div.*.box1b",
            "us.1099-div.*.nonqualified_amount",
        ],
        |c| {
            documents(c,"1099-div",&["box1a","box1b","nonqualified_amount"]).iter().map(|base| {
            let ordinary=c.get_money(&format!("{base}.box1a"));
            let qualified=c.get_money(&format!("{base}.box1b"));
            let adjustment=c.get_money(&format!("{base}.nonqualified_amount"));
            if qualified>ordinary || adjustment<Money::ZERO || adjustment>qualified { c.emit_error("Qualified dividends and their nonqualified adjustment must be subsets of ordinary dividends",vec![base.clone()],Some(C.into())); }
            (qualified-adjustment).non_negative().min(ordinary)
        }).sum()
        },
    )?;
    let flags = [
        "us.investment.has_nominee",
        "us.investment.has_frozen_deposit",
        "us.investment.has_bond_history",
        "us.investment.has_specialty_debt",
        // Foreign accounts are decided by rules/fbar.rs; only foreign trusts (line 8,
        // Form 3520/3520-A) stay unsupported here.
        "us.foreign.has_trust",
        "us.investment.has_accrued_interest_adjustment",
        "us.investment.has_seller_financing",
    ];
    node(
        g,
        "us.schb.requires_special_review",
        "Investment reporting review",
        "Unsupported nominee, bond histories, foreign reporting and specialty debt flags",
        C,
        &flags,
        move |c| {
            for flag in flags {
                if c.get_bool(flag) {
                    unsupported(c, flag, C);
                }
            }
            Value::Bool(flags.iter().any(|flag| c.get_bool(flag)))
        },
    )?;
    node(
        g,
        "us.schb.required",
        "Schedule B required",
        "Taxable interest or ordinary dividends individually exceed filing threshold, or special reporting applies",
        C,
        &[
            "us.schb.l4",
            "us.schb.l6",
            "us.schb.requires_special_review",
            "us.schb.l7a.account",
            "us.schb.l3",
            "us.1099-int.*.box11",
            "us.1099-int.*.box12",
            "us.1099-oid.*.box6",
            "us.1099-oid.*.box10",
            "us.1099-int.*.previously_reported_interest",
        ],
        |c| {
            let threshold = Params::load().schedule_b.filing_threshold;
            Value::Bool(
                c.get_money("us.schb.l4") > threshold
                    || c.get_money("us.schb.l6") > threshold
                    || c.get_bool("us.schb.requires_special_review")
                    || c.get_bool("us.schb.l7a.account")
                    || !c.get_money("us.schb.l3").is_zero()
                    || [
                        "us.1099-int.*.box11",
                        "us.1099-int.*.box12",
                        "us.1099-oid.*.box6",
                        "us.1099-oid.*.box10",
                        "us.1099-int.*.previously_reported_interest",
                    ]
                    .iter()
                    .any(|id| !c.sum_money(id).is_zero()),
            )
        },
    )?;
    node(
        g,
        "us.schb.part3_required",
        "Schedule B Part III required",
        "Each income individually exceeds threshold, foreign account or foreign trust",
        C,
        &[
            "us.schb.l4",
            "us.schb.l6",
            "us.schb.l7a.account",
            "us.foreign.has_trust",
        ],
        |c| {
            Value::Bool(
                c.get_money("us.schb.l4") > Params::load().schedule_b.filing_threshold
                    || c.get_money("us.schb.l6") > Params::load().schedule_b.filing_threshold
                    || c.get_bool("us.schb.l7a.account")
                    || c.get_bool("us.foreign.has_trust"),
            )
        },
    )?;
    node(
        g,
        "us.schb.l8",
        "Foreign trust answer",
        "Factual foreign trust answer; Yes is unsupported (Form 3520/3520-A)",
        C,
        &["us.foreign.has_trust"],
        |c| Value::Bool(c.get_bool("us.foreign.has_trust")),
    )?;
    // f1040sb (2025) p.1 prints each Part III answer as a Yes/No checkbox pair. They are
    // printed only when Part III must be completed; Question 2 only after a Yes to Question 1.
    for (line, answer) in [
        ("l7a", "us.schb.l7a.account"),
        ("l7a.fbar", "us.schb.l7a.fbar"),
        ("l8", "us.schb.l8"),
    ] {
        for (suffix, yes) in [("yes", true), ("no", false)] {
            node(
                g,
                &format!("us.schb.{line}.{suffix}"),
                "Schedule B Part III checkbox",
                "Checked when Part III is required and the answer matches",
                "f1040sb (2025) p.1, Part III; i1040sb (2025) pp.2-3",
                &["us.schb.part3_required", answer],
                move |c| {
                    let answer = c.get(answer).as_bool();
                    Value::Bool(c.get_bool("us.schb.part3_required") && answer == Some(yes))
                },
            )?;
        }
    }
    Ok(())
}
