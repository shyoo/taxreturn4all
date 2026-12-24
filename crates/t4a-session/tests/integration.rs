#[path = "suite/amend_1040x.rs"]
mod amend_1040x;
#[path = "suite/dependent_care_p09.rs"]
mod dependent_care_p09;
#[path = "suite/dependent_parent_p08.rs"]
mod dependent_parent_p08;
#[path = "suite/education_p10.rs"]
mod education_p10;
#[path = "suite/eic_agi_pilot.rs"]
mod eic_agi_pilot;
#[path = "suite/eic_shared_boundaries.rs"]
mod eic_shared_boundaries;
#[path = "suite/export_form_gating.rs"]
mod export_form_gating;
#[path = "suite/filing_export.rs"]
mod filing_export;
#[path = "suite/form_descriptions_audit.rs"]
mod form_descriptions_audit;
#[path = "suite/household_p07.rs"]
mod household_p07;
#[path = "suite/multi_state_export.rs"]
mod multi_state_export;
#[path = "suite/ny_export.rs"]
mod ny_export;
#[path = "suite/rental_export.rs"]
mod rental_export;
#[path = "suite/repeat_groups.rs"]
mod repeat_groups;
#[path = "suite/session_tests.rs"]
mod session_tests;
#[path = "suite/state_pdf_batch1.rs"]
mod state_pdf_batch1;
#[path = "suite/state_pdf_batch2.rs"]
mod state_pdf_batch2;
#[path = "suite/state_pdf_batch3.rs"]
mod state_pdf_batch3;
#[path = "suite/state_pdf_batch4.rs"]
mod state_pdf_batch4;
#[path = "suite/state_pdf_batch5.rs"]
mod state_pdf_batch5;
#[path = "suite/state_pdf_batch6.rs"]
mod state_pdf_batch6;
#[path = "suite/ty2025_diff_fixes.rs"]
mod ty2025_diff_fixes;
#[path = "suite/ty2026_forms_audit.rs"]
mod ty2026_forms_audit;
#[path = "suite/ty2026_session.rs"]
mod ty2026_session;
#[path = "suite/wave4_export.rs"]
mod wave4_export;
#[path = "suite/wave5_export.rs"]
mod wave5_export;

pub(crate) fn skip_if_missing_cached_blank(err: &t4a_session::SessionError, context: &str) -> bool {
    let require = std::env::var("T4A_REQUIRE_RESEARCH_CACHE").is_ok_and(|v| v == "1");
    if !require && err.to_string().contains("is not downloaded yet") {
        eprintln!("skipping {context}: {err}");
        return true;
    }
    false
}
