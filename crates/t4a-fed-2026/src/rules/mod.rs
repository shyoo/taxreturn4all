//! TY2026 federal tax rule modules and unified graph helpers.

pub mod boundaries;
pub mod capital;
pub mod document_fields;
pub mod documents;
pub mod eic;
pub mod f1040;
pub mod f1116;
pub mod f2210;
pub mod f2441;
pub mod f2555;
pub mod f4562;
pub mod f461;
pub mod f4797;
pub mod f5329;
pub mod f5695;
pub mod f6251;
pub mod f7206;
pub mod f8283;
pub mod f8582;
pub mod f8615;
pub mod f8812;
pub mod f8814;
pub mod f8829;
pub mod f8839;
pub mod f8863;
pub mod f8880;
pub mod f8889;
pub mod f8959;
pub mod f8960;
pub mod f8962;
pub mod f8995;
pub mod f8995a;
pub mod fbar;
pub mod filing_status;
pub mod foreign_tax_credit;
pub mod interview_catalog;
pub mod k1;
pub mod retirement;
pub mod sch1;
pub mod sch1a;
pub mod sch2;
pub mod sch3;
pub mod scha;
pub mod schai;
pub mod schb;
pub mod schc;
pub mod sche;
pub mod schh;
pub mod schse;
pub mod ss_benefits;
pub mod standard_deduction;

use t4a_graph::{Citation, Date, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{FilingStatus, InterviewRegistry};
use t4a_money::{Money, Rate};

/// Parses `us.filing_status` from `c`, defaulting to [`FilingStatus::Single`] if unset/unrecognized.
pub fn status(c: &EvalContext) -> FilingStatus {
    c.get_str("us.filing_status")
        .and_then(|s| s.parse().ok())
        .unwrap_or(FilingStatus::Single)
}

/// Returns the calendar day immediately following `d`.
pub fn next_day(d: Date) -> Date {
    let leap = (d.year % 4 == 0 && d.year % 100 != 0) || (d.year % 400 == 0);
    let max_day = match d.month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 31,
    };
    if d.day < max_day {
        Date::new(d.year, d.month, d.day + 1)
    } else if d.month < 12 {
        Date::new(d.year, d.month + 1, 1)
    } else {
        Date::new(d.year + 1, 1, 1)
    }
}

/// IRS statutory day-before-birthday age attainment rule (`§§ 63(f), 151(d)(5), 219(b)(5), 223(b)(3)`).
///
/// For living taxpayers, returns `true` iff `dob.age_on(2027, 1, 1) >= target_age`
/// (e.g., age 65+ iff `dob < 1962-01-02`; age 55+ HSA iff `dob < 1972-01-02`; age 50+ IRA iff `dob < 1977-01-02`).
/// For decedents dying in TY2026, tests attainment by the day of death (`next_day(death)`).
pub fn attained_age_by_year_end(dob: Date, death_2026: Option<Date>, target_age: i32) -> bool {
    let check_on = death_2026
        .filter(|d| d.year == crate::TAX_YEAR)
        .map_or(crate::NEXT_YEAR_JAN1, next_day);
    dob.age_on(check_on.year, check_on.month, check_on.day) >= target_age
}

/// Anniversary age rule (`Rev. Rul. 2003-72`) used for CTC under-17 (`§ 24(c)(1)`),
/// qualifying child age tests (`§ 152(c)`), and EITC (`§ 32`).
pub fn anniversary_age_at_year_end(dob: Date, death_2026: Option<Date>) -> i32 {
    let check_on = death_2026
        .filter(|d| d.year == crate::TAX_YEAR)
        .unwrap_or(crate::YEAR_END);
    dob.age_on(check_on.year, check_on.month, check_on.day)
}

/// Reads optional `date_of_death` for `"taxpayer"` or `"spouse"`.
pub fn person_death_date(c: &EvalContext, person: &str) -> Option<Date> {
    let primary = c.get_date(&format!("us.{person}.date_of_death"));
    if primary.is_some() {
        return primary;
    }
    if person == "spouse" {
        return c.get_date("us.taxpayer.spouse_date_of_death");
    }
    None
}

/// Reads the owner tag on document root `prefix` (`taxpayer` or `spouse`, defaulting to `taxpayer`).
pub fn doc_owner_matches(c: &EvalContext, doc_root: &str, person: &str) -> bool {
    let owner = c
        .get_str(&format!("{doc_root}.owner"))
        .unwrap_or("taxpayer");
    if person == "taxpayer" {
        owner != "spouse"
    } else {
        owner == "spouse"
    }
}

/// Registers a derived money node rounded to whole dollars (`ROUND_HALF_UP`).
pub fn money<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> Money + Send + Sync + 'static,
{
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        desc,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).into()).collect(),
        move |c| Value::Money(f(c).round_dollars()),
    ))
}

/// Registers a derived money node preserving exact intermediate value without dollar rounding.
pub fn money_exact<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> Money + Send + Sync + 'static,
{
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        desc,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).into()).collect(),
        move |c| Value::Money(f(c)),
    ))
}

/// Registers a derived boolean node.
pub fn bool_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> bool + Send + Sync + 'static,
{
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        desc,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).into()).collect(),
        move |c| Value::Bool(f(c)),
    ))
}

/// Registers a derived integer node.
pub fn int_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> i64 + Send + Sync + 'static,
{
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        desc,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).into()).collect(),
        move |c| Value::Integer(f(c)),
    ))
}

/// Registers a derived text/enum node.
pub fn text_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> String + Send + Sync + 'static,
{
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        desc,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).into()).collect(),
        move |c| Value::Enum(f(c)),
    ))
}

/// Registers an exact copy of another money node.
pub fn copy(g: &mut Graph, id: &str, src: &str, cite: &str) -> Result<(), GraphError> {
    let s = src.to_string();
    money(
        g,
        id,
        id,
        &format!("Copy of {src}"),
        cite,
        &[src],
        move |c| c.get_money(&s),
    )
}

/// Registers the sum of money nodes `deps`.
pub fn sum(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
) -> Result<(), GraphError> {
    let own: Vec<String> = deps.iter().map(|d| (*d).into()).collect();
    money(g, id, label, desc, cite, deps, move |c| {
        own.iter().map(|d| c.get_money(d)).sum()
    })
}

/// Emits a cited `Unsupported` diagnostic referencing `field_id`.
pub fn unsupported(c: &EvalContext, field_id: &str, cite: &str) {
    c.emit_unsupported(
        format!("{field_id} requires tax rules outside the TY2026 core Form 1040 scope"),
        vec![field_id.into()],
        Some(cite.into()),
    );
}

/// Registers `max(0, a - b)` rounded to whole dollars.
pub fn difference(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    a: &str,
    b: &str,
) -> Result<(), GraphError> {
    let (aa, bb) = (a.to_string(), b.to_string());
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

/// Registers `min(a, b)` rounded to whole dollars.
pub fn minimum(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    a: &str,
    b: &str,
) -> Result<(), GraphError> {
    let (aa, bb) = (a.to_string(), b.to_string());
    money(
        g,
        id,
        label,
        &format!("min({a}, {b})"),
        cite,
        &[a, b],
        move |c| c.get_money(&aa).min(c.get_money(&bb)),
    )
}

/// Registers a general derived node returning a [`Value`].
pub fn node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> Value + Send + Sync + 'static,
{
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        desc,
        vec![Citation::new(cite)],
        deps.iter().map(|s| (*s).into()).collect(),
        f,
    ))
}

/// Multiplies `Money` by a signed integer factor.
pub fn times(m: Money, n: i64) -> Money {
    Money::from_cents(m.cents() * n)
}

/// Exact rational sum of `(miles, rate_per_mile)` pairs, rounded half-away-from-zero to whole dollars.
pub fn sum_mileage_dollars(miles_h1: i64, rate_h1: Rate, miles_h2: i64, rate_h2: Rate) -> Money {
    let m1 = miles_h1.max(0);
    let m2 = miles_h2.max(0);
    if m1 == 0 && m2 == 0 {
        return Money::ZERO;
    }
    let r1 = rate_h1 * Rate::new(i128::from(m1), 1);
    let r2 = rate_h2 * Rate::new(i128::from(m2), 1);
    let total_num = r1.numerator() * r2.denominator() + r2.numerator() * r1.denominator();
    let total_den = r1.denominator() * r2.denominator();
    Money::from_dollars(1).mul_rate_dollars(Rate::new(total_num, total_den))
}

/// Requires an explicit `true` confirmation for credit eligibility; emits an error when absent.
pub fn require_credit_confirmation(c: &EvalContext, id: &str, cite: &str) -> bool {
    match c.get(id).as_bool() {
        Some(true) => true,
        Some(false) => false,
        None => {
            c.emit_error(
                format!("Confirm eligibility fact {id} before claiming this credit"),
                vec![id.into()],
                Some(cite.into()),
            );
            false
        }
    }
}

/// Registers all TY2026 federal tax rule modules and populates the interview registry.
pub fn register(graph: &mut Graph, interview: &mut InterviewRegistry) -> Result<(), GraphError> {
    graph.register_batch(|graph| {
        document_fields::register_inputs(graph);
        filing_status::register(graph)?;
        documents::register(graph)?;
        k1::register(graph)?;
        schb::register(graph)?;
        fbar::register(graph)?;
        f4797::register(graph)?;
        capital::register(graph)?;
        f4562::register(graph)?;
        f8829::register(graph)?;
        schc::register(graph)?;
        sche::register(graph)?;
        f8582::register(graph)?;
        schse::register(graph)?;
        f7206::register(graph)?;
        f8889::register(graph)?;
        f8962::register(graph)?;
        retirement::register(graph)?;
        ss_benefits::register(graph)?;
        sch1::register(graph)?;
        standard_deduction::register(graph)?;
        sch1a::register(graph)?;
        f8995::register(graph)?;
        f8995a::register(graph)?;
        f2555::register(graph)?;
        f8283::register(graph)?;
        scha::register(graph)?;
        f8615::register(graph)?;
        f1040::register(graph)?;
        f8959::register(graph)?;
        f8960::register(graph)?;
        f6251::register(graph)?;
        f1116::register(graph)?;
        foreign_tax_credit::register(graph)?;
        f8880::register(graph)?;
        f5329::register(graph)?;
        schh::register(graph)?;
        sch2::register(graph)?;
        f2441::register(graph)?;
        f8863::register(graph)?;
        f5695::register(graph)?;
        f8839::register(graph)?;
        sch3::register(graph)?;
        f8812::register(graph)?;
        f461::register(graph)?;
        f8814::register(graph)?;
        eic::register(graph)?;
        f2210::register(graph)?;
        schai::register(graph)?;
        boundaries::register(graph)?;
        Ok(())
    })?;
    interview_catalog::register_interview(interview);
    fbar::interview(interview);
    Ok(())
}
