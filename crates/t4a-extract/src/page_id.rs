//! Page identification and classification against official 2025 IRS and FTB forms.
#![allow(clippy::float_arithmetic)]

use crate::tokens::TextToken;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PageClassification {
    pub form: String,
    pub form_page: u32,
}

/// Normalizes text for matching signatures: lowercase, alphanumeric and dashes/dots only.
pub fn normalize(tokens: &[TextToken]) -> String {
    let mut s = String::with_capacity(tokens.len() * 8);
    for t in tokens {
        for ch in t.text.chars() {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '.' {
                s.push(ch.to_ascii_lowercase());
            }
        }
    }
    s
}

/// Classifies a page by checking token text signatures and geometry.
/// Returns None if the page is not recognised as an official form page.
pub fn classify_page(
    tokens: &[TextToken],
    page_width: f32,
    page_height: f32,
) -> Option<PageClassification> {
    if let Some(state_page) =
        crate::state_page_id::classify_state_batch_page(tokens, page_width, page_height)
    {
        return Some(state_page);
    }
    classify_us_ca_ny_page(tokens, page_width, page_height)
}

fn classify_us_ca_ny_page(
    tokens: &[TextToken],
    page_width: f32,
    page_height: f32,
) -> Option<PageClassification> {
    let candidate = classify_candidate(tokens, page_width, page_height)?;
    let clean = normalize(tokens);
    // California's printed form/page barcodes are distinctive official-form identifiers.
    let ca_barcode = match candidate.form.as_str() {
        "f540" => format!("310{}253", candidate.form_page),
        "f540nr" => format!("313{}253", candidate.form_page),
        "schca" => format!("773{}253", candidate.form_page),
        "schcanr" => format!("774{}253", candidate.form_page),
        "f3506" => format!("725{}253", candidate.form_page),
        "f3514" => format!("846{}253", candidate.form_page),
        "f3532" => format!("848{}253", candidate.form_page),
        "f3801" => format!("745{}253", candidate.form_page),
        "f3885a" => format!("763{}253", candidate.form_page),
        "f5805" => format!("767{}253", candidate.form_page),
        _ => String::new(),
    };
    if !ca_barcode.is_empty() && clean.contains(&ca_barcode) {
        return Some(candidate);
    }
    // Also support alternate barcodes for f3801 (801) and f3885a (803)
    if candidate.form == "f3801" && clean.contains(&format!("801{}253", candidate.form_page)) {
        return Some(candidate);
    }
    if candidate.form == "f3885a" && clean.contains(&format!("803{}253", candidate.form_page)) {
        return Some(candidate);
    }
    // A title mentioned in a worksheet is not proof that its coordinates match an official
    // form. Require the federal OMB heading or an edition-specific official footer.
    let header: Vec<_> = tokens
        .iter()
        .filter(|t| t.y > page_height * 0.85)
        .cloned()
        .collect();
    let footer: Vec<_> = tokens
        .iter()
        .filter(|t| t.y < page_height * 0.08)
        .cloned()
        .collect();
    let header = normalize(&header);
    let footer = normalize(&footer);
    // FTB 3532 is one page with no Side number; its footer reads "FTB 3532 2025".
    if candidate.form == "f3532" {
        return (footer.contains(FTB3532_FOOTER) || clean.contains(FTB3532_ALT_BARCODE))
            .then_some(candidate);
    }
    if candidate.form == "f3885a" {
        let p = candidate.form_page;
        let barcode1 = format!("763{p}253");
        let barcode2 = format!("803{p}253");
        let footer_header_match = if p == 1 {
            (header.contains("ftb3885a")
                || footer.contains("ftb3885a")
                || header.contains("form3885a")
                || clean.contains("formftb3885a")
                || clean.contains("californiaform3885a"))
                && (header.contains("2025")
                    || footer.contains("2025")
                    || clean.contains("taxableyear2025"))
        } else {
            (header.contains("ftb3885a")
                || footer.contains("ftb3885a")
                || clean.contains("formftb3885a"))
                && clean.contains(&format!("side{p}"))
        };
        return (clean.contains(&barcode1) || clean.contains(&barcode2) || footer_header_match)
            .then_some(candidate);
    }
    // FTB editions identify a Side, not a federal Form 1040 attachment. Some
    // printouts retain that footer while rendering the barcode as an image.
    if let Some(title) = ca_title(&candidate.form) {
        let side = candidate.form_page;
        let edition_first = format!("{title}2025side{side}");
        let side_first = format!("side{side}{title}2025");
        return [header.as_str(), footer.as_str()]
            .iter()
            .any(|band| band.contains(&edition_first) || band.contains(&side_first))
            .then_some(candidate);
    }
    if candidate.form == "it201" {
        let p = candidate.form_page;
        let scan1 = format!("20100{p}250094");
        let scan2 = format!("201{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("residentincometaxreturn")
                    && !clean.contains("nonresident")
                    && !clean.contains("oklahoma")
                    && !clean.contains("maryland")
                    && !clean.contains("delaware")
                    && !clean.contains("newjersey")
            }
            2 => {
                clean.contains("newyorkadditions")
                    && !clean.contains("it-203")
                    && !clean.contains("it203")
            }
            3 => {
                clean.contains("newyorkcityandyonkers")
                    && !clean.contains("othertaxcreditsandtaxes")
                    && !clean.contains("it-203")
                    && !clean.contains("it203")
            }
            4 => {
                clean.contains("yourrefundamountyouowe")
                    && !clean.contains("it-203")
                    && !clean.contains("it203")
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it203" {
        let p = candidate.form_page;
        let scan1 = format!("20300{p}250094");
        let scan2 = format!("203{p}250094");
        let header_match = match p {
            1 => clean.contains("nonresidentandpart-yearresidentincometaxreturn"),
            2 => {
                (clean.contains("it-203") || clean.contains("it203"))
                    && (clean.contains("page2of4") || clean.contains("newyorkadditions"))
            }
            3 => {
                (clean.contains("it-203") || clean.contains("it203"))
                    && (clean.contains("page3of4")
                        || clean.contains("taxcomputation")
                        || clean.contains("newyorkcityandyonkerstaxes"))
            }
            4 => {
                (clean.contains("it-203") || clean.contains("it203"))
                    && (clean.contains("page4of4")
                        || clean.contains("refund")
                        || clean.contains("paymentsandrefundablecredits"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it203b" {
        let p = candidate.form_page;
        let scan1 = format!("23400{p}250094");
        let scan2 = format!("234{p}250094");
        let header_match = match p {
            1 => clean.contains("nonresidentandpart-yearresidentincomeallocation"),
            2 => {
                clean.contains("scheduleccollegetuitionitemizeddeductionworksheet")
                    || clean.contains("it-203-b2025page2of3")
                    || ((clean.contains("it-203-b") || clean.contains("it203b"))
                        && clean.contains("page2of3"))
            }
            3 => {
                clean.contains("scheduleaallocationofwageandsalaryincometonewyorkstate")
                    || clean.contains("it-203-b2025page3of3")
                    || ((clean.contains("it-203-b") || clean.contains("it203b"))
                        && clean.contains("page3of3"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it1099r" {
        return (clean.contains("199001250094")
            || clean.contains("1991250094")
            || (clean.contains("summaryoffederalform1099-rstatements")
                && !clean.contains("it-1099-r2025back")
                && !clean.contains("it1099r2025back")))
        .then_some(candidate);
    }
    if candidate.form == "it2" {
        return (clean.contains("102001250094")
            || clean.contains("1021250094")
            || (clean.contains("summaryofw-2statements")
                && !clean.contains("it-22025back")
                && !clean.contains("it22025back")))
        .then_some(candidate);
    }
    if candidate.form == "it201v" {
        return (clean.contains("0401250094")
            || clean.contains("040001250094")
            || (clean.contains("paymentvoucher") && !clean.contains("back")))
        .then_some(candidate);
    }
    if candidate.form == "it213" {
        let p = candidate.form_page;
        let scan1 = format!("21300{p}250094");
        let scan2 = format!("213{p}250094");
        let header_match = match p {
            1 => clean.contains("claimforempirestatechildcredit"),
            2 => {
                (clean.contains("it-213") || clean.contains("it213"))
                    && (clean.contains("page2") || clean.contains("back"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it214" {
        let p = candidate.form_page;
        let scan1 = format!("21400{p}250094");
        let scan2 = format!("214{p}250094");
        let header_match = match p {
            1 => clean.contains("claimforrealpropertytaxcredit"),
            2 => (clean.contains("it-214") || clean.contains("it214")) && clean.contains("page2"),
            3 => (clean.contains("it-214") || clean.contains("it214")) && clean.contains("page3"),
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it215" {
        let p = candidate.form_page;
        let scan1 = format!("21500{p}250094");
        let scan2 = format!("215{p}250094");
        let header_match = match p {
            1 => clean.contains("claimforearnedincomecredit"),
            2 => {
                clean.contains("it-2152025back")
                    || clean.contains("it2152025back")
                    || ((clean.contains("it-215") || clean.contains("it215"))
                        && clean.contains("2025back"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it216" {
        let p = candidate.form_page;
        let scan1 = format!("21600{p}250094");
        let scan2 = format!("216{p}250094");
        let header_match = match p {
            1 => clean.contains("claimforchildanddependentcarecredit"),
            2 => {
                clean.contains("it-2162025back")
                    || clean.contains("it2162025back")
                    || ((clean.contains("it-216") || clean.contains("it216"))
                        && clean.contains("2025back"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it196" {
        let p = candidate.form_page;
        let scan1 = format!("19600{p}250094");
        let scan2 = format!("196{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("newyorkresidentnonresident")
                    && clean.contains("medicalanddentalexpenses")
            }
            2 => (clean.contains("it-196") || clean.contains("it196")) && clean.contains("page2"),
            3 => (clean.contains("it-196") || clean.contains("it196")) && clean.contains("page3"),
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it225" {
        let p = candidate.form_page;
        let scan1 = format!("22500{p}250094");
        let scan2 = format!("225{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("newyorkstatemodifications")
                    && (clean.contains("it-225") || clean.contains("it225"))
            }
            2 => {
                clean.contains("it-2252025back")
                    || clean.contains("it2252025back")
                    || ((clean.contains("it-225") || clean.contains("it225"))
                        && (clean.contains("2025back") || clean.contains("page2")))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it272" {
        let p = candidate.form_page;
        let scan1 = format!("27200{p}250094");
        let scan2 = format!("272{p}250094");
        let header_match = match p {
            1 => clean.contains("claimforcollegetuitioncredit"),
            2 => {
                clean.contains("it-2722025back")
                    || clean.contains("it2722025back")
                    || ((clean.contains("it-272") || clean.contains("it272"))
                        && clean.contains("2025back"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "y203" {
        let p = candidate.form_page;
        let scan1 = format!("24600{p}250094");
        let scan2 = format!("246{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("yonkersnonresidentearningstaxreturn")
                    && (clean.contains("y-203") || clean.contains("y203"))
                    && !clean.contains("page3")
            }
            2 => {
                clean.contains("y-2032025back")
                    || clean.contains("y2032025back")
                    || ((clean.contains("y-203") || clean.contains("y203"))
                        && (clean.contains("2025back") || clean.contains("schedulea")))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it112r" {
        let p = candidate.form_page;
        let scan1 = format!("11200{p}250094");
        let scan2 = format!("112{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("newyorkstateresidentcredit")
                    || ((clean.contains("it-112-r") || clean.contains("it112r"))
                        && clean.contains("residentcredit"))
            }
            2 => {
                clean.contains("it-112-r2025back")
                    || clean.contains("it112r2025back")
                    || ((clean.contains("it-112-r") || clean.contains("it112r"))
                        && clean.contains("2025back"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it201att" {
        let p = candidate.form_page;
        let scan1 = format!("24100{p}250094");
        let scan2 = format!("241{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("othertaxcreditsandtaxes")
                    && (clean.contains("attachmenttoformit-201")
                        || clean.contains("it-201-att")
                        || clean.contains("it201att"))
                    && !clean.contains("attachmenttoformit-203")
                    && !clean.contains("it-203-att")
                    && !clean.contains("it203att")
            }
            2 => {
                clean.contains("it-201-att2025back")
                    || clean.contains("it201att2025back")
                    || ((clean.contains("it-201-att") || clean.contains("it201att"))
                        && (clean.contains("2025back") || clean.contains("page2")))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it203att" {
        let p = candidate.form_page;
        let scan1 = format!("24300{p}250094");
        let scan2 = format!("243{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("othertaxcreditsandtaxes")
                    && (clean.contains("attachmenttoformit-203")
                        || clean.contains("it-203-att")
                        || clean.contains("it203att"))
            }
            2 => {
                clean.contains("it-203-att2025back")
                    || clean.contains("it203att2025back")
                    || ((clean.contains("it-203-att") || clean.contains("it203att"))
                        && (clean.contains("2025back") || clean.contains("page2")))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it360_1" {
        let p = candidate.form_page;
        let scan1 = format!("36000{p}250094");
        let scan2 = format!("360{p}250094");
        let header_match = match p {
            1 => clean.contains("changeofcityresidentstatus"),
            2 => {
                (clean.contains("it-360.1")
                    || clean.contains("it360.1")
                    || clean.contains("it3601")
                    || clean.contains("it-360-1")
                    || clean.contains("it360_1"))
                    && (clean.contains("page2")
                        || clean.contains("part2")
                        || clean.contains("part3"))
            }
            3 => {
                (clean.contains("it-360.1")
                    || clean.contains("it360.1")
                    || clean.contains("it3601")
                    || clean.contains("it-360-1")
                    || clean.contains("it360_1"))
                    && (clean.contains("page3")
                        || clean.contains("part4")
                        || clean.contains("part5"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it209" {
        let p = candidate.form_page;
        let scan1 = format!("20900{p}250094");
        let scan2 = format!("209{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("claimfornoncustodialparent")
                    && (clean.contains("it-209") || clean.contains("it209"))
            }
            2 => (clean.contains("it-209") || clean.contains("it209")) && clean.contains("page2"),
            3 => (clean.contains("it-209") || clean.contains("it209")) && clean.contains("page3"),
            4 => (clean.contains("it-209") || clean.contains("it209")) && clean.contains("page4"),
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it2105_9" {
        let p = candidate.form_page;
        let scan1 = format!("21000{p}250094");
        let scan2 = format!("210{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("underpaymentofestimatedtax")
                    && (clean.contains("it-2105.9")
                        || clean.contains("it2105.9")
                        || clean.contains("it2105_9"))
            }
            2 => {
                (clean.contains("it-2105.9")
                    || clean.contains("it2105.9")
                    || clean.contains("it2105_9"))
                    && (clean.contains("2025back")
                        || clean.contains("page2")
                        || clean.contains("schedulebcomputingthepenalty"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "it227" {
        let p = candidate.form_page;
        let scan1 = format!("22700{p}250094");
        let scan2 = format!("227{p}250094");
        let header_match = match p {
            1 => {
                clean.contains("newyorkstatevoluntarycontributions")
                    && (clean.contains("it-227") || clean.contains("it227"))
                    && !clean.contains("page2of2")
            }
            2 => {
                (clean.contains("it-227") || clean.contains("it227"))
                    && (clean.contains("page2of2") || clean.contains("2025back"))
            }
            _ => false,
        };
        return (clean.contains(&scan1) || clean.contains(&scan2) || header_match)
            .then_some(candidate);
    }
    if candidate.form == "f1040v" {
        return (header.contains("form1040-v") && header.contains("2025")).then_some(candidate);
    }
    if candidate.form == "f8283" {
        let header_match = match candidate.form_page {
            1 => {
                header.contains("form8283")
                    && (header.contains("ombno")
                        || header.contains("noncashcharitablecontributions"))
                    && (header.contains("2025") || footer.contains("2025"))
            }
            2 => {
                (header.contains("form8283") || footer.contains("form8283"))
                    && header.contains("page2")
                    && (header.contains("2025") || footer.contains("2025"))
            }
            _ => false,
        };
        return header_match.then_some(candidate);
    }
    let heading = if let Some(number) = candidate.form.strip_prefix('f') {
        if number == "1040sr" {
            "form1040-sr".to_string()
        } else {
            format!("form{number}")
        }
    } else {
        let number = candidate.form.strip_prefix("sch")?;
        let number = if number == "1a" { "1-a" } else { number };
        format!("schedule{number}")
    };
    let is_f1040_or_schd = matches!(candidate.form.as_str(), "f1040" | "schd");
    if is_f1040_or_schd && header.contains("1545-") && !header.contains("1545-0074") {
        return None;
    }
    let editions: &[&str] = if is_f1040_or_schd {
        &["2024", "2025", "2026"]
    } else {
        &["2025"]
    };
    editions
        .iter()
        .any(|edition| {
            let marker = if candidate.form.starts_with('f') {
                format!("{heading}{edition}")
            } else {
                format!("{heading}form1040{edition}")
            };
            let omb_ok = if is_f1040_or_schd && *edition != "2025" {
                header.contains("ombno") && header.contains("1545-0074")
            } else {
                header.contains("ombno")
            };
            (omb_ok && header.contains(edition) && header.contains(&heading))
                || header.contains(&marker)
                || footer.contains(&marker)
        })
        .then_some(candidate)
}

/// FTB 3532 (2025) footer text, normalized.
const FTB3532_FOOTER: &str = "ftb35322025";
/// The official blank prints barcode 8481253; a commercial printout of the same edition was
/// seen with 8481254 beside the same "FTB 3532 2025" footer.
const FTB3532_ALT_BARCODE: &str = "8481254";

fn ca_title(form: &str) -> Option<&'static str> {
    match form {
        "f540" => Some("form540"),
        "f540nr" => Some("form540nr"),
        "schca" => Some("scheduleca540"),
        "schcanr" => Some("scheduleca540nr"),
        "f3506" => Some("ftb3506"),
        "f3514" => Some("ftb3514"),
        "f3801" => Some("ftb3801"),
        "f3885a" => Some("ftb3885a"),
        "f5805" => Some("ftb5805"),
        _ => None,
    }
}

fn classify_candidate(
    tokens: &[TextToken],
    page_width: f32,
    page_height: f32,
) -> Option<PageClassification> {
    // Check geometry: standard letter (612x792) or rotated (792x612), allow ±15% tolerance
    let min_dim = page_width.min(page_height);
    let max_dim = page_width.max(page_height);
    if min_dim < 500.0 || min_dim > 700.0 || max_dim < 700.0 || max_dim > 900.0 {
        return None;
    }

    let clean = normalize(tokens);

    // California forms first; official footers can put the edition before or
    // after the side number. Barcode text is optional in flattened printouts.
    for (form, barcodes, sides) in [
        ("f540nr", &["313"][..], 6),
        ("f540", &["310"][..], 6),
        ("schcanr", &["774"][..], 5),
        ("schca", &["773"][..], 6),
        ("f3506", &["725"][..], 2),
        ("f3514", &["846"][..], 4),
        ("f3801", &["745", "801"][..], 4),
        ("f5805", &["767"][..], 2),
    ] {
        let title = ca_title(form).unwrap();
        for side in 1..=sides {
            let has_barcode = barcodes
                .iter()
                .any(|b| clean.contains(&format!("{b}{side}253")));
            if has_barcode
                || clean.contains(&format!("{title}2025side{side}"))
                || clean.contains(&format!("side{side}{title}2025"))
            {
                return Some(PageClassification {
                    form: form.into(),
                    form_page: side,
                });
            }
        }
    }

    // FTB 3885A (sides 1..=2)
    for side in 1..=2 {
        if clean.contains(&format!("763{side}253"))
            || clean.contains(&format!("803{side}253"))
            || clean.contains(&format!("ftb3885a2025side{side}"))
            || clean.contains(&format!("side{side}ftb3885a2025"))
        {
            return Some(PageClassification {
                form: "f3885a".into(),
                form_page: side,
            });
        }
    }
    if clean.contains("formftb3885a") || clean.contains("californiaform3885a") {
        if clean.contains("side2") {
            return Some(PageClassification {
                form: "f3885a".into(),
                form_page: 2,
            });
        }
        return Some(PageClassification {
            form: "f3885a".into(),
            form_page: 1,
        });
    }

    // FTB 3532: barcode 848 + page 1 + 253 on the official blank (8481254 on one commercial
    // printout), or the "FTB 3532 2025" footer.
    let footer: Vec<_> = tokens
        .iter()
        .filter(|t| t.y < page_height * 0.08)
        .cloned()
        .collect();
    if clean.contains("8481253")
        || clean.contains(FTB3532_ALT_BARCODE)
        || normalize(&footer).contains(FTB3532_FOOTER)
    {
        return Some(PageClassification {
            form: "f3532".into(),
            form_page: 1,
        });
    }

    // New York Form IT-201-V (page 1)
    if clean.contains("0401250094")
        || clean.contains("040001250094")
        || (clean.contains("paymentvoucher") && !clean.contains("back"))
    {
        return Some(PageClassification {
            form: "it201v".into(),
            form_page: 1,
        });
    }

    // New York Form IT-1099-R (page 1)
    if clean.contains("199001250094")
        || clean.contains("1991250094")
        || (clean.contains("summaryoffederalform1099-rstatements")
            && !clean.contains("it-1099-r2025back")
            && !clean.contains("it1099r2025back"))
    {
        return Some(PageClassification {
            form: "it1099r".into(),
            form_page: 1,
        });
    }

    // New York Form IT-2 (page 1)
    if clean.contains("102001250094")
        || clean.contains("1021250094")
        || (clean.contains("summaryofw-2statements")
            && !clean.contains("it-22025back")
            && !clean.contains("it22025back"))
    {
        return Some(PageClassification {
            form: "it2".into(),
            form_page: 1,
        });
    }

    // New York Form IT-201 (pages 1..=4)
    for page in 1..=4 {
        if clean.contains(&format!("20100{page}250094"))
            || clean.contains(&format!("201{page}250094"))
        {
            return Some(PageClassification {
                form: "it201".into(),
                form_page: page,
            });
        }
    }

    // New York schedules scanlines
    for (form, prefix, pages) in [
        ("it196", "196", 3),
        ("it203", "203", 4),
        ("it203b", "234", 3),
        ("it203att", "243", 2),
        ("it209", "209", 4),
        ("it2105_9", "210", 2),
        ("it213", "213", 2),
        ("it214", "214", 2),
        ("it215", "215", 2),
        ("it216", "216", 2),
        ("it225", "225", 2),
        ("it227", "227", 2),
        ("it272", "272", 2),
        ("it360_1", "360", 3),
        ("y203", "246", 2),
        ("it112r", "112", 2),
        ("it201att", "241", 2),
    ] {
        for page in 1..=pages {
            if clean.contains(&format!("{prefix}00{page}250094"))
                || clean.contains(&format!("{prefix}{page}250094"))
            {
                return Some(PageClassification {
                    form: form.into(),
                    form_page: page,
                });
            }
        }
    }

    // New York Form IT-227 (pages 1..=2; check before IT-201/IT-203 since IT-227 instructions reference both)
    if clean.contains("it-227") || clean.contains("it227") {
        if clean.contains("page2of2") || clean.contains("2025back") {
            return Some(PageClassification {
                form: "it227".into(),
                form_page: 2,
            });
        }
        if clean.contains("newyorkstatevoluntarycontributions") {
            return Some(PageClassification {
                form: "it227".into(),
                form_page: 1,
            });
        }
    }

    // New York Form IT-209 (pages 1..=4; check before IT-215 since IT-209 references Form IT-215)
    if clean.contains("it-209")
        || clean.contains("it209")
        || clean.contains("claimfornoncustodialparent")
    {
        if clean.contains("page4of4")
            || clean.contains("schedulebnewyorkstateearnedincomecreditcontinued")
        {
            return Some(PageClassification {
                form: "it209".into(),
                form_page: 4,
            });
        }
        if clean.contains("page3of4") || clean.contains("part4creditcalculationcontinued") {
            return Some(PageClassification {
                form: "it209".into(),
                form_page: 3,
            });
        }
        if clean.contains("page2of4") || clean.contains("part2claimingthecredit") {
            return Some(PageClassification {
                form: "it209".into(),
                form_page: 2,
            });
        }
        if clean.contains("claimfornoncustodialparent") {
            return Some(PageClassification {
                form: "it209".into(),
                form_page: 1,
            });
        }
    }

    // New York Form IT-2105.9 (pages 1..=2)
    if clean.contains("it-2105.9") || clean.contains("it2105.9") || clean.contains("it2105_9") {
        if clean.contains("2025back") || clean.contains("schedulebcomputingthepenalty") {
            return Some(PageClassification {
                form: "it2105_9".into(),
                form_page: 2,
            });
        }
        if clean.contains("underpaymentofestimatedtax") {
            return Some(PageClassification {
                form: "it2105_9".into(),
                form_page: 1,
            });
        }
    }

    // New York Form IT-203 (pages 1..=4)
    if clean.contains("nonresidentandpart-yearresidentincometaxreturn") {
        return Some(PageClassification {
            form: "it203".into(),
            form_page: 1,
        });
    }
    if clean.contains("it-203") || clean.contains("it203") {
        if clean.contains("page4of4")
            || (clean.contains("paymentsandrefundablecredits") && clean.contains("yoursignature"))
        {
            return Some(PageClassification {
                form: "it203".into(),
                form_page: 4,
            });
        }
        if clean.contains("page3of4")
            || clean.contains("taxcomputation")
            || clean.contains("newyorkcityandyonkerstaxescreditsandsurchargesandmctmt")
        {
            return Some(PageClassification {
                form: "it203".into(),
                form_page: 3,
            });
        }
        if clean.contains("page2of4") || clean.contains("newyorkadditions") {
            return Some(PageClassification {
                form: "it203".into(),
                form_page: 2,
            });
        }
    }

    // New York Form IT-203-B (pages 1..=3)
    if clean.contains("it-203-b") || clean.contains("it203b") {
        if clean.contains("nonresidentandpart-yearresidentincomeallocation") {
            return Some(PageClassification {
                form: "it203b".into(),
                form_page: 1,
            });
        }
        if clean.contains("scheduleccollegetuitionitemizeddeductionworksheet")
            || clean.contains("it-203-b2025page2of3")
        {
            return Some(PageClassification {
                form: "it203b".into(),
                form_page: 2,
            });
        }
        if clean.contains("scheduleaallocationofwageandsalaryincometonewyorkstate")
            || clean.contains("it-203-b2025page3of3")
        {
            return Some(PageClassification {
                form: "it203b".into(),
                form_page: 3,
            });
        }
    }

    if clean.contains("yourrefundamountyouowe")
        && !clean.contains("it-203")
        && !clean.contains("it203")
    {
        return Some(PageClassification {
            form: "it201".into(),
            form_page: 4,
        });
    }
    if clean.contains("newyorkcityandyonkers")
        && !clean.contains("othertaxcreditsandtaxes")
        && !clean.contains("it-203")
        && !clean.contains("it203")
    {
        return Some(PageClassification {
            form: "it201".into(),
            form_page: 3,
        });
    }
    if clean.contains("newyorkadditions") {
        return Some(PageClassification {
            form: "it201".into(),
            form_page: 2,
        });
    }
    if clean.contains("residentincometaxreturn")
        && !clean.contains("nonresident")
        && !clean.contains("oklahoma")
        && !clean.contains("maryland")
        && !clean.contains("delaware")
        && !clean.contains("newjersey")
    {
        return Some(PageClassification {
            form: "it201".into(),
            form_page: 1,
        });
    }

    // New York Form IT-196 (pages 1..=3)
    if (clean.contains("it-196") || clean.contains("it196"))
        && (clean.contains("page3of3") || (clean.contains("page3") && !clean.contains("page3of4")))
    {
        return Some(PageClassification {
            form: "it196".into(),
            form_page: 3,
        });
    }
    if (clean.contains("it-196") || clean.contains("it196"))
        && (clean.contains("page2of3") || (clean.contains("page2") && !clean.contains("page2of4")))
    {
        return Some(PageClassification {
            form: "it196".into(),
            form_page: 2,
        });
    }
    if clean.contains("newyorkresidentnonresident") && clean.contains("medicalanddentalexpenses") {
        return Some(PageClassification {
            form: "it196".into(),
            form_page: 1,
        });
    }

    // New York Form IT-225 (pages 1..=2)
    if clean.contains("it-2252025back")
        || clean.contains("it2252025back")
        || ((clean.contains("it-225") || clean.contains("it225"))
            && (clean.contains("2025back") || clean.contains("page2")))
    {
        return Some(PageClassification {
            form: "it225".into(),
            form_page: 2,
        });
    }
    if clean.contains("newyorkstatemodifications")
        && (clean.contains("it-225") || clean.contains("it225"))
    {
        return Some(PageClassification {
            form: "it225".into(),
            form_page: 1,
        });
    }

    // New York Form IT-213 (pages 1..=2)
    if (clean.contains("it-213") || clean.contains("it213"))
        && (clean.contains("page2") || clean.contains("back"))
    {
        return Some(PageClassification {
            form: "it213".into(),
            form_page: 2,
        });
    }
    if clean.contains("claimforempirestatechildcredit") {
        return Some(PageClassification {
            form: "it213".into(),
            form_page: 1,
        });
    }

    // New York Form IT-214 (pages 1..=2)
    if (clean.contains("it-214") || clean.contains("it214")) && clean.contains("page2") {
        return Some(PageClassification {
            form: "it214".into(),
            form_page: 2,
        });
    }
    if clean.contains("claimforrealpropertytaxcredit") {
        return Some(PageClassification {
            form: "it214".into(),
            form_page: 1,
        });
    }

    // New York Form IT-215 (pages 1..=2)
    if clean.contains("it-2152025back")
        || clean.contains("it2152025back")
        || ((clean.contains("it-215") || clean.contains("it215")) && clean.contains("page2"))
    {
        return Some(PageClassification {
            form: "it215".into(),
            form_page: 2,
        });
    }
    if clean.contains("claimforearnedincomecredit") {
        return Some(PageClassification {
            form: "it215".into(),
            form_page: 1,
        });
    }

    // New York Form IT-216 (pages 1..=2)
    if clean.contains("it-2162025back")
        || clean.contains("it2162025back")
        || ((clean.contains("it-216") || clean.contains("it216")) && clean.contains("page2"))
    {
        return Some(PageClassification {
            form: "it216".into(),
            form_page: 2,
        });
    }
    if clean.contains("claimforchildanddependentcarecredit") {
        return Some(PageClassification {
            form: "it216".into(),
            form_page: 1,
        });
    }

    // New York Form IT-272 (pages 1..=2)
    if clean.contains("it-2722025back")
        || clean.contains("it2722025back")
        || ((clean.contains("it-272") || clean.contains("it272")) && clean.contains("page2"))
    {
        return Some(PageClassification {
            form: "it272".into(),
            form_page: 2,
        });
    }
    if clean.contains("claimforcollegetuitioncredit") {
        return Some(PageClassification {
            form: "it272".into(),
            form_page: 1,
        });
    }

    // New York Form Y-203 (pages 1..=2)
    if clean.contains("y-2032025back")
        || clean.contains("y2032025back")
        || ((clean.contains("y-203") || clean.contains("y203"))
            && (clean.contains("2025back") || clean.contains("schedulea")))
    {
        return Some(PageClassification {
            form: "y203".into(),
            form_page: 2,
        });
    }
    if clean.contains("yonkersnonresidentearningstaxreturn") && !clean.contains("page3") {
        return Some(PageClassification {
            form: "y203".into(),
            form_page: 1,
        });
    }

    // New York Form IT-112-R (pages 1..=2)
    if clean.contains("it-112-r2025back")
        || clean.contains("it112r2025back")
        || ((clean.contains("it-112-r") || clean.contains("it112r")) && clean.contains("2025back"))
    {
        return Some(PageClassification {
            form: "it112r".into(),
            form_page: 2,
        });
    }
    if clean.contains("newyorkstateresidentcredit")
        || ((clean.contains("it-112-r") || clean.contains("it112r"))
            && clean.contains("residentcredit"))
    {
        return Some(PageClassification {
            form: "it112r".into(),
            form_page: 1,
        });
    }

    // New York Form IT-203-ATT (pages 1..=2)
    if clean.contains("it-203-att2025back")
        || clean.contains("it203att2025back")
        || ((clean.contains("it-203-att") || clean.contains("it203att"))
            && (clean.contains("2025back") || clean.contains("page2")))
    {
        return Some(PageClassification {
            form: "it203att".into(),
            form_page: 2,
        });
    }
    if clean.contains("othertaxcreditsandtaxes")
        && (clean.contains("attachmenttoformit-203")
            || clean.contains("it-203-att")
            || clean.contains("it203att"))
    {
        return Some(PageClassification {
            form: "it203att".into(),
            form_page: 1,
        });
    }

    // New York Form IT-201-ATT (pages 1..=2)
    if clean.contains("it-201-att2025back")
        || clean.contains("it201att2025back")
        || ((clean.contains("it-201-att") || clean.contains("it201att"))
            && (clean.contains("2025back") || clean.contains("page2")))
    {
        return Some(PageClassification {
            form: "it201att".into(),
            form_page: 2,
        });
    }
    if clean.contains("othertaxcreditsandtaxes")
        && (clean.contains("attachmenttoformit-201")
            || clean.contains("it-201-att")
            || clean.contains("it201att"))
        && !clean.contains("attachmenttoformit-203")
        && !clean.contains("it-203-att")
        && !clean.contains("it203att")
    {
        return Some(PageClassification {
            form: "it201att".into(),
            form_page: 1,
        });
    }

    // New York Form IT-360.1 (pages 1..=3)
    if clean.contains("it-360.1")
        || clean.contains("it360.1")
        || clean.contains("it3601")
        || clean.contains("it-360-1")
        || clean.contains("it360_1")
    {
        if clean.contains("page3of3")
            || clean.contains("part5part-yearyonkersresidentincometaxsurcharge")
        {
            return Some(PageClassification {
                form: "it360_1".into(),
                form_page: 3,
            });
        }
        if clean.contains("page2of3") || clean.contains("part2itemizeddeductionsfornewyorkcity") {
            return Some(PageClassification {
                form: "it360_1".into(),
                form_page: 2,
            });
        }
        if clean.contains("page1of3") || clean.contains("changeofcityresidentstatus") {
            return Some(PageClassification {
                form: "it360_1".into(),
                form_page: 1,
            });
        }
    }

    // Federal Form 1040-V payment voucher (check before Form 1040)
    if clean.contains("form1040-v")
        && clean.contains("whatisform1040-v")
        && !clean.contains("form1040-v2025page2")
    {
        return Some(PageClassification {
            form: "f1040v".into(),
            form_page: 1,
        });
    }

    // Federal Form 1040-SR (check before Form 1040)
    if clean.contains("incometaxreturnforseniors") {
        return Some(PageClassification {
            form: "f1040sr".into(),
            form_page: 1,
        });
    }
    if clean.contains("form1040-sr") {
        if clean.contains("page4") && clean.contains("standarddeductionchart") {
            return Some(PageClassification {
                form: "f1040sr".into(),
                form_page: 4,
            });
        }
        if clean.contains("page3")
            && (clean.contains("paymentsandrefundablecredits")
                || clean.contains("amountyouoverpaid"))
        {
            return Some(PageClassification {
                form: "f1040sr".into(),
                form_page: 3,
            });
        }
        if clean.contains("page2")
            && (clean.contains("tax-exemptinterest")
                || clean.contains("taxandcredits")
                || clean.contains("amountfromline11a"))
        {
            return Some(PageClassification {
                form: "f1040sr".into(),
                form_page: 2,
            });
        }
    }

    // Federal Form 1040
    if clean.contains("individualincometaxreturn") {
        return Some(PageClassification {
            form: "f1040".into(),
            form_page: 1,
        });
    }
    if clean.contains("form1040")
        && clean.contains("page2")
        && (clean.contains("amountfromline11a") || clean.contains("totaltax"))
    {
        return Some(PageClassification {
            form: "f1040".into(),
            form_page: 2,
        });
    }

    // Form 2210 (check before Schedules 1-3, since f2210 cites schedules)
    if clean.contains("form2210") {
        if clean.contains("form22102025page2") || clean.contains("partiiipenaltycomputation") {
            return Some(PageClassification {
                form: "f2210".into(),
                form_page: 2,
            });
        }
        if clean.contains("underpaymentofestimatedtaxbyindividuals") {
            return Some(PageClassification {
                form: "f2210".into(),
                form_page: 1,
            });
        }
    }

    // Form 5329 (check before Schedules 1-3, since f5329 mentions Schedule 2 Additional Taxes)
    if clean.contains("form5329") {
        if clean.contains("form53292025page2")
            || clean.contains("additionaltaxonexcesscontributionstocoverdellesas")
        {
            return Some(PageClassification {
                form: "f5329".into(),
                form_page: 2,
            });
        }
        if clean.contains("additionaltaxesonqualifiedplans") {
            return Some(PageClassification {
                form: "f5329".into(),
                form_page: 1,
            });
        }
    }

    // Form 6251 (check before Schedules 1-3)
    if clean.contains("form6251") {
        if clean.contains("form62512025page2")
            || clean.contains("partiiitaxcomputationusingmaximumcapitalgainsrates")
        {
            return Some(PageClassification {
                form: "f6251".into(),
                form_page: 2,
            });
        }
        if clean.contains("alternativeminimumtaxindividuals") {
            return Some(PageClassification {
                form: "f6251".into(),
                form_page: 1,
            });
        }
    }

    // Form 7206 (check before Schedule 1)
    if clean.contains("form7206") && clean.contains("self-employedhealthinsurancededuction") {
        return Some(PageClassification {
            form: "f7206".into(),
            form_page: 1,
        });
    }

    // Form 8880 (check before Schedule 3)
    if clean.contains("form8880") {
        if clean.contains("form88802025page2")
            || (clean.contains("sectionreferencesaretotheinternalrevenuecode")
                && clean.contains("form88802025"))
        {
            return Some(PageClassification {
                form: "f8880".into(),
                form_page: 2,
            });
        }
        if clean.contains("creditforqualifiedretirementsavingscontributions") {
            return Some(PageClassification {
                form: "f8880".into(),
                form_page: 1,
            });
        }
    }

    // Schedule 1-A (check before Schedule 1; exclude Form 1116 which cites Schedule 1-A line 37)
    if (clean.contains("schedule1-a") || clean.contains("schedule1a"))
        && !clean.contains("summaryofseparatecreditsfrompartsiii")
        && !clean.contains("foreigntaxcreditindividualestateortrust")
    {
        if clean.contains("notaxoncarloaninterest") || clean.contains("partiv") {
            return Some(PageClassification {
                form: "sch1a".into(),
                form_page: 2,
            });
        } else if clean.contains("additionaldeductions") || clean.contains("notaxontips") {
            return Some(PageClassification {
                form: "sch1a".into(),
                form_page: 1,
            });
        }
    }

    // Schedule 1
    if clean.contains("schedule1") && clean.contains("additionalincomeandadjustmentstoincome") {
        return Some(PageClassification {
            form: "sch1".into(),
            form_page: 1,
        });
    }
    if clean.contains("schedule1")
        && (clean.contains("educatorexpenses")
            || (clean.contains("adjustmentstoincome") && clean.contains("partii")))
        && !(clean.contains("schedule1-a") || clean.contains("schedule1a"))
    {
        return Some(PageClassification {
            form: "sch1".into(),
            form_page: 2,
        });
    }

    // Schedule 2
    if clean.contains("schedule2") {
        if clean.contains("othertaxescontinued") || clean.contains("schedule2form10402025page2") {
            return Some(PageClassification {
                form: "sch2".into(),
                form_page: 2,
            });
        } else if clean.contains("additionaltaxes") {
            return Some(PageClassification {
                form: "sch2".into(),
                form_page: 1,
            });
        }
    }

    // Schedule 3
    if clean.contains("schedule3") && clean.contains("additionalcreditsandpayments") {
        return Some(PageClassification {
            form: "sch3".into(),
            form_page: 1,
        });
    }

    // Form 1116 (check after Schedule 3 since Schedule 3 Line 1 references Form 1116)
    if clean.contains("form1116") {
        if clean.contains("form11162025page2")
            || clean.contains("figuringthecredit")
            || clean.contains("summaryofseparatecreditsfrompartsiii")
        {
            return Some(PageClassification {
                form: "f1116".into(),
                form_page: 2,
            });
        }
        if clean.contains("foreigntaxcredit")
            || clean.contains("taxableincomeorlossfromsourcesoutsidetheunitedstates")
            || clean.contains("foreigncountryorusterritory")
        {
            return Some(PageClassification {
                form: "f1116".into(),
                form_page: 1,
            });
        }
    }

    // Schedule 8812
    if clean.contains("schedule8812") && clean.contains("creditsforqualifyingchildren") {
        return Some(PageClassification {
            form: "sch8812".into(),
            form_page: 1,
        });
    }
    if clean.contains("schedule8812")
        && (clean.contains("additionalchildtaxcredit")
            || clean.contains("partii-a")
            || clean.contains("partiia"))
    {
        return Some(PageClassification {
            form: "sch8812".into(),
            form_page: 2,
        });
    }

    // Schedule A
    if clean.contains("schedulea") && clean.contains("itemizeddeductions") {
        return Some(PageClassification {
            form: "scha".into(),
            form_page: 1,
        });
    }

    // Schedule B
    if clean.contains("scheduleb") && clean.contains("interestandordinarydividends") {
        return Some(PageClassification {
            form: "schb".into(),
            form_page: 1,
        });
    }

    // Schedule C
    if clean.contains("schedulec")
        && (clean.contains("profitorlossfrombusiness") || clean.contains("soleproprietorship"))
    {
        return Some(PageClassification {
            form: "schc".into(),
            form_page: 1,
        });
    }
    if clean.contains("schedulec") && clean.contains("costofgoodssold") {
        return Some(PageClassification {
            form: "schc".into(),
            form_page: 2,
        });
    }

    // Schedule D
    if clean.contains("scheduled") && clean.contains("capitalgainsandlosses") {
        return Some(PageClassification {
            form: "schd".into(),
            form_page: 1,
        });
    }
    if clean.contains("scheduled")
        && (clean.contains("combinelines7and15") || clean.contains("page2partiii"))
    {
        return Some(PageClassification {
            form: "schd".into(),
            form_page: 2,
        });
    }

    // Schedule SE
    if clean.contains("schedulese")
        && (clean.contains("self-employmenttax") || clean.contains("selfemploymenttax"))
    {
        return Some(PageClassification {
            form: "schse".into(),
            form_page: 1,
        });
    }
    if clean.contains("schedulese")
        && (clean.contains("optionalmethods") || clean.contains("farmoptionalmethod"))
    {
        return Some(PageClassification {
            form: "schse".into(),
            form_page: 2,
        });
    }

    // Schedule EIC (check before Schedule E because "scheduleeic" starts with "schedulee")
    if clean.contains("scheduleeic")
        && clean.contains("earnedincomecredit")
        && clean.contains("qualifyingchildinformation")
    {
        return Some(PageClassification {
            form: "scheic".into(),
            form_page: 1,
        });
    }

    // Schedule E
    if clean.contains("schedulee") {
        if clean.contains("partiiincomeorlossfrompartnerships")
            || clean.contains("scheduleeform10402025attachmentsequenceno.13page2")
        {
            return Some(PageClassification {
                form: "sche".into(),
                form_page: 2,
            });
        }
        if clean.contains("supplementalincomeandloss") || clean.contains("partirentalandroyalty") {
            return Some(PageClassification {
                form: "sche".into(),
                form_page: 1,
            });
        }
    }

    // Form 2441
    if clean.contains("form2441") && clean.contains("childanddependentcareexpenses") {
        return Some(PageClassification {
            form: "f2441".into(),
            form_page: 1,
        });
    }
    if clean.contains("form2441")
        && (clean.contains("dependentcarebenefits") || clean.contains("partiii"))
    {
        return Some(PageClassification {
            form: "f2441".into(),
            form_page: 2,
        });
    }

    // Form 4562 (pages 1..=3)
    if clean.contains("form4562") {
        if clean.contains("form45622025page3")
            || (clean.contains("page3")
                && (clean.contains("sectioncquestionsforemployers")
                    || clean.contains("partviamortization")))
        {
            return Some(PageClassification {
                form: "f4562".into(),
                form_page: 3,
            });
        }
        if clean.contains("form45622025page2")
            || (clean.contains("page2") && clean.contains("partivsummary"))
        {
            return Some(PageClassification {
                form: "f4562".into(),
                form_page: 2,
            });
        }
        if clean.contains("depreciationandamortization")
            || clean.contains("electiontoexpensecertainpropertyundersection179")
        {
            return Some(PageClassification {
                form: "f4562".into(),
                form_page: 1,
            });
        }
    }

    // Form 8283 (pages 1..=2)
    if clean.contains("form8283") {
        if (clean.contains("form8283rev.12-2025") || clean.contains("form82832025"))
            && clean.contains("page2")
        {
            return Some(PageClassification {
                form: "f8283".into(),
                form_page: 2,
            });
        }
        if clean.contains("noncashcharitablecontributions") {
            return Some(PageClassification {
                form: "f8283".into(),
                form_page: 1,
            });
        }
    }

    // Form 8582
    if clean.contains("form8582") {
        if clean.contains("form85822025page3")
            || (clean.contains("page3") && clean.contains("partixactivities"))
        {
            return Some(PageClassification {
                form: "f8582".into(),
                form_page: 3,
            });
        }
        if clean.contains("form85822025page2")
            || (clean.contains("page2") && clean.contains("partvcomplete"))
        {
            return Some(PageClassification {
                form: "f8582".into(),
                form_page: 2,
            });
        }
        if clean.contains("passiveactivitylosslimitations") {
            return Some(PageClassification {
                form: "f8582".into(),
                form_page: 1,
            });
        }
    }

    // Form 8606
    if clean.contains("form8606") && clean.contains("nondeductibleiras") {
        return Some(PageClassification {
            form: "f8606".into(),
            form_page: 1,
        });
    }
    if clean.contains("form8606")
        && (clean.contains("distributionsfromtraditionaliras")
            || clean.contains("rothiras")
            || clean.contains("partiii"))
    {
        return Some(PageClassification {
            form: "f8606".into(),
            form_page: 2,
        });
    }

    // Form 8863
    if clean.contains("form8863") {
        if clean.contains("studentandeducationalinstitutioninformation") {
            return Some(PageClassification {
                form: "f8863".into(),
                form_page: 2,
            });
        }
        if clean.contains("refundableamericanopportunitycredit")
            || clean.contains("nonrefundableeducationcredits")
            || clean.contains("educationcredits")
        {
            return Some(PageClassification {
                form: "f8863".into(),
                form_page: 1,
            });
        }
    }

    // Form 8889
    if clean.contains("form8889") && clean.contains("healthsavingsaccounts") {
        return Some(PageClassification {
            form: "f8889".into(),
            form_page: 1,
        });
    }

    // Form 8949
    if clean.contains("form8949") && clean.contains("salesandotherdispositionsofcapitalassets") {
        return Some(PageClassification {
            form: "f8949".into(),
            form_page: 1,
        });
    }
    if clean.contains("form8949")
        && (clean.contains("12a")
            || clean.contains("long-term")
            || clean.contains("longterm")
            || clean.contains("page2"))
    {
        return Some(PageClassification {
            form: "f8949".into(),
            form_page: 2,
        });
    }

    // Form 8959
    if clean.contains("form8959") && clean.contains("additionalmedicaretax") {
        return Some(PageClassification {
            form: "f8959".into(),
            form_page: 1,
        });
    }

    // Form 8960
    if clean.contains("form8960") && clean.contains("netinvestmentincometax") {
        return Some(PageClassification {
            form: "f8960".into(),
            form_page: 1,
        });
    }

    // Form 8995
    if clean.contains("form8995") && clean.contains("qualifiedbusinessincomededuction") {
        return Some(PageClassification {
            form: "f8995".into(),
            form_page: 1,
        });
    }

    None
}
