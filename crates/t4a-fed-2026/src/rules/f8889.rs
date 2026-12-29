//! Form 8889 — Health Savings Accounts (`irs.rp-25-19.2025`, `congress.usc26.2026 § 223`).

use super::document_fields::sum_w2_box12_by_codes;
use super::{
    attained_age_by_year_end, doc_owner_matches, money, node, person_death_date, sum, unsupported,
};
use crate::Params;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::credits_retirement::{
    HsaCoverageKind, HsaLimitParams, compute_hsa_contribution_summary,
    compute_hsa_effective_months, compute_hsa_line3_limit, compute_hsa_line6_allocated_limit,
    compute_hsa_line7_catchup, compute_hsa_nonqualified_distribution_tax,
    compute_hsa_shared_family_months, compute_hsa_shared_family_pool,
};

fn exact_rate(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn to_cov_array(covs: &[Option<&'static str>; 12]) -> [HsaCoverageKind; 12] {
    let mut out = [HsaCoverageKind::None; 12];
    for (dst, src) in out.iter_mut().zip(covs.iter()) {
        *dst = match src {
            Some("self_only") => HsaCoverageKind::SelfOnly,
            Some("family") => HsaCoverageKind::Family,
            _ => HsaCoverageKind::None,
        };
    }
    out
}

const CITE: &str = "irs.rp-25-19.2025 §§ 2.01-2.02, pp. 1-2; congress.usc26.2026 § 223(b)(3), (b)(5); irs.i8889.2025 pp. 4-7";

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

fn married(c: &EvalContext) -> bool {
    matches!(c.get_str("us.filing_status"), Some("mfj" | "mfs"))
}

fn other_person(person: &str) -> &'static str {
    if person == "taxpayer" {
        "spouse"
    } else {
        "taxpayer"
    }
}

fn raw_monthly_coverage(c: &EvalContext, person: &str) -> ([Option<&'static str>; 12], bool) {
    let mut covs = [None; 12];
    let mut any_month_set = false;
    let medicare_start = c.get_integer(&format!("us.hsa.{person}.medicare_start_month"));
    let medicare_all_year = c.get_bool(&format!("us.hsa.{person}.enrolled_in_medicare"));

    for (idx, m) in MONTHS.iter().enumerate() {
        let key = format!("us.hsa.{person}.months.{m}.coverage");
        if let Some(cov) = c.get_str(&key) {
            any_month_set = true;
            if medicare_all_year || (medicare_start > 0 && (idx as i64 + 1) >= medicare_start) {
                covs[idx] = Some("none");
                continue;
            }
            covs[idx] = Some(match cov.trim().to_ascii_lowercase().as_str() {
                "self_only" | "self" => "self_only",
                "family" => "family",
                _ => "none",
            });
        }
    }
    if !any_month_set
        && !medicare_all_year
        && let Some(cov) = c.get_str(&format!("us.hsa.{person}.coverage"))
    {
        let months = c
            .get(&format!("us.hsa.{person}.months_eligible"))
            .as_integer()
            .unwrap_or(12)
            .clamp(0, 12);
        let cap = if medicare_start > 0 {
            months.min(medicare_start - 1)
        } else {
            months
        };
        let norm = match cov.trim().to_ascii_lowercase().as_str() {
            "self_only" | "self" => "self_only",
            "family" => "family",
            _ => "none",
        };
        for (idx, slot) in covs.iter_mut().enumerate() {
            *slot = if (idx as i64) < cap {
                Some(norm)
            } else {
                Some("none")
            };
        }
        any_month_set = true;
    } else if !any_month_set && medicare_all_year {
        covs = [Some("none"); 12];
        any_month_set = true;
    }
    (covs, any_month_set)
}

fn effective_month_counts(c: &EvalContext, person: &str) -> (i64, i64, bool) {
    let (own, any_months) = raw_monthly_coverage(c, person);
    let is_married = married(c);
    let other = if is_married {
        raw_monthly_coverage(c, other_person(person)).0
    } else {
        [None; 12]
    };
    let counts =
        compute_hsa_effective_months(&to_cov_array(&own), &to_cov_array(&other), is_married);
    (counts.self_only_months, counts.family_months, any_months)
}

fn shared_family_months(c: &EvalContext) -> i64 {
    let is_married = married(c);
    if !is_married {
        return 0;
    }
    let tp = raw_monthly_coverage(c, "taxpayer").0;
    let sp = raw_monthly_coverage(c, "spouse").0;
    compute_hsa_shared_family_months(&to_cov_array(&tp), &to_cov_array(&sp), is_married)
}

fn shared_family_pool(c: &EvalContext) -> Money {
    let months = shared_family_months(c);
    Money::from_cents(compute_hsa_shared_family_pool(
        months,
        Params::load().hsa.family.cents(),
    ))
}

fn person_has_hsa_activity(c: &EvalContext, person: &str) -> bool {
    let direct = c
        .get_money(&format!("us.hsa.{person}.contributions"))
        .non_negative();
    let emp = c.get_money(&format!("us.f8889.{person}.l9")).non_negative();
    let (dist, _) = sum_sa_distributions(c, person);
    direct > Money::ZERO || emp > Money::ZERO || dist > Money::ZERO
}

fn sum_sa_distributions(c: &EvalContext, person: &str) -> (Money, Money) {
    let mut gross = Money::ZERO;
    let mut qualified = Money::ZERO;
    for (id, val) in c.query("us.1099-sa.*.box1") {
        let prefix = id.strip_suffix(".box1").unwrap_or("");
        if doc_owner_matches(c, prefix, person) {
            gross += val.as_money().unwrap_or(Money::ZERO).non_negative();
            qualified += c
                .get_money(&format!("{prefix}.qualified_medical_expenses"))
                .non_negative();
        }
    }
    qualified += c
        .get_money(&format!("us.hsa.{person}.qualified_medical_expenses"))
        .non_negative();
    (gross, qualified)
}

/// Registers per-person and total Form 8889 lines feeding Schedule 1 line 13, Schedule 2 line 13c,
/// and Form 5329 Part VII.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let mut all_cov_deps: Vec<String> = vec!["us.filing_status".into()];
    for who in ["taxpayer", "spouse"] {
        all_cov_deps.extend([
            format!("us.hsa.{who}.coverage"),
            format!("us.hsa.{who}.months_eligible"),
            format!("us.hsa.{who}.months.*.coverage"),
            format!("us.hsa.{who}.enrolled_in_medicare"),
            format!("us.hsa.{who}.medicare_start_month"),
        ]);
    }

    for person in ["taxpayer", "spouse"] {
        let inputs = [
            (
                format!("us.hsa.{person}.contributions"),
                "Direct HSA cash contributions",
            ),
            (
                format!("us.hsa.{person}.employer_contributions"),
                "Direct employer HSA contributions",
            ),
            (
                format!("us.hsa.{person}.coverage"),
                "Shorthand HDHP coverage type",
            ),
            (
                format!("us.hsa.{person}.months_eligible"),
                "Eligible HDHP months",
            ),
            (
                format!("us.hsa.{person}.months.*.coverage"),
                "Monthly HDHP coverage type",
            ),
            (
                format!("us.hsa.{person}.is_eligibility_confirmed"),
                "HSA eligibility confirmed",
            ),
            (
                format!("us.hsa.{person}.family_allocation"),
                "Agreed share of shared family HSA limit (Form 8889 Line 6)",
            ),
            (
                format!("us.hsa.{person}.is_family_allocation_confirmed"),
                "Both spouses agree on family HSA limit allocation",
            ),
            (
                format!("us.hsa.{person}.last_month_rule"),
                "HSA last-month testing rule applied",
            ),
            (
                format!("us.hsa.{person}.enrolled_in_medicare"),
                "Enrolled in Medicare all year",
            ),
            (
                format!("us.hsa.{person}.medicare_start_month"),
                "Month Medicare coverage began (1-12)",
            ),
            (
                format!("us.hsa.{person}.qualified_medical_expenses"),
                "Qualified medical expenses",
            ),
            (
                format!("us.hsa.{person}.year_end_value"),
                "HSA year-end fair market value",
            ),
            (
                format!("us.hsa.{person}.timely_withdrawn_excess"),
                "Timely withdrawn excess HSA contributions",
            ),
        ];
        for (id, label) in inputs {
            g.register_input(id, format!("{person}: {label}"));
        }

        let p = person.to_string();
        let mut deps = all_cov_deps.clone();
        deps.extend([
            format!("us.hsa.{person}.contributions"),
            format!("us.hsa.{person}.employer_contributions"),
            format!("us.hsa.{person}.is_eligibility_confirmed"),
            format!("us.hsa.{person}.last_month_rule"),
            format!("us.{person}.dob"),
            format!("us.{person}.date_of_death"),
            "us.taxpayer.spouse_date_of_death".into(),
            "us.w2.*.owner".into(),
            "us.w2.*.box12a.code".into(),
            "us.w2.*.box12a.amount".into(),
            "us.w2.*.box12b.code".into(),
            "us.w2.*.box12b.amount".into(),
            "us.w2.*.box12c.code".into(),
            "us.w2.*.box12c.amount".into(),
            "us.w2.*.box12d.code".into(),
            "us.w2.*.box12d.amount".into(),
            "us.w2.*.box12.*.code".into(),
            "us.w2.*.box12.*.amount".into(),
        ]);
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();

        let p_c = p.clone();
        money(
            g,
            &format!("us.f8889.{person}.l3"),
            &format!("{person} Form 8889 annual limitation"),
            "Sum of monthly self-only ($4,400/12) and family ($8,750/12) limits plus age 55+ catch-up (unmarried or married self-only months; married family catch-up is on line 7)",
            CITE,
            &dep_refs,
            move |c| {
                let params = Params::load();
                let direct = c
                    .get_money(&format!("us.hsa.{p_c}.contributions"))
                    .non_negative();
                let emp = sum_w2_box12_by_codes(c, &["W"], Some(&p_c))
                    + c.get_money(&format!("us.hsa.{p_c}.employer_contributions"))
                        .non_negative();
                if c.get(&format!("us.hsa.{p_c}.is_eligibility_confirmed"))
                    .as_bool()
                    == Some(false)
                {
                    if direct > Money::ZERO || emp > Money::ZERO {
                        c.emit_error(
                            "HSA contributions require confirmed eligibility",
                            vec![format!("us.hsa.{p_c}.is_eligibility_confirmed")],
                            Some(CITE.into()),
                        );
                    }
                    return Money::ZERO;
                }
                let (so, fam, any_months) = effective_month_counts(c, &p_c);
                let total_months = (so + fam).min(12);
                if (direct > Money::ZERO || emp > Money::ZERO) && !any_months {
                    c.emit_error(
                        "Enter monthly HDHP coverage under us.hsa.*.months.*.coverage for Form 8889",
                        vec![format!("us.hsa.{p_c}.contributions")],
                        Some(CITE.into()),
                    );
                    return Money::ZERO;
                }
                if total_months == 0 {
                    return Money::ZERO;
                }
                let age_55_plus = c.get_date(&format!("us.{p_c}.dob")).is_some_and(|dob| {
                    attained_age_by_year_end(
                        dob,
                        person_death_date(c, &p_c),
                        params.hsa.catch_up_age,
                    )
                });
                // Per Form 8889 instructions pp. 4-7, married family-month catch-up belongs on line 7.
                Money::from_cents(compute_hsa_line3_limit(
                    so,
                    fam,
                    married(c),
                    age_55_plus,
                    HsaLimitParams {
                        self_only_cents: params.hsa.self_only.cents(),
                        family_cents: params.hsa.family.cents(),
                        catch_up_55_plus_cents: params.hsa.catch_up_55_plus.cents(),
                    },
                ))
            },
        )?;

        let p_c = p.clone();
        money(
            g,
            &format!("us.f8889.{person}.l9"),
            &format!("{person} employer HSA contributions"),
            "W-2 box 12 code W plus direct employer contributions",
            CITE,
            &dep_refs,
            move |c| {
                sum_w2_box12_by_codes(c, &["W"], Some(&p_c))
                    + c.get_money(&format!("us.hsa.{p_c}.employer_contributions"))
                        .non_negative()
            },
        )?;

        let p_c = p.clone();
        money(
            g,
            &format!("us.f8889.{person}.l2"),
            &format!("{person} personal HSA contributions"),
            "Direct personal HSA cash contributions",
            CITE,
            &[&format!("us.hsa.{person}.contributions")],
            move |c| {
                c.get_money(&format!("us.hsa.{p_c}.contributions"))
                    .non_negative()
            },
        )?;

        let p_c = p.clone();
        money(
            g,
            &format!("us.f8889.{person}.l7"),
            &format!("{person} Form 8889 line 7: Additional contribution amount"),
            "Married age 55+: $1,000 times eligible family months / 12",
            CITE,
            &dep_refs,
            move |c| {
                if !married(c) {
                    return Money::ZERO;
                }
                let params = Params::load();
                let age_55_plus = c.get_date(&format!("us.{p_c}.dob")).is_some_and(|dob| {
                    attained_age_by_year_end(
                        dob,
                        person_death_date(c, &p_c),
                        params.hsa.catch_up_age,
                    )
                });
                if !age_55_plus {
                    return Money::ZERO;
                }
                let (_, fam, _) = effective_month_counts(c, &p_c);
                Money::from_cents(compute_hsa_line7_catchup(
                    fam,
                    married(c),
                    age_55_plus,
                    params.hsa.catch_up_55_plus.cents(),
                ))
            },
        )?;
    }

    // Register l6, l8, l12, l13, excess_contributions, l16, l17b after both spouses' l3, l7, l9 exist.
    for person in ["taxpayer", "spouse"] {
        let p = person.to_string();
        let other = other_person(person);
        let l3_id = format!("us.f8889.{person}.l3");
        let l6_id = format!("us.f8889.{person}.l6");
        let l7_id = format!("us.f8889.{person}.l7");
        let l8_id = format!("us.f8889.{person}.l8");
        let l9_id = format!("us.f8889.{person}.l9");
        let contrib_id = format!("us.hsa.{person}.contributions");
        let timely_id = format!("us.hsa.{person}.timely_withdrawn_excess");

        let mut l6_deps = all_cov_deps.clone();
        l6_deps.extend([
            l3_id.clone(),
            "us.f8889.taxpayer.l9".into(),
            "us.f8889.spouse.l9".into(),
            "us.hsa.taxpayer.contributions".into(),
            "us.hsa.spouse.contributions".into(),
            "us.hsa.taxpayer.family_allocation".into(),
            "us.hsa.taxpayer.is_family_allocation_confirmed".into(),
            "us.hsa.spouse.family_allocation".into(),
            "us.hsa.spouse.is_family_allocation_confirmed".into(),
            "us.1099-sa.*.box1".into(),
            "us.1099-sa.*.owner".into(),
            "us.1099-sa.*.qualified_medical_expenses".into(),
            "us.hsa.taxpayer.qualified_medical_expenses".into(),
            "us.hsa.spouse.qualified_medical_expenses".into(),
        ]);
        let l6_dep_refs: Vec<&str> = l6_deps.iter().map(String::as_str).collect();
        let p_c = p.clone();
        let l3_c_l6 = l3_id.clone();
        money(
            g,
            &l6_id,
            &format!("{person} Form 8889 line 6: Allocated family HSA limit"),
            "Line 3 unless both spouses are eligible with family coverage, then shared family pool split (50/50 default, or 100% to single active HSA when neither spouse sets an override)",
            CITE,
            &l6_dep_refs,
            move |c| {
                let own_l3 = c.get_money(&l3_c_l6);
                let pool = shared_family_pool(c);
                if !married(c) || pool.is_zero() {
                    return own_l3;
                }
                let alloc_id = format!("us.hsa.{p_c}.family_allocation");
                let other_alloc_id = format!("us.hsa.{other}.family_allocation");
                let own_set = !c.get(&alloc_id).is_absent();
                let other_set = !c.get(&other_alloc_id).is_absent();

                let own_override = if own_set {
                    if !c.get_bool(&format!("us.hsa.{p_c}.is_family_allocation_confirmed")) {
                        unsupported(
                            c,
                            &alloc_id,
                            "irs.i8889.2025 p.7: both spouses must agree on allocation",
                        );
                    }
                    let val = c.get_money(&alloc_id);
                    if val < Money::ZERO || val > pool {
                        c.emit_error(
                            "Family allocation must be between zero and the shared family pool",
                            vec![alloc_id],
                            Some(CITE.into()),
                        );
                    }
                    val
                } else {
                    Money::ZERO
                };
                let (own_active, other_active) = if !own_set && !other_set {
                    (
                        person_has_hsa_activity(c, &p_c),
                        person_has_hsa_activity(c, other),
                    )
                } else {
                    (false, false)
                };
                Money::from_cents(compute_hsa_line6_allocated_limit(
                    own_l3.cents(),
                    pool.cents(),
                    married(c),
                    own_set,
                    own_override.cents(),
                    other_set,
                    own_active,
                    other_active,
                ))
            },
        )?;

        sum(
            g,
            &l8_id,
            &format!("{person} Form 8889 line 8: Total HSA contribution limit"),
            "Line 6 + Line 7",
            CITE,
            &[l6_id.as_str(), l7_id.as_str()],
        )?;

        let (l8_c, l9_c, contrib_c) = (l8_id.clone(), l9_id.clone(), contrib_id.clone());
        let (l8_c2, l9_c2) = (l8_id.clone(), l9_id.clone());
        money(
            g,
            &format!("us.f8889.{person}.l12"),
            &format!("{person} Form 8889 line 12: Remaining HSA limitation"),
            "max(0, line 8 - line 9)",
            CITE,
            &[l8_id.as_str(), l9_id.as_str()],
            move |c| {
                let sum = compute_hsa_contribution_summary(
                    c.get_money(&l8_c2).cents(),
                    0,
                    c.get_money(&l9_c2).cents(),
                    0,
                );
                Money::from_cents(sum.l12_remaining_limit_cents)
            },
        )?;

        money(
            g,
            &format!("us.f8889.{person}.l13"),
            &format!("{person} HSA deduction"),
            "min(personal contributions, max(0, line 8 - line 9))",
            CITE,
            &[
                l8_id.as_str(),
                l9_id.as_str(),
                contrib_id.as_str(),
                &format!("us.hsa.{person}.year_end_value"),
            ],
            move |c| {
                let sum = compute_hsa_contribution_summary(
                    c.get_money(&l8_c).cents(),
                    c.get_money(&contrib_c).cents(),
                    c.get_money(&l9_c).cents(),
                    0,
                );
                Money::from_cents(sum.l13_deduction_cents)
            },
        )?;

        let (l8_c3, l9_c3, contrib_c3, timely_c3) = (
            l8_id.clone(),
            l9_id.clone(),
            contrib_id.clone(),
            timely_id.clone(),
        );
        money(
            g,
            &format!("us.f8889.{person}.excess_contributions"),
            &format!("{person} Form 8889 excess HSA contributions"),
            "max(0, personal + employer - line 8 - timely returned excess)",
            CITE,
            &[
                l8_id.as_str(),
                l9_id.as_str(),
                contrib_id.as_str(),
                timely_id.as_str(),
            ],
            move |c| {
                let sum = compute_hsa_contribution_summary(
                    c.get_money(&l8_c3).cents(),
                    c.get_money(&contrib_c3).cents(),
                    c.get_money(&l9_c3).cents(),
                    c.get_money(&timely_c3).cents(),
                );
                Money::from_cents(sum.excess_contributions_cents)
            },
        )?;

        let p_c = p.clone();
        let l16_id = format!("us.f8889.{person}.l16");
        let tax_id = format!("us.f8889.{person}.l17b");
        let dist_deps = [
            "us.1099-sa.*.box1".into(),
            "us.1099-sa.*.owner".into(),
            "us.1099-sa.*.qualified_medical_expenses".into(),
            format!("us.hsa.{person}.qualified_medical_expenses"),
        ];
        let dist_refs: Vec<&str> = dist_deps.iter().map(String::as_str).collect();
        money(
            g,
            &l16_id,
            &format!("{person} Form 8889 line 16: Taxable HSA distributions"),
            "max(0, gross HSA distributions - qualified medical expenses)",
            CITE,
            &dist_refs,
            move |c| {
                let (gross, qual) = sum_sa_distributions(c, &p_c);
                let (l16, _) = compute_hsa_nonqualified_distribution_tax(
                    gross.cents(),
                    qual.cents(),
                    exact_rate(Params::load().hsa.nonqualified_penalty_rate),
                );
                Money::from_cents(l16)
            },
        )?;
        let l16_c = l16_id.clone();
        money(
            g,
            &tax_id,
            &format!("{person} additional 20% HSA tax"),
            "20% additional tax on nonqualified HSA distributions (-> Schedule 2 line 13c)",
            CITE,
            &[l16_id.as_str()],
            move |c| {
                let (_, l17b) = compute_hsa_nonqualified_distribution_tax(
                    c.get_money(&l16_c).cents(),
                    0,
                    exact_rate(Params::load().hsa.nonqualified_penalty_rate),
                );
                Money::from_cents(l17b)
            },
        )?;
    }

    let mut val_deps = all_cov_deps;
    val_deps.extend([
        "us.f8889.taxpayer.l3".into(),
        "us.f8889.spouse.l3".into(),
        "us.f8889.taxpayer.l6".into(),
        "us.f8889.spouse.l6".into(),
    ]);
    let val_dep_refs: Vec<&str> = val_deps.iter().map(String::as_str).collect();
    node(
        g,
        "us.f8889.family_allocation_validated",
        "Combined spousal family allocation",
        "Two agreed family shares must sum to one common family pool",
        CITE,
        &val_dep_refs,
        |c| {
            let pool = shared_family_pool(c);
            if married(c) && pool > Money::ZERO {
                let expected =
                    c.get_money("us.f8889.taxpayer.l3") + c.get_money("us.f8889.spouse.l3") - pool;
                let actual =
                    c.get_money("us.f8889.taxpayer.l6") + c.get_money("us.f8889.spouse.l6");
                if (expected - actual).abs() > Money::from_dollars(1) {
                    c.emit_error(
                        "Spouses' agreed family allocations must add to the shared family contribution pool",
                        vec![
                            "us.hsa.taxpayer.family_allocation".into(),
                            "us.hsa.spouse.family_allocation".into(),
                        ],
                        Some(CITE.into()),
                    );
                }
            }
            Value::Bool(true)
        },
    )?;

    money(
        g,
        "us.f8889.l13",
        "Total Form 8889 HSA deduction",
        "Taxpayer + spouse Form 8889 line 13 (-> Schedule 1 line 13)",
        CITE,
        &["us.f8889.taxpayer.l13", "us.f8889.spouse.l13"],
        |c| c.get_money("us.f8889.taxpayer.l13") + c.get_money("us.f8889.spouse.l13"),
    )?;

    money(
        g,
        "us.f8889.nonqualified_tax",
        "Additional 20% tax on HSA distributions not used for qualified medical expenses",
        "Sum of taxpayer and spouse 20% Form 8889 line 17b additional tax (-> Schedule 2 line 13c)",
        CITE,
        &["us.f8889.taxpayer.l17b", "us.f8889.spouse.l17b"],
        |c| c.get_money("us.f8889.taxpayer.l17b") + c.get_money("us.f8889.spouse.l17b"),
    )?;

    Ok(())
}
