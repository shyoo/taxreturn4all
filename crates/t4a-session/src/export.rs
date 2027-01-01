//! PDF export implementation for filled official tax form packages.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::SystemTime;

use t4a_money::Money;
use t4a_pdf::{Cover, FieldMap, PrintedForm, assemble, fill, merge_documents};

use crate::session::{Session, SessionError};
use crate::types::{ExportFormPreview, ExportPdfRequest, ExportPdfResponse};
fn graph_money(graph: &t4a_graph::Graph, id: &str) -> Money {
    graph.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn graph_bool(graph: &t4a_graph::Graph, id: &str) -> bool {
    graph.get_value(id).as_bool().unwrap_or(false)
}

fn graph_text(graph: &t4a_graph::Graph, id: &str) -> String {
    match graph.get_value(id) {
        t4a_graph::Value::Text(s) => s.trim().to_string(),
        _ => String::new(),
    }
}

fn enrich_state_cover(
    state_code: &str,
    session: &Session,
    state_mod: Option<&Arc<dyn t4a_state::StateModule>>,
    printed: &[PrintedForm],
    cover: &mut Cover,
) {
    let graph = session.graph();
    let is_mfj = graph.get_value("us.filing_status").as_str() == Some("mfj");
    let has_direct_deposit = cover.attachments.iter().any(|line| {
        let low = line.to_ascii_lowercase();
        low.contains("direct deposit") || low.contains("routing")
    });

    match state_code {
        "ca" => {
            // Normalize immutable t4a-ca-2025's stale "Form 540NR Side 5" reference to Side 6.
            for line in &mut cover.attachments {
                if line.contains("Form 540NR Side 5") {
                    *line = line.replace("Form 540NR Side 5", "Form 540NR Side 6");
                }
            }
            let is_540nr = graph_bool(graph, "ca.f540nr.required")
                || graph
                    .get_value("ca.residency.status")
                    .as_str()
                    .is_some_and(|s| {
                        matches!(s, "nonresident" | "part_year" | "part_year_resident")
                    })
                || printed.iter().any(|f| f.form_code() == "f540nr");
            let sig_line = if is_540nr {
                if is_mfj {
                    "SIGN & DATE (California Form 540NR, Side 6 - Sign Here): Both spouses/RDPs must handwrite signatures and date in ink."
                } else {
                    "SIGN & DATE (California Form 540NR, Side 6 - Sign Here): Handwrite your signature and date in ink."
                }
            } else if is_mfj {
                "SIGN & DATE (California Form 540, Side 6 - Sign Here): Both spouses/RDPs must handwrite signatures and date in ink."
            } else {
                "SIGN & DATE (California Form 540, Side 6 - Sign Here): Handwrite your signature and date in ink."
            };
            cover
                .attachments
                .retain(|line| !line.to_ascii_lowercase().contains("sign and date"));
            cover.attachments.insert(0, sig_line.into());

            let ca_refund = if is_540nr {
                graph_money(graph, "ca.f540nr.l125")
            } else {
                graph_money(graph, "ca.f540.l115")
            };
            if ca_refund > Money::ZERO && !has_direct_deposit {
                let dd_line = if is_540nr {
                    "BANK DIRECT DEPOSIT (California Form 540NR, Side 5 - Line 126; Line 127 for 2nd account): Write your 9-digit routing number, check Checking or Savings, write your account number, and enter your Line 125 refund amount (whole dollars)."
                } else {
                    "BANK DIRECT DEPOSIT (California Form 540, Side 5 - Line 116; Line 117 for 2nd account): Write your 9-digit routing number, check Checking or Savings, write your account number, and enter your Line 115 refund amount (whole dollars)."
                };
                cover.attachments.insert(1, dd_line.into());
            }
        }
        "ny" => {
            let is_it203 = graph_bool(graph, "ny.it203.required")
                || printed.iter().any(|f| f.form_code() == "it203");
            let sig_line = if is_it203 {
                if is_mfj {
                    "SIGN & DATE (New York Form IT-203, Page 4 - Taxpayers must sign here): Both spouses must handwrite signatures and date in ink."
                } else {
                    "SIGN & DATE (New York Form IT-203, Page 4 - Taxpayers must sign here): Handwrite your signature and date in ink."
                }
            } else if is_mfj {
                "SIGN & DATE (New York Form IT-201, Page 4 - Taxpayers must sign here): Both spouses must handwrite signatures and date in ink."
            } else {
                "SIGN & DATE (New York Form IT-201, Page 4 - Taxpayers must sign here): Handwrite your signature and date in ink."
            };
            cover
                .attachments
                .retain(|line| !line.to_ascii_lowercase().contains("sign and date"));
            cover.attachments.insert(0, sig_line.into());

            let ny_refund = if is_it203 {
                graph_money(graph, "ny.it203.l68") > Money::ZERO
                    || graph_money(graph, "ny.it203.l68b") > Money::ZERO
            } else {
                graph_money(graph, "ny.it201.l78") > Money::ZERO
                    || graph_money(graph, "ny.it201.l78b") > Money::ZERO
            };
            let has_ny_bank = !graph_text(graph, "id.refund.routing_number").is_empty()
                && !graph_text(graph, "id.refund.account_number").is_empty();
            if ny_refund && !has_ny_bank && !has_direct_deposit {
                let dd_line = if is_it203 {
                    "BANK DIRECT DEPOSIT (New York Form IT-203, Page 4 - Lines 73a-73c): Mark account type (Line 73a), write your routing number (Line 73b) and account number (Line 73c), and check direct deposit on Line 68b."
                } else {
                    "BANK DIRECT DEPOSIT (New York Form IT-201, Page 4 - Lines 83a-83c): Mark account type (Line 83a), write your routing number (Line 83b) and account number (Line 83c), and check direct deposit on Line 78b."
                };
                cover.attachments.insert(1, dd_line.into());
            }
        }
        _ => {
            let has_sign = cover
                .attachments
                .iter()
                .any(|line| line.to_ascii_lowercase().contains("sign"));
            if !has_sign {
                cover.attachments.insert(
                    0,
                    "SIGN & DATE: Handwrite your signature and date in ink on the signature page of your state return (both spouses if filing jointly).".into(),
                );
            }
            let state_refund = state_mod
                .and_then(|m| m.summary_config().refund_or_owed_line)
                .map(|line_id| graph_money(graph, &line_id))
                .unwrap_or(Money::ZERO);
            if state_refund > Money::ZERO && !has_direct_deposit {
                let insert_at = usize::from(!cover.attachments.is_empty());
                cover.attachments.insert(
                    insert_at,
                    "BANK DIRECT DEPOSIT (State Return - Direct Deposit section): For direct deposit of your state refund, write your bank routing number, account type (Checking/Savings), and account number on your state return.".into(),
                );
            }
        }
    }
}

fn active_states(session: &Session) -> Vec<String> {
    let mut states = Vec::new();
    let mut add = |s: &str| {
        let code = s.to_ascii_lowercase();
        if code != "us" && !states.contains(&code) {
            states.push(code);
        }
    };
    for s in &session.handle().states {
        add(s);
    }
    for s in &session.save_file().jurisdictions {
        add(s);
    }
    states
}

struct FederalFilingAddress {
    with_payment: Vec<String>,
    without_payment: Vec<String>,
    balance_due_unspecified: Vec<String>,
}

fn filing_address(
    with_payment_po_box: &str,
    with_payment_city_state_zip: &str,
    without_payment_city_state_zip: &str,
) -> FederalFilingAddress {
    FederalFilingAddress {
        with_payment: vec![
            "Internal Revenue Service".into(),
            with_payment_po_box.into(),
            with_payment_city_state_zip.into(),
        ],
        without_payment: vec![
            "Department of the Treasury".into(),
            "Internal Revenue Service".into(),
            without_payment_city_state_zip.into(),
        ],
        balance_due_unspecified: vec![
            "If enclosing a check or money order: Internal Revenue Service,".into(),
            format!("{with_payment_po_box}, {with_payment_city_state_zip}."),
            "Without a check or money order: Department of the Treasury,".into(),
            format!("Internal Revenue Service, {without_payment_city_state_zip}."),
        ],
    }
}

/// Returns the Form 1040 paper-filing mailing addresses for all 52 sub-federal codes (`al..wy`,
/// `dc`, `pr`) from `i1040gi (2025) p.126` ("Where Do You File?").
fn federal_filing_address_for_state(state: &str) -> Option<FederalFilingAddress> {
    let code = state.trim().to_ascii_lowercase();
    match code.as_str() {
        // i1040gi (2025) p.126 Row 1: AL, FL, GA, LA, MS, NC, SC, TN, TX
        "al" | "fl" | "ga" | "la" | "ms" | "nc" | "sc" | "tn" | "tx" => Some(filing_address(
            "P.O. Box 1214",
            "Charlotte, NC 28201-1214",
            "Austin, TX 73301-0002",
        )),
        // i1040gi (2025) p.126 Row 2: AK, CA, CO, HI, ID, KS, MI, MT, NE, NV, ND, OH, OR, SD, UT, WA, WY
        "ak" | "ca" | "co" | "hi" | "id" | "ks" | "mi" | "mt" | "ne" | "nv" | "nd" | "oh"
        | "or" | "sd" | "ut" | "wa" | "wy" => Some(filing_address(
            "P.O. Box 931000",
            "Louisville, KY 40293-1000",
            "Ogden, UT 84201-0002",
        )),
        // i1040gi (2025) p.126 Row 3: AZ, AR, NM, OK
        "az" | "ar" | "nm" | "ok" => Some(filing_address(
            "P.O. Box 931000",
            "Louisville, KY 40293-1000",
            "Austin, TX 73301-0002",
        )),
        // i1040gi (2025) p.126 Row 4: CT, DE, DC, IL, IN, IA, KY, ME, MD, MA, MN, MO, NH, NJ, NY, PA, RI, VT, VA, WV, WI
        "ct" | "de" | "dc" | "il" | "in" | "ia" | "ky" | "me" | "md" | "ma" | "mn" | "mo"
        | "nh" | "nj" | "ny" | "pa" | "ri" | "vt" | "va" | "wv" | "wi" => Some(filing_address(
            "P.O. Box 931000",
            "Louisville, KY 40293-1000",
            "Kansas City, MO 64999-0002",
        )),
        // i1040gi (2025) p.126 Row 5: U.S. territory (Puerto Rico; see also Pub. 570)
        "pr" => Some(filing_address(
            "P.O. Box 1303",
            "Charlotte, NC 28201-1303",
            "Austin, TX 73301-0215",
        )),
        _ => None,
    }
}

pub fn find_repo_root() -> PathBuf {
    if let Ok(root_env) = std::env::var("T4A_ROOT") {
        let p = PathBuf::from(root_env);
        if p.join("forms/2025").exists() {
            return p;
        }
    }
    let mut current = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    for _ in 0..10 {
        if current.join("forms/2025").exists() {
            return current;
        }
        if !current.pop() {
            break;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn export_pdf_impl(
    session: &Session,
    req: ExportPdfRequest,
) -> Result<ExportPdfResponse, SessionError> {
    let (bytes, response) = session.export_pdf_bytes()?;

    let out_path = Path::new(&req.path);
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| SessionError::Io(parent.display().to_string(), e.to_string()))?;
        }
    }

    std::fs::write(out_path, &bytes).map_err(|e| SessionError::Io(req.path, e.to_string()))?;

    Ok(response)
}

impl Session {
    /// Assemble and serialize filled official tax forms to in-memory PDF bytes (verification & reference).
    pub fn export_pdf_bytes(&self) -> Result<(Vec<u8>, ExportPdfResponse), SessionError> {
        export_pdf_bytes_impl(self)
    }
}

pub(crate) fn missing_cached_blank_error(map: &FieldMap, pdf_path: &Path) -> Option<SessionError> {
    if pdf_path.exists() {
        return None;
    }
    let rel = map.pdf.strip_prefix("research/cache/")?;
    Some(SessionError::Io(
        rel.to_string(),
        format!(
            "Official blank PDF for {} {} ({rel}) is not downloaded yet. Click \"Download & Verify\" under Official State Blank PDFs on the Export PDF screen (internet connection required) and try again.",
            map.jurisdiction.to_uppercase(),
            map.form
        ),
    ))
}

pub(crate) fn resolve_form_pdf_path(session: &Session, root: &Path, map_pdf: &str) -> PathBuf {
    let rel_cached = map_pdf.strip_prefix("research/cache/");
    let mut pdf_path = if let Some(rel) = rel_cached {
        let bundled = root.join("forms/official/2025").join(rel);
        if bundled.exists() {
            bundled
        } else {
            root.join(map_pdf)
        }
    } else {
        root.join(map_pdf)
    };
    if !pdf_path.exists()
        && let Some(rel) = rel_cached
    {
        if let Some(cache_dir) = session.forms_cache_dir() {
            let candidate = cache_dir.join(rel);
            if candidate.exists() {
                pdf_path = candidate;
            }
        }
        if !pdf_path.exists()
            && let Ok(cache_dir) = std::env::var("T4A_CACHE_DIR")
        {
            let candidate = PathBuf::from(cache_dir).join(rel);
            if candidate.exists() {
                pdf_path = candidate;
            }
        }
    }
    if !pdf_path.exists() {
        let fallback_root = find_repo_root();
        if let Some(rel) = rel_cached {
            let bundled_fallback = fallback_root.join("forms/official/2025").join(rel);
            if bundled_fallback.exists() {
                pdf_path = bundled_fallback;
            }
        }
        if !pdf_path.exists() {
            let fallback = fallback_root.join(map_pdf);
            if fallback.exists() {
                pdf_path = fallback;
            }
        }
    }
    pdf_path
}

type FieldMapsStamp = Vec<(String, u64, SystemTime)>;
type FieldMapsCacheEntry = (FieldMapsStamp, Arc<Vec<FieldMap>>);
static FIELD_MAPS_CACHE: OnceLock<RwLock<HashMap<PathBuf, FieldMapsCacheEntry>>> = OnceLock::new();

fn load_cached_field_maps(forms_dir: &Path) -> Result<Arc<Vec<FieldMap>>, SessionError> {
    let canonical_dir =
        std::fs::canonicalize(forms_dir).unwrap_or_else(|_| forms_dir.to_path_buf());
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(forms_dir)
        .map_err(|e| SessionError::Io(forms_dir.display().to_string(), e.to_string()))?
        .filter_map(std::result::Result::ok)
    {
        let p = entry.path();
        if p.extension().is_some_and(|ext| ext == "toml") {
            entries.push(p);
        }
    }
    entries.sort();

    let mut stamp: Option<FieldMapsStamp> = Some(Vec::with_capacity(entries.len()));
    for p in &entries {
        if let Some(ref mut s) = stamp {
            if let Ok(meta) = std::fs::metadata(p)
                && let Ok(modified) = meta.modified()
                && let Some(name) = p.file_name().and_then(|n| n.to_str())
            {
                s.push((name.to_string(), meta.len(), modified));
            } else {
                stamp = None;
            }
        }
    }

    if let Some(ref s) = stamp
        && let Some(cache) = FIELD_MAPS_CACHE.get()
        && let Ok(guard) = cache.read()
        && let Some((cached_stamp, cached_maps)) = guard.get(&canonical_dir)
        && cached_stamp == s
    {
        return Ok(Arc::clone(cached_maps));
    }

    let mut maps = Vec::new();
    for p in &entries {
        let content = std::fs::read_to_string(p)
            .map_err(|e| SessionError::Io(p.display().to_string(), e.to_string()))?;
        if let Ok(m) = FieldMap::parse(&content) {
            maps.push(m);
        }
    }
    let arc_maps = Arc::new(maps);
    if let Some(s) = stamp {
        let cache = FIELD_MAPS_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
        if let Ok(mut guard) = cache.write() {
            guard.insert(canonical_dir, (s, Arc::clone(&arc_maps)));
        }
    }
    Ok(arc_maps)
}

fn select_active_export_forms<'a>(
    session: &Session,
    maps: &'a [FieldMap],
    active_states: &[String],
) -> Vec<&'a FieldMap> {
    let g = session.graph();
    let m = |id: &str| graph_money(g, id);
    let b = |id: &str| graph_bool(g, id);

    let mut active_forms: Vec<&FieldMap> = Vec::new();

    for map in maps.iter() {
        let is_active = if map.jurisdiction != "us" {
            if !active_states.contains(&map.jurisdiction) {
                false
            } else if map.jurisdiction == "ca" {
                let is_ca_540nr = b("ca.f540nr.required")
                    || g.get_value("ca.residency.status")
                        .as_str()
                        .is_some_and(|s| {
                            matches!(s, "nonresident" | "part_year" | "part_year_resident")
                        });
                match map.form.as_str() {
                    // ftb.i3514.2025 ("Purpose" / "Who Must File"): do not emit an all-$0 FTB 3514
                    // when eligible flags are true but CalEITC (l75), YCTC (l76), and FYTC (l77) are all $0.
                    "f3514" => {
                        !is_ca_540nr
                            && (m("ca.f540.l75") > Money::ZERO
                                || m("ca.f540.l76") > Money::ZERO
                                || m("ca.f540.l77") > Money::ZERO)
                    }
                    // ftb.i3801.2025 ("General Information" / "Who Must File") & ftb.i3885a.2025 lines 8a-8b:
                    // do not emit FTB 3801 for positive-only rental income with zero passive losses even if
                    // FTB 3885A creates a CA/federal depreciation adjustment on Schedule CA line 5.
                    "f3801" => {
                        m("ca.ftb3801.l1b") != Money::ZERO
                            || m("ca.ftb3801.l1c") != Money::ZERO
                            || m("ca.ftb3801.l2b") != Money::ZERO
                            || m("ca.ftb3801.l2c") != Money::ZERO
                            || m("ca.ftb3801.l3") < Money::ZERO
                            || ((m("ca.schca.s1.l5.b") > Money::ZERO
                                || m("ca.schca.s1.l5.c") > Money::ZERO)
                                && (b("us.f8582.required")
                                    || (0..3).any(|p| {
                                        m(&format!("us.rental.property.{p}.l21")) < Money::ZERO
                                    })))
                    }
                    // ftb.i5805.2025; Form 540 line 113 holds the underpayment penalty (t4a-ca-2025
                    // form_required checks l114 by typo).
                    "f5805" => {
                        !is_ca_540nr
                            && (m("ca.f540.l113") > Money::ZERO
                                || m("ca.f5805.penalty") > Money::ZERO)
                    }
                    _ => {
                        if let Some(state_mod) = session
                            .state_registry()
                            .get(&map.jurisdiction, session.handle().tax_year)
                        {
                            if let Some(req) = state_mod.form_required(&map.form, session.graph()) {
                                req
                            } else {
                                has_non_zero_values(session, map)
                            }
                        } else {
                            has_non_zero_values(session, map)
                        }
                    }
                }
            } else if let Some(state_mod) = session
                .state_registry()
                .get(&map.jurisdiction, session.handle().tax_year)
            {
                if let Some(req) = state_mod.form_required(&map.form, session.graph()) {
                    req
                } else {
                    has_non_zero_values(session, map)
                }
            } else {
                has_non_zero_values(session, map)
            }
        } else {
            match map.form.as_str() {
                "f1040" => true,
                // Form 1040-SR is supported by the reader for senior oracle printouts (P05).
                // Export currently files Form 1040 for all filers.
                "f1040sr" => false,
                // Form 1040-X is exported exclusively through Session::export_amendment_pdf*.
                "f1040x" => false,
                "f1040v" => {
                    m("us.payment.amount_enclosed") > Money::ZERO
                        || (matches!(
                            g.get_value("us.payment.amount_enclosed"),
                            t4a_graph::Value::Absent
                        ) && m("us.f1040.l37") > Money::ZERO)
                }
                // i1040gi (2025) Schedule 1: attach when Part I/II net is nonzero or offsetting
                // Schedule C / Schedule E amounts net to $0 on Form 1040 line 8.
                "sch1" => {
                    m("us.f1040.l8") != Money::ZERO
                        || m("us.f1040.l10") > Money::ZERO
                        || m("us.sch1.l3") != Money::ZERO
                        || m("us.sch1.l5") != Money::ZERO
                }
                "sch1a" => m("us.f1040.l13b") > Money::ZERO,
                "sch2" => m("us.f1040.l17") > Money::ZERO || m("us.f1040.l23") > Money::ZERO,
                "sch3" => m("us.f1040.l20") > Money::ZERO || m("us.f1040.l31") > Money::ZERO,
                // irs.i1040sca.2025 p.1: attach Schedule A only when electing to itemize or
                // itemized deductions exceed the standard deduction.
                "scha" => {
                    m("us.scha.l17") > Money::ZERO
                        && (b("us.f1040.itemizes")
                            || m("us.scha.l17") > m("us.std_deduction.total"))
                        && (m("us.f1040.l12e") == m("us.scha.l17"))
                }
                "schb" => {
                    m("us.f1040.l2b") > Money::from_dollars(1500)
                        || m("us.f1040.l3b") > Money::from_dollars(1500)
                        || b("us.schb.required")
                }
                // irs.i1040sc.2025 p.1: attach Schedule C for any business with reported lines,
                // including break-even ($0 net profit) or offsetting multi-business profits/losses.
                "schc" => {
                    m("us.sch1.l3") != Money::ZERO || (0..5).any(|i| business_reported(session, i))
                }
                // irs.i1040se.2025 p.1: ignore touched-and-cleared $0 rent or 0 rental days so
                // an empty Schedule E is not emitted.
                "sche" => {
                    (0..3).any(|p| {
                        m(&format!("us.rental.property.{p}.l3")) != Money::ZERO
                            || m(&format!("us.rental.property.{p}.l20")) != Money::ZERO
                            || m(&format!("us.rental.property.{p}.l21")) != Money::ZERO
                            || m(&format!("us.rental.property.{p}.l22")) != Money::ZERO
                            || g.get_value(&format!("us.rental.property.{p}.fair_rental_days"))
                                .as_integer()
                                .unwrap_or(0)
                                > 0
                    }) || m("us.sche.l26") != Money::ZERO
                        || m("us.sche.l41") != Money::ZERO
                }
                "f8582" => b("us.f8582.required"),
                "f4562" => b("us.f4562.required"),
                "f8283" => b("us.f8283.required"),
                "schd" => m("us.f1040.l7a") != Money::ZERO || b("us.capital.schedule_required"),
                // irs.i8949.2025 p.1 & irs.i1040sd.2025 p.3 ("Exception 1"): omit Form 8949 when
                // only covered direct-to-Schedule-D 1099-B lots exist with no adjustments.
                "f8949" => f8949_required(session, map),
                "schse" => m("us.sch2.l4") > Money::ZERO,
                // f1040s8 (2025) p.1, lines 14 and 27; i1040gi (2025) p.39: attach Schedule 8812
                // when claiming the nonrefundable CTC/ODC (line 19) or the refundable ACTC (line 28).
                "sch8812" => m("us.f1040.l19") > Money::ZERO || m("us.f1040.l28") > Money::ZERO,
                // f1040sei (2025) p.1: attach only if you have a qualifying child.
                "scheic" => {
                    (m("us.f1040.l27") > Money::ZERO || m("us.f1040.l27a") > Money::ZERO)
                        && g.get_value("us.eic.qualifying_children").as_integer() > Some(0)
                }
                // i2441 (2025) p.1: Part III is required when benefits were received,
                // even when the exclusion leaves no expenses eligible for a credit.
                "f2441" => {
                    m("us.sch3.l2") > Money::ZERO
                        || m("us.f2441.l12") > Money::ZERO
                        || m("us.f2441.l13") > Money::ZERO
                }
                // irs.i5329.2025 p.1 ("Who Must File"): omit when Code 1 early distribution has no
                // exception (us.sch2.l8.no_5329), but preserve when claiming an exception (l2 > 0)
                // even if tax is reduced to $0.
                "f5329" => {
                    m("us.f5329.additional_tax") > Money::ZERO
                        || (m("us.sch2.l8") > Money::ZERO && !b("us.sch2.l8.no_5329"))
                        || m("us.f5329.taxpayer.l2") > Money::ZERO
                        || m("us.f5329.spouse.l2") > Money::ZERO
                }
                // irs.i6251.2025 p.1 ("Who Must File"): AMT transfers to Schedule 2 line 2 (not line 1).
                "f6251" => m("us.sch2.l2") > Money::ZERO || b("us.f6251.must_file"),
                "f7206" => m("us.sch1.l17") > Money::ZERO,
                // irs.i8606.2025 p.1 ("Who Must File"): never gate on unrelated Schedule 2 line 18.
                "f8606" => !f8606_active_owners(session).is_empty() || b("us.f8606.must_file"),
                "f8863" => m("us.sch3.l3") > Money::ZERO || m("us.f1040.l29") > Money::ZERO,
                "f8880" => m("us.sch3.l4") > Money::ZERO,
                // irs.i8889.2025 p.1 ("Who Must File"): emit only for spouses with HSA activity.
                "f8889" => !f8889_active_owners(session).is_empty(),
                // irs.i8959.2025 p.1 ("Who Must File"): required when Additional Medicare Tax is
                // withheld (l24 > 0) even if net tax on Schedule 2 line 11 is $0.
                "f8959" => m("us.sch2.l11") > Money::ZERO || b("us.f8959.must_file"),
                "f8960" => m("us.sch2.l12") > Money::ZERO,
                // irs.i8995.2025 p.1 ("Who Must File"): preserve when reporting loss carryforward (l16/l17).
                "f8995" => {
                    !b("us.f8995a.active")
                        && (m("us.f1040.l13a") > Money::ZERO
                            || m("us.f8995.l16") < Money::ZERO
                            || m("us.f8995.l17") < Money::ZERO)
                }
                // irs.i8995a.2025 p.1 ("Who Must File"): suppress an all-$0 Form 8995-A when QBI is
                // phased out / zero with $0 deduction and $0 loss carryforward.
                "f8995a" => {
                    b("us.f8995a.active")
                        && (m("us.f1040.l13a") > Money::ZERO
                            || m("us.f8995a.l39") > Money::ZERO
                            || m("us.f8995a.l40") > Money::ZERO
                            || m("us.f8995a.schc_l6_carryforward") > Money::ZERO)
                }
                "f2210" => m("us.f1040.l38") > Money::ZERO || m("us.f2210.penalty") > Money::ZERO,
                // irs.i1116.2025 pp. 1-3: emit Form 1116 only when full Form 1116 is active and the
                // taxpayer did not elect the IRC § 904(j) direct credit without Form 1116.
                "f1116" => {
                    b("us.f1116.full_form_active")
                        && !b("us.f1116.ws.election.l3")
                        && !f1116_active_categories(session).is_empty()
                }
                _ => has_non_zero_values(session, map),
            }
        };

        if is_active {
            active_forms.push(map);
        }
    }

    active_forms.sort_by_cached_key(|m| {
        let jur_order = if m.jurisdiction == "us" {
            0
        } else {
            active_states
                .iter()
                .position(|s| s == &m.jurisdiction)
                .map(|idx| idx + 1)
                .unwrap_or(usize::MAX)
        };
        let digits: String = m
            .sequence
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        (
            jur_order,
            digits.parse::<u16>().unwrap_or(u16::MAX),
            m.sequence[digits.len()..].to_string(),
        )
    });

    active_forms
}

fn export_form_copies(session: &Session, map: &FieldMap) -> Option<u32> {
    let g = session.graph();
    let m = |id: &str| graph_money(g, id);
    if map.jurisdiction == "us" {
        match map.form.as_str() {
            "f8863" => {
                let count = (0..5)
                    .filter(|i| m(&format!("us.f8863.{i}.aqee")) > Money::ZERO)
                    .count();
                Some(count.max(1) as u32)
            }
            "schc" => {
                let count = (0..5).filter(|i| business_reported(session, *i)).count();
                Some(count.max(1) as u32)
            }
            "f8889" => {
                let count = f8889_active_owners(session).len();
                (count > 0).then_some(count as u32)
            }
            "f8606" => {
                let count = f8606_active_owners(session).len();
                (count > 0).then_some(count as u32)
            }
            "f8949" if has_f8949_rows(session) => {
                Some(build_f8949_pages(session, map).len().max(1) as u32)
            }
            "f1116" => {
                let count = f1116_active_categories(session).len();
                (count > 0).then_some(count as u32)
            }
            _ => Some(1),
        }
    } else {
        Some(1)
    }
}

fn jurisdiction_display_name(code: &str) -> &'static str {
    match code {
        "al" => "Alabama",
        "ak" => "Alaska",
        "az" => "Arizona",
        "ar" => "Arkansas",
        "ca" => "California",
        "co" => "Colorado",
        "ct" => "Connecticut",
        "de" => "Delaware",
        "dc" => "District of Columbia",
        "fl" => "Florida",
        "ga" => "Georgia",
        "hi" => "Hawaii",
        "id" => "Idaho",
        "il" => "Illinois",
        "in" => "Indiana",
        "ia" => "Iowa",
        "ks" => "Kansas",
        "ky" => "Kentucky",
        "la" => "Louisiana",
        "me" => "Maine",
        "md" => "Maryland",
        "ma" => "Massachusetts",
        "mi" => "Michigan",
        "mn" => "Minnesota",
        "ms" => "Mississippi",
        "mo" => "Missouri",
        "mt" => "Montana",
        "ne" => "Nebraska",
        "nv" => "Nevada",
        "nh" => "New Hampshire",
        "nj" => "New Jersey",
        "nm" => "New Mexico",
        "ny" => "New York",
        "nc" => "North Carolina",
        "nd" => "North Dakota",
        "oh" => "Ohio",
        "ok" => "Oklahoma",
        "or" => "Oregon",
        "pa" => "Pennsylvania",
        "pr" => "Puerto Rico",
        "ri" => "Rhode Island",
        "sc" => "South Carolina",
        "sd" => "South Dakota",
        "tn" => "Tennessee",
        "tx" => "Texas",
        "ut" => "Utah",
        "vt" => "Vermont",
        "va" => "Virginia",
        "wa" => "Washington",
        "wv" => "West Virginia",
        "wi" => "Wisconsin",
        "wy" => "Wyoming",
        _ => "State",
    }
}

fn export_form_display(jurisdiction: &str, form: &str, tax_year: u32) -> (String, String) {
    let explicit: Option<(String, &'static str)> = match (jurisdiction, form) {
        // Federal (IRS)
        ("us", "f1040") => Some((
            format!("Form 1040 ({tax_year})"),
            "U.S. Individual Income Tax Return",
        )),
        ("us", "f1040sr") => Some((
            format!("Form 1040-SR ({tax_year})"),
            "U.S. Tax Return for Seniors",
        )),
        ("us", "f1040v") => Some((
            format!("Form 1040-V ({tax_year})"),
            "Federal Payment Voucher (balance due)",
        )),
        ("us", "f1040x") => Some((
            format!("Form 1040-X ({tax_year})"),
            "Amended U.S. Individual Income Tax Return",
        )),
        ("us", "sch1") => Some((
            "Schedule 1 (Form 1040)".into(),
            "Additional Income and Adjustments to Income",
        )),
        ("us", "sch1a") => Some(("Schedule 1-A (Form 1040)".into(), "Additional Deductions")),
        ("us", "sch2") => Some(("Schedule 2 (Form 1040)".into(), "Additional Taxes")),
        ("us", "sch3") => Some((
            "Schedule 3 (Form 1040)".into(),
            "Additional Credits and Payments",
        )),
        ("us", "scha") => Some(("Schedule A (Form 1040)".into(), "Itemized Deductions")),
        ("us", "schb") => Some((
            "Schedule B (Form 1040)".into(),
            "Interest and Ordinary Dividends",
        )),
        ("us", "schc") => Some((
            "Schedule C (Form 1040)".into(),
            "Profit or Loss From Business",
        )),
        ("us", "schd") => Some(("Schedule D (Form 1040)".into(), "Capital Gains and Losses")),
        ("us", "sche") => Some((
            "Schedule E (Form 1040)".into(),
            "Supplemental Income and Loss",
        )),
        ("us", "scheic") => Some(("Schedule EIC (Form 1040)".into(), "Earned Income Credit")),
        ("us", "schse") => Some(("Schedule SE (Form 1040)".into(), "Self-Employment Tax")),
        ("us", "sch8812") => Some((
            "Schedule 8812 (Form 1040)".into(),
            "Credits for Qualifying Children and Other Dependents",
        )),
        ("us", "f1116") => Some((format!("Form 1116 ({tax_year})"), "Foreign Tax Credit")),
        ("us", "f2210") => Some((
            format!("Form 2210 ({tax_year})"),
            "Underpayment of Estimated Tax",
        )),
        ("us", "f2441") => Some((
            format!("Form 2441 ({tax_year})"),
            "Child and Dependent Care Expenses",
        )),
        ("us", "f4562") => Some((
            format!("Form 4562 ({tax_year})"),
            "Depreciation and Amortization",
        )),
        ("us", "f5329") => Some((
            format!("Form 5329 ({tax_year})"),
            "Additional Taxes on Qualified Plans",
        )),
        ("us", "f6251") => Some((
            format!("Form 6251 ({tax_year})"),
            "Alternative Minimum Tax — Individuals",
        )),
        ("us", "f7206") => Some((
            format!("Form 7206 ({tax_year})"),
            "Self-Employed Health Insurance Deduction",
        )),
        ("us", "f8283") => Some((
            format!("Form 8283 ({tax_year})"),
            "Noncash Charitable Contributions",
        )),
        ("us", "f8582") => Some((
            format!("Form 8582 ({tax_year})"),
            "Passive Activity Loss Limitations",
        )),
        ("us", "f8606") => Some((format!("Form 8606 ({tax_year})"), "Nondeductible IRAs")),
        ("us", "f8863") => Some((
            format!("Form 8863 ({tax_year})"),
            "Education Credits (American Opportunity and Lifetime Learning)",
        )),
        ("us", "f8880") => Some((
            format!("Form 8880 ({tax_year})"),
            "Credit for Qualified Retirement Savings Contributions",
        )),
        ("us", "f8889") => Some((
            format!("Form 8889 ({tax_year})"),
            "Health Savings Accounts (HSAs)",
        )),
        ("us", "f8949") => Some((
            format!("Form 8949 ({tax_year})"),
            "Sales and Other Dispositions of Capital Assets",
        )),
        ("us", "f8959") => Some((format!("Form 8959 ({tax_year})"), "Additional Medicare Tax")),
        ("us", "f8960") => Some((
            format!("Form 8960 ({tax_year})"),
            "Net Investment Income Tax",
        )),
        ("us", "f8995") => Some((
            format!("Form 8995 ({tax_year})"),
            "Qualified Business Income Deduction Simplified Computation",
        )),
        ("us", "f8995a") => Some((
            format!("Form 8995-A ({tax_year})"),
            "Qualified Business Income Deduction",
        )),

        // California (FTB)
        ("ca", "f540") => Some((
            format!("California Form 540 ({tax_year})"),
            "California Resident Income Tax Return",
        )),
        ("ca", "f540nr") => Some((
            format!("California Form 540NR ({tax_year})"),
            "California Nonresident or Part-Year Resident Return",
        )),
        ("ca", "schca") => Some((
            format!("CA Schedule CA (540) ({tax_year})"),
            "California Adjustments — Residents",
        )),
        ("ca", "schcanr") => Some((
            format!("CA Schedule CA (540NR) ({tax_year})"),
            "California Adjustments — Nonresidents or Part-Year Residents",
        )),
        ("ca", "schd") => Some((
            format!("CA Schedule D (540) ({tax_year})"),
            "California Capital Gain or Loss Adjustment",
        )),
        ("ca", "f3506") => Some((
            format!("FTB 3506 ({tax_year})"),
            "Child and Dependent Care Expenses Credit",
        )),
        ("ca", "f3514") => Some((
            format!("FTB 3514 ({tax_year})"),
            "California Earned Income Tax Credit",
        )),
        ("ca", "f3532") => Some((
            format!("FTB 3532 ({tax_year})"),
            "Head of Household Filing Status Schedule",
        )),
        ("ca", "f3801") => Some((
            format!("FTB 3801 ({tax_year})"),
            "Passive Activity Loss Limitations",
        )),
        ("ca", "f3885a") => Some((
            format!("FTB 3885A ({tax_year})"),
            "Depreciation and Amortization Adjustments",
        )),
        ("ca", "f5805") => Some((
            format!("FTB 5805 ({tax_year})"),
            "Underpayment of Estimated Tax by Individuals",
        )),

        // New York (NYS-DTF)
        ("ny", "it201") => Some((
            format!("New York Form IT-201 ({tax_year})"),
            "Resident Income Tax Return",
        )),
        ("ny", "it201att") => Some((
            format!("NY Form IT-201-ATT ({tax_year})"),
            "Other Tax Credits and Taxes",
        )),
        ("ny", "it201v") => Some((
            format!("NY Form IT-201-V ({tax_year})"),
            "Payment Voucher for Income Tax Returns",
        )),
        ("ny", "it203") => Some((
            format!("New York Form IT-203 ({tax_year})"),
            "Nonresident and Part-Year Resident Return",
        )),
        ("ny", "it203att") => Some((
            format!("NY Form IT-203-ATT ({tax_year})"),
            "Other Tax Credits and Taxes (Nonresident)",
        )),
        ("ny", "it203b") => Some((
            format!("NY Form IT-203-B ({tax_year})"),
            "Nonresident and Part-Year Resident Income Allocation",
        )),
        ("ny", "it2") => Some((
            format!("NY Form IT-2 ({tax_year})"),
            "Summary of W-2 Statements",
        )),
        ("ny", "it1099r") => Some((
            format!("NY Form IT-1099-R ({tax_year})"),
            "Summary of Federal Form 1099-R Statements",
        )),
        ("ny", "it112r") => Some((
            format!("NY Form IT-112-R ({tax_year})"),
            "New York State Resident Credit",
        )),
        ("ny", "it196") => Some((
            format!("NY Form IT-196 ({tax_year})"),
            "New York Resident, Nonresident, and Part-Year Itemized Deductions",
        )),
        ("ny", "it209") => Some((
            format!("NY Form IT-209 ({tax_year})"),
            "Claim for Noncustodial Parent New York State Earned Income Credit",
        )),
        ("ny", "it213") => Some((
            format!("NY Form IT-213 ({tax_year})"),
            "Claim for Empire State Child Credit",
        )),
        ("ny", "it214") => Some((
            format!("NY Form IT-214 ({tax_year})"),
            "Claim for Real Property Tax Credit",
        )),
        ("ny", "it215") => Some((
            format!("NY Form IT-215 ({tax_year})"),
            "Claim for Earned Income Credit",
        )),
        ("ny", "it216") => Some((
            format!("NY Form IT-216 ({tax_year})"),
            "Claim for Child and Dependent Care Credit",
        )),
        ("ny", "it225") => Some((
            format!("NY Form IT-225 ({tax_year})"),
            "New York State Modifications",
        )),
        ("ny", "it227") => Some((
            format!("NY Form IT-227 ({tax_year})"),
            "New York State Voluntary Contributions",
        )),
        ("ny", "it272") => Some((
            format!("NY Form IT-272 ({tax_year})"),
            "Claim for College Tuition Credit or Itemized Deduction",
        )),
        ("ny", "it360_1") => Some((
            format!("NY Form IT-360.1 ({tax_year})"),
            "Change of City Resident Status",
        )),
        ("ny", "it2105_9") => Some((
            format!("NY Form IT-2105.9 ({tax_year})"),
            "Underpayment of Estimated Tax by Individuals",
        )),
        ("ny", "y203") => Some((
            format!("NY Form Y-203 ({tax_year})"),
            "Yonkers Nonresident Earnings Tax Return",
        )),

        // Other states, DC, and Puerto Rico
        ("al", "f40") => Some((
            format!("Alabama Form 40 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("ar", "f1000f") => Some((
            format!("Arkansas Form AR1000F ({tax_year})"),
            "Full Year Resident Individual Income Tax Return",
        )),
        ("az", "f140") => Some((
            format!("Arizona Form 140 ({tax_year})"),
            "Resident Personal Income Tax Return",
        )),
        ("co", "dr0104") => Some((
            format!("Colorado Form DR 0104 ({tax_year})"),
            "Colorado Individual Income Tax Return",
        )),
        ("ct", "f1040") => Some((
            format!("Connecticut Form CT-1040 ({tax_year})"),
            "Resident Income Tax Return",
        )),
        ("dc", "d40") => Some((
            format!("DC Form D-40 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("dc", "schi") => Some((
            format!("DC Schedule I ({tax_year})"),
            "Additions to and Subtractions from Federal AGI",
        )),
        ("dc", "schs") => Some((
            format!("DC Schedule S ({tax_year})"),
            "Supplemental Information and Dependents",
        )),
        ("de", "pitres") => Some((
            format!("Delaware Form PIT-RES ({tax_year})"),
            "Resident Individual Income Tax Return",
        )),
        ("de", "pitrss") => Some((
            format!("Delaware Schedule PIT-RSS ({tax_year})"),
            "Taxpayer Identification & Resident Schedule",
        )),
        ("ga", "f500") => Some((
            format!("Georgia Form 500 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("hi", "n11") => Some((
            format!("Hawaii Form N-11 ({tax_year})"),
            "Individual Income Tax Return (Resident)",
        )),
        ("ia", "ia1040") => Some((
            format!("Iowa Form IA 1040 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("id", "f40") => Some((
            format!("Idaho Form 40 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("il", "il1040") => Some((
            format!("Illinois Form IL-1040 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("in", "it40") => Some((
            format!("Indiana Form IT-40 ({tax_year})"),
            "Full-Year Resident Individual Income Tax Return",
        )),
        ("ks", "k40") => Some((
            format!("Kansas Form K-40 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("ky", "f740") => Some((
            format!("Kentucky Form 740 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("la", "it540") => Some((
            format!("Louisiana Form IT-540 ({tax_year})"),
            "Resident Individual Income Tax Return",
        )),
        ("ma", "f1") => Some((
            format!("Massachusetts Form 1 ({tax_year})"),
            "Resident Income Tax Return",
        )),
        ("md", "f502") => Some((
            format!("Maryland Form 502 ({tax_year})"),
            "Resident Income Tax Return",
        )),
        ("me", "f1040me") => Some((
            format!("Maine Form 1040ME ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("mi", "mi1040") => Some((
            format!("Michigan Form MI-1040 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("mi", "sch1") => Some((
            format!("Michigan Schedule 1 ({tax_year})"),
            "Additions and Subtractions",
        )),
        ("mi", "schedulew") => Some((
            format!("Michigan Schedule W ({tax_year})"),
            "Withholding Tax Schedule",
        )),
        ("mi", "f4884") => Some((
            format!("Michigan Form 4884 ({tax_year})"),
            "Pension Schedule",
        )),
        ("mn", "m1") => Some((
            format!("Minnesota Form M1 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("mo", "f1040") => Some((
            format!("Missouri Form MO-1040 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("ms", "f80105") => Some((
            format!("Mississippi Form 80-105 ({tax_year})"),
            "Resident Individual Income Tax Return",
        )),
        ("mt", "f2") => Some((
            format!("Montana Form 2 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("mt", "sch1") => Some((
            format!("Montana Schedule I ({tax_year})"),
            "Montana Additions and Subtractions",
        )),
        ("nc", "d400") => Some((
            format!("North Carolina Form D-400 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("nc", "d400scha") => Some((
            format!("NC Form D-400 Schedule A ({tax_year})"),
            "N.C. Itemized Deductions",
        )),
        ("nc", "d400schs") => Some((
            format!("NC Form D-400 Schedule S ({tax_year})"),
            "Supplemental Schedule",
        )),
        ("nd", "nd1") => Some((
            format!("North Dakota Form ND-1 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("ne", "f1040n") => Some((
            format!("Nebraska Form 1040N ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("nj", "nj1040") => Some((
            format!("New Jersey Form NJ-1040 ({tax_year})"),
            "Resident Income Tax Return",
        )),
        ("nm", "pit1") => Some((
            format!("New Mexico Form PIT-1 ({tax_year})"),
            "Personal Income Tax Return",
        )),
        ("oh", "it1040") => Some((
            format!("Ohio Form IT 1040 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("ok", "f511") => Some((
            format!("Oklahoma Form 511 ({tax_year})"),
            "Resident Individual Income Tax Return",
        )),
        ("or", "or40") => Some((
            format!("Oregon Form OR-40 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("pa", "pa40") => Some((
            format!("Pennsylvania Form PA-40 ({tax_year})"),
            "Personal Income Tax Return",
        )),
        ("pr", "f482") => Some((
            format!("Puerto Rico Form 482 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("ri", "ri1040") => Some((
            format!("Rhode Island Form RI-1040 ({tax_year})"),
            "Resident Individual Income Tax Return",
        )),
        ("ri", "schm") => Some((
            format!("Rhode Island Schedule M ({tax_year})"),
            "Modifications Increasing and Decreasing Federal AGI",
        )),
        ("sc", "sc1040") => Some((
            format!("South Carolina Form SC1040 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("ut", "tc40") => Some((
            format!("Utah Form TC-40 ({tax_year})"),
            "Individual Income Tax Return",
        )),
        ("va", "f760") => Some((
            format!("Virginia Form 760 ({tax_year})"),
            "Resident Individual Income Tax Return",
        )),
        ("vt", "in111") => Some((
            format!("Vermont Form IN-111 ({tax_year})"),
            "Income Tax Return",
        )),
        ("wi", "form1") => Some((
            format!("Wisconsin Form 1 ({tax_year})"),
            "Income Tax Return",
        )),
        ("wv", "f_it140") => Some((
            format!("West Virginia Form IT-140 ({tax_year})"),
            "Personal Income Tax Return",
        )),
        _ => None,
    };

    if let Some((code, name)) = explicit {
        return (code, name.into());
    }

    let state = jurisdiction_display_name(jurisdiction);
    let normalized = form.replace('_', " ").to_ascii_uppercase();
    (
        format!("{state} {normalized} ({tax_year})"),
        "Official tax form or schedule".into(),
    )
}

/// Lists the exact official forms that `export_pdf_bytes` will assemble for the current session,
/// in statutory attachment-sequence order.
pub fn list_export_forms_impl(session: &Session) -> Vec<ExportFormPreview> {
    let tax_year = session.handle().tax_year;
    let active_states = active_states(session);
    if tax_year != 2025 {
        let (code, name) = export_form_display("us", "f1040", tax_year);
        let mut out = vec![ExportFormPreview {
            jurisdiction: "us".into(),
            form: "f1040".into(),
            code,
            name,
            copies: 1,
        }];
        for st in &active_states {
            let state = jurisdiction_display_name(st);
            out.push(ExportFormPreview {
                jurisdiction: st.clone(),
                form: "return".into(),
                code: format!("{state} Return ({tax_year})"),
                name: "Planned state individual income tax return & schedules".into(),
                copies: 1,
            });
        }
        return out;
    }

    let root = session
        .forms_root()
        .map(Path::to_path_buf)
        .unwrap_or_else(find_repo_root);
    let forms_dir = root.join("forms/2025");
    let Ok(maps) = load_cached_field_maps(&forms_dir) else {
        let (code, name) = export_form_display("us", "f1040", tax_year);
        return vec![ExportFormPreview {
            jurisdiction: "us".into(),
            form: "f1040".into(),
            code,
            name,
            copies: 1,
        }];
    };

    select_active_export_forms(session, &maps, &active_states)
        .into_iter()
        .filter_map(|map| {
            let copies = export_form_copies(session, map)?;
            let (code, name) = export_form_display(&map.jurisdiction, &map.form, tax_year);
            Some(ExportFormPreview {
                jurisdiction: map.jurisdiction.clone(),
                form: map.form.clone(),
                code,
                name,
                copies,
            })
        })
        .collect()
}

pub fn export_pdf_bytes_impl(
    session: &Session,
) -> Result<(Vec<u8>, ExportPdfResponse), SessionError> {
    let tax_year = session.handle().tax_year;
    if tax_year != 2025 {
        return Err(SessionError::Graph(format!(
            "Official fillable IRS PDFs for tax year {tax_year} have not been published yet; paper-filing PDF export requires final {tax_year} forms."
        )));
    }
    validate_filing_export(session)?;
    validate_credit_export(session)?;
    validate_household_export(session)?;

    let root = session
        .forms_root()
        .map(Path::to_path_buf)
        .unwrap_or_else(find_repo_root);
    let forms_dir = root.join("forms/2025");
    if !forms_dir.exists() {
        return Err(SessionError::Io(
            forms_dir.display().to_string(),
            "forms/2025 directory not found".into(),
        ));
    }

    let maps = load_cached_field_maps(&forms_dir)?;

    let active_states = active_states(session);

    let g = session.graph();
    let m = |id: &str| graph_money(g, id);
    let b = |id: &str| graph_bool(g, id);

    let active_forms = select_active_export_forms(session, &maps, &active_states);

    let mut fed_printed: Vec<PrintedForm> = Vec::new();
    let mut state_printed: BTreeMap<String, Vec<PrintedForm>> = BTreeMap::new();
    let mut form_names: Vec<String> = Vec::new();

    for map in active_forms {
        let pdf_path = resolve_form_pdf_path(session, &root, &map.pdf);
        if let Some(err) = missing_cached_blank_error(map, &pdf_path) {
            return Err(err);
        }
        let doc = t4a_pdf::load(&pdf_path)
            .map_err(|e| SessionError::Io(pdf_path.display().to_string(), e.to_string()))?;

        if map.form == "f8863" {
            // i8863 (2025) p.8: keep one summary and repeat official page 2 per student.
            let students: Vec<_> = (0..5)
                .filter(|i| m(&format!("us.f8863.{i}.aqee")) > Money::ZERO)
                .collect();
            for (position, student) in students.into_iter().enumerate() {
                let values = extract_form_values_for_instance(session, map, Some(student));
                let printed = fill(doc.clone(), map, &values)
                    .and_then(|f| f.flatten())
                    .map_err(|e| SessionError::Graph(e.to_string()))?;
                fed_printed.push(if position == 0 {
                    printed
                } else {
                    printed
                        .retain_pages(&[2])
                        .map_err(|e| SessionError::Graph(e.to_string()))?
                });
            }
            form_names.push(map.form.clone());
            continue;
        }
        if map.form == "schc" {
            // i1040sc (2025) Line A: complete a separate Schedule C for each business.
            for business in (0..5).filter(|i| business_reported(session, *i)) {
                let values = extract_form_values_for_instance(session, map, Some(business));
                fed_printed.push(
                    fill(doc.clone(), map, &values)
                        .and_then(|f| f.flatten())
                        .map_err(|e| SessionError::Graph(e.to_string()))?,
                );
            }
            form_names.push(map.form.clone());
            continue;
        }
        if map.form == "f8889" {
            // irs.i8889.2025 p.1 ("Who Must File"): file a separate Form 8889 for each spouse with HSA activity.
            let owners = f8889_active_owners(session);
            if owners.is_empty() {
                continue;
            }
            for owner in owners {
                let values = extract_form_values_for_owner(session, map, owner);
                fed_printed.push(
                    fill(doc.clone(), map, &values)
                        .and_then(|f| f.flatten())
                        .map_err(|e| SessionError::Graph(e.to_string()))?,
                );
            }
            form_names.push(map.form.clone());
            continue;
        }
        if map.form == "f8606" {
            // irs.i8606.2025 p.1 ("Who Must File"): file a separate Form 8606 for each spouse.
            let owners = f8606_active_owners(session);
            if owners.is_empty() {
                continue;
            }
            for owner in owners {
                let values = extract_form_values_for_owner(session, map, owner);
                fed_printed.push(
                    fill(doc.clone(), map, &values)
                        .and_then(|f| f.flatten())
                        .map_err(|e| SessionError::Graph(e.to_string()))?,
                );
            }
            form_names.push(map.form.clone());
            continue;
        }
        if map.form == "f8949" && has_f8949_rows(session) {
            // irs.i8949.2025 pp. 3-4: separate Form 8949 copies per category (Box A/B/C/I
            // short-term, Box D/E/F/L long-term), up to 11 rows per printed page.
            let pages = build_f8949_pages(session, map);
            for values in pages {
                fed_printed.push(
                    fill(doc.clone(), map, &values)
                        .and_then(|f| f.flatten())
                        .map_err(|e| SessionError::Graph(e.to_string()))?,
                );
            }
            form_names.push(map.form.clone());
            continue;
        }
        if map.form == "f1116" {
            // irs.i1116.2025 pp. 1, 25: file a separate Form 1116 per active category of income
            // and complete Part IV (Lines 25-35) on only ONE copy — the one with the largest
            // Line 24 credit.
            let mut cats = f1116_active_categories(session);
            if cats.is_empty() {
                continue;
            }
            let summary_idx = cats
                .iter()
                .enumerate()
                .max_by_key(|(_, cat)| m(&format!("us.f1116.{cat}.l24")))
                .map(|(i, _)| i)
                .unwrap_or(0);
            if summary_idx != 0 {
                let summary_cat = cats.remove(summary_idx);
                cats.insert(0, summary_cat);
            }
            for (idx, cat) in cats.into_iter().enumerate() {
                let values = extract_f1116_values_for_category(session, cat, idx == 0);
                fed_printed.push(
                    fill(doc.clone(), map, &values)
                        .and_then(|f| f.flatten())
                        .map_err(|e| SessionError::Graph(e.to_string()))?,
                );
            }
            form_names.push(map.form.clone());
            continue;
        }
        let values = extract_form_values(session, map);
        let filled = fill(doc, map, &values).map_err(|e| SessionError::Graph(e.to_string()))?;
        let printed = filled
            .flatten()
            .map_err(|e| SessionError::Graph(e.to_string()))?;
        form_names.push(map.form.clone());

        if map.jurisdiction == "us" {
            fed_printed.push(printed);
        } else {
            state_printed
                .entry(map.jurisdiction.clone())
                .or_default()
                .push(printed);
        }
    }

    let is_fed_balance_due = graph_money(session.graph(), "us.f1040.l37") > Money::ZERO;
    let payment_enclosed = graph_money(session.graph(), "us.payment.amount_enclosed");
    // i1040gi (2025) p.126, Where Do You File?: all 52 sub-federal codes (50 states + DC + PR)
    // map to their table row; federal-only or unrecognized jurisdictions fall back to the table
    // pointer instead of a guessed address.
    let known_fed_addr = active_states
        .iter()
        .find_map(|st| federal_filing_address_for_state(st));
    let fed_address = match known_fed_addr {
        Some(addr) => {
            if payment_enclosed > Money::ZERO {
                addr.with_payment
            } else if matches!(
                session.graph().get_value("us.payment.amount_enclosed"),
                t4a_graph::Value::Absent
            ) && is_fed_balance_due
            {
                addr.balance_due_unspecified
            } else {
                addr.without_payment
            }
        }
        None => vec![
            "Use the address for your state in the Form 1040 instructions (2025),".into(),
            "page 126, \"Where Do You File?\"".into(),
        ],
    };
    let is_mfj = session.graph().get_value("us.filing_status").as_str() == Some("mfj");
    let is_fed_refund = graph_money(session.graph(), "us.f1040.l35a") > Money::ZERO
        || graph_money(session.graph(), "us.f1040.l34") > Money::ZERO;
    let has_fed_bank_info = !graph_text(session.graph(), "id.bank.routing").is_empty()
        && !graph_text(session.graph(), "id.bank.account").is_empty();
    let prior_year = session.handle().tax_year.saturating_sub(1);
    let mut fed_attachments = vec![if is_mfj {
        "SIGN & DATE (Form 1040, Page 2 - Sign Here): Both spouses must handwrite signatures and date in ink. Typed or stamped signatures are invalid.".into()
    } else {
        "SIGN & DATE (Form 1040, Page 2 - Sign Here): Handwrite your signature and date in ink. Typed or stamped signatures are invalid.".into()
    }];
    if is_fed_refund && !has_fed_bank_info {
        fed_attachments.push(
            "BANK DIRECT DEPOSIT (Form 1040, Page 2 - Lines 35b-35d): For direct deposit of your refund, write your 9-digit routing number (Line 35b), check Checking or Savings (Line 35c), and write your account number (Line 35d). Leave blank for a paper check.".into(),
        );
    }
    fed_attachments.push(format!(
        "IP PIN / PRIOR-YEAR AGI (Form 1040, Page 2 - Sign Here, right of Occupation): Enter your 6-digit IRS Identity Protection PIN (Notice CP01A or IRS.gov/IPPIN) ONLY if issued; otherwise leave blank. Do NOT enter prior-year AGI here ({prior_year} Form 1040, Line 11 is for e-file only)."
    ));
    fed_attachments.push(
        "ATTACHMENTS (Form 1040, Page 1): Staple Copy B of all Forms W-2 (plus original W-2 and W-2c, or Form 2439 if received) and any Form W-2G or 1099-R with federal tax withheld.".into(),
    );
    if is_fed_balance_due || payment_enclosed > Money::ZERO {
        fed_attachments.push(
            "PAYMENT (Form 1040-V): If paying by check or money order, make payable to \"United States Treasury\" and enclose payment and Form 1040-V loose (do not staple).".into(),
        );
    }
    if m("us.sch3.l1") > Money::ZERO
        && !b("us.f1116.ws.election.l3")
        && !fed_printed.iter().any(|f| f.form_code() == "f1116")
    {
        fed_attachments.push(
            "Attach Form 1116 (computed values are shown in Forms View -> Form 1116).".into(),
        );
    }
    if b("us.f8962.active") {
        fed_attachments.push(
            "Attach Form 8962 (computed values are shown in Forms View -> Form 8962).".into(),
        );
    }
    if !m("us.sche.l32").is_zero() || !m("us.sche.l37").is_zero() || !m("us.sche.l23b").is_zero() {
        fed_attachments.push(
            "Attach Schedule E Page 2 (computed Schedule K-1 values are shown in Forms View -> Schedule K-1 / Schedule E).".into(),
        );
    }
    if !m("us.f4797.l7").is_zero() || !m("us.f4797.l18b").is_zero() {
        fed_attachments.push(
            "Attach Form 4797 (computed values are shown in Forms View -> Form 4797).".into(),
        );
    }
    if b("us.f8829.0.active") {
        fed_attachments.push(
            "Attach Form 8829 (computed values are shown in Forms View -> Form 8829).".into(),
        );
    }
    if b("us.f461.required") {
        fed_attachments
            .push("Attach Form 461 (computed values are shown in Forms View -> Form 461).".into());
    }
    if m("us.schh.l26") > Money::ZERO {
        fed_attachments.push(
            "Attach Schedule H (computed values are shown in Forms View -> Schedule H).".into(),
        );
    }
    if m("us.f5695.l15") > Money::ZERO
        || m("us.f5695.l16") > Money::ZERO
        || m("us.f5695.l32") > Money::ZERO
    {
        fed_attachments.push(
            "Attach Form 5695 (computed values are shown in Forms View -> Form 5695).".into(),
        );
    }
    if m("us.f8839.l13") > Money::ZERO
        || m("us.f8839.l18a") > Money::ZERO
        || m("us.f8839.l30") > Money::ZERO
    {
        fed_attachments.push(
            "Attach Form 8839 (computed values are shown in Forms View -> Form 8839).".into(),
        );
    }
    if b("us.f8814.any_elected") {
        fed_attachments.push(
            "Attach Form 8814 (computed values are shown in Forms View -> Form 8814).".into(),
        );
    }
    if b("us.f8615.required") {
        fed_attachments.push(
            "Attach Form 8615 (computed values are shown in Forms View -> Form 8615).".into(),
        );
    }
    if b("us.f2555.filed") {
        fed_attachments.push(
            "Attach Form 2555 (computed values are shown in Forms View -> Form 2555).".into(),
        );
    }
    if collect_f8949_rows(session)
        .iter()
        .any(|r| r.is_summary_exception2)
    {
        fed_attachments.push(
            "IMPORTANT (Form 8949): Attach your original broker Form 1099-B transaction detail statement for summarized sales (Code M / Exception 2)."
                .into(),
        );
    }
    fed_attachments.push(
        "MAIL & KEEP COPY: Mail to the IRS address above (private delivery services cannot deliver to P.O. Boxes) and keep a signed copy for your records.".into(),
    );
    let fed_cover = Cover {
        mailing_address: fed_address,
        attachments: fed_attachments,
    };

    // Snapshot non-voucher federal forms in statutory attachment order before
    // `assemble("us", ...)` consumes `fed_printed`, so states that require a
    // complete copy of federal Form 1040 (and schedules) receive it automatically.
    let fed_form_codes: std::collections::BTreeSet<String> = fed_printed
        .iter()
        .map(|f| f.form_code().to_string())
        .collect();
    let fed_copy_docs: Vec<lopdf::Document> = fed_printed
        .iter()
        .filter(|f| f.form_code() != "f1040v")
        .map(|f| f.document().clone())
        .collect();
    let fed_scha_doc: Option<lopdf::Document> = fed_printed
        .iter()
        .find(|f| f.form_code() == "scha")
        .map(|f| f.document().clone());

    let fed_doc = if !fed_printed.is_empty() {
        Some(
            assemble("us", fed_printed, &fed_cover)
                .map_err(|e| SessionError::Graph(e.to_string()))?,
        )
    } else {
        None
    };

    let mut state_docs = Vec::new();
    for state_code in &active_states {
        let Some(printed) = state_printed.remove(state_code) else {
            continue;
        };
        if printed.is_empty() {
            continue;
        }
        let state_mod = session
            .state_registry()
            .get(state_code, session.handle().tax_year);
        let mut cover = if let Some(m) = &state_mod {
            if let Some(sc) = m.export_cover(session.graph()) {
                Cover {
                    mailing_address: sc.mailing_address,
                    attachments: sc.attachments,
                }
            } else {
                Cover {
                    mailing_address: vec![format!(
                        "Use the official mailing address for {}.",
                        m.display_name()
                    )],
                    attachments: vec!["Keep a copy of this return for your records.".into()],
                }
            }
        } else {
            Cover {
                mailing_address: vec![format!(
                    "Use the official mailing address for {state_code}."
                )],
                attachments: vec!["Keep a copy of this return for your records.".into()],
            }
        };
        let policy = state_federal_copy_policy(state_code, session, &fed_form_codes);
        let has_fed_note = cover.attachments.iter().any(|l| {
            let low = l.to_ascii_lowercase();
            low.contains("1040") || low.contains("federal return") || low.contains("federal copy")
        });
        match policy {
            StateFederalCopyPolicy::AttachCompleteFederalCopy
                if !fed_copy_docs.is_empty() && !has_fed_note =>
            {
                cover.attachments.push(
                    "A copy of federal Form 1040 and schedules is attached behind this return."
                        .into(),
                );
            }
            StateFederalCopyPolicy::AttachScheduleAOnly if !has_fed_note => {
                cover.attachments.push(
                    "Attach federal Schedule A (CA itemized while federal took standard deduction; FTB 540 Booklet p. 23)."
                        .into(),
                );
            }
            StateFederalCopyPolicy::DoNotAttach if !has_fed_note => {
                cover.attachments.push(
                    "Do not attach federal Form 1040 (no schedules beyond Sch A/B filed; FTB 540 Booklet p. 23)."
                        .into(),
                );
            }
            _ => {}
        }
        enrich_state_cover(
            state_code,
            session,
            state_mod.as_ref(),
            &printed,
            &mut cover,
        );
        let assembled = assemble(state_code, printed, &cover)
            .map_err(|e| SessionError::Graph(e.to_string()))?;
        let doc = match policy {
            StateFederalCopyPolicy::AttachCompleteFederalCopy if !fed_copy_docs.is_empty() => {
                let mut parts = Vec::with_capacity(1 + fed_copy_docs.len());
                parts.push(assembled);
                parts.extend(fed_copy_docs.iter().cloned());
                merge_documents(parts).map_err(|e| SessionError::Graph(e.to_string()))?
            }
            StateFederalCopyPolicy::AttachScheduleAOnly => {
                if let Some(scha) = &fed_scha_doc {
                    merge_documents(vec![assembled, scha.clone()])
                        .map_err(|e| SessionError::Graph(e.to_string()))?
                } else {
                    assembled
                }
            }
            _ => assembled,
        };
        state_docs.push(doc);
    }

    let mut docs_to_merge = Vec::new();
    if let Some(f) = fed_doc {
        docs_to_merge.push(f);
    }
    docs_to_merge.extend(state_docs);

    let final_doc = match docs_to_merge.len() {
        0 => return Err(SessionError::Graph("no active forms to export".into())),
        1 => docs_to_merge.remove(0),
        _ => merge_documents(docs_to_merge).map_err(|e| SessionError::Graph(e.to_string()))?,
    };

    let mut final_mut = final_doc;
    let mut bytes = Vec::new();
    final_mut
        .save_to(&mut bytes)
        .map_err(|e| SessionError::Io("memory".into(), e.to_string()))?;

    let pages = final_mut.get_pages().len() as u32;

    Ok((
        bytes,
        ExportPdfResponse {
            pages,
            forms: form_names,
        },
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StateFederalCopyPolicy {
    AttachCompleteFederalCopy,
    AttachScheduleAOnly,
    DoNotAttach,
    NotRequired,
}

/// Determines whether a state paper-filing packet must include a copy of federal Form 1040
/// (and supporting schedules, excluding payment voucher Form 1040-V) per verified state
/// booklet assembly instructions.
fn state_federal_copy_policy(
    state_code: &str,
    session: &Session,
    fed_form_codes: &std::collections::BTreeSet<String>,
) -> StateFederalCopyPolicy {
    let g = session.graph();
    let m = |id: &str| graph_money(g, id);
    let b = |id: &str| graph_bool(g, id);

    match state_code {
        // ftb.p540.2025 p. 23 & ftb.p540nr.2025:
        // - Form 540NR always requires a complete copy of federal Form 1040 and schedules.
        // - Form 540 full-year requires the complete federal return only when federal forms or
        //   schedules other than Schedule A or B were filed; if CA itemizes while federal takes
        //   the standard deduction, attach federal Schedule A only.
        "ca" => {
            let is_540nr = b("ca.f540nr.required")
                || g.get_value("ca.residency.status")
                    .as_str()
                    .is_some_and(|s| {
                        matches!(s, "nonresident" | "part_year" | "part_year_resident")
                    });
            if is_540nr {
                return StateFederalCopyPolicy::AttachCompleteFederalCopy;
            }
            let has_other_fed_form = fed_form_codes
                .iter()
                .any(|c| !matches!(c.as_str(), "f1040" | "f1040v" | "scha" | "schb"));
            let has_computed_other_fed = (m("us.sch3.l1") > Money::ZERO
                && !b("us.f1116.ws.election.l3"))
                || b("us.f8962.active")
                || !m("us.sche.l32").is_zero()
                || !m("us.sche.l37").is_zero()
                || !m("us.sche.l23b").is_zero()
                || !m("us.f4797.l7").is_zero()
                || !m("us.f4797.l18b").is_zero()
                || b("us.f8829.0.active")
                || b("us.f461.required")
                || m("us.schh.l26") > Money::ZERO
                || m("us.f5695.l15") > Money::ZERO
                || m("us.f5695.l16") > Money::ZERO
                || m("us.f5695.l32") > Money::ZERO
                || m("us.f8839.l13") > Money::ZERO
                || m("us.f8839.l18a") > Money::ZERO
                || m("us.f8839.l30") > Money::ZERO
                || b("us.f8814.any_elected")
                || b("us.f8615.required")
                || b("us.f2555.filed");
            if has_other_fed_form || has_computed_other_fed {
                StateFederalCopyPolicy::AttachCompleteFederalCopy
            } else if !b("us.f1040.itemizes") && m("ca.f540.l18") > m("ca.standard_deduction") {
                StateFederalCopyPolicy::AttachScheduleAOnly
            } else {
                StateFederalCopyPolicy::DoNotAttach
            }
        }
        // Always-attach states verified in crates/t4a-states-2025/src/*.rs export_cover().
        "al" | "de" | "ia" | "id" | "mn" | "ms" | "mt" | "nd" | "ne" | "or" | "vt" | "wi" => {
            StateFederalCopyPolicy::AttachCompleteFederalCopy
        }
        // Conditional states verified in crates/t4a-states-2025/src/*.rs export_cover().
        "ok" => {
            if m("ok.f511.l7") != m("ok.f511.l1") {
                StateFederalCopyPolicy::AttachCompleteFederalCopy
            } else {
                StateFederalCopyPolicy::NotRequired
            }
        }
        "ky" => {
            if fed_form_codes.contains("schc") || fed_form_codes.contains("sche") {
                StateFederalCopyPolicy::AttachCompleteFederalCopy
            } else {
                StateFederalCopyPolicy::NotRequired
            }
        }
        "ks" | "nc" => {
            let addr_state = g
                .get_value("id.taxpayer.state")
                .as_str()
                .unwrap_or("")
                .trim();
            if !addr_state.is_empty() && !addr_state.eq_ignore_ascii_case(state_code) {
                StateFederalCopyPolicy::AttachCompleteFederalCopy
            } else {
                StateFederalCopyPolicy::NotRequired
            }
        }
        "mo" => {
            if m("mo.f1040.l44") > Money::ZERO {
                StateFederalCopyPolicy::AttachCompleteFederalCopy
            } else {
                StateFederalCopyPolicy::NotRequired
            }
        }
        _ => StateFederalCopyPolicy::NotRequired,
    }
}

fn has_non_zero_values(session: &Session, map: &FieldMap) -> bool {
    for field in &map.fields {
        if field.pii && field.id.starts_with("id.") {
            continue;
        }
        let val = session.graph().get_value(&field.id);
        match val {
            t4a_graph::Value::Money(m) if !m.is_zero() => return true,
            t4a_graph::Value::Bool(b) if *b => return true,
            t4a_graph::Value::Integer(i) if *i != 0 => return true,
            t4a_graph::Value::Text(s) | t4a_graph::Value::Enum(s) if !s.is_empty() => return true,
            _ => {}
        }
    }
    false
}

/// A business has a Schedule C when any of its printed lines is nonzero.
fn business_reported(session: &Session, business: usize) -> bool {
    let prefix = format!("us.schc.{business}.l");
    session
        .graph()
        .values()
        .iter()
        .any(|(id, v)| id.starts_with(&prefix) && v.as_money().is_some_and(|m| !m.is_zero()))
}

fn has_f8949_rows(session: &Session) -> bool {
    !collect_f8949_rows(session).is_empty()
}

/// Returns `true` when Form 8949 must be attached (`irs.i8949.2025` p. 1;
/// `irs.i1040sd.2025` p. 3, Exception 1). Direct-to-Schedule-D covered 1099-B
/// lots (Box A/D with no adjustments) skip Form 8949 completely.
fn f8949_required(session: &Session, map: &FieldMap) -> bool {
    let g = session.graph();
    if graph_money(g, "us.f1040.l7a") == Money::ZERO
        && !graph_bool(g, "us.capital.schedule_required")
    {
        return false;
    }
    if has_f8949_rows(session) {
        return true;
    }
    for category in 'a'..='l' {
        for col in ['d', 'e', 'g', 'h'] {
            if graph_money(g, &format!("us.f8949.{category}.l2.{col}")) != Money::ZERO {
                return true;
            }
        }
    }
    map.fields.iter().any(|field| {
        (field.id.starts_with("us.f8949.short.") || field.id.starts_with("us.f8949.long."))
            && matches!(g.get_value(&field.id), t4a_graph::Value::Money(v) if !v.is_zero())
    })
}

/// Resolves the Form 1040 Page 1 Digital Assets Yes/No checkbox (`irs.i1040gi.2025` pp. 16-17).
fn resolve_digital_assets_answer(session: &Session) -> Option<bool> {
    let graph = session.graph();
    let has_digital_sale_doc = session.stored_documents().iter().any(|doc| {
        doc.kind.eq_ignore_ascii_case("capital-sale")
            && doc.boxes.get("digital_asset") == Some(&t4a_graph::Value::Bool(true))
    });
    let has_digital_sale_fact = graph.values().iter().any(|(id, v)| {
        id.starts_with("us.capital_sales.")
            && id.ends_with(".digital_asset")
            && *v == t4a_graph::Value::Bool(true)
    });
    let has_digital_ordinary =
        graph_money(graph, "us.digital_assets.ordinary_income") > Money::ZERO;
    if has_digital_sale_doc || has_digital_sale_fact || has_digital_ordinary {
        return Some(true);
    }
    session
        .carryover_history()
        .and_then(|h| h.digital_assets_answer)
}

#[derive(Clone)]
struct F8949RowData {
    category: char, // 'A', 'B', 'C', 'I' (short-term) or 'D', 'E', 'F', 'L' (long-term)
    is_long: bool,
    description: String,
    date_acquired: String,
    date_sold: String,
    proceeds: Money,
    basis: Money,
    codes: String,
    adjustment: Money,
    gain_or_loss: Money,
    is_summary_exception2: bool,
}

fn fit_f8949_text(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    if max_chars <= 3 {
        return trimmed.chars().take(max_chars).collect();
    }
    let mut out: String = trimmed.chars().take(max_chars - 3).collect();
    out.push_str("...");
    out
}

fn format_f8949_summary_description(payer: &str) -> String {
    const MAX_DESC: usize = 42;
    const SUFFIX: &str = " - See Attached Statement";
    const FALLBACK: &str = "See Attached Statement";
    let clean = payer.trim();
    if clean.is_empty() {
        return FALLBACK.to_string();
    }
    let combined = format!("{clean}{SUFFIX}");
    if combined.chars().count() <= MAX_DESC {
        return combined;
    }
    let max_payer = MAX_DESC.saturating_sub(SUFFIX.chars().count());
    if max_payer < 4 {
        return FALLBACK.to_string();
    }
    let short_payer = fit_f8949_text(clean, max_payer);
    format!("{short_payer}{SUFFIX}")
}

fn is_various_date(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    lower == "various" || lower.starts_with("various ")
}

fn collect_f8949_rows(session: &Session) -> Vec<F8949RowData> {
    let mut rows = Vec::new();
    for doc in session.stored_documents() {
        let kind_lower = doc.kind.to_ascii_lowercase();
        let get_str = |k: &str| {
            doc.boxes
                .get(k)
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("")
                .to_string()
        };
        let get_money_opt = |k: &str| doc.boxes.get(k).and_then(|v| v.as_money());
        let get_money = |k: &str| get_money_opt(k).unwrap_or(Money::ZERO);
        let get_bool = |k: &str| doc.boxes.get(k) == Some(&t4a_graph::Value::Bool(true));

        if kind_lower == "capital-sale" {
            let term = get_str("term").to_ascii_lowercase();
            let is_long = term == "long";
            let digital = get_bool("digital_asset");
            let category = match (is_long, digital) {
                (false, true) => 'I',
                (true, true) => 'L',
                (false, false) => 'C',
                (true, false) => 'F',
            };
            let proceeds = get_money("proceeds").round_dollars();
            let basis = get_money("basis").round_dollars();
            let expenses = get_money("selling_expenses").round_dollars();
            let wash = get_money("wash_disallowed").round_dollars();
            let collectible = get_bool("collectible");

            let mut codes_set = std::collections::BTreeSet::<char>::new();
            for ch in get_str("adjustment_codes").chars() {
                if ch.is_ascii_alphabetic() {
                    codes_set.insert(ch.to_ascii_uppercase());
                }
            }
            if collectible {
                codes_set.insert('C');
            }
            if expenses > Money::ZERO {
                codes_set.insert('E');
            }
            if wash > Money::ZERO {
                codes_set.insert('W');
            }
            let codes: String = codes_set.into_iter().collect();
            let adjustment = wash - expenses;
            let gain_or_loss = proceeds - basis + adjustment;

            let raw_desc = get_str("description");
            let exchange = get_str("exchange");
            let description = match (raw_desc.is_empty(), exchange.is_empty()) {
                (false, false) => format!("{raw_desc} ({exchange})"),
                (false, true) => raw_desc,
                (true, false) => format!("Digital asset ({exchange})"),
                (true, true) => {
                    if digital {
                        "Digital asset".into()
                    } else {
                        "Capital asset".into()
                    }
                }
            };

            rows.push(F8949RowData {
                category,
                is_long,
                description: fit_f8949_text(&description, 42),
                date_acquired: fit_f8949_text(&get_str("date_acquired"), 14),
                date_sold: fit_f8949_text(&get_str("date_sold"), 14),
                proceeds,
                basis,
                codes,
                adjustment,
                gain_or_loss,
                is_summary_exception2: false,
            });
            continue;
        }

        if kind_lower == "1099-b" {
            // Mirrors `crates/t4a-fed-2025/src/rules/capital.rs` direct-vs-Form-8949 logic.
            for lot_boxes in t4a_model::document::extract_1099b_lot_maps(doc) {
                let get_str = |k: &str| {
                    lot_boxes
                        .get(k)
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .unwrap_or("")
                        .to_string()
                };
                let get_money_opt = |k: &str| lot_boxes.get(k).and_then(|v| v.as_money());
                let get_money = |k: &str| get_money_opt(k).unwrap_or(Money::ZERO);
                let get_bool = |k: &str| lot_boxes.get(k) == Some(&t4a_graph::Value::Bool(true));

                let box5 = get_bool("5");
                let box12 = get_bool("12");
                if box5 && box12 {
                    continue;
                }
                let covered = box12 && !box5;
                let Some(raw_d) = get_money_opt("1d") else {
                    continue;
                };
                let raw_e_opt = get_money_opt("1e");
                let corrected_opt = get_money_opt("correct_basis");
                if raw_e_opt.is_none() && !(!covered && corrected_opt.is_some()) {
                    continue;
                }
                let correct_term = get_str("correct_term").to_ascii_lowercase();
                let term = if !correct_term.is_empty() {
                    correct_term.clone()
                } else {
                    get_str("2").to_ascii_lowercase()
                };
                let is_long = match term.as_str() {
                    "long" => true,
                    "short" => false,
                    _ => continue,
                };
                let category = match (is_long, covered) {
                    (false, true) => 'A',
                    (false, false) => 'B',
                    (true, true) => 'D',
                    (true, false) => 'E',
                };

                let d = raw_d.round_dollars();
                let mut e = raw_e_opt.unwrap_or(Money::ZERO).round_dollars();
                let mut g = Money::ZERO;

                let raw_codes = get_str("adjustment_codes");
                let mut codes_set = std::collections::BTreeSet::<char>::new();
                for ch in raw_codes.chars() {
                    if ch.is_ascii_alphabetic() {
                        codes_set.insert(ch.to_ascii_uppercase());
                    }
                }
                if let Some(correct) = corrected_opt {
                    if covered {
                        g += e - correct.round_dollars();
                        codes_set.insert('B');
                    } else {
                        e = correct.round_dollars();
                    }
                }
                let selling_expenses = get_money("selling_expenses").round_dollars();
                if selling_expenses > Money::ZERO {
                    g -= selling_expenses;
                    codes_set.insert('E');
                }
                let box1g = get_money("1g").round_dollars();
                let wash = get_money_opt("wash_disallowed")
                    .map(Money::round_dollars)
                    .unwrap_or(box1g);
                if wash > Money::ZERO {
                    g += wash;
                    codes_set.insert('W');
                }
                let box1f = get_money("1f").round_dollars();
                let actual_basis = corrected_opt.map(Money::round_dollars).unwrap_or(e);
                let interest = (d - actual_basis).non_negative().min(box1f).round_dollars();
                if interest > Money::ZERO {
                    g -= interest;
                    codes_set.insert('D');
                }
                let collectible = get_bool("collectible")
                    || get_bool("3.collectibles")
                    || codes_set.contains(&'C');
                if collectible {
                    codes_set.insert('C');
                }
                if !correct_term.is_empty() {
                    codes_set.insert('T');
                }

                let is_direct = covered
                    && !collectible
                    && corrected_opt.is_none()
                    && raw_codes.is_empty()
                    && correct_term.is_empty()
                    && g.is_zero()
                    && selling_expenses.is_zero()
                    && box1g.is_zero()
                    && box1f.is_zero();
                if is_direct {
                    continue;
                }

                let entry_mode = get_str("entry_mode").to_ascii_lowercase();
                let raw_desc = get_str("1a");
                let raw_acq = get_str("1b");
                let raw_sold = get_str("1c");
                let payer = get_str("payer");
                let is_summarized = entry_mode == "summary"
                    || raw_desc.is_empty()
                    || raw_acq.is_empty()
                    || raw_sold.is_empty()
                    || is_various_date(&raw_acq)
                    || is_various_date(&raw_sold);

                let (description, date_acquired, date_sold) = if is_summarized {
                    codes_set.insert('M');
                    (
                        format_f8949_summary_description(&payer),
                        "Various".to_string(),
                        "Various".to_string(),
                    )
                } else {
                    (
                        fit_f8949_text(&raw_desc, 42),
                        fit_f8949_text(&raw_acq, 14),
                        fit_f8949_text(&raw_sold, 14),
                    )
                };

                let codes: String = codes_set.into_iter().collect();
                let gain_or_loss = d - e + g;

                rows.push(F8949RowData {
                    category,
                    is_long,
                    description,
                    date_acquired,
                    date_sold,
                    proceeds: d,
                    basis: e,
                    codes,
                    adjustment: g,
                    gain_or_loss,
                    is_summary_exception2: is_summarized,
                });
            }
        }
    }
    rows
}

#[cfg(test)]
fn build_f8949_capital_sale_pages(
    session: &Session,
    map: &FieldMap,
) -> Vec<BTreeMap<String, t4a_pdf::Value>> {
    build_f8949_pages(session, map)
}

fn build_f8949_pages(session: &Session, map: &FieldMap) -> Vec<BTreeMap<String, t4a_pdf::Value>> {
    const ROWS_PER_PAGE: usize = 11;
    let rows = collect_f8949_rows(session);
    let mut short_groups: BTreeMap<char, Vec<F8949RowData>> = BTreeMap::new();
    let mut long_groups: BTreeMap<char, Vec<F8949RowData>> = BTreeMap::new();
    for row in rows {
        if row.is_long {
            long_groups.entry(row.category).or_default().push(row);
        } else {
            short_groups.entry(row.category).or_default().push(row);
        }
    }

    let mut short_chunks: Vec<(char, Vec<F8949RowData>)> = Vec::new();
    for (cat, list) in short_groups {
        for chunk in list.chunks(ROWS_PER_PAGE) {
            short_chunks.push((cat, chunk.to_vec()));
        }
    }
    let mut long_chunks: Vec<(char, Vec<F8949RowData>)> = Vec::new();
    for (cat, list) in long_groups {
        for chunk in list.chunks(ROWS_PER_PAGE) {
            long_chunks.push((cat, chunk.to_vec()));
        }
    }

    let page_count = short_chunks.len().max(long_chunks.len()).max(1);
    let mut pages = Vec::with_capacity(page_count);
    for page_idx in 0..page_count {
        let mut values = extract_form_values(session, map);
        if let Some((cat, chunk)) = short_chunks.get(page_idx) {
            values.insert(
                format!("us.f8949.l0.short.box{}", cat.to_ascii_lowercase()),
                t4a_pdf::Value::Checkbox(true),
            );
            let (mut tot_d, mut tot_e, mut tot_g, mut tot_h) =
                (Money::ZERO, Money::ZERO, Money::ZERO, Money::ZERO);
            for (r, row) in chunk.iter().enumerate() {
                values.insert(
                    format!("us.f8949.short.l1.{r}.a"),
                    t4a_pdf::Value::Text(row.description.clone()),
                );
                if !row.date_acquired.is_empty() {
                    values.insert(
                        format!("us.f8949.short.l1.{r}.b"),
                        t4a_pdf::Value::Text(row.date_acquired.clone()),
                    );
                }
                if !row.date_sold.is_empty() {
                    values.insert(
                        format!("us.f8949.short.l1.{r}.c"),
                        t4a_pdf::Value::Text(row.date_sold.clone()),
                    );
                }
                values.insert(
                    format!("us.f8949.short.l1.{r}.d"),
                    t4a_pdf::Value::Money(row.proceeds),
                );
                values.insert(
                    format!("us.f8949.short.l1.{r}.e"),
                    t4a_pdf::Value::Money(row.basis),
                );
                if !row.codes.is_empty() {
                    values.insert(
                        format!("us.f8949.short.l1.{r}.f"),
                        t4a_pdf::Value::Text(row.codes.clone()),
                    );
                }
                if !row.adjustment.is_zero() {
                    values.insert(
                        format!("us.f8949.short.l1.{r}.g"),
                        t4a_pdf::Value::Money(row.adjustment),
                    );
                }
                values.insert(
                    format!("us.f8949.short.l1.{r}.h"),
                    t4a_pdf::Value::Money(row.gain_or_loss),
                );
                tot_d += row.proceeds;
                tot_e += row.basis;
                tot_g += row.adjustment;
                tot_h += row.gain_or_loss;
            }
            values.insert("us.f8949.short.l2.d".into(), t4a_pdf::Value::Money(tot_d));
            values.insert("us.f8949.short.l2.e".into(), t4a_pdf::Value::Money(tot_e));
            if !tot_g.is_zero() {
                values.insert("us.f8949.short.l2.g".into(), t4a_pdf::Value::Money(tot_g));
            }
            values.insert("us.f8949.short.l2.h".into(), t4a_pdf::Value::Money(tot_h));
        }

        if let Some((cat, chunk)) = long_chunks.get(page_idx) {
            values.insert(
                format!("us.f8949.l0.long.box{}", cat.to_ascii_lowercase()),
                t4a_pdf::Value::Checkbox(true),
            );
            let (mut tot_d, mut tot_e, mut tot_g, mut tot_h) =
                (Money::ZERO, Money::ZERO, Money::ZERO, Money::ZERO);
            for (r, row) in chunk.iter().enumerate() {
                values.insert(
                    format!("us.f8949.long.l1.{r}.a"),
                    t4a_pdf::Value::Text(row.description.clone()),
                );
                if !row.date_acquired.is_empty() {
                    values.insert(
                        format!("us.f8949.long.l1.{r}.b"),
                        t4a_pdf::Value::Text(row.date_acquired.clone()),
                    );
                }
                if !row.date_sold.is_empty() {
                    values.insert(
                        format!("us.f8949.long.l1.{r}.c"),
                        t4a_pdf::Value::Text(row.date_sold.clone()),
                    );
                }
                values.insert(
                    format!("us.f8949.long.l1.{r}.d"),
                    t4a_pdf::Value::Money(row.proceeds),
                );
                values.insert(
                    format!("us.f8949.long.l1.{r}.e"),
                    t4a_pdf::Value::Money(row.basis),
                );
                if !row.codes.is_empty() {
                    values.insert(
                        format!("us.f8949.long.l1.{r}.f"),
                        t4a_pdf::Value::Text(row.codes.clone()),
                    );
                }
                if !row.adjustment.is_zero() {
                    values.insert(
                        format!("us.f8949.long.l1.{r}.g"),
                        t4a_pdf::Value::Money(row.adjustment),
                    );
                }
                values.insert(
                    format!("us.f8949.long.l1.{r}.h"),
                    t4a_pdf::Value::Money(row.gain_or_loss),
                );
                tot_d += row.proceeds;
                tot_e += row.basis;
                tot_g += row.adjustment;
                tot_h += row.gain_or_loss;
            }
            values.insert("us.f8949.long.l2.d".into(), t4a_pdf::Value::Money(tot_d));
            values.insert("us.f8949.long.l2.e".into(), t4a_pdf::Value::Money(tot_e));
            if !tot_g.is_zero() {
                values.insert("us.f8949.long.l2.g".into(), t4a_pdf::Value::Money(tot_g));
            }
            values.insert("us.f8949.long.l2.h".into(), t4a_pdf::Value::Money(tot_h));
        }

        pages.push(values);
    }
    pages
}

/// Returns spouses (`"taxpayer"` and/or `"spouse"`) who must file Form 8889
/// (`irs.i8889.2025` p. 1, "Who Must File": contributions including W-2 Box 12 Code W,
/// distributions, or testing-period/additional taxes).
fn f8889_active_owners(session: &Session) -> Vec<&'static str> {
    let g = session.graph();
    let mut owners = Vec::new();
    for owner in ["taxpayer", "spouse"] {
        let has_nonzero = [
            "l2",
            "l9",
            "l10",
            "l13",
            "l14a",
            "l16",
            "l17b",
            "l18",
            "l19",
            "l20",
            "l21",
            "excess_employer_income",
        ]
        .iter()
        .any(|line| graph_money(g, &format!("us.f8889.{owner}.{line}")) > Money::ZERO);
        if has_nonzero {
            owners.push(owner);
        }
    }
    owners
}

/// Returns active TY2025 Form 1116 income categories (`passive`, `general`, `branch`)
/// that have nonzero foreign income, taxes, carryover, or credit.
fn f1116_active_categories(session: &Session) -> Vec<&'static str> {
    let g = session.graph();
    let mut cats = Vec::new();
    for cat in ["passive", "general", "branch"] {
        let active = ["l1a", "l8", "l10", "l14", "l24"]
            .iter()
            .any(|line| graph_money(g, &format!("us.f1116.{cat}.{line}")) > Money::ZERO);
        if active {
            cats.push(cat);
        }
    }
    cats
}

/// Formats a rational `Rate` to 4 decimal places using exact integer arithmetic (no floats).
fn format_rate_4(r: t4a_money::Rate) -> String {
    let scale: i128 = 10_000;
    let scaled = (r.numerator().abs() * scale + r.denominator() / 2) / r.denominator();
    format!("{}.{:04}", scaled / scale, scaled % scale)
}

/// Extracts official PDF field values for one Form 1116 category copy (`passive`, `general`,
/// or `branch`). Per `irs.i1116.2025` pp. 1, 25, Part IV (Lines 25–35) is populated only on
/// the single summary copy (`include_part_iv == true`).
fn extract_f1116_values_for_category(
    session: &Session,
    cat: &str,
    include_part_iv: bool,
) -> BTreeMap<String, t4a_pdf::Value> {
    let mut values = BTreeMap::new();
    let g = session.graph();
    let m_cat = |field: &str| graph_money(g, &format!("us.f1116.{cat}.{field}"));

    if let Some(name) = resolve_identity_field(session, "id.taxpayer.name") {
        values.insert("id.taxpayer.name".into(), name);
    }
    if let Some(ssn) = resolve_identity_field(session, "id.taxpayer.ssn") {
        values.insert("id.taxpayer.ssn".into(), ssn);
    }

    // Category checkbox (irs.f1116.2025 p. 1, boxes b/c/d).
    let cat_checkbox = match cat {
        "branch" => Some("us.f1116.l0.cat.b"),
        "passive" => Some("us.f1116.l0.cat.c"),
        "general" => Some("us.f1116.l0.cat.d"),
        _ => None,
    };
    if let Some(cb_id) = cat_checkbox {
        values.insert(cb_id.into(), t4a_pdf::Value::Checkbox(true));
    }
    values.insert(
        "us.f1116.l0.resident_country".into(),
        t4a_pdf::Value::Text("United States".into()),
    );

    let countries = [("A", "a"), ("B", "b"), ("C", "c")];
    let active_countries: Vec<(&str, &str)> = countries
        .into_iter()
        .filter(|(upper, _)| {
            graph_money(g, &format!("us.f1116.{cat}.country.{upper}.gross_income")) > Money::ZERO
                || graph_money(g, &format!("us.f1116.{cat}.country.{upper}.tax_paid")) > Money::ZERO
                || graph_money(
                    g,
                    &format!("us.f1116.{cat}.country.{upper}.definitely_related_deductions"),
                ) > Money::ZERO
        })
        .collect();

    let l1a = m_cat("l1a");
    let l2 = m_cat("l2");
    let l3a = m_cat("l3a");
    let l3b = m_cat("l3b");
    let l3c = m_cat("l3c");
    let l3d = m_cat("l3d");
    let l3e = m_cat("l3e");
    let l3f = g
        .get_value(&format!("us.f1116.{cat}.l3f"))
        .as_rate()
        .unwrap_or(t4a_money::Rate::ZERO);
    let l3g = m_cat("l3g");
    let l4a = m_cat("l4a");
    let l4b = m_cat("l4b");
    let l5 = m_cat("l5");
    let l6 = m_cat("l6");
    let l7 = m_cat("l7");
    let l8 = m_cat("l8");

    values.insert("us.f1116.l8.paid".into(), t4a_pdf::Value::Checkbox(true));

    if active_countries.is_empty() {
        // Aggregate path (no explicit per-country columns populated).
        let label = if cat == "passive" && graph_money(g, "us.f1116.ws.election.l1") > Money::ZERO {
            // irs.i1116.2025 p. 11: mutual fund / RIC pass-through amounts use "RIC".
            "RIC"
        } else {
            "Various"
        };
        values.insert("us.f1116.li.a".into(), t4a_pdf::Value::Text(label.into()));
        values.insert("us.f1116.l1a.a".into(), t4a_pdf::Value::Money(l1a));
        if l2 > Money::ZERO {
            values.insert("us.f1116.l2.a".into(), t4a_pdf::Value::Money(l2));
        }
        values.insert("us.f1116.l3a.a".into(), t4a_pdf::Value::Money(l3a));
        if l3b > Money::ZERO {
            values.insert("us.f1116.l3b.a".into(), t4a_pdf::Value::Money(l3b));
        }
        values.insert("us.f1116.l3c.a".into(), t4a_pdf::Value::Money(l3c));
        values.insert("us.f1116.l3d.a".into(), t4a_pdf::Value::Money(l3d));
        values.insert("us.f1116.l3e.a".into(), t4a_pdf::Value::Money(l3e));
        values.insert(
            "us.f1116.l3f.a".into(),
            t4a_pdf::Value::Text(format_rate_4(l3f)),
        );
        values.insert("us.f1116.l3g.a".into(), t4a_pdf::Value::Money(l3g));
        if l4a > Money::ZERO {
            values.insert("us.f1116.l4a.a".into(), t4a_pdf::Value::Money(l4a));
        }
        if l4b > Money::ZERO {
            values.insert("us.f1116.l4b.a".into(), t4a_pdf::Value::Money(l4b));
        }
        if l5 > Money::ZERO {
            values.insert("us.f1116.l5.a".into(), t4a_pdf::Value::Money(l5));
        }
        values.insert("us.f1116.l6.a".into(), t4a_pdf::Value::Money(l6));

        if l8 > Money::ZERO {
            if cat == "passive" {
                let div_tax = graph_money(g, "us.foreign_tax.1099-div.creditable").min(l8);
                let int_tax = graph_money(g, "us.foreign_tax.1099-int.creditable")
                    .min((l8 - div_tax).non_negative());
                let other_tax = (l8 - div_tax - int_tax).non_negative();
                if div_tax > Money::ZERO {
                    values.insert("us.f1116.l8.a.q".into(), t4a_pdf::Value::Money(div_tax));
                }
                if int_tax > Money::ZERO {
                    values.insert("us.f1116.l8.a.s".into(), t4a_pdf::Value::Money(int_tax));
                }
                if other_tax > Money::ZERO {
                    values.insert("us.f1116.l8.a.t".into(), t4a_pdf::Value::Money(other_tax));
                }
            } else {
                values.insert("us.f1116.l8.a.t".into(), t4a_pdf::Value::Money(l8));
            }
            values.insert("us.f1116.l8.a.u".into(), t4a_pdf::Value::Money(l8));
        }
    } else {
        // Per-country path (explicit country.A/B/C columns populated).
        let shared_ded = l3g + l4a + l4b + l5;
        for (idx, (upper, lower)) in active_countries.iter().enumerate() {
            let name = g
                .get_value(&format!("us.f1116.{cat}.country.{upper}.name"))
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Various");
            values.insert(
                format!("us.f1116.li.{lower}"),
                t4a_pdf::Value::Text(name.into()),
            );
            let g_inc = graph_money(g, &format!("us.f1116.{cat}.country.{upper}.gross_income"));
            if g_inc > Money::ZERO {
                values.insert(
                    format!("us.f1116.l1a.{lower}"),
                    t4a_pdf::Value::Money(g_inc),
                );
            }
            let ded = graph_money(
                g,
                &format!("us.f1116.{cat}.country.{upper}.definitely_related_deductions"),
            );
            if ded > Money::ZERO {
                values.insert(format!("us.f1116.l2.{lower}"), t4a_pdf::Value::Money(ded));
            }
            let col_l6 = if idx == 0 { ded + shared_ded } else { ded };
            if col_l6 > Money::ZERO || idx == 0 {
                values.insert(
                    format!("us.f1116.l6.{lower}"),
                    t4a_pdf::Value::Money(col_l6),
                );
            }
            if idx == 0 {
                values.insert(format!("us.f1116.l3a.{lower}"), t4a_pdf::Value::Money(l3a));
                if l3b > Money::ZERO {
                    values.insert(format!("us.f1116.l3b.{lower}"), t4a_pdf::Value::Money(l3b));
                }
                values.insert(format!("us.f1116.l3c.{lower}"), t4a_pdf::Value::Money(l3c));
                values.insert(format!("us.f1116.l3d.{lower}"), t4a_pdf::Value::Money(l3d));
                values.insert(format!("us.f1116.l3e.{lower}"), t4a_pdf::Value::Money(l3e));
                values.insert(
                    format!("us.f1116.l3f.{lower}"),
                    t4a_pdf::Value::Text(format_rate_4(l3f)),
                );
                values.insert(format!("us.f1116.l3g.{lower}"), t4a_pdf::Value::Money(l3g));
                if l4a > Money::ZERO {
                    values.insert(format!("us.f1116.l4a.{lower}"), t4a_pdf::Value::Money(l4a));
                }
                if l4b > Money::ZERO {
                    values.insert(format!("us.f1116.l4b.{lower}"), t4a_pdf::Value::Money(l4b));
                }
                if l5 > Money::ZERO {
                    values.insert(format!("us.f1116.l5.{lower}"), t4a_pdf::Value::Money(l5));
                }
            }
            let t_paid = graph_money(g, &format!("us.f1116.{cat}.country.{upper}.tax_paid"));
            if t_paid > Money::ZERO {
                values.insert(
                    format!("us.f1116.l8.{lower}.t"),
                    t4a_pdf::Value::Money(t_paid),
                );
                values.insert(
                    format!("us.f1116.l8.{lower}.u"),
                    t4a_pdf::Value::Money(t_paid),
                );
            }
        }
    }

    // Page 1 totals.
    values.insert("us.f1116.l1a".into(), t4a_pdf::Value::Money(l1a));
    values.insert("us.f1116.l6".into(), t4a_pdf::Value::Money(l6));
    values.insert("us.f1116.l7".into(), t4a_pdf::Value::Money(l7));
    if l8 > Money::ZERO {
        values.insert("us.f1116.l8".into(), t4a_pdf::Value::Money(l8));
    }

    // Part III (Lines 9–24).
    let l9 = m_cat("l9");
    let l10 = m_cat("l10");
    let l11 = m_cat("l11");
    let l12 = m_cat("l12");
    let l13 = m_cat("l13");
    let l14 = m_cat("l14");
    let l15 = m_cat("l15");
    let l16 = m_cat("l16");
    let l17 = m_cat("l17");
    let l20 = graph_money(g, "us.f1116.l20");
    let l21 = m_cat("l21");
    let l24 = m_cat("l24");

    values.insert("us.f1116.l9".into(), t4a_pdf::Value::Money(l9));
    if l10 > Money::ZERO {
        values.insert("us.f1116.l10".into(), t4a_pdf::Value::Money(l10));
    }
    values.insert("us.f1116.l11".into(), t4a_pdf::Value::Money(l11));
    if l12 > Money::ZERO {
        values.insert("us.f1116.l12".into(), t4a_pdf::Value::Money(l12));
    }
    if l13 != Money::ZERO {
        values.insert("us.f1116.l13".into(), t4a_pdf::Value::Money(l13));
    }
    values.insert("us.f1116.l14".into(), t4a_pdf::Value::Money(l14));
    values.insert("us.f1116.l15".into(), t4a_pdf::Value::Money(l15));
    if l16 != Money::ZERO {
        values.insert("us.f1116.l16".into(), t4a_pdf::Value::Money(l16));
    }
    values.insert("us.f1116.l17".into(), t4a_pdf::Value::Money(l17));
    if l17 > Money::ZERO {
        let l18 = graph_money(g, "us.f1116.l18");
        let l19 = g
            .get_value(&format!("us.f1116.{cat}.l19"))
            .as_rate()
            .unwrap_or(t4a_money::Rate::ZERO);
        values.insert("us.f1116.l18".into(), t4a_pdf::Value::Money(l18));
        values.insert(
            "us.f1116.l19".into(),
            t4a_pdf::Value::Text(format_rate_4(l19)),
        );
    } else {
        values.insert("us.f1116.l19".into(), t4a_pdf::Value::Text("0.0000".into()));
    }
    values.insert("us.f1116.l20".into(), t4a_pdf::Value::Money(l20));
    values.insert("us.f1116.l21".into(), t4a_pdf::Value::Money(l21));
    values.insert("us.f1116.l23".into(), t4a_pdf::Value::Money(l21));
    values.insert("us.f1116.l24".into(), t4a_pdf::Value::Money(l24));

    // Part IV (Lines 25–35) on the single summary copy only (irs.i1116.2025 pp. 1, 25).
    // Note: official 2025 Form 1116 maps Line 26 = branch, Line 27 = passive, Line 28 = general.
    if include_part_iv {
        let branch_l24 = graph_money(g, "us.f1116.branch.l24");
        let passive_l24 = graph_money(g, "us.f1116.passive.l24");
        let general_l24 = graph_money(g, "us.f1116.general.l24");
        let l32 = graph_money(g, "us.f1116.l32");
        let l33 = graph_money(g, "us.f1116.l33");
        let l34 = graph_money(g, "us.f1116.l34");
        let l35 = graph_money(g, "us.f1116.l35");
        if branch_l24 > Money::ZERO {
            values.insert("us.f1116.l26".into(), t4a_pdf::Value::Money(branch_l24));
        }
        if passive_l24 > Money::ZERO {
            values.insert("us.f1116.l27".into(), t4a_pdf::Value::Money(passive_l24));
        }
        if general_l24 > Money::ZERO {
            values.insert("us.f1116.l28".into(), t4a_pdf::Value::Money(general_l24));
        }
        values.insert("us.f1116.l32".into(), t4a_pdf::Value::Money(l32));
        values.insert("us.f1116.l33".into(), t4a_pdf::Value::Money(l33));
        if l34 > Money::ZERO {
            values.insert("us.f1116.l34".into(), t4a_pdf::Value::Money(l34));
        }
        values.insert("us.f1116.l35".into(), t4a_pdf::Value::Money(l35));
    }

    values
}

/// Returns spouses (`"taxpayer"` and/or `"spouse"`) who must file Form 8606
/// (`irs.i8606.2025` p. 1, "Who Must File": nondeductible traditional IRA contributions,
/// Roth conversions, distributions with basis, or nonqualified Roth distributions).
fn f8606_active_owners(session: &Session) -> Vec<&'static str> {
    let g = session.graph();
    let mut owners = Vec::new();
    for owner in ["taxpayer", "spouse"] {
        let m = |line: &str| graph_money(g, &format!("us.f8606.{owner}.{line}"));
        let has_basis = m("l1") > Money::ZERO || m("l2") > Money::ZERO || m("l3") > Money::ZERO;
        let must_file = m("l1") > Money::ZERO
            || m("l8") > Money::ZERO
            || m("l16") > Money::ZERO
            || (m("l7") > Money::ZERO && has_basis)
            || m("l18") > Money::ZERO
            || m("l19") > Money::ZERO;
        if must_file {
            owners.push(owner);
        }
    }
    owners
}

/// Extracts PDF field values for a single-spouse form (`f8889` or `f8606`), routing
/// identity fields to `id.spouse.*` when `owner == "spouse"` and line ids to `us.{form}.{owner}.*`.
pub fn extract_form_values_for_owner(
    session: &Session,
    map: &FieldMap,
    owner: &str,
) -> BTreeMap<String, t4a_pdf::Value> {
    let mut values = BTreeMap::new();
    let graph = session.graph();
    let is_spouse = owner == "spouse";

    for field in &map.fields {
        let id = if field.pii && field.id.starts_with("id.") {
            if is_spouse {
                field.id.replacen("id.taxpayer.", "id.spouse.", 1)
            } else {
                field.id.clone()
            }
        } else if map.form == "f8889" && field.id == "us.f8889.l1.self" {
            let cov = graph
                .get_value(&format!("us.f8889.{owner}.l1"))
                .as_str()
                .map(str::to_owned);
            if cov.as_deref() == Some("self_only") {
                values.insert(field.id.clone(), t4a_pdf::Value::Checkbox(true));
            }
            continue;
        } else if map.form == "f8889" && field.id == "us.f8889.l1.family" {
            let cov = graph
                .get_value(&format!("us.f8889.{owner}.l1"))
                .as_str()
                .map(str::to_owned);
            if cov.as_deref() == Some("family") {
                values.insert(field.id.clone(), t4a_pdf::Value::Checkbox(true));
            }
            continue;
        } else if map.form == "f8606"
            && (field.id == "us.f8606.l10.integer" || field.id == "us.f8606.l10.fraction")
        {
            if let Some(r) = graph.get_value(&format!("us.f8606.{owner}.l10")).as_rate() {
                // irs.i8606.2025 Line 10: decimal rounded to at least 3 places; use 4 decimal places.
                let scale: i128 = 10_000;
                let scaled = (r.numerator().abs() * scale + r.denominator() / 2) / r.denominator();
                let text = if field.id.ends_with(".integer") {
                    (scaled / scale).to_string()
                } else {
                    format!("{:04}", scaled % scale)
                };
                values.insert(field.id.clone(), t4a_pdf::Value::Text(text));
            }
            continue;
        } else if let Some(rest) = field.id.strip_prefix("us.f8889.") {
            format!("us.f8889.{owner}.{rest}")
        } else if let Some(rest) = field.id.strip_prefix("us.f8606.") {
            format!("us.f8606.{owner}.{rest}")
        } else {
            field.id.clone()
        };

        if field.pii && id.starts_with("id.") {
            if let Some(v) = resolve_identity_field(session, &id) {
                values.insert(field.id.clone(), v);
            }
            continue;
        }
        let gval = graph.get_value(&id);
        match gval {
            t4a_graph::Value::Money(m) => {
                values.insert(field.id.clone(), t4a_pdf::Value::Money(*m));
            }
            t4a_graph::Value::Bool(b) => {
                values.insert(field.id.clone(), t4a_pdf::Value::Checkbox(*b));
            }
            t4a_graph::Value::Integer(i) if field.kind == t4a_pdf::FieldKind::MoneyDollars => {
                values.insert(
                    field.id.clone(),
                    t4a_pdf::Value::Money(Money::from_dollars(*i)),
                );
            }
            t4a_graph::Value::Integer(i) => {
                values.insert(field.id.clone(), t4a_pdf::Value::Text(i.to_string()));
            }
            t4a_graph::Value::Date(d) => {
                values.insert(field.id.clone(), t4a_pdf::Value::Text(d.to_string()));
            }
            t4a_graph::Value::Enum(s) | t4a_graph::Value::Text(s) => {
                values.insert(field.id.clone(), t4a_pdf::Value::Text(s.clone()));
            }
            t4a_graph::Value::Rate(_) | t4a_graph::Value::Absent => {}
        }
    }
    values
}

pub fn extract_form_values(session: &Session, map: &FieldMap) -> BTreeMap<String, t4a_pdf::Value> {
    extract_form_values_for_instance(session, map, None)
}

/// Values for one page set. `instance` selects an education student (f8863) or a business
/// (schc), whose lines the engine keeps under an instance index.
pub fn extract_form_values_for_instance(
    session: &Session,
    map: &FieldMap,
    instance: Option<usize>,
) -> BTreeMap<String, t4a_pdf::Value> {
    let mut values = BTreeMap::new();
    let graph = session.graph();

    for field in &map.fields {
        if map.form == "f2441" {
            let providers = graph
                .get_value("us.dcare.provider_count")
                .as_integer()
                .unwrap_or(0);
            let people = if graph_money(graph, "us.sch3.l2") > Money::ZERO {
                graph
                    .get_value("us.dcare.qualifying_persons_count")
                    .as_integer()
                    .unwrap_or(0)
            } else {
                0
            };
            let inactive = [
                ("id.provider.", providers),
                ("us.f2441.l1.", providers),
                ("id.careperson.", people),
                ("us.f2441.l2.", people),
            ]
            .iter()
            .any(|(prefix, count)| {
                field
                    .id
                    .strip_prefix(prefix)
                    .and_then(|s| s.split('.').next())
                    .and_then(|n| n.parse::<i64>().ok())
                    .is_some_and(|row| row >= *count)
            });
            if inactive {
                continue;
            }
        }
        if map.jurisdiction == "us" && (map.form == "f1040" || map.form == "f1040sr") {
            if field.id == "us.f1040.l0.digital.yes" {
                if resolve_digital_assets_answer(session) == Some(true) {
                    values.insert(field.id.clone(), t4a_pdf::Value::Checkbox(true));
                }
                continue;
            }
            if field.id == "us.f1040.l0.digital.no" {
                if resolve_digital_assets_answer(session) == Some(false) {
                    values.insert(field.id.clone(), t4a_pdf::Value::Checkbox(true));
                }
                continue;
            }
        }
        if map.jurisdiction == "us" && (map.form == "f1040" || map.form == "f1040sr") {
            let fed_deps = graph
                .get_value("us.dependents.count")
                .as_integer()
                .unwrap_or(0);
            let inactive = [
                ("id.dependent.", fed_deps),
                ("us.f1040.l0.dependent.", fed_deps),
            ]
            .iter()
            .any(|(prefix, count)| {
                field
                    .id
                    .strip_prefix(prefix)
                    .and_then(|s| s.split('.').next())
                    .and_then(|n| n.parse::<i64>().ok())
                    .is_some_and(|row| row >= *count)
            });
            if inactive {
                continue;
            }
        }
        if map.form == "f540" || map.form == "f540nr" {
            let count_id = if map.form == "f540nr" {
                "ca.f540nr.l10.count"
            } else {
                "ca.f540.l10.count"
            };
            let ca_deps = graph.get_value(count_id).as_integer().unwrap_or(0);
            let inactive = [("id.dependent.", ca_deps)].iter().any(|(prefix, count)| {
                field
                    .id
                    .strip_prefix(prefix)
                    .and_then(|s| s.split('.').next())
                    .and_then(|n| n.parse::<i64>().ok())
                    .is_some_and(|row| row >= *count)
            });
            if inactive {
                continue;
            }
        }
        if map.form == "it201" {
            let ny_deps = graph
                .get_value("ny.it201.item_h.count")
                .as_integer()
                .unwrap_or(0);
            let inactive = [("id.dependent.", ny_deps)].iter().any(|(prefix, count)| {
                field
                    .id
                    .strip_prefix(prefix)
                    .and_then(|s| s.split('.').next())
                    .and_then(|n| n.parse::<i64>().ok())
                    .is_some_and(|row| row >= *count)
            });
            if inactive {
                continue;
            }
        }
        if map.form == "it203" {
            let ny_deps = graph
                .get_value("ny.it203.item_i.count")
                .as_integer()
                .unwrap_or(0);
            let inactive = [("id.dependent.", ny_deps)].iter().any(|(prefix, count)| {
                field
                    .id
                    .strip_prefix(prefix)
                    .and_then(|s| s.split('.').next())
                    .and_then(|n| n.parse::<i64>().ok())
                    .is_some_and(|row| row >= *count)
            });
            if inactive {
                continue;
            }
        }
        let id = match instance {
            Some(i) if map.form == "schc" => {
                let p = format!("us.schc.{i}");
                // Schedule C (2025) header checkboxes: bridge canonical interview facts when explicit l0.* flags are absent.
                let bridged: Option<bool> = match field.id.as_str() {
                    "us.schc.l0.accounting.cash"
                        if graph
                            .get_value(&format!("{p}.l0.accounting.cash"))
                            .is_absent() =>
                    {
                        graph
                            .get_value(&format!("{p}.accounting_method"))
                            .as_str()
                            .map(|m| m.eq_ignore_ascii_case("cash"))
                    }
                    "us.schc.l0.accounting.accrual"
                        if graph
                            .get_value(&format!("{p}.l0.accounting.accrual"))
                            .is_absent() =>
                    {
                        graph
                            .get_value(&format!("{p}.accounting_method"))
                            .as_str()
                            .map(|m| m.eq_ignore_ascii_case("accrual"))
                    }
                    "us.schc.l0.accounting.other"
                        if graph
                            .get_value(&format!("{p}.l0.accounting.other"))
                            .is_absent() =>
                    {
                        graph
                            .get_value(&format!("{p}.accounting_method"))
                            .as_str()
                            .map(|m| m.eq_ignore_ascii_case("other"))
                    }
                    "us.schc.l0.participation.yes"
                        if graph
                            .get_value(&format!("{p}.l0.participation.yes"))
                            .is_absent() =>
                    {
                        graph
                            .get_value(&format!("{p}.materially_participated"))
                            .as_bool()
                    }
                    "us.schc.l0.participation.no"
                        if graph
                            .get_value(&format!("{p}.l0.participation.no"))
                            .is_absent() =>
                    {
                        graph
                            .get_value(&format!("{p}.materially_participated"))
                            .as_bool()
                            .map(|b| !b)
                    }
                    "us.schc.l0.new" if graph.get_value(&format!("{p}.l0.new")).is_absent() => {
                        graph
                            .get_value(&format!("{p}.started_or_acquired"))
                            .as_bool()
                    }
                    "us.schc.l0.payment.yes"
                        if graph.get_value(&format!("{p}.l0.payment.yes")).is_absent() =>
                    {
                        graph
                            .get_value(&format!("{p}.made_1099_payments"))
                            .as_bool()
                    }
                    "us.schc.l0.payment.no"
                        if graph.get_value(&format!("{p}.l0.payment.no")).is_absent() =>
                    {
                        graph
                            .get_value(&format!("{p}.made_1099_payments"))
                            .as_bool()
                            .map(|b| !b)
                    }
                    "us.schc.l0.filed.yes"
                        if graph.get_value(&format!("{p}.l0.filed.yes")).is_absent() =>
                    {
                        if graph
                            .get_value(&format!("{p}.made_1099_payments"))
                            .as_bool()
                            == Some(true)
                        {
                            graph.get_value(&format!("{p}.filed_1099")).as_bool()
                        } else {
                            None
                        }
                    }
                    "us.schc.l0.filed.no"
                        if graph.get_value(&format!("{p}.l0.filed.no")).is_absent() =>
                    {
                        if graph
                            .get_value(&format!("{p}.made_1099_payments"))
                            .as_bool()
                            == Some(true)
                        {
                            graph
                                .get_value(&format!("{p}.filed_1099"))
                                .as_bool()
                                .map(|b| !b)
                        } else {
                            None
                        }
                    }
                    "us.schc.l32a" if graph.get_value(&format!("{p}.l32a")).is_absent() => {
                        if graph_money(graph, &format!("{p}.l31")) < Money::ZERO {
                            graph.get_value(&format!("{p}.at_risk_all")).as_bool()
                        } else {
                            None
                        }
                    }
                    "us.schc.l32b" if graph.get_value(&format!("{p}.l32b")).is_absent() => {
                        if graph_money(graph, &format!("{p}.l31")) < Money::ZERO {
                            graph
                                .get_value(&format!("{p}.at_risk_all"))
                                .as_bool()
                                .map(|b| !b)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(checked) = bridged {
                    if checked {
                        values.insert(field.id.clone(), t4a_pdf::Value::Checkbox(true));
                    }
                    continue;
                }
                // Schedule C (2025) heading: the proprietor is the business owner.
                let owner = graph.get_value(&format!("{p}.owner")).as_str() == Some("spouse");
                if field.id == "id.business.name"
                    && graph
                        .get_value(&format!("{p}.business_name"))
                        .as_str()
                        .is_some_and(|s| !s.trim().is_empty())
                {
                    format!("{p}.business_name")
                } else {
                    let id = field.id.replacen("us.schc.", &format!("{p}."), 1);
                    if owner {
                        id.replacen("id.taxpayer.", "id.spouse.", 1)
                    } else {
                        id
                    }
                }
            }
            Some(i) => field
                .id
                .replace("us.f8863.student.", &format!("us.f8863.{i}."))
                .replace("id.edu.student.", &format!("id.edu.student.{i}.")),
            None if map.form == "f1040"
                || map.form == "f540"
                || map.form == "f540nr"
                || map.form == "it201"
                || map.form == "it203" =>
            {
                let dep_people = claimed_dependent_people(session);
                if let Some(rest) = field.id.strip_prefix("id.dependent.")
                    && let Some((row_str, suffix)) = rest.split_once('.')
                    && let Ok(row) = row_str.parse::<usize>()
                {
                    let person = dep_people.get(row).copied().unwrap_or(row);
                    format!("id.dependent.{person}.{suffix}")
                } else if map.form == "f1040"
                    && let Some(rest) = field.id.strip_prefix("us.f1040.l0.dependent.")
                    && let Some((row_str, suffix)) = rest.split_once('.')
                    && let Ok(row) = row_str.parse::<usize>()
                {
                    let person = dep_people.get(row).copied().unwrap_or(row);
                    format!("us.f1040.l0.dependent.{person}.{suffix}")
                } else {
                    field.id.clone()
                }
            }
            None if map.form == "f3532" => {
                // FTB 3532 (2025) line 3 names the one person the engine chose (ca.f3532.person);
                // identity is kept per person as id.dependent.N.*, as on Form 1040.
                match graph.get_value("ca.f3532.person").as_integer() {
                    Some(person) => {
                        field
                            .id
                            .replacen("id.f3532.person.", &format!("id.dependent.{person}."), 1)
                    }
                    None if field.id.starts_with("id.f3532.person.") => continue,
                    None => field.id.clone(),
                }
            }
            None if map.form == "f8283"
                && let Some(rest) = field.id.strip_prefix("us.f8283.a.l1.")
                && let Some((row_str, suffix)) = rest.split_once('.') =>
            {
                let col_suffix = match suffix {
                    "donee" => Some("col_a"),
                    "is_vehicle" => Some("col_b_vehicle"),
                    "vin" => Some("col_b_vin"),
                    "description" => Some("col_c"),
                    "date_contributed" => Some("col_d"),
                    "date_acquired" => Some("col_e"),
                    "acquisition_manner" => Some("col_f"),
                    "basis" => Some("col_g"),
                    "fmv" => Some("col_h"),
                    "fmv_method" => Some("col_i"),
                    _ => None,
                };
                if let Some(col) = col_suffix {
                    let col_id = format!("us.f8283.a.l1.{row_str}.{col}");
                    if col == "col_h" && graph_money(graph, &col_id).is_zero() {
                        continue;
                    }
                    col_id
                } else {
                    field.id.clone()
                }
            }
            None if map.form == "f8283"
                && let Some(rest) = field.id.strip_prefix("us.f8283.b.l3.")
                && let Some((row_str, "amount_claimed")) = rest.split_once('.') =>
            {
                let claim_id = if !graph.get_value(&field.id).is_absent() {
                    field.id.clone()
                } else {
                    format!("us.f8283.b.l3.{row_str}.deductible_claim")
                };
                if graph_money(graph, &claim_id).is_zero() {
                    continue;
                }
                claim_id
            }
            None if map.form == "f4562" && field.id == "us.f4562.l23" => {
                if !graph.get_value("us.f4562.l23").is_absent() {
                    "us.f4562.l23".into()
                } else {
                    "us.f4562.l23a".into()
                }
            }
            None if map.form == "f8995a" && field.id == "us.f8995a.l27" => "us.f8995a.l16".into(),
            None if map.form == "f8995a" && field.id == "us.f8995a.l38" => {
                "us.f8995a.dpad_199a_g".into()
            }
            None if map.form == "f8995a"
                && let Some(rest) = field.id.strip_prefix("us.f8995a.l1.")
                && let Some((idx_str, col)) = rest.split_once('.')
                && let Ok(biz) = idx_str.parse::<usize>() =>
            {
                let has_biz_activity = !graph_money(graph, &format!("us.f8995a.biz.{biz}.l2"))
                    .is_zero()
                    || !graph_money(graph, &format!("us.schc.{biz}.l31")).is_zero();
                if !has_biz_activity {
                    continue;
                }
                match col {
                    "a" => {
                        if let Some(name) = graph
                            .get_value(&format!("us.schc.{biz}.business_name"))
                            .as_str()
                            .filter(|s| !s.trim().is_empty())
                        {
                            values.insert(
                                field.id.clone(),
                                t4a_pdf::Value::Text(name.trim().to_string()),
                            );
                        } else if let Some(act) = graph
                            .get_value(&format!("us.schc.{biz}.l0.business.activity"))
                            .as_str()
                            .filter(|s| !s.trim().is_empty())
                        {
                            values.insert(
                                field.id.clone(),
                                t4a_pdf::Value::Text(act.trim().to_string()),
                            );
                        } else {
                            values.insert(
                                field.id.clone(),
                                t4a_pdf::Value::Text(format!("Business {}", biz + 1)),
                            );
                        }
                        continue;
                    }
                    "b" => format!("us.f8995a.biz.{biz}.is_sstb"),
                    "c" => {
                        if graph_bool(graph, "us.f8995a.uses_aggregation") {
                            values.insert(field.id.clone(), t4a_pdf::Value::Checkbox(true));
                        }
                        continue;
                    }
                    "d" => {
                        let tin = resolve_identity_field(session, &format!("us.schc.{biz}.ein"))
                            .or_else(|| resolve_identity_field(session, "id.business.ein"))
                            .or_else(|| resolve_identity_field(session, "id.taxpayer.ssn"));
                        if let Some(v) = tin {
                            values.insert(field.id.clone(), v);
                        }
                        continue;
                    }
                    "e" => continue,
                    _ => continue,
                }
            }
            None if map.form == "f8995a"
                && let Some(rest) = field.id.strip_prefix("us.f8995a.biz.")
                && let Some((idx_str, suffix)) = rest.split_once('.')
                && let Ok(biz) = idx_str.parse::<usize>() =>
            {
                let has_biz_activity = !graph_money(graph, &format!("us.f8995a.biz.{biz}.l2"))
                    .is_zero()
                    || !graph_money(graph, &format!("us.schc.{biz}.l31")).is_zero();
                match suffix {
                    "l14" => continue,
                    "l16" => {
                        if biz == 2 {
                            "us.f8995a.l16".into()
                        } else {
                            continue;
                        }
                    }
                    _ => {
                        if !has_biz_activity {
                            continue;
                        }
                        field.id.clone()
                    }
                }
            }
            None => field.id.clone(),
        };
        if map.form == "schb" && field.pii && id.ends_with(".payer") {
            let source_id = format!("{}.source", id.trim_end_matches(".payer"));
            if let t4a_graph::Value::Text(source) = graph.get_value(&source_id)
                && let Some(document) = source.strip_prefix("us.")
                && let Some(value) =
                    resolve_identity_field(session, &format!("id.{document}.payer.name"))
            {
                values.insert(field.id.clone(), value);
            }
        } else if map.form == "scheic" && id.starts_with("us.scheic.") {
            if let Some(v) = scheic_pdf_value(session, &id) {
                values.insert(field.id.clone(), v);
            }
        } else if map.jurisdiction == "ca"
            && map.form == "schca"
            && id.starts_with("ca.schca.s2.")
            && !matches!(
                id.as_str(),
                "ca.schca.s2.l11.a"
                    | "ca.schca.s2.l11.b"
                    | "ca.schca.s2.l11.c"
                    | "ca.schca.s2.l12.a"
                    | "ca.schca.s2.l12.b"
                    | "ca.schca.s2.l12.c"
                    | "ca.schca.s2.l13.a"
                    | "ca.schca.s2.l13.b"
                    | "ca.schca.s2.l13.c"
                    | "ca.schca.s2.l14.a"
                    | "ca.schca.s2.l14.b"
                    | "ca.schca.s2.l14.c"
            )
        {
            if let Some(v) = schca_s2_pdf_value(graph, &id) {
                values.insert(field.id.clone(), v);
            }
        } else if map.form == "f3514"
            && id.starts_with("ca.f3514.l")
            && [
                "ca.f3514.l5.",
                "ca.f3514.l6.",
                "ca.f3514.l7.",
                "ca.f3514.l8.",
                "ca.f3514.l9a.",
                "ca.f3514.l9b.",
                "ca.f3514.l10.",
                "ca.f3514.l11.",
                "ca.f3514.l12a.",
                "ca.f3514.l12b.",
                "ca.f3514.l12c.",
                "ca.f3514.l12d.",
            ]
            .iter()
            .any(|prefix| id.starts_with(prefix))
        {
            if let Some(v) = ftb3514_pdf_value(session, &id) {
                values.insert(field.id.clone(), v);
            }
        } else if field.pii && id.starts_with("id.") {
            if let Some(v) = resolve_identity_field(session, &id) {
                values.insert(field.id.clone(), v);
            }
        } else {
            if let Some(v) = credit_pdf_value(session, &id) {
                values.insert(field.id.clone(), v);
                continue;
            }
            if map.form == "it201"
                && (field.id == "ny.it201.l37" || field.id == "ny.it201.l38")
                && graph_money(graph, "ny.it201.l36") > graph_money(graph, "ny.it201.l35")
                && graph_money(graph, &field.id).is_zero()
            {
                continue;
            }
            if map.form == "it203"
                && (field.id == "ny.it203.l36" || field.id == "ny.it203.l37")
                && graph_money(graph, "ny.it203.l35") > graph_money(graph, "ny.it203.l34")
                && graph_money(graph, &field.id).is_zero()
            {
                continue;
            }
            if map.jurisdiction == "ca" && map.form == "schd" {
                let is_l2_col = field.id == "ca.schd.l2.d" || field.id == "ca.schd.l2.e";
                if is_l2_col {
                    let val = graph_money(graph, &field.id);
                    if !val.is_zero() {
                        values.insert(field.id.clone(), t4a_pdf::Value::Money(val));
                    }
                    continue;
                }
            }
            let gval = graph.get_value(&id);
            match gval {
                t4a_graph::Value::Money(m) => {
                    values.insert(field.id.clone(), t4a_pdf::Value::Money(*m));
                }
                t4a_graph::Value::Bool(b) => {
                    values.insert(field.id.clone(), t4a_pdf::Value::Checkbox(*b));
                }
                // A whole-number count (FTB 3532 line 5 days) in a numeric field.
                t4a_graph::Value::Integer(i) if field.kind == t4a_pdf::FieldKind::MoneyDollars => {
                    values.insert(
                        field.id.clone(),
                        t4a_pdf::Value::Money(Money::from_dollars(*i)),
                    );
                }
                t4a_graph::Value::Integer(i) => {
                    values.insert(field.id.clone(), t4a_pdf::Value::Text(i.to_string()));
                }
                t4a_graph::Value::Date(d) => {
                    values.insert(field.id.clone(), t4a_pdf::Value::Text(d.to_string()));
                }
                t4a_graph::Value::Enum(s) | t4a_graph::Value::Text(s) => {
                    values.insert(field.id.clone(), t4a_pdf::Value::Text(s.clone()));
                }
                t4a_graph::Value::Rate(r) => {
                    let is_f8880_rate = map.form == "f8880" && id == "us.f8880.l9";
                    let is_it2105_factor = map.form == "it2105_9"
                        && matches!(
                            id.as_str(),
                            "ny.it2105_9.l31"
                                | "ny.it2105_9.l33"
                                | "ny.it2105_9.l35"
                                | "ny.it2105_9.l37"
                        );
                    let text = if is_f8880_rate {
                        // Form 8880 line 9 preprints `0.` with a 1-char tenths box (`0.5` -> `"5"`).
                        ((r.numerator().abs() * 10 + r.denominator() / 2) / r.denominator())
                            .to_string()
                    } else if is_it2105_factor {
                        if r.numerator() == 0 {
                            continue;
                        }
                        let scaled =
                            (r.numerator().abs() * 100_000 + r.denominator() / 2) / r.denominator();
                        format!(".{scaled:05}")
                    } else if r.denominator() > 1
                        && [10, 100, 1000, 10000, 100000].contains(&r.denominator())
                    {
                        let places = r.denominator().ilog10() as usize;
                        let int_part = r.numerator() / r.denominator();
                        let frac_part = (r.numerator() % r.denominator()).abs();
                        format!("{int_part}.{frac_part:0places$}")
                    } else {
                        r.to_string()
                    };
                    values.insert(field.id.clone(), t4a_pdf::Value::Text(text));
                }
                t4a_graph::Value::Absent => {}
            }
        }
    }

    if map.jurisdiction == "ca" && map.form == "schd" {
        populate_ca_schd_line1_rows(session, &mut values);
    }

    values
}

/// Populates California Schedule D (540) Line 1 rows (`a`..=`v`) from stored capital sales,
/// federal Schedule D summary lines, or HSA capital gains/losses when explicit `ca.schd.l1.*`
/// facts are not already present (`ftb.schd.2025` Sides 1-4, Line 1).
fn populate_ca_schd_line1_rows(session: &Session, values: &mut BTreeMap<String, t4a_pdf::Value>) {
    let has_explicit = values.keys().any(|k| k.starts_with("ca.schd.l1."));
    if has_explicit {
        return;
    }
    let graph = session.graph();
    let mut rows: Vec<(String, Money, Money)> = Vec::new();

    for doc in session.stored_documents() {
        let is_cap_sale = doc.kind.eq_ignore_ascii_case("capital-sale");
        let is_1099b = doc.kind.eq_ignore_ascii_case("1099-b");
        if !is_cap_sale && !is_1099b {
            continue;
        }
        let lot_maps = if is_1099b {
            t4a_model::document::extract_1099b_lot_maps(doc)
        } else {
            vec![doc.boxes.clone()]
        };
        for boxes in &lot_maps {
            let get_money = |k: &str| boxes.get(k).and_then(|v| v.as_money());
            let fed_p = (get_money("proceeds").unwrap_or(Money::ZERO)
                + get_money("1d").unwrap_or(Money::ZERO))
            .round_dollars();
            let reported_b = (get_money("basis").unwrap_or(Money::ZERO)
                + get_money("1e").unwrap_or(Money::ZERO))
            .round_dollars();
            let fed_b = get_money("correct_basis")
                .map(Money::round_dollars)
                .unwrap_or(reported_b);
            let wash = get_money("wash_disallowed")
                .or_else(|| get_money("1g"))
                .unwrap_or(Money::ZERO)
                .round_dollars();
            let interest = (fed_p - fed_b)
                .non_negative()
                .min(get_money("1f").unwrap_or(Money::ZERO).round_dollars());
            let fed_adj = get_money("adjustment")
                .unwrap_or(Money::ZERO)
                .round_dollars()
                + wash
                - interest
                - get_money("selling_expenses")
                    .unwrap_or(Money::ZERO)
                    .round_dollars();

            let proceeds = get_money("ca_proceeds")
                .map(Money::round_dollars)
                .unwrap_or(fed_p);
            let basis = get_money("ca_basis")
                .map(Money::round_dollars)
                .unwrap_or(fed_b);
            let adj = get_money("ca_adjustment")
                .map(Money::round_dollars)
                .unwrap_or(fed_adj);
            let effective_basis = basis - adj;
            let desc = boxes
                .get("description")
                .or_else(|| boxes.get("1a"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(if is_1099b {
                    "Form 1099-B transaction"
                } else {
                    "Capital asset"
                })
                .to_string();
            rows.push((desc, proceeds, effective_basis));
        }
    }

    if rows.is_empty() {
        for (label, prefixes) in [
            (
                "Short-term capital transactions",
                &["us.schd.l1a", "us.schd.l1b", "us.schd.l2", "us.schd.l3"][..],
            ),
            (
                "Long-term capital transactions",
                &["us.schd.l8a", "us.schd.l8b", "us.schd.l9", "us.schd.l10"][..],
            ),
        ] {
            let mut sum_sales = Money::ZERO;
            let mut sum_basis = Money::ZERO;
            let mut any = false;
            for prefix in prefixes {
                let d = graph_money(graph, &format!("{prefix}.d")).round_dollars();
                let e = graph_money(graph, &format!("{prefix}.e")).round_dollars();
                let h = graph.get_value(&format!("{prefix}.h")).as_money();
                if !d.is_zero() || !e.is_zero() || h.is_some_and(|m| !m.is_zero()) {
                    any = true;
                    let net = h.map(Money::round_dollars).unwrap_or(d - e);
                    if !d.is_zero() || !e.is_zero() {
                        sum_sales += d;
                        sum_basis += d - net;
                    } else if net >= Money::ZERO {
                        sum_sales += net;
                    } else {
                        sum_basis += -net;
                    }
                }
            }
            if any {
                rows.push((label.into(), sum_sales, sum_basis));
            }
        }
    }

    let hsa_net = graph_money(graph, "ca.hsa.capital_gain").round_dollars()
        - graph_money(graph, "ca.hsa.capital_loss")
            .round_dollars()
            .non_negative();
    if !hsa_net.is_zero() {
        if hsa_net > Money::ZERO {
            rows.push(("HSA capital gain".into(), hsa_net, Money::ZERO));
        } else {
            rows.push(("HSA capital loss".into(), Money::ZERO, -hsa_net));
        }
    }

    if rows.len() > 22 {
        let mut combined_p = Money::ZERO;
        let mut combined_b = Money::ZERO;
        for (_, p, b) in rows.drain(21..) {
            combined_p += p;
            combined_b += b;
        }
        rows.push((
            "Additional capital transactions (combined)".into(),
            combined_p,
            combined_b,
        ));
    }

    for (idx, (desc, proceeds, basis)) in rows.into_iter().enumerate() {
        let letter = (b'a' + idx as u8) as char;
        let net = proceeds - basis;
        values.insert(format!("ca.schd.l1.{letter}.a"), t4a_pdf::Value::Text(desc));
        values.insert(
            format!("ca.schd.l1.{letter}.b"),
            t4a_pdf::Value::Money(proceeds),
        );
        values.insert(
            format!("ca.schd.l1.{letter}.c"),
            t4a_pdf::Value::Money(basis),
        );
        if net < Money::ZERO {
            values.insert(
                format!("ca.schd.l1.{letter}.d"),
                t4a_pdf::Value::Money(-net),
            );
        } else if net > Money::ZERO {
            values.insert(format!("ca.schd.l1.{letter}.e"), t4a_pdf::Value::Money(net));
        }
    }
}

pub(crate) fn resolve_identity_field(session: &Session, id: &str) -> Option<t4a_pdf::Value> {
    let get_str = |key: &str| -> Option<String> {
        let v = session.graph().get_value(key);
        match v {
            t4a_graph::Value::Text(s) | t4a_graph::Value::Enum(s) => Some(s.clone()),
            _ => session
                .save_file()
                .facts
                .get(key)
                .and_then(|val| match val {
                    t4a_graph::Value::Text(s) | t4a_graph::Value::Enum(s) => Some(s.clone()),
                    _ => None,
                }),
        }
    };

    let canonical = id
        .replace(".page2", "")
        .replace(".page3", "")
        .replace(".page4", "")
        .replace(".page5", "");
    if canonical != id {
        return resolve_identity_field(session, &canonical);
    }
    for (suffix, start, end) in [(".part1", 0, 3), (".part2", 3, 5), (".part3", 5, 9)] {
        if let Some(base) = id.strip_suffix(suffix) {
            let text = get_str(base)?;
            let digits: String = text.chars().filter(char::is_ascii_digit).collect();
            return (digits.len() == 9).then(|| t4a_pdf::Value::Text(digits[start..end].into()));
        }
    }
    if let Some((base, index)) = id.rsplit_once(".digit") {
        let index = index.parse::<usize>().ok()?;
        let text = get_str(base)?;
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        return (digits.len() == 9 && index < 9)
            .then(|| t4a_pdf::Value::Text(digits[index..index + 1].into()));
    }
    if let Some(s) = get_str(id) {
        return Some(t4a_pdf::Value::Text(s));
    }

    if let Some(rest) = id.strip_prefix("id.taxpayer.address.") {
        let target = match rest {
            "street" => "id.address.street",
            "apt" => "id.address.apartment",
            "city" => "id.address.city",
            "state" => "id.address.state",
            "zip" => "id.address.zip",
            "country" => "id.address.country",
            _ => "",
        };
        if !target.is_empty() {
            if let Some(v) = resolve_identity_field(session, target) {
                return Some(v);
            }
            if rest == "apt" {
                if let Some(v) = resolve_identity_field(session, "id.address.apt") {
                    return Some(v);
                }
            }
        }
    }

    // Form W-2 employer identity fallbacks (explicit `id.w2.*` facts still win above).
    if let Some(rest) = id.strip_prefix("id.w2.") {
        if let Some((idx_str, sub)) = rest.split_once('.') {
            if let Ok(i) = idx_str.parse::<usize>() {
                if let Some(doc) = session
                    .save_file()
                    .documents
                    .iter()
                    .filter(|d| d.kind.eq_ignore_ascii_case("w2"))
                    .nth(i)
                {
                    if sub == "employer.ein" {
                        for key in ["b", "employer_ein", "ein"] {
                            if let Some(raw) =
                                doc.boxes.get(key).and_then(|v| v.to_display_string())
                            {
                                let trimmed = raw.trim();
                                if !trimmed.is_empty() {
                                    let normalized = t4a_model::document::normalize_ein(trimmed)
                                        .unwrap_or_else(|| trimmed.to_string());
                                    return Some(t4a_pdf::Value::Text(normalized));
                                }
                            }
                        }
                    } else if sub == "employer.name" {
                        for key in ["c", "employer_name", "name"] {
                            if let Some(raw) =
                                doc.boxes.get(key).and_then(|v| v.to_display_string())
                            {
                                let trimmed = raw.trim();
                                if !trimmed.is_empty() {
                                    return Some(t4a_pdf::Value::Text(trimmed.to_string()));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Form 1099-R payer identity fallbacks
    if let Some(rest) = id.strip_prefix("id.1099-r.") {
        if let Some(s) = get_str(&format!("id.1099r.{rest}")) {
            return Some(t4a_pdf::Value::Text(s));
        }
        if let Some((idx_str, sub)) = rest.split_once('.') {
            if let Ok(i) = idx_str.parse::<usize>() {
                if let Some(doc) = session
                    .save_file()
                    .documents
                    .iter()
                    .filter(|d| d.kind.eq_ignore_ascii_case("1099-r"))
                    .nth(i)
                {
                    if sub == "payer.name" {
                        for key in ["payer_name", "payer", "name"] {
                            if let Some(v) = doc.boxes.get(key).and_then(|v| v.to_display_string())
                            {
                                return Some(t4a_pdf::Value::Text(v));
                            }
                        }
                    } else if sub == "payer.ein" {
                        for key in ["payer_ein", "ein", "fin"] {
                            if let Some(v) = doc.boxes.get(key).and_then(|v| v.to_display_string())
                            {
                                return Some(t4a_pdf::Value::Text(v));
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(rest) = id.strip_prefix("id.1099r.") {
        if let Some(s) = get_str(&format!("id.1099-r.{rest}")) {
            return Some(t4a_pdf::Value::Text(s));
        }
    }

    // Synthesized dependent identity fallbacks
    if let Some(rest) = id.strip_prefix("id.dependent.") {
        if let Some((idx_str, sub)) = rest.split_once('.') {
            if let Ok(i) = idx_str.parse::<usize>() {
                match sub {
                    "relationship" => {
                        if let Some(r) =
                            get_str(id).or_else(|| get_str(&format!("us.person.{i}.relationship")))
                        {
                            return Some(t4a_pdf::Value::Text(format_relationship(&r)));
                        }
                    }
                    "name" => {
                        let first =
                            get_str(&format!("id.dependent.{i}.name.first")).unwrap_or_default();
                        let last =
                            get_str(&format!("id.dependent.{i}.name.last")).unwrap_or_default();
                        let full = format!("{first} {last}").trim().to_string();
                        if !full.is_empty() {
                            return Some(t4a_pdf::Value::Text(full));
                        } else if let Some(n) = get_str(&format!("id.dependent.{i}.name")) {
                            return Some(t4a_pdf::Value::Text(n));
                        }
                    }
                    "name.first" => {
                        if let Some(full) = get_str(&format!("id.dependent.{i}.name")) {
                            let first = full.split_whitespace().next().unwrap_or("").to_string();
                            if !first.is_empty() {
                                return Some(t4a_pdf::Value::Text(first));
                            }
                        }
                    }
                    "name.last" => {
                        if let Some(full) = get_str(&format!("id.dependent.{i}.name")) {
                            let parts: Vec<&str> = full.split_whitespace().collect();
                            if parts.len() > 1 {
                                return Some(t4a_pdf::Value::Text(parts[1..].join(" ")));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    if id == "id.qualifying.child.name" {
        if let Some(name) = get_str("id.qualifying.child.name") {
            return Some(t4a_pdf::Value::Text(name));
        }
        if get_str("us.filing_status").as_deref() == Some("hoh") {
            // Form 1040 (2025) p.18: enter child's name here ONLY if qualifying child is NOT a claimed dependent.
            if let Some(people_str) = get_str("us.hoh.qualifying_people") {
                let claimed = claimed_dependent_people(session);
                for item in people_str.split(',') {
                    if let Some((idx_str, "qc")) = item.split_once(':') {
                        if let Ok(p) = idx_str.parse::<usize>() {
                            if !claimed.contains(&p) {
                                let first = get_str(&format!("id.dependent.{p}.name.first"))
                                    .unwrap_or_default();
                                let last = get_str(&format!("id.dependent.{p}.name.last"))
                                    .unwrap_or_default();
                                let full = format!("{first} {last}").trim().to_string();
                                if !full.is_empty() {
                                    return Some(t4a_pdf::Value::Text(full));
                                }
                            }
                        }
                    }
                }
            }
        }
        return None;
    }

    // Synthesized name fallbacks
    match id {
        "id.taxpayer.name" | "id.taxpayer.name.short" | "id.taxpayer.name.long" => {
            let first = get_str("id.taxpayer.name.first").unwrap_or_default();
            let last = get_str("id.taxpayer.name.last").unwrap_or_default();
            let full = format!("{first} {last}").trim().to_string();
            if !full.is_empty() {
                Some(t4a_pdf::Value::Text(full))
            } else {
                get_str("id.taxpayer.name").map(t4a_pdf::Value::Text)
            }
        }
        "id.taxpayer.name.first" => {
            if let Some(full) = get_str("id.taxpayer.name") {
                let first = full.split_whitespace().next().unwrap_or("").to_string();
                Some(t4a_pdf::Value::Text(first))
            } else {
                None
            }
        }
        "id.taxpayer.name.last" => {
            if let Some(full) = get_str("id.taxpayer.name") {
                let parts: Vec<&str> = full.split_whitespace().collect();
                if parts.len() > 1 {
                    Some(t4a_pdf::Value::Text(parts[1..].join(" ")))
                } else {
                    None
                }
            } else {
                None
            }
        }
        "id.taxpayer.ssn" | "id.taxpayer.ssn.short" | "id.taxpayer.ssn.long" => {
            get_str("id.taxpayer.ssn").map(t4a_pdf::Value::Text)
        }
        "id.spouse.name" => {
            let first = get_str("id.spouse.name.first").unwrap_or_default();
            let last = get_str("id.spouse.name.last").unwrap_or_default();
            let full = format!("{first} {last}").trim().to_string();
            if !full.is_empty() {
                Some(t4a_pdf::Value::Text(full))
            } else {
                None
            }
        }
        "id.f4562.activity_name" => get_str("id.f4562.activity_name")
            .or_else(|| get_str("us.schc.0.business_name"))
            .or_else(|| get_str("us.rental.property.0.address"))
            .filter(|s| !s.trim().is_empty())
            .map(t4a_pdf::Value::Text)
            .or_else(|| Some(t4a_pdf::Value::Text("Schedule C / E".into()))),
        _ => None,
    }
}

#[cfg(test)]
mod schedule_b_tests {
    use super::*;

    #[test]
    fn payer_names_resolve_from_identity_without_becoming_financial_lines() {
        // f1040sb (2025) p.1, lines 1/5. Only invented payer identities are used.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let scenario = t4a_model::Scenario::from_file(
            root.join("fixtures/parity/2025/parity-2025-p02-mfj-investor.toml"),
        )
        .unwrap();
        let mut session = Session::new();
        session.load_scenario(&scenario).unwrap();
        for (id, name) in [
            ("id.1099-int.0.payer.name", "Synthetic Interest Payer"),
            ("id.1099-div.0.payer.name", "Synthetic Dividend Payer"),
        ] {
            session
                .set_fact(crate::SetFactRequest {
                    id: id.into(),
                    value: Some(serde_json::Value::String(name.into())),
                })
                .unwrap();
        }
        let map = FieldMap::parse(
            &std::fs::read_to_string(root.join("forms/2025/schb.fields.toml")).unwrap(),
        )
        .unwrap();
        let values = extract_form_values(&session, &map);
        for (id, name) in [
            ("us.schb.l1.0.payer", "Synthetic Interest Payer"),
            ("us.schb.l5.0.payer", "Synthetic Dividend Payer"),
        ] {
            assert!(matches!(values.get(id), Some(t4a_pdf::Value::Text(s)) if s == name));
            assert!(!session.graph().derived_defs().contains_key(id));
        }
    }
}

// Bridge the publisher's split fields/checkbox groups to canonical engine facts.
// No source values are inferred from a blank checkbox.
fn credit_pdf_value(session: &Session, id: &str) -> Option<t4a_pdf::Value> {
    let g = session.graph();
    let alias = match id {
        "us.f2441.l0.mfs" => Some("us.f2441.box_a"),
        "us.f2441.l0.student" => Some("us.f2441.box_b"),
        "us.f8863.l7.restricted" => Some("us.f8863.under_24_restricted"),
        _ => None,
    };
    if let Some(alias) = alias {
        return g.get_value(alias).as_bool().map(t4a_pdf::Value::Checkbox);
    }
    if id.starts_with("us.f8863.") {
        for (suffix, invert) in [(".yes", false), (".no", true)] {
            if let Some(base) = id.strip_suffix(suffix) {
                return g
                    .get_value(base)
                    .as_bool()
                    .map(|b| t4a_pdf::Value::Checkbox(b != invert));
            }
        }
    }
    for (base, places) in [("us.f8863.l6", 3), ("us.f8863.l17", 3), ("us.f2441.l8", 2)] {
        if id == format!("{base}.integer") || id == format!("{base}.fraction") {
            let rate = g.get_value(base).as_rate()?;
            let scale = 10_i128.pow(places);
            let scaled = rate.numerator() * scale / rate.denominator();
            let text = if id.ends_with(".integer") {
                (scaled / scale).to_string()
            } else {
                format!("{:0width$}", scaled % scale, width = places as usize)
            };
            return Some(t4a_pdf::Value::Text(text));
        }
    }
    None
}

/// Returns `true` when any diagnostic in `diagnostics` blocks filing (`Error` or `Unsupported`).
pub(crate) fn has_blocking_diagnostic(diagnostics: &[t4a_graph::Diagnostic]) -> bool {
    diagnostics.iter().any(|d| {
        matches!(
            d.severity,
            t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
        )
    })
}

/// Validates a diagnostic slice for filing readiness, refusing any `Error` or `Unsupported` item.
pub(crate) fn validate_filing_diagnostics(
    diagnostics: &[t4a_graph::Diagnostic],
) -> Result<(), SessionError> {
    if !has_blocking_diagnostic(diagnostics) {
        return Ok(());
    }
    let blockers: Vec<_> = diagnostics
        .iter()
        .filter(|d| {
            matches!(
                d.severity,
                t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
            )
        })
        .map(|d| {
            let mut detail = format!("{:?}: {}", d.severity, d.message);
            if !d.ids.is_empty() {
                detail.push_str(&format!(" [{}]", d.ids.join(", ")));
            }
            if let Some(ref citation) = d.citation {
                detail.push_str(&format!(" ({citation})"));
            }
            detail
        })
        .collect();
    if blockers.is_empty() {
        Ok(())
    } else {
        Err(SessionError::Graph(format!(
            "Filing export refused. Resolve all Error and Unsupported diagnostics before export:\n{}",
            blockers.join("\n")
        )))
    }
}

/// Filing readiness is stricter than exploratory calculation. Check the same diagnostics
/// exposed to the UI, including unread saved facts, before opening any PDF resources.
fn validate_filing_export(session: &Session) -> Result<(), SessionError> {
    validate_filing_diagnostics(&session.get_diagnostics()?)
}

fn validate_credit_export(session: &Session) -> Result<(), SessionError> {
    let g = session.graph();
    let need_text = |id: &str, digits: bool| -> Result<(), SessionError> {
        let Some(t4a_pdf::Value::Text(v)) = resolve_identity_field(session, id) else {
            return Err(SessionError::Graph(format!(
                "Required credit form information missing: {id}"
            )));
        };
        if v.trim().is_empty()
            || (digits
                && (v.chars().filter(char::is_ascii_digit).count() != 9
                    || !v.chars().all(|c| c.is_ascii_digit() || c == '-')))
        {
            return Err(SessionError::Graph(format!(
                "Required credit form information invalid: {id}"
            )));
        }
        Ok(())
    };
    let care = graph_money(g, "us.sch3.l2") > Money::ZERO
        || graph_money(g, "us.f2441.l12") > Money::ZERO
        || graph_money(g, "us.f2441.l13") > Money::ZERO;
    let education =
        graph_money(g, "us.sch3.l3") > Money::ZERO || graph_money(g, "us.f1040.l29") > Money::ZERO;
    if care || education {
        need_text("id.taxpayer.name", false)?;
        need_text("id.taxpayer.ssn", true)?;
    }
    if care {
        // i2441 p.3: all providers in Part I; line 2 is required when claiming credit.
        let providers = g
            .get_value("us.dcare.provider_count")
            .as_integer()
            .ok_or_else(|| {
                SessionError::Graph(
                    "Enter the care provider count before export (i2441 p.3)".into(),
                )
            })?;
        if !(1..=3).contains(&providers) {
            return Err(SessionError::Graph("Provider statements and no-provider cases are not supported for export (i2441 p.3)".into()));
        }
        for i in 0..providers {
            for field in ["name", "address", "tin"] {
                need_text(&format!("id.provider.{i}.{field}"), false)?;
            }
            let amount = g
                .get_value(&format!("us.dcare.provider.{i}.amount_paid"))
                .as_money();
            let household = g
                .get_value(&format!("us.dcare.provider.{i}.household_employee"))
                .as_bool();
            if !amount.is_some_and(|m| m >= Money::ZERO) || household.is_none() {
                return Err(SessionError::Graph("Enter a nonnegative payment amount and a Yes/No household-employee answer for each provider (i2441 p.3)".into()));
            }
        }
        if graph_money(g, "us.sch3.l2") > Money::ZERO {
            let count = g
                .get_value("us.dcare.qualifying_persons_count")
                .as_integer()
                .unwrap_or(0);
            if !(1..=3).contains(&count) {
                return Err(SessionError::Graph(
                    "Additional qualifying-person statements are not supported (i2441 p.3)".into(),
                ));
            }
            let mut total = Money::ZERO;
            for i in 0..count {
                for field in ["first", "last", "ssn"] {
                    need_text(&format!("id.careperson.{i}.{field}"), field == "ssn")?;
                }
                let amount = g
                    .get_value(&format!("us.dcare.qp.{i}.expenses_paid_2025"))
                    .as_money()
                    .ok_or_else(|| {
                        SessionError::Graph(
                            "Enter expenses for each qualifying person (i2441 p.3)".into(),
                        )
                    })?;
                if amount < Money::ZERO
                    || g.get_value(&format!("us.dcare.qp.{i}.over12_disabled"))
                        .as_bool()
                        .is_none()
                {
                    return Err(SessionError::Graph("Complete each qualifying person's expense and disability answers (i2441 p.3)".into()));
                }
                total += amount.round_dollars();
            }
            if total != graph_money(g, "us.f2441.l30") {
                return Err(SessionError::Graph("Qualifying-person expenses must equal the net care expense total (f2441 line 30)".into()));
            }
        }
    }
    if education {
        for i in 0..5 {
            if graph_money(g, &format!("us.f8863.{i}.aqee")).is_zero() {
                continue;
            }
            let institution_prefix = format!("id.edu.student.{i}.institution.");
            if session.save_file().facts.keys().any(|key| {
                key.strip_prefix(&institution_prefix)
                    .and_then(|s| s.split('.').next())
                    .and_then(|n| n.parse::<usize>().ok())
                    .is_some_and(|n| n >= 2)
            }) {
                return Err(SessionError::Graph(
                    "Additional institution statements are not supported (i8863 p.8)".into(),
                ));
            }
            need_text(&format!("id.edu.student.{i}.name"), false)?;
            need_text(&format!("id.edu.student.{i}.ssn"), true)?;
            for j in 0..2 {
                let prefix = format!("id.edu.student.{i}.institution.{j}");
                let received = |year: &str| {
                    g.get_value(&format!(
                        "us.f8863.{i}.l22.{j}.received{}",
                        year.replace('_', "")
                    ))
                    .as_bool()
                };
                let current = received("2025");
                let prior = received("2024_box7");
                let has_identity=["name","address","ein"].iter().any(|field| matches!(resolve_identity_field(session,&format!("{prefix}.{field}")),Some(t4a_pdf::Value::Text(v)) if !v.trim().is_empty()));
                if j == 1 && !has_identity && current != Some(true) && prior != Some(true) {
                    continue;
                }
                need_text(&format!("{prefix}.name"), false)?;
                need_text(&format!("{prefix}.address"), false)?;
                if current.is_none() || prior.is_none() {
                    return Err(SessionError::Graph("Answer both institution Form 1098-T questions before export (f8863 line 22)".into()));
                }
                if current == Some(true)
                    || prior == Some(true)
                    || graph_money(g, &format!("us.f8863.{i}.l30")) > Money::ZERO
                {
                    need_text(&format!("{prefix}.ein"), true)?;
                }
            }
        }
    }
    Ok(())
}

fn format_relationship(rel: &str) -> String {
    match rel {
        "son" => "Son".into(),
        "daughter" => "Daughter".into(),
        "stepchild" => "Stepchild".into(),
        "foster_child" => "Foster child".into(),
        "brother" => "Brother".into(),
        "sister" => "Sister".into(),
        "half_sibling" => "Half sibling".into(),
        "step_sibling" => "Step sibling".into(),
        "grandchild" => "Grandchild".into(),
        "niece" => "Niece".into(),
        "nephew" => "Nephew".into(),
        "parent" => "Parent".into(),
        "grandparent" => "Grandparent".into(),
        "aunt" => "Aunt".into(),
        "uncle" => "Uncle".into(),
        "in_law" => "In-law".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    first.to_uppercase().collect::<String>()
                        + chars.as_str().replace('_', " ").as_str()
                }
            }
        }
    }
}

fn claimed_dependent_people(session: &Session) -> Vec<usize> {
    let graph = session.graph();
    let fed_deps = graph
        .get_value("us.dependents.count")
        .as_integer()
        .or_else(|| graph.get_value("us.dependents.total").as_integer())
        .unwrap_or(0)
        .max(0) as usize;

    let mut candidate_indices: std::collections::BTreeSet<usize> = (0..4).collect();
    for key in session
        .save_file()
        .facts
        .keys()
        .chain(graph.values().keys())
    {
        if let Some(idx) = key
            .strip_prefix("us.person.")
            .and_then(|rest| rest.split('.').next())
            .and_then(|s| s.parse::<usize>().ok())
        {
            candidate_indices.insert(idx);
        } else if let Some(idx) = key
            .strip_prefix("us.f1040.l0.dependent.")
            .and_then(|rest| rest.split('.').next())
            .and_then(|s| s.parse::<usize>().ok())
        {
            candidate_indices.insert(idx);
        }
    }

    let mut result = Vec::new();
    for &p in &candidate_indices {
        let has_dep_box = ["lived", "us", "student", "disabled", "ctc", "odc"]
            .iter()
            .any(|s| {
                graph
                    .get_value(&format!("us.f1040.l0.dependent.{p}.{s}"))
                    .as_bool()
                    == Some(true)
            });
        if has_dep_box {
            result.push(p);
        }
    }
    if result.len() < fed_deps {
        for &p in &candidate_indices {
            if result.contains(&p)
                || graph
                    .get_value(&format!("us.person.{p}.child_for_care_or_hoh_only"))
                    .as_bool()
                    == Some(true)
            {
                continue;
            }
            let in_hoh = graph
                .get_value("us.hoh.qualifying_people")
                .as_str()
                .is_some_and(|s| {
                    s.split(',')
                        .any(|item| item == format!("{p}:qc") || item == format!("{p}:qr"))
                });
            let has_dob = graph
                .get_value(&format!("us.person.{p}.dob"))
                .as_date()
                .is_some();
            if in_hoh || has_dob {
                result.push(p);
                if result.len() == fed_deps {
                    break;
                }
            }
        }
    }
    result.truncate(fed_deps);
    result
}

fn scheic_qualifying_children(session: &Session) -> Vec<usize> {
    let graph = session.graph();
    let mut result = Vec::new();
    let mut used = std::collections::BTreeSet::new();
    // Order candidate people by valid EIC SSN first, matching eic.rs's Schedule EIC sort.
    let mut candidates: Vec<usize> = (0..4).collect();
    candidates.sort_by_key(|&p| {
        let ssn_ok = graph
            .get_value(&format!("us.person.{p}.ssn_valid_for_eic"))
            .as_bool()
            == Some(true)
            || graph
                .get_value(&format!(
                    "us.person.{p}.eic_born_died_without_ssn_confirmed"
                ))
                .as_bool()
                == Some(true);
        !ssn_ok
    });
    for child_idx in 0..3 {
        let year = graph
            .get_value(&format!("us.scheic.l3.{child_idx}"))
            .as_integer();
        let rel = match graph.get_value(&format!("us.scheic.l5.{child_idx}")) {
            t4a_graph::Value::Enum(s) | t4a_graph::Value::Text(s) => Some(s.as_str()),
            _ => None,
        };
        let (Some(year), Some(rel)) = (year, rel) else {
            break;
        };
        let mut found = None;
        for &p in &candidates {
            if used.contains(&p) {
                continue;
            }
            let p_dob = graph.get_value(&format!("us.person.{p}.dob")).as_date();
            let p_rel = match graph.get_value(&format!("us.person.{p}.relationship")) {
                t4a_graph::Value::Enum(s) | t4a_graph::Value::Text(s) => Some(s.as_str()),
                _ => None,
            };
            if p_dob.map(|d| i64::from(d.year)) == Some(year) && p_rel == Some(rel) {
                found = Some(p);
                break;
            }
        }
        if let Some(p) = found {
            used.insert(p);
            result.push(p);
        }
    }
    result
}

fn non_zero_money(m: Money) -> Option<t4a_pdf::Value> {
    if m.is_zero() {
        None
    } else {
        Some(t4a_pdf::Value::Money(m))
    }
}

/// Computes derived PDF cell values for California Schedule CA (540) Part II
/// Side 5 (Lines 1–10) and Side 6 (Lines 15–30) at the export boundary without
/// modifying the immutable `t4a-ca-2025` rule crate.
fn schca_s2_pdf_value(graph: &t4a_graph::Graph, id: &str) -> Option<t4a_pdf::Value> {
    let status = graph
        .get_value("ca.filing_status")
        .as_str()
        .or_else(|| graph.get_value("us.filing_status").as_str())
        .unwrap_or("");
    let is_mfs = status.eq_ignore_ascii_case("mfs");
    let us_itemizes = graph_bool(graph, "us.f1040.itemizes");
    let ca_itemizes = graph_money(graph, "ca.schca.s2.l29")
        > graph_money(graph, "ca.standard_deduction")
        || (is_mfs && graph_bool(graph, "ca.spouse.itemizes"));

    if id == "ca.schca.s2.l0.not_itemized_federal" {
        return (!us_itemizes && ca_itemizes).then_some(t4a_pdf::Value::Checkbox(true));
    }

    // Lines 1–4: Medical and dental expenses
    let l1_a = graph_money(graph, "ca.schca.s2.l1.a");
    let l4_a = graph_money(graph, "ca.schca.s2.l4.a");
    let l4_c = graph_money(graph, "ca.schca.s2.l4.c");
    let has_med = !l1_a.is_zero() || !graph_money(graph, "ca.schca.s2.l4").is_zero();

    // Lines 5a–5e, 6, 7: Taxes (invariant: l7.a - l7.b + l7.c == ca.schca.s2.l7)
    let l5a_a = graph_money(graph, "us.scha.l5a");
    let l5a_b = graph_money(graph, "ca.schca.s2.l5a.b");
    let l5b_a = graph_money(graph, "us.scha.l5b");
    let l5c_a = graph_money(graph, "us.scha.l5c");
    let l5d_a = graph_money(graph, "us.scha.l5d");
    let l5e_a = graph_money(graph, "us.scha.l5e");
    let l5e_b = l5a_b;
    let l5e_c = (l5d_a - l5e_a).non_negative();
    let l6_a = graph_money(graph, "us.scha.l6");
    let l5e_net = l5e_a - l5e_b + l5e_c;
    let ca_l7 = graph_money(graph, "ca.schca.s2.l7");
    let l6_delta = ca_l7 - (l5e_net + l6_a);
    let l6_b = (-l6_delta).non_negative();
    let l6_c = l6_delta.non_negative();
    let l7_a = l5e_a + l6_a;
    let l7_b = l5e_b + l6_b;
    let l7_c = l5e_c + l6_c;

    // Lines 8a–8e, 9, 10: Interest (invariant: l10.a - l10.b + l10.c == ca.schca.s2.l10)
    let l8a_a = graph_money(graph, "us.scha.l8a");
    let l8b_a = graph_money(graph, "us.scha.l8b");
    let l8c_a = graph_money(graph, "us.scha.l8c");
    let l8e_a = graph_money(graph, "us.scha.l8e");
    let ca_mort = graph
        .get_value("ca.itemized.mortgage_interest")
        .as_money()
        .unwrap_or(l8e_a);
    let l8e_b = (l8e_a - ca_mort).non_negative();
    let l8e_c = (ca_mort - l8e_a).non_negative();
    let l8a_c = l8e_c;
    let l9_a = graph_money(graph, "us.scha.l9");
    let ca_inv = graph
        .get_value("ca.itemized.investment_interest")
        .as_money()
        .unwrap_or(l9_a);
    let l9_b = (l9_a - ca_inv).non_negative();
    let l9_c = (ca_inv - l9_a).non_negative();
    let l10_a = l8e_a + l9_a;
    let l10_b = l8e_b + l9_b;
    let l10_c = l8e_c + l9_c;

    // Lines 14–18: Charity, casualty, other, totals (invariant: l17.a - l17.b + l17.c == l18)
    let l14_a = graph_money(graph, "ca.schca.s2.l14.a");
    let l14_b = graph_money(graph, "ca.schca.s2.l14.b");
    let l14_c = graph_money(graph, "ca.schca.s2.l14.c");
    let l15_a = graph_money(graph, "us.scha.l15");
    let l16_a = graph_money(graph, "us.scha.l16");
    let l17_a = l4_a + l7_a + l10_a + l14_a + l15_a + l16_a;
    let l17_b = l7_b + l10_b + l14_b;
    let l17_c = l4_c + l7_c + l10_c + l14_c;

    let has_misc = !graph_money(graph, "ca.schca.s2.l22").is_zero();

    match id {
        "ca.schca.s2.l1.a" => non_zero_money(l1_a),
        "ca.schca.s2.l2.a" if has_med => non_zero_money(graph_money(graph, "us.scha.l2")),
        "ca.schca.s2.l3.a" if has_med => non_zero_money(graph_money(graph, "us.scha.l3")),
        "ca.schca.s2.l4.a" => non_zero_money(l4_a),
        "ca.schca.s2.l4.c" => non_zero_money(l4_c),
        "ca.schca.s2.l5a.a" => non_zero_money(l5a_a),
        "ca.schca.s2.l5a.b" => non_zero_money(l5a_b),
        "ca.schca.s2.l5b.a" => non_zero_money(l5b_a),
        "ca.schca.s2.l5c.a" => non_zero_money(l5c_a),
        "ca.schca.s2.l5d.a" => non_zero_money(l5d_a),
        "ca.schca.s2.l5e.a" => non_zero_money(l5e_a),
        "ca.schca.s2.l5e.b" => non_zero_money(l5e_b),
        "ca.schca.s2.l5e.c" => non_zero_money(l5e_c),
        "ca.schca.s2.l6.type" => {
            if graph_money(graph, "ca.itemized.foreign_property_taxes") > Money::ZERO {
                Some(t4a_pdf::Value::Text("Foreign property taxes".into()))
            } else {
                None
            }
        }
        "ca.schca.s2.l6.a" => non_zero_money(l6_a),
        "ca.schca.s2.l6.b" => non_zero_money(l6_b),
        "ca.schca.s2.l6.c" => non_zero_money(l6_c),
        "ca.schca.s2.l7.a" => non_zero_money(l7_a),
        "ca.schca.s2.l7.b" => non_zero_money(l7_b),
        "ca.schca.s2.l7.c" => non_zero_money(l7_c),
        "ca.schca.s2.l8a.a" => non_zero_money(l8a_a),
        "ca.schca.s2.l8a.c" => non_zero_money(l8a_c),
        "ca.schca.s2.l8b.a" => non_zero_money(l8b_a),
        "ca.schca.s2.l8b.c" => None,
        "ca.schca.s2.l8c.a" => non_zero_money(l8c_a),
        "ca.schca.s2.l8c.c" => None,
        "ca.schca.s2.l8e.a" => non_zero_money(l8e_a),
        "ca.schca.s2.l8e.b" => non_zero_money(l8e_b),
        "ca.schca.s2.l8e.c" => non_zero_money(l8e_c),
        "ca.schca.s2.l9.a" => non_zero_money(l9_a),
        "ca.schca.s2.l9.b" => non_zero_money(l9_b),
        "ca.schca.s2.l9.c" => non_zero_money(l9_c),
        "ca.schca.s2.l10.a" => non_zero_money(l10_a),
        "ca.schca.s2.l10.b" => non_zero_money(l10_b),
        "ca.schca.s2.l10.c" => non_zero_money(l10_c),
        "ca.schca.s2.l15.a" => non_zero_money(l15_a),
        "ca.schca.s2.l15.b" | "ca.schca.s2.l15.c" => None,
        "ca.schca.s2.l16.a" => non_zero_money(l16_a),
        "ca.schca.s2.l16.b" | "ca.schca.s2.l16.c" => None,
        "ca.schca.s2.l17.a" => non_zero_money(l17_a),
        "ca.schca.s2.l17.b" => non_zero_money(l17_b),
        "ca.schca.s2.l17.c" => non_zero_money(l17_c),
        "ca.schca.s2.l18" => {
            let l18 = graph_money(graph, "ca.schca.s2.l18");
            if !l18.is_zero() || ca_itemizes {
                Some(t4a_pdf::Value::Money(l18))
            } else {
                None
            }
        }
        "ca.schca.s2.l19" | "ca.schca.s2.l20" | "ca.schca.s2.l21" | "ca.schca.s2.l22"
        | "ca.schca.s2.l25" | "ca.schca.s2.l26" | "ca.schca.s2.l27" | "ca.schca.s2.l28"
        | "ca.schca.s2.l29" => non_zero_money(graph_money(graph, id)),
        "ca.schca.s2.l30"
            if us_itemizes
                || ca_itemizes
                || !graph_money(graph, "ca.schca.s2.l28").is_zero()
                || !graph_money(graph, "ca.schca.s2.l29").is_zero() =>
        {
            non_zero_money(graph_money(graph, id))
        }
        "ca.schca.s2.l21.type" | "ca.schca.s2.l27.specify" => graph
            .get_value(id)
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(|s| t4a_pdf::Value::Text(s.to_string())),
        "ca.schca.s2.l23" | "ca.schca.s2.l24" if has_misc => non_zero_money(graph_money(graph, id)),
        _ => None,
    }
}

fn scheic_pdf_value(session: &Session, id: &str) -> Option<t4a_pdf::Value> {
    let graph = session.graph();
    let children = scheic_qualifying_children(session);
    if let Some(rest) = id.strip_prefix("us.scheic.l1.") {
        let i = rest.parse::<usize>().ok()?;
        let p = *children.get(i)?;
        return resolve_identity_field(session, &format!("id.dependent.{p}.name"));
    }
    if let Some(rest) = id.strip_prefix("us.scheic.l2.") {
        let i = rest.parse::<usize>().ok()?;
        let p = *children.get(i)?;
        return resolve_identity_field(session, &format!("id.dependent.{p}.ssn"));
    }
    if let Some(rest) = id.strip_prefix("us.scheic.l3.") {
        let (idx_str, digit_str) = rest.split_once(".digit")?;
        let i = idx_str.parse::<usize>().ok()?;
        let d = digit_str.parse::<usize>().ok()?;
        if i >= children.len() {
            return None;
        }
        let year = graph.get_value(&format!("us.scheic.l3.{i}")).as_integer()?;
        let s = format!("{:04}", year);
        return (d < s.len()).then(|| t4a_pdf::Value::Text(s[d..d + 1].into()));
    }
    if let Some(rest) = id.strip_prefix("us.scheic.l4a.") {
        let (idx_str, which) = rest.split_once('.')?;
        let i = idx_str.parse::<usize>().ok()?;
        if i >= children.len() {
            return None;
        }
        let b = graph.get_value(&format!("us.scheic.l4a.{i}")).as_bool()?;
        return Some(t4a_pdf::Value::Checkbox(if which == "yes" {
            b
        } else {
            !b
        }));
    }
    if let Some(rest) = id.strip_prefix("us.scheic.l4b.") {
        let (idx_str, which) = rest.split_once('.')?;
        let i = idx_str.parse::<usize>().ok()?;
        if i >= children.len() {
            return None;
        }
        // f1040sei (2025) line 4a: "If Yes, go to line 5." Skip line 4b when line 4a is Yes.
        if graph.get_value(&format!("us.scheic.l4a.{i}")).as_bool() == Some(true) {
            return None;
        }
        let b = graph.get_value(&format!("us.scheic.l4b.{i}")).as_bool()?;
        return Some(t4a_pdf::Value::Checkbox(if which == "yes" {
            b
        } else {
            !b
        }));
    }
    if let Some(rest) = id.strip_prefix("us.scheic.l5.") {
        let i = rest.parse::<usize>().ok()?;
        if i >= children.len() {
            return None;
        }
        let rel = match graph.get_value(&format!("us.scheic.l5.{i}")) {
            t4a_graph::Value::Enum(s) | t4a_graph::Value::Text(s) => s.as_str(),
            _ => return None,
        };
        return Some(t4a_pdf::Value::Text(format_relationship(rel)));
    }
    if let Some(rest) = id.strip_prefix("us.scheic.l6.") {
        let i = rest.parse::<usize>().ok()?;
        if i >= children.len() {
            return None;
        }
        let months = graph.get_value(&format!("us.scheic.l6.{i}")).as_integer()?;
        return Some(t4a_pdf::Value::Text(months.to_string()));
    }
    None
}

fn ftb3514_pdf_value(session: &Session, id: &str) -> Option<t4a_pdf::Value> {
    let graph = session.graph();
    let count = graph
        .get_value("ca.ftb3514.qualifying_children_count")
        .as_integer()
        .unwrap_or(0) as usize;
    let scheic_children = scheic_qualifying_children(session);
    let child_prefix = id.strip_prefix("ca.f3514.")?;
    let (line, rest) = child_prefix.split_once('.')?;
    let (idx_str, sub) = match rest.split_once('.') {
        Some((i, s)) => (i, Some(s)),
        None => (rest, None),
    };
    let i = idx_str.parse::<usize>().ok()?;
    if i >= count {
        return None;
    }
    let p = if i < scheic_children.len() {
        scheic_children[i]
    } else {
        i
    };
    let is_mfj = graph
        .get_value("ca.filing_status")
        .as_str()
        .or_else(|| graph.get_value("us.filing_status").as_str())
        == Some("mfj");
    match line {
        "l5" => resolve_identity_field(session, &format!("id.dependent.{p}.name.first")),
        "l6" => resolve_identity_field(session, &format!("id.dependent.{p}.name.last")),
        "l7" => resolve_identity_field(session, &format!("id.dependent.{p}.ssn")),
        "l8" => {
            let dob = graph.get_value(&format!("us.person.{p}.dob")).as_date()?;
            Some(t4a_pdf::Value::Text(format!(
                "{:02}/{:02}/{:04}",
                dob.month, dob.day, dob.year
            )))
        }
        "l9a" => {
            let dob = graph.get_value(&format!("us.person.{p}.dob")).as_date()?;
            let young = graph
                .get_value("us.taxpayer.dob")
                .as_date()
                .is_some_and(|d| dob > d)
                || (is_mfj
                    && graph
                        .get_value("us.spouse.dob")
                        .as_date()
                        .is_some_and(|d| dob > d));
            if dob.year > 2006 && young {
                return None;
            }
            let is_student = dob.age_on(2025, 12, 31) < 24
                && young
                && graph
                    .get_value(&format!("us.person.{p}.is_full_time_student"))
                    .as_bool()
                    == Some(true);
            let which = sub?;
            Some(t4a_pdf::Value::Checkbox(if which == "yes" {
                is_student
            } else {
                !is_student
            }))
        }
        "l9b" => {
            let dob = graph.get_value(&format!("us.person.{p}.dob")).as_date()?;
            let young = graph
                .get_value("us.taxpayer.dob")
                .as_date()
                .is_some_and(|d| dob > d)
                || (is_mfj
                    && graph
                        .get_value("us.spouse.dob")
                        .as_date()
                        .is_some_and(|d| dob > d));
            let is_student = dob.age_on(2025, 12, 31) < 24
                && young
                && graph
                    .get_value(&format!("us.person.{p}.is_full_time_student"))
                    .as_bool()
                    == Some(true);
            if (dob.year > 2006 && young) || is_student {
                return None;
            }
            let is_disabled = graph
                .get_value(&format!("us.person.{p}.is_permanently_totally_disabled"))
                .as_bool()
                == Some(true);
            let which = sub?;
            Some(t4a_pdf::Value::Checkbox(if which == "yes" {
                is_disabled
            } else {
                !is_disabled
            }))
        }
        "l10" => {
            let rel = match graph.get_value(&format!("us.person.{p}.relationship")) {
                t4a_graph::Value::Enum(s) | t4a_graph::Value::Text(s) => s.as_str(),
                _ => return None,
            };
            Some(t4a_pdf::Value::Text(format_relationship(rel)))
        }
        "l11" => {
            let days = graph
                .get_value(&format!("ca.ftb3532.person.{p}.days"))
                .as_integer()
                .unwrap_or(365);
            Some(t4a_pdf::Value::Text(days.to_string()))
        }
        "l12a" => resolve_identity_field(session, "id.address.street"),
        "l12b" => resolve_identity_field(session, "id.address.city"),
        "l12c" => resolve_identity_field(session, "id.address.state")
            .or_else(|| Some(t4a_pdf::Value::Text("CA".into()))),
        "l12d" => resolve_identity_field(session, "id.address.zip"),
        _ => None,
    }
}

pub(crate) fn active_states_for_session(session: &Session) -> Vec<String> {
    active_states(session)
}

pub(crate) fn validate_household_export(session: &Session) -> Result<(), SessionError> {
    let g = session.graph();
    let fed_deps = g.get_value("us.dependents.count").as_integer().unwrap_or(0);
    if fed_deps > 4 {
        return Err(SessionError::Graph(
            "More than four dependents require an attached statement, which is not supported for export (Form 1040 p.1)".into(),
        ));
    }
    let eic_children = g
        .get_value("us.eic.qualifying_children")
        .as_integer()
        .unwrap_or(0);
    if eic_children > 3 {
        return Err(SessionError::Graph(
            "More than three qualifying children on Schedule EIC require an attached statement, which is not supported for export (Schedule EIC p.1)".into(),
        ));
    }
    let ca_deps = g
        .get_value("ca.f540.l10.count")
        .as_integer()
        .unwrap_or(0)
        .max(g.get_value("ca.f540nr.l10.count").as_integer().unwrap_or(0));
    if ca_deps > 3 {
        return Err(SessionError::Graph(
            "More than three dependents on Form 540 require an attached statement, which is not supported for export (FTB 540 Booklet p.12)".into(),
        ));
    }
    let ca_eic_children = g
        .get_value("ca.ftb3514.qualifying_children_count")
        .as_integer()
        .unwrap_or(0);
    if ca_eic_children > 3 {
        return Err(SessionError::Graph(
            "More than three qualifying children on FTB 3514 require an attached statement, which is not supported for export (FTB 3514 Booklet p.4)".into(),
        ));
    }
    let mut required_people = std::collections::BTreeSet::new();
    for p in claimed_dependent_people(session) {
        required_people.insert(p);
    }
    if (graph_money(g, "us.f1040.l27") > Money::ZERO
        || graph_money(g, "us.f1040.l27a") > Money::ZERO)
        && eic_children > 0
    {
        for p in scheic_qualifying_children(session) {
            required_people.insert(p);
        }
    }
    let has_ca = active_states(session).contains(&"ca".to_string());
    if has_ca {
        let dep_people = claimed_dependent_people(session);
        for row in 0..(ca_deps.max(0) as usize) {
            required_people.insert(dep_people.get(row).copied().unwrap_or(row));
        }
        if graph_money(g, "ca.f540.l75") > Money::ZERO
            || graph_money(g, "ca.f540nr.l85") > Money::ZERO
            || graph_bool(g, "ca.f3514.eligible")
        {
            let scheic = scheic_qualifying_children(session);
            for row in 0..(ca_eic_children.max(0) as usize) {
                required_people.insert(scheic.get(row).copied().unwrap_or(row));
            }
        }
        if graph_bool(g, "ca.f3532.required")
            && let Some(p) = g.get_value("ca.f3532.person").as_integer()
            && let Ok(p) = usize::try_from(p)
        {
            required_people.insert(p);
        }
    }
    for i in required_people {
        let first = resolve_identity_field(session, &format!("id.dependent.{i}.name.first"));
        let last = resolve_identity_field(session, &format!("id.dependent.{i}.name.last"));
        let ssn = resolve_identity_field(session, &format!("id.dependent.{i}.ssn"));
        let Some(t4a_pdf::Value::Text(f)) = first else {
            return Err(SessionError::Graph(format!(
                "Required dependent information missing: id.dependent.{i}.name.first (Form 1040 p.1)"
            )));
        };
        if f.trim().is_empty() {
            return Err(SessionError::Graph(format!(
                "Required dependent information missing: id.dependent.{i}.name.first (Form 1040 p.1)"
            )));
        }
        let Some(t4a_pdf::Value::Text(l)) = last else {
            return Err(SessionError::Graph(format!(
                "Required dependent information missing: id.dependent.{i}.name.last (Form 1040 p.1)"
            )));
        };
        if l.trim().is_empty() {
            return Err(SessionError::Graph(format!(
                "Required dependent information missing: id.dependent.{i}.name.last (Form 1040 p.1)"
            )));
        }
        let born_died_no_ssn = g
            .get_value(&format!(
                "us.person.{i}.eic_born_died_without_ssn_confirmed"
            ))
            .as_bool()
            == Some(true);
        if !born_died_no_ssn {
            let Some(t4a_pdf::Value::Text(s)) = ssn else {
                return Err(SessionError::Graph(format!(
                    "Required dependent information missing: id.dependent.{i}.ssn (Form 1040 p.1)"
                )));
            };
            let digits: String = s.chars().filter(char::is_ascii_digit).collect();
            if digits.len() != 9 || !s.chars().all(|c| c.is_ascii_digit() || c == '-') {
                return Err(SessionError::Graph(format!(
                    "Required dependent information invalid: id.dependent.{i}.ssn (Form 1040 p.1)"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod credit_mapping_tests {
    use super::*;
    use crate::types::SetFactRequest;

    #[test]
    fn education_checkboxes_split_ratios_and_identifiers_round_trip() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sc = t4a_model::Scenario::from_file(
            root.join("fixtures/synthetic/2025/federal-f8863-aotc.toml"),
        )
        .unwrap();
        let mut session = Session::new();
        session.load_scenario(&sc).unwrap();
        for (id, value) in [
            ("id.taxpayer.ssn", serde_json::json!("0".repeat(9))),
            ("id.edu.student.0.ssn", serde_json::json!("0".repeat(9))),
            ("us.taxpayer.dob", serde_json::json!("2005-06-15")),
            ("us.taxpayer.is_full_time_student", serde_json::json!(true)),
            (
                "us.taxpayer.earned_income_under_half_support",
                serde_json::json!(true),
            ),
            ("us.taxpayer.parent_alive", serde_json::json!(true)),
            (
                "us.edu.student.0.institution.0.received_1098t_2025",
                serde_json::json!(true),
            ),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .unwrap();
        }
        let map = FieldMap::parse(
            &std::fs::read_to_string(root.join("forms/2025/f8863.fields.toml")).unwrap(),
        )
        .unwrap();
        let values = extract_form_values_for_instance(&session, &map, Some(0));
        let filled = fill(t4a_pdf::load(root.join(&map.pdf)).unwrap(), &map, &values).unwrap();
        let read = t4a_pdf::read_values(filled.document(), &map).unwrap();
        for (id, expected) in [
            ("us.f8863.l7.restricted", "true"),
            ("us.f8863.l6.integer", "1"),
            ("us.f8863.l6.fraction", "000"),
            ("us.f8863.student.l23.yes", "false"),
            ("us.f8863.student.l23.no", "true"),
            ("us.f8863.student.l22.0.received2025.yes", "true"),
            ("us.f8863.student.l22.0.received2025.no", "false"),
            ("id.taxpayer.ssn.part1", "000"),
            ("id.taxpayer.ssn.page2.part2", "00"),
            ("id.edu.student.ssn.part3", "0000"),
        ] {
            assert_eq!(read.get(id).map(String::as_str), Some(expected), "{id}");
        }
    }

    #[test]
    fn federal_filing_address_covers_all_52_jurisdictions() {
        const ALL_52: &[&str] = &[
            "al", "ak", "az", "ar", "ca", "co", "ct", "de", "dc", "fl", "ga", "hi", "id", "il",
            "in", "ia", "ks", "ky", "la", "me", "md", "ma", "mi", "mn", "ms", "mo", "mt", "ne",
            "nv", "nh", "nj", "nm", "ny", "nc", "nd", "oh", "ok", "or", "pa", "pr", "ri", "sc",
            "sd", "tn", "tx", "ut", "vt", "va", "wa", "wv", "wi", "wy",
        ];
        assert_eq!(ALL_52.len(), 52);
        for code in ALL_52 {
            let addr = federal_filing_address_for_state(code)
                .unwrap_or_else(|| panic!("missing federal filing address for {code}"));
            assert!(!addr.with_payment.is_empty());
            assert!(!addr.without_payment.is_empty());
            assert!(!addr.balance_due_unspecified.is_empty());
        }

        // Spot-check all 5 rows from i1040gi (2025) p.126
        let tx = federal_filing_address_for_state("TX").unwrap();
        assert_eq!(tx.without_payment[2], "Austin, TX 73301-0002");
        assert_eq!(tx.with_payment[2], "Charlotte, NC 28201-1214");

        let ca = federal_filing_address_for_state("ca").unwrap();
        assert_eq!(ca.without_payment[2], "Ogden, UT 84201-0002");
        assert_eq!(ca.with_payment[2], "Louisville, KY 40293-1000");

        let az = federal_filing_address_for_state("az").unwrap();
        assert_eq!(az.without_payment[2], "Austin, TX 73301-0002");
        assert_eq!(az.with_payment[2], "Louisville, KY 40293-1000");

        let dc = federal_filing_address_for_state("dc").unwrap();
        assert_eq!(dc.without_payment[2], "Kansas City, MO 64999-0002");
        assert_eq!(dc.with_payment[2], "Louisville, KY 40293-1000");

        let pr = federal_filing_address_for_state("pr").unwrap();
        assert_eq!(pr.without_payment[2], "Austin, TX 73301-0215");
        assert_eq!(pr.with_payment[2], "Charlotte, NC 28201-1303");

        assert!(federal_filing_address_for_state("xx").is_none());
    }
}

#[cfg(test)]
mod export_bytes_tests {
    use super::*;
    use crate::{AddDocumentRequest, NewReturnRequest, SetFactRequest};

    #[test]
    fn export_pdf_bytes_matches_export_pdf_output() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sc = t4a_model::Scenario::from_file(
            root.join("fixtures/synthetic/2025/federal-single-standard.toml"),
        )
        .unwrap();
        let mut session = Session::new();
        session.load_scenario(&sc).unwrap();

        let (bytes, bytes_resp) = session.export_pdf_bytes().unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(bytes_resp.pages > 0);
        assert!(bytes_resp.forms.contains(&"f1040".to_string()));

        let out_path = std::env::temp_dir().join(format!(
            "t4a_export_pdf_bytes_test_{}.pdf",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&out_path);
        let file_resp = session
            .export_pdf(ExportPdfRequest {
                path: out_path.to_string_lossy().into_owned(),
            })
            .unwrap();
        let file_bytes = std::fs::read(&out_path).unwrap();
        let _ = std::fs::remove_file(&out_path);

        assert_eq!(bytes_resp, file_resp);
        assert_eq!(bytes, file_bytes);
    }

    #[test]
    fn export_pdf_bytes_resolves_optional_state_blank_from_forms_cache_dir() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tmp =
            std::env::temp_dir().join(format!("t4a_forms_cache_dir_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let forms_root = tmp.join("bundle");
        let forms_2025 = forms_root.join("forms/2025");
        let official_2025 = forms_root.join("forms/official/2025");
        let cache_dir = tmp.join("cache");
        std::fs::create_dir_all(&forms_2025).unwrap();
        std::fs::create_dir_all(&official_2025).unwrap();
        std::fs::create_dir_all(&cache_dir).unwrap();

        // Populate bundled field maps + core federal blanks (no IL PDF in forms_root).
        for entry in std::fs::read_dir(root.join("forms/2025")).unwrap() {
            let p = entry.unwrap().path();
            if p.is_file() {
                std::fs::copy(&p, forms_2025.join(p.file_name().unwrap())).unwrap();
            }
        }
        for entry in std::fs::read_dir(root.join("forms/official/2025")).unwrap() {
            let p = entry.unwrap().path();
            if p.is_file()
                && p.file_name().and_then(|n| n.to_str()) != Some("ildor.il1040.2025.pdf")
            {
                std::fs::copy(&p, official_2025.join(p.file_name().unwrap())).unwrap();
            }
        }
        // Place the optional state blank ONLY inside `cache_dir`.
        let default_il = root.join("research/cache/ildor.il1040.2025.pdf");
        let bundled_il = root.join("forms/official/2025/ildor.il1040.2025.pdf");
        let il_src = if default_il.exists() {
            default_il
        } else if bundled_il.exists() {
            bundled_il
        } else if let Ok(env_cache) = std::env::var("T4A_CACHE_DIR") {
            PathBuf::from(env_cache).join("ildor.il1040.2025.pdf")
        } else {
            default_il
        };
        if !il_src.exists() && std::env::var("T4A_REQUIRE_RESEARCH_CACHE").as_deref() != Ok("1") {
            let _ = std::fs::remove_dir_all(&tmp);
            eprintln!(
                "skipping export_pdf_bytes_resolves_optional_state_blank_from_forms_cache_dir: missing optional {}",
                il_src.display()
            );
            return;
        }
        std::fs::copy(&il_src, cache_dir.join("ildor.il1040.2025.pdf")).unwrap();

        let sc =
            t4a_model::Scenario::from_file(root.join("fixtures/states/2025/il/il-single-w2.toml"))
                .unwrap();
        let mut session = Session::new();
        session.set_forms_root(forms_root);
        session.set_forms_cache_dir(cache_dir);
        session.load_scenario(&sc).unwrap();

        let (bytes, resp) = session.export_pdf_bytes().unwrap();
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(resp.forms.contains(&"il1040".to_string()));
    }

    #[test]
    fn missing_cached_blank_error_gives_actionable_download_message() {
        let map = FieldMap {
            form: "il1040".into(),
            jurisdiction: "il".into(),
            year: 2025,
            source: "ildor.il1040.2025".into(),
            pdf: "research/cache/ildor.il1040.2025.pdf".into(),
            sequence: "0".into(),
            complete: false,
            overlay: false,
            fields: Vec::new(),
        };
        let missing = PathBuf::from("nonexistent_dir/ildor.il1040.2025.pdf");
        let err = missing_cached_blank_error(&map, &missing)
            .expect("missing cached blank should return actionable error");
        let msg = err.to_string();
        assert!(msg.contains("IL il1040"), "{msg}");
        assert!(msg.contains("ildor.il1040.2025.pdf"), "{msg}");
        assert!(msg.contains("Download & Verify"), "{msg}");
    }

    #[test]
    fn export_pdf_bytes_fills_overlay_ct_and_acroform_me() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (fixture, expected_form) in [
            ("fixtures/states/2025/ct/ct-single-w2.toml", "f1040"),
            ("fixtures/states/2025/me/me-single-w2.toml", "f1040me"),
        ] {
            let sc = t4a_model::Scenario::from_file(root.join(fixture)).unwrap();
            let mut session = Session::new();
            session.load_scenario(&sc).unwrap();
            let (bytes, resp) = match session.export_pdf_bytes() {
                Ok(res) => res,
                Err(e)
                    if std::env::var("T4A_REQUIRE_RESEARCH_CACHE").as_deref() != Ok("1")
                        && e.to_string().contains("is not downloaded yet") =>
                {
                    eprintln!("skipping {fixture}: {e}");
                    continue;
                }
                Err(e) => panic!("{fixture}: {e}"),
            };
            assert!(bytes.starts_with(b"%PDF-"), "{fixture}");
            assert!(
                resp.forms.contains(&expected_form.to_string()),
                "{fixture}: {:?}",
                resp.forms
            );
        }
    }

    #[test]
    fn crypto_capital_sale_populates_form_1040_digital_yes_and_form_8949_box_i() {
        use crate::{AddDocumentRequest, CarryoverHistory, NewReturnRequest, SetFactRequest};

        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("unmarried"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1990-05-15")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }

        // Explicit No checks `us.f1040.l0.digital.no` when there is no digital asset activity
        session.set_carryover_history(Some(CarryoverHistory {
            capital_loss: None,
            charitable: Vec::new(),
            digital_assets_answer: Some(false),
            rental_assets: Vec::new(),
            mortgage_points: Vec::new(),
        }));
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let f1040_map = FieldMap::parse(
            &std::fs::read_to_string(root.join("forms/2025/f1040.fields.toml")).unwrap(),
        )
        .unwrap();
        let f1040_no = extract_form_values(&session, &f1040_map);
        assert!(matches!(
            f1040_no.get("us.f1040.l0.digital.no"),
            Some(t4a_pdf::Value::Checkbox(true))
        ));
        assert!(!f1040_no.contains_key("us.f1040.l0.digital.yes"));

        // Adding a crypto capital-sale switches Form 1040 digital assets to Yes and fills Form 8949 Box I
        session
            .add_document(AddDocumentRequest {
                kind: "capital-sale".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("description".into(), "0.5 ETH".into()),
                    ("exchange".into(), "Coinbase".into()),
                    ("digital_asset".into(), "true".into()),
                    ("term".into(), "short".into()),
                    ("date_acquired".into(), "2025-01-10".into()),
                    ("date_sold".into(), "2025-08-15".into()),
                    ("proceeds".into(), "1435.13".into()),
                    ("basis".into(), "1000.00".into()),
                    ("records_complete".into(), "true".into()),
                    ("wash_sale_reviewed".into(), "true".into()),
                ]),
            })
            .unwrap();

        let f1040_yes = extract_form_values(&session, &f1040_map);
        assert!(matches!(
            f1040_yes.get("us.f1040.l0.digital.yes"),
            Some(t4a_pdf::Value::Checkbox(true))
        ));
        assert!(!f1040_yes.contains_key("us.f1040.l0.digital.no"));

        let f8949_map = FieldMap::parse(
            &std::fs::read_to_string(root.join("forms/2025/f8949.fields.toml")).unwrap(),
        )
        .unwrap();
        let pages = build_f8949_capital_sale_pages(&session, &f8949_map);
        assert_eq!(pages.len(), 1);
        let p0 = &pages[0];
        assert!(matches!(
            p0.get("us.f8949.l0.short.boxi"),
            Some(t4a_pdf::Value::Checkbox(true))
        ));
        assert!(matches!(
            p0.get("us.f8949.short.l1.0.a"),
            Some(t4a_pdf::Value::Text(s)) if s == "0.5 ETH (Coinbase)"
        ));
        assert!(matches!(
            p0.get("us.f8949.short.l1.0.d"),
            Some(t4a_pdf::Value::Money(m)) if *m == Money::from_dollars(1435)
        ));
        assert!(matches!(
            p0.get("us.f8949.short.l1.0.e"),
            Some(t4a_pdf::Value::Money(m)) if *m == Money::from_dollars(1000)
        ));
        assert!(matches!(
            p0.get("us.f8949.short.l1.0.h"),
            Some(t4a_pdf::Value::Money(m)) if *m == Money::from_dollars(435)
        ));
        assert!(matches!(
            p0.get("us.f8949.short.l2.h"),
            Some(t4a_pdf::Value::Money(m)) if *m == Money::from_dollars(435)
        ));
    }

    #[test]
    fn form_1099b_multiline_and_summary_exception2_render_on_f8949_and_cover_sheet() {
        use crate::{AddDocumentRequest, NewReturnRequest, SetFactRequest};

        let make_session = || {
            let mut session = Session::new();
            session
                .new_return(NewReturnRequest {
                    tax_year: 2025,
                    states: vec![],
                })
                .unwrap();
            for (id, val) in [
                ("us.filing_status", serde_json::json!("single")),
                (
                    "us.taxpayer.marital_status_dec31",
                    serde_json::json!("unmarried"),
                ),
                ("us.taxpayer.dob", serde_json::json!("1990-05-15")),
                (
                    "us.taxpayer.ssn_valid_for_employment",
                    serde_json::json!(true),
                ),
            ] {
                session
                    .set_fact(SetFactRequest {
                        id: id.into(),
                        value: Some(val),
                    })
                    .unwrap();
            }
            session
        };

        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let f8949_map = FieldMap::parse(
            &std::fs::read_to_string(root.join("forms/2025/f8949.fields.toml")).unwrap(),
        )
        .unwrap();

        // 1) Individual multi-line 1099-B lots + direct covered Box D (which must stay off 8949).
        let mut s_ind = make_session();
        s_ind
            .add_document(AddDocumentRequest {
                kind: "1099-b".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("payer".into(), "Synthetic Broker".into()),
                    ("entry_mode".into(), "individual".into()),
                    ("1a".into(), "50 sh MSFT".into()),
                    ("1b".into(), "2023-01-10".into()),
                    ("1c".into(), "2025-04-20".into()),
                    ("1d".into(), "20000.00".into()),
                    ("1e".into(), "15000.00".into()),
                    ("2".into(), "long".into()),
                    ("12".into(), "true".into()),
                    ("records_complete".into(), "true".into()),
                    ("wash_sale_reviewed".into(), "true".into()),
                ]),
            })
            .unwrap();
        s_ind
            .add_document(AddDocumentRequest {
                kind: "1099-b".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("payer".into(), "Synthetic Broker".into()),
                    ("entry_mode".into(), "individual".into()),
                    ("1a".into(), "20 sh NVDA".into()),
                    ("1b".into(), "2025-02-01".into()),
                    ("1c".into(), "2025-05-01".into()),
                    ("1d".into(), "2000.00".into()),
                    ("1e".into(), "2500.00".into()),
                    ("1g".into(), "500.00".into()),
                    ("2".into(), "short".into()),
                    ("12".into(), "true".into()),
                    ("records_complete".into(), "true".into()),
                    ("wash_sale_reviewed".into(), "true".into()),
                ]),
            })
            .unwrap();
        s_ind
            .set_fact(SetFactRequest {
                id: "us.1099-b.1.wash_basis_transferred".into(),
                value: Some(serde_json::json!(true)),
            })
            .unwrap();
        s_ind
            .add_document(AddDocumentRequest {
                kind: "1099-b".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("payer".into(), "Synthetic Broker".into()),
                    ("entry_mode".into(), "individual".into()),
                    ("1a".into(), "100 sh AAPL".into()),
                    ("1b".into(), "2025-01-15".into()),
                    ("1c".into(), "2025-06-20".into()),
                    ("1d".into(), "18000.00".into()),
                    ("correct_basis".into(), "16000.00".into()),
                    ("2".into(), "short".into()),
                    ("5".into(), "true".into()),
                    ("12".into(), "false".into()),
                    ("records_complete".into(), "true".into()),
                    ("wash_sale_reviewed".into(), "true".into()),
                ]),
            })
            .unwrap();

        let rows_ind = collect_f8949_rows(&s_ind);
        assert_eq!(
            rows_ind.len(),
            2,
            "direct Box D must be omitted from Form 8949"
        );
        assert!(rows_ind.iter().all(|r| !r.is_summary_exception2));
        let pages_ind = build_f8949_pages(&s_ind, &f8949_map);
        assert_eq!(
            pages_ind.len(),
            2,
            "Box A and Box B short-term must print on separate pages"
        );
        assert!(matches!(
            pages_ind[0].get("us.f8949.l0.short.boxa"),
            Some(t4a_pdf::Value::Checkbox(true))
        ));
        assert!(matches!(
            pages_ind[0].get("us.f8949.short.l1.0.a"),
            Some(t4a_pdf::Value::Text(s)) if s == "20 sh NVDA"
        ));
        assert!(matches!(
            pages_ind[0].get("us.f8949.short.l1.0.f"),
            Some(t4a_pdf::Value::Text(s)) if s == "W"
        ));
        assert!(matches!(
            pages_ind[0].get("us.f8949.short.l1.0.g"),
            Some(t4a_pdf::Value::Money(m)) if *m == Money::from_dollars(500)
        ));
        assert!(matches!(
            pages_ind[1].get("us.f8949.l0.short.boxb"),
            Some(t4a_pdf::Value::Checkbox(true))
        ));
        assert!(matches!(
            pages_ind[1].get("us.f8949.short.l1.0.a"),
            Some(t4a_pdf::Value::Text(s)) if s == "100 sh AAPL"
        ));
        assert!(matches!(
            pages_ind[1].get("us.f8949.short.l1.0.b"),
            Some(t4a_pdf::Value::Text(s)) if s == "2025-01-15"
        ));
        assert!(matches!(
            pages_ind[1].get("us.f8949.short.l1.0.c"),
            Some(t4a_pdf::Value::Text(s)) if s == "2025-06-20"
        ));
        let (ind_pdf_bytes, ind_resp) = export_pdf_bytes_impl(&s_ind).unwrap();
        assert!(ind_resp.forms.iter().any(|f| f == "f8949"));
        let ind_doc = lopdf::Document::load_mem(&ind_pdf_bytes).unwrap();
        let ind_cover_text = ind_doc.extract_text(&[1]).unwrap();
        assert!(
            !ind_cover_text.contains("IMPORTANT (Form 8949)"),
            "individual-only export must not include Exception 2 Code M warning, got:\n{ind_cover_text}"
        );

        // 2) Summarized non-direct 1099-B (long broker name > 45 chars + Box E) triggers Code M
        //    and cover sheet IMPORTANT attachment warning.
        let mut s_sum = make_session();
        s_sum
            .add_document(AddDocumentRequest {
                kind: "1099-b".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    (
                        "payer".into(),
                        "Very Long Synthetic Institutional Brokerage Corporation".into(),
                    ),
                    ("entry_mode".into(), "summary".into()),
                    ("1d".into(), "35000.00".into()),
                    ("correct_basis".into(), "30000.00".into()),
                    ("2".into(), "long".into()),
                    ("5".into(), "true".into()),
                    ("12".into(), "false".into()),
                    ("records_complete".into(), "true".into()),
                    ("wash_sale_reviewed".into(), "true".into()),
                ]),
            })
            .unwrap();
        let rows_sum = collect_f8949_rows(&s_sum);
        assert_eq!(rows_sum.len(), 1);
        assert!(rows_sum[0].is_summary_exception2);
        assert_eq!(rows_sum[0].category, 'E');
        assert!(rows_sum[0].description.contains("See Attached Statement"));
        assert!(rows_sum[0].description.chars().count() <= 42);
        assert_eq!(rows_sum[0].date_acquired, "Various");
        assert_eq!(rows_sum[0].date_sold, "Various");
        assert!(rows_sum[0].codes.contains('M'));

        let (pdf_bytes, resp) = export_pdf_bytes_impl(&s_sum).unwrap();
        assert!(resp.forms.iter().any(|f| f == "f8949"));
        let doc = lopdf::Document::load_mem(&pdf_bytes).unwrap();
        let cover_text = doc.extract_text(&[1]).unwrap();
        assert!(
            cover_text.contains("IMPORTANT (Form 8949)")
                && cover_text.contains("Exception 2")
                && cover_text.contains("Code M"),
            "expected Exception 2 warning on cover sheet, got:\n{cover_text}"
        );

        // 3) >11 rows pagination (13 short-term Box B rows -> 2 pages: 11 + 2).
        let mut s_page = make_session();
        for i in 0..13 {
            s_page
                .add_document(AddDocumentRequest {
                    kind: "1099-b".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([
                        ("payer".into(), "Synthetic Broker".into()),
                        ("entry_mode".into(), "individual".into()),
                        ("1a".into(), format!("{} sh LOT{i}", i + 1)),
                        ("1b".into(), "2025-01-05".into()),
                        ("1c".into(), "2025-06-10".into()),
                        ("1d".into(), "1000.00".into()),
                        ("correct_basis".into(), "800.00".into()),
                        ("2".into(), "short".into()),
                        ("5".into(), "true".into()),
                        ("12".into(), "false".into()),
                        ("records_complete".into(), "true".into()),
                        ("wash_sale_reviewed".into(), "true".into()),
                    ]),
                })
                .unwrap();
        }
        let paged = build_f8949_pages(&s_page, &f8949_map);
        assert_eq!(paged.len(), 2);
        assert!(matches!(
            paged[0].get("us.f8949.short.l2.d"),
            Some(t4a_pdf::Value::Money(m)) if *m == Money::from_dollars(11_000)
        ));
        assert!(matches!(
            paged[1].get("us.f8949.short.l2.d"),
            Some(t4a_pdf::Value::Money(m)) if *m == Money::from_dollars(2_000)
        ));
    }

    #[test]
    fn single_multiline_1099b_renders_f8949_and_exception2_warning() {
        use crate::{AddDocumentRequest, NewReturnRequest, RemoveDocumentRequest, SetFactRequest};

        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("unmarried"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1990-05-15")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }
        session
            .add_document(AddDocumentRequest {
                kind: "1099-b".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("payer".into(), "Synthetic Multi Broker".into()),
                    ("records_complete".into(), "true".into()),
                    ("wash_sale_reviewed".into(), "true".into()),
                    // Line 0: Box A covered short-term with wash sale
                    ("lines.0.entry_mode".into(), "individual".into()),
                    ("lines.0.1a".into(), "20 sh NVDA".into()),
                    ("lines.0.1b".into(), "2025-02-01".into()),
                    ("lines.0.1c".into(), "2025-03-01".into()),
                    ("lines.0.1d".into(), "2000.00".into()),
                    ("lines.0.1e".into(), "2500.00".into()),
                    ("lines.0.1g".into(), "500.00".into()),
                    ("lines.0.2".into(), "short".into()),
                    ("lines.0.5".into(), "false".into()),
                    ("lines.0.12".into(), "true".into()),
                    // Line 1: Box B noncovered short-term individual
                    ("lines.1.entry_mode".into(), "individual".into()),
                    ("lines.1.1a".into(), "100 sh AAPL".into()),
                    ("lines.1.1b".into(), "2025-01-15".into()),
                    ("lines.1.1c".into(), "2025-06-20".into()),
                    ("lines.1.1d".into(), "15000.00".into()),
                    ("lines.1.correct_basis".into(), "12000.00".into()),
                    ("lines.1.2".into(), "short".into()),
                    ("lines.1.5".into(), "true".into()),
                    ("lines.1.12".into(), "false".into()),
                    // Line 2: Box E noncovered long-term summary (Code M / Exception 2)
                    ("lines.2.entry_mode".into(), "summary".into()),
                    ("lines.2.1d".into(), "35000.00".into()),
                    ("lines.2.correct_basis".into(), "30000.00".into()),
                    ("lines.2.2".into(), "long".into()),
                    ("lines.2.5".into(), "true".into()),
                    ("lines.2.12".into(), "false".into()),
                    // Line 3: Direct Box D covered long-term without adjustments (omitted from 8949)
                    ("lines.3.entry_mode".into(), "individual".into()),
                    ("lines.3.1a".into(), "50 sh VTI".into()),
                    ("lines.3.1b".into(), "2020-01-01".into()),
                    ("lines.3.1c".into(), "2025-06-01".into()),
                    ("lines.3.1d".into(), "10000.00".into()),
                    ("lines.3.1e".into(), "7000.00".into()),
                    ("lines.3.2".into(), "long".into()),
                    ("lines.3.5".into(), "false".into()),
                    ("lines.3.12".into(), "true".into()),
                ]),
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.1099-b.0.wash_basis_transferred".into(),
                value: Some(serde_json::json!(true)),
            })
            .unwrap();

        let rows = collect_f8949_rows(&session);
        assert_eq!(
            rows.len(),
            3,
            "direct Box D line must be omitted from Form 8949"
        );
        assert!(
            rows.iter()
                .any(|r| r.category == 'A' && r.description == "20 sh NVDA" && r.codes == "W")
        );
        assert!(rows.iter().any(|r| r.category == 'B'
            && r.description == "100 sh AAPL"
            && !r.is_summary_exception2));
        assert!(rows.iter().any(|r| {
            r.category == 'E'
                && r.is_summary_exception2
                && r.codes.contains('M')
                && r.description.contains("See Attached Statement")
        }));

        let (pdf_bytes, resp) = export_pdf_bytes_impl(&session).unwrap();
        assert!(resp.forms.iter().any(|f| f == "f8949"));
        let pdf_doc = lopdf::Document::load_mem(&pdf_bytes).unwrap();
        let cover_text = pdf_doc.extract_text(&[1]).unwrap();
        assert!(
            cover_text.contains("IMPORTANT (Form 8949)")
                && cover_text.contains("Exception 2")
                && cover_text.contains("Code M"),
            "expected Exception 2 warning on cover sheet, got:\n{cover_text}"
        );

        // Verify removing the multi-line 1099-B clears all 4 projected lot slots (including wash_basis_transferred).
        let doc_id = session.get_documents()[0].id.clone();
        session
            .add_document(AddDocumentRequest {
                kind: "1099-b".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("payer".into(), "Second Broker".into()),
                    ("1d".into(), "1000.00".into()),
                    ("1e".into(), "900.00".into()),
                    ("2".into(), "short".into()),
                    ("12".into(), "true".into()),
                ]),
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.1099-b.4.wash_basis_transferred".into(),
                value: Some(serde_json::json!(true)),
            })
            .unwrap();
        session
            .remove_document(RemoveDocumentRequest { doc_id })
            .unwrap();
        assert_eq!(
            session
                .graph()
                .get_value("us.1099-b.0.wash_basis_transferred"),
            &t4a_graph::Value::Bool(true),
            "second broker lot should shift down from index 4 to index 0 after removing 4-lot doc"
        );
        assert!(
            session
                .graph()
                .get_value("us.1099-b.4.wash_basis_transferred")
                .is_absent()
        );
    }

    #[test]
    fn state_federal_copy_policy_matches_verified_state_rules() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        let w2_only: std::collections::BTreeSet<String> = ["f1040", "f1040v", "scha", "schb"]
            .into_iter()
            .map(String::from)
            .collect();
        let with_schd: std::collections::BTreeSet<String> =
            ["f1040", "schd"].into_iter().map(String::from).collect();
        let with_schc: std::collections::BTreeSet<String> =
            ["f1040", "schc"].into_iter().map(String::from).collect();

        // Always-attach states.
        for st in [
            "al", "de", "ia", "id", "mn", "ms", "mt", "nd", "ne", "or", "vt", "wi",
        ] {
            assert_eq!(
                state_federal_copy_policy(st, &session, &w2_only),
                StateFederalCopyPolicy::AttachCompleteFederalCopy,
                "expected always-attach for {st}"
            );
        }
        // Non-attach states.
        for st in ["ny", "la", "il"] {
            assert_eq!(
                state_federal_copy_policy(st, &session, &with_schd),
                StateFederalCopyPolicy::NotRequired,
                "expected NotRequired for {st}"
            );
        }
        // CA full-year Form 540: DoNotAttach with only 1040/A/B, AttachComplete with Sch D.
        assert_eq!(
            state_federal_copy_policy("ca", &session, &w2_only),
            StateFederalCopyPolicy::DoNotAttach
        );
        assert_eq!(
            state_federal_copy_policy("ca", &session, &with_schd),
            StateFederalCopyPolicy::AttachCompleteFederalCopy
        );
        // KY conditional on Sch C / Sch E.
        assert_eq!(
            state_federal_copy_policy("ky", &session, &w2_only),
            StateFederalCopyPolicy::NotRequired
        );
        assert_eq!(
            state_federal_copy_policy("ky", &session, &with_schc),
            StateFederalCopyPolicy::AttachCompleteFederalCopy
        );
        // KS / NC conditional on out-of-state mailing address.
        assert_eq!(
            state_federal_copy_policy("ks", &session, &w2_only),
            StateFederalCopyPolicy::NotRequired
        );
        session
            .set_fact(SetFactRequest {
                id: "id.taxpayer.state".into(),
                value: Some(serde_json::json!("CA")),
            })
            .unwrap();
        assert_eq!(
            state_federal_copy_policy("ks", &session, &w2_only),
            StateFederalCopyPolicy::AttachCompleteFederalCopy
        );
        assert_eq!(
            state_federal_copy_policy("nc", &session, &w2_only),
            StateFederalCopyPolicy::AttachCompleteFederalCopy
        );
    }

    #[test]
    fn ca_540_appends_non_voucher_federal_copy_only_when_other_schedules_exist() {
        let root = find_repo_root();
        if !root.join("forms/official/2025/f540.pdf").exists() {
            return;
        }
        // Case 1: W-2 only -> CA 540 must NOT duplicate Form 1040 (cover states FTB p.23).
        let mut s_plain = Session::new();
        let sc_plain = t4a_model::Scenario::from_file(
            root.join("fixtures/synthetic/2025/ca-single-renter.toml"),
        )
        .unwrap();
        s_plain.load_scenario(&sc_plain).unwrap();
        let (bytes_plain, resp_plain) = export_pdf_bytes_impl(&s_plain).unwrap();
        assert!(!resp_plain.forms.iter().any(|f| f == "schc" || f == "schd"));
        let doc_plain = lopdf::Document::load_mem(&bytes_plain).unwrap();
        assert_eq!(doc_plain.get_pages().len() as u32, resp_plain.pages);
        assert_eq!(resp_plain.pages, 12);

        // Case 2: CA Form 540 with W-2 + 1099-B (Schedule D) -> complete non-voucher federal
        // packet (1040 + Sch D, excluding 1040-V) MUST be appended behind CA Form 540.
        let mut s_fed = Session::new();
        s_fed
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        let mut s_ca = Session::new();
        s_ca.new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
        let base_facts = [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-04-12")),
            ("us.eic.opt_out", serde_json::json!(true)),
        ];
        for (id, val) in base_facts {
            s_fed
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val.clone()),
                })
                .unwrap();
            s_ca.set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
        }
        for (id, val) in [
            ("ca.residency.status", serde_json::json!("full_year")),
            ("ca.health_coverage.full_year", serde_json::json!(true)),
            ("ca.use_tax.method", serde_json::json!("none")),
            ("ca.ftb3514.opt_out", serde_json::json!(true)),
        ] {
            s_ca.set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
        }
        for s in [&mut s_fed, &mut s_ca] {
            s.add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "85000.00".into()),
                    ("2".into(), "10000.00".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "85000.00".into()),
                    ("17".into(), "4500.00".into()),
                ]),
            })
            .unwrap();
            s.add_document(AddDocumentRequest {
                kind: "1099-b".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("payer".into(), "Test Broker".into()),
                    ("1d".into(), "15000.00".into()),
                    ("1e".into(), "12000.00".into()),
                    ("2".into(), "long".into()),
                    ("12".into(), "true".into()),
                    ("records_complete".into(), "true".into()),
                    ("wash_sale_reviewed".into(), "true".into()),
                ]),
            })
            .unwrap();
        }
        let (_fed_bytes, fed_resp) = export_pdf_bytes_impl(&s_fed).unwrap();
        let (ca_bytes, ca_resp) = export_pdf_bytes_impl(&s_ca).unwrap();
        // Verify fed_resp.pages includes cover (1) + 1040 (2) + Sch D (2) [+ 1040-V (2) if due].
        let has_voucher = fed_resp.forms.iter().any(|f| f == "f1040v");
        let non_voucher_fed_pages = fed_resp.pages - 1 - if has_voucher { 2 } else { 0 };
        assert!(
            ca_resp.pages > fed_resp.pages + non_voucher_fed_pages,
            "CA packet ({}) must contain federal packet ({}) + CA forms + non-voucher federal copy ({})",
            ca_resp.pages,
            fed_resp.pages,
            non_voucher_fed_pages
        );
        // Verify t4a-extract skips the duplicate federal copy appended behind CA Form 540.
        let ca_doc = lopdf::Document::load_mem(&ca_bytes).unwrap();
        let extracted = t4a_extract::extract_document(&ca_doc).unwrap();
        assert!(
            extracted.duplicate_pages_skipped > 0,
            "expected duplicate state-attached federal pages to be skipped"
        );
        assert_eq!(extracted.per_form_page_counts.get("f1040"), Some(&2));
    }

    #[test]
    fn ca_540nr_always_appends_complete_federal_copy() {
        let root = find_repo_root();
        if !root.join("forms/official/2025/f540nr.pdf").exists() {
            return;
        }
        let mut s_fed = Session::new();
        s_fed
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        let mut s_nr = Session::new();
        s_nr.new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-04-12")),
            ("us.eic.opt_out", serde_json::json!(true)),
        ] {
            s_fed
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val.clone()),
                })
                .unwrap();
            s_nr.set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
        }
        for (id, val) in [
            ("ca.residency.status", serde_json::json!("nonresident")),
            ("ca.health_coverage.full_year", serde_json::json!(true)),
            ("ca.use_tax.method", serde_json::json!("none")),
            ("ca.ftb3514.opt_out", serde_json::json!(true)),
            ("ca.schcanr.l1.c", serde_json::json!("10000.00")),
        ] {
            s_nr.set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
        }
        for s in [&mut s_fed, &mut s_nr] {
            s.add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "75000.00".into()),
                    ("2".into(), "9000.00".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "10000.00".into()),
                    ("17".into(), "500.00".into()),
                ]),
            })
            .unwrap();
        }
        let (_fed_bytes, fed_resp) = export_pdf_bytes_impl(&s_fed).unwrap();
        let (_nr_bytes, nr_resp) = export_pdf_bytes_impl(&s_nr).unwrap();
        let has_voucher = fed_resp.forms.iter().any(|f| f == "f1040v");
        let non_voucher_fed_pages = fed_resp.pages - 1 - if has_voucher { 2 } else { 0 };
        // Form 540NR (5 pages) + Schedule CA 540NR (4 pages) + CA cover (1) + non-voucher fed copy
        assert!(
            nr_resp.pages >= fed_resp.pages + non_voucher_fed_pages + 6,
            "540NR packet ({}) must include CA cover + 540NR + non-voucher federal copy ({}) behind federal packet ({})",
            nr_resp.pages,
            non_voucher_fed_pages,
            fed_resp.pages
        );
    }

    #[test]
    fn federal_and_ca_cover_checklists_include_signature_bank_pin_and_checkboxes() {
        // 1) Federal + CA Form 540 refund return
        let mut s_ref = Session::new();
        s_ref
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1988-06-15")),
            ("us.eic.opt_out", serde_json::json!(true)),
            ("ca.residency.status", serde_json::json!("resident")),
            ("ca.health_coverage.full_year", serde_json::json!(true)),
            ("ca.use_tax.method", serde_json::json!("none")),
            ("ca.ftb3514.opt_out", serde_json::json!(true)),
        ] {
            s_ref
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }
        s_ref
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "60000.00".into()),
                    ("2".into(), "12000.00".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "60000.00".into()),
                    ("17".into(), "5000.00".into()),
                ]),
            })
            .unwrap();
        let (ref_bytes, _) = export_pdf_bytes_impl(&s_ref).unwrap();
        let ref_doc = lopdf::Document::load_mem(&ref_bytes).unwrap();
        let fed_cover_text = ref_doc.extract_text(&[1]).unwrap();
        let fed_cover_flat = fed_cover_text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            fed_cover_flat.contains("Form 1040, Page 2"),
            "fed sig:\n{fed_cover_text}"
        );
        assert!(
            fed_cover_flat.contains("Lines 35b-35d"),
            "fed dd:\n{fed_cover_text}"
        );
        assert!(
            fed_cover_flat.contains("routing number") && fed_cover_flat.contains("account number"),
            "fed bank wording:\n{fed_cover_text}"
        );
        assert!(
            fed_cover_flat.contains("IP PIN") && fed_cover_flat.contains("2024 Form 1040, Line 11"),
            "fed IP PIN / prior-year AGI wording:\n{fed_cover_text}"
        );
        assert!(
            fed_cover_flat.contains("Ogden, UT 84201-0002"),
            "fed mailing addr:\n{fed_cover_text}"
        );
        let page1_id = *ref_doc.get_pages().values().next().unwrap();
        let p1_ops =
            lopdf::content::Content::decode(&ref_doc.get_page_content(page1_id).unwrap()).unwrap();
        let checkbox_count = p1_ops
            .operations
            .windows(2)
            .filter(|w| w[0].operator == "re" && w[1].operator == "S")
            .count();
        assert!(
            checkbox_count >= 5,
            "expected >=5 vector checkboxes on federal cover, got {checkbox_count}"
        );

        // Locate CA cover page (first page containing "California Form 540, Side 6").
        let total_pages = ref_doc.get_pages().len() as u32;
        let ca_cover_text = (2..=total_pages)
            .find_map(|p| {
                let txt = ref_doc.extract_text(&[p]).ok()?;
                let flat = txt.split_whitespace().collect::<Vec<_>>().join(" ");
                flat.contains("California Form 540, Side 6").then_some(flat)
            })
            .expect("expected CA 540 cover page with Side 6 signature");
        assert!(
            ca_cover_text.contains("Side 5 - Line 116"),
            "ca 540 dd:\n{ca_cover_text}"
        );

        // 2) Federal balance-due return omits refund direct deposit and includes Form 1040-V payment.
        let mut s_due = Session::new();
        s_due
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1988-06-15")),
            ("us.eic.opt_out", serde_json::json!(true)),
        ] {
            s_due
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }
        s_due
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "60000.00".into()),
                    ("2".into(), "500.00".into()),
                ]),
            })
            .unwrap();
        let (due_bytes, _) = export_pdf_bytes_impl(&s_due).unwrap();
        let due_doc = lopdf::Document::load_mem(&due_bytes).unwrap();
        let due_cover_text = due_doc
            .extract_text(&[1])
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            !due_cover_text.contains("Lines 35b-35d"),
            "balance-due return must not include direct deposit:\n{due_cover_text}"
        );
        assert!(
            due_cover_text.contains("Form 1040-V")
                && due_cover_text.contains("United States Treasury"),
            "balance-due return must include Form 1040-V payment instructions:\n{due_cover_text}"
        );

        // 3) California Form 540NR cover says Side 6 (not Side 5) for signature and Side 5 - Line 126 for DD.
        let root = find_repo_root();
        if root.join("forms/official/2025/f540nr.pdf").exists() {
            let mut s_nr = Session::new();
            s_nr.new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
            for (id, val) in [
                ("us.filing_status", serde_json::json!("single")),
                (
                    "us.taxpayer.marital_status_dec31",
                    serde_json::json!("never_married"),
                ),
                ("us.taxpayer.dob", serde_json::json!("1985-04-12")),
                ("us.eic.opt_out", serde_json::json!(true)),
                ("ca.residency.status", serde_json::json!("nonresident")),
                ("ca.health_coverage.full_year", serde_json::json!(true)),
                ("ca.use_tax.method", serde_json::json!("none")),
                ("ca.ftb3514.opt_out", serde_json::json!(true)),
                ("ca.schcanr.l1.c", serde_json::json!("10000.00")),
            ] {
                s_nr.set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
            }
            s_nr.add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "75000.00".into()),
                    ("2".into(), "9000.00".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "10000.00".into()),
                    ("17".into(), "500.00".into()),
                ]),
            })
            .unwrap();
            let (nr_bytes, _) = export_pdf_bytes_impl(&s_nr).unwrap();
            let nr_doc = lopdf::Document::load_mem(&nr_bytes).unwrap();
            let nr_pages = nr_doc.get_pages().len() as u32;
            let nr_cover_text = (2..=nr_pages)
                .find_map(|p| {
                    let txt = nr_doc.extract_text(&[p]).ok()?;
                    let flat = txt.split_whitespace().collect::<Vec<_>>().join(" ");
                    flat.contains("Form 540NR, Side 6").then_some(flat)
                })
                .expect("expected CA 540NR cover page with Side 6 signature");
            assert!(
                !nr_cover_text.contains("Form 540NR Side 5"),
                "stale 540NR Side 5 signature line must be replaced:\n{nr_cover_text}"
            );
            assert!(
                nr_cover_text.contains("Side 5 - Line 126"),
                "540NR dd line:\n{nr_cover_text}"
            );
        }
    }

    #[test]
    fn validate_filing_diagnostics_allows_non_blockers_and_refuses_blockers() {
        use t4a_graph::Diagnostic;

        assert!(validate_filing_diagnostics(&[]).is_ok());
        assert!(
            validate_filing_diagnostics(&[
                Diagnostic::warning("advisory", vec!["us.w2.0.box1".into()], None),
                Diagnostic::info("note", vec![], None),
            ])
            .is_ok()
        );

        let err = validate_filing_diagnostics(&[Diagnostic::error(
            "bad value",
            vec!["us.f1040.l1a".into()],
            Some("cite".into()),
        )])
        .expect_err("Error diagnostic must block filing export");
        assert!(err.to_string().contains("Filing export refused"));

        let unsup = validate_filing_diagnostics(&[
            Diagnostic::warning("advisory", vec![], None),
            Diagnostic::unsupported("outside scope", vec!["us.f8995a".into()], None),
        ])
        .expect_err("Unsupported diagnostic must block filing export");
        assert!(unsup.to_string().contains("Filing export refused"));
    }

    #[test]
    fn all_2025_field_maps_have_explicit_display_names() {
        let root = find_repo_root();
        let forms_dir = root.join("forms/2025");
        let maps = load_cached_field_maps(&forms_dir).unwrap();
        assert!(maps.len() >= 117, "expected >=117 2025 field maps");
        for map in maps.iter() {
            let (code, name) = export_form_display(&map.jurisdiction, &map.form, 2025);
            assert_ne!(
                name, "Official tax form or schedule",
                "missing explicit export_form_display entry for ({:?}, {:?})",
                map.jurisdiction, map.form
            );
            assert!(
                !code.contains('_'),
                "raw underscore leaked into display code for ({:?}, {:?}): {code:?}",
                map.jurisdiction,
                map.form
            );
        }
    }
}
