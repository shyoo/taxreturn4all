//! Page identification rules for TY2025 Batch 1–6 state forms (`forms/2025/*.fields.toml`).
#![allow(clippy::float_arithmetic)]

use crate::page_id::{PageClassification, normalize};
use crate::tokens::TextToken;

/// Classifies Batch 1–6 official 2025 state form pages using empirical 2025 scanlines,
/// form numbers, and page markers. Schedules are matched before their parent main returns.
pub(crate) fn classify_state_batch_page(
    tokens: &[TextToken],
    page_width: f32,
    page_height: f32,
) -> Option<PageClassification> {
    let min_dim = page_width.min(page_height);
    let max_dim = page_width.max(page_height);
    if !(500.0..=700.0).contains(&min_dim) || !(700.0..=900.0).contains(&max_dim) {
        return None;
    }
    let clean = normalize(tokens);
    if clean.is_empty() {
        return None;
    }

    // --- Rhode Island (check Schedule M before RI-1040) ---
    for p in 1..=2_u32 {
        if clean.contains(&format!("2510099999010{p}")) {
            return Some(PageClassification {
                form: "ri_sch_m".into(),
                form_page: p,
            });
        }
    }
    for (scan, p) in [
        ("25100199990101", 1_u32),
        ("25100199990102", 2),
        ("25100199990103", 3),
        ("25101099990101", 4),
        ("25105999990101", 5),
    ] {
        if clean.contains(scan) {
            return Some(PageClassification {
                form: "ri_1040".into(),
                form_page: p,
            });
        }
    }

    // --- Delaware (check PIT-RSS schedules before PIT-RES return) ---
    for p in 1..=3_u32 {
        if clean.contains(&format!("dfpitrss20250{p}9999v1")) {
            return Some(PageClassification {
                form: "de_pitrss".into(),
                form_page: p,
            });
        }
    }
    for p in 1..=3_u32 {
        if clean.contains(&format!("dfpitres20250{p}9999v1")) {
            return Some(PageClassification {
                form: "de_pitres".into(),
                form_page: p,
            });
        }
    }

    // --- District of Columbia (check Schedule I and S before Form D-40) ---
    if clean.contains("ond-40line1")
        && clean.contains("vendorid0002")
        && clean.contains("additionaldepreciationandorextrairc")
    {
        return Some(PageClassification {
            form: "dc_schi".into(),
            form_page: 1,
        });
    }
    if clean.contains("5040030002")
        && clean.contains("schedulessupplementalinformationanddependents")
    {
        return Some(PageClassification {
            form: "dc_schs".into(),
            form_page: 1,
        });
    }
    if clean.contains("5040040002") && clean.contains("schedulespage2") {
        return Some(PageClassification {
            form: "dc_schs".into(),
            form_page: 2,
        });
    }
    for (scan, p) in [
        ("250400110002", 1_u32),
        ("50400120002", 2),
        ("250400130002", 3),
    ] {
        if clean.contains(scan) {
            return Some(PageClassification {
                form: "dc_d40".into(),
                form_page: p,
            });
        }
    }

    // --- Michigan (check Schedule 1, Schedule W, Form 4884 before MI-1040) ---
    if clean.contains("20250901270") {
        return Some(PageClassification {
            form: "mi_sch1".into(),
            form_page: 1,
        });
    }
    if clean.contains("20250902278") {
        return Some(PageClassification {
            form: "mi_sch1".into(),
            form_page: 2,
        });
    }
    if clean.contains("20255701279") {
        return Some(PageClassification {
            form: "mi_schedulew".into(),
            form_page: 1,
        });
    }
    if clean.contains("20250401270") {
        return Some(PageClassification {
            form: "mi_f4884".into(),
            form_page: 1,
        });
    }
    if clean.contains("20250402278") {
        return Some(PageClassification {
            form: "mi_f4884".into(),
            form_page: 2,
        });
    }
    for (scan, p) in [
        ("20250501278", 1_u32),
        ("20250502276", 2),
        ("20250503274", 3),
    ] {
        if clean.contains(scan) {
            return Some(PageClassification {
                form: "mi_mi1040".into(),
                form_page: p,
            });
        }
    }

    // --- Montana (check Schedule I before Form 2) ---
    if clean.contains("25ce0301") {
        return Some(PageClassification {
            form: "mt_sch1".into(),
            form_page: 1,
        });
    }
    if clean.contains("25ce0101") {
        return Some(PageClassification {
            form: "mt_f2".into(),
            form_page: 1,
        });
    }
    if clean.contains("25ce0201") {
        return Some(PageClassification {
            form: "mt_f2".into(),
            form_page: 2,
        });
    }

    // --- North Carolina (check Schedule S & A before D-400; TOML maps physical pages 2..=3) ---
    if clean.contains("2025n.c.itemizeddeductionsd-400schedulea") {
        return Some(PageClassification {
            form: "nc_scha".into(),
            form_page: 2,
        });
    }
    if clean.contains("2025n.c.adjustmentsforindividualsd-400schedules") {
        return Some(PageClassification {
            form: "nc_schs".into(),
            form_page: 2,
        });
    }
    if clean.contains("page2d-400sch.sweb-fill9-25") {
        return Some(PageClassification {
            form: "nc_schs".into(),
            form_page: 3,
        });
    }
    if clean.contains("web-fill9-25")
        && clean.contains("online10bentertheamountofthechilddeduction")
    {
        return Some(PageClassification {
            form: "nc_d400".into(),
            form_page: 2,
        });
    }
    if clean.contains("page2d-400web-fill9-25") {
        return Some(PageClassification {
            form: "nc_d400".into(),
            form_page: 3,
        });
    }

    // --- Alabama ---
    for (marker, p) in [
        ("25110140", 1_u32),
        ("25000240", 2),
        ("250003ds", 5),
        ("enterthisamountonform40schedulealine11c", 45),
    ] {
        if clean.contains(marker) {
            return Some(PageClassification {
                form: "al_f40".into(),
                form_page: p,
            });
        }
    }

    // --- Arkansas ---
    for (marker, p) in [
        ("2025ar1000farkansas", 1_u32),
        ("ar1000fpage2r632024", 2),
        ("ar1000fpage3r5192025", 3),
    ] {
        if clean.contains(marker) {
            return Some(PageClassification {
                form: "ar1000f".into(),
                form_page: p,
            });
        }
    }

    // --- Arizona ---
    if clean.contains("azform1402025page1of6") {
        return Some(PageClassification {
            form: "az140".into(),
            form_page: 1,
        });
    }
    if clean.contains("azform1402025page2of6") {
        return Some(PageClassification {
            form: "az140".into(),
            form_page: 2,
        });
    }

    // --- Colorado ---
    for p in 1..=7_u32 {
        if clean.contains(&format!("250104{p}9999")) {
            return Some(PageClassification {
                form: "co_dr0104".into(),
                form_page: p,
            });
        }
    }

    // --- Georgia ---
    if clean.contains("georgiaform500") && clean.contains("allpages1-5arerequiredforprocessing") {
        let p = if clean.contains("2025page1") {
            Some(1_u32)
        } else if clean.contains("page2georgiaform500") {
            Some(2)
        } else if clean.contains("page3incomestatementdetails") {
            Some(3)
        } else if clean.contains("2025page4") {
            Some(4)
        } else if clean.contains("pobox740399atlantaga30374-0399") {
            Some(5)
        } else {
            None
        };
        if let Some(form_page) = p {
            return Some(PageClassification {
                form: "ga_f500".into(),
                form_page,
            });
        }
    }

    // --- Hawaii ---
    for p in 1..=4_u32 {
        if clean.contains(&format!("n11f2025a0{p}vid01idno01")) {
            return Some(PageClassification {
                form: "hi_n11".into(),
                form_page: p,
            });
        }
    }

    // --- Iowa ---
    if clean.contains("2025ia1040iowaindividualincometaxreturn") {
        return Some(PageClassification {
            form: "ia_1040".into(),
            form_page: 1,
        });
    }
    for p in 2..=6_u32 {
        if clean.contains(&format!("25410010{p}9999")) {
            return Some(PageClassification {
                form: "ia_1040".into(),
                form_page: p,
            });
        }
    }

    // --- Idaho ---
    if clean.contains("8734form402025individualincometaxreturn") {
        return Some(PageClassification {
            form: "id40".into(),
            form_page: 1,
        });
    }
    if clean.contains("22.totalcreditsfromform39rpartdline4") {
        return Some(PageClassification {
            form: "id40".into(),
            form_page: 2,
        });
    }
    if clean.contains("42.parentalchoicetaxcredit") {
        return Some(PageClassification {
            form: "id40".into(),
            form_page: 3,
        });
    }

    // --- Illinois ---
    if clean.contains("illinoisdepartmentofrevenue") && clean.contains("2025formil-1040") {
        return Some(PageClassification {
            form: "il1040".into(),
            form_page: 1,
        });
    }
    if clean.contains("24totaltaxfrompage1line23")
        && clean.contains("illinoisincometaxwithheld.attachsch.il-wit")
    {
        return Some(PageClassification {
            form: "il1040".into(),
            form_page: 2,
        });
    }

    // --- Indiana ---
    if clean.contains("15125111694") {
        return Some(PageClassification {
            form: "in_it40".into(),
            form_page: 1,
        });
    }
    if clean.contains("15125121694") {
        return Some(PageClassification {
            form: "in_it40".into(),
            form_page: 2,
        });
    }

    // --- Kansas ---
    if clean.contains("kansasdept.ofrevenue") && clean.contains("djhk-40donotstaple") {
        return Some(PageClassification {
            form: "ks_k40".into(),
            form_page: 1,
        });
    }
    if clean
        .contains("taxpreparersptineinorssnencloseanynecessarydocumentswiththisform.donotstaple")
    {
        return Some(PageClassification {
            form: "ks_k40".into(),
            form_page: 2,
        });
    }

    // --- Kentucky ---
    for (scan, p) in [
        ("25000142a74010-25page1of3", 1_u32),
        ("25000242a74010-25", 2),
        ("25004042a74010-25", 3),
    ] {
        if clean.contains(scan) {
            return Some(PageClassification {
                form: "ky740".into(),
                form_page: p,
            });
        }
    }

    // --- Louisiana (TOML maps physical pages 2..=5 for form pages 1..=4) ---
    for (scan, p) in [
        ("web62630", 2_u32),
        ("62631web", 3),
        ("62632web", 4),
        ("web62633", 5),
    ] {
        if clean.contains(scan) {
            return Some(PageClassification {
                form: "la_it540".into(),
                form_page: p,
            });
        }
    }

    // --- Massachusetts ---
    if clean.contains("massachusettsdepartmentofrevenue2025form1") {
        return Some(PageClassification {
            form: "ma_form1".into(),
            form_page: 1,
        });
    }
    if clean.contains("5massachusettsb") && clean.contains("3wagessalariestips") {
        return Some(PageClassification {
            form: "ma_form1".into(),
            form_page: 2,
        });
    }
    if clean.contains("25creditrecaptureamount.encloseschedulecrs") {
        return Some(PageClassification {
            form: "ma_form1".into(),
            form_page: 3,
        });
    }
    if clean.contains("402025massachusettsestimatedtaxpayments") {
        return Some(PageClassification {
            form: "ma_form1".into(),
            form_page: 4,
        });
    }

    // --- Maryland ---
    if clean.contains("md2025comrad-009marylandform502") {
        return Some(PageClassification {
            form: "md502".into(),
            form_page: 1,
        });
    }
    if clean.contains("marylandform502residentincometaxreturn2025") && clean.contains("page2") {
        return Some(PageClassification {
            form: "md502".into(),
            form_page: 2,
        });
    }
    if clean.contains("21.marylandtaxfromtaxtableorcomputationworksheet") && clean.contains("page3")
    {
        return Some(PageClassification {
            form: "md502".into(),
            form_page: 3,
        });
    }
    if clean.contains("comptrollerofmarylandrevenueadministrationdivision")
        && clean.contains("page4")
    {
        return Some(PageClassification {
            form: "md502".into(),
            form_page: 4,
        });
    }

    // --- Minnesota ---
    if clean.contains("2511112025formm1individualincometax") {
        return Some(PageClassification {
            form: "mn_m1".into(),
            form_page: 1,
        });
    }
    if clean.contains("2025m1page2") && clean.contains("mailtominnesotaindividualincometax") {
        return Some(PageClassification {
            form: "mn_m1".into(),
            form_page: 2,
        });
    }

    // --- Missouri ---
    if clean.contains("2025individualincometaxreturn-longform") && clean.contains("formmo-1040") {
        return Some(PageClassification {
            form: "mo1040".into(),
            form_page: 1,
        });
    }
    if clean.contains("totalmissouriadjustedgrossincome") {
        return Some(PageClassification {
            form: "mo1040".into(),
            form_page: 2,
        });
    }
    if clean.contains("25322030001") && clean.contains("taxseetaxchartonpage21oftheinstructions") {
        return Some(PageClassification {
            form: "mo1040".into(),
            form_page: 3,
        });
    }
    if clean.contains("ifline45orifamendedreturnline48islargerthanline36")
        && clean.contains("missourimedalofhonorfund")
    {
        return Some(PageClassification {
            form: "mo1040".into(),
            form_page: 4,
        });
    }
    if clean.contains("missouridepartmentofrevenue")
        && clean.contains("submissionofindividualincometaxreturns")
    {
        return Some(PageClassification {
            form: "mo1040".into(),
            form_page: 5,
        });
    }

    // --- Mississippi ---
    if clean.contains("fromform80-401line120") && clean.contains("mississippiincometaxwithheld") {
        return Some(PageClassification {
            form: "ms_80_105".into(),
            form_page: 1,
        });
    }
    if clean.contains("801052582000") {
        return Some(PageClassification {
            form: "ms_80_105".into(),
            form_page: 2,
        });
    }
    if clean.contains("801052583000") {
        return Some(PageClassification {
            form: "ms_80_105".into(),
            form_page: 3,
        });
    }

    // --- North Dakota ---
    if clean.contains("sfn2870212-2025formnd-12025") {
        return Some(PageClassification {
            form: "nd_nd1".into(),
            form_page: 1,
        });
    }
    if clean.contains("2025formnd-1sfn2870212-2025page2") {
        return Some(PageClassification {
            form: "nd_nd1".into(),
            form_page: 2,
        });
    }

    // --- Nebraska ---
    if clean.contains("highschooldistrictcodeamendedreturn")
        && clean.contains("1resident1farmerrancher2activ")
    {
        return Some(PageClassification {
            form: "ne_1040n".into(),
            form_page: 1,
        });
    }
    if clean.contains("page2form1040n2025page2of3") {
        return Some(PageClassification {
            form: "ne_1040n".into(),
            form_page: 2,
        });
    }
    if clean.contains("page3form1040n2025") && clean.contains("nebraskadepartmentofrevenuedor") {
        return Some(PageClassification {
            form: "ne_1040n".into(),
            form_page: 3,
        });
    }

    // --- New Jersey ---
    if clean.contains("newjerseyresidentincometaxreturn") && clean.contains("2025nj-1040") {
        return Some(PageClassification {
            form: "nj_1040".into(),
            form_page: 1,
        });
    }
    if clean.contains("statewagesfrombox16ofenclosedw-2s")
        && clean.contains("propertytaxdeductionfromworksheeth")
    {
        return Some(PageClassification {
            form: "nj_1040".into(),
            form_page: 2,
        });
    }
    if clean.contains("42.newjerseytaxableincome") && clean.contains("subtractline66fromline54") {
        return Some(PageClassification {
            form: "nj_1040".into(),
            form_page: 3,
        });
    }
    if clean.contains("68.ifthetotalonline66ismorethanline54") && clean.contains("nj.govtaxation") {
        return Some(PageClassification {
            form: "nj_1040".into(),
            form_page: 4,
        });
    }

    // --- Ohio ---
    if clean.contains("25000189") && clean.contains("2025it1040page1of2") {
        return Some(PageClassification {
            form: "oh_it1040".into(),
            form_page: 1,
        });
    }
    if clean.contains("25000289p") && clean.contains("2025it1040page2of2") {
        return Some(PageClassification {
            form: "oh_it1040".into(),
            form_page: 2,
        });
    }

    // --- Oklahoma (packet maps physical pages 42..=48) ---
    if clean.contains("oklahomaresidentincometaxreturn")
        && clean.contains("dependents-ifmorethanfourdependents")
        && clean.contains("1federaladjustedgrossincome")
    {
        return Some(PageClassification {
            form: "ok_511".into(),
            form_page: 42,
        });
    }
    if clean.contains("2025form511-residentincometaxreturn-page2") {
        return Some(PageClassification {
            form: "ok_511".into(),
            form_page: 43,
        });
    }
    if clean.contains("31paymentsandcredits(addlines21-30frompage2)")
        || (clean.contains("31paymentsandcredits")
            && clean.contains("previouslyadjustedbyoklahoma"))
    {
        return Some(PageClassification {
            form: "ok_511".into(),
            form_page: 44,
        });
    }
    if clean.contains("2025form511-residentincometaxreturn-page4") {
        return Some(PageClassification {
            form: "ok_511".into(),
            form_page: 45,
        });
    }
    if clean.contains("2025form511-residentincometaxreturn-page5") {
        return Some(PageClassification {
            form: "ok_511".into(),
            form_page: 46,
        });
    }
    if clean.contains("2025form511-residentincometaxreturn-page6") {
        return Some(PageClassification {
            form: "ok_511".into(),
            form_page: 47,
        });
    }
    if clean.contains("schedule511-hdonationsfromrefundoriginalreturnonly") {
        return Some(PageClassification {
            form: "ok_511".into(),
            form_page: 48,
        });
    }

    // --- Oregon ---
    for p in 1..=6_u32 {
        if clean.contains(&format!("004625010{p}0000")) {
            return Some(PageClassification {
                form: "or40".into(),
                form_page: p,
            });
        }
    }

    // --- Pennsylvania ---
    if clean.contains("2500110057") {
        return Some(PageClassification {
            form: "pa40".into(),
            form_page: 1,
        });
    }
    if clean.contains("2500210055") {
        return Some(PageClassification {
            form: "pa40".into(),
            form_page: 2,
        });
    }

    // --- Utah (page 2 is vector outlines in official PDF; handled via continuation in extract.rs) ---
    if clean.contains("tap.utah.gov") && clean.contains("40501") {
        return Some(PageClassification {
            form: "ut_tc40".into(),
            form_page: 1,
        });
    }

    // --- Virginia ---
    if clean.contains("2601031rev.0426web2025virginiaform760") {
        return Some(PageClassification {
            form: "va760".into(),
            form_page: 1,
        });
    }
    if clean.contains("page22025form760web") {
        return Some(PageClassification {
            form: "va760".into(),
            form_page: 2,
        });
    }

    // --- Vermont ---
    if clean.contains("vermontdepartmentoftaxes2025formin-111") && clean.contains("page1of2") {
        return Some(PageClassification {
            form: "vt_in111".into(),
            form_page: 1,
        });
    }
    if clean.contains("vermontveteransfundvermontchildrenstrustfoundation")
        && clean.contains("page20")
    {
        return Some(PageClassification {
            form: "vt_in111".into(),
            form_page: 2,
        });
    }

    // --- Wisconsin ---
    if clean.contains("wisconsinincometax20251") && clean.contains("seepage5beforeassemblingreturn")
    {
        return Some(PageClassification {
            form: "wi_form1".into(),
            form_page: 1,
        });
    }
    for p in 2..=5_u32 {
        if clean.contains(&format!("2025form1page{p}of5")) {
            return Some(PageClassification {
                form: "wi_form1".into(),
                form_page: p,
            });
        }
    }

    None
}
