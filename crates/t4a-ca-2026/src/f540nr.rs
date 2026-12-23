//! California Nonresident or Part-Year Resident Form 540NR and Schedule CA (540NR) (2026).
//!
//! Spec: `research/specs/2026/ca/f540-phase3.md`.
//! Note: Uses TY2026 brackets/standard deduction/exemption base credits and statutory monthly
//! Renter's Credit. Form 540NR / Schedule CA (540NR) line layout is mapped from 2025 FTB forms
//! pending late-December 2026 FTB release; CCPI-indexed special credits (Lines 51-53), exemption
//! phaseout above TY2025 floor (Line 39), itemized Pease limitation above TY2025 floor, and
//! Estimated Use Tax Lookup Table emit Unsupported.

use crate::rules::{STATUS, difference, money, node, status, sum, transfer};
use crate::{FilingStatus, Params};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const C_F540NR: &str = "ftb.taxnews-2026-10.2026; ftb.f540nr.2025; ftb.b540nr.2025 pp.9-18";
const C_F540NR_EXEMPT: &str =
    "ftb.taxnews-2026-10.2026; ftb.f540nr.2025 Lines 7-11, 38-39; R&TC § 17054";
const C_F540NR_PRORATE: &str =
    "ftb.taxnews-2026-10.2026; ftb.f540nr.2025 Side 2, Lines 31-40; R&TC § 17041(b), (d)";
const C_F540NR_CREDITS: &str =
    "ftb.f540nr.2025 Side 2, Lines 50-63; ftb.b540nr.2025 pp.12, 23-26; R&TC § 17053.5";
const C_F540NR_MHST: &str =
    "ftb.i540es.2026 Section D; ftb.f540nr.2025 Side 3, Line 72; R&TC § 17043";
const C_F540NR_PAY: &str = "ftb.f540nr.2025 Side 3, Lines 81-92; ftb.b540nr.2025 pp.13-14";
const C_F540NR_BAL: &str = "ftb.f540nr.2025 Side 3-4, Lines 95-125; ftb.b540nr.2025 pp.14-15";
const C_SCHCANR_P1: &str = "ftb.schcanr.2025 Part I; FTB Pub 1031 pp.4-5";
const C_SCHCANR_P2: &str =
    "ftb.schcanr.2025 Part II; FTB Pub 1031 pp.6-12; R&TC §§ 17041, 17951-17955";
const C_SCHCANR_P3: &str = "ftb.schcanr.2025 Part III; R&TC § 17077";
const C_SCHCANR_P4: &str = "ftb.schcanr.2025 Part IV, Lines 1-5; R&TC § 17304";

/// Rounds `numerator / denominator` to 4 decimal places (`Rate::new(scaled, 10_000)`),
/// using half-to-even rounding on exact ties.
pub fn round_4_half_even(numerator: i64, denominator: i64) -> Rate {
    if numerator <= 0 || denominator <= 0 {
        return Rate::ZERO;
    }
    let num = i128::from(numerator) * 10_000;
    let den = i128::from(denominator);
    let q = num / den;
    let r = num % den;
    let twice_r = r * 2;
    let rounded = if twice_r > den {
        q + 1
    } else if twice_r < den {
        q
    } else if q % 2 != 0 {
        q + 1
    } else {
        q
    };
    Rate::new(rounded, 10_000)
}

fn rate_4_parts(rate: Rate) -> (String, String) {
    if rate <= Rate::ZERO {
        return ("0".into(), "0000".into());
    }
    let scaled = (rate.numerator() * 10_000) / rate.denominator();
    let int_part = (scaled / 10_000).to_string();
    let dec_part = format!("{:04}", (scaled % 10_000).abs());
    (int_part, dec_part)
}

fn is_nonresident_or_part_year_str(s: &str) -> bool {
    matches!(s, "nonresident" | "part_year" | "part_year_resident")
}

fn is_part_year_str(s: &str) -> bool {
    matches!(s, "part_year" | "part_year_resident")
}

pub(crate) fn residency_status_str<'a>(c: &'a EvalContext<'a>) -> Option<&'a str> {
    c.get_str("ca.residency.status")
        .or_else(|| c.get_str("ca.residency"))
        .or_else(|| c.get_str("ca.schcanr.taxpayer.residency_status"))
}

pub(crate) fn is_540nr_active(c: &EvalContext) -> bool {
    residency_status_str(c).is_some_and(is_nonresident_or_part_year_str)
        || c.get_str("ca.schcanr.spouse.residency_status")
            .is_some_and(is_nonresident_or_part_year_str)
}

fn nr_boundary(
    g: &mut Graph,
    id: &str,
    inputs: &[&str],
    cite: &str,
    msg: &str,
) -> Result<(), GraphError> {
    let mut deps = vec!["ca.f540nr.required"];
    deps.extend_from_slice(inputs);
    let owned_inputs: Vec<String> = inputs.iter().map(|s| (*s).to_owned()).collect();
    let citation = cite.to_owned();
    let message = msg.to_owned();
    money(
        g,
        id,
        id,
        "unsupported when supplied on Form 540NR; absent = zero",
        cite,
        &deps,
        move |c| {
            let mut total = Money::ZERO;
            for key in &owned_inputs {
                let m = c.get_money(key);
                if c.get_bool("ca.f540nr.required") && !c.get(key).is_absent() && !m.is_zero() {
                    c.emit_unsupported(message.clone(), vec![key.clone()], Some(citation.clone()));
                }
                total += m;
            }
            total
        },
    )
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_residency_and_scope(g)?;
    register_schedule_ca_nr_part1(g)?;
    register_schedule_ca_nr_part2(g)?;
    register_schedule_ca_nr_part3(g)?;
    register_schedule_ca_nr_part4(g)?;
    register_form_540nr(g)?;
    register_summary_nodes(g)?;
    Ok(())
}

fn register_residency_and_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "ca.f540nr.required",
        "Form 540NR required",
        "true when residency status is nonresident or part_year",
        C_F540NR,
        &[
            "ca.residency.status",
            "ca.residency",
            "ca.schcanr.taxpayer.residency_status",
            "ca.schcanr.spouse.residency_status",
        ],
        |c| Value::Bool(is_540nr_active(c)),
    )?;

    node(
        g,
        "ca.schcanr.required",
        "Schedule CA (540NR) required",
        "required with every Form 540NR return",
        C_SCHCANR_P4,
        &["ca.f540nr.required"],
        |c| Value::Bool(c.get_bool("ca.f540nr.required")),
    )?;

    node(
        g,
        "ca.f540nr.scope",
        "California Form 540NR support boundaries",
        "validates residency metadata and out-of-scope Form 540NR schedules/credits",
        C_F540NR,
        &[
            "ca.f540nr.required",
            "ca.residency",
            "ca.residency.status",
            "ca.schcanr.taxpayer.residency_status",
            "ca.schcanr.spouse.residency_status",
            "ca.f540nr.days_in_ca",
            "ca.schcanr.taxpayer.days_in_ca",
            "ca.schcanr.spouse.days_in_ca",
            "ca.f540nr.military",
            "ca.schcanr.taxpayer.military",
            "ca.schcanr.spouse.military",
            "ca.other_state_tax_credit.claimed",
            "ca.passthrough.apportionment_required",
            "ca.stock_options.multistate_allocation_required",
            "ca.deferred_comp.nonresident_distribution",
            "ca.installment_sale.nonresident_election",
            "ca.installment_sale.change_of_residency",
            "ca.like_kind_exchange.ftb3840_required",
            "ca.like_kind_exchange.ca_clawback",
            "ca.alimony.pre2019_executed",
            "ca.mfs.community_property_allocation_required",
            "ca.f540nr.l113_input",
            "ca.f540nr.l120_input",
            "ca.f540.l75",
            "ca.f540.l76",
            "ca.f540.l77",
        ],
        |c| {
            for res_key in ["ca.residency.status", "ca.residency"] {
                if let Some(s) = c.get_str(res_key)
                    && !matches!(
                        s,
                        "" | "resident"
                            | "full_year"
                            | "full_year_resident"
                            | "nonresident"
                            | "part_year"
                            | "part_year_resident"
                    )
                {
                    c.emit_unsupported(
                        format!("Unsupported California residency status `{s}`"),
                        vec![res_key.into()],
                        Some(C_F540NR.into()),
                    );
                }
            }
            if !c.get_bool("ca.f540nr.required") {
                return Value::Bool(true);
            }
            c.emit_info(
                "TY2026 Form 540NR and Schedule CA (540NR) line layout is mapped from ftb.f540nr.2025 and ftb.schcanr.2025 pending late-December 2026 FTB release.",
                vec!["ca.f540nr.required".into()],
                Some(C_F540NR.into()),
            );
            for days_key in [
                "ca.f540nr.days_in_ca",
                "ca.schcanr.taxpayer.days_in_ca",
                "ca.schcanr.spouse.days_in_ca",
            ] {
                if let Some(days) = c.get(days_key).as_integer()
                    && !(0..=365).contains(&days)
                {
                    c.emit_error(
                        "Days spent in California must be between 0 and 365",
                        vec![days_key.into()],
                        Some(C_SCHCANR_P1.into()),
                    );
                }
            }
            for (flag, msg) in [
                (
                    "ca.f540nr.military",
                    "Military SCRA/MSRRA residency and income sourcing rules (FTB Pub 1032) are unsupported",
                ),
                (
                    "ca.schcanr.taxpayer.military",
                    "Military SCRA/MSRRA residency and income sourcing rules (FTB Pub 1032) are unsupported",
                ),
                (
                    "ca.schcanr.spouse.military",
                    "Military SCRA/MSRRA residency and income sourcing rules (FTB Pub 1032) are unsupported",
                ),
                (
                    "ca.other_state_tax_credit.claimed",
                    "California Schedule S (Other State Tax Credit) is unsupported on Form 540NR",
                ),
                (
                    "ca.passthrough.apportionment_required",
                    "Schedule R multi-state business/pass-through apportionment is unsupported on Form 540NR",
                ),
                (
                    "ca.stock_options.multistate_allocation_required",
                    "Multi-state equity and stock option allocation is unsupported on Form 540NR",
                ),
                (
                    "ca.deferred_comp.nonresident_distribution",
                    "Nonresident nonqualified deferred compensation sourcing is unsupported on Form 540NR",
                ),
                (
                    "ca.installment_sale.nonresident_election",
                    "FTB 3805E installment sale sourcing elections are unsupported on Form 540NR",
                ),
                (
                    "ca.installment_sale.change_of_residency",
                    "FTB 3805E installment sale change-of-residency sourcing is unsupported on Form 540NR",
                ),
                (
                    "ca.like_kind_exchange.ftb3840_required",
                    "FTB 3840 California Like-Kind Exchanges are unsupported on Form 540NR",
                ),
                (
                    "ca.like_kind_exchange.ca_clawback",
                    "FTB 3840 California Like-Kind Exchanges are unsupported on Form 540NR",
                ),
                (
                    "ca.alimony.pre2019_executed",
                    "Pre-2019 alimony sourcing adjustments are unsupported on Form 540NR",
                ),
                (
                    "ca.mfs.community_property_allocation_required",
                    "Multi-state MFS community property allocation is unsupported on Form 540NR",
                ),
            ] {
                if c.get_bool(flag) {
                    c.emit_unsupported(msg, vec![flag.into()], Some(C_F540NR.into()));
                }
            }
            for (money_flag, msg) in [
                (
                    "ca.f540nr.l113_input",
                    "FTB 5805 underpayment of estimated tax penalty on Form 540NR is unsupported",
                ),
                (
                    "ca.f540nr.l120_input",
                    "Voluntary contributions codes 400-449 on Form 540NR Line 120 are unsupported via direct override",
                ),
                (
                    "ca.f540.l75",
                    "FTB 3514 CalEITC is unsupported on Form 540NR",
                ),
                ("ca.f540.l76", "FTB 3514 YCTC is unsupported on Form 540NR"),
                ("ca.f540.l77", "FTB 3514 FYTC is unsupported on Form 540NR"),
            ] {
                if !c.get(money_flag).is_absent() && !c.get_money(money_flag).is_zero() {
                    c.emit_unsupported(msg, vec![money_flag.into()], Some(C_F540NR.into()));
                }
            }
            Value::Bool(true)
        },
    )?;

    Ok(())
}

fn register_schedule_ca_nr_part1(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "ca.schcanr.p1.l1.domicile_state.taxpayer",
        "Taxpayer domicile state or country (Part I line 1)",
        "explicit taxpayer domicile state or ca.f540nr.domicile_state",
        C_SCHCANR_P1,
        &[
            "ca.schcanr.p1.l1.domicile_state.taxpayer_input",
            "ca.schcanr.taxpayer.domicile_state",
            "ca.f540nr.domicile_state",
        ],
        |c| {
            c.get_str("ca.schcanr.p1.l1.domicile_state.taxpayer_input")
                .or_else(|| c.get_str("ca.schcanr.taxpayer.domicile_state"))
                .or_else(|| c.get_str("ca.f540nr.domicile_state"))
                .filter(|s| !s.is_empty())
                .map_or(Value::Absent, |s| Value::Text(s.into()))
        },
    )?;
    node(
        g,
        "ca.schcanr.p1.l1.domicile_state.spouse",
        "Spouse domicile state or country (Part I line 1)",
        "explicit spouse domicile state or shared joint domicile state",
        C_SCHCANR_P1,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.schcanr.p1.l1.domicile_state.spouse_input",
            "ca.schcanr.spouse.domicile_state",
            "ca.f540nr.domicile_state",
        ],
        |c| {
            c.get_str("ca.schcanr.p1.l1.domicile_state.spouse_input")
                .or_else(|| c.get_str("ca.schcanr.spouse.domicile_state"))
                .or_else(|| {
                    (status(c) == FilingStatus::Mfj)
                        .then(|| c.get_str("ca.f540nr.domicile_state"))
                        .flatten()
                })
                .filter(|s| !s.is_empty())
                .map_or(Value::Absent, |s| Value::Text(s.into()))
        },
    )?;

    for person in ["taxpayer", "spouse"] {
        let inp = format!("ca.schcanr.{person}.military_state");
        let k = inp.clone();
        node(
            g,
            &format!("ca.schcanr.p1.l2.military.{person}"),
            "Military state (Part I line 2)",
            "military stationed state if provided",
            C_SCHCANR_P1,
            &[&inp],
            move |c| {
                c.get_str(&k)
                    .filter(|s| !s.is_empty())
                    .map_or(Value::Absent, |s| Value::Text(s.into()))
            },
        )?;
    }

    for person in ["taxpayer", "spouse"] {
        let key = format!("ca.schcanr.{person}.prior_ca_resident");
        for (suffix, target) in [("yes", true), ("no", false)] {
            let k = key.clone();
            node(
                g,
                &format!("ca.schcanr.p1.l3.prior_ca.{person}.{suffix}"),
                "Prior California resident checkbox (Part I line 3)",
                "checked when prior_ca_resident is explicitly answered",
                C_SCHCANR_P1,
                &[&key],
                move |c| Value::Bool(c.get(&k).as_bool() == Some(target)),
            )?;
        }
    }

    for person in ["taxpayer", "spouse"] {
        let entered_key = format!("ca.schcanr.{person}.date_entered_ca");
        let res_from_person = format!("ca.schcanr.{person}.ca_resident_from");
        let ek = entered_key.clone();
        let rfp = res_from_person.clone();
        node(
            g,
            &format!("ca.schcanr.p1.l4.date_entered.{person}"),
            "Date entered California (Part I line 4)",
            "explicit date_entered_ca or part-year residency start date after Jan 1",
            C_SCHCANR_P1,
            &[
                "ca.filing_status",
                "us.filing_status",
                &entered_key,
                &res_from_person,
                "ca.f540nr.residency_from",
            ],
            move |c| {
                if person == "spouse"
                    && status(c) != FilingStatus::Mfj
                    && c.get(&ek).is_absent()
                    && c.get(&rfp).is_absent()
                {
                    return Value::Absent;
                }
                let raw = c
                    .get_str(&ek)
                    .or_else(|| c.get_date(&ek).map(|_| ""))
                    .and_then(|s| {
                        if s.is_empty() {
                            None
                        } else {
                            Some(s.to_owned())
                        }
                    })
                    .or_else(|| c.get_date(&ek).map(|d| d.to_string()))
                    .or_else(|| {
                        let from = c
                            .get_str(&rfp)
                            .map(str::to_owned)
                            .or_else(|| c.get_date(&rfp).map(|d| d.to_string()))
                            .or_else(|| {
                                c.get_str("ca.f540nr.residency_from")
                                    .map(str::to_owned)
                                    .or_else(|| {
                                        c.get_date("ca.f540nr.residency_from")
                                            .map(|d| d.to_string())
                                    })
                            })?;
                        (from != "2026-01-01" && from != "01/01/2026").then_some(from)
                    });
                raw.map_or(Value::Absent, Value::Text)
            },
        )?;

        let left_key = format!("ca.schcanr.{person}.date_left_ca");
        let res_to_person = format!("ca.schcanr.{person}.ca_resident_to");
        let lk = left_key.clone();
        let rtp = res_to_person.clone();
        node(
            g,
            &format!("ca.schcanr.p1.l5.date_left.{person}"),
            "Date left California (Part I line 5)",
            "explicit date_left_ca or part-year residency end date before Dec 31",
            C_SCHCANR_P1,
            &[
                "ca.filing_status",
                "us.filing_status",
                &left_key,
                &res_to_person,
                "ca.f540nr.residency_to",
            ],
            move |c| {
                if person == "spouse"
                    && status(c) != FilingStatus::Mfj
                    && c.get(&lk).is_absent()
                    && c.get(&rtp).is_absent()
                {
                    return Value::Absent;
                }
                let raw = c
                    .get_str(&lk)
                    .and_then(|s| {
                        if s.is_empty() {
                            None
                        } else {
                            Some(s.to_owned())
                        }
                    })
                    .or_else(|| c.get_date(&lk).map(|d| d.to_string()))
                    .or_else(|| {
                        let to = c
                            .get_str(&rtp)
                            .map(str::to_owned)
                            .or_else(|| c.get_date(&rtp).map(|d| d.to_string()))
                            .or_else(|| {
                                c.get_str("ca.f540nr.residency_to")
                                    .map(str::to_owned)
                                    .or_else(|| {
                                        c.get_date("ca.f540nr.residency_to").map(|d| d.to_string())
                                    })
                            })?;
                        (to != "2026-12-31" && to != "12/31/2026").then_some(to)
                    });
                raw.map_or(Value::Absent, Value::Text)
            },
        )?;
    }

    for person in ["taxpayer", "spouse"] {
        let key = format!("ca.schcanr.{person}.nonresident_state_during_part_year");
        let k = key.clone();
        node(
            g,
            &format!("ca.schcanr.p1.l6.nonres_state.{person}"),
            "State/country during nonresident period (Part I line 6)",
            "explicit nonresident_state_during_part_year",
            C_SCHCANR_P1,
            &[&key],
            move |c| {
                c.get_str(&k)
                    .filter(|s| !s.is_empty())
                    .map_or(Value::Absent, |s| Value::Text(s.into()))
            },
        )?;
    }

    node(
        g,
        "ca.schcanr.p1.l7.days_in_ca.taxpayer",
        "Taxpayer days spent in California (Part I line 7)",
        "ca.schcanr.taxpayer.days_in_ca or ca.f540nr.days_in_ca",
        C_SCHCANR_P1,
        &["ca.schcanr.taxpayer.days_in_ca", "ca.f540nr.days_in_ca"],
        |c| {
            c.get("ca.schcanr.taxpayer.days_in_ca")
                .as_integer()
                .or_else(|| c.get("ca.f540nr.days_in_ca").as_integer())
                .map_or(Value::Absent, |n| Value::Text(n.to_string()))
        },
    )?;
    node(
        g,
        "ca.schcanr.p1.l7.days_in_ca.spouse",
        "Spouse days spent in California (Part I line 7)",
        "ca.schcanr.spouse.days_in_ca or shared MFJ ca.f540nr.days_in_ca",
        C_SCHCANR_P1,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.schcanr.spouse.days_in_ca",
            "ca.f540nr.days_in_ca",
        ],
        |c| {
            c.get("ca.schcanr.spouse.days_in_ca")
                .as_integer()
                .or_else(|| {
                    (status(c) == FilingStatus::Mfj)
                        .then(|| c.get("ca.f540nr.days_in_ca").as_integer())
                        .flatten()
                })
                .map_or(Value::Absent, |n| Value::Text(n.to_string()))
        },
    )?;

    for person in ["taxpayer", "spouse"] {
        let p_key = format!("ca.schcanr.{person}.owned_ca_real_property");
        let p_key2 = format!("ca.schcanr.{person}.owned_ca_property");
        for (suffix, target) in [("yes", true), ("no", false)] {
            let pk = p_key.clone();
            let pk2 = p_key2.clone();
            node(
                g,
                &format!("ca.schcanr.p1.l8.owned_prop.{person}.{suffix}"),
                "Owned California real property (Part I line 8)",
                "checked from person or return owned_ca_real_property fact",
                C_SCHCANR_P1,
                &[
                    "ca.f540nr.required",
                    "ca.filing_status",
                    "us.filing_status",
                    &p_key,
                    &p_key2,
                    "ca.f540nr.spouse.owned_ca_property",
                    "ca.f540nr.owned_ca_real_property",
                    "ca.f540nr.owned_ca_property",
                ],
                move |c| {
                    if !c.get_bool("ca.f540nr.required") {
                        return Value::Bool(false);
                    }
                    let val = c
                        .get(&pk)
                        .as_bool()
                        .or_else(|| c.get(&pk2).as_bool())
                        .or_else(|| {
                            if person == "spouse" {
                                c.get("ca.f540nr.spouse.owned_ca_property").as_bool()
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            if person == "taxpayer" || status(c) == FilingStatus::Mfj {
                                c.get("ca.f540nr.owned_ca_real_property")
                                    .as_bool()
                                    .or_else(|| c.get("ca.f540nr.owned_ca_property").as_bool())
                            } else {
                                None
                            }
                        });
                    Value::Bool(val == Some(target))
                },
            )?;
        }
    }

    for person in ["taxpayer", "spouse"] {
        let p_key = format!("ca.schcanr.{person}.residency_status");
        for (suffix, want_nonres) in [("yes", true), ("no", false)] {
            let pk = p_key.clone();
            node(
                g,
                &format!("ca.schcanr.p1.l9.was_nonres_all_year.{person}.{suffix}"),
                "Nonresident entire year checkbox (Part I line 9)",
                "Yes for full-year nonresident, No for part-year resident",
                C_SCHCANR_P1,
                &[
                    "ca.f540nr.required",
                    "ca.filing_status",
                    "us.filing_status",
                    "ca.residency.status",
                    "ca.residency",
                    &p_key,
                ],
                move |c| {
                    if !c.get_bool("ca.f540nr.required") {
                        return Value::Bool(false);
                    }
                    let raw = c.get_str(&pk).or_else(|| {
                        if person == "taxpayer" || status(c) == FilingStatus::Mfj {
                            residency_status_str(c)
                        } else {
                            None
                        }
                    });
                    let matched = match raw {
                        Some("nonresident") => want_nonres,
                        Some("part_year" | "part_year_resident") => !want_nonres,
                        _ => false,
                    };
                    Value::Bool(matched)
                },
            )?;
        }
    }

    node(
        g,
        "ca.schcanr.p1.l2a.taxpayer",
        "Taxpayer domicile state (Part I line 2a)",
        "alias for ca.schcanr.p1.l1.domicile_state.taxpayer",
        C_SCHCANR_P1,
        &["ca.schcanr.p1.l1.domicile_state.taxpayer"],
        |c| c.get("ca.schcanr.p1.l1.domicile_state.taxpayer").clone(),
    )?;
    node(
        g,
        "ca.schcanr.p1.l2a.spouse",
        "Spouse domicile state (Part I line 2a)",
        "ca.f540nr.spouse.domicile_state or ca.schcanr.p1.l1.domicile_state.spouse",
        C_SCHCANR_P1,
        &[
            "ca.f540nr.spouse.domicile_state",
            "ca.schcanr.p1.l1.domicile_state.spouse",
        ],
        |c| {
            c.get_str("ca.f540nr.spouse.domicile_state")
                .filter(|s| !s.is_empty())
                .map_or_else(
                    || c.get("ca.schcanr.p1.l1.domicile_state.spouse").clone(),
                    |s| Value::Text(s.into()),
                )
        },
    )?;
    for (id, keys) in [
        (
            "ca.schcanr.p1.l3.state_taxpayer",
            &[
                "ca.f540nr.state_before_ca",
                "ca.schcanr.taxpayer.became_resident_state",
            ][..],
        ),
        (
            "ca.schcanr.p1.l3.state_spouse",
            &[
                "ca.f540nr.spouse.state_before_ca",
                "ca.schcanr.spouse.became_resident_state",
            ][..],
        ),
        (
            "ca.schcanr.p1.l4.state_taxpayer",
            &[
                "ca.f540nr.state_after_ca",
                "ca.schcanr.taxpayer.became_nonresident_state",
            ][..],
        ),
        (
            "ca.schcanr.p1.l4.state_spouse",
            &[
                "ca.f540nr.spouse.state_after_ca",
                "ca.schcanr.spouse.became_nonresident_state",
            ][..],
        ),
        (
            "ca.schcanr.p1.l5.taxpayer",
            &[
                "ca.f540nr.nonresident_full_year_state",
                "ca.schcanr.taxpayer.nonresident_entire_year_state",
                "ca.f540nr.domicile_state",
            ][..],
        ),
        (
            "ca.schcanr.p1.l5.spouse",
            &[
                "ca.f540nr.spouse.nonresident_full_year_state",
                "ca.schcanr.spouse.nonresident_entire_year_state",
                "ca.f540nr.spouse.domicile_state",
            ][..],
        ),
    ] {
        let owned_keys: Vec<String> = keys.iter().map(|s| (*s).to_owned()).collect();
        node(
            g,
            id,
            id,
            "Part I state code",
            C_SCHCANR_P1,
            keys,
            move |c| {
                owned_keys
                    .iter()
                    .find_map(|k| c.get_str(k).filter(|s| !s.is_empty()))
                    .map_or(Value::Absent, |s| Value::Text(s.into()))
            },
        )?;
    }
    node(
        g,
        "ca.schcanr.p1.l6.taxpayer",
        "Taxpayer days spent in California (integer)",
        "ca.schcanr.taxpayer.days_in_ca or ca.f540nr.days_in_ca",
        C_SCHCANR_P1,
        &["ca.schcanr.taxpayer.days_in_ca", "ca.f540nr.days_in_ca"],
        |c| {
            c.get("ca.schcanr.taxpayer.days_in_ca")
                .as_integer()
                .or_else(|| c.get("ca.f540nr.days_in_ca").as_integer())
                .map_or(Value::Absent, Value::Integer)
        },
    )?;
    node(
        g,
        "ca.schcanr.p1.l6.spouse",
        "Spouse days spent in California (integer)",
        "ca.f540nr.spouse.days_in_ca or ca.schcanr.spouse.days_in_ca or MFJ ca.f540nr.days_in_ca",
        C_SCHCANR_P1,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.f540nr.spouse.days_in_ca",
            "ca.schcanr.spouse.days_in_ca",
            "ca.f540nr.days_in_ca",
        ],
        |c| {
            c.get("ca.f540nr.spouse.days_in_ca")
                .as_integer()
                .or_else(|| c.get("ca.schcanr.spouse.days_in_ca").as_integer())
                .or_else(|| {
                    (status(c) == FilingStatus::Mfj)
                        .then(|| c.get("ca.f540nr.days_in_ca").as_integer())
                        .flatten()
                })
                .map_or(Value::Absent, Value::Integer)
        },
    )?;
    for (id, src) in [
        (
            "ca.schcanr.p1.l7.taxpayer",
            "ca.schcanr.p1.l8.owned_prop.taxpayer.yes",
        ),
        (
            "ca.schcanr.p1.l7.taxpayer_no",
            "ca.schcanr.p1.l8.owned_prop.taxpayer.no",
        ),
        (
            "ca.schcanr.p1.l7.spouse",
            "ca.schcanr.p1.l8.owned_prop.spouse.yes",
        ),
        (
            "ca.schcanr.p1.l7.spouse_no",
            "ca.schcanr.p1.l8.owned_prop.spouse.no",
        ),
    ] {
        let s = src.to_owned();
        node(
            g,
            id,
            id,
            "Part I owned property boolean",
            C_SCHCANR_P1,
            &[src],
            move |c| Value::Bool(c.get_bool(&s)),
        )?;
    }

    Ok(())
}

fn register_schedule_ca_nr_part2(g: &mut Graph) -> Result<(), GraphError> {
    for line in ["2a", "3a", "4a", "5a", "6a"] {
        transfer(
            g,
            &format!("ca.schcanr.l{line}"),
            &format!("us.f1040.l{line}"),
            C_SCHCANR_P2,
        )?;
    }
    transfer(g, "ca.schcanr.l1i.a", "us.f1040.l1i", C_SCHCANR_P2)?;

    for line in [
        "1a", "1b", "1c", "1d", "1e", "1f", "1g", "1h", "2b", "3b", "4b", "5b", "6b", "7a",
    ] {
        let us_line = format!("us.f1040.l{line}");
        let schca_b = format!("ca.schca.l{line}.b");
        let schca_c = format!("ca.schca.l{line}.c");
        let in_b = format!("ca.schcanr.l{line}.b_input");
        let in_c = format!("ca.schcanr.l{line}.c_input");

        match line {
            "1a" => {
                money(
                    g,
                    "ca.schcanr.l1a.a",
                    "Schedule CA (540NR) Line 1a Column A",
                    "us.f1040.l1a or sum of W-2 Box 1 wages",
                    C_SCHCANR_P2,
                    &["us.f1040.l1a", "us.w2.*.box1"],
                    |c| {
                        c.get("us.f1040.l1a")
                            .as_money()
                            .unwrap_or_else(|| c.sum_money("us.w2.*.box1"))
                    },
                )?;
            }
            "2b" => {
                money(
                    g,
                    "ca.schcanr.l2b.a",
                    "Schedule CA (540NR) Line 2b Column A",
                    "us.f1040.l2b or sum of 1099-INT Box 1",
                    C_SCHCANR_P2,
                    &["us.f1040.l2b", "us.1099-int.*.box1"],
                    |c| {
                        c.get("us.f1040.l2b")
                            .as_money()
                            .unwrap_or_else(|| c.sum_money("us.1099-int.*.box1"))
                    },
                )?;
            }
            "3b" => {
                money(
                    g,
                    "ca.schcanr.l3b.a",
                    "Schedule CA (540NR) Line 3b Column A",
                    "us.f1040.l3b or sum of 1099-DIV Box 1a",
                    C_SCHCANR_P2,
                    &["us.f1040.l3b", "us.1099-div.*.box1a"],
                    |c| {
                        c.get("us.f1040.l3b")
                            .as_money()
                            .unwrap_or_else(|| c.sum_money("us.1099-div.*.box1a"))
                    },
                )?;
            }
            "7a" => {
                money(
                    g,
                    "ca.schcanr.l7a.a",
                    "Schedule CA (540NR) Line 7 Column A",
                    "us.f1040.l7a or us.f1040.l7",
                    C_SCHCANR_P2,
                    &["us.f1040.l7a", "us.f1040.l7"],
                    |c| {
                        c.get("us.f1040.l7a")
                            .as_money()
                            .unwrap_or_else(|| c.get_money("us.f1040.l7"))
                    },
                )?;
            }
            _ => {
                transfer(g, &format!("ca.schcanr.l{line}.a"), &us_line, C_SCHCANR_P2)?;
            }
        }

        let has_schca_b = matches!(line, "2b" | "6b" | "7a");
        let has_schca_c = matches!(line, "1h" | "2b" | "3b" | "7a");
        if has_schca_b {
            sum(
                g,
                &format!("ca.schcanr.l{line}.b"),
                &format!("Schedule CA (540NR) Line {line} Column B"),
                C_SCHCANR_P2,
                &[&schca_b, &in_b],
            )?;
        } else {
            transfer(g, &format!("ca.schcanr.l{line}.b"), &in_b, C_SCHCANR_P2)?;
        }

        if has_schca_c {
            sum(
                g,
                &format!("ca.schcanr.l{line}.c"),
                &format!("Schedule CA (540NR) Line {line} Column C"),
                C_SCHCANR_P2,
                &[&schca_c, &in_c],
            )?;
        } else {
            transfer(g, &format!("ca.schcanr.l{line}.c"), &in_c, C_SCHCANR_P2)?;
        }

        let (ca, cb, cc) = (
            format!("ca.schcanr.l{line}.a"),
            format!("ca.schcanr.l{line}.b"),
            format!("ca.schcanr.l{line}.c"),
        );
        let (caa, cbb, ccc) = (ca.clone(), cb.clone(), cc.clone());
        money(
            g,
            &format!("ca.schcanr.l{line}.d"),
            &format!("Schedule CA (540NR) Line {line} Column D"),
            "col A - col B + col C",
            C_SCHCANR_P2,
            &[&ca, &cb, &cc],
            move |c| c.get_money(&caa) - c.get_money(&cbb) + c.get_money(&ccc),
        )?;
    }

    money(
        g,
        "ca.schcanr.l1a.e",
        "California W-2 wages (Schedule CA (540NR) Line 1a Column E)",
        "explicit ca_source, or sum of resident + nonresident CA wages, or CA W-2 Box 16 wages",
        C_SCHCANR_P2,
        &[
            "ca.schcanr.l1a.ca_source",
            "ca.w2.*.resident_wages",
            "ca.w2.*.nonresident_ca_wages",
            "us.w2.*.box16",
            "us.w2.*.box15",
        ],
        |c| {
            if let Some(explicit) = c.get("ca.schcanr.l1a.ca_source").as_money() {
                return explicit;
            }
            let res_nonres =
                c.sum_money("ca.w2.*.resident_wages") + c.sum_money("ca.w2.*.nonresident_ca_wages");
            if !res_nonres.is_zero()
                || !c.query("ca.w2.*.resident_wages").is_empty()
                || !c.query("ca.w2.*.nonresident_ca_wages").is_empty()
            {
                return res_nonres;
            }
            c.query("us.w2.*.box16")
                .iter()
                .map(|(id, v)| {
                    let state_id = id.replace(".box16", ".box15");
                    match c.get_str(&state_id) {
                        Some(st) if !st.is_empty() && !st.eq_ignore_ascii_case("CA") => Money::ZERO,
                        _ => v.as_money().unwrap_or(Money::ZERO),
                    }
                })
                .sum()
        },
    )?;

    for line in ["1b", "1c", "1d", "1e", "1f", "1g"] {
        transfer(
            g,
            &format!("ca.schcanr.l{line}.e"),
            &format!("ca.schcanr.l{line}.ca_source"),
            C_SCHCANR_P2,
        )?;
    }
    sum(
        g,
        "ca.schcanr.l1h.e",
        "Schedule CA (540NR) Line 1h Column E",
        C_SCHCANR_P2,
        &[
            "ca.schcanr.l1h.ca_source",
            "ca.hsa.employer_contribution_ca_source",
        ],
    )?;

    money(
        g,
        "ca.schcanr.l1z.a",
        "Schedule CA (540NR) Line 1z Column A",
        "us.f1040.l1z or sum of lines 1a through 1i Column A",
        C_SCHCANR_P2,
        &[
            "us.f1040.l1z",
            "ca.schcanr.l1a.a",
            "ca.schcanr.l1b.a",
            "ca.schcanr.l1c.a",
            "ca.schcanr.l1d.a",
            "ca.schcanr.l1e.a",
            "ca.schcanr.l1f.a",
            "ca.schcanr.l1g.a",
            "ca.schcanr.l1h.a",
            "ca.schcanr.l1i.a",
        ],
        |c| {
            c.get("us.f1040.l1z").as_money().unwrap_or_else(|| {
                ["1a", "1b", "1c", "1d", "1e", "1f", "1g", "1h", "1i"]
                    .iter()
                    .map(|l| c.get_money(&format!("ca.schcanr.l{l}.a")))
                    .sum()
            })
        },
    )?;
    for col in ["b", "c", "d", "e"] {
        let deps: Vec<String> = ["1a", "1b", "1c", "1d", "1e", "1f", "1g", "1h"]
            .iter()
            .map(|l| format!("ca.schcanr.l{l}.{col}"))
            .collect();
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schcanr.l1z.{col}"),
            &format!("Schedule CA (540NR) Line 1z Column {}", col.to_uppercase()),
            C_SCHCANR_P2,
            &dep_refs,
        )?;
    }

    money(
        g,
        "ca.schcanr.l2b.e",
        "California taxable interest (Schedule CA (540NR) Line 2b Column E)",
        "CA-source and CA-resident period taxable interest adjusted for US obligations and municipal interest",
        C_SCHCANR_P2,
        &[
            "ca.schcanr.l2b.ca_source",
            "ca.interest.resident_amount",
            "ca.interest.nonresident_ca_amount",
            "ca.interest.us_treasury_resident",
            "ca.interest.non_ca_muni_resident",
            "ca.hsa.interest_resident",
        ],
        |c| {
            c.get_money("ca.schcanr.l2b.ca_source")
                + c.get_money("ca.interest.resident_amount")
                + c.get_money("ca.interest.nonresident_ca_amount")
                - c.get_money("ca.interest.us_treasury_resident")
                + c.get_money("ca.interest.non_ca_muni_resident")
                + c.get_money("ca.hsa.interest_resident")
        },
    )?;
    sum(
        g,
        "ca.schcanr.l3b.e",
        "California ordinary dividends (Schedule CA (540NR) Line 3b Column E)",
        C_SCHCANR_P2,
        &[
            "ca.schcanr.l3b.ca_source",
            "ca.dividends.resident_amount",
            "ca.dividends.nonresident_ca_amount",
            "ca.hsa.dividends_resident",
        ],
    )?;
    sum(
        g,
        "ca.schcanr.l4b.e",
        "California IRA distributions (Schedule CA (540NR) Line 4b Column E)",
        C_SCHCANR_P2,
        &[
            "ca.schcanr.l4b.ca_source",
            "ca.ira_distributions.resident_taxable_amount",
        ],
    )?;
    sum(
        g,
        "ca.schcanr.l5b.e",
        "California pensions and annuities (Schedule CA (540NR) Line 5b Column E)",
        C_SCHCANR_P2,
        &[
            "ca.schcanr.l5b.ca_source",
            "ca.pensions.resident_taxable_amount",
        ],
    )?;
    money(
        g,
        "ca.schcanr.l6b.e",
        "California Social Security benefits (exempt under R&TC §17087)",
        "zero",
        C_SCHCANR_P2,
        &[],
        |_| Money::ZERO,
    )?;
    sum(
        g,
        "ca.schcanr.l7a.e",
        "California capital gain or (loss) (Schedule CA (540NR) Line 7 Column E)",
        C_SCHCANR_P2,
        &[
            "ca.schcanr.l7.ca_source",
            "ca.schcanr.l7a.ca_source",
            "ca.capital_gains.resident_amount",
            "ca.capital_gains.nonresident_ca_amount",
        ],
    )?;
    for col in ["a", "b", "c", "d", "e"] {
        transfer(
            g,
            &format!("ca.schcanr.l7.{col}"),
            &format!("ca.schcanr.l7a.{col}"),
            C_SCHCANR_P2,
        )?;
    }

    let section_b_lines: Vec<String> = ["1", "2a", "3", "4", "5", "6", "7"]
        .into_iter()
        .map(str::to_owned)
        .chain("abcdefghijklmnopqrstuvz".chars().map(|l| format!("8{l}")))
        .collect();

    for line in &section_b_lines {
        transfer(
            g,
            &format!("ca.schcanr.s1.l{line}.a"),
            &format!("us.sch1.l{line}"),
            C_SCHCANR_P2,
        )?;
        let schca_b = format!("ca.schca.s1.l{line}.b");
        let schca_c = format!("ca.schca.s1.l{line}.c");
        let in_b = format!("ca.schcanr.s1.l{line}.b_input");
        let in_c = format!("ca.schcanr.s1.l{line}.c_input");

        if matches!(line.as_str(), "1" | "5" | "7" | "8f") {
            sum(
                g,
                &format!("ca.schcanr.s1.l{line}.b"),
                &format!("Schedule CA (540NR) Section B Line {line} Column B"),
                C_SCHCANR_P2,
                &[&schca_b, &in_b],
            )?;
        } else {
            transfer(g, &format!("ca.schcanr.s1.l{line}.b"), &in_b, C_SCHCANR_P2)?;
        }

        if matches!(line.as_str(), "2a" | "5") {
            sum(
                g,
                &format!("ca.schcanr.s1.l{line}.c"),
                &format!("Schedule CA (540NR) Section B Line {line} Column C"),
                C_SCHCANR_P2,
                &[&schca_c, &in_c],
            )?;
        } else {
            transfer(g, &format!("ca.schcanr.s1.l{line}.c"), &in_c, C_SCHCANR_P2)?;
        }

        let (ca, cb, cc) = (
            format!("ca.schcanr.s1.l{line}.a"),
            format!("ca.schcanr.s1.l{line}.b"),
            format!("ca.schcanr.s1.l{line}.c"),
        );
        let (caa, cbb, ccc) = (ca.clone(), cb.clone(), cc.clone());
        money(
            g,
            &format!("ca.schcanr.s1.l{line}.d"),
            &format!("Schedule CA (540NR) Section B Line {line} Column D"),
            "col A - col B + col C",
            C_SCHCANR_P2,
            &[&ca, &cb, &cc],
            move |c| c.get_money(&caa) - c.get_money(&cbb) + c.get_money(&ccc),
        )?;

        match line.as_str() {
            "2a" => {
                sum(
                    g,
                    "ca.schcanr.s1.l2a.e",
                    "Schedule CA (540NR) Section B Line 2a Column E",
                    C_SCHCANR_P2,
                    &[
                        "ca.schcanr.s1.l2a.ca_source",
                        "ca.alimony_received.resident_amount",
                        "ca.alimony_received.pre_2019_nonresident_ca_source",
                    ],
                )?;
            }
            "3" => {
                sum(
                    g,
                    "ca.schcanr.s1.l3.e",
                    "Schedule CA (540NR) Section B Line 3 Column E",
                    C_SCHCANR_P2,
                    &[
                        "ca.schcanr.s1.l3.ca_source",
                        "ca.business.resident_net_income",
                        "ca.business.nonresident_ca_net_income",
                    ],
                )?;
            }
            "5" => {
                sum(
                    g,
                    "ca.schcanr.s1.l5.e",
                    "Schedule CA (540NR) Section B Line 5 Column E",
                    C_SCHCANR_P2,
                    &[
                        "ca.schcanr.s1.l5.ca_source",
                        "ca.rental.resident_net_income",
                        "ca.rental.nonresident_ca_net_income",
                    ],
                )?;
            }
            _ => {
                transfer(
                    g,
                    &format!("ca.schcanr.s1.l{line}.e"),
                    &format!("ca.schcanr.s1.l{line}.ca_source"),
                    C_SCHCANR_P2,
                )?;
            }
        }
    }

    let l8_lines: Vec<String> = "abcdefghijklmnopqrstuvz"
        .chars()
        .map(|l| format!("8{l}"))
        .collect();
    money(
        g,
        "ca.schcanr.s1.l9a.a",
        "Schedule CA (540NR) Section B Line 9a Column A",
        "us.sch1.l9 or sum of lines 8a..8z Column A",
        C_SCHCANR_P2,
        &[
            "us.sch1.l9",
            "ca.schcanr.s1.l8a.a",
            "ca.schcanr.s1.l8b.a",
            "ca.schcanr.s1.l8c.a",
            "ca.schcanr.s1.l8d.a",
            "ca.schcanr.s1.l8e.a",
            "ca.schcanr.s1.l8f.a",
            "ca.schcanr.s1.l8g.a",
            "ca.schcanr.s1.l8h.a",
            "ca.schcanr.s1.l8i.a",
            "ca.schcanr.s1.l8j.a",
            "ca.schcanr.s1.l8k.a",
            "ca.schcanr.s1.l8l.a",
            "ca.schcanr.s1.l8m.a",
            "ca.schcanr.s1.l8n.a",
            "ca.schcanr.s1.l8o.a",
            "ca.schcanr.s1.l8p.a",
            "ca.schcanr.s1.l8q.a",
            "ca.schcanr.s1.l8r.a",
            "ca.schcanr.s1.l8s.a",
            "ca.schcanr.s1.l8t.a",
            "ca.schcanr.s1.l8u.a",
            "ca.schcanr.s1.l8v.a",
            "ca.schcanr.s1.l8z.a",
        ],
        |c| {
            c.get("us.sch1.l9").as_money().unwrap_or_else(|| {
                "abcdefghijklmnopqrstuvz"
                    .chars()
                    .map(|ch| c.get_money(&format!("ca.schcanr.s1.l8{ch}.a")))
                    .sum()
            })
        },
    )?;
    for col in ["b", "c", "d", "e"] {
        let deps: Vec<String> = l8_lines
            .iter()
            .map(|l| format!("ca.schcanr.s1.l{l}.{col}"))
            .collect();
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schcanr.s1.l9a.{col}"),
            &format!("Schedule CA (540NR) Section B Line 9a Column {col}"),
            C_SCHCANR_P2,
            &dep_refs,
        )?;
    }

    for sub in ["9b1", "9b2", "9b3"] {
        transfer(
            g,
            &format!("ca.schcanr.s1.l{sub}.b"),
            &format!("ca.schcanr.s1.l{sub}.b_input"),
            C_SCHCANR_P2,
        )?;
    }
    transfer(
        g,
        "ca.schcanr.s1.l9b4.d",
        "ca.schcanr.s1.l9b4.d_input",
        C_SCHCANR_P2,
    )?;
    transfer(
        g,
        "ca.schcanr.s1.l9b4.e",
        "ca.schcanr.s1.l9b4.ca_source",
        C_SCHCANR_P2,
    )?;

    for col in ["a", "b", "c", "d", "e"] {
        let mut deps: Vec<String> = ["1z", "2b", "3b", "4b", "5b", "6b", "7a"]
            .iter()
            .map(|l| format!("ca.schcanr.l{l}.{col}"))
            .chain(
                ["1", "2a", "3", "4", "5", "6", "7", "9a"]
                    .iter()
                    .map(|l| format!("ca.schcanr.s1.l{l}.{col}")),
            )
            .collect();
        if matches!(col, "d" | "e") {
            deps.push(format!("ca.schcanr.s1.l9b4.{col}"));
        }
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schcanr.s1.l10.{col}"),
            &format!(
                "Schedule CA (540NR) Line 10 Total Income Column {}",
                col.to_uppercase()
            ),
            C_SCHCANR_P2,
            &dep_refs,
        )?;
    }

    let section_c_lines: Vec<String> = (11..=21)
        .map(|n| {
            if n == 19 {
                "19a".to_owned()
            } else {
                n.to_string()
            }
        })
        .chain("abcdefghijkz".chars().map(|l| format!("24{l}")))
        .collect();

    for line in &section_c_lines {
        transfer(
            g,
            &format!("ca.schcanr.s1.l{line}.a"),
            &format!("us.sch1.l{line}"),
            C_SCHCANR_P2,
        )?;
        let schca_b = format!("ca.schca.s1.l{line}.b");
        let schca_c = format!("ca.schca.s1.l{line}.c");
        let in_b = format!("ca.schcanr.s1.l{line}.b_input");
        let in_c = format!("ca.schcanr.s1.l{line}.c_input");

        if matches!(line.as_str(), "11" | "13") {
            sum(
                g,
                &format!("ca.schcanr.s1.l{line}.b"),
                &format!("Schedule CA (540NR) Section C Line {line} Column B"),
                C_SCHCANR_P2,
                &[&schca_b, &in_b],
            )?;
        } else {
            transfer(g, &format!("ca.schcanr.s1.l{line}.b"), &in_b, C_SCHCANR_P2)?;
        }

        if line == "19a" {
            sum(
                g,
                "ca.schcanr.s1.l19a.c",
                "Schedule CA (540NR) Section C Line 19a Column C",
                C_SCHCANR_P2,
                &[&schca_c, &in_c],
            )?;
        } else {
            transfer(g, &format!("ca.schcanr.s1.l{line}.c"), &in_c, C_SCHCANR_P2)?;
        }

        let (ca, cb, cc) = (
            format!("ca.schcanr.s1.l{line}.a"),
            format!("ca.schcanr.s1.l{line}.b"),
            format!("ca.schcanr.s1.l{line}.c"),
        );
        let (caa, cbb, ccc) = (ca.clone(), cb.clone(), cc.clone());
        money(
            g,
            &format!("ca.schcanr.s1.l{line}.d"),
            &format!("Schedule CA (540NR) Section C Line {line} Column D"),
            "col A - col B + col C",
            C_SCHCANR_P2,
            &[&ca, &cb, &cc],
            move |c| c.get_money(&caa) - c.get_money(&cbb) + c.get_money(&ccc),
        )?;

        let named_ca = match line.as_str() {
            "11" => Some("ca.adjustments.educator_expenses_ca"),
            "14" => Some("ca.adjustments.moving_expenses_ca"),
            "15" => Some("ca.adjustments.se_tax_deduction_ca"),
            "16" => Some("ca.adjustments.se_retirement_ca"),
            "17" => Some("ca.adjustments.se_health_insurance_ca"),
            "18" => Some("ca.adjustments.early_withdrawal_penalty_ca"),
            "19a" => Some("ca.adjustments.alimony_paid_ca"),
            "20" => Some("ca.adjustments.ira_deduction_ca"),
            "21" => Some("ca.adjustments.student_loan_interest_ca"),
            _ => None,
        };
        let ca_src = format!("ca.schcanr.s1.l{line}.ca_source");
        if let Some(named) = named_ca {
            sum(
                g,
                &format!("ca.schcanr.s1.l{line}.e"),
                &format!("Schedule CA (540NR) Section C Line {line} Column E"),
                C_SCHCANR_P2,
                &[&ca_src, named],
            )?;
        } else {
            transfer(
                g,
                &format!("ca.schcanr.s1.l{line}.e"),
                &ca_src,
                C_SCHCANR_P2,
            )?;
        }
    }

    transfer(
        g,
        "ca.schcanr.s1.l23.b",
        "ca.schcanr.s1.l23.b_input",
        C_SCHCANR_P2,
    )?;
    transfer(
        g,
        "ca.schcanr.s1.l23.c",
        "ca.schcanr.s1.l23.c_input",
        C_SCHCANR_P2,
    )?;

    money(
        g,
        "ca.schcanr.s1.l25.a",
        "Schedule CA (540NR) Section C Line 25 Column A",
        "us.sch1.l25 or sum of lines 24a..24z Column A",
        C_SCHCANR_P2,
        &[
            "us.sch1.l25",
            "ca.schcanr.s1.l24a.a",
            "ca.schcanr.s1.l24b.a",
            "ca.schcanr.s1.l24c.a",
            "ca.schcanr.s1.l24d.a",
            "ca.schcanr.s1.l24e.a",
            "ca.schcanr.s1.l24f.a",
            "ca.schcanr.s1.l24g.a",
            "ca.schcanr.s1.l24h.a",
            "ca.schcanr.s1.l24i.a",
            "ca.schcanr.s1.l24j.a",
            "ca.schcanr.s1.l24k.a",
            "ca.schcanr.s1.l24z.a",
        ],
        |c| {
            c.get("us.sch1.l25").as_money().unwrap_or_else(|| {
                "abcdefghijkz"
                    .chars()
                    .map(|ch| c.get_money(&format!("ca.schcanr.s1.l24{ch}.a")))
                    .sum()
            })
        },
    )?;
    for col in ["b", "c", "d", "e"] {
        let deps: Vec<String> = "abcdefghijkz"
            .chars()
            .map(|ch| format!("ca.schcanr.s1.l24{ch}.{col}"))
            .collect();
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schcanr.s1.l25.{col}"),
            &format!("Schedule CA (540NR) Section C Line 25 Column {col}"),
            C_SCHCANR_P2,
            &dep_refs,
        )?;
    }

    for col in ["a", "b", "c", "d", "e"] {
        let mut deps: Vec<String> = (11..=21)
            .map(|n| {
                if n == 19 {
                    format!("ca.schcanr.s1.l19a.{col}")
                } else {
                    format!("ca.schcanr.s1.l{n}.{col}")
                }
            })
            .collect();
        if matches!(col, "b" | "c") {
            deps.push(format!("ca.schcanr.s1.l23.{col}"));
        }
        deps.push(format!("ca.schcanr.s1.l25.{col}"));
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schcanr.s1.l26.{col}"),
            &format!(
                "Schedule CA (540NR) Line 26 Total Adjustments Column {}",
                col.to_uppercase()
            ),
            C_SCHCANR_P2,
            &dep_refs,
        )?;
    }

    money(
        g,
        "ca.schcanr.s1.l27.a",
        "Schedule CA (540NR) Line 27 Column A (Federal AGI)",
        "us.f1040.l11b if present, otherwise line 10 col A - line 26 col A",
        C_SCHCANR_P2,
        &[
            "us.f1040.l11b",
            "ca.schcanr.s1.l10.a",
            "ca.schcanr.s1.l26.a",
        ],
        |c| {
            let computed = c.get_money("ca.schcanr.s1.l10.a") - c.get_money("ca.schcanr.s1.l26.a");
            if !computed.is_zero() {
                computed
            } else {
                c.get_money("us.f1040.l11b")
            }
        },
    )?;
    for col in ["b", "c", "e"] {
        let (l10, l26) = (
            format!("ca.schcanr.s1.l10.{col}"),
            format!("ca.schcanr.s1.l26.{col}"),
        );
        let (a, b) = (l10.clone(), l26.clone());
        money(
            g,
            &format!("ca.schcanr.s1.l27.{col}"),
            &format!("Schedule CA (540NR) Line 27 Column {}", col.to_uppercase()),
            "line 10 - line 26",
            C_SCHCANR_P2,
            &[&l10, &l26],
            move |c| c.get_money(&a) - c.get_money(&b),
        )?;
    }
    money(
        g,
        "ca.schcanr.s1.l27.d",
        "Schedule CA (540NR) Line 27 Column D (Total AGI under California law)",
        "line 27 col A - line 27 col B + line 27 col C",
        C_SCHCANR_P2,
        &[
            "ca.schcanr.s1.l27.a",
            "ca.schcanr.s1.l27.b",
            "ca.schcanr.s1.l27.c",
        ],
        |c| {
            c.get_money("ca.schcanr.s1.l27.a") - c.get_money("ca.schcanr.s1.l27.b")
                + c.get_money("ca.schcanr.s1.l27.c")
        },
    )?;

    Ok(())
}

fn register_schedule_ca_nr_part3(g: &mut Graph) -> Result<(), GraphError> {
    for (n, upstream) in [
        ("1", "us.scha.l1"),
        ("4", "us.scha.l4"),
        ("5a", "us.scha.l5a"),
        ("5b", "us.scha.l5b"),
        ("5c", "us.scha.l5c"),
        ("5e", "us.scha.l5e"),
        ("6", "us.scha.l6"),
        ("8a", "us.scha.l8a"),
        ("8b", "us.scha.l8b"),
        ("8c", "us.scha.l8c"),
        ("9", "us.scha.l9"),
        ("15", "ca.schca.s2.l15.a"),
        ("16", "ca.schca.s2.l16.a"),
    ] {
        transfer(g, &format!("ca.schcanr.s2.l{n}.a"), upstream, C_SCHCANR_P3)?;
    }
    money(
        g,
        "ca.schcanr.s2.l8e.a",
        "Federal mortgage interest (Schedule CA (540NR) Part III Line 8e Column A)",
        "us.scha.l8e, or us.scha.l8a + us.scha.l8b + us.scha.l8c, or us.scha.l10",
        C_SCHCANR_P3,
        &[
            "us.scha.l8e",
            "us.scha.l8a",
            "us.scha.l8b",
            "us.scha.l8c",
            "us.scha.l10",
        ],
        |c| {
            c.get("us.scha.l8e")
                .as_money()
                .or_else(|| {
                    let s = c.get_money("us.scha.l8a")
                        + c.get_money("us.scha.l8b")
                        + c.get_money("us.scha.l8c");
                    (!s.is_zero()).then_some(s)
                })
                .unwrap_or_else(|| c.get_money("us.scha.l10"))
        },
    )?;
    transfer(g, "ca.schcanr.s2.l8.a", "ca.schcanr.s2.l8e.a", C_SCHCANR_P3)?;

    transfer(g, "ca.schcanr.s2.l2.a", "ca.schcanr.s1.l27.a", C_SCHCANR_P3)?;
    money(
        g,
        "ca.schcanr.s2.l3.a",
        "7.5% of Federal AGI (Schedule CA (540NR) Part III Line 3)",
        "line 2 * 7.5%",
        C_SCHCANR_P3,
        &["ca.schcanr.s2.l2.a"],
        |c| {
            c.get_money("ca.schcanr.s2.l2.a")
                .non_negative()
                .mul_rate(Rate::new(75, 1000))
        },
    )?;

    transfer(g, "ca.schcanr.s2.l4", "ca.schca.s2.l4", C_SCHCANR_P3)?;
    transfer(g, "ca.schcanr.s2.l4.c", "ca.schca.s2.l4.c", C_SCHCANR_P3)?;

    transfer(g, "ca.schcanr.s2.l5a.b", "us.scha.l5a", C_SCHCANR_P3)?;
    transfer(
        g,
        "ca.schcanr.s2.l5c.b",
        "ca.schcanr.s2.l5c.b_input",
        C_SCHCANR_P3,
    )?;
    transfer(g, "ca.schcanr.s2.l6.b", "ca.schca.s2.l6.b", C_SCHCANR_P3)?;
    transfer(g, "ca.schcanr.s2.l6.c", "ca.schca.s2.l6.c", C_SCHCANR_P3)?;
    transfer(g, "ca.schcanr.s2.l7", "ca.schca.s2.l7", C_SCHCANR_P3)?;
    transfer(g, "ca.schcanr.s2.l7.b", "ca.schca.s2.l7.b", C_SCHCANR_P3)?;
    transfer(g, "ca.schcanr.s2.l7.c", "ca.schca.s2.l7.c", C_SCHCANR_P3)?;
    transfer(g, "ca.schcanr.s2.l10", "ca.schca.s2.l10", C_SCHCANR_P3)?;

    for line in ["l11", "l12", "l13", "l14"] {
        for col in ["a", "b", "c"] {
            transfer(
                g,
                &format!("ca.schcanr.s2.{line}.{col}"),
                &format!("ca.schca.s2.{line}.{col}"),
                C_SCHCANR_P3,
            )?;
        }
    }
    transfer(g, "ca.schcanr.s2.l14", "ca.schca.s2.l14", C_SCHCANR_P3)?;
    transfer(g, "ca.schcanr.s2.l15", "ca.schca.s2.l15", C_SCHCANR_P3)?;
    transfer(g, "ca.schcanr.s2.l16", "ca.schca.s2.l16", C_SCHCANR_P3)?;

    sum(
        g,
        "ca.schcanr.s2.l17.a",
        "Total federal itemized deductions (Schedule CA (540NR) Part III Line 17 Column A)",
        C_SCHCANR_P3,
        &["ca.schca.s2.l17.a"],
    )?;
    sum(
        g,
        "ca.schcanr.s2.l17.b",
        "Total itemized deduction subtractions (Schedule CA (540NR) Part III Line 17 Column B)",
        C_SCHCANR_P3,
        &["ca.schca.s2.l17.b"],
    )?;
    sum(
        g,
        "ca.schcanr.s2.l17.c",
        "Total itemized deduction additions (Schedule CA (540NR) Part III Line 17 Column C)",
        C_SCHCANR_P3,
        &["ca.schca.s2.l17.c"],
    )?;

    sum(
        g,
        "ca.schcanr.s2.l18",
        "Adjusted itemized deductions (Schedule CA (540NR) Part III Line 18)",
        C_SCHCANR_P3,
        &[
            "ca.schcanr.s2.l4",
            "ca.schcanr.s2.l7",
            "ca.schcanr.s2.l10",
            "ca.schcanr.s2.l14",
            "ca.schcanr.s2.l15",
            "ca.schcanr.s2.l16",
        ],
    )?;
    for n in [19, 20, 21, 22] {
        transfer(
            g,
            &format!("ca.schcanr.s2.l{n}"),
            &format!("ca.schca.s2.l{n}"),
            C_SCHCANR_P3,
        )?;
    }
    transfer(g, "ca.schcanr.s2.l23", "ca.schcanr.s1.l27.a", C_SCHCANR_P3)?;
    money(
        g,
        "ca.schcanr.s2.l24",
        "2% of federal AGI floor (Schedule CA (540NR) Part III Line 24)",
        "line 23 * 2%",
        C_SCHCANR_P3,
        &["ca.schcanr.s2.l23"],
        |c| {
            c.get_money("ca.schcanr.s2.l23")
                .non_negative()
                .mul_rate_dollars(Rate::new(2, 100))
        },
    )?;
    difference(
        g,
        "ca.schcanr.s2.l25",
        "Allowed miscellaneous itemized deductions (Schedule CA (540NR) Part III Line 25)",
        C_SCHCANR_P3,
        "ca.schcanr.s2.l22",
        "ca.schcanr.s2.l24",
    )?;
    sum(
        g,
        "ca.schcanr.s2.l26",
        "Total itemized deductions (Schedule CA (540NR) Part III Line 26)",
        C_SCHCANR_P3,
        &["ca.schcanr.s2.l18", "ca.schcanr.s2.l25"],
    )?;
    transfer(g, "ca.schcanr.s2.l27", "ca.schca.s2.l27", C_SCHCANR_P3)?;
    sum(
        g,
        "ca.schcanr.s2.l28",
        "Itemized deductions before AGI limitation (Schedule CA (540NR) Part III Line 28)",
        C_SCHCANR_P3,
        &["ca.schcanr.s2.l26", "ca.schcanr.s2.l27"],
    )?;
    money(
        g,
        "ca.schcanr.s2.l29",
        "California itemized deductions (Schedule CA (540NR) Part III Line 29)",
        "line 28 when federal AGI <= TY2025 limitation floor; Unsupported above floor pending 2026 FTB thresholds",
        &Params::load().itemized_deductions_limitation.source,
        &[
            "ca.f540nr.required",
            "ca.schcanr.s2.l28",
            "ca.schcanr.s1.l27.a",
            "ca.filing_status",
            "us.filing_status",
        ],
        |c| {
            let p = &Params::load().itemized_deductions_limitation;
            let total = c.get_money("ca.schcanr.s2.l28");
            let l27a = c.get_money("ca.schcanr.s1.l27.a");
            let floor = *p.phaseout_floor_2025.get(status(c));
            if c.get_bool("ca.f540nr.required") && total > Money::ZERO && l27a > floor {
                c.emit_unsupported(
                    "2026 California itemized deduction limitation thresholds are not yet published (above conservative TY2025 floor)",
                    vec!["ca.schcanr.s2.l29".into(), "ca.f540nr.l13".into()],
                    Some(p.source.clone()),
                );
            }
            total
        },
    )?;
    money(
        g,
        "ca.schcanr.s2.l30",
        "Larger of California itemized deductions or standard deduction (Schedule CA (540NR) Part III Line 30)",
        "max(line 29, standard deduction); MFS spouse itemizes forces line 29",
        C_SCHCANR_P3,
        &[
            "ca.schcanr.s2.l29",
            "ca.standard_deduction",
            "ca.spouse.itemizes",
            "ca.filing_status",
            "us.filing_status",
        ],
        |c| {
            if status(c) == FilingStatus::Mfs && c.get_bool("ca.spouse.itemizes") {
                c.get_money("ca.schcanr.s2.l29")
            } else {
                c.get_money("ca.schcanr.s2.l29")
                    .max(c.get_money("ca.standard_deduction"))
            }
        },
    )?;

    Ok(())
}

fn register_schedule_ca_nr_part4(g: &mut Graph) -> Result<(), GraphError> {
    transfer(g, "ca.schcanr.l1", "ca.schcanr.s1.l27.e", C_SCHCANR_P4)?;
    transfer(g, "ca.schcanr.l2", "ca.schcanr.s2.l30", C_SCHCANR_P4)?;
    node(
        g,
        "ca.schcanr.l3",
        "Deduction percentage (Schedule CA (540NR) Part IV Line 3)",
        "min(1.0000, round_4(ca.schcanr.l1 / ca.schcanr.s1.l27.d)) when both > 0, else 0.0000",
        C_SCHCANR_P4,
        &["ca.schcanr.l1", "ca.schcanr.s1.l27.d"],
        |c| {
            let ca_agi = c.get_money("ca.schcanr.l1");
            let total_agi = c.get_money("ca.schcanr.s1.l27.d");
            let rate = if ca_agi <= Money::ZERO || total_agi <= Money::ZERO {
                Rate::ZERO
            } else {
                round_4_half_even(ca_agi.cents(), total_agi.cents()).clamp_unit()
            };
            Value::Rate(rate)
        },
    )?;
    node(
        g,
        "ca.schcanr.l3.int",
        "Deduction percentage integer digit",
        "integer digit of ca.schcanr.l3",
        C_SCHCANR_P4,
        &["ca.schcanr.l3"],
        |c| {
            let r = c.get_rate("ca.schcanr.l3").unwrap_or(Rate::ZERO);
            Value::Text(rate_4_parts(r).0)
        },
    )?;
    node(
        g,
        "ca.schcanr.l3.dec",
        "Deduction percentage 4 decimal digits",
        "4 decimal digits of ca.schcanr.l3",
        C_SCHCANR_P4,
        &["ca.schcanr.l3"],
        |c| {
            let r = c.get_rate("ca.schcanr.l3").unwrap_or(Rate::ZERO);
            Value::Text(rate_4_parts(r).1)
        },
    )?;
    money(
        g,
        "ca.schcanr.l4",
        "California prorated deductions (Schedule CA (540NR) Part IV Line 4)",
        "round_dollars(ca.schcanr.l2 * ca.schcanr.l3)",
        C_SCHCANR_P4,
        &["ca.schcanr.l2", "ca.schcanr.l3"],
        |c| {
            let ded = c.get_money("ca.schcanr.l2");
            let rate = c.get_rate("ca.schcanr.l3").unwrap_or(Rate::ZERO);
            ded.mul_rate_dollars(rate)
        },
    )?;
    difference(
        g,
        "ca.schcanr.l5",
        "California taxable income (Schedule CA (540NR) Part IV Line 5)",
        C_SCHCANR_P4,
        "ca.schcanr.l1",
        "ca.schcanr.l4",
    )?;

    Ok(())
}

fn register_form_540nr(g: &mut Graph) -> Result<(), GraphError> {
    for (n, suffix, selected) in [
        (1, "single", FilingStatus::Single),
        (2, "joint", FilingStatus::Mfj),
        (3, "separate", FilingStatus::Mfs),
        (4, "hoh", FilingStatus::Hoh),
        (5, "survivor", FilingStatus::Qss),
    ] {
        node(
            g,
            &format!("ca.f540nr.l{n}"),
            "Form 540NR filing status",
            "checked for the active California filing status",
            C_F540NR,
            STATUS,
            move |c| Value::Bool(status(c) == selected),
        )?;
        node(
            g,
            &format!("ca.f540nr.l{n}.{suffix}"),
            "Form 540NR filing status checkbox",
            "checked for the active California filing status",
            C_F540NR,
            STATUS,
            move |c| Value::Bool(status(c) == selected),
        )?;
    }

    node(
        g,
        "ca.f540nr.l6",
        "Can be claimed as a dependent (Form 540NR Line 6)",
        "same as ca.f540.l6",
        C_F540NR_EXEMPT,
        &["ca.f540.l6"],
        |c| Value::Bool(c.get_bool("ca.f540.l6")),
    )?;

    for n in [7, 8, 9, 10] {
        let src_count = format!("ca.f540.l{n}.count");
        let sc = src_count.clone();
        node(
            g,
            &format!("ca.f540nr.l{n}.count"),
            "Form 540NR exemption count",
            "transferred from Form 540 exemption count",
            C_F540NR_EXEMPT,
            &[&src_count],
            move |c| Value::Integer(c.get_integer(&sc)),
        )?;
        transfer(
            g,
            &format!("ca.f540nr.l{n}"),
            &format!("ca.f540.l{n}"),
            C_F540NR_EXEMPT,
        )?;
    }
    transfer(g, "ca.f540nr.l11", "ca.f540.l11", C_F540NR_EXEMPT)?;

    transfer(g, "ca.f540nr.l12", "ca.schcanr.l1a.e", C_F540NR)?;
    transfer(g, "ca.f540nr.l13", "ca.schcanr.s1.l27.a", C_F540NR)?;
    money(
        g,
        "ca.f540nr.l14",
        "California subtractions (Form 540NR Line 14)",
        "positive column B plus negative column C on Schedule CA (540NR) line 27",
        C_F540NR,
        &["ca.schcanr.s1.l27.b", "ca.schcanr.s1.l27.c"],
        |c| {
            c.get_money("ca.schcanr.s1.l27.b").non_negative()
                + (-c.get_money("ca.schcanr.s1.l27.c")).non_negative()
        },
    )?;
    money(
        g,
        "ca.f540nr.l15",
        "Federal AGI less California subtractions (Form 540NR Line 15)",
        "line 13 - line 14",
        C_F540NR,
        &["ca.f540nr.l13", "ca.f540nr.l14"],
        |c| c.get_money("ca.f540nr.l13") - c.get_money("ca.f540nr.l14"),
    )?;
    money(
        g,
        "ca.f540nr.l16",
        "California additions (Form 540NR Line 16)",
        "positive column C plus negative column B on Schedule CA (540NR) line 27",
        C_F540NR,
        &["ca.schcanr.s1.l27.b", "ca.schcanr.s1.l27.c"],
        |c| {
            c.get_money("ca.schcanr.s1.l27.c").non_negative()
                + (-c.get_money("ca.schcanr.s1.l27.b")).non_negative()
        },
    )?;
    transfer(g, "ca.f540nr.l17", "ca.schcanr.s1.l27.d", C_F540NR)?;
    transfer(g, "ca.f540nr.l18", "ca.schcanr.s2.l30", C_F540NR)?;
    difference(
        g,
        "ca.f540nr.l19",
        "Total taxable income (Form 540NR Line 19)",
        C_F540NR,
        "ca.f540nr.l17",
        "ca.f540nr.l18",
    )?;

    money(
        g,
        "ca.f540nr.l31",
        "Tax on total taxable income (Form 540NR Line 31)",
        "2026 Tax Rate Schedules X/Y/Z",
        C_F540NR_PRORATE,
        &["ca.f540nr.l19", "ca.filing_status", "us.filing_status"],
        |c| crate::california_tax(status(c), c.get_money("ca.f540nr.l19")),
    )?;
    node(
        g,
        "ca.f540nr.l31.tax_table",
        "Line 31 Tax Table checkbox",
        "checked when 0 < line 19 <= $100,000",
        C_F540NR_PRORATE,
        &["ca.f540nr.l19"],
        |c| {
            let ti = c.get_money("ca.f540nr.l19");
            Value::Bool(ti > Money::ZERO && ti <= Params::load().tax_table.use_table_below)
        },
    )?;
    node(
        g,
        "ca.f540nr.l31.tax_rate_schedule",
        "Line 31 Tax Rate Schedule checkbox",
        "checked when line 19 > $100,000",
        C_F540NR_PRORATE,
        &["ca.f540nr.l19"],
        |c| Value::Bool(c.get_money("ca.f540nr.l19") > Params::load().tax_table.use_table_below),
    )?;
    for sub in ["ftb3800", "ftb3803"] {
        node(
            g,
            &format!("ca.f540nr.l31.{sub}"),
            "Line 31 child tax form checkbox",
            "false in supported core",
            C_F540NR_PRORATE,
            &[],
            |_| Value::Bool(false),
        )?;
    }

    transfer(g, "ca.f540nr.l32", "ca.schcanr.s1.l27.e", C_F540NR_PRORATE)?;
    transfer(g, "ca.f540nr.l35", "ca.schcanr.l5", C_F540NR_PRORATE)?;

    node(
        g,
        "ca.f540nr.l36",
        "California tax rate (Form 540NR Line 36)",
        "round_4(ca.f540nr.l31 / ca.f540nr.l19) when both > 0, else 0.0000",
        C_F540NR_PRORATE,
        &["ca.f540nr.l31", "ca.f540nr.l19"],
        |c| {
            let l31 = c.get_money("ca.f540nr.l31");
            let l19 = c.get_money("ca.f540nr.l19");
            let rate = if l31 <= Money::ZERO || l19 <= Money::ZERO {
                Rate::ZERO
            } else {
                round_4_half_even(l31.cents(), l19.cents())
            };
            Value::Rate(rate)
        },
    )?;
    node(
        g,
        "ca.f540nr.l36.int",
        "CA tax rate integer digit",
        "integer digit of ca.f540nr.l36",
        C_F540NR_PRORATE,
        &["ca.f540nr.l36"],
        |c| {
            let r = c.get_rate("ca.f540nr.l36").unwrap_or(Rate::ZERO);
            Value::Text(rate_4_parts(r).0)
        },
    )?;
    node(
        g,
        "ca.f540nr.l36.dec",
        "CA tax rate 4 decimal digits",
        "4 decimal digits of ca.f540nr.l36",
        C_F540NR_PRORATE,
        &["ca.f540nr.l36"],
        |c| {
            let r = c.get_rate("ca.f540nr.l36").unwrap_or(Rate::ZERO);
            Value::Text(rate_4_parts(r).1)
        },
    )?;

    money(
        g,
        "ca.f540nr.l37",
        "California tax before exemption credits (Form 540NR Line 37)",
        "round_dollars(ca.f540nr.l35 * ca.f540nr.l36)",
        C_F540NR_PRORATE,
        &["ca.f540nr.l35", "ca.f540nr.l36"],
        |c| {
            let l35 = c.get_money("ca.f540nr.l35");
            let l36 = c.get_rate("ca.f540nr.l36").unwrap_or(Rate::ZERO);
            l35.mul_rate_dollars(l36)
        },
    )?;

    node(
        g,
        "ca.f540nr.l38",
        "California exemption credit percentage (Form 540NR Line 38)",
        "min(1.0000, round_4(ca.f540nr.l35 / ca.f540nr.l19)) when both > 0, else 0.0000",
        C_F540NR_EXEMPT,
        &["ca.f540nr.l35", "ca.f540nr.l19"],
        |c| {
            let l35 = c.get_money("ca.f540nr.l35");
            let l19 = c.get_money("ca.f540nr.l19");
            let rate = if l35 <= Money::ZERO || l19 <= Money::ZERO {
                Rate::ZERO
            } else {
                round_4_half_even(l35.cents(), l19.cents()).clamp_unit()
            };
            Value::Rate(rate)
        },
    )?;
    node(
        g,
        "ca.f540nr.l38.int",
        "CA exemption credit percentage integer digit",
        "integer digit of ca.f540nr.l38",
        C_F540NR_EXEMPT,
        &["ca.f540nr.l38"],
        |c| {
            let r = c.get_rate("ca.f540nr.l38").unwrap_or(Rate::ZERO);
            Value::Text(rate_4_parts(r).0)
        },
    )?;
    node(
        g,
        "ca.f540nr.l38.dec",
        "CA exemption credit percentage 4 decimal digits",
        "4 decimal digits of ca.f540nr.l38",
        C_F540NR_EXEMPT,
        &["ca.f540nr.l38"],
        |c| {
            let r = c.get_rate("ca.f540nr.l38").unwrap_or(Rate::ZERO);
            Value::Text(rate_4_parts(r).1)
        },
    )?;

    // Line 39: Prorated CA Exemption Credit (Unsupported above TY2025 AGI phaseout floor)
    money(
        g,
        "ca.f540nr.l39",
        "California prorated exemption credit (Form 540NR Line 39)",
        "round_dollars(ca.f540nr.l11 * ca.f540nr.l38) when federal AGI <= TY2025 floor",
        C_F540NR_EXEMPT,
        &[
            "ca.f540nr.required",
            "ca.f540nr.l13",
            "ca.filing_status",
            "us.filing_status",
            "ca.f540nr.l11",
            "ca.f540nr.l38",
        ],
        |c| {
            let p = &Params::load().exemption_credits;
            let s = status(c);
            let l11 = c.get_money("ca.f540nr.l11");
            let l13 = c.get_money("ca.f540nr.l13");
            let l38 = c.get_rate("ca.f540nr.l38").unwrap_or(Rate::ZERO);
            let floor = *p.phaseout_floor_2025.get(s);
            if c.get_bool("ca.f540nr.required") && l13 > floor && l11 > Money::ZERO {
                c.emit_unsupported(
                    "2026 California exemption credit AGI phaseout thresholds are not yet published (above conservative TY2025 floor)",
                    vec!["ca.f540nr.l39".into(), "ca.f540nr.l13".into()],
                    Some(p.source.clone()),
                );
                return Money::ZERO;
            }
            l11.mul_rate_dollars(l38)
        },
    )?;

    difference(
        g,
        "ca.f540nr.l40",
        "Regular tax before credits (Form 540NR Line 40)",
        C_F540NR_PRORATE,
        "ca.f540nr.l37",
        "ca.f540nr.l39",
    )?;

    nr_boundary(
        g,
        "ca.f540nr.l41",
        &["ca.f540nr.l41_input", "ca.additional_tax.g1_5870a"],
        C_F540NR,
        "Schedule G-1 and Form FTB 5870A taxes on Form 540NR Line 41 are unsupported",
    )?;
    node(
        g,
        "ca.f540nr.l41.sch_g1",
        "Line 41 Schedule G-1 checkbox",
        "false in supported core",
        C_F540NR,
        &[],
        |_| Value::Bool(false),
    )?;
    node(
        g,
        "ca.f540nr.l41.ftb5870a",
        "Line 41 FTB 5870A checkbox",
        "false in supported core",
        C_F540NR,
        &[],
        |_| Value::Bool(false),
    )?;

    sum(
        g,
        "ca.f540nr.l42",
        "Tax before credits (Form 540NR Line 42)",
        C_F540NR,
        &["ca.f540nr.l40", "ca.f540nr.l41"],
    )?;

    nr_boundary(
        g,
        "ca.f540nr.l50",
        &["ca.f540nr.l50_input", "ca.f3506.credit_540nr"],
        C_F540NR_CREDITS,
        "FTB 3506 Child and Dependent Care Expenses Credit on Form 540NR Line 50 is unsupported",
    )?;

    // Lines 51-53: CCPI-indexed Special Credits remain Unsupported until 2026 FTB 540NR Booklet release
    for (line, flags, label) in [
        (
            51,
            &[
                "ca.f540nr.credit.joint_custody_hoh",
                "ca.f540nr.joint_custody_hoh",
            ][..],
            "Credit for joint custody head of household (Form 540NR Line 51)",
        ),
        (
            52,
            &[
                "ca.f540nr.credit.dependent_parent",
                "ca.f540nr.dependent_parent",
            ][..],
            "Credit for dependent parent (Form 540NR Line 52)",
        ),
        (
            53,
            &["ca.f540nr.credit.senior_hoh"][..],
            "Credit for qualified senior head of household (Form 540NR Line 53)",
        ),
    ] {
        let mut deps = vec!["ca.f540nr.required"];
        deps.extend_from_slice(flags);
        let owned: Vec<String> = flags.iter().map(|s| (*s).to_owned()).collect();
        money(
            g,
            &format!("ca.f540nr.l{line}"),
            label,
            "Unsupported pending 2026 CCPI-indexed FTB 540NR special credit caps",
            C_F540NR_CREDITS,
            &deps,
            move |c| {
                if c.get_bool("ca.f540nr.required") {
                    for f in &owned {
                        if c.get_bool(f) {
                            c.emit_unsupported(
                                format!(
                                    "Form 540NR Line {line} special credit requires 2026 CCPI-indexed caps not yet published by FTB"
                                ),
                                vec![f.clone()],
                                Some(C_F540NR_CREDITS.into()),
                            );
                        }
                    }
                }
                Money::ZERO
            },
        )?;
    }

    node(
        g,
        "ca.f540nr.l54",
        "Special credit percentage (Form 540NR Line 54)",
        "equals Form 540NR Line 38",
        C_F540NR_CREDITS,
        &["ca.f540nr.l38"],
        |c| Value::Rate(c.get_rate("ca.f540nr.l38").unwrap_or(Rate::ZERO)),
    )?;
    node(
        g,
        "ca.f540nr.l54.int",
        "Special credit percentage integer digit",
        "integer digit of ca.f540nr.l54 when lines 51-53 > 0",
        C_F540NR_CREDITS,
        &[
            "ca.f540nr.l51",
            "ca.f540nr.l52",
            "ca.f540nr.l53",
            "ca.f540nr.l54",
        ],
        |c| {
            let total = c.get_money("ca.f540nr.l51")
                + c.get_money("ca.f540nr.l52")
                + c.get_money("ca.f540nr.l53");
            if total.is_zero() {
                Value::Absent
            } else {
                let r = c.get_rate("ca.f540nr.l54").unwrap_or(Rate::ZERO);
                Value::Text(rate_4_parts(r).0)
            }
        },
    )?;
    node(
        g,
        "ca.f540nr.l54.dec",
        "Special credit percentage 4 decimal digits",
        "4 decimal digits of ca.f540nr.l54 when lines 51-53 > 0",
        C_F540NR_CREDITS,
        &[
            "ca.f540nr.l51",
            "ca.f540nr.l52",
            "ca.f540nr.l53",
            "ca.f540nr.l54",
        ],
        |c| {
            let total = c.get_money("ca.f540nr.l51")
                + c.get_money("ca.f540nr.l52")
                + c.get_money("ca.f540nr.l53");
            if total.is_zero() {
                Value::Absent
            } else {
                let r = c.get_rate("ca.f540nr.l54").unwrap_or(Rate::ZERO);
                Value::Text(rate_4_parts(r).1)
            }
        },
    )?;
    money(
        g,
        "ca.f540nr.l55",
        "Prorated special credits (Form 540NR Line 55)",
        "round_dollars((line 51 + line 52 + line 53) * line 54)",
        C_F540NR_CREDITS,
        &[
            "ca.f540nr.l51",
            "ca.f540nr.l52",
            "ca.f540nr.l53",
            "ca.f540nr.l54",
        ],
        |c| {
            let sum_51_53 = c.get_money("ca.f540nr.l51")
                + c.get_money("ca.f540nr.l52")
                + c.get_money("ca.f540nr.l53");
            let rate = c.get_rate("ca.f540nr.l54").unwrap_or(Rate::ZERO);
            sum_51_53.mul_rate_dollars(rate)
        },
    )?;

    for n in [58, 59, 60] {
        nr_boundary(
            g,
            &format!("ca.f540nr.l{n}"),
            &[&format!("ca.f540nr.l{n}_input")],
            C_F540NR_CREDITS,
            "Special credit codes and Schedule P / Schedule S credits on Form 540NR Lines 58-60 are unsupported",
        )?;
    }

    // Line 61: Nonrefundable Renter's Credit (uses 2026 AGI caps + statutory monthly proration)
    money(
        g,
        "ca.f540nr.l61",
        "Nonrefundable Renter's Credit (Form 540NR Line 61)",
        "part-year resident >= 6 months (>= 183 days), CA AGI <= 2026 threshold, prorated by months in CA",
        C_F540NR_CREDITS,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.residency.status",
            "ca.residency",
            "ca.schcanr.taxpayer.residency_status",
            "ca.f540nr.l32",
            "ca.f540nr.l6",
            "ca.f540nr.days_in_ca",
            "ca.schcanr.taxpayer.days_in_ca",
            "ca.renters_credit.eligible",
            "ca.renters.paid_rent_half_year",
            "ca.renters_credit.months_in_ca",
            "ca.renters.months_in_ca",
            "ca.renters.lived_with_claiming_person",
            "ca.renters.property_tax_exempt",
            "ca.renters.claimed_homeowners_exemption",
        ],
        |c| {
            let p_rc = &Params::load().renters_credit;
            let p_nr = &Params::load().f540nr;
            let s = status(c);
            let res = residency_status_str(c).unwrap_or("");
            if !is_part_year_str(res) {
                return Money::ZERO;
            }
            let eligible_flag = c.get_bool("ca.renters_credit.eligible")
                || c.get_bool("ca.renters.paid_rent_half_year");
            if !eligible_flag
                || c.get_bool("ca.f540nr.l6")
                || c.get_money("ca.f540nr.l32") > p_rc.agi_limit(s)
                || c.get_bool("ca.renters.lived_with_claiming_person")
                || c.get_bool("ca.renters.property_tax_exempt")
                || c.get_bool("ca.renters.claimed_homeowners_exemption")
            {
                return Money::ZERO;
            }
            let days_opt = c
                .get("ca.f540nr.days_in_ca")
                .as_integer()
                .or_else(|| c.get("ca.schcanr.taxpayer.days_in_ca").as_integer());
            if let Some(days) = days_opt
                && days < p_nr.renters_credit_min_days
            {
                return Money::ZERO;
            }
            let months = c
                .get("ca.renters_credit.months_in_ca")
                .as_integer()
                .or_else(|| c.get("ca.renters.months_in_ca").as_integer())
                .unwrap_or_else(|| {
                    days_opt.map_or(6, |d| {
                        if d >= p_nr.renters_credit_min_days {
                            ((d * 12) / 365).clamp(6, 12)
                        } else {
                            0
                        }
                    })
                });
            p_nr.renters_credit_for_months(s, months)
        },
    )?;

    sum(
        g,
        "ca.f540nr.l62",
        "Total nonrefundable credits (Form 540NR Line 62)",
        C_F540NR_CREDITS,
        &[
            "ca.f540nr.l50",
            "ca.f540nr.l55",
            "ca.f540nr.l58",
            "ca.f540nr.l59",
            "ca.f540nr.l60",
            "ca.f540nr.l61",
        ],
    )?;

    difference(
        g,
        "ca.f540nr.l63",
        "Tax after credits (Form 540NR Line 63)",
        C_F540NR_CREDITS,
        "ca.f540nr.l42",
        "ca.f540nr.l62",
    )?;

    nr_boundary(
        g,
        "ca.f540nr.l71",
        &["ca.f540nr.l71_input", "ca.schp_nr.amt", "ca.amt.tax"],
        C_F540NR,
        "Schedule P (540NR) Alternative Minimum Tax on Form 540NR Line 71 is unsupported",
    )?;

    money(
        g,
        "ca.f540nr.l72",
        "Behavioral Health Services Tax (Form 540NR Line 72)",
        "round_dollars(max(0, ca.f540nr.l35 - $1,000,000) * 1%)",
        C_F540NR_MHST,
        &["ca.f540nr.l35"],
        |c| {
            let p = &Params::load().mental_health_tax;
            (c.get_money("ca.f540nr.l35") - p.threshold)
                .non_negative()
                .mul_rate_dollars(p.rate)
        },
    )?;

    nr_boundary(
        g,
        "ca.f540nr.l73",
        &["ca.f540nr.l73_input", "ca.other_taxes"],
        C_F540NR,
        "Other taxes and credit recapture on Form 540NR Line 73 are unsupported",
    )?;

    sum(
        g,
        "ca.f540nr.l74",
        "Total tax (Form 540NR Line 74)",
        C_F540NR,
        &[
            "ca.f540nr.l63",
            "ca.f540nr.l71",
            "ca.f540nr.l72",
            "ca.f540nr.l73",
        ],
    )?;

    money(
        g,
        "ca.f540nr.l81",
        "California income tax withheld (Form 540NR Line 81)",
        "sum of CA W-2 Box 17, 1099-R Box 14, and other CA withholding",
        C_F540NR_PAY,
        &[
            "ca.withholding.w2",
            "ca.withholding.1099r",
            "ca.withholding.other",
            "ca.1099.*.ca_withheld",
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
        ],
        |c| {
            let mut withheld = c.get_money("ca.withholding.w2")
                + c.get_money("ca.withholding.1099r")
                + c.get_money("ca.withholding.other")
                + c.sum_money("ca.1099.*.ca_withheld");
            let doc_specs = [
                ("us.w2.*.box17", ".box17", ".box15"),
                ("us.w2g.*.box15", ".box15", ".box13"),
                ("us.1099-r.*.box14", ".box14", ".box15"),
                ("us.1099-int.*.box17", ".box17", ".box15"),
                ("us.1099-div.*.box16", ".box16", ".box14"),
                ("us.1099-misc.*.box16", ".box16", ".box17"),
                ("us.1099-nec.*.box5", ".box5", ".box6"),
                ("us.1099-oid.*.box14", ".box14", ".box12"),
                ("us.1099-k.*.box8", ".box8", ".box6"),
            ];
            for (pattern, tax_box, state_box) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    let state_id = tax_id.replace(tax_box, state_box);
                    match c.get_str(&state_id) {
                        Some(st) if !st.is_empty() && !st.eq_ignore_ascii_case("CA") => {}
                        _ => withheld += v.as_money().unwrap_or(Money::ZERO),
                    }
                }
            }
            withheld
        },
    )?;

    sum(
        g,
        "ca.f540nr.l82",
        "2026 California estimated tax and other payments (Form 540NR Line 82)",
        C_F540NR_PAY,
        &[
            "ca.estimated_tax.paid",
            "ca.estimated_payments_made",
            "ca.f540nr.l82_input",
        ],
    )?;

    sum(
        g,
        "ca.f540nr.l83",
        "California real estate and nonresident withholding Form 592-B / 593 (Form 540NR Line 83)",
        C_F540NR_PAY,
        &["ca.withholding.592b_593", "ca.withholding_592b_593"],
    )?;

    transfer(g, "ca.f540nr.l84", "ca.payments.excess_sdi", C_F540NR_PAY)?;

    for (n, label_name) in [(85, "CalEITC"), (86, "YCTC"), (87, "FYTC")] {
        nr_boundary(
            g,
            &format!("ca.f540nr.l{n}"),
            &[&format!("ca.f540nr.l{n}_input")],
            C_F540NR_PAY,
            &format!("FTB 3514 {label_name} on Form 540NR Line {n} is unsupported"),
        )?;
    }

    sum(
        g,
        "ca.f540nr.l88",
        "Total payments (Form 540NR Line 88)",
        C_F540NR_PAY,
        &[
            "ca.f540nr.l81",
            "ca.f540nr.l82",
            "ca.f540nr.l83",
            "ca.f540nr.l84",
            "ca.f540nr.l85",
            "ca.f540nr.l86",
            "ca.f540nr.l87",
        ],
    )?;

    nr_boundary(
        g,
        "ca.f540nr.l89",
        &["ca.f540nr.l89_input"],
        C_F540NR_PAY,
        "FTB 3804-CR Pass-Through Entity Elective Tax credit on Form 540NR Line 89 is unsupported",
    )?;
    sum(
        g,
        "ca.f540nr.l90",
        "Line 88 plus Line 89 (Form 540NR Line 90)",
        C_F540NR_PAY,
        &["ca.f540nr.l88", "ca.f540nr.l89"],
    )?;
    nr_boundary(
        g,
        "ca.f540nr.l91",
        &["ca.f540nr.l91_input"],
        C_F540NR_PAY,
        "FTB 3804-CR excess credit carryover on Form 540NR Line 91 is unsupported",
    )?;
    difference(
        g,
        "ca.f540nr.l92",
        "Net total payments (Form 540NR Line 92)",
        C_F540NR_PAY,
        "ca.f540nr.l90",
        "ca.f540nr.l91",
    )?;

    // Line 95: Use Tax (lookup_table remains Unsupported pending 2026 FTB table)
    money(
        g,
        "ca.f540nr.l95",
        "Use tax (Form 540NR Line 95)",
        "explicit ca.use_tax or worksheet; lookup_table unsupported pending 2026 FTB table",
        C_F540NR_BAL,
        &[
            "ca.f540nr.required",
            "ca.use_tax",
            "ca.use_tax.method",
            "ca.use_tax.paid_directly_to_cdtfa",
            "ca.use_tax.purchases_1000_or_more",
            "ca.use_tax.purchases_under_1000",
            "ca.use_tax.local_rate",
            "ca.use_tax.other_state_tax_paid",
        ],
        |c| {
            if let Some(direct) = c.get("ca.use_tax").as_money() {
                return direct;
            }
            if c.get_bool("ca.use_tax.paid_directly_to_cdtfa") {
                return Money::ZERO;
            }
            let nr = c.get_bool("ca.f540nr.required");
            match c.get_str("ca.use_tax.method").unwrap_or("none") {
                "lookup_table" => {
                    if nr {
                        c.emit_unsupported(
                            "2026 California Estimated Use Tax Lookup Table is not yet published by FTB",
                            vec!["ca.use_tax.method".into()],
                            Some(C_F540NR_BAL.into()),
                        );
                    }
                    Money::ZERO
                }
                "worksheet" => {
                    if nr && c.get_bool("ca.use_tax.purchases_under_1000") {
                        c.emit_unsupported(
                            "2026 California Estimated Use Tax Lookup Table for items under $1,000 is not yet published by FTB",
                            vec!["ca.use_tax.purchases_under_1000".into()],
                            Some(C_F540NR_BAL.into()),
                        );
                    }
                    let rate = c
                        .get_rate("ca.use_tax.local_rate")
                        .or_else(|| {
                            c.get_str("ca.use_tax.local_rate")
                                .and_then(|s| Rate::percent(s).ok())
                        })
                        .unwrap_or(Rate::ZERO);
                    let actual = c
                        .get_money("ca.use_tax.purchases_1000_or_more")
                        .mul_rate(rate);
                    let paid = c.get_money("ca.use_tax.other_state_tax_paid").min(actual);
                    actual - paid
                }
                _ => Money::ZERO,
            }
        },
    )?;

    nr_boundary(
        g,
        "ca.f540nr.l97",
        &["ca.f540nr.l97_input", "ca.isr_penalty"],
        C_F540NR_BAL,
        "FTB 3853 Individual Shared Responsibility Penalty on Form 540NR Line 97 is unsupported",
    )?;
    node(
        g,
        "ca.f540nr.l97.full_year_health",
        "Full-year health coverage checkbox (Form 540NR Line 97)",
        "ca.health_coverage.full_year when provided",
        C_F540NR_BAL,
        &["ca.health_coverage.full_year"],
        |c| Value::Bool(c.get_bool("ca.health_coverage.full_year")),
    )?;
    node(
        g,
        "ca.f540nr.l91.full_year_coverage",
        "Full-year health coverage checkbox alias",
        "same as ca.f540nr.l97.full_year_health",
        C_F540NR_BAL,
        &["ca.f540nr.l97.full_year_health"],
        |c| Value::Bool(c.get_bool("ca.f540nr.l97.full_year_health")),
    )?;

    difference(
        g,
        "ca.f540nr.l98",
        "Payments balance after use tax (Form 540NR Line 98)",
        C_F540NR_BAL,
        "ca.f540nr.l92",
        "ca.f540nr.l95",
    )?;
    difference(
        g,
        "ca.f540nr.l99",
        "Use tax balance (Form 540NR Line 99)",
        C_F540NR_BAL,
        "ca.f540nr.l95",
        "ca.f540nr.l92",
    )?;
    difference(
        g,
        "ca.f540nr.l100",
        "Payments balance after ISR penalty (Form 540NR Line 100)",
        C_F540NR_BAL,
        "ca.f540nr.l98",
        "ca.f540nr.l97",
    )?;
    difference(
        g,
        "ca.f540nr.l100.isr_balance",
        "ISR penalty balance (Form 540NR Line 100b)",
        C_F540NR_BAL,
        "ca.f540nr.l97",
        "ca.f540nr.l98",
    )?;
    difference(
        g,
        "ca.f540nr.l101",
        "Overpaid tax (Form 540NR Line 101)",
        C_F540NR_BAL,
        "ca.f540nr.l100",
        "ca.f540nr.l74",
    )?;
    money(
        g,
        "ca.f540nr.l102",
        "Amount of line 101 to apply to 2027 estimated tax (Form 540NR Line 102)",
        "elected amount capped at line 101",
        C_F540NR_BAL,
        &[
            "ca.f540nr.required",
            "ca.estimated_tax.apply_overpayment",
            "ca.refund.apply_to_estimated_tax",
            "ca.f540nr.l101",
        ],
        |c| {
            let elected = c.get_money("ca.estimated_tax.apply_overpayment")
                + c.get_money("ca.refund.apply_to_estimated_tax");
            let avail = c.get_money("ca.f540nr.l101");
            if c.get_bool("ca.f540nr.required") && (elected < Money::ZERO || elected > avail) {
                c.emit_error(
                    "Estimated-tax overpayment election exceeds available overpaid tax",
                    vec!["ca.estimated_tax.apply_overpayment".into()],
                    Some(C_F540NR_BAL.into()),
                );
            }
            elected.non_negative().min(avail)
        },
    )?;
    difference(
        g,
        "ca.f540nr.l103",
        "Overpaid tax available this year (Form 540NR Line 103)",
        C_F540NR_BAL,
        "ca.f540nr.l101",
        "ca.f540nr.l102",
    )?;
    difference(
        g,
        "ca.f540nr.l104",
        "Tax due (Form 540NR Line 104)",
        C_F540NR_BAL,
        "ca.f540nr.l74",
        "ca.f540nr.l100",
    )?;

    sum(
        g,
        "ca.f540nr.l120",
        "Total voluntary contributions (Form 540NR Line 120)",
        C_F540NR_BAL,
        &["ca.contributions.*", "ca.voluntary_contributions"],
    )?;

    money(
        g,
        "ca.f540nr.l121",
        "Amount you owe (Form 540NR Line 121)",
        "max(0, line 99 + max(0, line 97 - line 98) + line 104 + line 120 - line 103)",
        C_F540NR_BAL,
        &[
            "ca.f540nr.l99",
            "ca.f540nr.l100.isr_balance",
            "ca.f540nr.l104",
            "ca.f540nr.l120",
            "ca.f540nr.l103",
        ],
        |c| {
            (c.get_money("ca.f540nr.l99")
                + c.get_money("ca.f540nr.l100.isr_balance")
                + c.get_money("ca.f540nr.l104")
                + c.get_money("ca.f540nr.l120")
                - c.get_money("ca.f540nr.l103"))
            .non_negative()
        },
    )?;

    nr_boundary(
        g,
        "ca.f540nr.l122",
        &["ca.f540nr.l122_input", "ca.late_penalties_interest"],
        C_F540NR_BAL,
        "Late penalties and interest on Form 540NR Line 122 are unsupported",
    )?;

    nr_boundary(
        g,
        "ca.f540nr.l123",
        &[
            "ca.f540nr.l123_input",
            "ca.f5805.penalty_540nr",
            "ca.f5805.penalty",
        ],
        C_F540NR_BAL,
        "FTB 5805 underpayment of estimated tax penalty on Form 540NR Line 123 is unsupported",
    )?;

    money(
        g,
        "ca.f540nr.l124",
        "Total amount due (Form 540NR Line 124)",
        "max(0, line 121 + line 122 + line 123 - max(0, line 103 - line 120))",
        C_F540NR_BAL,
        &[
            "ca.f540nr.l121",
            "ca.f540nr.l122",
            "ca.f540nr.l123",
            "ca.f540nr.l103",
            "ca.f540nr.l120",
        ],
        |c| {
            (c.get_money("ca.f540nr.l121")
                + c.get_money("ca.f540nr.l122")
                + c.get_money("ca.f540nr.l123")
                - (c.get_money("ca.f540nr.l103") - c.get_money("ca.f540nr.l120")).non_negative())
            .non_negative()
        },
    )?;

    money(
        g,
        "ca.f540nr.l125",
        "Refund or no amount due (Form 540NR Line 125)",
        "max(0, line 103 - line 120 - line 122 - line 123)",
        C_F540NR_BAL,
        &[
            "ca.f540nr.l103",
            "ca.f540nr.l120",
            "ca.f540nr.l122",
            "ca.f540nr.l123",
        ],
        |c| {
            (c.get_money("ca.f540nr.l103")
                - c.get_money("ca.f540nr.l120")
                - c.get_money("ca.f540nr.l122")
                - c.get_money("ca.f540nr.l123"))
            .non_negative()
        },
    )?;

    transfer(g, "ca.f540nr.l111", "ca.f540nr.l101", C_F540NR_BAL)?;
    transfer(g, "ca.f540nr.l114", "ca.f540nr.l104", C_F540NR_BAL)?;
    transfer(g, "ca.f540nr.l126", "ca.f540nr.l124", C_F540NR_BAL)?;

    money(
        g,
        "ca.f540nr.refund_or_owed",
        "California Form 540NR refund or amount owed",
        "line 125 - line 124",
        C_F540NR_BAL,
        &["ca.f540nr.l125", "ca.f540nr.l124"],
        |c| c.get_money("ca.f540nr.l125") - c.get_money("ca.f540nr.l124"),
    )?;

    Ok(())
}

fn register_summary_nodes(g: &mut Graph) -> Result<(), GraphError> {
    for (id, nr_line, res_line, label) in [
        (
            "ca.summary.agi",
            "ca.f540nr.l32",
            "ca.f540.l17",
            "California adjusted gross income",
        ),
        (
            "ca.summary.total_agi",
            "ca.f540nr.l17",
            "ca.f540.l17",
            "Total adjusted gross income under California law",
        ),
        (
            "ca.summary.taxable_income",
            "ca.f540nr.l35",
            "ca.f540.l19",
            "California taxable income",
        ),
        (
            "ca.summary.total_tax",
            "ca.f540nr.l74",
            "ca.f540.l64",
            "California total tax",
        ),
        (
            "ca.summary.payments",
            "ca.f540nr.l92",
            "ca.f540.l78",
            "California total payments",
        ),
        (
            "ca.summary.total_payments",
            "ca.f540nr.l92",
            "ca.f540.l78",
            "California total payments",
        ),
        (
            "ca.summary.refund",
            "ca.f540nr.l125",
            "ca.f540.l115",
            "California refund",
        ),
        (
            "ca.summary.amount_owed",
            "ca.f540nr.l124",
            "ca.f540.l114",
            "California amount owed",
        ),
        (
            "ca.summary.refund_or_owed",
            "ca.f540nr.refund_or_owed",
            "ca.f540.refund_or_owed",
            "California refund or amount owed",
        ),
    ] {
        money(
            g,
            id,
            label,
            "Form 540NR line when nonresident/part-year; Form 540 line when full-year resident",
            C_F540NR,
            &["ca.f540nr.required", nr_line, res_line],
            move |c| {
                if c.get_bool("ca.f540nr.required") {
                    c.get_money(nr_line)
                } else {
                    c.get_money(res_line)
                }
            },
        )?;
    }
    Ok(())
}

pub fn interview(registry: &mut InterviewRegistry) {
    registry.register_question(
        QuestionDef::new(
            "ca.residency.status",
            QuestionKind::Choice,
            "california",
            "California residency status for 2026",
        )
        .with_citation(C_SCHCANR_P1)
        .with_choices(vec![
            Choice::new("resident", "Full-year California resident (Form 540)"),
            Choice::new("nonresident", "Full-year nonresident (Form 540NR)"),
            Choice::new("part_year", "Part-year California resident (Form 540NR)"),
        ]),
    );

    for (id, kind, label, cite) in [
        (
            "ca.f540nr.domicile_state",
            QuestionKind::Text,
            "State or country of domicile during 2026 (Schedule CA (540NR) Part I line 1)",
            C_SCHCANR_P1,
        ),
        (
            "ca.f540nr.days_in_ca",
            QuestionKind::Count,
            "Total number of days spent in California during 2026 for any purpose (Schedule CA (540NR) Part I line 7)",
            C_SCHCANR_P1,
        ),
        (
            "ca.f540nr.owned_ca_real_property",
            QuestionKind::Bool,
            "Did you own real property in California during 2026? (Schedule CA (540NR) Part I line 8)",
            C_SCHCANR_P1,
        ),
        (
            "ca.f540nr.residency_from",
            QuestionKind::Date,
            "Start date of California residency period for part-year residents",
            C_SCHCANR_P1,
        ),
        (
            "ca.f540nr.residency_to",
            QuestionKind::Date,
            "End date of California residency period for part-year residents",
            C_SCHCANR_P1,
        ),
        (
            "ca.schcanr.l1a.ca_source",
            QuestionKind::Money,
            "California-source W-2 wages (Schedule CA (540NR) Part II Line 1a Column E)",
            C_SCHCANR_P2,
        ),
        (
            "ca.interest.resident_amount",
            QuestionKind::Money,
            "Taxable interest received while a California resident (Schedule CA (540NR) Line 2b Column E)",
            C_SCHCANR_P2,
        ),
        (
            "ca.dividends.resident_amount",
            QuestionKind::Money,
            "Ordinary dividends received while a California resident (Schedule CA (540NR) Line 3b Column E)",
            C_SCHCANR_P2,
        ),
        (
            "ca.capital_gains.resident_amount",
            QuestionKind::Money,
            "Net capital gain or (loss) realized while a California resident (Schedule CA (540NR) Line 7 Column E)",
            C_SCHCANR_P2,
        ),
        (
            "ca.capital_gains.nonresident_ca_amount",
            QuestionKind::Money,
            "Net capital gain or (loss) from California real or tangible property while a nonresident (Schedule CA (540NR) Line 7 Column E)",
            C_SCHCANR_P2,
        ),
        (
            "ca.business.resident_net_income",
            QuestionKind::Money,
            "Schedule C net profit or (loss) earned while a California resident (Schedule CA (540NR) Section B Line 3 Column E)",
            C_SCHCANR_P2,
        ),
        (
            "ca.business.nonresident_ca_net_income",
            QuestionKind::Money,
            "Schedule C net profit or (loss) from business carried on in California while a nonresident (Schedule CA (540NR) Section B Line 3 Column E)",
            C_SCHCANR_P2,
        ),
        (
            "ca.rental.resident_net_income",
            QuestionKind::Money,
            "Schedule E rental net income or (loss) while a California resident (Schedule CA (540NR) Section B Line 5 Column E)",
            C_SCHCANR_P2,
        ),
        (
            "ca.rental.nonresident_ca_net_income",
            QuestionKind::Money,
            "Schedule E rental net income or (loss) from property located in California while a nonresident (Schedule CA (540NR) Section B Line 5 Column E)",
            C_SCHCANR_P2,
        ),
        (
            "ca.renters_credit.eligible",
            QuestionKind::Bool,
            "Met all Nonrefundable Renter's Credit qualifications on Form 540NR",
            C_F540NR_CREDITS,
        ),
        (
            "ca.renters_credit.months_in_ca",
            QuestionKind::Count,
            "Full months rented principal residence in California as a resident in 2026 (must be >= 6)",
            C_F540NR_CREDITS,
        ),
    ] {
        registry
            .register_question(QuestionDef::new(id, kind, "california", label).with_citation(cite));
    }
}
