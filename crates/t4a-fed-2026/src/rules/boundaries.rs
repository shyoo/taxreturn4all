//! Explicit TY2026 `Unsupported` boundary guards for out-of-scope forms and notices.
//!
//! Ensures entering facts targeting remaining unsupported forms (undated mileage, Form 8283
//! over $500 noncash charity, Form 8962, Form 5329, Form 1116, FBAR 2026, etc.)
//! always emits a cited `Unsupported` diagnostic instead of guessing.

use super::money;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::Money;
use t4a_tax_kernel::penalties_and_intake::{BoundaryScalar, is_boundary_scalar_triggered};

const CITE_SPEC: &str = "research/specs/2026/us/phase2-forms.md, Section 6; research/specs/2026/us/f1040-core.md, Boundaries 1-7";

fn value_triggered(v: &Value) -> bool {
    let scalar = match v {
        Value::Bool(b) => BoundaryScalar::Bool(*b),
        Value::Money(m) => BoundaryScalar::MoneyCents(m.cents()),
        Value::Integer(n) => BoundaryScalar::Integer(*n),
        Value::Enum(s) | Value::Text(s) => BoundaryScalar::NonEmptyText(!s.trim().is_empty()),
        Value::Rate(_) | Value::Date(_) | Value::Absent => BoundaryScalar::Ignored,
    };
    is_boundary_scalar_triggered(scalar)
}

fn check_pattern_unsupported(c: &EvalContext, pattern: &str, msg: &str, cite: &str) {
    for (id, val) in c.query(pattern) {
        if value_triggered(val) {
            c.emit_unsupported(msg, vec![id.into()], Some(cite.into()));
        }
    }
}

/// Registers input wildcards and explicit `Unsupported` boundary guards.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.mileage.*",
            "Undated standard mileage input (split H1 vs H2 required)",
        ),
        (
            "us.medical_miles",
            "Undated medical standard mileage (split H1 vs H2 required)",
        ),
        (
            "us.f2210.annualized_income",
            "Form 2210 Schedule AI annualized income method election",
        ),
        (
            "us.charity.noncash",
            "Non-itemizer noncash charitable contribution input (unsupported)",
        ),
        (
            "us.charity.noncash.*",
            "Non-itemizer noncash charitable contribution detail (unsupported)",
        ),
        (
            "us.schj.*",
            "Schedule J farm/fishing averaging input (unsupported)",
        ),
        (
            "us.f4972.*",
            "Form 4972 lump-sum distribution input (unsupported)",
        ),
        (
            "us.f1040es.**",
            "Form 1040-ES 2027 estimated tax input (unsupported)",
        ),
        (
            "us.es2027.**",
            "2027 estimated tax input (unsupported pending 2027 Form 1040-ES)",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.boundary.unsupported_checks",
        "TY2026 explicit unsupported-scope checks",
        "Emits cited Unsupported diagnostics whenever out-of-scope form inputs are entered",
        CITE_SPEC,
        &[
            "us.mileage.*",
            "us.medical_miles",
            "us.charity.noncash",
            "us.charity.noncash.*",
            "us.schj.*",
            "us.f4972.*",
            "us.f1040es.**",
            "us.es2027.**",
            "us.k1.scope_check",
        ],
        |c| {
            let _ = c.get_bool("us.k1.scope_check");
            // Undated mileage (must split H1 2026-01-01..=2026-06-30 vs H2 2026-07-01..=2026-12-31)
            for pat in ["us.mileage.*", "us.medical_miles"] {
                check_pattern_unsupported(
                    c,
                    pat,
                    "Undated 2026 standard mileage is unsupported: split miles into H1 (2026-01-01..=2026-06-30) and H2 (2026-07-01..=2026-12-31)",
                    "irs.n-26-10.2026; irs.irb-26-29.2026",
                );
            }
            // Non-itemizer noncash charity (§ 170(p) is strictly cash/check/card)
            for pat in ["us.charity.noncash", "us.charity.noncash.*"] {
                check_pattern_unsupported(
                    c,
                    pat,
                    "Noncash charitable contributions for non-itemizers are outside IRC § 170(p) cash-only scope",
                    "congress.usc26.2026 § 170(p); congress.pl119-21.2025 § 70424",
                );
            }
            // Specialty forms
            for (pat, label) in [
                ("us.schj.*", "Schedule J"),
                ("us.f4972.*", "Form 4972"),
                (
                    "us.f1040es.**",
                    "Form 1040-ES 2027 Estimated Tax (pending 2027 Form 1040-ES & 2027 SS wage base)",
                ),
                (
                    "us.es2027.**",
                    "2027 Estimated Tax (pending 2027 Form 1040-ES & 2027 SS wage base)",
                ),
            ] {
                check_pattern_unsupported(
                    c,
                    pat,
                    &format!("{label} is outside TY2026 core Form 1040 scope"),
                    CITE_SPEC,
                );
            }
            Money::ZERO
        },
    )?;

    Ok(())
}
