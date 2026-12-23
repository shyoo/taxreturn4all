//! Form FTB 3532, Head of Household Filing Status Schedule (2025).
//!
//! Spec: `research/specs/2025/ca/ftb3532.md`. FTB 540 Booklet (2025) p.5 and the FTB 3532
//! instructions (General Information) deny HOH status without a completed FTB 3532, so every
//! California HOH return carries one. Lines are blank on any other filing status.
use crate::rules::{STATUS, node, status};
use crate::{FilingStatus, Params};
use t4a_graph::{Date, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::Money;

const FORM: &str = "FTB 540 Booklet (2025) p.5, Head of Household; FTB 3532 instructions (2025), General Information";
const PART_I: &str = "FTB 3532 (2025) Part I line 1; FTB 3532 instructions (2025) Part I, Line 1";
const SIX_MONTHS: &str = "FTB 3532 instructions (2025) Part I, Line 1 (Considered Unmarried) and Line 5: a filer married at year end who lived with the spouse/RDP at any time during the last six months cannot qualify";
const PART_II: &str = "FTB 3532 (2025) Part II line 2; FTB 3532 instructions (2025) Part II, Line 2; FTB Pub 1540 (2025) p.7, List of Relatives";
const PART_III: &str =
    "FTB 3532 (2025) Part III line 3; FTB 3532 instructions (2025) Part III, Line 3";
const LINE_4: &str = "FTB 3532 (2025) line 4; FTB 3532 instructions (2025) Line 4, Gross Income; FTB Pub 1540 (2025) p.7, Gross Income Test";
const LINE_5: &str =
    "FTB 3532 (2025) line 5; FTB 3532 instructions (2025) Line 5, More Than Half the Year";
const PARENT: &str = "FTB Pub 1540 (2025) p.6, Parent/Stepparent (Father or Mother)";
const ALIEN: &str =
    "FTB 3532 instructions (2025) B. Qualifications; FTB Pub 1540 (2025) p.6, Nonresident Alien";
const PERSON_CHOICE: &str = "FTB 3532 (2025) Part III line 3 names one qualifying person; the default (first listed qualifying person) is a presentation choice, not a tax rule";

/// Part I boxes, in form order, with the `ca.ftb3532.marital_status` value that checks each.
pub const MARITAL_BOXES: [(&str, &str, &str); 6] = [
    ("not_married", "l1a", "Not legally married/RDP during 2025"),
    (
        "surviving_spouse",
        "l1b",
        "Surviving spouse/RDP (spouse/RDP died before 01/01/2025)",
    ),
    ("annulled", "l1c", "Marriage/RDP was annulled"),
    (
        "final_decree",
        "l1d",
        "Final decree of divorce, legal separation, dissolution, or termination by 12/31/2025",
    ),
    (
        "married_lived_apart",
        "l1e",
        "Legally married/RDP and did not live with spouse/RDP during 2025",
    ),
    (
        "married_lived_together",
        "l1f",
        "Legally married/RDP and lived with spouse/RDP during 2025",
    ),
];

/// Part II boxes from the federal relationship enum (research/specs/2025/us/filing-status-dependents.md).
/// Every enum value a qualifying person can have maps to exactly one box.
fn relationship_box(relationship: &str) -> Option<&'static str> {
    Some(match relationship {
        "son" | "daughter" | "stepchild" => "l2a",
        "grandchild" | "brother" | "sister" | "half_sibling" | "step_sibling" | "niece"
        | "nephew" => "l2b",
        "foster_child" => "l2c",
        "parent" => "l2d",
        "grandparent" | "aunt" | "uncle" | "in_law" => "l2e",
        _ => return None,
    })
}

/// Line 1f: up to two lived-together periods print; a third is Unsupported.
const PERIODS: usize = 2;

const DEPS: &[&str] = &[
    "ca.filing_status",
    "us.filing_status",
    "ca.ftb3532.marital_status",
    "ca.ftb3532.lived_together.0.from",
    "ca.ftb3532.lived_together.0.to",
    "ca.ftb3532.lived_together.1.from",
    "ca.ftb3532.lived_together.1.to",
    "ca.ftb3532.lived_together.2.from",
    "ca.ftb3532.lived_together.2.to",
    "ca.ftb3532.qualifying_person",
    "ca.ftb3532.person.*.days",
    "us.taxpayer.marital_status_dec31",
    "us.taxpayer.spouse_lived_in_home_last_6_months",
    "us.hoh.qualifying_people",
    "us.person.*.**",
];

/// Everything printed on the schedule. `None` fields print blank.
#[derive(Default)]
struct Schedule {
    marital: Option<&'static str>,
    periods: Vec<(Date, Date)>,
    person: Option<usize>,
    relationship: Option<&'static str>,
    dob: Option<Date>,
    /// "If your qualifying person is age 19 or older in 2025, go to line 3a. If not, go to line 4."
    answers_3a_3b: bool,
    student_under_24: bool,
    disabled: bool,
    gross_income: Option<Money>,
    days: Option<i64>,
}

/// Diagnostics are raised only by `ca.f3532.check` (`emit`), so they appear once.
struct Diag<'a> {
    c: &'a EvalContext<'a>,
    emit: bool,
}

impl Diag<'_> {
    fn error(&self, message: String, id: &str, cite: &str) {
        if self.emit {
            self.c
                .emit_error(message, vec![id.into()], Some(cite.into()));
        }
    }
    fn unsupported(&self, message: String, id: &str, cite: &str) {
        if self.emit {
            self.c
                .emit_unsupported(message, vec![id.into()], Some(cite.into()));
        }
    }
}

fn mmddyyyy(d: Date) -> String {
    format!("{:02}/{:02}/{:04}", d.month, d.day, d.year)
}

fn schedule(c: &EvalContext, emit: bool) -> Option<Schedule> {
    if status(c) != FilingStatus::Hoh {
        return None;
    }
    let d = Diag { c, emit };
    let mut out = Schedule::default();
    let married = part_i(c, &d, &mut out);
    let listed: Vec<(usize, bool)> = c
        .get_str("us.hoh.qualifying_people")
        .unwrap_or_default()
        .split(',')
        .filter_map(|entry| {
            let (index, kind) = entry.split_once(':')?;
            Some((index.parse().ok()?, kind == "qc"))
        })
        .collect();
    let chosen = c.get("ca.ftb3532.qualifying_person");
    let person = if chosen.is_absent() {
        listed.first().map(|(index, _)| *index)
    } else {
        match chosen.as_integer().and_then(|n| usize::try_from(n).ok()) {
            Some(n) => Some(n),
            None => {
                d.error(
                    "FTB 3532 qualifying person must be a listed person's number (0 for the first)"
                        .into(),
                    "ca.ftb3532.qualifying_person",
                    PERSON_CHOICE,
                );
                return Some(out);
            }
        }
    };
    let Some(n) = person else {
        d.error(
            "Head of household needs a qualifying person for FTB 3532 Part III; no listed person passes the qualifying child or qualifying relative tests".into(),
            "ca.ftb3532.qualifying_person",
            PART_II,
        );
        return Some(out);
    };
    out.person = Some(n);
    part_ii_iii(c, &d, &mut out, n, &listed, married);
    Some(out)
}

/// Part I. Returns whether the filer was married/RDP at year end (box 1e or 1f).
fn part_i(c: &EvalContext, d: &Diag, out: &mut Schedule) -> bool {
    let federal = c.get_str("us.taxpayer.marital_status_dec31");
    // Only "never married" answers line 1 unambiguously; every other federal status fits
    // more than one box (an annulment, a final decree, a spouse who died, living apart).
    let value = c
        .get_str("ca.ftb3532.marital_status")
        .or(if federal == Some("never_married") {
            Some("not_married")
        } else {
            None
        });
    let Some(value) = value else {
        d.error(
            "FTB 3532 line 1: choose the marital status box that applies (only a never-married filer defaults to box 1a)".into(),
            "ca.ftb3532.marital_status",
            PART_I,
        );
        return false;
    };
    let Some(&(_, line, _)) = MARITAL_BOXES.iter().find(|(v, _, _)| *v == value) else {
        d.error(
            format!("FTB 3532 line 1: unknown marital status {value:?}"),
            "ca.ftb3532.marital_status",
            PART_I,
        );
        return false;
    };
    out.marital = Some(line);
    let married = matches!(line, "l1e" | "l1f");
    let conflict = match federal {
        Some("married") => !married,
        Some("never_married" | "unmarried" | "divorced" | "legally_separated") => married,
        _ => false,
    };
    if conflict {
        d.error(
            format!(
                "FTB 3532 line 1 box {} conflicts with the federal year-end marital status",
                &line[1..]
            ),
            "ca.ftb3532.marital_status",
            PART_I,
        );
    }
    if married && c.get_bool("us.taxpayer.spouse_lived_in_home_last_6_months") {
        d.error(
            "A filer married at year end whose spouse lived in the home during the last six months of 2025 cannot use head of household".into(),
            "us.taxpayer.spouse_lived_in_home_last_6_months",
            SIX_MONTHS,
        );
    }
    if line == "l1f" {
        let last_six_months = Date::new(2025, 7, 1);
        for i in 0..PERIODS {
            let from_id = format!("ca.ftb3532.lived_together.{i}.from");
            let to_id = format!("ca.ftb3532.lived_together.{i}.to");
            match (c.get_date(&from_id), c.get_date(&to_id)) {
                (None, None) if i == 0 => d.error(
                    "FTB 3532 line 1f: enter the From and To dates you lived with your spouse/RDP"
                        .into(),
                    &from_id,
                    PART_I,
                ),
                (None, None) => {}
                (Some(from), Some(to)) if from <= to && from.year == 2025 && to.year == 2025 => {
                    if to >= last_six_months {
                        d.error(
                            "Living with your spouse/RDP after June 30, 2025 rules out head of household".into(),
                            &to_id,
                            SIX_MONTHS,
                        );
                    }
                    out.periods.push((from, to));
                }
                _ => d.error(
                    format!(
                        "FTB 3532 line 1f period {}: enter both dates, in 2025, From on or before To",
                        i + 1
                    ),
                    &from_id,
                    PART_I,
                ),
            }
        }
        let extra = format!("ca.ftb3532.lived_together.{PERIODS}");
        if !c.get(&format!("{extra}.from")).is_absent()
            || !c.get(&format!("{extra}.to")).is_absent()
        {
            d.unsupported(
                "FTB 3532 line 1f has room for two lived-together periods; more need a statement that is not implemented".into(),
                &format!("{extra}.from"),
                PART_I,
            );
        }
    }
    married
}

fn part_ii_iii(
    c: &EvalContext,
    d: &Diag,
    out: &mut Schedule,
    n: usize,
    listed: &[(usize, bool)],
    married: bool,
) {
    let p = format!("us.person.{n}.");
    let Some(relationship) = c.get_str(&format!("{p}relationship")) else {
        d.error(
            format!("FTB 3532 qualifying person {n} has no relationship entered"),
            &format!("{p}relationship"),
            PART_II,
        );
        return;
    };
    let Some(line) = relationship_box(relationship) else {
        d.error(
            format!(
                "FTB 3532 Part II: a qualifying person must be related to you; {relationship:?} cannot qualify you for head of household"
            ),
            &format!("{p}relationship"),
            PART_II,
        );
        return;
    };
    out.relationship = Some(line);
    if married && !matches!(line, "l2a" | "l2c") {
        d.error(
            "A married filer is considered unmarried only when the qualifying person is a son, daughter, stepchild, adopted child or eligible foster child".into(),
            &format!("{p}relationship"),
            PART_I,
        );
    }
    let mut reported = false;
    if c.get_str(&format!("{p}citizenship")) == Some("other") {
        d.unsupported(
            "A qualifying person who is not a U.S. citizen, national or resident of the U.S., Canada or Mexico is not supported".into(),
            &format!("{p}citizenship"),
            ALIEN,
        );
        reported = true;
    }
    let qualifying_child = listed.iter().any(|(i, qc)| *i == n && *qc);
    let gross = c.get(&format!("{p}gross_income")).as_money();
    let limit = Params::load()
        .hoh_schedule
        .qualifying_relative_gross_income_limit;
    match gross {
        None => d.error(
            "FTB 3532 line 4: enter the qualifying person's 2025 gross income, including zero"
                .into(),
            &format!("{p}gross_income"),
            LINE_4,
        ),
        Some(amount) if !qualifying_child && amount >= limit => {
            d.error(
                format!(
                    "FTB 3532 line 4: a qualifying relative's gross income must be less than ${}",
                    limit.cents() / 100
                ),
                &format!("{p}gross_income"),
                LINE_4,
            );
            reported = true;
        }
        Some(_) => {}
    }
    out.gross_income = gross.map(Money::round_dollars);
    let Some(dob) = c.get_date(&format!("{p}dob")) else {
        d.error(
            "FTB 3532 line 3: enter the qualifying person's date of birth".into(),
            &format!("{p}dob"),
            PART_III,
        );
        return;
    };
    out.dob = Some(dob);
    let age = dob.age_on(2025, 12, 31);
    if age >= 19 {
        out.answers_3a_3b = true;
        out.student_under_24 = age < 24 && c.get_bool(&format!("{p}is_full_time_student"));
        out.disabled = c.get_bool(&format!("{p}is_permanently_totally_disabled"));
    }
    let hoh = &Params::load().hoh_schedule;
    let days_id = format!("ca.ftb3532.person.{n}.days");
    let days = c.get(&days_id).as_integer().or_else(|| {
        (c.get_integer(&format!("{p}months_lived_with_taxpayer")) == 12
            || dob.year == 2025
            || c.get_bool(&format!("{p}residency_birth_death_exception_confirmed")))
        .then_some(hoh.days_in_year)
    });
    let parent = relationship == "parent";
    match days {
        Some(days) if !(0..=hoh.days_in_year).contains(&days) => d.error(
            format!("FTB 3532 line 5: days must be 0 to {}", hoh.days_in_year),
            &days_id,
            LINE_5,
        ),
        Some(days) if days >= hoh.more_than_half_year_days => out.days = Some(days),
        _ if parent => {
            d.unsupported(
                "A parent who did not live with you more than half the year can qualify you under FTB Pub 1540's parent rule; FTB 3532 line 5 for that case is not supported".into(),
                &days_id,
                PARENT,
            );
            out.days = days;
            reported = true;
        }
        Some(days) => {
            d.error(
                format!(
                    "FTB 3532 line 5: the qualifying person must live with you more than half the year ({} days or more)",
                    hoh.more_than_half_year_days
                ),
                &days_id,
                LINE_5,
            );
            out.days = Some(days);
            reported = true;
        }
        None => d.error(
            "FTB 3532 line 5: enter the number of days the qualifying person lived with you in 2025"
                .into(),
            &days_id,
            LINE_5,
        ),
    }
    if !reported && !listed.iter().any(|(i, _)| *i == n) {
        d.error(
            format!(
                "Person {n} does not pass the qualifying child or qualifying relative tests, so cannot be the FTB 3532 qualifying person"
            ),
            "ca.ftb3532.qualifying_person",
            PART_II,
        );
    }
}

fn line(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    f: impl Fn(&Schedule) -> Value + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, DEPS, move |c| {
        schedule(c, false).map_or(Value::Absent, |s| f(&s))
    })
}

fn checkbox(value: bool) -> Value {
    Value::Bool(value)
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "ca.f3532.required",
        "FTB 3532 required",
        "Head of household filing status (Form 540 line 4)",
        FORM,
        STATUS,
        |c| Value::Bool(status(c) == FilingStatus::Hoh),
    )?;
    node(
        g,
        "ca.f3532.check",
        "FTB 3532 completeness",
        "Raises every missing or disqualifying FTB 3532 entry",
        FORM,
        DEPS,
        |c| Value::Bool(schedule(c, true).is_some()),
    )?;
    for (_, suffix, label) in MARITAL_BOXES {
        line(
            g,
            &format!("ca.f3532.{suffix}"),
            label,
            "ca.ftb3532.marital_status; never_married federal status defaults to 1a",
            PART_I,
            move |s| checkbox(s.marital == Some(suffix)),
        )?;
    }
    for i in 0..PERIODS {
        for (end, pick) in [("from", 0), ("to", 1)] {
            line(
                g,
                &format!("ca.f3532.l1f.{i}.{end}"),
                "Line 1f lived-together date",
                "ca.ftb3532.lived_together.N.from/to (mm/dd/yyyy) when box 1f applies",
                PART_I,
                move |s| {
                    s.periods.get(i).map_or(Value::Absent, |period| {
                        let date = if pick == 0 { period.0 } else { period.1 };
                        Value::Text(mmddyyyy(date))
                    })
                },
            )?;
        }
    }
    for suffix in ["l2a", "l2b", "l2c", "l2d", "l2e"] {
        line(
            g,
            &format!("ca.f3532.{suffix}"),
            "Qualifying person relationship box",
            "us.person.N.relationship of the qualifying person",
            PART_II,
            move |s| checkbox(s.relationship == Some(suffix)),
        )?;
    }
    line(
        g,
        "ca.f3532.person",
        "FTB 3532 qualifying person",
        "ca.ftb3532.qualifying_person, else the first us.person.N in us.hoh.qualifying_people",
        PERSON_CHOICE,
        |s| {
            s.person
                .and_then(|n| i64::try_from(n).ok())
                .map_or(Value::Absent, Value::Integer)
        },
    )?;
    line(
        g,
        "ca.f3532.l3.dob",
        "Qualifying person date of birth",
        "us.person.N.dob (mm/dd/yyyy)",
        PART_III,
        |s| s.dob.map_or(Value::Absent, |d| Value::Text(mmddyyyy(d))),
    )?;
    for (suffix, answer) in [("l3a", 0), ("l3b", 1)] {
        for (choice, yes) in [("yes", true), ("no", false)] {
            line(
                g,
                &format!("ca.f3532.{suffix}.{choice}"),
                "Age-test answer",
                "Answered only when the person is 19 or older at the end of 2025: 3a full-time student under 24, 3b permanently and totally disabled",
                PART_III,
                move |s| {
                    let fact = if answer == 0 {
                        s.student_under_24
                    } else {
                        s.disabled
                    };
                    checkbox(s.answers_3a_3b && fact == yes)
                },
            )?;
        }
    }
    line(
        g,
        "ca.f3532.l4",
        "Qualifying person's gross income",
        "us.person.N.gross_income, whole dollars",
        LINE_4,
        |s| s.gross_income.map_or(Value::Absent, Value::Money),
    )?;
    line(
        g,
        "ca.f3532.l5",
        "Days the qualifying person lived with you",
        "ca.ftb3532.person.N.days; else 365 for 12 months, a 2025 birth, or a confirmed birth/death",
        LINE_5,
        |s| s.days.map_or(Value::Absent, Value::Integer),
    )
}

/// Interview questions for the `ca.ftb3532.*` inputs, shown only on an HOH return.
pub fn interview(registry: &mut InterviewRegistry) {
    let hoh = |g: &Graph| g.get_value("ca.f540.l4.hoh").as_bool() == Some(true);
    registry.register_question(
        QuestionDef::new(
            "ca.ftb3532.marital_status",
            QuestionKind::Choice,
            "california",
            "FTB 3532 line 1: your marital status",
        )
        .with_choices(
            MARITAL_BOXES
                .iter()
                .map(|(value, line, label)| Choice::new(*value, format!("{} {label}", &line[1..])))
                .collect(),
        )
        .with_help("Check one box. A never-married filer defaults to 1a. If you were married or an RDP at the end of 2025, you are considered unmarried only if your spouse/RDP did not live in your home at any time during the last six months of the year and your qualifying person is your child, stepchild, adopted child or eligible foster child. If you lived with your spouse/RDP at any time during the last six months, you cannot use head of household.")
        .with_citation(PART_I)
        .with_condition(hoh),
    );
    for i in 0..PERIODS {
        for (end, word) in [("from", "began"), ("to", "ended")] {
            registry.register_question(
                QuestionDef::new(
                    format!("ca.ftb3532.lived_together.{i}.{end}"),
                    QuestionKind::Date,
                    "california",
                    format!("FTB 3532 line 1f: period {} you lived with your spouse/RDP {word}", i + 1),
                )
                .with_help("Only for box 1f. Enter each 2025 period you lived with your spouse/RDP; the form has room for two.")
                .with_citation(PART_I)
                .with_condition(hoh),
            );
        }
    }
    registry.register_question(
        QuestionDef::new(
            "ca.ftb3532.qualifying_person",
            QuestionKind::Count,
            "california",
            "FTB 3532 Part III: which person qualifies you (0 = first person listed)",
        )
        .with_help("Leave blank to use the first listed person who is your qualifying child or qualifying relative. The person must be related to you.")
        .with_citation(PERSON_CHOICE)
        .with_condition(hoh),
    );
    registry.register_question(
        QuestionDef::new(
            "ca.ftb3532.person.*.days",
            QuestionKind::Count,
            "california",
            "FTB 3532 line 5: days person * lived with you in 2025",
        )
        .with_help("Leave blank if the person lived with you all 12 months or was born or died in 2025 (365 days). Include days of temporary absence for illness, education, business, vacation, military service or incarceration. Not married at any time in 2025: count all days the person lived with you. Divorced, legally separated or RDP terminated by December 31, or married but apart from your spouse/RDP for the last six months: add half the days you, your spouse/RDP and the person lived together to all days you and the person lived together without your spouse/RDP. More than half the year is 183 days.")
        .with_citation(LINE_5)
        .with_condition(hoh),
    );
}
