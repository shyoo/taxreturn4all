//! Ordinary capital transactions. Basis/holding-period records are factual inputs, never inferred.
use super::*;
use crate::ByStatus;
use serde::Deserialize;
use std::sync::OnceLock;
use t4a_model::QuestionKind;

const LOTS: &[&str] = &["us.1099-b.*.**", "us.capital_sales.*.**"];
const C: &str = "irs.i8949.2025 pp.3-13; irs.i1040sd.2025 pp.10-16; irs.p550.2025 pp.86-88";
#[derive(Deserialize)]
struct CapitalParams {
    source: String,
    #[serde(deserialize_with = "crate::percent")]
    collectibles_rate: Rate,
    ordinary_ceiling: ByStatus<Money>,
}
fn params() -> &'static CapitalParams {
    static P: OnceLock<CapitalParams> = OnceLock::new();
    P.get_or_init(|| {
        toml::from_str(include_str!("../../capital-params.toml")).expect("capital params")
    })
}

#[derive(Default)]
struct Lot {
    category: char,
    direct: bool,
    collectible: bool,
    d: Money,
    e: Money,
    g: Money,
    interest: Money,
}
impl Lot {
    fn h(&self) -> Money {
        self.d - self.e + self.g
    }
    fn column(&self, col: char) -> Money {
        match col {
            'd' => self.d,
            'e' => self.e,
            'g' => self.g,
            _ => self.h(),
        }
    }
}
fn lots(c: &EvalContext, review: bool) -> Vec<Lot> {
    let mut roots = BTreeSet::new();
    for pattern in LOTS {
        for (id, _) in c.query(pattern) {
            // Lots are indexed; `us.1099-b.count` is the document count, not a lot.
            if id
                .split('.')
                .nth(2)
                .is_some_and(|n| n.parse::<usize>().is_ok())
            {
                roots.insert(id.split('.').take(3).collect::<Vec<_>>().join("."));
            }
        }
    }
    let mut result = Vec::new();
    for root in roots {
        let broker = root.starts_with("us.1099-b.");
        let id = |s: &str| format!("{root}.{s}");
        let m = |s: &str| c.get_money(&id(s));
        let b = |s: &str| c.get_bool(&id(s));
        let text = |s: &str| c.get_str(&id(s));
        let reject = |why: &str| {
            if review {
                c.emit_unsupported(why, vec![root.clone()], Some(C.into()));
            }
        };
        // Invalid optional values must not silently become zero or false.
        let money_fields = [
            "box1d",
            "box1e",
            "box1f",
            "box1g",
            "box4",
            "box16",
            "proceeds",
            "basis",
            "correct_basis",
            "selling_expenses",
            "wash_disallowed",
        ];
        let bool_fields = [
            "records_complete",
            "wash_sale_reviewed",
            "wash_basis_transferred",
            "collectible",
            "digital_asset",
            "box3.collectibles",
            "box3.qof",
            "box5",
            "box7",
            "box12",
        ];
        if money_fields.iter().any(|field| {
            let value = c.get(&id(field));
            !value.is_absent()
                && (value.as_money().is_none() || value.as_money().is_some_and(|v| v < Money::ZERO))
        }) || bool_fields.iter().any(|field| {
            let value = c.get(&id(field));
            !value.is_absent() && value.as_bool().is_none()
        }) || ["box2", "term", "correct_term", "adjustment_codes"]
            .iter()
            .any(|field| {
                let value = c.get(&id(field));
                !value.is_absent() && value.as_str().is_none()
            })
        {
            reject(
                "Malformed capital input: monetary values must be nonnegative money, confirmations must be booleans, and classifications must be text",
            );
            continue;
        }
        if !c.get(&id("box3")).is_absent() {
            reject(
                "Raw Form 1099-B box3 flags require separate typed box3.collectibles and box3.qof inputs",
            );
            continue;
        }
        if b("box5") && b("box12") {
            reject(
                "Noncovered security and IRS-reported basis flags conflict; verify broker records",
            );
            continue;
        }
        // Every lot requires a complete-record confirmation, including external wash sales.
        if !b("records_complete") || !b("wash_sale_reviewed") {
            reject(
                "Complete lot basis/term records and cross-account/spouse/IRA wash-sale review are required",
            );
            continue;
        }
        if !c.get(&id("special_case")).is_absent()
            || b("box3.qof")
            || b("box7")
            || text("box2") == Some("ordinary")
            || ["box8", "box9", "box10", "box11", "box13"]
                .iter()
                .any(|s| !c.get(&id(s)).is_absent())
        {
            reject(
                "Specialty capital transaction requires an unimplemented basis, exclusion or ordinary-income calculation",
            );
            continue;
        }
        let covered = broker && b("box12") && !b("box5");
        let (proceeds, basis) = if broker {
            ("box1d", "box1e")
        } else {
            ("proceeds", "basis")
        };
        if c.get(&id(proceeds)).as_money().is_none()
            || (c.get(&id(basis)).as_money().is_none()
                && !(broker && !covered && c.get(&id("correct_basis")).as_money().is_some()))
        {
            reject("Missing proceeds or substantiated basis; absent basis is never zero basis");
            continue;
        }
        let term = text("correct_term").or_else(|| text(if broker { "box2" } else { "term" }));
        let long = match term {
            Some("long") => true,
            Some("short") => false,
            _ => {
                reject("Specify supported short or long holding period from complete lot records");
                continue;
            }
        };
        let digital = b("digital_asset");
        let category = match (long, broker, covered, digital) {
            (false, true, true, false) => 'A',
            (false, true, false, false) => 'B',
            (false, false, _, false) => 'C',
            (true, true, true, false) => 'D',
            (true, true, false, false) => 'E',
            (true, false, _, false) => 'F',
            // Legacy 1099-B digital routing is intentionally refused pending a separate source review.
            (_, true, _, true) => {
                reject("Digital asset reported on legacy Form 1099-B requires routing review");
                continue;
            }
            (false, false, _, true) => 'I',
            (true, false, _, true) => 'L',
        };
        let mut lot = Lot {
            category,
            d: m(proceeds).round_dollars(),
            e: m(basis).round_dollars(),
            collectible: b("collectible") || b("box3.collectibles"),
            ..Lot::default()
        };
        let corrected = c.get(&id("correct_basis")).as_money();
        if let Some(correct) = corrected {
            if covered {
                lot.g += lot.e - correct.round_dollars();
            } else {
                lot.e = correct.round_dollars();
            }
        }
        // E is restricted to substantiated selling expenses not already netted. Option premiums unsupported.
        lot.g -= m("selling_expenses").round_dollars();
        let wash = c
            .get(&id("wash_disallowed"))
            .as_money()
            .unwrap_or_else(|| m("box1g"))
            .round_dollars();
        if wash < m("box1g").round_dollars() {
            reject(
                "Reducing broker-reported wash loss requires an explanatory statement; statement generation is unsupported",
            );
            continue;
        }
        if wash > Money::ZERO && (!b("wash_basis_transferred") || wash > (-lot.h()).non_negative())
        {
            reject(
                "Wash-sale amount requires completed taxable replacement-lot basis/holding-period allocation; IRA or complex matching unsupported",
            );
            continue;
        }
        lot.g += wash;
        let actual_basis = corrected.unwrap_or(lot.e).round_dollars();
        lot.interest = (lot.d - actual_basis)
            .non_negative()
            .min(m("box1f"))
            .round_dollars();
        lot.g -= lot.interest;
        if lot.d < Money::ZERO
            || lot.e < Money::ZERO
            || wash < Money::ZERO
            || m("selling_expenses") < Money::ZERO
        {
            reject("Negative proceeds, basis, expenses or disallowed loss require review");
            continue;
        }
        let codes = text("adjustment_codes").unwrap_or("");
        if codes.chars().any(|x| !"BCDETW".contains(x)) {
            reject(
                "Unsupported Form 8949 adjustment code; specialty calculations and attached-statement aggregation are not implemented",
            );
            continue;
        }
        if codes.contains('B') && corrected.is_none()
            || codes.contains('T') && text("correct_term").is_none()
        {
            reject("Adjustment code requires a substantiated corrected basis or holding period");
            continue;
        }
        // Code C is itself a substantive collectibles classification.
        lot.collectible |= codes.contains('C');
        lot.direct = covered
            && !lot.collectible
            && !digital
            && corrected.is_none()
            && codes.is_empty()
            && c.get(&id("correct_term")).is_absent()
            && lot.g.is_zero()
            && m("selling_expenses").is_zero()
            && m("box1g").is_zero()
            && m("box1f").is_zero();
        if lot.direct {
            // No individual Form 8949 row: add cents before rounding the Schedule D columns.
            // i1040gi (2025) p.23, Rounding Off to Whole Dollars.
            lot.d = m(proceeds);
            lot.e = m(basis);
        }
        result.push(lot);
    }
    result
}

pub(super) fn interview(i: &mut InterviewRegistry) {
    for (field, help) in [
        (
            "taxable_income",
            "Prior Form1040 line15 before its zero floor; retain a negative underlying amount.",
        ),
        (
            "schd_l7",
            "Prior ScheduleD net short-term gain or loss; losses are negative.",
        ),
        (
            "schd_l15",
            "Prior ScheduleD net long-term gain or loss; losses are negative.",
        ),
        (
            "schd_l16",
            "Prior ScheduleD total gain/loss; if supplied it must equal lines7+15.",
        ),
        (
            "schd_l21",
            "Prior allowed capital loss deduction as a negative amount.",
        ),
    ] {
        i.register_question(
            QuestionDef::new(
                format!("us.capital_loss.prior.{field}"),
                QuestionKind::Money,
                "federal",
                field,
            )
            .with_help(help)
            .with_citation("irs.i1040sd.2025 p.10, Capital Loss Carryover Worksheet")
            .with_condition(|_| true),
        );
    }
    for root in ["us.1099-b.*", "us.capital_sales.*"] {
        for (field, kind, help) in [
            (
                "records_complete",
                QuestionKind::Bool,
                "Confirm substantiated proceeds, basis, correct holding period and no unmodeled special asset rules.",
            ),
            (
                "wash_sale_reviewed",
                QuestionKind::Bool,
                "Review all substantially identical acquisitions within 30 days before/after sale, including spouse, other accounts and IRAs.",
            ),
            (
                "wash_basis_transferred",
                QuestionKind::Bool,
                "Confirm disallowed loss was allocated to identified taxable replacement lots and holding periods transferred. IRA and complex matching are unsupported.",
            ),
            (
                "collectible",
                QuestionKind::Bool,
                "Is this asset a collectible?",
            ),
            (
                "digital_asset",
                QuestionKind::Bool,
                "Is this a digital asset? Legacy 1099-B digital routing requires review.",
            ),
            (
                "correct_basis",
                QuestionKind::Money,
                "Substantiated correct basis; leave absent if reported basis is correct.",
            ),
            (
                "selling_expenses",
                QuestionKind::Money,
                "Selling costs omitted from proceeds; never deduct netted costs twice.",
            ),
            (
                "wash_disallowed",
                QuestionKind::Money,
                "Verified disallowed loss including acquisitions outside broker reporting.",
            ),
            (
                "correct_term",
                QuestionKind::Choice,
                "Correct term: short or long. Ordinary debt is unsupported.",
            ),
            (
                "adjustment_codes",
                QuestionKind::Text,
                "Supported adjustment codes B,C,D,E,T,W; other codes produce unsupported diagnostics.",
            ),
            (
                "special_case",
                QuestionKind::Text,
                "Describe specialty transaction; any value blocks filing pending implementation.",
            ),
        ] {
            i.register_question(
                QuestionDef::new(format!("{root}.{field}"), kind, "federal", field)
                    .with_help(help)
                    .with_citation(C)
                    .with_condition(|_| true),
            );
        }
        for (field, kind) in [
            ("box1a", QuestionKind::Text),
            ("box1b", QuestionKind::Date),
            ("box1c", QuestionKind::Date),
            ("box1d", QuestionKind::Money),
            ("box1e", QuestionKind::Money),
            ("box1f", QuestionKind::Money),
            ("box1g", QuestionKind::Money),
            ("box2", QuestionKind::Choice),
            ("box3.collectibles", QuestionKind::Bool),
            ("box3.qof", QuestionKind::Bool),
            ("box4", QuestionKind::Money),
            ("box5", QuestionKind::Bool),
            ("box6", QuestionKind::Choice),
            ("box7", QuestionKind::Bool),
            ("box8", QuestionKind::Money),
            ("box9", QuestionKind::Money),
            ("box10", QuestionKind::Money),
            ("box11", QuestionKind::Money),
            ("box12", QuestionKind::Bool),
            ("box13", QuestionKind::Money),
            ("box16", QuestionKind::Money),
            ("proceeds", QuestionKind::Money),
            ("basis", QuestionKind::Money),
            ("term", QuestionKind::Choice),
        ] {
            if root.contains("1099-b") != field.starts_with("box") {
                continue;
            }
            let mut q = QuestionDef::new(format!("{root}.{field}"), kind, "federal", field)
                .with_help("Enter the substantiated document or lot value. Term choices short/long; disclose special treatment in special_case.")
                .with_citation(C).with_condition(|_| true);
            if field == "box2" || field == "term" {
                q = q.with_choices(vec![
                    Choice::new("short", "Short term"),
                    Choice::new("long", "Long term"),
                    Choice::new("ordinary", "Ordinary (unsupported)"),
                ]);
            }
            i.register_question(q);
        }
    }
}

pub(super) fn register(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "us.capital.schedule_required",
        "Schedule D required",
        "Transactions, carryovers or special-rate distributions require Schedule D",
        C,
        &[
            "us.1099-b.*.**",
            "us.capital_sales.*.**",
            "us.capital_loss.prior.**",
            "us.1099-div.*.box2b",
            "us.1099-div.*.box2c",
            "us.1099-div.*.box2d",
        ],
        |c| {
            Value::Bool(
                !c.query("us.1099-b.*.**").is_empty()
                    || !c.query("us.capital_sales.*.**").is_empty()
                    || !c.query("us.capital_loss.prior.**").is_empty()
                    || c.sum_money("us.1099-div.*.box2b") > Money::ZERO
                    || c.sum_money("us.1099-div.*.box2d") > Money::ZERO,
            )
        },
    )?;
    node(
        g,
        "us.capital.review",
        "Capital transaction completeness",
        "Validate supported transactions and all required records",
        C,
        LOTS,
        |c| {
            lots(c, true);
            Value::Bool(true)
        },
    )?;
    money(
        g,
        "us.capital.market_discount_interest",
        "Accrued market discount taxable interest",
        "Sum smaller of positive disposition gain or accrued market discount",
        C,
        LOTS,
        |c| lots(c, false).iter().map(|x| x.interest).sum(),
    )?;
    for category in 'A'..='L' {
        for col in ['d', 'e', 'g', 'h'] {
            money(
                g,
                &format!("us.f8949.{}.l2.{col}", category.to_ascii_lowercase()),
                "Form 8949 category total",
                "Sum transaction proceeds, basis, adjustments or gain by reporting category",
                C,
                LOTS,
                move |c| {
                    lots(c, false)
                        .iter()
                        .filter(|x| x.category == category && !x.direct)
                        .map(|x| x.column(col))
                        .sum()
                },
            )?;
        }
    }
    for (line, categories, direct) in [
        ("1a", "A", true),
        ("1b", "AG", false),
        ("2", "BH", false),
        ("3", "CI", false),
        ("8a", "D", true),
        ("8b", "DJ", false),
        ("9", "EK", false),
        ("10", "FL", false),
    ] {
        for col in ['d', 'e', 'g', 'h'] {
            money(
                g,
                &format!("us.schd.l{line}.{col}"),
                "Schedule D transaction total",
                "Sum eligible direct transactions or Form 8949 category totals, without double counting",
                C,
                LOTS,
                move |c| {
                    let lots = lots(c, false);
                    let selected: Vec<_> = lots
                        .iter()
                        .filter(|x| categories.contains(x.category) && x.direct == direct)
                        .collect();
                    if direct && col == 'h' {
                        let total = |col| {
                            selected
                                .iter()
                                .map(|x| x.column(col))
                                .sum::<Money>()
                                .round_dollars()
                        };
                        total('d') - total('e') + total('g')
                    } else {
                        selected.iter().map(|x| x.column(col)).sum()
                    }
                },
            )?;
        }
    }
    carryover(g, "carryover", true)?;
    for (line, worksheet) in [(6, 8), (14, 13)] {
        let dep = format!("us.schd.ws.carryover.l{worksheet}");
        let input = dep.clone();
        money(
            g,
            &format!("us.schd.l{line}"),
            "Capital loss carryover",
            "Negative carryover worksheet result",
            C,
            &[&dep],
            move |c| -c.get_money(&input),
        )?;
    }
    boundary(
        g,
        "us.schd.l4",
        "Specialty capital gain",
        C,
        &["us.capital.other_short"],
    )?;
    money(
        g,
        "us.schd.l11",
        "Gain from Form 4797 Part I",
        "Net long-term section 1231 gain from Form 4797 Part I; legacy overrides stay Unsupported",
        C,
        &[
            "us.f4797.schd_l11_gain",
            "us.capital.f4797_gain",
            "us.capital.other_long",
        ],
        |c| {
            if !c.get("us.capital.f4797_gain").is_absent()
                && !c.get_money("us.capital.f4797_gain").is_zero()
            {
                unsupported(c, "us.capital.f4797_gain", C);
            }
            if !c.get("us.capital.other_long").is_absent()
                && !c.get_money("us.capital.other_long").is_zero()
            {
                unsupported(c, "us.capital.other_long", C);
            }
            c.get_money("us.f4797.schd_l11_gain")
                + c.get_money("us.capital.f4797_gain")
                + c.get_money("us.capital.other_long")
        },
    )?;
    for (line, k1_dep, legacy_dep) in [
        (5, "us.k1.total_st_cap_gain", "us.capital.k1_short"),
        (12, "us.k1.total_lt_cap_gain", "us.capital.k1_long"),
    ] {
        money(
            g,
            &format!("us.schd.l{line}"),
            "Schedule K-1 capital gain or loss",
            "Sum of Schedule K-1 short/long-term capital gain or loss; legacy unmodeled input stays Unsupported",
            C,
            &[k1_dep, legacy_dep],
            move |c| {
                if !c.get(legacy_dep).is_absent() {
                    unsupported(c, legacy_dep, C);
                }
                c.get_money(k1_dep) + c.get_money(legacy_dep)
            },
        )?;
    }
    sum(
        g,
        "us.schd.l7",
        "Net short-term gain or loss",
        C,
        &[
            "us.schd.l1a.h",
            "us.schd.l1b.h",
            "us.schd.l2.h",
            "us.schd.l3.h",
            "us.schd.l4",
            "us.schd.l5",
            "us.schd.l6",
        ],
    )?;
    sum(
        g,
        "us.schd.l13",
        "Capital gain distributions",
        C,
        &["us.1099-div.*.box2a", "us.f8814.total_l10"],
    )?;
    sum(
        g,
        "us.schd.l15",
        "Net long-term gain or loss",
        C,
        &[
            "us.schd.l8a.h",
            "us.schd.l8b.h",
            "us.schd.l9.h",
            "us.schd.l10.h",
            "us.schd.l11",
            "us.schd.l12",
            "us.schd.l13",
            "us.schd.l14",
        ],
    )?;
    sum(
        g,
        "us.schd.l16",
        "Combined capital gain or loss",
        C,
        &["us.schd.l7", "us.schd.l15"],
    )?;
    money(
        g,
        "us.schd.l21",
        "Allowed capital loss",
        "Negative smaller of net capital loss and annual status limit",
        C,
        &["us.schd.l16", "us.filing_status"],
        |c| {
            -(-c.get_money("us.schd.l16"))
                .non_negative()
                .min(*Params::load().capital_loss.limit.get(status(c)))
        },
    )?;
    money(
        g,
        "us.schd.ws.rate28.l1",
        "Collectibles sales gain or loss",
        "Sum long-term collectible gains/losses",
        C,
        LOTS,
        |c| {
            lots(c, false)
                .iter()
                .filter(|x| x.collectible && "DEFJKL".contains(x.category))
                .map(Lot::h)
                .sum()
        },
    )?;
    for n in [2, 3] {
        boundary(
            g,
            &format!("us.schd.ws.rate28.l{n}"),
            "Unsupported collectible/QSB source",
            C,
            &[&format!("us.capital.rate28_other{n}")],
        )?;
    }
    sum(
        g,
        "us.schd.ws.rate28.l4",
        "Distributed collectible gain",
        C,
        &["us.1099-div.*.box2d"],
    )?;
    sum(
        g,
        "us.schd.ws.rate28.l5",
        "Long-term loss carryover",
        C,
        &["us.schd.l14"],
    )?;
    money(
        g,
        "us.schd.ws.rate28.l6",
        "Short-term loss",
        "min(0, Schedule D line 7)",
        C,
        &["us.schd.l7"],
        |c| c.get_money("us.schd.l7").min(Money::ZERO),
    )?;
    money(
        g,
        "us.schd.ws.rate28.l7",
        "28% rate gain",
        "max(0, sum lines 1 through 6)",
        C,
        &[
            "us.schd.ws.rate28.l1",
            "us.schd.ws.rate28.l2",
            "us.schd.ws.rate28.l3",
            "us.schd.ws.rate28.l4",
            "us.schd.ws.rate28.l5",
            "us.schd.ws.rate28.l6",
        ],
        |c| {
            (1..=6)
                .map(|n| c.get_money(&format!("us.schd.ws.rate28.l{n}")))
                .sum::<Money>()
                .non_negative()
        },
    )?;
    // Unrecaptured § 1250 Gain WS lines 1–9 are registered by `rules::f4797`.
    for n in [10, 12] {
        boundary(
            g,
            &format!("us.schd.ws.unrecaptured1250.l{n}"),
            "Unsupported property/pass-through gain",
            C,
            &[&format!("us.capital.property1250.l{n}")],
        )?;
    }
    sum(
        g,
        "us.schd.ws.unrecaptured1250.l11",
        "Distributed unrecaptured gain",
        C,
        &["us.1099-div.*.box2b"],
    )?;
    sum(
        g,
        "us.schd.ws.unrecaptured1250.l13",
        "Total unrecaptured gain",
        C,
        &[
            "us.schd.ws.unrecaptured1250.l9",
            "us.schd.ws.unrecaptured1250.l10",
            "us.schd.ws.unrecaptured1250.l11",
            "us.schd.ws.unrecaptured1250.l12",
        ],
    )?;
    sum(
        g,
        "us.schd.ws.unrecaptured1250.l14",
        "Collectible gain pool",
        C,
        &[
            "us.schd.ws.rate28.l1",
            "us.schd.ws.rate28.l2",
            "us.schd.ws.rate28.l3",
            "us.schd.ws.rate28.l4",
        ],
    )?;
    sum(
        g,
        "us.schd.ws.unrecaptured1250.l15",
        "Short-term loss",
        C,
        &["us.schd.ws.rate28.l6"],
    )?;
    sum(
        g,
        "us.schd.ws.unrecaptured1250.l16",
        "Long-term loss carryover",
        C,
        &["us.schd.l14"],
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l17",
        "Offsetting loss",
        "max(0, -(lines 14+15+16))",
        C,
        &[
            "us.schd.ws.unrecaptured1250.l14",
            "us.schd.ws.unrecaptured1250.l15",
            "us.schd.ws.unrecaptured1250.l16",
        ],
        |c| {
            (-(14..=16)
                .map(|n| c.get_money(&format!("us.schd.ws.unrecaptured1250.l{n}")))
                .sum::<Money>())
            .non_negative()
        },
    )?;
    difference(
        g,
        "us.schd.ws.unrecaptured1250.l18",
        "Unrecaptured section 1250 gain",
        C,
        "us.schd.ws.unrecaptured1250.l13",
        "us.schd.ws.unrecaptured1250.l17",
    )?;
    for (line, dep) in [
        (18, "us.schd.ws.rate28.l7"),
        (19, "us.schd.ws.unrecaptured1250.l18"),
    ] {
        money(
            g,
            &format!("us.schd.l{line}"),
            "Special-rate gain",
            "Worksheet amount if Schedule D lines 15 and 16 positive",
            C,
            &["us.schd.l15", "us.schd.l16", dep],
            move |c| {
                if c.get_money("us.schd.l15") > Money::ZERO
                    && c.get_money("us.schd.l16") > Money::ZERO
                {
                    c.get_money(dep)
                } else {
                    Money::ZERO
                }
            },
        )?;
    }
    for (line, answer) in [
        (17, true),
        (17, false),
        (20, true),
        (20, false),
        (22, true),
        (22, false),
    ] {
        node(
            g,
            &format!("us.schd.l{line}.{}", if answer { "yes" } else { "no" }),
            "Schedule D summary routing answer",
            "Follow the active branch of Schedule D Part III",
            "f1040sd (2025) p.2, lines 16-22",
            &[
                "us.schd.l15",
                "us.schd.l16",
                "us.schd.l18",
                "us.schd.l19",
                "us.f1040.l3a",
                "us.f4952.l4e",
                "us.f4952.l4g",
                "us.f4952.l8",
            ],
            move |c| {
                let total_gain = c.get_money("us.schd.l16") > Money::ZERO;
                let both_gains = total_gain && c.get_money("us.schd.l15") > Money::ZERO;
                let no_special_rate = c.get_money("us.schd.l18").is_zero()
                    && c.get_money("us.schd.l19").is_zero()
                    && ["us.f4952.l4e", "us.f4952.l4g", "us.f4952.l8"]
                        .iter()
                        .all(|id| c.get(id).is_absent());
                let qualified = c.get_money("us.f1040.l3a") > Money::ZERO;
                let (active, yes) = match line {
                    17 => (total_gain, both_gains),
                    20 => (both_gains, no_special_rate),
                    _ => (!both_gains, qualified),
                };
                Value::Bool(active && yes == answer)
            },
        )?;
    }
    node(
        g,
        "us.capital.distribution_review",
        "Distribution subsets valid",
        "28% and 1250 subsets cannot exceed total capital gain distributions",
        C,
        &[
            "us.1099-div.*.box2a",
            "us.1099-div.*.box2b",
            "us.1099-div.*.box2c",
            "us.1099-div.*.box2d",
        ],
        |c| {
            let mut roots = BTreeSet::new();
            for field in ["box2a", "box2b", "box2c", "box2d"] {
                for (id, _) in c.query(&format!("us.1099-div.*.{field}")) {
                    roots.insert(id.rsplit_once('.').expect("box id").0.to_owned());
                }
            }
            for root in roots {
                let amount = |field: &str| c.get_money(&format!("{root}.{field}"));
                let malformed = ["box2a", "box2b", "box2c", "box2d"].iter().any(|field| {
                    let value = c.get(&format!("{root}.{field}"));
                    !value.is_absent()
                        && (value.as_money().is_none() || amount(field) < Money::ZERO)
                });
                if !c.get(&format!("{root}.box2c")).is_absent() {
                    unsupported(c, &format!("{root}.box2c"), C);
                }
                if malformed || amount("box2b") + amount("box2d") > amount("box2a") {
                    c.emit_unsupported("Capital distribution subsets require nonnegative money and cannot exceed total box2a", vec![root], Some(C.into()));
                }
            }
            Value::Bool(true)
        },
    )?;
    tax_worksheet(g, "tax", false)?;
    tax_worksheet(g, "amt", true)?;
    carryover(g, "next_carryover", false)?;
    let allowed: BTreeSet<String> = g
        .derived_defs()
        .keys()
        .filter(|id| id.starts_with("us.schd.") || id.starts_with("us.f8949."))
        .cloned()
        .collect();
    node(
        g,
        "us.capital.unimplemented_form_inputs",
        "Unimplemented capital form inputs",
        "Unrecognized Schedule D or Form8949 inputs require review",
        C,
        &[
            "us.schd.**",
            "us.f8949.**",
            "us.1099-da.**",
            "us.wash_sale.**",
        ],
        move |c| {
            for pattern in [
                "us.schd.**",
                "us.f8949.**",
                "us.1099-da.**",
                "us.wash_sale.**",
            ] {
                for (id, _) in c.query(pattern) {
                    if !allowed.contains(id) {
                        unsupported(c, id, C);
                    }
                }
            }
            Value::Bool(true)
        },
    )
}

fn carryover(g: &mut Graph, name: &str, prior: bool) -> Result<(), GraphError> {
    let prefix = format!("us.schd.ws.{name}");
    for n in 1..=13 {
        let id = format!("{prefix}.l{n}");
        let mut deps = vec!["us.capital_loss.prior.**".to_string()];
        if !prior {
            deps = vec![
                "us.f1040.l11b".into(),
                "us.f1040.l14".into(),
                "us.schd.l21".into(),
                "us.schd.l7".into(),
                "us.schd.l15".into(),
            ];
        }
        deps.extend((1..n).map(|k| format!("{prefix}.l{k}")));
        let refs: Vec<_> = deps.iter().map(String::as_str).collect();
        let p = prefix.clone();
        money(
            g,
            &id,
            "Capital loss carryover worksheet",
            "i1040sd p.10 worksheet; negative taxable income preserved; short-term loss used first",
            "irs.i1040sd.2025 p.10, Capital Loss Carryover Worksheet",
            &refs,
            move |c| {
                if prior && !c.query("us.capital_loss.prior.**").is_empty() {
                    let known = [
                        "taxable_income",
                        "schd_l7",
                        "schd_l15",
                        "schd_l16",
                        "schd_l21",
                    ];
                    for (id, _) in c.query("us.capital_loss.prior.**") {
                        if !known.contains(&id.trim_start_matches("us.capital_loss.prior."))
                            && n == 1
                        {
                            unsupported(c, id, C);
                        }
                    }
                    for field in ["taxable_income", "schd_l7", "schd_l15", "schd_l21"] {
                        if c.get(&format!("us.capital_loss.prior.{field}"))
                            .as_money()
                            .is_none()
                        {
                            if n == 1 {
                                unsupported(c, "us.capital_loss.prior.records", C);
                            }
                            return Money::ZERO;
                        }
                    }
                    let deduction = c.get_money("us.capital_loss.prior.schd_l21");
                    let total = c.get_money("us.capital_loss.prior.schd_l7")
                        + c.get_money("us.capital_loss.prior.schd_l15");
                    if deduction > Money::ZERO
                        || (deduction < Money::ZERO
                            && (total >= Money::ZERO || deduction.abs() > (-total).non_negative()))
                    {
                        if n == 1 {
                            unsupported(c, "us.capital_loss.prior.inconsistent_return", C);
                        }
                        return Money::ZERO;
                    }
                    let reported_total = c.get("us.capital_loss.prior.schd_l16");
                    if !reported_total.is_absent() && reported_total.as_money() != Some(total) {
                        if n == 1 {
                            unsupported(c, "us.capital_loss.prior.schd_l16", C);
                        }
                        return Money::ZERO;
                    }
                    if deduction >= Money::ZERO
                        || !(deduction.abs() < total.abs()
                            || c.get_money("us.capital_loss.prior.taxable_income") < Money::ZERO)
                    {
                        return Money::ZERO;
                    }
                }
                let l = |k| c.get_money(&format!("{p}.l{k}"));
                let st = if prior {
                    c.get_money("us.capital_loss.prior.schd_l7")
                } else {
                    c.get_money("us.schd.l7")
                };
                let lt = if prior {
                    c.get_money("us.capital_loss.prior.schd_l15")
                } else {
                    c.get_money("us.schd.l15")
                };
                match n {
                    1 => {
                        if prior {
                            c.get_money("us.capital_loss.prior.taxable_income")
                        } else {
                            c.get_money("us.f1040.l11b") - c.get_money("us.f1040.l14")
                        }
                    }
                    2 => {
                        if prior {
                            c.get_money("us.capital_loss.prior.schd_l21").abs()
                        } else {
                            c.get_money("us.schd.l21").abs()
                        }
                    }
                    3 => (l(1) + l(2)).non_negative(),
                    4 => l(2).min(l(3)),
                    5 => (-st).non_negative(),
                    6 => lt.non_negative(),
                    7 => l(4) + l(6),
                    8 => (l(5) - l(7)).non_negative(),
                    9 => (-lt).non_negative(),
                    10 => st.non_negative(),
                    11 => (l(4) - l(5)).non_negative(),
                    12 => l(10) + l(11),
                    13 => (l(9) - l(12)).non_negative(),
                    _ => unreachable!(),
                }
            },
        )?;
    }
    Ok(())
}

fn tax_worksheet(g: &mut Graph, name: &str, amt: bool) -> Result<(), GraphError> {
    let p = format!("us.schd.ws.{name}");
    let source = if amt {
        "irs.i6251.2025 pp.12-13, Part III; irs.i1040sd.2025 pp.15-16"
    } else {
        "irs.i1040sd.2025 pp.15-16, Schedule D Tax Worksheet"
    };
    let count = if amt { 13 } else { 47 };
    for n in 1..=count {
        let mut deps = vec![
            "us.filing_status".into(),
            "us.f1040.l15".into(),
            "us.f1040.l3a".into(),
            "us.schd.l15".into(),
            "us.schd.l16".into(),
            "us.schd.l18".into(),
            "us.schd.l19".into(),
            "us.f4952.l4g".into(),
            "us.f4952.l4e".into(),
            "us.capital.amt_basis_difference".into(),
        ];
        deps.extend((1..n).map(|k| format!("{p}.l{k}")));
        let refs: Vec<_> = deps.iter().map(String::as_str).collect();
        let prefix = p.clone();
        money(
            g,
            &format!("{p}.l{n}"),
            &format!("Schedule D {name} worksheet line {n}"),
            &tax_formula(n),
            source,
            &refs,
            move |c| {
                let l = |k| c.get_money(&format!("{prefix}.l{k}"));
                let cg = &Params::load().capital_gains;
                if amt && n == 1 && !c.get("us.capital.amt_basis_difference").is_absent() {
                    unsupported(c, "us.capital.amt_basis_difference", source);
                }
                if (23..=43).contains(&n) && l(1) == l(16) {
                    return Money::ZERO;
                }
                if (33..=43).contains(&n) && l(1) == l(32) {
                    return Money::ZERO;
                }
                if (35..=40).contains(&n) && c.get_money("us.schd.l19").is_zero() {
                    return Money::ZERO;
                }
                if (41..=43).contains(&n) && c.get_money("us.schd.l18").is_zero() {
                    return Money::ZERO;
                }
                match n {
                    1 => c.get_money("us.f1040.l15"),
                    2 => c.get_money("us.f1040.l3a"),
                    3 | 4 => {
                        let id = if n == 3 {
                            "us.f4952.l4g"
                        } else {
                            "us.f4952.l4e"
                        };
                        if !c.get(id).is_absent() {
                            unsupported(c, id, source);
                        }
                        c.get_money(id)
                    }
                    5 => (l(3) - l(4)).non_negative(),
                    6 => (l(2) - l(5)).non_negative(),
                    7 => c
                        .get_money("us.schd.l15")
                        .min(c.get_money("us.schd.l16"))
                        .non_negative(),
                    8 => l(3).min(l(4)),
                    9 => (l(7) - l(8)).non_negative(),
                    10 => l(6) + l(9),
                    11 => c.get_money("us.schd.l18") + c.get_money("us.schd.l19"),
                    12 => l(9).min(l(11)),
                    13 => l(10) - l(12),
                    14 => (l(1) - l(13)).non_negative(),
                    15 => *cg.zero_rate_max.get(status(c)),
                    16 => l(1).min(l(15)),
                    17 => l(14).min(l(16)),
                    18 => (l(1) - l(10)).non_negative(),
                    19 => l(1).min(*params().ordinary_ceiling.get(status(c))),
                    20 => l(14).min(l(19)),
                    21 => l(18).max(l(20)),
                    22 => l(16) - l(17),
                    23 => l(1).min(l(13)),
                    24 => l(22),
                    25 => (l(23) - l(24)).non_negative(),
                    26 => *cg.fifteen_rate_max.get(status(c)),
                    27 => l(1).min(l(26)),
                    28 => l(21) + l(22),
                    29 => (l(27) - l(28)).non_negative(),
                    30 => l(25).min(l(29)),
                    31 => l(30).mul_rate(cg.rate_fifteen),
                    32 => l(24) + l(30),
                    33 => (l(23) - l(32)).non_negative(),
                    34 => l(33).mul_rate(cg.rate_twenty),
                    35 => l(9).min(c.get_money("us.schd.l19")),
                    36 => l(10) + l(21),
                    37 => l(1),
                    38 => (l(36) - l(37)).non_negative(),
                    39 => (l(35) - l(38)).non_negative(),
                    40 => l(39).mul_rate(cg.rate_twenty_five),
                    41 => l(21) + l(22) + l(30) + l(33) + l(39),
                    42 => (l(1) - l(41)).non_negative(),
                    43 => {
                        debug_assert!(!params().source.is_empty());
                        l(42).mul_rate(params().collectibles_rate)
                    }
                    44 => crate::tax_computation::regular_tax(status(c), l(21)),
                    45 => l(31) + l(34) + l(40) + l(43) + l(44),
                    46 => crate::tax_computation::regular_tax(status(c), l(1)),
                    47 => l(45).min(l(46)),
                    _ => unreachable!(),
                }
            },
        )?;
    }
    Ok(())
}
fn tax_formula(n: i32) -> String {
    let f = match n {
        1 => "Form 1040 line 15",
        2 => "Form 1040 line 3a",
        3 => "Form 4952 line 4g (unsupported)",
        4 => "Form 4952 line 4e (unsupported)",
        5 => "max(0,l3-l4)",
        6 => "max(0,l2-l5)",
        7 => "max(0,min(Schedule D lines 15,16))",
        8 => "min(l3,l4)",
        9 => "max(0,l7-l8)",
        10 => "l6+l9",
        11 => "Schedule D l18+l19",
        12 => "min(l9,l11)",
        13 => "l10-l12",
        14 => "max(0,l1-l13)",
        15 => "0% threshold by status",
        16 => "min(l1,l15)",
        17 => "min(l14,l16)",
        18 => "max(0,l1-l10)",
        19 => "min(l1,ordinary bracket ceiling by status)",
        20 => "min(l14,l19)",
        21 => "max(l18,l20)",
        22 => "l16-l17",
        23 => "min(l1,l13)",
        24 => "l22",
        25 => "max(0,l23-l24)",
        26 => "15% ceiling by status",
        27 => "min(l1,l26)",
        28 => "l21+l22",
        29 => "max(0,l27-l28)",
        30 => "min(l25,l29)",
        31 => "l30 * 15%",
        32 => "l24+l30",
        33 => "max(0,l23-l32)",
        34 => "l33 * 20%",
        35 => "min(l9,Schedule D l19)",
        36 => "l10+l21",
        37 => "l1",
        38 => "max(0,l36-l37)",
        39 => "max(0,l35-l38)",
        40 => "l39 * 25%",
        41 => "l21+l22+l30+l33+l39",
        42 => "max(0,l1-l41)",
        43 => "l42 * 28%",
        44 => "regular tax on l21",
        45 => "l31+l34+l40+l43+l44",
        46 => "regular tax on l1",
        47 => "min(l45,l46)",
        _ => unreachable!(),
    };
    f.into()
}
