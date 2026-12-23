//! Official IRS, FTB, and NYS-DTF line description enrichment for `Session::get_form()`.
//!
//! Many year-crate `transfer()` / `boundary()` rules pass the raw fact ID (e.g.
//! `ca.schca.l1a.a`, `us.f1040.l10`, `us.f4562.biz.0.l19a.c`) as their graph label.
//! Enriching those labels at the session boundary keeps shipped TY2025 math crates
//! immutable while ensuring every form line shown in Forms View carries a clear,
//! human-readable official description.

/// Returns `true` when `label` is blank, a raw fact identifier, a bare line code
/// (such as `l16` or `S1 l1 a`), or a generic placeholder (such as `Line 12a amount`
/// or `Line 8a blank`).
pub fn is_unhelpful_form_label(id: &str, label: &str) -> bool {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.eq_ignore_ascii_case(id.trim()) {
        return true;
    }
    // Single-token dotted or snake_case identifier (e.g. "ca.schca.l1a.a", "is_blind", "col_c").
    if !trimmed.contains(' ') && (trimmed.contains('.') || trimmed.contains('_')) {
        return true;
    }
    // Bare short line code without spaces (e.g. "l16", "l26.e", "L1a").
    if is_bare_line_code(trimmed) {
        return true;
    }
    // Generic multi-token slug where every token is a code fragment (e.g. "S1 l1 a", "Part1 b l5 col a").
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if !tokens.is_empty()
        && tokens.iter().all(|tok| is_code_fragment(tok))
        && tokens
            .iter()
            .any(|tok| tok.chars().any(|c| c.is_ascii_digit()))
    {
        return true;
    }
    // Generic NY template placeholders ("Line 12a amount", "Line 12a code", "Line 8a blank").
    if is_generic_line_placeholder(trimmed) {
        return true;
    }
    false
}

fn is_bare_line_code(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 2 {
        return false;
    }
    let first = bytes[0].to_ascii_lowercase();
    if !matches!(first, b'l' | b's' | b'p') {
        return false;
    }
    let rest = &s[1..];
    rest.chars().next().is_some_and(|c| c.is_ascii_digit())
        && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

fn is_code_fragment(tok: &str) -> bool {
    let lower = tok.to_ascii_lowercase();
    if lower.len() == 1 && lower.chars().all(|c| c.is_ascii_alphanumeric()) {
        return true;
    }
    if matches!(lower.as_str(), "col" | "pt" | "part" | "sec" | "sch" | "ln") {
        return true;
    }
    if is_bare_line_code(&lower) {
        return true;
    }
    if lower.starts_with("part")
        && lower.len() > 4
        && lower[4..].chars().all(|c| c.is_ascii_alphanumeric())
    {
        return true;
    }
    if lower.starts_with("pt")
        && lower.len() > 2
        && lower[2..].chars().all(|c| c.is_ascii_alphanumeric())
    {
        return true;
    }
    lower.chars().all(|c| c.is_ascii_digit())
}

fn is_generic_line_placeholder(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("line ") else {
        return false;
    };
    let parts: Vec<&str> = rest.split_whitespace().collect();
    if parts.len() != 2 {
        return false;
    }
    let line_part = parts[0];
    let suffix = parts[1];
    line_part.chars().any(|c| c.is_ascii_digit())
        && line_part.chars().all(|c| c.is_ascii_alphanumeric())
        && matches!(suffix, "amount" | "code" | "blank")
}

/// Returns an official, human-readable description for `id`, preserving `raw_label`
/// when it is already descriptive and no exact correction override exists.
pub(crate) fn enrich_form_line_label(id: &str, raw_label: &str) -> String {
    if let Some(exact) = exact_override_label(id) {
        return exact.to_string();
    }
    if !is_unhelpful_form_label(id, raw_label) {
        return raw_label.to_string();
    }
    if let Some(resolved) = exact_missing_label(id)
        .map(str::to_string)
        .or_else(|| resolve_structured_label(id))
    {
        return resolved;
    }
    raw_label.to_string()
}

/// Overrides for lines whose upstream raw label is descriptive-looking but inaccurate.
fn exact_override_label(id: &str) -> Option<&'static str> {
    match id {
        "ny.it216.l12" => Some("Amount carried from Line 11 (NY Form IT-216 Line 12)"),
        "ny.it201att.l8a" => {
            Some("Credit recapture / other tax — reserved blank line (NY Form IT-201-ATT Line 8a)")
        }
        _ => None,
    }
}

/// Exact official labels for static lines whose rule crate passes the ID as label.
fn exact_missing_label(id: &str) -> Option<&'static str> {
    match id {
        // ---- California Form 540 ----
        "ca.f540.l8.count" => Some("Number of blind exemptions claimed (CA Form 540 Line 8)"),
        "ca.f540.l9.count" => {
            Some("Number of senior exemptions (age 65+) claimed (CA Form 540 Line 9)")
        }
        "ca.f540.l13" => Some("Federal adjusted gross income (from Form 1040 Line 11)"),
        "ca.f540.l18" => Some("California standard or itemized deduction (CA Form 540 Line 18)"),
        "ca.f540.l34" => Some("Tax from Schedule G-1 and Form FTB 5870A"),
        "ca.f540.l43" => Some("Special credit — first credit amount (CA Form 540 Line 43)"),
        "ca.f540.l44" => Some("Special credit — second credit amount (CA Form 540 Line 44)"),
        "ca.f540.l45" => {
            Some("Other special credits from Schedule P / Schedule S (CA Form 540 Line 45)")
        }
        "ca.f540.l63" => Some("Other California taxes and credit recaptures"),
        "ca.f540.l72" => {
            Some("California estimated tax payments and prior-year overpayment applied")
        }
        "ca.f540.l73" => Some("Real estate and other withholding (Forms 592-B / 593)"),
        "ca.f540.l74" => {
            Some("Other refundable credits (e.g., Form FTB 3541 Motion Picture Credit)")
        }
        "ca.f540.l75" => Some("California Earned Income Tax Credit (CalEITC, Form FTB 3514)"),
        "ca.f540.l76" => Some("Young Child Tax Credit (YCTC, Form FTB 3514)"),
        "ca.f540.l77" => Some("Foster Youth Tax Credit (FYTC, Form FTB 3514)"),
        "ca.f540.l112" => Some("Interest, late return, and late payment penalties"),
        "ca.f540.l113" => Some("Underpayment of estimated tax penalty (Form FTB 5805)"),

        // ---- California Form 540NR ----
        "ca.f540nr.l7" => Some("Personal exemption credit (CA Form 540NR Line 7)"),
        "ca.f540nr.l8" => Some("Blind exemption credit (CA Form 540NR Line 8)"),
        "ca.f540nr.l9" => Some("Senior (age 65 or older) exemption credit (CA Form 540NR Line 9)"),
        "ca.f540nr.l10" => Some("Dependent exemption credit (CA Form 540NR Line 10)"),
        "ca.f540nr.l11" => Some("Total exemption credits (CA Form 540NR Line 11)"),
        "ca.f540nr.l12" => Some("State wages from Forms W-2, Box 16 (CA Form 540NR Line 12)"),
        "ca.f540nr.l13" => Some("Federal adjusted gross income (CA Form 540NR Line 13)"),
        "ca.f540nr.l17" => {
            Some("Total adjusted gross income — all sources (CA Form 540NR Line 17)")
        }
        "ca.f540nr.l18" => {
            Some("California standard or itemized deduction (CA Form 540NR Line 18)")
        }
        "ca.f540nr.l32" => {
            Some("California adjusted gross income — CA sources (CA Form 540NR Line 32)")
        }
        "ca.f540nr.l35" => Some("California taxable income (CA Form 540NR Line 35)"),
        "ca.f540nr.l41" => Some("Tax from Schedule G-1 and Form FTB 5870A (CA Form 540NR Line 41)"),
        "ca.f540nr.l50" => {
            Some("Child and dependent care expenses credit (FTB 3506, Form 540NR Line 50)")
        }
        "ca.f540nr.l58" => Some("Special credit — first credit amount (CA Form 540NR Line 58)"),
        "ca.f540nr.l59" => Some("Special credit — second credit amount (CA Form 540NR Line 59)"),
        "ca.f540nr.l60" => {
            Some("Other special credits from Schedule P / Schedule S (CA Form 540NR Line 60)")
        }
        "ca.f540nr.l71" => Some("Alternative minimum tax (Schedule P (540NR), Form 540NR Line 71)"),
        "ca.f540nr.l73" => Some("Other taxes and credit recaptures (CA Form 540NR Line 73)"),
        "ca.f540nr.l84" => Some("Excess California SDI / VPDI withheld (CA Form 540NR Line 84)"),
        "ca.f540nr.l85" => {
            Some("California Earned Income Tax Credit (CalEITC, Form 540NR Line 85)")
        }
        "ca.f540nr.l86" => Some("Young Child Tax Credit (YCTC, Form 540NR Line 86)"),
        "ca.f540nr.l87" => Some("Foster Youth Tax Credit (FYTC, Form 540NR Line 87)"),
        "ca.f540nr.l89" => {
            Some("Pass-Through Entity elective tax credit (FTB 3804-CR, Form 540NR Line 89)")
        }
        "ca.f540nr.l91" => {
            Some("Excess PTE elective tax credit carryover (FTB 3804-CR, Form 540NR Line 91)")
        }
        "ca.f540nr.l97" => {
            Some("Individual Shared Responsibility Penalty (FTB 3853, Form 540NR Line 97)")
        }
        "ca.f540nr.l111" => Some("Total tax and use tax amount due (CA Form 540NR Line 111)"),
        "ca.f540nr.l114" => {
            Some("Total overpaid tax / refund before contributions (CA Form 540NR Line 114)")
        }
        "ca.f540nr.l122" => {
            Some("Interest, late return, and late payment penalties (CA Form 540NR Line 122)")
        }
        "ca.f540nr.l123" => {
            Some("Underpayment of estimated tax penalty (FTB 5805, Form 540NR Line 123)")
        }
        "ca.f540nr.l126" => Some("Total refund or no amount due (CA Form 540NR Line 126)"),

        // ---- California Schedule P & Schedule CA Part I B ----
        "ca.schp.l25" => Some("Regular tax before credits (from CA Form 540 Line 31)"),
        "ca.schca.part1_b.l5.col_a" => Some(
            "Rental real estate, royalties, partnerships, S corps, trusts — Federal amount (Col A)",
        ),
        "ca.schca.part1_b.l5.col_b" => Some(
            "Rental real estate, royalties, partnerships, S corps, trusts — CA subtractions (Col B)",
        ),
        "ca.schca.part1_b.l5.col_c" => Some(
            "Rental real estate, royalties, partnerships, S corps, trusts — CA additions (Col C)",
        ),

        // ---- Federal Form 1040 (TY2025 & TY2026 transfer lines) ----
        "us.f1040.l1e" => Some("Taxable dependent care benefits (Form 2441 Line 26)"),
        "us.f1040.l1f" => Some("Employer-provided adoption benefits (Form 8839 Line 31)"),
        "us.f1040.l1i" => Some("Nontaxable combat pay election"),
        "us.f1040.l2b" => Some("Taxable interest (Schedule B if required)"),
        "us.f1040.l3b" => Some("Ordinary dividends (Schedule B if required)"),
        "us.f1040.l6b" => Some("Taxable Social Security benefits"),
        "us.f1040.l8" => Some("Additional income from Schedule 1, Part I, Line 10"),
        "us.f1040.l10" => Some("Adjustments to income from Schedule 1, Part II, Line 26"),
        "us.f1040.l11b" => Some("Adjusted gross income (Form 1040 Line 11b)"),
        "us.f1040.l13a" => Some("Qualified business income deduction (Form 8995 / 8995-A)"),
        "us.f1040.l13b" => Some("Additional deductions (Schedule 1-A)"),
        "us.f1040.l17" => Some("Amount from Schedule 2, Part I, Line 3 (AMT & PTC repayment)"),
        "us.f1040.l19" => Some("Child tax credit or credit for other dependents (Schedule 8812)"),
        "us.f1040.l20" => Some("Amount from Schedule 3, Part I, Line 8 (nonrefundable credits)"),
        "us.f1040.l23" => Some("Other taxes from Schedule 2, Part II, Line 21"),
        "us.f1040.l25a" => Some("Federal income tax withheld from Form(s) W-2"),
        "us.f1040.l25b" => Some("Federal income tax withheld from Form(s) 1099"),
        "us.f1040.l27a" => Some("Earned income credit (EIC)"),
        "us.f1040.l28" => Some("Additional child tax credit (Schedule 8812)"),
        "us.f1040.l29" => Some("American opportunity credit (Form 8863 Line 8)"),
        "us.f1040.l30" => Some("Refundable adoption credit (Form 8839 Line 13)"),
        "us.f1040.l31" => {
            Some("Amount from Schedule 3, Part II, Line 15 (other payments & refundable credits)")
        }

        // ---- Federal Schedule 1 ----
        "us.sch1.l4" => Some("Other gains or (losses) from Form 4797"),
        "us.sch1.l5" => {
            Some("Rental real estate, royalties, partnerships, S corps, trusts (Schedule E)")
        }
        "us.sch1.l8d" => Some("Foreign earned income exclusion (Form 2555 Line 45 or 50)"),
        "us.sch1.l8p" => Some("Section 461(l) excess business loss adjustment"),
        "us.sch1.l11" => Some("Educator expenses"),
        "us.sch1.l13" => Some("Health savings account (HSA) deduction (Form 8889 Line 13)"),
        "us.sch1.l15" => Some("Deductible part of self-employment tax (Schedule SE Line 13)"),
        "us.sch1.l17" => Some("Self-employed health insurance deduction"),
        "us.sch1.l18" => Some("Penalty on early withdrawal of savings"),
        "us.sch1.l24j" => Some("Housing deduction from Form 2555 Line 50"),

        // ---- Federal Schedule 2 ----
        "us.sch2.l1a" => Some("Excess advance premium tax credit repayment (Form 8962 Line 29)"),
        "us.sch2.l1z" => Some("Total additions to tax (Schedule 2 Lines 1a–1y)"),
        "us.sch2.l2" => Some("Alternative minimum tax (Form 6251 Line 11)"),
        "us.sch2.l4" => Some("Self-employment tax (Schedule SE Line 12)"),
        "us.sch2.l5" => Some("Additional tax on IRAs and other retirement plans (Form 5329)"),
        "us.sch2.l6" => Some("Net Investment Income Tax (Form 8960 Line 17)"),
        "us.sch2.l11" => Some("Additional Medicare Tax (Form 8959 Line 18)"),
        "us.sch2.l13c" => Some("Additional 20% tax on nonqualified HSA distributions (Form 8889)"),
        "us.sch2.l14" => {
            Some("Total additional taxes on HSAs and other accounts (Schedule 2 Line 14)")
        }
        "us.sch2.l17a" => Some("Household employment taxes (Schedule H)"),
        "us.sch2.l18" => Some("Additional tax on excess contributions (Form 5329 Parts III–X)"),

        // ---- Federal Schedule 3 ----
        "us.sch3.l2" => Some("Credit for child and dependent care expenses (Form 2441 Line 11)"),
        "us.sch3.l3" => Some("Education credits (Form 8863 Line 19)"),
        "us.sch3.l4" => Some("Retirement savings contributions credit (Form 8880 Line 12)"),
        "us.sch3.l5a" => Some("Residential clean energy credit (Form 5695 Line 15)"),
        "us.sch3.l6c" => Some("Adoption credit (Form 8839 Line 16)"),
        "us.sch3.l9" => Some("Net premium tax credit (Form 8962 Line 26)"),
        "us.sch3.l10" => Some("Amount paid with request for extension to file"),

        // ---- Federal Schedule A ----
        "us.scha.l2" => Some("Adjusted gross income (from Form 1040 Line 11b)"),
        "us.scha.l5b_personal_base" => {
            Some("State and local real estate taxes — base amount before home-office allocation")
        }
        "us.scha.l5c" => Some("State and local personal property taxes"),
        "us.scha.l5e" => Some("State and local taxes deduction after SALT cap"),

        // ---- Federal Form 461 ----
        "us.f461.l2" => Some("Business income or (loss) from Schedule 1 Line 3"),
        "us.f461.l3" => Some("Capital gain or (loss) from Form 1040 Line 7a"),
        "us.f461.l4" => Some("Other gains or (losses) from Schedule 1 Line 4"),
        "us.f461.l5" => {
            Some("Rental real estate, royalties, partnerships, S corps, trusts (Schedule 1 Line 5)")
        }

        // ---- Federal Form 4797 ----
        "us.f4797.l3" => Some("Gain from Form 4684, Line 39 (casualties and thefts)"),
        "us.f4797.l4" => Some("Section 1231 gain from installment sales (Form 6252)"),
        "us.f4797.l5" => Some("Section 1231 gain or (loss) from like-kind exchanges (Form 8824)"),
        "us.f4797.l6" => Some("Gain from Form 4797 Part III, Line 32"),
        "us.f4797.l7" => Some("Total Section 1231 gain or (loss) (combine Lines 2 through 6)"),
        "us.f4797.l13" => Some("Ordinary gain from Form 4797 Part III, Line 31"),
        "us.f4797.l14" => Some("Loss from Form 4684, Line 38a (casualties and thefts)"),
        "us.f4797.l15" => Some("Ordinary gain from installment sales (Form 6252)"),
        "us.f4797.l16" => Some("Ordinary gain or (loss) from like-kind exchanges (Form 8824)"),
        "us.f4797.l17" => Some("Total ordinary gain or (loss) (combine Lines 10 through 16)"),
        "us.f4797.l18" => Some("Net ordinary gain or (loss) carried to Schedule 1"),
        "us.f4797.l18a" => Some("Loss from personal casualty/theft carried from Form 4684 Line 31"),
        "us.f4797.l20a" => {
            Some("Gross sales price of Section 1245/1250 property (Part III Line 20)")
        }

        // ---- Federal Forms 5695, 8582, 8839 ----
        "us.f5695.l2" => Some(
            "Tax liability limit for residential clean energy credit carryforward (Form 5695 Line 2)",
        ),
        "us.f8582.l10" => {
            Some("Special allowance for rental real estate activities (Form 8582 Line 10)")
        }
        "us.f8839.l13" => Some("Refundable adoption credit (Form 8839 Line 13)"),

        // ---- Federal Schedule E (summary / K-1 lines) ----
        "us.sche.l23b" => Some("Total royalties from Schedule K-1 (Schedule E Line 23b)"),
        "us.sche.l29a_h" => {
            Some("Passive income from partnerships and S corporations (Schedule E Line 29a col h)")
        }
        "us.sche.l29a_k" => Some(
            "Nonpassive income from partnerships and S corporations (Schedule E Line 29a col k)",
        ),
        "us.sche.l29b_g" => Some(
            "Passive loss allowed from partnerships and S corporations (Schedule E Line 29b col g)",
        ),
        "us.sche.l29b_i" => {
            Some("Nonpassive loss from partnerships and S corporations (Schedule E Line 29b col i)")
        }
        "us.sche.l34a_d" => {
            Some("Passive income from estates and trusts (Schedule E Line 34a col d)")
        }
        "us.sche.l34a_f" => {
            Some("Nonpassive income from estates and trusts (Schedule E Line 34a col f)")
        }
        "us.sche.l34b_c" => {
            Some("Passive loss allowed from estates and trusts (Schedule E Line 34b col c)")
        }
        "us.sche.l34b_e" => {
            Some("Nonpassive loss from estates and trusts (Schedule E Line 34b col e)")
        }

        // ---- Form 4562 top-level flags & aggregate Sec 179 ----
        "us.f4562.activity_name" => Some("Business or activity name (Form 4562 header)"),
        "us.f4562.has_indian_reservation_property" => {
            Some("Includes qualified Indian reservation property")
        }
        "us.f4562.has_k1_sec179_flowthrough" => {
            Some("Includes Section 179 flow-through from Schedule K-1")
        }
        "us.f4562.has_like_kind_exchange_1031" => {
            Some("Includes property acquired in a Section 1031 like-kind exchange")
        }
        "us.f4562.has_special_allowance_179d_168m" => {
            Some("Claims Section 179D or 168(m) special allowance")
        }
        "us.f4562.has_zone_recapture" => {
            Some("Includes empowerment zone or GO Zone depreciation recapture")
        }
        "us.f4562.is_employee_f2106" => Some("Employee depreciation reported on Form 2106"),
        "us.f4562.short_tax_year" => Some("Short tax year election applies"),
        "us.f4562.agg.sec179.active_trade_business_income" => {
            Some("Aggregate active trade or business taxable income (Sec. 179 Line 11)")
        }
        "us.f4562.agg.sec179.carryover_from_2025" => {
            Some("Section 179 carryover of disallowed deduction from prior year")
        }
        "us.f4562.agg.sec179.mfs_allocation_pct" => {
            Some("MFS Section 179 dollar limit allocation percentage")
        }
        "us.f4562.agg.sec179.mfs_elected_percentage" => {
            Some("MFS Section 179 elected share percentage")
        }
        "us.f4562.agg.sec179.prior_year_disallowed_carryover" => {
            Some("Prior-year disallowed Section 179 deduction carryover")
        }
        "us.f4562.agg.sec179.total_qualifying_cost" => {
            Some("Total cost of Section 179 property placed in service")
        }

        // ---- Form 8283 top-level ----
        "us.f8283.l0.entity_name" => Some("Pass-through entity name (if applicable)"),
        "us.f8283.l0.entity_tin" => Some("Pass-through entity EIN / TIN"),
        "us.f8283.l0.family_passthrough" => Some("Family pass-through entity indicator"),
        "us.f8283.l0.has_noncash_carryover" => {
            Some("Has noncash charitable contribution carryover from prior year")
        }
        "us.f8283.l0.prior_8283_copies_attached" => Some("Prior-year Form 8283 copies attached"),
        "us.f8283.l1" => Some("Section A donated property total (Form 8283)"),
        "us.f8283.input.cost" => Some("Total donor cost or adjusted basis of donated property"),
        "us.f8283.input.deduction" => Some("Total noncash charitable deduction claimed"),
        "us.f8283.input.donated" => Some("Total fair market value of donated property"),

        _ => None,
    }
}

fn resolve_structured_label(id: &str) -> Option<String> {
    if let Some(rest) = id.strip_prefix("ca.schca.") {
        return resolve_ca_schca(rest, false);
    }
    if let Some(rest) = id.strip_prefix("ca.schcanr.") {
        return resolve_ca_schca(rest, true);
    }
    if let Some(rest) = id.strip_prefix("ca.ftb3801.") {
        return resolve_ca_ftb3801(rest);
    }
    if let Some(rest) = id.strip_prefix("us.f8606.") {
        return resolve_f8606(rest);
    }
    if let Some(rest) = id.strip_prefix("us.f1116.") {
        return resolve_f1116(rest);
    }
    if let Some(rest) = id.strip_prefix("us.f4562.") {
        return resolve_f4562(rest);
    }
    if let Some(rest) = id.strip_prefix("us.f8283.") {
        return resolve_f8283(rest);
    }
    if let Some(rest) = id.strip_prefix("us.f4797.sale.") {
        return resolve_f4797_sale(rest);
    }
    if let Some(rest) = id.strip_prefix("us.rental.property.") {
        return resolve_rental_property(rest);
    }
    if let Some(rest) = id.strip_prefix("ny.it201att.") {
        return resolve_ny_it201att(rest);
    }
    None
}

fn ca_col_label(col: &str, is_nr: bool) -> &'static str {
    match (col, is_nr) {
        ("a", _) => "Federal amount (Col A)",
        ("b", _) => "CA subtractions (Col B)",
        ("c", _) => "CA additions (Col C)",
        ("d", true) => "Total amounts using CA law (Col D)",
        ("e", true) => "CA amounts / CA source (Col E)",
        _ => "amount",
    }
}

fn ca_part1a_line_desc(line: &str) -> Option<&'static str> {
    Some(match line {
        "l1" => "Total wages, salaries, and tips (Line 1)",
        "l1a" => "Total amount from Form(s) W-2, box 1",
        "l1b" => "Household employee wages not reported on Form(s) W-2",
        "l1c" => "Tip income not reported on line 1a",
        "l1d" => "Medicaid waiver payments not reported on Form(s) W-2",
        "l1e" => "Taxable dependent care benefits (Form 2441)",
        "l1f" => "Employer-provided adoption benefits (Form 8839)",
        "l1g" => "Wages from Form 8919 (uncollected Social Security/Medicare)",
        "l1h" => "Other earned income",
        "l1i" => "Nontaxable combat pay election",
        "l1z" => "Total wages, salaries, tips, and other earned income",
        "l2" => "Interest income (Line 2)",
        "l2a" => "Tax-exempt interest",
        "l2b" => "Taxable interest",
        "l3a" => "Qualified dividends",
        "l3b" => "Ordinary dividends",
        "l4a" => "IRA distributions (gross)",
        "l4b" => "IRA distributions (taxable amount)",
        "l5a" => "Pensions and annuities (gross)",
        "l5b" => "Pensions and annuities (taxable amount)",
        "l6a" => "Social Security benefits (gross)",
        "l6b" => "Social Security benefits (taxable amount)",
        "l7" => "Capital gain or (loss) (Schedule D)",
        "l7a" => "Capital gain or (loss)",
        _ => return None,
    })
}

fn ca_s1_line_desc(line: &str) -> Option<&'static str> {
    Some(match line {
        "l1" => "Taxable refunds, credits, or offsets of state and local income taxes",
        "l2a" => "Alimony received",
        "l3" => "Business income or (loss) (Schedule C)",
        "l4" => "Other gains or (losses) (Form 4797)",
        "l5" => "Rental real estate, royalties, partnerships, S corps, trusts (Schedule E)",
        "l6" => "Farm income or (loss) (Schedule F)",
        "l7" => "Unemployment compensation",
        "l8a" => "Net operating loss (NOL) deduction",
        "l8b" => "Gambling income",
        "l8c" => "Cancellation of debt income",
        "l8d" => "Foreign earned income exclusion (Form 2555)",
        "l8e" => "Income from Form 8853 (Archer MSA / LTC)",
        "l8f" => "Income from Form 8889 (HSA distributions / excess)",
        "l8g" => "Alaska Permanent Fund dividends",
        "l8h" => "Jury duty pay",
        "l8i" => "Prizes and awards",
        "l8j" => "Activity not engaged in for profit income",
        "l8k" => "Stock options income",
        "l8l" => "Income from rental of personal property",
        "l8m" => "Olympic and Paralympic medals and USOPC prize money",
        "l8n" => "Section 951(a) inclusion",
        "l8o" => "Section 951A(a) inclusion (GILTI)",
        "l8p" => "Section 461(l) excess business loss adjustment",
        "l8q" => "Taxable distributions from an ABLE account",
        "l8r" => "Scholarship and fellowship grants not on Form W-2",
        "l8s" => "Nontaxable amount of Medicaid waiver payments",
        "l8t" => "Pension or annuity from a nonqualified deferred compensation plan",
        "l8u" => "Wages earned while incarcerated",
        "l8v" => "Digital assets received as ordinary income",
        "l8z" => "Other income (not listed on lines 8a–8v)",
        "l9a" => "Total other income (Schedule 1 Line 9)",
        "l9b1" => "Other income — nontaxable / IRC Section adjustment 1",
        "l9b2" => "Other income — nontaxable / IRC Section adjustment 2",
        "l9b3" => "Other income — nontaxable / IRC Section adjustment 3",
        "l9b4" => "Other income — total adjustments (Line 9b4)",
        "l11" => "Educator expenses",
        "l12" => {
            "Certain business expenses of reservists, performing artists, and fee-basis officials"
        }
        "l13" => "Health savings account (HSA) deduction (Form 8889)",
        "l14" => "Moving expenses for Armed Forces members",
        "l15" => "Deductible part of self-employment tax",
        "l16" => "Self-employed SEP, SIMPLE, and qualified plans",
        "l17" => "Self-employed health insurance deduction",
        "l18" => "Penalty on early withdrawal of savings",
        "l19a" => "Alimony paid",
        "l20" => "IRA deduction",
        "l21" => "Student loan interest deduction",
        "l23" => "Archer MSA deduction",
        "l24a" => "Jury duty pay given to employer",
        "l24b" => "Deductible expenses related to rental of personal property",
        "l24c" => "Nontaxable amount of Olympic/Paralympic medals and USOPC prizes",
        "l24d" => "Reforestation amortization and expenses",
        "l24e" => "Repayment of supplemental unemployment benefits",
        "l24f" => "Contributions to Section 501(c)(18)(D) pension plans",
        "l24g" => "Contributions by chaplains to Section 403(b) plans",
        "l24h" => "Attorney fees and court costs for unlawful discrimination claims",
        "l24i" => "Attorney fees and court costs for IRS whistleblower awards",
        "l24j" => "Housing deduction from Form 2555",
        "l24k" => "Excess deductions of Section 67(e) expenses (Schedule K-1)",
        "l24z" => "Other adjustments to income",
        "l25" => "Total other adjustments (Lines 24a–24z)",
        _ => return None,
    })
}

fn ca_s2_line_desc(line: &str) -> Option<&'static str> {
    Some(match line {
        "l1" => "Medical and dental expenses (before AGI floor)",
        "l2" => "Federal adjusted gross income (from Form 1040 Line 11)",
        "l3" => "7.5% of federal adjusted gross income",
        "l4" => "Medical and dental expenses deduction (Line 1 minus Line 3)",
        "l5a" => "State and local income or general sales taxes",
        "l5b" => "State and local real estate taxes",
        "l5c" => "State and local personal property taxes",
        "l5d" => "Total state and local taxes (Lines 5a–5c, before SALT cap)",
        "l5e" => "State and local taxes (after federal SALT cap)",
        "l6" => "Other taxes paid",
        "l7" => "Total taxes you paid (CA Schedule CA Part II Line 7)",
        "l8" => "Home mortgage interest and points (Line 8)",
        "l8a" => "Home mortgage interest and points reported on Form 1098",
        "l8b" => "Home mortgage interest not reported on Form 1098",
        "l8c" => "Points not reported on Form 1098",
        "l8d" => "Mortgage insurance premiums",
        "l8e" => "Total home mortgage interest and points (Lines 8a–8d)",
        "l9" => "Investment interest (Form 4952 / FTB 3526)",
        "l10" => "Total interest you paid (CA Schedule CA Part II Line 10)",
        "l11" => "Gifts to charity by cash or check",
        "l12" => "Gifts to charity other than by cash or check",
        "l13" => "Carryover of charitable contributions from prior year",
        "l14" => "Total gifts to charity (Lines 11–13)",
        "l15" => "Casualty and theft losses (Form 4684)",
        "l16" => "Other itemized deductions (Schedule A Line 16)",
        "l19" => "Unreimbursed employee business expenses (CA itemized)",
        "l20" => "Tax preparation fees (CA itemized)",
        "l21" => "Other expenses — investment, safe deposit, etc. (CA itemized)",
        "l22" => "Total CA miscellaneous deductions subject to 2% floor",
        "l23" => "Federal adjusted gross income for 2% floor",
        "l27" => "Other adjustments to itemized deductions (CA Schedule CA Part II Line 27)",
        _ => return None,
    })
}

fn resolve_ca_schca(rest: &str, is_nr: bool) -> Option<String> {
    let form_tag = if is_nr {
        "CA Sch CA (540NR)"
    } else {
        "CA Sch CA (540)"
    };
    if let Some(p1) = rest.strip_prefix("p1.") {
        return match p1 {
            "l3.state_taxpayer" => Some(format!(
                "Prior-year state of domicile — taxpayer ({form_tag} Part I Line 3)"
            )),
            "l3.state_spouse" => Some(format!(
                "Prior-year state of domicile — spouse ({form_tag} Part I Line 3)"
            )),
            "l4.state_taxpayer" => Some(format!(
                "State where taxpayer lived during year ({form_tag} Part I Line 4)"
            )),
            "l4.state_spouse" => Some(format!(
                "State where spouse lived during year ({form_tag} Part I Line 4)"
            )),
            "l5.taxpayer" => Some(format!(
                "Owned/rented California residence — taxpayer ({form_tag} Part I Line 5)"
            )),
            "l5.spouse" => Some(format!(
                "Owned/rented California residence — spouse ({form_tag} Part I Line 5)"
            )),
            "l7.taxpayer" => Some(format!(
                "Married/RDP living in CA — taxpayer Yes ({form_tag} Part I Line 7)"
            )),
            "l7.taxpayer_no" => Some(format!(
                "Married/RDP living in CA — taxpayer No ({form_tag} Part I Line 7)"
            )),
            "l7.spouse" => Some(format!(
                "Married/RDP living in CA — spouse Yes ({form_tag} Part I Line 7)"
            )),
            "l7.spouse_no" => Some(format!(
                "Married/RDP living in CA — spouse No ({form_tag} Part I Line 7)"
            )),
            _ => None,
        };
    }
    if rest == "s2.l15.adjustment" {
        return Some(format!(
            "Casualty and theft loss CA adjustment ({form_tag} Part II Line 15)"
        ));
    }
    if let Some(s1) = rest.strip_prefix("s1.") {
        let (line, col) = s1.split_once('.').unwrap_or((s1, ""));
        let desc = ca_s1_line_desc(line)?;
        return if col.is_empty() {
            Some(format!("{desc} ({form_tag} Part I Sec B)"))
        } else {
            Some(format!("{desc} — {}", ca_col_label(col, is_nr)))
        };
    }
    if let Some(s2) = rest.strip_prefix("s2.") {
        let (line, col) = s2.split_once('.').unwrap_or((s2, ""));
        let desc = ca_s2_line_desc(line)?;
        return if col.is_empty() {
            Some(format!("{desc} ({form_tag} Part II)"))
        } else {
            Some(format!("{desc} — {}", ca_col_label(col, is_nr)))
        };
    }
    let (line, col) = rest.split_once('.').unwrap_or((rest, ""));
    let desc = ca_part1a_line_desc(line)?;
    if col.is_empty() {
        Some(format!("{desc} ({form_tag} Part I Sec A)"))
    } else {
        Some(format!("{desc} — {}", ca_col_label(col, is_nr)))
    }
}

fn resolve_ca_ftb3801(rest: &str) -> Option<String> {
    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() == 3 && parts[2] == "col_c" {
        let idx = parts[1].parse::<usize>().ok()? + 1;
        let part_desc = match parts[0] {
            "pt7" => "Allowed loss from prior/current year rental activity",
            "pt8" => "Unallowed loss carried forward to next year",
            _ => return None,
        };
        return Some(format!("Activity {idx}: {part_desc} (Col C, FTB 3801)"));
    }
    None
}

fn resolve_f8606(rest: &str) -> Option<String> {
    let (who, line) = rest.split_once('.')?;
    let owner = match who {
        "taxpayer" => "Taxpayer",
        "spouse" => "Spouse",
        _ => return None,
    };
    let desc = match line {
        "l2" => "Total basis in traditional IRAs from prior years (Form 8606 Line 2)",
        "l4" => "Contributions for current year made Jan 1–Apr 15 of next year (Line 4)",
        "l6" => "Value of all traditional, SEP, and SIMPLE IRAs at year-end (Line 6)",
        "l7" => "Total distributions from traditional, SEP, and SIMPLE IRAs (Line 7)",
        "l8" => "Net amount converted from traditional IRAs to Roth IRAs (Line 8)",
        "l16" => "Net amount converted to Roth IRAs (Part II Line 16)",
        "l19" => "Nonqualified Roth IRA distributions (Part III Line 19)",
        "l22" => "Basis in Roth IRA contributions (Part III Line 22)",
        "l24" => "Basis in Roth IRA conversions and rollovers (Part III Line 24)",
        _ => return None,
    };
    Some(format!("{owner}: {desc}"))
}

fn f1116_basket_label(basket: &str) -> Option<&'static str> {
    Some(match basket {
        "passive" => "Passive category",
        "general" => "General category",
        "branch" => "Foreign branch category",
        "section_951a" => "Section 951A (GILTI) category",
        _ => return None,
    })
}

fn resolve_f1116(rest: &str) -> Option<String> {
    match rest {
        "l25" => {
            return Some("Credit from passive/general/branch/other Form 1116 (Line 25)".into());
        }
        "l26" => return Some("Foreign branch category tax credit (Line 26)".into()),
        "l27" => return Some("General category tax credit (Line 27)".into()),
        "l28" => return Some("Passive category tax credit (Line 28)".into()),
        "amt.l25" => return Some("AMT Form 1116 Section 951A credit (Line 25)".into()),
        "amt.l26" => return Some("AMT Form 1116 foreign branch category credit (Line 26)".into()),
        "amt.l27" => return Some("AMT Form 1116 general category credit (Line 27)".into()),
        "amt.l28" => return Some("AMT Form 1116 passive category credit (Line 28)".into()),
        "amt.l34" => return Some("Total AMT foreign tax credit (Form 1116 AMT Line 34)".into()),
        "amt.total" => return Some("Total AMT foreign tax credit (all categories)".into()),
        _ => {}
    }
    let (prefix, remainder) = if let Some(amt) = rest.strip_prefix("amt.") {
        ("AMT ", amt)
    } else {
        ("", rest)
    };
    let (basket, field) = remainder.split_once('.')?;
    let basket_name = f1116_basket_label(basket)?;
    if let Some(country_rest) = field.strip_prefix("country.") {
        let (code, cfield) = country_rest.split_once('.')?;
        let cdesc = match cfield {
            "name" => "Foreign country or U.S. territory name",
            "gross_income" => "Gross income from foreign sources",
            "definitely_related_deductions" => "Definitely related deductions and losses",
            "tax_paid" => "Foreign taxes paid or accrued",
            _ => return None,
        };
        return Some(format!("{prefix}{basket_name} — Country {code}: {cdesc}"));
    }
    let fdesc = match field {
        "foreign_capital_gain_net" => "Net foreign-source capital gain or loss",
        "foreign_losses" => "Foreign-source losses from prior/current year",
        "foreign_qdcg_confirmed_zero" => {
            "Confirmed zero foreign qualified dividends and capital gains"
        }
        "foreign_qualified_dividends" => "Foreign-source qualified dividends",
        "gross_foreign_income" => "Total gross foreign-source income",
        "apportioned_other_interest" => "Apportioned other interest expense (Line 4b)",
        "interest_asset_ratio" => "Foreign-to-total assets ratio for interest apportionment",
        "other_deductions_3b" => "Other deductions not definitely related (Line 3b)",
        "tax_paid" => "Total foreign taxes paid or accrued",
        "tax_reductions" => "Reductions in foreign taxes (Part III Line 12)",
        "l1a_input" => "Gross foreign-source income override (Line 1a)",
        "l1b" => "Foreign-source compensation / excluded income (Line 1b)",
        "l2_input" => "Definitely related expenses override (Line 2)",
        "l3a_override" => "Pro rata share of itemized/standard deduction override (Line 3a)",
        "l3b_override" => "Other deductions not definitely related override (Line 3b)",
        "l3d" => "Gross income from all foreign sources (Line 3d)",
        "l4b_input" => "Other interest expense override (Line 4b)",
        "l5_input" => "Losses from foreign sources override (Line 5)",
        "l8_input" => "Net foreign-source income override (Line 8)",
        "l9" => "Total foreign taxes paid or accrued (Part III Line 9)",
        "l10_input" => "Carryback or carryover foreign taxes (Part III Line 10)",
        "l12_input" => "Reduction in foreign taxes override (Part III Line 12)",
        "l13" => "Foreign taxes available for credit (Part III Line 13)",
        "l13_input" => "Foreign taxes adjustment override (Part III Line 13)",
        "l15" => "Taxable income from foreign sources (Line 15)",
        "l16_input" => "Adjustments to foreign-source taxable income (Line 16)",
        _ => return None,
    };
    Some(format!("{prefix}{basket_name}: {fdesc}"))
}

fn f4562_line_desc(line: &str) -> Option<&'static str> {
    Some(match line {
        "l1" => "Maximum Section 179 dollar limit (Part I Line 1)",
        "l2" => "Total cost of Section 179 property placed in service (Line 2)",
        "l3" => "Section 179 threshold cost before phase-out (Line 3)",
        "l4" => "Reduction in Section 179 limitation (Line 4)",
        "l5" => "Adjusted Section 179 dollar limitation (Line 5)",
        "l6" => "Section 179 property elected cost (Line 6)",
        "l6.b" => "Section 179 property cost — business use (Line 6 col b)",
        "l6.c" => "Section 179 property elected deduction (Line 6 col c)",
        "l7" => "Listed property Section 179 deduction (from Part V Line 29)",
        "l8" => "Total elected cost of Section 179 property (Line 8)",
        "l9" => "Tentative Section 179 deduction (Line 9)",
        "l10" => "Carryover of disallowed Section 179 deduction from prior year (Line 10)",
        "l11" => "Business income limitation for Section 179 (Line 11)",
        "l12" => "Section 179 expense deduction allowed (Line 12)",
        "l13" => "Carryover of disallowed Section 179 deduction to next year (Line 13)",
        "l14" => "Special depreciation allowance (bonus depreciation, Line 14)",
        "l14a" => "Special depreciation allowance — 100% / qualified property (Line 14a)",
        "l14b" => "Special depreciation allowance — 80% / transition property (Line 14b)",
        "l14c" => "Special depreciation allowance — 60% / phase-down property (Line 14c)",
        "l14d" => "Special depreciation allowance — 40% / other tier property (Line 14d)",
        "l15" => "Property subject to Section 168(f)(1) election (Line 15)",
        "l16" => "Other depreciation including ACRS (Line 16)",
        "l17" => "MACRS deductions for assets placed in service in prior years (Line 17)",
        "l19a" => "MACRS 3-year property depreciation (GDS, Line 19a)",
        "l19a.c" => "MACRS 3-year property — basis for depreciation (Line 19a col c)",
        "l19a.g" => "MACRS 3-year property — depreciation deduction (Line 19a col g)",
        "l19b" => "MACRS 5-year property depreciation (GDS, Line 19b)",
        "l19b.c" => "MACRS 5-year property — basis for depreciation (Line 19b col c)",
        "l19b.g" => "MACRS 5-year property — depreciation deduction (Line 19b col g)",
        "l19c" => "MACRS 7-year property depreciation (GDS, Line 19c)",
        "l19c.c" => "MACRS 7-year property — basis for depreciation (Line 19c col c)",
        "l19c.g" => "MACRS 7-year property — depreciation deduction (Line 19c col g)",
        "l19d" => "MACRS 10-year property depreciation (GDS, Line 19d)",
        "l19d.c" => "MACRS 10-year property — basis for depreciation (Line 19d col c)",
        "l19d.g" => "MACRS 10-year property — depreciation deduction (Line 19d col g)",
        "l19e" => "MACRS 15-year property depreciation (GDS, Line 19e)",
        "l19e.c" => "MACRS 15-year property — basis for depreciation (Line 19e col c)",
        "l19e.g" => "MACRS 15-year property — depreciation deduction (Line 19e col g)",
        "l19f" => "MACRS 20-year property depreciation (GDS, Line 19f)",
        "l19f.c" => "MACRS 20-year property — basis for depreciation (Line 19f col c)",
        "l19f.g" => "MACRS 20-year property — depreciation deduction (Line 19f col g)",
        "l19g" => "MACRS 25-year property depreciation (GDS, Line 19g)",
        "l19g.c" => "MACRS 25-year property — basis for depreciation (Line 19g col c)",
        "l19g.g" => "MACRS 25-year property — depreciation deduction (Line 19g col g)",
        "l19h" => "Residential rental property — 27.5-year MACRS (GDS, Line 19h)",
        "l19h.c" => "Residential rental property (27.5-yr) — basis (Line 19h col c)",
        "l19h.g" => {
            "Residential rental property (27.5-yr) — depreciation deduction (Line 19h col g)"
        }
        "l19i" => "Nonresidential real property — 39-year MACRS (GDS, Line 19i)",
        "l19i.c" => "Nonresidential real property (39-yr) — basis (Line 19i col c)",
        "l19i.g" => {
            "Nonresidential real property (39-yr) — depreciation deduction (Line 19i col g)"
        }
        "l19j" => "MACRS Alternative / QIP property depreciation (Line 19j)",
        "l19j.c" => "MACRS Alternative / QIP property — basis (Line 19j col c)",
        "l19j.g" => "MACRS Alternative / QIP property — depreciation deduction (Line 19j col g)",
        "l19k" => "Qualified production property special depreciation (Line 19k)",
        "l20a" => "MACRS class life ADS depreciation (Line 20a)",
        "l20a.c" => "MACRS class life ADS — basis for depreciation (Line 20a col c)",
        "l20a.g" => "MACRS class life ADS — depreciation deduction (Line 20a col g)",
        "l20b" => "MACRS 12-year ADS depreciation (Line 20b)",
        "l20b.c" => "MACRS 12-year ADS — basis for depreciation (Line 20b col c)",
        "l20b.g" => "MACRS 12-year ADS — depreciation deduction (Line 20b col g)",
        "l20c" => "MACRS 30-year residential rental ADS depreciation (Line 20c)",
        "l20c.c" => "MACRS 30-year residential rental ADS — basis (Line 20c col c)",
        "l20c.g" => {
            "MACRS 30-year residential rental ADS — depreciation deduction (Line 20c col g)"
        }
        "l20d" => "MACRS 40-year nonresidential real ADS depreciation (Line 20d)",
        "l20d.c" => "MACRS 40-year nonresidential real ADS — basis (Line 20d col c)",
        "l20d.g" => {
            "MACRS 40-year nonresidential real ADS — depreciation deduction (Line 20d col g)"
        }
        "l20e" => "Other ADS property depreciation (Line 20e)",
        "l20e.c" => "Other ADS property — basis for depreciation (Line 20e col c)",
        "l20e.g" => "Other ADS property — depreciation deduction (Line 20e col g)",
        "l21" => "Listed property depreciation deduction (from Part V Line 28)",
        "l22" => "Total depreciation deduction (Form 4562 Line 22)",
        "l23a" => "Total Section 263A capitalized costs (Line 23a)",
        "l23b" => "Other capitalized depreciation / amortization (Line 23b)",
        "l25" => "Special depreciation allowance for listed property (Part V Line 25)",
        "l26" => "Listed property used more than 50% in business (Part V Line 26)",
        "l26.e" => "Listed property (>50% business use) — basis (Line 26 col e)",
        "l26.h" => "Listed property (>50% business use) — depreciation (Line 26 col h)",
        "l27" => "Listed property used 50% or less in business (Part V Line 27)",
        "l27.e" => "Listed property (≤50% business use) — basis (Line 27 col e)",
        "l27.h" => "Listed property (≤50% business use) — depreciation (Line 27 col h)",
        "l28" => "Total listed property depreciation deduction (Line 28)",
        "l29" => "Total listed property Section 179 deduction (Line 29)",
        "l42" => "Amortization of costs beginning during current year (Part VI Line 42)",
        "l42.f" => "Amortization deduction for current-year costs (Line 42 col f)",
        "l43" => "Amortization of costs from prior years (Part VI Line 43)",
        "l44" => "Total amortization deduction (Part VI Line 44)",
        _ => return None,
    })
}

fn resolve_f4562(rest: &str) -> Option<String> {
    if let Some(d) = rest.strip_prefix("direct.") {
        return Some(format!("Direct activity — {}", f4562_line_desc(d)?));
    }
    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() >= 3 {
        let prefix = match parts[0] {
            "biz" => "Business",
            "rental" => "Rental property",
            "schc" => "Schedule C",
            "sche" => "Schedule E",
            _ => return None,
        };
        let idx = parts[1].parse::<usize>().ok()? + 1;
        // Handle indexed sub-items like biz.0.l42.0.c, biz.0.l42.0.f, biz.0.l6.0.b, biz.0.l6.0.c
        if parts.len() == 5
            && let Ok(item_idx) = parts[3].parse::<usize>()
        {
            let item_num = item_idx + 1;
            let desc = match (parts[2], parts[4]) {
                ("l42", "c") => "Amortizable amount (Line 42 col c)",
                ("l42", "f") => "Amortization deduction (Line 42 col f)",
                ("l6", "b") => "Section 179 property cost (Line 6 col b)",
                ("l6", "c") => "Section 179 elected deduction (Line 6 col c)",
                _ => return None,
            };
            return Some(format!("{prefix} {idx}, item {item_num}: {desc}"));
        }
        let line = parts[2..].join(".");
        return Some(format!("{prefix} {idx}: {}", f4562_line_desc(&line)?));
    }
    None
}

fn f8283_item_field_desc(field: &str) -> Option<&'static str> {
    Some(match field {
        "acknowledgment" => "Written acknowledgment from donee organization",
        "acquisition_manner" => "How property was acquired by donor",
        "amount_claimed" => "Deduction amount claimed",
        "appraised_fmv" => "Appraised fair market value",
        "bargain_sale_received" => "Amount received in bargain sale (if any)",
        "basis" => "Donor's cost or adjusted basis",
        "category" => "Property category / type",
        "claimed_value" => "Claimed fair market value",
        "condition" => "Condition of donated property",
        "date_acquired" => "Date acquired by donor",
        "date_contributed" => "Date of contribution",
        "description" => "Description of donated property",
        "donee" => "Name and address of donee organization",
        "fmv" => "Fair market value",
        "fmv_method" => "Method used to determine fair market value",
        "good_used_condition" => "In good used condition or better",
        "has_acknowledgment" => "Has written acknowledgment from donee",
        "held_over_12_months" => "Held more than 12 months before donation",
        "is_clothing_or_household" => "Clothing or household item",
        "is_good_used_condition" => "Verified in good used condition or better",
        "is_publicly_traded_security" => "Publicly traded security",
        "is_tangible_personal_property" => "Tangible personal property",
        "is_vehicle" => "Qualified vehicle (auto, boat, or airplane)",
        "property_type" => "Type of donated property",
        "qcc_relevant_basis" => "Relevant basis for qualified conservation contribution",
        "reasonable_cause_attached" => "Reasonable cause statement attached",
        "similar_group_id" => "Group identifier for similar items of property",
        "vehicle_1098c_attached" => "Form 1098-C attached for vehicle donation",
        "vehicle_gross_proceeds_limited" => "Deduction limited to vehicle gross proceeds",
        "vin" => "Vehicle identification number (VIN)",
        _ => return None,
    })
}

fn resolve_f8283(rest: &str) -> Option<String> {
    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() == 4 && parts[0] == "a" && parts[1] == "l1" {
        let idx = parts[2].parse::<usize>().ok()? + 1;
        return Some(format!(
            "Section A item {idx}: {}",
            f8283_item_field_desc(parts[3])?
        ));
    }
    if parts.len() == 4 && parts[0] == "b" && parts[1] == "l3" {
        let idx = parts[2].parse::<usize>().ok()? + 1;
        return Some(format!(
            "Section B item {idx}: {}",
            f8283_item_field_desc(parts[3])?
        ));
    }
    match rest {
        "b.has_partial_interest" => {
            Some("Section B: Includes partial interest contribution".into())
        }
        "b.multiple_donees" => Some("Section B: Donated to multiple donee organizations".into()),
        "b.multiple_unrelated_items" => Some("Section B: Multiple unrelated items reported".into()),
        "b.required_input" => Some("Section B: Appraisal summary required indicator".into()),
        "b.vehicle_1098c_attached" => {
            Some("Section B: Form 1098-C attached for vehicle donation".into())
        }
        "b.vehicle_exception_applies" => {
            Some("Section B: Vehicle donation exception applies".into())
        }
        "b.l2.certified_historic_structure" => {
            Some("Section B Part I Line 2: Certified historic structure".into())
        }
        "b.l2.multiple_boxes" => {
            Some("Section B Part I Line 2: Multiple property type boxes checked".into())
        }
        "b.l2.nps_number" => {
            Some("Section B Part I Line 2: National Park Service (NPS) project number".into())
        }
        "b.l2.property_type" => Some("Section B Part I Line 2: Type of donated property".into()),
        "b.l4a" => Some(
            "Section B Part I Line 4a: Prior-year or current-year partial interest check".into(),
        ),
        "b.l4b.1" => {
            Some("Section B Part I Line 4b(1): Fair market value of prior contribution".into())
        }
        "b.l4b.2" => {
            Some("Section B Part I Line 4b(2): Deduction claimed for prior contribution".into())
        }
        "b.l4c.name" => Some("Section B Part I Line 4c: Prior donee organization name".into()),
        "b.l4c.address" => Some("Section B Part I Line 4c: Prior donee street address".into()),
        "b.l4c.city_state_zip" => {
            Some("Section B Part I Line 4c: Prior donee city, state, and ZIP".into())
        }
        "b.l4d" => {
            Some("Section B Part I Line 4d: Person having physical possession of property".into())
        }
        "b.l4e" => Some("Section B Part I Line 4e: Terms of any restriction or agreement".into()),
        "b.l4e.cont" => {
            Some("Section B Part I Line 4e: Continuation of restriction/agreement statement".into())
        }
        "b.l5a" => Some("Section B Part II Line 5a: Bargain sale or amount received".into()),
        "b.l5b" => Some("Section B Part II Line 5b: Qualified appraisal amount received".into()),
        "b.l5c" => {
            Some("Section B Part II Line 5c: Value of goods/services provided in exchange".into())
        }
        "b.p3.date_signed" => Some("Section B Part III: Taxpayer signature date".into()),
        "b.p3.donor_signed" => Some("Section B Part III: Taxpayer statement signed".into()),
        "b.p3.items_override" => {
            Some("Section B Part III: Override for items listed in Part I".into())
        }
        "b.p4.appraisal_attached" => Some("Section B Part IV: Qualified appraisal attached".into()),
        "b.p4.appraisal_received_on_time" => {
            Some("Section B Part IV: Appraisal received within required deadline".into())
        }
        "b.p4.appraiser_name" => Some("Section B Part IV: Appraiser name".into()),
        "b.p4.business_address" => Some("Section B Part IV: Appraiser business address".into()),
        "b.p4.city_state_zip" => Some("Section B Part IV: Appraiser city, state, and ZIP".into()),
        "b.p4.date_signed" => Some("Section B Part IV: Appraiser signature date".into()),
        "b.p4.fee_not_percentage" => {
            Some("Section B Part IV: Appraiser fee not based on appraised value percentage".into())
        }
        "b.p4.identifying_number" => {
            Some("Section B Part IV: Appraiser identifying number (TIN/EIN)".into())
        }
        "b.p4.multiple_appraisers" => {
            Some("Section B Part IV: Multiple appraisers involved".into())
        }
        "b.p4.signed" => Some("Section B Part IV: Appraiser declaration signed".into()),
        "b.p4.title" => Some("Section B Part IV: Appraiser title / credentials".into()),
        "b.p5.authorized_title" => Some("Section B Part V: Donee official title".into()),
        "b.p5.date_received" => Some("Section B Part V: Date property received by donee".into()),
        "b.p5.date_signed" => Some("Section B Part V: Donee acknowledgment signature date".into()),
        "b.p5.donee_address" => Some("Section B Part V: Donee street address".into()),
        "b.p5.donee_city_state_zip" => Some("Section B Part V: Donee city, state, and ZIP".into()),
        "b.p5.donee_ein" => {
            Some("Section B Part V: Donee employer identification number (EIN)".into())
        }
        "b.p5.donee_name" => Some("Section B Part V: Donee organization name".into()),
        "b.p5.impossible_explanation_attached" => {
            Some("Section B Part V: Explanation attached if donee signature impossible".into())
        }
        "b.p5.signed" => Some("Section B Part V: Donee acknowledgment signed".into()),
        "b.p5.unrelated_use" => {
            Some("Section B Part V: Property intended for unrelated use".into())
        }
        "b.p5.vehicle_1098c_attached" => {
            Some("Section B Part V: Form 1098-C attached for vehicle".into())
        }
        "b.p5.vehicle_exception_applies" => {
            Some("Section B Part V: Vehicle donation exception applies".into())
        }
        _ => None,
    }
}

fn resolve_f4797_sale(rest: &str) -> Option<String> {
    let (idx_s, field) = rest.split_once('.')?;
    let label_prefix = if idx_s == "*" {
        "Sale".to_string()
    } else {
        format!("Sale {}", idx_s.parse::<usize>().ok()? + 1)
    };
    let desc = match field {
        "additional_depreciation_1970_1975" => "Additional depreciation allowed (1970–1975)",
        "additional_depreciation_post1975" => "Additional depreciation allowed (after 1975)",
        "cost_basis" => "Cost or other basis plus improvements",
        "date_acquired" => "Date acquired",
        "date_sold" => "Date sold",
        "depreciation_allowed" => "Depreciation allowed or allowable since acquisition",
        "description" => "Description of property sold",
        "expense_of_sale" => "Expense of sale",
        "gross_sales_price" => "Gross sales price",
        "held_over_1_year" => "Held more than one year",
        "improvements" => "Capital improvements added to basis",
        "is_1099s_or_1099b" => "Reported on Form 1099-S or 1099-B",
        "is_casualty_or_theft" => "Casualty or theft disposition",
        "is_de_minimis_safe_harbor" => "De minimis safe harbor property",
        "is_home_business_part" => "Sale of business-use portion of home",
        "is_partial_macrs_disposition" => "Partial MACRS asset disposition election",
        "is_passive_activity_loss" => "Loss subject to passive activity limitations (Form 8582)",
        "is_qof_deferred" => "Gain deferred via Qualified Opportunity Fund",
        "is_qpp_change_in_use" => "Qualified production property change in use",
        "is_residential_rental" => "Residential rental property",
        "is_sec1244_or_1242_loss" => "Section 1244 or 1242 small business stock loss",
        "is_sec197_anti_churning" => "Section 197 anti-churning rules apply",
        "property_type" => "Type of business property",
        "sec1250_applicable_pct" => "Section 1250 applicable recapture percentage",
        "sec1250_pre1976_applicable_pct" => "Pre-1976 Section 1250 applicable recapture percentage",
        _ => return None,
    };
    Some(format!("{label_prefix}: {desc} (Form 4797)"))
}

fn resolve_rental_property(rest: &str) -> Option<String> {
    let (idx_s, field) = rest.split_once('.')?;
    let prop_num = idx_s.parse::<usize>().ok()? + 1;
    let desc = match field {
        "active_participation" => "Active participation in rental activity",
        "address.city" => "Property city",
        "address.state" => "Property state",
        "address.street" => "Property street address",
        "address.zip" => "Property ZIP code",
        "building_basis" => "Depreciable building cost basis (excluding land)",
        "depreciation_override" => "Manual depreciation expense override",
        "disposed_of_in_tax_year" => "Property sold or disposed of during tax year",
        "eligibility.full_calendar_years_without_disposition" => {
            "Full calendar years rented without mid-year disposition"
        }
        "eligibility.mandatory_foreign_ads_from_placement" => {
            "Foreign property subject to mandatory ADS from placement"
        }
        "eligibility.no_lease_based_minimum" => "No lease-based minimum recovery period applies",
        "eligibility.no_tax_exempt_bond_financing" => "Not financed with tax-exempt bonds",
        "eligibility.no_tax_exempt_use" => "Not tax-exempt use property",
        "eligibility.non_table_sl_from_placement" => {
            "Non-table straight-line depreciation from placement"
        }
        "eligibility.owned_residential_building" => "Taxpayer owns residential rental building",
        "eligibility.reconciled_allowed_or_allowable_history" => {
            "Prior allowed or allowable depreciation reconciled"
        }
        "eligibility.rental_only_from_placement" => {
            "Used solely for rental from placed-in-service date"
        }
        "eligibility.unchanged_separate_building_cost_basis" => {
            "Separate building cost basis unchanged since placement"
        }
        "fair_rental_days" => "Fair rental days during tax year",
        "is_foreign" => "Property located outside the United States",
        "l3" => "Rents received (Schedule E Line 3)",
        "l4" => "Royalties received (Schedule E Line 4)",
        "l5" => "Advertising expense (Schedule E Line 5)",
        "l6" => "Auto and travel expenses (Schedule E Line 6)",
        "l7" => "Cleaning and maintenance (Schedule E Line 7)",
        "l8" => "Commissions (Schedule E Line 8)",
        "l9" => "Insurance (Schedule E Line 9)",
        "l10" => "Legal and other professional fees (Schedule E Line 10)",
        "l11" => "Management fees (Schedule E Line 11)",
        "l12" => "Mortgage interest paid to banks (Schedule E Line 12)",
        "l13_user" => "Other interest — entered amount (Schedule E Line 13)",
        "l13a" => "Mortgage interest paid to banks — Form 1098 (Schedule E Line 13a)",
        "l13b" => "Other interest not on Form 1098 (Schedule E Line 13b)",
        "l14" => "Repairs (Schedule E Line 14)",
        "l15" => "Supplies (Schedule E Line 15)",
        "l16" => "Taxes (Schedule E Line 16)",
        "l17" => "Utilities (Schedule E Line 17)",
        "l18_user" => "Depreciation expense — entered amount (Schedule E Line 18)",
        "l19_user" => "Other expenses — entered amount (Schedule E Line 19)",
        "other_expenses" => "Other rental expenses (Schedule E Line 19)",
        "personal_use_days" => "Personal use days during tax year",
        "placed_in_service_month" => "Month placed in service (1–12)",
        "placed_in_service_year" => "Year placed in service",
        "prior_depreciation" => "Prior-year accumulated depreciation",
        "prior_unallowed_loss" => "Prior-year unallowed passive loss carryover",
        "property_type" => "Type of rental property (Schedule E Line 1b)",
        _ => return None,
    };
    Some(format!("Property {prop_num}: {desc}"))
}

fn resolve_ny_it201att(rest: &str) -> Option<String> {
    let (line_part, kind) = rest.split_once('.')?;
    let kind_desc = match kind {
        "amount" => "credit or tax amount",
        "code" => "3-digit credit or tax code",
        _ => return None,
    };
    let line_num = line_part.strip_prefix('l')?;
    let digits_end = line_num
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(line_num.len());
    let num = &line_num[..digits_end];
    let letter = &line_num[digits_end..];
    let section = match num {
        "6" => "Other nonrefundable credits (Part I)",
        "12" => "Other refundable credits (Part II)",
        "20" => "Other taxes and recaptures (Part III)",
        _ => return None,
    };
    Some(format!(
        "{section} — Entry {num}{letter}: {kind_desc} (NY Form IT-201-ATT)"
    ))
}
