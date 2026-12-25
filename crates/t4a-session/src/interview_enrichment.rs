//! Cross-form plain-English interview enrichment for `t4a-session`.
//!
//! Applied in `cached_session_interview` after federal/state rule registration so both
//! immutable TY2025 (`t4a-fed-2025`) and mutable TY2026 (`t4a-fed-2026`) returns present
//! human-readable labels and accurate `QuestionKind`s across Schedule E Rental Properties,
//! Form 8863 (Education), Form 8283 (Noncash Charitable Contributions), Dependent tiebreakers,
//! Car Loan Interest, Form 2210 Prior-Year Safe Harbor, Capital Loss Carryover, Schedule A
//! Taxes, and IRA elected deductions.

use std::sync::Arc;

use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};

/// Enriches non-Schedule-C interview questions in place without inventing new facts.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn enrich_other_form_questions(interview: &mut InterviewRegistry) {
    enrich_federal_form_questions(interview);
    enrich_state_form_questions(
        interview,
        &["ca".to_string(), "ny".to_string(), "il".to_string()],
    );
}

/// Enriches federal (US-only) non-Schedule-C interview questions so the enriched federal
/// registry can be cached once per tax year and reused across every state combination.
pub(crate) fn enrich_federal_form_questions(interview: &mut InterviewRegistry) {
    enrich_federal_rental_properties(interview);
    enrich_education_students(interview);
    enrich_form_8283(interview);
    enrich_dependent_tiebreakers(interview);
    enrich_car_loan_interest(interview);
    enrich_prior_year_and_capital_loss(interview);
    enrich_schedule_a_taxes_and_ira(interview);
    enrich_schedule_a_charity_and_medical(interview);
    enrich_ira_and_backdoor_questions(interview);
    enrich_hsa_family_allocation(interview);
    enrich_federal_plain_help(interview);
}

/// Enriches state-specific interview questions for the active `states`.
pub(crate) fn enrich_state_form_questions(interview: &mut InterviewRegistry, states: &[String]) {
    if states.iter().any(|s| s == "ca") {
        enrich_california_rental_properties(interview);
        enrich_california_questions(interview);
    }
    if states.iter().any(|s| s == "ny" || s == "il") {
        enrich_ny_and_il_plain_help(interview);
    }
    enrich_state_required_questions(interview);
}

fn spouse_visible_condition(g: &t4a_graph::Graph) -> bool {
    matches!(
        g.get_value("us.filing_status").as_str(),
        Some("mfj" | "mfs")
    ) || (!matches!(g.get_value("us.filing_status").as_str(), Some("single"))
        && g.get_value("us.taxpayer.marital_status_dec31").as_str() == Some("married"))
}

fn patch_ira_question(
    interview: &mut InterviewRegistry,
    fact: &str,
    person: &str,
    order: u32,
    label: &str,
    help: &str,
) {
    if let Some(q) = interview.get_question_mut(fact) {
        q.stage = Some("deductions".to_string());
        q.topic = Some("retirement_contrib".to_string());
        q.advanced = false;
        q.order = order;
        q.label = label.to_string();
        q.help = Some(help.to_string());
        if person == "spouse" {
            q.condition = Some(Arc::new(spouse_visible_condition));
        }
    }
}

fn enrich_ira_and_backdoor_questions(interview: &mut InterviewRegistry) {
    for (person, base) in [("taxpayer", 470), ("spouse", 490)] {
        let is_spouse = person == "spouse";
        let owner = if is_spouse { "Spouse's" } else { "Your" };
        let who_sub = if is_spouse { "your spouse" } else { "you" };

        patch_ira_question(
            interview,
            &format!("us.ira_contributions.{person}"),
            person,
            base,
            &format!("{owner} Traditional IRA contributions"),
            &format!(
                "Enter total contributions {who_sub} made to Traditional IRAs for this tax year — including nondeductible contributions intended for a Backdoor Roth IRA. Do NOT include workplace 401(k)/403(b) contributions or Mega Backdoor Roth rollovers from a W-2.\nExample: Enter $7,000 ($8,000 if age 50+) for a full 2025 Backdoor Roth IRA contribution."
            ),
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.prior_basis"),
            person,
            base + 2,
            &format!("{owner} prior-year Traditional IRA basis (Form 8606 Line 2)"),
            "Enter the total nondeductible basis carried forward from Line 14 of last year's Form 8606. Enter $0.00 if you had no prior nondeductible Traditional IRA contributions.\nExample: Enter $0.00 for a first-time Backdoor Roth IRA or if last year's full contribution was converted with no remaining basis.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.year_end_value"),
            person,
            base + 4,
            &format!(
                "{owner} Dec 31 total balance of all Traditional, SEP & SIMPLE IRAs (Form 8606 Line 6)"
            ),
            "Add up the December 31 fair market value of ALL Traditional, Rollover, SEP, and SIMPLE IRAs owned by this person (excluding Roth IRAs and 401(k)s). The IRS pro-rata rule uses this balance to determine how much of a Roth conversion is tax-free.\nExample: Enter $0.00 if you converted the entire Traditional IRA to a Roth IRA and had no other pre-tax IRA balance on Dec 31.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.roth_contributions"),
            person,
            base + 6,
            &format!(
                "{owner} direct Roth IRA contributions (do not include Backdoor Roth conversions)"
            ),
            "Enter only direct contributions into a Roth IRA. Do NOT enter amounts you converted from a Traditional IRA (Backdoor Roth) or rolled over from a 401(k) (Mega Backdoor Roth) — those belong on Form 1099-R.\nExample: Leave blank ($0.00) if you contributed to a Traditional IRA and converted it to a Roth IRA.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.contributions_in_2026"),
            person,
            base + 8,
            &format!(
                "{owner} nondeductible Traditional IRA contributions made in Jan–Apr 2026 (Form 8606 Line 4)"
            ),
            "Only fill this in if you made a 2025 nondeductible Traditional IRA contribution between Jan 1 and Apr 15, 2026 (after Dec 31, 2025). Otherwise leave blank ($0.00).\nExample: Enter $7,000 if you funded your 2025 Backdoor Roth in February 2026.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.elected_deduction"),
            person,
            base + 10,
            &format!("{owner} elected deductible Traditional IRA contribution (optional)"),
            "Leave blank to deduct the maximum eligible amount (high-income filers with a workplace plan automatically get $0), or enter a lower amount (like $0) if electing to treat part as nondeductible (Form 8606).\nExample: Leave blank for a standard Backdoor Roth when covered by a 401(k) above the MAGI limit.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.compensation"),
            person,
            base + 12,
            &format!("{owner} individual earned income for IRA limit (optional)"),
            "Only needed for Married Filing Jointly returns when combined household earned income is under $16,000 (so each spouse's IRA cap can be allocated accurately). High-income filers can leave this blank.\nExample: Leave blank if your W-2 wages exceed $16,000.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.roth_distributions"),
            person,
            base + 14,
            &format!("{owner} nonqualified Roth IRA withdrawals (Form 8606 Line 19)"),
            "Enter nonqualified cash withdrawals taken directly out of a Roth IRA (do NOT enter contributions or conversions into a Roth IRA).\nExample: Leave blank ($0.00) if you only contributed to or converted into a Roth IRA.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.roth_qualified_distributions"),
            person,
            base + 15,
            &format!("{owner} qualified tax-free Roth IRA withdrawals"),
            "Enter qualified tax-free distributions from a Roth IRA (typically after age 59½ and meeting the 5-year rule).\nExample: Leave blank ($0.00) if you did not withdraw money from a Roth IRA.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.roth_is_age_59_half"),
            person,
            base + 16,
            if is_spouse {
                "Was your spouse age 59½ or older when taking Roth IRA withdrawals?"
            } else {
                "Were you age 59½ or older when taking Roth IRA withdrawals?"
            },
            "Required only if you took nonqualified Roth IRA withdrawals (Form 8606 Part III). Skip if you only made contributions or conversions.\nExample: Leave unanswered if you had no Roth IRA withdrawals.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.roth_history_confirmed"),
            person,
            base + 17,
            if is_spouse {
                "Does your spouse have complete Roth IRA contribution & conversion basis records?"
            } else {
                "Do you have complete Roth IRA contribution & conversion basis records?"
            },
            "Confirm you have prior contribution and conversion history to apply IRS Form 8606 Part III ordering rules for Roth withdrawals.\nExample: Leave unanswered if you had no Roth IRA withdrawals.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.roth_full_liquidation_confirmed"),
            person,
            base + 18,
            if is_spouse {
                "Did this withdrawal close all of your spouse's Roth IRAs (full liquidation)?"
            } else {
                "Did this withdrawal close all of your Roth IRAs (full liquidation)?"
            },
            "Only relevant if you had a prior-year Roth IRA excess contribution on Form 5329 and completely emptied all Roth IRAs.\nExample: Leave unanswered if you did not liquidate all Roth IRAs.",
        );
        patch_ira_question(
            interview,
            &format!("us.ira.{person}.roth_year_end_value"),
            person,
            base + 19,
            &format!(
                "{owner} Dec 31 Roth IRA total balance (only for Form 5329 excess-contribution excise)"
            ),
            "Used only when calculating Form 5329 Part IV excess Roth contribution penalties (not needed for Form 8606 Backdoor Roth conversions).\nExample: Leave blank ($0.00) unless Form 5329 requests your year-end Roth balance.",
        );
    }
}

fn is_state_residency_fact(fact: &str) -> bool {
    let Some((prefix, rest)) = fact.split_once('.') else {
        return false;
    };
    prefix.len() == 2
        && prefix.bytes().all(|b| b.is_ascii_lowercase())
        && prefix != "us"
        && matches!(rest, "residency" | "residency.status")
}

fn enrich_state_required_questions(interview: &mut InterviewRegistry) {
    for q in interview.questions_mut() {
        if is_state_residency_fact(&q.fact) {
            q.required = true;
        }
    }
}

fn patch_help_and_optional_label(
    interview: &mut InterviewRegistry,
    fact: &str,
    label: Option<&str>,
    help: &str,
) {
    if let Some(q) = interview.get_question_mut(fact) {
        if let Some(lbl) = label {
            q.label = lbl.to_string();
        }
        q.help = Some(help.to_string());
    }
}

fn patch_question(
    interview: &mut InterviewRegistry,
    fact: &str,
    kind: Option<QuestionKind>,
    label: &str,
    help: Option<&str>,
) {
    if let Some(q) = interview.get_question_mut(fact) {
        if let Some(k) = kind {
            q.kind = k;
        }
        q.label = label.to_string();
        if let Some(h) = help {
            q.help = Some(h.to_string());
        }
    }
}

fn strip_rental_property_prefix(label: &str, lettr: &str) -> String {
    let upper = format!("Rental property {lettr}");
    let title = format!("Rental Property {lettr}");
    for prefix_base in [&upper, &title] {
        if let Some(rest) = label.strip_prefix(&format!("{prefix_base}: ")) {
            return rest.to_string();
        }
        if let Some(rest) = label.strip_prefix(&format!("{prefix_base} ADS eligibility: ")) {
            return format!("ADS eligibility: {rest}");
        }
        if let Some(rest) = label.strip_prefix(&format!("{prefix_base} line "))
            && let Some((line, desc)) = rest.split_once(": ")
        {
            return format!("{desc} (Line {line})");
        }
    }
    label.to_string()
}

fn enrich_federal_rental_properties(interview: &mut InterviewRegistry) {
    if let Some(group) = interview.get_group_mut("us.rental.property") {
        group.help =
            "Add each U.S. or foreign residential rental property you report on Schedule E, Part I (up to 3 properties: A, B, and C). For foreign rentals outside the United States, convert all rent, expenses, and building cost basis to U.S. dollars (USD). Removing a property deletes both its federal and California rental entries and shifts later properties up.\nExample: Add Property A for a rented house in Austin, TX and Property B for a rented apartment in Seoul, South Korea (reporting all won amounts converted to USD)."
                .to_string();
    }

    let rental_limit = interview
        .groups()
        .iter()
        .find(|g| g.kind == "us.rental.property")
        .map_or(3, |g| g.max);
    let prop_letters = ["A", "B", "C"];

    for (p, &lettr) in prop_letters.iter().enumerate().take(rental_limit) {
        let us_prefix = format!("us.rental.property.{p}.");
        for q in interview.questions_mut() {
            if q.fact.starts_with(&us_prefix) {
                q.label = strip_rental_property_prefix(&q.label, lettr);
            }
        }
    }

    for p in 0..rental_limit {
        let pr = format!("us.rental.property.{p}");

        patch_help_and_optional_label(
            interview,
            &format!("{pr}.is_foreign"),
            Some("Where is this rental property located?"),
            "Choose whether this rental building is inside the United States (including D.C.) or in a foreign country. U.S. residential rentals use 27.5-year GDS depreciation, while foreign residential rentals outside the U.S. must use 30-year straight-line ADS depreciation under IRC § 168(g). Convert all foreign rent, expenses, and building basis into U.S. dollars (USD).\nExample: Choose \"In the U.S.\" for a condo in San Jose, CA, or \"Foreign country (outside the U.S.)\" for an apartment in Seoul, South Korea or London, UK.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.address.street"),
            None,
            "Enter the street address of the rental property (not your home address unless you rent out part of the same building).\nExample: 742 Oakwood Ave, Apt 2B (or 100 Jongno-gu for a foreign property).",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.address.city"),
            None,
            "Enter the city or town where the rental property is physically located.\nExample: Austin (for a U.S. rental) or Seoul (for a foreign rental).",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.address.state"),
            None,
            "For a U.S. rental, enter the 2-letter state code. For a foreign rental, enter the province, region, or country name.\nExample: CA or TX for U.S. rentals; South Korea or Ontario, Canada for foreign rentals.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.address.zip"),
            None,
            "Enter the 5-digit U.S. ZIP code or the foreign postal code for this property.\nExample: 95113 (U.S.) or 03154 (South Korea).",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.property_type"),
            None,
            "Choose the IRS Schedule E Line 1b category that best describes this rental property. Codes 1 (Single-Family Residence) and 2 (Multi-Family Residence such as a duplex, triplex, or apartment building) are fully supported. Types 3–8 (short-term vacation rentals, commercial buildings, bare land, royalties, or self-rentals) are flagged as unsupported in the current release.\nExample: Choose Single-Family Residence (1) for a detached house or single condo unit; choose Multi-Family Residence (2) for a duplex or 4-plex you rent out.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.fair_rental_days"),
            None,
            "How many days during the tax year the property was rented at fair market rent — or actively advertised and ready to rent at market rates — excluding days used by you or family below market rent. Choose \"Full year\" if it was available as a rental all year, including brief normal gaps between tenants.\nExample: Choose Full year (365 days) for a home rented continuously all year (even with a 2-week gap between leases). Choose Part of year and enter 184 if you bought and started renting it on July 1.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.personal_use_days"),
            None,
            "Days during the tax year that you, a co-owner, or family members stayed at the property for personal use, or anyone paid less than fair market rent (IRC § 280A). Days spent working full-time on repairs and maintenance do NOT count as personal use. Mixed personal/rental properties are currently unsupported, so dedicated investment rentals should choose \"None (0 days)\".\nExample: Choose None (0 days) if tenants occupied the home all year and you never stayed there. Enter 14 if you used a cabin for a 2-week family vacation.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.qjv"),
            None,
            "Qualified Joint Venture (QJV) is an optional election for married couples filing jointly who co-own an unincorporated rental business and BOTH materially participate in running it (rare for ordinary landlords). Most married couples owning a rental home choose \"No\" and report it together on Schedule E.\nExample: Choose \"No\" for a typical rental house managed as a passive investment. Only choose \"Yes\" if you and your spouse both actively run the rental as a business and split it on two Schedule E filings.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.active_participation"),
            None,
            "You actively participate if you (and/or your spouse) own at least 10% of the property and make significant management decisions — even if a property manager handles day-to-day calls. Answering \"Yes\" unlocks the special allowance to deduct up to $25,000 of passive rental losses against ordinary income (phasing out between $100,000 and $150,000 MAGI; $50,000–$75,000 if MFS lived apart).\nExample: Choose \"Yes\" if you approve tenants, set the monthly rent, and authorize repairs over $500 — even while hiring a local management company.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.l3"),
            Some("Rents received (Line 3)"),
            "Total gross rent received during the tax year BEFORE subtracting property management fees, repairs, or mortgage payments. Include advance rent, lease-break fees, forfeited security deposits, and bills a tenant paid on your behalf. Do NOT include refundable security deposits you expect to return. For foreign rentals, convert to USD.\nExample: If tenants paid $2,200/month for 12 months, enter $26,400 — even if your property manager deducted $220/month and deposited only $1,980/month into your bank account.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.l4"),
            Some("Royalties received (Line 4)"),
            "Gross royalty income from oil, gas, mineral rights, copyrights, or patents (usually reported in Form 1099-MISC Box 2). Leave blank ($0) for ordinary residential rental houses or apartments. Royalty income is currently flagged as unsupported.\nExample: Leave blank for a single-family home or condo rental. Only enter an amount if you received oil, gas, or patent royalty statements.",
        );

        let expense_help: &[(&str, Option<&str>, &str)] = &[
            (
                "l5",
                Some("Advertising (Line 5)"),
                "Costs to market the property and find tenants, such as online listing fees, classified ads, yard signs, and photography.\nExample: $250 paid for Zillow/Apartments.com listing fees and a professional photo shoot.",
            ),
            (
                "l6",
                Some("Auto and travel (Line 6)"),
                "Ordinary and necessary vehicle or travel expenses to inspect, manage, or repair the rental (mileage at the IRS standard rate or actual auto costs, plus flights/hotels when the trip is primarily for the rental). Do not include commuting from home for routine visits that are mostly personal.\nExample: 400 miles driven round-trip to inspect the rental and oversee a plumber, plus $40 in parking/tolls (or $650 airfare for an annual trip to inspect a foreign rental property).",
            ),
            (
                "l7",
                Some("Cleaning and maintenance (Line 7)"),
                "Recurring upkeep to keep the property clean and habitable, such as turnover cleaning between tenants, carpet shampooing, lawn mowing, snow removal, pest control, and pool service.\nExample: $350 move-out deep clean, $150/month lawn care ($1,800/yr), and $240 for quarterly pest control = $2,390.",
            ),
            (
                "l8",
                Some("Commissions (Line 8)"),
                "One-time finder or leasing commissions paid to real estate agents or brokers to locate and sign tenants (do not duplicate ongoing monthly management fees reported on Line 11).\nExample: $2,000 (one month's rent) paid to a leasing agent for finding and screening a new tenant.",
            ),
            (
                "l9",
                Some("Insurance (Line 9)"),
                "Premiums paid during the tax year for landlord hazard, fire, flood, earthquake, theft, or umbrella liability insurance covering the rental property. Do not include homeowners insurance for your own residence.\nExample: $1,450 annual landlord policy covering the building and $1M liability.",
            ),
            (
                "l10",
                Some("Legal and other professional fees (Line 10)"),
                "Fees paid to attorneys, CPAs, or tax preparers specifically for this rental — such as lease drafting, eviction legal work, or the rental portion of your tax preparation bill.\nExample: $400 to a real estate attorney to review a lease renewal plus $250 for Schedule E tax prep = $650.",
            ),
            (
                "l11",
                Some("Management fees (Line 11)"),
                "Ongoing fees paid to a property management company to collect rent, coordinate repairs, and communicate with tenants. Remember to enter the GROSS rent before management fees on Line 3.\nExample: If your manager charges 8% of $24,000 annual rent, enter $1,920 here (and $24,000 on Line 3).",
            ),
            (
                "l12",
                Some("Mortgage interest paid to banks (Line 12)"),
                "Interest paid to banks or lenders on a mortgage for this rental property (typically from Form 1098, Box 1). Include only the interest portion — NOT principal, escrow, or taxes. For foreign mortgages without a Form 1098, enter the interest converted to USD.\nExample: Form 1098 Box 1 shows $11,200 of mortgage interest on your rental loan — enter $11,200.",
            ),
            (
                "l13",
                Some("Other interest (Line 13)"),
                "Other deductible interest tied to the rental that was not paid on a bank mortgage reported on Line 12 — such as interest on a private/seller-financed loan or a credit card balance used strictly for rental repairs.\nExample: $600 interest paid on a private loan used to finance a new rental HVAC unit.",
            ),
            (
                "l13a",
                Some("Passenger vehicle loan interest (Line 13a)"),
                "Interest on a qualifying passenger vehicle loan allocable to the rental activity (leave blank unless you use a financed vehicle for rental management and qualify under the passenger vehicle loan rules).\nExample: $0 if you have no qualifying passenger vehicle loan interest tied to this rental.",
            ),
            (
                "l13b",
                Some("Other non-mortgage interest (Line 13b)"),
                "Other non-mortgage, non-vehicle interest paid strictly for the rental activity (such as seller-financed loans, HELOC proceeds traced directly to rental repairs, or credit card interest for rental expenses).\nExample: $450 in HELOC interest where the borrowed funds paid for repainting the rental.",
            ),
            (
                "l13_user",
                Some("Other interest (Line 13)"),
                "Other deductible interest tied to the rental that was not paid on a bank mortgage reported on Line 12 — such as interest on a private/seller-financed loan or a credit card balance used strictly for rental repairs.\nExample: $600 interest paid on a private loan used to finance a new rental HVAC unit.",
            ),
            (
                "l14",
                Some("Repairs (Line 14)"),
                "Routine fixes that keep the property in normal working condition without adding major value or extending its useful life. Major capital improvements (new roof, full kitchen remodel, room addition) are NOT deducted here — they are depreciated over time.\nExample: Deductible repairs: fixing a leaky faucet ($220), patching drywall and repainting ($800), repairing a broken garage spring ($310). Do NOT enter a $18,000 full roof replacement here.",
            ),
            (
                "l15",
                Some("Supplies (Line 15)"),
                "Consumable materials and small tools purchased for the rental property, such as lightbulbs, furnace filters, smoke-detector batteries, cleaning supplies, paint touch-up kits, and spare keys.\nExample: $185 spent at a hardware store for HVAC filters, LED bulbs, caulk, and door locks.",
            ),
            (
                "l16",
                Some("Taxes (Line 16)"),
                "Property taxes, real estate taxes, and state/local rental licensing or occupancy taxes paid specifically on this rental property (including foreign property taxes converted to USD). Do NOT include property taxes for your primary residence.\nExample: $4,800 county property tax bill on the rental house (or $1,100 in Korean property tax converted to USD for a Seoul rental).",
            ),
            (
                "l17",
                Some("Utilities (Line 17)"),
                "Utilities paid by YOU (the landlord) for the rental property — such as water, sewer, trash, electricity, gas, or internet — including bills paid while the property was vacant between tenants. Do not enter bills paid directly by your tenant.\nExample: $1,200/year for landlord-paid water, sewer, and trash pickup, plus $180 electricity during a vacancy = $1,380.",
            ),
            (
                "l18_user",
                Some("Domestic depreciation deduction (27.5-yr GDS, Line 18)"),
                "Annual depreciation deduction for the rental building (never include land value). U.S. residential rentals generally depreciate straight-line over 27.5 years (GDS); foreign residential rentals outside the U.S. MUST use 30 years (ADS). Leave blank if you enter Building Cost Basis and Placed-in-Service Date so we calculate Line 18 automatically.\nExample: A $275,000 U.S. rental building (excluding land) deducts $10,000/yr ($275,000 ÷ 27.5). A $300,000 foreign rental building deducts $10,000/yr ($300,000 ÷ 30).",
            ),
            (
                "l19",
                Some("Other rental expenses (Line 19)"),
                "Total of any other ordinary and necessary rental expenses that don't fit Lines 5–18 (such as HOA/condo association dues, bank fees for a dedicated rental account, landlord registration fees, or Form 4562 amortization).\nExample: $3,600/year in condo HOA dues ($300/month) + $75 annual city landlord registration fee = $3,675.",
            ),
            (
                "l19_user",
                Some("Other rental expenses (Line 19)"),
                "Ordinary and necessary rental expenses that don't fit Lines 5–18 — such as HOA/condo dues, landlord registration fees, bank fees for a dedicated rental account, or tenant background-check fees paid by you.\nExample: $3,600/year in condo HOA dues ($300/month) plus $45 in rental account bank fees = $3,645.",
            ),
            (
                "other_expenses",
                Some("Additional other rental expenses"),
                "Additional miscellaneous rental expenses to add on top of Line 19 (for example, condo assessments or foreign currency transfer fees tied strictly to collecting rent or paying rental bills).\nExample: $120 in international wire fees paid to transfer foreign rent proceeds to your U.S. account.",
            ),
        ];

        for &(suffix, label, help) in expense_help {
            patch_help_and_optional_label(interview, &format!("{pr}.{suffix}"), label, help);
        }

        // Depreciation, basis, prior losses, and ADS eligibility checks
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.building_basis"),
            None,
            "Original cost of the rental BUILDING ONLY — exclude the value of the land, because land cannot be depreciated. Add capital improvements placed in service with the building. For foreign properties, convert the purchase cost to USD using the exchange rate on the acquisition date.\nExample: If you bought a rental house for $400,000 and the land was assessed at $100,000 (25%), your depreciable building basis is $300,000.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.prior_depreciation"),
            None,
            "Total depreciation you previously deducted (or were legally allowed to deduct) on this building through the end of last tax year. Enter $0 if this is your very first year renting the property.\nExample: If you claimed $10,000/year for 4 prior years on a foreign building, enter $40,000.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.placed_in_service_year"),
            None,
            "The 4-digit calendar year the property was first ready and available to rent (even if a tenant moved in a few weeks later). Used with the month below to calculate straight-line depreciation automatically.\nExample: Enter 2020 if you bought the house and listed it for rent in May 2020.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.placed_in_service_month"),
            None,
            "The month the property was first ready and available to rent. IRS mid-month convention gives half a month of depreciation in the first month.\nExample: Choose May if tenants could move in starting May 1 (or May 20).",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.depreciation_override"),
            None,
            "Optional manual amount that completely replaces the calculated Line 18 depreciation deduction (use only if you maintain a separate depreciation schedule with a CPA, such as mid-year improvements or special cost segregation). Leave blank to use automatic calculation or manual Line 18.\nExample: Leave blank for standard rentals, or enter $11,420 if your prior CPA schedule gives an exact figure combining the building and a new roof.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.prior_unallowed_loss"),
            None,
            "Suspended passive rental losses carried forward from last year's Form 8582 (Part VII, Column c) because your income exceeded the $100,000–$150,000 special allowance limit. Leave blank ($0) if you had no suspended loss.\nExample: If last year's Form 8582 showed $6,500 of unallowed loss carried forward for this property, enter $6,500.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.commercial_or_nonresidential"),
            None,
            "Choose \"Yes\" only if this building is commercial or nonresidential property (such as a storefront, office, or warehouse). Commercial real estate uses a 39-year GDS / 40-year ADS recovery period and is currently unsupported.\nExample: Choose \"No\" for a house, condo, townhouse, or apartment building rented to tenants.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{pr}.disposed_of_in_tax_year"),
            None,
            "Choose \"Yes\" if you sold, gifted, exchanged, or permanently converted this rental property out of service during the tax year. Property sales require Form 4797 depreciation recapture, which is currently unsupported here.\nExample: Choose \"No\" if you still owned and rented the property at the end of the year.",
        );

        let ads_checks: &[(&str, &str)] = &[
            (
                "owned_residential_building",
                "Confirm you own this residential rental building (not merely subleasing a unit you rent from someone else). Leave blank or choose Yes for standard owned rental properties.\nExample: Yes if your name (or your spouse's) is on the deed to the house or apartment.",
            ),
            (
                "rental_only_from_placement",
                "Confirm the building was used strictly as a rental since it was placed in service (not converted from a personal residence partway through). Leave blank or choose Yes for dedicated rentals.\nExample: Yes if you never lived in the apartment after acquiring it as a rental.",
            ),
            (
                "mandatory_foreign_ads_from_placement",
                "Confirm mandatory 30-year straight-line ADS (IRC § 168(g)) has been used since placement because the building is outside the United States. Leave blank or choose Yes for standard post-2017 foreign residential rentals.\nExample: Yes if a Seoul condo was placed in service in 2020 and depreciated over 30 years each year.",
            ),
            (
                "no_tax_exempt_use",
                "Confirm the property is not leased to a government or tax-exempt organization (which can trigger special tax-exempt use depreciation rules). Leave blank or choose Yes for normal residential tenants.\nExample: Yes if you rent to ordinary individuals or families.",
            ),
            (
                "no_tax_exempt_bond_financing",
                "Confirm the building was not financed with U.S. tax-exempt state or local government bonds. Leave blank or choose Yes for standard mortgages or cash purchases.\nExample: Yes if you bought with cash or an ordinary bank mortgage.",
            ),
            (
                "no_lease_based_minimum",
                "Confirm depreciation is not subject to a special lease-term minimum rule for tax-exempt-use leases. Leave blank or choose Yes for normal residential leases.\nExample: Yes for standard 1- or 2-year residential tenant leases.",
            ),
            (
                "unchanged_separate_building_cost_basis",
                "Confirm the building cost basis has not changed since placement (no later capital additions, casualties, or partial sales requiring separate asset rows). Leave blank or choose Yes if basis is unchanged.\nExample: Yes if you only performed routine repairs since purchase.",
            ),
            (
                "full_calendar_years_without_disposition",
                "Confirm prior years were full calendar tax years without a sale, casualty loss, or mid-year conversion. Leave blank or choose Yes for ordinary ongoing calendar-year rentals.\nExample: Yes if you file Jan–Dec returns and still own the rental.",
            ),
            (
                "non_table_sl_from_placement",
                "Confirm straight-line depreciation was computed directly (basis ÷ 30 years) rather than switching from an IRS percentage table mid-stream. Leave blank or choose Yes for standard straight-line ADS.\nExample: Yes if prior depreciation equals $300,000 ÷ 30 = $10,000 per full year.",
            ),
            (
                "reconciled_allowed_or_allowable_history",
                "Confirm the prior depreciation amount you entered matches the total depreciation allowed or allowable on your past returns through last year. Leave blank or choose Yes once verified.\nExample: Yes after checking your prior-year Form 4562 / Schedule E depreciation summary.",
            ),
        ];
        for &(elig, help) in ads_checks {
            patch_help_and_optional_label(
                interview,
                &format!("{pr}.eligibility.{elig}"),
                None,
                help,
            );
        }
    }

    // Form-level Schedule E / Form 8582 / CA FTB 3801 questions
    patch_help_and_optional_label(
        interview,
        "us.rental.real_estate_professional",
        None,
        "Choose \"Yes\" only if you meet both strict IRC § 469(c)(7) tests: more than half of your personal services and over 750 hours during the year in real property trades or businesses (and materially participated). Real estate professional treatment is currently unsupported.\nExample: Choose \"No\" if you have a full-time non-real-estate job and own 1–3 rental properties on the side.",
    );
    patch_help_and_optional_label(
        interview,
        "us.sche.line_a_1099_required",
        None,
        "Schedule E Question A asks whether you made payments in the tax year that legally require you to issue Form(s) 1099 (such as paying an unincorporated contractor or plumber $600 or more in cash/check for your rental trade or business). Most landlords paying via credit card or hiring incorporated companies do not trigger Form 1099-NEC.\nExample: Choose \"Yes\" if you paid a sole-proprietor handyman $1,200 by check for repairs.",
    );
    patch_help_and_optional_label(
        interview,
        "us.sche.line_b_1099_filed",
        None,
        "If you answered \"Yes\" to Schedule E Question A, confirm whether you have already filed (or will file) all required Forms 1099 with the IRS and the payees.\nExample: Choose \"Yes\" after e-filing or mailing Form 1099-NEC to your contractor by the January deadline.",
    );
    if let Some(q) = interview.get_question_mut("us.sche.line_b_1099_filed") {
        q.condition = Some(Arc::new(|g| {
            g.get_value("us.sche.line_a_1099_required").as_bool() == Some(true)
        }));
    }
    patch_help_and_optional_label(
        interview,
        "us.f8582.must_file",
        None,
        "Form 8582 limits passive rental losses when your income exceeds $100,000, when you have prior-year suspended losses, or when you don't actively participate. We attach it automatically when required; only choose \"Yes\" here to force attachment manually.\nExample: Leave as \"No\" unless a tax advisor instructs you to attach Form 8582 even with no required loss limitation.",
    );
    patch_help_and_optional_label(
        interview,
        "us.mfs_lived_apart_all_year",
        None,
        "For Married Filing Separately (MFS) filers only: if you and your spouse lived apart at all times during the entire tax year, you may qualify for up to a $12,500 passive rental loss allowance (phasing out $50,000–$75,000 MAGI). If you lived together on even one day, the allowance is $0.\nExample: Choose \"Yes\" if you maintained separate homes from Jan 1 through Dec 31.",
    );

    // Form 4562 / Schedule E summary fields shown below the Rental property card
    patch_help_and_optional_label(
        interview,
        "us.sche.l41",
        None,
        "Total net income or (loss) from Schedule E (rental real estate, royalties, partnerships, S corporations, estates, and trusts) that flows to Form 1040 Schedule 1, Line 5. Leave blank if you are entering your rental properties in the list above — we compute this automatically.\nExample: Leave blank when using the Rental property list above; enter $4,200 only if supplying a pre-computed Schedule E Line 41 total from an outside worksheet.",
    );
    patch_help_and_optional_label(
        interview,
        "us.f4562.sche.0.l17.prior_year_macrs",
        None,
        "Ongoing MACRS depreciation deduction for rental building assets placed in service in an earlier tax year (reported on Form 4562, Part III, Line 17). Leave blank ($0) if you already entered depreciation or building basis inside the rental property card above so you don't double-count it.\nExample: Enter $10,909 if you maintain a separate Form 4562 schedule for a $300,000 U.S. rental building placed in service in 2020.",
    );
    patch_help_and_optional_label(
        interview,
        "us.f4562.sche.0.gds.l19i.basis",
        None,
        "Depreciable cost basis of a U.S. residential rental building (excluding land value) first placed in service during this tax year for Form 4562 Line 19i(c). U.S. residential rentals depreciate straight-line over 27.5 years under GDS.\nExample: If you bought a U.S. rental house this year for $400,000 with $100,000 allocated to land, enter $300,000.",
    );
    patch_help_and_optional_label(
        interview,
        "us.f4562.sche.0.gds.l19i.placed_in_service_month",
        None,
        "The calendar month this year when your new 27.5-year U.S. residential rental building was first ready and available to rent (Form 4562 Line 19i(b)). The IRS mid-month convention gives half a month of depreciation in the placement month.\nExample: Choose August if you finished prepping the house and listed it for rent on August 1 (or August 15).",
    );
    patch_help_and_optional_label(
        interview,
        "us.f4562.sche.0.gds.l19j.basis",
        None,
        "Depreciable cost basis of nonresidential real property (such as a commercial building, office, or storefront, excluding land) placed in service during this tax year for Form 4562 Line 19j(c). Nonresidential buildings depreciate over 39 years.\nExample: Leave blank ($0) for residential rental homes or condos.",
    );
    patch_help_and_optional_label(
        interview,
        "us.f4562.sche.0.ads.l20c.basis",
        None,
        "Depreciable cost basis (excluding land, converted to USD) of residential rental property placed in service this year under the 30-year Alternative Depreciation System (Form 4562 Line 20c(c)) — required for foreign residential rentals outside the U.S. Leave blank if already entered inside the Foreign Property Depreciation section above.\nExample: Enter $280,000 for a newly acquired Seoul rental apartment building (excluding land value) first rented out this year.",
    );
    patch_help_and_optional_label(
        interview,
        "us.f4562.sche.0.amort.0.cost",
        None,
        "Upfront capital costs tied to a rental (such as loan origination fees or mortgage refinancing points for a rental property) that must be amortized over the life of the loan rather than deducted all at once (Form 4562 Part VI, Line 42(c)).\nExample: Enter $3,600 for loan closing fees on a 30-year rental refinance.",
    );
    patch_help_and_optional_label(
        interview,
        "us.f4562.sche.0.amort.0.months",
        None,
        "Total number of months over which the amortizable rental cost above is spread (Form 4562 Part VI, Line 42(e)).\nExample: Enter 360 for a 30-year rental mortgage refinance ($3,600 ÷ 360 months = $10/month), or 180 for a 15-year loan.",
    );
}

fn enrich_california_rental_properties(interview: &mut InterviewRegistry) {
    let rental_limit = interview
        .groups()
        .iter()
        .find(|g| g.kind == "us.rental.property")
        .map_or(3, |g| g.max);
    let prop_letters = ["A", "B", "C"];

    for (p, &lettr) in prop_letters.iter().enumerate().take(rental_limit) {
        let ca_prefix = format!("ca.rental.property.{p}.");
        for q in interview.questions_mut() {
            if q.fact.starts_with(&ca_prefix) {
                q.label = strip_rental_property_prefix(&q.label, lettr);
            }
        }
    }

    for p in 0..rental_limit {
        let ca_pr = format!("ca.rental.property.{p}");
        patch_help_and_optional_label(
            interview,
            &format!("{ca_pr}.prior_unallowed_loss"),
            None,
            "Suspended passive rental losses carried forward from last year's California Form FTB 3801 (if different from your federal Form 8582 carryforward). Leave blank ($0) if you had no California-specific carryforward.\nExample: Enter $7,200 if last year's FTB 3801 suspended $7,200 while federal Form 8582 suspended $6,500.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{ca_pr}.ca_depreciation_override"),
            None,
            "Optional California depreciation amount (FTB 3885A) if different from federal Schedule E Line 18 — common when California did not conform to federal bonus depreciation or older foreign recovery periods. Leave blank if California matches federal.\nExample: Enter $7,500 if a pre-2018 foreign rental uses 40-year depreciation in California ($300,000 ÷ 40) while federal differs.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{ca_pr}.ca_basis_depreciation"),
            None,
            "California-specific depreciable building basis (excluding land) if it differs from your federal basis (for example, due to prior state/federal depreciation differences). Leave blank if it matches your federal basis.\nExample: Enter $295,000 only if your California depreciation schedule tracks a different starting basis than federal.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{ca_pr}.ca_recovery_period_years"),
            None,
            "Optional California depreciation recovery period in years when California law uses a different life than federal (for example, 40 years for pre-2018 foreign residential ADS under R&TC § 17250). Leave blank if California matches federal.\nExample: Enter 40 if a foreign rental placed in service before 2018 must use 40-year straight-line ADS for California.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{ca_pr}.bonus_depreciation"),
            None,
            "Amount of federal bonus depreciation claimed on this rental property this year. California does NOT conform to federal bonus depreciation (R&TC § 17250), so any non-zero amount is flagged for separate adjustment.\nExample: Leave blank ($0) if you only claim regular straight-line building depreciation.",
        );
        patch_help_and_optional_label(
            interview,
            &format!("{ca_pr}.section_179"),
            None,
            "Amount of federal Section 179 expensing claimed on rental property equipment. California limits Section 179 differently on rentals, so non-zero amounts are flagged as unsupported.\nExample: Leave blank ($0) if you did not claim Section 179 expensing for this rental.",
        );
    }

    patch_help_and_optional_label(
        interview,
        "ca.rental.passthrough_entity",
        None,
        "Choose \"Yes\" only if this rental property is owned through a partnership or S-corporation (reported on Schedule K-1 rather than directly by you on Schedule E, Part I). Leave as \"No\" for directly owned or revocable-living-trust rentals.\nExample: Choose \"No\" if you hold title personally, jointly with your spouse, or in a single-member LLC / living trust.",
    );
    patch_help_and_optional_label(
        interview,
        "ca.mfs_lived_apart_all_year",
        None,
        "For California Married Filing Separately (MFS) filers: under R&TC § 17551, spouses who lived apart all year qualify for up to a $12,500 California passive rental loss allowance (phasing out $50,000–$75,000 CA MAGI).\nExample: Choose \"Yes\" if you and your spouse lived in separate households for the entire year.",
    );
    patch_help_and_optional_label(
        interview,
        "ca.ftb3801.other_passive_activities",
        None,
        "Net income or loss from passive activities other than the rental real estate properties entered above (for example, limited partnership interests reported on California Schedule K-1). Leave blank ($0) if you only have regular rental properties.\nExample: Leave blank ($0) for ordinary residential rentals with no outside passive partnerships.",
    );
}

fn enrich_education_students(interview: &mut InterviewRegistry) {
    let student_limit = interview
        .groups()
        .iter()
        .find(|g| g.kind == "us.edu.student")
        .map_or(5, |g| g.max);

    for i in 0..student_limit {
        let p = format!("us.edu.student.{i}");
        // Support both TY2025 (qee_paid_2025) and TY2026 (qee_paid_2026) if present.
        for year in ["2025", "2026"] {
            patch_question(
                interview,
                &format!("{p}.qee_paid_{year}"),
                None,
                &format!(
                    "Qualified education expenses paid in {year} (Form 1098-T Box 1 + required supplies)"
                ),
                Some(
                    "Total tuition, required enrollment fees, and course materials paid during the tax year (before subtracting scholarships entered separately).",
                ),
            );
            for period in 0..3 {
                patch_question(
                    interview,
                    &format!("{p}.period.{period}.qee_paid_{year}"),
                    None,
                    &format!(
                        "Academic period {} — Qualified education expenses paid",
                        period + 1
                    ),
                    Some(
                        "Optional per-term breakdown of qualified education expenses when matching scholarships to a specific academic period.",
                    ),
                );
            }
        }
    }
}

fn enrich_form_8283(interview: &mut InterviewRegistry) {
    let fields: &[(&str, &str, &str)] = &[
        (
            "donee",
            "Charity / donee organization name (Section A, Col. a)",
            "Full name of the qualified charitable organization that received the donated property.",
        ),
        (
            "is_vehicle",
            "Is the donated property a vehicle, boat, or airplane? (Col. b)",
            "Select Yes if you donated a motor vehicle, boat, or airplane (Form 1098-C rules apply).",
        ),
        (
            "description",
            "Description of donated property (Section A, Col. c)",
            "Brief description of the donated items (for example, Household furniture and clothing in good used condition).",
        ),
        (
            "date_contributed",
            "Date of charitable contribution (Col. d)",
            "Date the charity received the donated property.",
        ),
        (
            "date_acquired",
            "Date you acquired the property (Col. e)",
            "Month and year acquired (YYYY-MM), or 'Various' for a group of items acquired over time.",
        ),
        (
            "acquisition_manner",
            "How you acquired the property (Col. f)",
            "Select whether the property was purchased, received as a gift, inherited, or exchanged.",
        ),
        (
            "basis",
            "Your original cost or adjusted basis (Col. g)",
            "What you originally paid for the property (or your adjusted basis).",
        ),
        (
            "fmv",
            "Fair market value on date of donation (Col. h)",
            "Estimated price a willing buyer would pay for the item in its condition on the donation date.",
        ),
        (
            "fmv_method",
            "Method used to determine fair market value (Col. i)",
            "Choose how you valued the donated item (for example, thrift shop value, catalog, comparable sales, or appraisal).",
        ),
        (
            "category",
            "Property type / holding-period category",
            "Determines whether the deduction is limited to cost basis or fair market value under IRC §170(e).",
        ),
        (
            "is_clothing_or_household",
            "Is this a donation of clothing or household items?",
            "Clothing and household items generally must be in good used condition or better to be deductible.",
        ),
        (
            "is_good_used_condition",
            "Were the clothing or household items in good used condition or better?",
            "Required under IRC §170(f)(16) unless a single item is valued over $500 with a qualified appraisal.",
        ),
        (
            "acknowledgment",
            "Do you have a contemporaneous written acknowledgment from the charity?",
            "Required by the IRS for any single charitable contribution of $250 or more.",
        ),
    ];

    for row in 0..5 {
        let prefix = format!("us.f8283.a.l1.{row}");
        let item_prefix = if row == 0 {
            String::new()
        } else {
            format!("Donation {} — ", row + 1)
        };
        for &(suffix, label, help) in fields {
            patch_question(
                interview,
                &format!("{prefix}.{suffix}"),
                None,
                &format!("{item_prefix}{label}"),
                Some(help),
            );
        }
    }
}

fn enrich_dependent_tiebreakers(interview: &mut InterviewRegistry) {
    let person_limit = interview
        .groups()
        .iter()
        .find(|g| g.kind == "us.person")
        .map_or(6, |g| g.max);

    for i in 0..person_limit {
        let p = format!("us.person.{i}");
        // Fix broken QuestionKind::Bool -> QuestionKind::Money (filing_status.rs reads get_money).
        patch_question(
            interview,
            &format!("{p}.max_eligible_parent_agi"),
            Some(QuestionKind::Money),
            "Highest AGI among other eligible parents (if applicable)",
            Some(
                "Used only for IRC §152(c)(4) tiebreaker rules when a non-parent or another parent is also eligible to claim this child.",
            ),
        );
        patch_question(
            interview,
            &format!("{p}.is_married"),
            None,
            "Was this person married at the end of the tax year?",
            Some(
                "A married person who files a joint return generally cannot be claimed as a dependent unless the joint return is filed only to claim a refund.",
            ),
        );
        patch_question(
            interview,
            &format!("{p}.married_dependency_exception_confirmed"),
            None,
            "Did they file a joint return only to claim a refund of withheld or estimated taxes?",
            Some(
                "Answer Yes only if neither spouse would have a tax liability if filing separately.",
            ),
        );
        patch_question(
            interview,
            &format!("{p}.eic_born_died_without_ssn_confirmed"),
            None,
            "Was this child born and died during the tax year without being issued an SSN?",
            Some(
                "If Yes, attach a copy of the child's birth certificate, death certificate, or hospital medical records.",
            ),
        );
        patch_question(
            interview,
            &format!("{p}.eic_claim_relinquished"),
            None,
            "Are you relinquishing the EIC claim for this child to another eligible taxpayer?",
            Some(
                "Answer Yes only if another eligible person is claiming the Earned Income Credit for this child.",
            ),
        );
    }
}

fn enrich_car_loan_interest(interview: &mut InterviewRegistry) {
    for i in 0..2 {
        let num = i + 1;
        let p = format!("us.car_loan.{i}");
        patch_question(
            interview,
            &format!("{p}.is_eligible"),
            None,
            &format!(
                "Vehicle {num}: Does this auto loan qualify for the personal car loan interest deduction?"
            ),
            Some(
                "Requires a new, U.S.-assembled passenger vehicle purchased for personal use after Dec. 31, 2024 with a qualifying first-lien loan.",
            ),
        );
        patch_question(
            interview,
            &format!("{p}.interest_paid"),
            None,
            &format!("Vehicle {num}: Qualified car loan interest paid during the year"),
            Some(
                "Total interest paid on the qualifying personal passenger vehicle loan during the tax year (subject to the $10,000 annual cap and MAGI phaseout).",
            ),
        );
        patch_question(
            interview,
            &format!("{p}.interest_deducted_business"),
            None,
            &format!(
                "Vehicle {num}: Portion of car loan interest already deducted as a business expense"
            ),
            Some(
                "Any interest already deducted on Schedule C, E, or F cannot be deducted again as personal car loan interest.",
            ),
        );
    }
}

fn enrich_prior_year_and_capital_loss(interview: &mut InterviewRegistry) {
    // Fix broken QuestionKind::Money -> QuestionKind::Bool in Rust session layer.
    patch_question(
        interview,
        "us.prior.return_filed_12_months",
        Some(QuestionKind::Bool),
        "Did your prior-year federal return cover a full 12-month tax year?",
        Some("Required for the Form 2210 prior-year safe harbor exception."),
    );

    patch_question(
        interview,
        "us.capital_loss.prior.schd_l7",
        None,
        "Prior-year Schedule D Line 7 — Net short-term capital gain or (loss)",
        Some(
            "From your prior-year Schedule D Line 7. Enter losses as negative (for example, -5000).",
        ),
    );
    patch_question(
        interview,
        "us.capital_loss.prior.schd_l15",
        None,
        "Prior-year Schedule D Line 15 — Net long-term capital gain or (loss)",
        Some("From your prior-year Schedule D Line 15. Enter losses as negative."),
    );
    patch_question(
        interview,
        "us.capital_loss.prior.schd_l16",
        None,
        "Prior-year Schedule D Line 16 — Combined net capital gain or (loss)",
        Some("From your prior-year Schedule D Line 16. Enter losses as negative."),
    );
    patch_question(
        interview,
        "us.capital_loss.prior.schd_l21",
        None,
        "Prior-year Schedule D Line 21 — Capital loss deducted on prior-year Form 1040",
        Some("From your prior-year Schedule D Line 21 (usually -3000, or -1500 if MFS)."),
    );
}

fn enrich_schedule_a_taxes_and_ira(interview: &mut InterviewRegistry) {
    patch_question(
        interview,
        "us.scha.mortgage.is_eligible",
        None,
        "Did your mortgage debt fund buying, building, or substantially improving your home?",
        Some(
            "Only qualified home acquisition debt secured by your main or second home qualifies for the Schedule A mortgage interest deduction (IRS Pub. 936).",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.newer_acquisition_average",
        None,
        "Average balance — loans originated after Dec. 15, 2017 ($750,000 limit)",
        Some(
            "Average mortgage balance for the year on home acquisition loans originated after Dec. 15, 2017 ($375,000 limit if Married Filing Separately). If a single loan was transferred mid-year between servicers, enter the loan's average balance once — do NOT add both Form 1098 Box 2 balances together (IRS Pub. 936 Table 1).",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.older_acquisition_average",
        None,
        "Average balance — loans originated Oct. 14, 1987 to Dec. 15, 2017 ($1,000,000 limit)",
        Some(
            "Average mortgage balance for the year on home acquisition debt taken out after Oct. 13, 1987 and before Dec. 16, 2017 ($500,000 limit if MFS) (IRS Pub. 936 Table 1).",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.grandfathered_average",
        None,
        "Average balance — grandfathered loans originated on or before Oct. 13, 1987",
        Some(
            "Average balance of mortgages taken out on or before Oct. 13, 1987 (not subject to the $750k/$1M acquisition debt caps) (IRS Pub. 936 Table 1).",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.average_method",
        None,
        "Average balance calculation method (Pub. 936)",
        Some(
            "Choose First & Last balance (Jan 1 + Dec 31 divided by 2) when monthly payments were made consistently with no new borrowings, or Interest divided by lowest annual rate.",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.average_vintage",
        None,
        "Origination period for calculated single-loan balance",
        Some(
            "Select the origination period matching Form 1098 Box 3 so the right Pub. 936 debt limit applies.",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.average_is_eligible",
        None,
        "Does this loan qualify for the simplified Pub. 936 average balance method?",
        Some(
            "Confirm the loan was outstanding all year (or all months applicable), had a level balance/regular payments, and did not have non-acquisition cash-out proceeds added (IRS Pub. 936 p. 15).",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.first_balance",
        None,
        "Mortgage balance at beginning of year (Jan. 1)",
        Some(
            "Starting principal balance on Jan. 1 from your original lender's Form 1098 Box 2 (IRS Pub. 936 p. 15).",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.last_balance",
        None,
        "Mortgage balance at end of year (Dec. 31)",
        Some(
            "Ending principal balance on Dec. 31 from your year-end mortgage statement (IRS Pub. 936 p. 15).",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.current_year_interest",
        None,
        "Total interest paid (for Pub. 936 interest-divided-by-rate balance worksheet only)",
        Some(
            "Used only if calculating average balance by dividing total interest paid by the lowest annual interest rate (IRS Pub. 936 p. 15). Do NOT use this to enter Form 1098 Box 1 interest for Schedule A Line 8a — Form 1098 Box 1 is pulled from Tax Documents automatically.",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.annual_rate_percent",
        None,
        "Lowest annual mortgage interest rate (%)",
        Some(
            "Lowest annual interest rate during the year (for example, 6.25) when using the Pub. 936 interest-divided-by-rate average balance method.",
        ),
    );
    patch_question(
        interview,
        "us.scha.mortgage.interest_not_reported",
        None,
        "Home mortgage interest not reported on Form 1098 (Schedule A, Line 8b)",
        Some(
            "Deductible home acquisition mortgage interest paid to an individual or seller-financed lender who did not issue Form 1098.",
        ),
    );
    patch_question(
        interview,
        "us.scha.taxes.income",
        None,
        "State and local income taxes paid (Schedule A, Line 5a)",
        Some(
            "State/local income tax paid or withheld during the year (subject to the federal SALT cap).",
        ),
    );
    patch_question(
        interview,
        "us.scha.taxes.sales",
        None,
        "State and local general sales tax (Schedule A, Line 5a alternative)",
        Some(
            "Enter if electing to deduct general sales taxes instead of state and local income taxes.",
        ),
    );
    patch_question(
        interview,
        "us.scha.taxes.real_estate",
        None,
        "State and local real estate (property) taxes paid (Schedule A, Line 5b)",
        Some("Property taxes paid on your primary or secondary residences."),
    );
    patch_question(
        interview,
        "us.scha.taxes.personal_property",
        None,
        "Personal property taxes paid (Schedule A, Line 5c)",
        Some(
            "Annual ad valorem personal property taxes (such as the value-based portion of vehicle registration fees).",
        ),
    );
    patch_question(
        interview,
        "us.scha.taxes.foreign_income",
        None,
        "Foreign income taxes deducted on Schedule A (Line 6)",
        Some(
            "Foreign income taxes deducted as an itemized deduction instead of claiming the Form 1116 Foreign Tax Credit.",
        ),
    );
}

fn enrich_schedule_a_charity_and_medical(interview: &mut InterviewRegistry) {
    let section =
        if let Some(q) = interview.get_question_mut("us.scha.charity.unsupported_category1") {
            q.section.clone()
        } else if let Some(q) = interview.get_question_mut("us.scha.taxes.income") {
            q.section.clone()
        } else if let Some(q) = interview.get_question_mut("us.scha.charity_cash") {
            q.section.clone()
        } else {
            return;
        };

    const SCHA_CITE: &str = "irs.i1040sca.2025";
    let charity_questions: &[(&str, QuestionKind, &str, &str, u32)] = &[
        (
            "us.scha.charity.cash_first.0.amount",
            QuestionKind::Money,
            "Total cash, check & card donations to 501(c)(3) charities",
            "Cash, check, payroll giving, or credit-card gifts to qualified 501(c)(3) charities (Schedule A Line 11).",
            191,
        ),
        (
            "us.scha.charity.cash_first.0.is_eligible",
            QuestionKind::Bool,
            "Cash donations made to qualified 501(c)(3) charities",
            "Confirm gifts went to qualified 501(c)(3) charities with no goods or services received in return.",
            192,
        ),
        (
            "us.scha.charity.cash_first.0.has_acknowledgment",
            QuestionKind::Bool,
            "Written charity acknowledgment for cash gifts of $250 or more",
            "Confirm you hold a written receipt from the charity for any single cash gift of $250 or more.",
            193,
        ),
        (
            "us.scha.charity.ordinary_first.0.amount",
            QuestionKind::Money,
            "Total Fair Market Value of noncash charitable donations",
            "Thrift-shop Fair Market Value of donated clothing, furniture, or other property in good used condition (Schedule A Line 12).",
            194,
        ),
        (
            "us.scha.charity.ordinary_first.0.is_eligible",
            QuestionKind::Bool,
            "Noncash donations made to qualified charities in good used condition",
            "Confirm donated items went to a qualified 501(c)(3) charity in good used condition or better.",
            195,
        ),
        (
            "us.scha.charity.ordinary_first.0.has_acknowledgment",
            QuestionKind::Bool,
            "Written charity receipt for noncash gifts of $250 or more",
            "Confirm you hold a dated written receipt describing any single noncash gift of $250 or more.",
            196,
        ),
    ];

    for &(fact, kind, label, help, order) in charity_questions {
        interview.register_question(
            QuestionDef::new(fact, kind, &section, label)
                .with_help(help)
                .with_citation(SCHA_CITE)
                .with_stage("deductions")
                .with_topic("itemized_charity")
                .with_order(order),
        );
    }

    let medical_questions: &[(&str, QuestionKind, &str, &str, u32)] = &[
        (
            "us.scha.medical.0.paid",
            QuestionKind::Money,
            "Total unreimbursed medical & dental expenses paid",
            "Total after-tax unreimbursed medical and dental expenses paid during the year (Schedule A Line 1).",
            291,
        ),
        (
            "us.scha.medical.0.is_eligible",
            QuestionKind::Bool,
            "Medical expenses were qualified, after-tax, and unreimbursed",
            "Confirm expenses were paid out of pocket with after-tax dollars and not reimbursed by insurance, HSA, or FSA.",
            292,
        ),
    ];

    for &(fact, kind, label, help, order) in medical_questions {
        interview.register_question(
            QuestionDef::new(fact, kind, &section, label)
                .with_help(help)
                .with_citation(SCHA_CITE)
                .with_stage("deductions")
                .with_topic("itemized_medical")
                .with_order(order),
        );
    }
}

fn is_boilerplate_help(help: &str) -> bool {
    let trimmed = help.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.contains("return input. see")
        || lower.contains("enter this value if it applies")
        || lower.contains("use the cited instructions to establish eligibility")
        || lower.contains("repeat * for each document or person")
        || lower.starts_with("see ")
}

fn patch_help_if_boilerplate(interview: &mut InterviewRegistry, fact: &str, help: &str) {
    if let Some(q) = interview.get_question_mut(fact)
        && q.help.as_deref().is_none_or(is_boilerplate_help)
    {
        q.help = Some(help.to_string());
    }
}

fn ca_use_tax_worksheet_condition(g: &t4a_graph::Graph) -> bool {
    g.get_value("ca.use_tax.method").as_str() == Some("worksheet")
}

fn enrich_california_questions(interview: &mut InterviewRegistry) {
    // California Use Tax: plain-English question, clear choices, and conditional worksheet fields
    if let Some(q) = interview.get_question_mut("ca.use_tax.method") {
        q.label = "California use tax — did you buy untaxed out-of-state or online items?".into();
        q.help = Some(
            "California use tax applies only to physical items bought from out-of-state, online, or overseas sellers for use in California where no California sales tax was charged. Most people owe $0 because major retailers (like Amazon, Target, and Walmart) already collect California sales tax at checkout. Choose the FTB Lookup Table if you had untaxed personal items under $1,000 each, or the Worksheet if any single untaxed item cost $1,000 or more.\nExample: If all your online orders charged California sales tax (or you had no untaxed out-of-state purchases), choose \"No use tax due ($0 — most people)\"."
                .into(),
        );
        if let Some(choices) = &mut q.choices {
            for choice in choices {
                match choice.value.as_str() {
                    "none" => {
                        choice.label = "No use tax due ($0 — most people)".into();
                    }
                    "lookup_table" => {
                        if !choice.label.to_ascii_lowercase().contains("not supported") {
                            choice.label =
                                "Yes — estimate with FTB table (items under $1,000)".into();
                        }
                    }
                    "worksheet" => {
                        choice.label =
                            "Yes — calculate exact amount (items $1,000+ or worksheet)".into();
                    }
                    _ => {}
                }
            }
        }
    }

    let ca_use_tax_worksheet: &[(&str, QuestionKind, u32, &str, &str)] = &[
        (
            "ca.use_tax.local_rate",
            QuestionKind::Text,
            31,
            "Your local California sales & use tax rate (%)",
            "Enter the combined state, county, and city sales/use tax percentage for the California address where you use the item(s) (you can look it up at cdtfa.ca.gov).\nExample: Enter 8.75 for an 8.75% local tax rate (or 9.5 for 9.5%).",
        ),
        (
            "ca.use_tax.purchases_1000_or_more",
            QuestionKind::Money,
            32,
            "Total untaxed out-of-state purchases costing $1,000 or more each",
            "Add up the purchase price (including taxable shipping/handling) of each individual physical item costing $1,000 or more that was bought without California sales tax. Do NOT include vehicles, vessels, aircraft, or registered business purchases.\nExample: Enter $1,500.00 if you bought a $1,500 laptop from an out-of-state seller that did not charge CA sales tax.",
        ),
        (
            "ca.use_tax.other_state_tax_paid",
            QuestionKind::Money,
            33,
            "Sales tax already paid to another state on those $1,000+ purchases",
            "If the seller charged another state's sales tax on the $1,000+ item(s) above, enter that amount here so California credits it against your use tax.\nExample: Enter $0.00 if no sales tax was charged, or $75.00 if you paid 5% sales tax in another state.",
        ),
        (
            "ca.use_tax.purchases_under_1000",
            QuestionKind::Bool,
            34,
            "Did you also buy untaxed out-of-state items under $1,000 each?",
            "Choose Yes to add the FTB Estimated Use Tax Lookup Table amount (based on your California AGI) for smaller personal items under $1,000 each bought without California sales tax.\nExample: Choose No if you only had the $1,000+ item(s) entered above.",
        ),
    ];
    for &(fact, kind, order, label, help) in ca_use_tax_worksheet {
        if let Some(q) = interview.get_question_mut(fact) {
            q.kind = kind;
            q.stage = Some("state".into());
            q.topic = Some("state_core".into());
            q.order = order;
            q.advanced = false;
            q.label = label.into();
            q.help = Some(help.into());
            q.condition = Some(Arc::new(ca_use_tax_worksheet_condition));
        }
    }

    patch_question(
        interview,
        "ca.use_tax.paid_directly_to_cdtfa",
        Some(QuestionKind::Bool),
        "Already paid all California use tax directly to CDTFA?",
        Some(
            "Choose Yes only if you already reported and paid your use tax directly to the California Department of Tax and Fee Administration (CDTFA), so Form 540 Line 91 stays $0.\nExample: Most filers leave this No.",
        ),
    );
    patch_question(
        interview,
        "ca.use_tax.excluded_items",
        Some(QuestionKind::Bool),
        "Include untaxed vehicles, vessels, aircraft, or registered business purchases?",
        Some(
            "Use tax on vehicles, vessels, aircraft, and businesses required to hold a seller's permit cannot be reported on Form 540 — those must be reported directly to CDTFA or the DMV.\nExample: Leave No for normal personal shopping.",
        ),
    );
    patch_help_if_boilerplate(
        interview,
        "ca.use_tax",
        "Optional direct override for California Form 540 Line 91 use tax owed on untaxed out-of-state purchases. Leave blank to compute automatically from your use tax selection above.\nExample: Enter $0.00 if you had no untaxed out-of-state purchases.",
    );

    // Core & topic California questions (TY2025 + TY2026)
    let ca_help: &[(&str, Option<&str>, &str)] = &[
        (
            "ca.residency.status",
            None,
            "Choose whether you lived in California for the entire year (Form 540), moved into or out of California during the year (part-year, Form 540NR), or lived elsewhere all year while earning California-source income (nonresident, Form 540NR).\nExample: Choose \"Full-year California resident\" if your permanent home was in California from Jan 1 to Dec 31.",
        ),
        (
            "ca.residency",
            None,
            "Choose whether you were a California resident all year (Form 540), moved into or out of California during the year (part-year, Form 540NR), or lived elsewhere while earning California-source income (nonresident, Form 540NR).\nExample: Choose \"Full-year resident\" if your permanent home was in California all year.",
        ),
        (
            "ca.filing_status",
            None,
            "California normally uses the same filing status as your federal return. California also recognizes Registered Domestic Partners (RDPs), who must file as Married/RDP filing jointly or separately on Form 540 even if filing Single federally.\nExample: Choose \"Married/RDP filing jointly\" if you file Married Filing Jointly on your federal return.",
        ),
        (
            "ca.health_coverage.full_year",
            None,
            "California requires you, your spouse/RDP, and your dependents to have qualifying Minimum Essential Coverage (MEC) health insurance for every month of the year — or qualify for an exemption — to avoid a state healthcare penalty on Form 540 Line 92.\nExample: Choose \"Yes\" if everyone on your return had employer, Marketplace (Covered CA), Medi-Cal, or Medicare coverage all 12 months.",
        ),
        (
            "ca.renters.paid_rent_half_year",
            None,
            "California offers a small nonrefundable Renter's Credit (Form 540 Line 46) for lower-income filers who paid rent on a California main home for at least half the year and did not claim a homeowner's property tax exemption. Higher-income filers can still answer accurately — the engine applies the income cap automatically.\nExample: Choose \"Yes\" if you rented an apartment or house in California for 6 or more months.",
        ),
        (
            "ca.dependents.count",
            None,
            "Enter the number of qualifying dependents claimed on your return for the California Dependent Exemption Credit (Form 540 Line 10). Normally this matches the people you added in Step 3 (Family & Dependents). Do NOT count yourself or your spouse/RDP.\nExample: Enter 0 if you have no children or other dependents, or 2 if you are claiming two children.",
        ),
        (
            "ca.is_registered_domestic_partner",
            None,
            "Answer Yes only if you are in a California Registered Domestic Partnership (RDP) registered with the Secretary of State. California treats RDPs like married couples for state taxes.\nExample: Choose \"No\" if you are single or legally married.",
        ),
        (
            "ca.hsa.interest",
            None,
            "Where to get it: Check your HSA custodian's year-end tax/account statement for interest earned inside your HSA. California does NOT recognize HSAs as tax-exempt, so HSA interest is taxable on California Schedule CA (540). Do NOT enter regular bank 1099-INT interest here.\nExample: Enter $120.50 if your HSA statement shows $120.50 in interest earned during the year (enter $0 if none).",
        ),
        (
            "ca.hsa.dividends",
            None,
            "Where to get it: Check your HSA brokerage custodian's year-end statement for ordinary dividends paid inside your HSA. California does NOT recognize HSAs as tax-exempt, so HSA dividends are taxable on California Schedule CA (540). Do NOT enter regular 1099-DIV dividends here.\nExample: Enter $340.00 if your invested HSA paid $340.00 in dividends during the year (enter $0 if none).",
        ),
        (
            "ca.hsa.capital_gain",
            Some("Realized net capital gain or (loss) from HSA investment sales"),
            "Where to get it: Check your HSA custodian's year-end tax/account statement for REALIZED gains or losses only if you SOLD or exchanged investments inside your HSA during the year. Do NOT enter unrealized market growth, account balance, distributions, or W-2 Box 12 Code W employer contributions (those are already added automatically on Schedule CA).\nExample: Enter $500.00 for a $500 realized net gain from selling funds inside your HSA, -$200.00 for a realized net loss, or $0 if you did not sell investments inside your HSA.",
        ),
        (
            "ca.capital_loss.same_as_federal",
            Some(
                "Does your prior-year California capital loss carryover match your federal carryover?",
            ),
            "Where to check: Open your prior-year California Schedule D (540), Line 8 (Side 2 on 2024 forms; Side 4 on 2025+ forms) and compare it to your prior-year Federal Schedule D, Line 16. If you did NOT file a prior-year California Schedule D (540) — or those totals matched — choose Yes. California usually differs only if you sold investments inside an HSA, amended Federal Schedule D separately, or were a nonresident/part-year resident.\nExample: Choose \"Yes\" if you had no CA-only capital adjustments last year, or \"No\" to copy 4 lines from your prior-year CA Form 540 / Schedule D (540).",
        ),
        (
            "ca.capital_loss.prior.direct_carryover",
            Some("Prior-year California Capital Loss Carryover Worksheet total (Line 8)"),
            "Where to get it: Look at Line 8 of your prior-year California Schedule D (540) Capital Loss Carryover Worksheet (in commercial software, also listed on the California Carryover Worksheet under Capital Loss Carryover). Enter as a POSITIVE dollar amount — this is the unused leftover loss above the -$3,000 deducted last year, NOT the -$3,000 itself.\nExample: If your prior-year CA net loss was -$11,000 and you deducted -$3,000 last year, enter $8,000.00 (enter $0 if none).",
        ),
        (
            "ca.capital_loss.prior.agi",
            Some("Prior-year California Form 540, Side 2, Line 17 (California AGI)"),
            "Where to get it: Copy Line 17 (California adjusted gross income) from Side 2 (page 2) of your prior-year California Form 540 — Side 1 only goes through Line 11. This amount also appears on Line 2 of your prior-year California Capital Loss Carryover Worksheet.\nExample: Enter $185,400.00 if Line 17 of your prior-year Form 540 is $185,400.",
        ),
        (
            "ca.capital_loss.prior.deduction",
            Some("Prior-year California Form 540, Side 2, Line 18 (California deduction)"),
            "Where to get it: Copy Line 18 (your larger of California itemized or standard deduction) from Side 2 (page 2) of your prior-year California Form 540 — Side 1 only goes through Line 11. This amount also appears on Line 3 of your prior-year California Capital Loss Carryover Worksheet.\nExample: Enter $11,080.00 if Line 18 of your prior-year Form 540 is $11,080.",
        ),
        (
            "ca.capital_loss.prior.schd_l8",
            Some("Prior-year CA Schedule D (540), Line 8 (Net capital loss)"),
            "Where to get it: Copy Line 8 (net gain or loss) from your prior-year California Schedule D (540) (Side 2 on 2024 forms; Side 4 on 2025+ forms). Enter a loss as a negative number.\nExample: Enter -$11,000.00 if Line 8 of your prior-year CA Schedule D (540) shows ($11,000).",
        ),
        (
            "ca.capital_loss.prior.schd_l11",
            Some("Prior-year CA Schedule D (540), Line 11 (Loss deducted last year)"),
            "Where to get it: Copy Line 11 (allowed California capital loss) from your prior-year California Schedule D (540) (Side 2 on 2024 forms; Side 4 on 2025+ forms). For most filers with a loss larger than $3,000, this is -$3,000 (-$1,500 if Married Filing Separately).\nExample: Enter -$3,000.00 if Line 11 of your prior-year CA Schedule D (540) shows ($3,000).",
        ),
        (
            "ca.charity.carryover_same_as_federal",
            None,
            "Where to check: Compare your prior-year California charitable carryover worksheet to your federal charitable carryover. Because California limits cash charitable deductions to 50% of federal AGI (versus 60% federally), your prior-year California carryover may exceed your federal carryover.\nExample: Choose \"Yes\" if your prior-year California and federal charitable carryovers match, or \"No\" to enter California-specific amounts.",
        ),
        (
            "ca.ftb3514.opt_out",
            Some("Skip California Earned Income Tax Credit (CalEITC)?"),
            "Choose Yes if you are not claiming CalEITC (for example, your California earned income is above the limit, around $32,900 for 2025). Choose No to check your eligibility.\nExample: Most filers earning above $35,000 choose \"Yes\" to skip CalEITC.",
        ),
        (
            "ca.ftb3514.eligibility_confirmed",
            Some(
                "Meet basic CalEITC requirements (CA resident, valid SSN/ITIN, not claimed by another)?",
            ),
            "Confirms you (and any qualifying children) lived in California for more than half the year, have a valid SSN or ITIN, and cannot be claimed as a qualifying child on someone else's return (FTB Form 3514).\nExample: Choose \"Yes\" only if all basic residency and SSN/ITIN rules apply.",
        ),
        (
            "ca.ftb3514.prior_disallowance",
            Some(
                "Has California FTB previously disallowed or restricted you from claiming CalEITC?",
            ),
            "Answer Yes only if the Franchise Tax Board previously denied or reduced a prior year's CalEITC claim due to error or fraud.\nExample: Most filers choose \"No\".",
        ),
        (
            "ca.ftb3514.young_child_qualifies",
            Some("Have a qualifying child under age 6 for the Young Child Tax Credit (YCTC)?"),
            "Adds California's Young Child Tax Credit (Form 3514) if you qualify for CalEITC (or have low/no earned income) and have at least one qualifying child who was under age 6 at year-end.\nExample: Choose \"Yes\" if your qualifying child was age 0–5 on December 31.",
        ),
        (
            "ca.ftb3514.qualifying_children_count",
            Some("How many qualifying children count for CalEITC?"),
            "Enter 0, 1, 2, or 3 (3+ uses the maximum tier) for qualifying children who meet FTB Form 3514 relationship, age, and California residency rules.\nExample: Enter 0 if you have no qualifying children, or 2 for two qualifying kids.",
        ),
        (
            "ca.ftb3514.investment_income",
            Some("California investment income for CalEITC (interest, dividends, capital gains)"),
            "Enter your combined taxable interest, dividends, net capital gains, and similar passive investment income. California disqualifies CalEITC if investment income exceeds the annual FTB cap.\nExample: Enter $85.00 if your only investment income was $85 in bank interest.",
        ),
        (
            "ca.ftb3514.business_income_confirmed",
            Some("Confirm California self-employment income records are complete for CalEITC"),
            "Required by FTB Form 3514 when claiming CalEITC with business, gig, or freelance income on Schedule C.\nExample: Choose \"Yes\" if you kept receipts and accurate income/expense records.",
        ),
        (
            "ca.ftb3506.qualifying_persons_count",
            Some("Number of qualifying persons for California Child & Dependent Care Credit"),
            "Count each qualifying child under age 13 (or disabled spouse/dependent) for whom you paid daycare, preschool, or care expenses so you could work (FTB Form 3506).\nExample: Enter 1 if you paid daycare for one child under age 13.",
        ),
        (
            "ca.ftb3506.expenses_paid",
            Some("Child and dependent care expenses paid (California Form 3506)"),
            "Total qualified daycare, preschool, after-school care, or summer day camp expenses paid out-of-pocket so you (and your spouse) could work or look for work.\nExample: Enter $4,200.00 if you paid $4,200 for preschool during the year.",
        ),
        (
            "ca.f540nr.domicile_state",
            None,
            "Enter the two-letter state abbreviation (or country name) of your permanent home (domicile) — the place you intend to return to when away (Schedule CA (540NR) Part I Line 1).\nExample: Enter WA if you lived permanently in Washington while working temporarily in California.",
        ),
        (
            "ca.f540nr.days_in_ca",
            None,
            "Total number of days you were physically present in California during the year for any reason (work, travel, or personal visits). Any part of a day counts as a day.\nExample: Enter 45 if you spent 45 days in California during the year.",
        ),
        (
            "ca.f540nr.owned_ca_real_property",
            None,
            "Answer Yes if you owned a home, condo, rental property, or land located in California during the year (even if you lived outside California).\nExample: Choose \"No\" if you did not own any California real estate.",
        ),
        (
            "ca.f540nr.residency_from",
            None,
            "For part-year residents, enter the date you moved into California (or Jan 1 if you started the year in California and moved out later).\nExample: Enter 07/01/2025 if you relocated to California on July 1, 2025.",
        ),
        (
            "ca.f540nr.residency_to",
            None,
            "For part-year residents, enter the date you moved out of California (or Dec 31 if you moved in during the year and stayed through year-end).\nExample: Enter 12/31/2025 if you moved into California in July and still lived there on Dec 31.",
        ),
        (
            "ca.f540nr.nonresident_full_year_state",
            Some("Were you a full-year resident of another state (never lived in California)?"),
            "Answer Yes only if you lived in another state for the entire year and are filing Form 540NR solely because you earned California-source income.\nExample: Choose \"No\" if you moved into or out of California during the year.",
        ),
        (
            "ca.renters_credit.eligible",
            None,
            "Confirm you met California's Nonrefundable Renter's Credit rules for the year: rented a California principal home for at least 6 months, lived in California, and the property was not exempt from property tax.\nExample: Choose \"Yes\" only if all Form 540NR Renter's Credit eligibility rules apply.",
        ),
        (
            "ca.renters_credit.months_in_ca",
            None,
            "Enter the number of full calendar months you rented and lived in your main California home during the year while a California resident (must be at least 6 to qualify).\nExample: Enter 8 if you moved to California and rented your apartment from May through December.",
        ),
        (
            "ca.schcanr.l1a.ca_source",
            None,
            "For nonresidents and part-year residents, enter the portion of your W-2 wages earned while living in California OR physically performing work inside California (Schedule CA (540NR) Part II Line 1a Column E).\nExample: Enter $25,000.00 if $25,000 of your $100,000 W-2 wages were earned in California.",
        ),
        // TY2026 California core/adjustments/payments
        (
            "ca.ftb3532.confirmed",
            None,
            "If filing Head of Household in California, confirm you completed FTB Form 3532 eligibility requirements (unmarried or considered unmarried, qualifying person, and paid over half the cost of keeping up the home).\nExample: Choose \"Yes\" only if you meet every California Head of Household test.",
        ),
        (
            "ca.spouse.itemizes",
            None,
            "For California Married/RDP Filing Separately returns: if one spouse itemizes deductions on California Schedule CA (540), the other spouse must also itemize (cannot take the standard deduction).\nExample: Choose \"No\" if your spouse is taking the standard deduction.",
        ),
        (
            "ca.itemized.home_equity_average",
            None,
            "California still allows an itemized deduction for interest on up to $100,000 of qualified home equity debt ($50,000 MFS) — unlike federal rules. Enter your average home equity debt balance here if applicable.\nExample: Enter $0.00 if you only have a regular mortgage to buy or build your home.",
        ),
        (
            "ca.itemized.home_equity_interest",
            None,
            "Enter the interest paid during the year on qualified home equity debt reported on Schedule CA (540) (California conforms to older rules allowing up to $100,000 of home equity debt).\nExample: Enter $0.00 if you had no home equity loan or HELOC interest.",
        ),
        (
            "ca.estimated_payments_made",
            None,
            "Enter total California quarterly estimated tax payments (Form 540-ES) you paid directly to FTB for this tax year — do NOT include W-2 Box 17 California withholding.\nExample: Enter $4,000.00 if you made four $1,000 quarterly estimated payments to FTB.",
        ),
        (
            "ca.withholding_592b_593",
            None,
            "Enter California backup/nonresident or real estate withholding reported on Form 592-B or Form 593 (Form 540 Line 73). Leave $0 if you did not receive Form 592-B or 593.\nExample: Enter $0.00 if your only California withholding is on your W-2 or 1099.",
        ),
    ];
    for &(fact, label_opt, help) in ca_help {
        patch_help_and_optional_label(interview, fact, label_opt, help);
    }
}

fn enrich_hsa_family_allocation(interview: &mut InterviewRegistry) {
    let items: [(&str, &str, &str, QuestionKind); 4] = [
        (
            "us.hsa.taxpayer.family_allocation",
            "Your share of shared family HSA limit (Form 8889 Line 6)",
            "Married spouses who both have eligible HDHP coverage during a family-coverage month share one combined family HSA limit ($8,550 in 2025; $8,750 in 2026). Enter the share allocated to you.\nExample: Enter $8,550.00 if all 2025 family-limit contributions went into your HSA and $0.00 into your spouse's.",
            QuestionKind::Money,
        ),
        (
            "us.hsa.spouse.family_allocation",
            "Spouse's share of shared family HSA limit (Form 8889 Line 6)",
            "Married spouses who both have eligible HDHP coverage during a family-coverage month share one combined family HSA limit ($8,550 in 2025; $8,750 in 2026). Enter the share allocated to your spouse.\nExample: Enter $0.00 if all 2025 family-limit contributions went into your HSA.",
            QuestionKind::Money,
        ),
        (
            "us.hsa.taxpayer.is_family_allocation_confirmed",
            "Both spouses agree to your family HSA limit share",
            "Confirm that you and your spouse agree on your share of the shared family HSA limit on Form 8889 Line 6.\nExample: Check this box once both spouses agree to the split.",
            QuestionKind::Bool,
        ),
        (
            "us.hsa.spouse.is_family_allocation_confirmed",
            "Both spouses agree to spouse's family HSA limit share",
            "Confirm that you and your spouse agree on your spouse's share of the shared family HSA limit on Form 8889 Line 6.\nExample: Check this box once both spouses agree to the split.",
            QuestionKind::Bool,
        ),
    ];
    for (fact, label, help, kind) in items {
        if let Some(q) = interview.get_question_mut(fact) {
            q.label = label.into();
            q.help = Some(help.into());
            q.kind = kind;
            q.stage = Some("deductions".into());
            q.topic = Some("hsa".into());
        }
    }
}

fn enrich_federal_plain_help(interview: &mut InterviewRegistry) {
    let fed_help: &[(&str, &str)] = &[
        (
            "us.filing_status",
            "Select the filing status that matches your marital status on December 31 and household situation (Single, Married Filing Jointly, Married Filing Separately, Head of Household, or Qualifying Surviving Spouse).\nExample: Most married couples save the most by choosing \"Married Filing Jointly\".",
        ),
        (
            "us.scha.mortgage.no_interest",
            "Check Yes only if you paid no deductible home mortgage interest during the year (leave blank if you have a Form 1098 or mortgage interest).\nExample: Leave unanswered if you entered Form 1098 mortgage interest.",
        ),
        (
            "us.scha.mortgage.no_points",
            "Check Yes only if you paid no deductible mortgage or refinance discount points during the year.\nExample: Leave unanswered if you added points in the Mortgage Points modal.",
        ),
        (
            "us.scha.charity.unsupported_category1",
            "Qualified conservation contributions (such as easements donating land-preservation rights) subject to the 50% AGI limit (IRS Pub. 526 Line 1). Most filers leave this $0.\nExample: Leave blank ($0.00) unless you donated a qualified conservation easement.",
        ),
        (
            "us.scha.charity.unsupported_category2",
            "Qualified farmer or rancher conservation contributions eligible for the 100% AGI limit (IRS Pub. 526 Line 2). Most filers leave this $0.\nExample: Leave blank ($0.00) unless you are a qualifying farmer/rancher donating a conservation easement.",
        ),
        (
            "us.scha.charity.unsupported_category4",
            "Capital gain property donated \"for the use of\" (in trust for, rather than directly to) a charity, subject to the 20% AGI limit (IRS Pub. 526 Line 4).\nExample: Leave blank ($0.00) for ordinary donations to charities like Goodwill or the Red Cross.",
        ),
        (
            "us.scha.charity.unsupported_category5",
            "Other property donated \"for the use of\" a charity, subject to the 30% AGI limit (IRS Pub. 526 Line 5).\nExample: Leave blank ($0.00) for ordinary direct donations to 501(c)(3) charities.",
        ),
        (
            "us.capital.k1_short",
            "Net short-term capital gain or loss (held 1 year or less) passed through from a partnership, S-corp, or trust on Schedule K-1 (Box 8 / Box 3). Enter a negative number for a loss.\nExample: Leave blank ($0.00) if you did not receive a Schedule K-1 with short-term capital gains/losses.",
        ),
        (
            "us.capital.k1_long",
            "Net long-term capital gain or loss (held more than 1 year) passed through from a partnership, S-corp, or trust on Schedule K-1 (Box 9a / Box 4a). Enter a negative number for a loss.\nExample: Leave blank ($0.00) if you did not receive a Schedule K-1 with long-term capital gains/losses.",
        ),
        (
            "us.capital.other_short",
            "Short-term capital gains or losses (held 1 year or less) from other schedules like Form 6781 (regulated futures), Form 8824, or Form 4684 not already on a 1099-B.\nExample: Leave blank ($0.00) if all your stock/crypto sales are on Form 1099-B or Capital Sales.",
        ),
        (
            "us.capital.other_long",
            "Long-term capital gains or losses (held more than 1 year) from other schedules like Form 6781, Form 8824, or Form 4684 not already on a 1099-B.\nExample: Leave blank ($0.00) if all your stock/crypto sales are on Form 1099-B or Capital Sales.",
        ),
        (
            "us.prior.agi_2024",
            "Adjusted Gross Income (AGI) from your 2024 Form 1040 Line 11. Used to check the Form 2210 underpayment penalty safe harbor (100% of prior tax, or 110% if 2024 AGI exceeded $150,000 / $75,000 MFS).\nExample: Enter $120,000.00 if your 2024 Form 1040 Line 11 was $120,000.",
        ),
        (
            "us.prior.tax_2024",
            "Total tax from your 2024 Form 1040 Line 24 (after nonrefundable credits, before payments/withholding). Used for the Form 2210 underpayment penalty safe harbor.\nExample: Enter $14,500.00 if your 2024 Form 1040 Line 24 was $14,500.",
        ),
        (
            "us.prior.no_tax_liability_2024",
            "Choose Yes only if your 2024 federal return had $0 total tax (Line 24) and you were a U.S. citizen/resident all year — which exempts you from Form 2210 underpayment penalties.\nExample: Most working filers choose \"No\".",
        ),
        (
            "us.prior.tax_2025",
            "Total tax from your 2025 Form 1040 Line 24. Used on TY2026 returns to compute the Form 2210 underpayment penalty safe harbor.\nExample: Enter $14,500.00 if your 2025 Form 1040 Line 24 was $14,500.",
        ),
        (
            "us.hsa.taxpayer.contributions",
            "Direct after-tax contributions YOU made to your Health Savings Account (not through payroll and NOT included in W-2 Box 12 Code W).\nExample: Enter $1,000.00 if you transferred $1,000 from your checking account directly into your HSA.",
        ),
        (
            "us.hsa.spouse.contributions",
            "Direct after-tax contributions YOUR SPOUSE made to their Health Savings Account (not through payroll and NOT included in W-2 Box 12 Code W).\nExample: Enter $0.00 if all your spouse's HSA deposits were through employer payroll (W-2 Code W).",
        ),
        (
            "us.hsa.taxpayer.family_allocation",
            "Married spouses who both have eligible HDHP coverage during a family-coverage month share one combined family HSA limit ($8,550 in 2025; $8,750 in 2026). Enter the share allocated to YOUR HSA on Form 8889 Line 6 (excluding any age 55+ $1,000 catch-up, which stays separate on Line 7).\nExample: Enter $8,550.00 if only you contributed to an HSA for 2025 and your spouse contributed $0.00.",
        ),
        (
            "us.hsa.spouse.family_allocation",
            "Married spouses who both have eligible HDHP coverage during a family-coverage month share one combined family HSA limit ($8,550 in 2025; $8,750 in 2026). Enter the share allocated to YOUR SPOUSE'S HSA on Form 8889 Line 6 (excluding any age 55+ $1,000 catch-up).\nExample: Enter $0.00 if all family-limit contributions went into your HSA.",
        ),
        (
            "us.hsa.taxpayer.is_family_allocation_confirmed",
            "Confirm that you and your spouse both agree on how to divide the shared family HSA contribution limit on Form 8889 Line 6. Your two shares must add up to the shared family limit.\nExample: Check this box once both spouses agree (for example, $8,550 to you and $0 to your spouse).",
        ),
        (
            "us.hsa.spouse.is_family_allocation_confirmed",
            "Confirm that you and your spouse both agree on how to divide the shared family HSA contribution limit on Form 8889 Line 6. Your two shares must add up to the shared family limit.\nExample: Check this box once both spouses agree (for example, $8,550 to you and $0 to your spouse).",
        ),
        (
            "us.retirement.taxpayer.early_taxable",
            "Taxable portion of early withdrawals taken before age 59½ from your non-SIMPLE retirement accounts (401(k), Traditional IRA) that do NOT qualify for a Form 5329 penalty exception (10% penalty applies).\nExample: Enter $0.00 if you had no early withdrawals or only did a direct rollover (Code G/H).",
        ),
        (
            "us.retirement.spouse.early_taxable",
            "Taxable portion of early withdrawals taken before age 59½ from your spouse's non-SIMPLE retirement accounts that do NOT qualify for a Form 5329 penalty exception.\nExample: Enter $0.00 if your spouse had no early retirement withdrawals.",
        ),
        (
            "us.retirement.taxpayer.simple_early_taxable",
            "Taxable portion of early withdrawals taken within the first 2 years of participating in your SIMPLE IRA (subject to a 25% Form 5329 additional tax instead of 10%).\nExample: Enter $0.00 unless you withdrew from a brand-new SIMPLE IRA.",
        ),
        (
            "us.retirement.spouse.simple_early_taxable",
            "Taxable portion of early withdrawals taken within the first 2 years of participating in your spouse's SIMPLE IRA (25% Form 5329 additional tax).\nExample: Enter $0.00 unless your spouse withdrew from a brand-new SIMPLE IRA.",
        ),
        (
            "us.ss.has_excluded_income",
            "Choose Yes only if you excluded foreign earned income (Form 2555), savings bond education interest (Form 8815), employer adoption benefits (Form 8839), or Puerto Rico income when calculating taxable Social Security.\nExample: Most filers choose \"No\".",
        ),
        (
            "us.overtime.w2_box1_qualified",
            "Only the extra half-time overtime PREMIUM (not the entire overtime check) paid for FLSA-required hours over 40/week and included in W-2 Box 1 (Schedule 1-A, IRC § 225).\nExample: If regular pay is $20/hr and overtime is $30/hr for 100 hours ($3,000 total), enter $1,000.00 (100 hrs × the extra $10/hr).",
        ),
        (
            "us.overtime.1099_qualified",
            "Qualified FLSA half-time overtime premium reported on a Form 1099 (if applicable under Schedule 1-A, IRC § 225).\nExample: Leave blank ($0.00) if all overtime was paid through a regular W-2 job.",
        ),
        (
            "us.tips.trade_or_business",
            "Voluntary tips received directly in your own business or gig work (not reported on a W-2) in an IRS-listed tipped occupation (Schedule 1-A, IRC § 224).\nExample: Leave blank ($0.00) if all your tips were reported on W-2s.",
        ),
        (
            "us.tips.trade_or_business_net_income",
            "Net profit from that tipped trade or business before claiming the qualified tips deduction (the deduction cannot exceed your business's net income).\nExample: Enter $12,000.00 if your self-employed tipped business netted $12,000 before this deduction.",
        ),
        (
            "us.taxpayer.is_eligible_educator",
            "Choose Yes if you were a K–12 teacher, instructor, counselor, principal, or aide who worked at least 900 hours in a school during the school year.\nExample: Choose \"No\" if you did not work 900+ hours in a K–12 school.",
        ),
        (
            "us.taxpayer.educator_expenses",
            "Out-of-pocket classroom supplies, books, software, or PPE you paid for yourself as an eligible K–12 educator (up to $300 per eligible educator, Schedule 1 Line 11).\nExample: Enter $250.00 if you spent $250 on classroom books and markers not reimbursed by your school.",
        ),
        (
            "us.spouse.is_eligible_educator",
            "Choose Yes if your spouse was a K–12 teacher, instructor, counselor, principal, or aide who worked at least 900 hours in a school during the school year.\nExample: Choose \"No\" if your spouse did not work 900+ hours in a K–12 school.",
        ),
        (
            "us.spouse.educator_expenses",
            "Out-of-pocket classroom supplies, books, software, or PPE your spouse paid for themselves as an eligible K–12 educator (up to $300 per eligible educator).\nExample: Enter $300.00 if your spouse spent $350 on unreimbursed classroom supplies.",
        ),
        (
            "us.f8880.has_foreign_agi_adjustment",
            "Choose Yes only if you excluded foreign earned income (Form 2555) or territory income, which must be added back to calculate Modified AGI for the Saver's Credit (Form 8880).\nExample: Most U.S.-based filers choose \"No\".",
        ),
    ];
    for &(fact, help) in fed_help {
        patch_help_if_boilerplate(interview, fact, help);
    }
}

fn enrich_ny_and_il_plain_help(interview: &mut InterviewRegistry) {
    let ny_help: &[(&str, &str)] = &[
        (
            "ny.residency",
            "Choose whether you lived in New York State all year (Form IT-201), moved into or out of NY during the year (part-year, Form IT-203), or lived outside NY while earning NY-source income (nonresident, Form IT-203).\nExample: Choose \"Full-year resident\" if your permanent home was in New York all year.",
        ),
        (
            "ny.filing_status",
            "Your New York State filing status normally matches your federal filing status (Single, Married Filing Jointly, Married Filing Separately, Head of Household, or Qualifying Surviving Spouse).\nExample: Choose \"Married filing jointly\" if you file jointly federally.",
        ),
        (
            "ny.county",
            "Enter the New York State county where you maintained your permanent home on December 31 (Form IT-201 header).\nExample: Enter \"New York\", \"Kings\", \"Queens\", \"Nassau\", or \"Westchester\".",
        ),
        (
            "ny.school_district.name",
            "Enter the name of your public school district as of December 31 (found on your NY property tax bill or tax.ny.gov school district lookup). Required even if you have no children in school.\nExample: Enter \"New York City\" or \"Yonkers\".",
        ),
        (
            "ny.school_district.code",
            "Enter your 3-digit NYSED school district code (found on your NY property tax bill or Form IT-201 instructions).\nExample: Enter \"001\" for New York City or \"716\" for Yonkers.",
        ),
        (
            "ny.sales_use_tax",
            "Enter New York sales or compensating use tax owed on untaxed out-of-state or online purchases brought into New York (Form IT-201 Line 59). Enter $0.00 if all your purchases already charged NY sales tax.\nExample: Enter $0.00 if major online stores collected NY sales tax on all your orders.",
        ),
        (
            "ny.deduction_choice",
            "Choose whether to claim the New York standard deduction or itemize deductions on Form IT-196. You may itemize in New York even if you took the federal standard deduction.\nExample: Most filers without large mortgage, property tax, or charity deductions choose \"Standard\".",
        ),
        (
            "ny.nyc.full_year_resident",
            "Choose Yes if your permanent home was inside New York City's five boroughs (Manhattan, Brooklyn, Queens, Bronx, or Staten Island) for the entire year.\nExample: Choose \"No\" if you lived outside NYC (e.g., Long Island, Westchester, or upstate NY).",
        ),
        (
            "ny.nyc.living_quarters",
            "Choose Yes if you or your spouse maintained a home, apartment, or living quarters in New York City during the year — even if your permanent home (domicile) was elsewhere.\nExample: Choose \"No\" if you did not rent or own a place to live in NYC.",
        ),
        (
            "ny.nyc.days_spent",
            "If you maintained living quarters in NYC but claim a different domicile, enter the number of days you were physically present in NYC (184+ days can make you a statutory NYC resident).\nExample: Enter 0 if you had no NYC living quarters.",
        ),
        (
            "ny.nyc.months_lived_taxpayer",
            "Number of months you (the primary taxpayer) lived in New York City during the year (0–12).\nExample: Enter 12 if you lived in NYC all year, or 0 if not.",
        ),
        (
            "ny.nyc.months_lived_spouse",
            "Number of months your spouse lived in New York City during the year (0–12).\nExample: Enter 12 if your spouse lived in NYC all year, or 0 if not.",
        ),
        (
            "ny.nyc.spouse_full_year_resident",
            "Choose Yes if your spouse lived inside New York City's five boroughs for the entire tax year.\nExample: Choose \"No\" if your spouse lived outside NYC.",
        ),
        (
            "ny.nyc.joint_mixed_residency",
            "Select this only on a joint return when one spouse lived in NYC for a different residency period than the other.\nExample: Leave unset if both spouses had the same NYC residency status.",
        ),
        (
            "ny.nyc.months",
            "Number of months of NYC residency during the year (Form IT-201 / IT-360.1).\nExample: Enter 12 for full-year NYC residency or 0 for none.",
        ),
        (
            "ny.nyc_residency",
            "Select your New York City residency status (full-year resident, part-year resident, or nonresident).\nExample: Choose \"Nonresident\" if you lived outside NYC all year.",
        ),
        (
            "ny.nyc_resident",
            "Select whether you were a full-year, part-year, or nonresident of New York City.\nExample: Choose \"Nonresident\" if you lived outside the five boroughs.",
        ),
        (
            "ny.nyc.resident_tax",
            "New York City resident income tax amount (computed automatically unless overriding on Form IT-201).\nExample: Leave blank to calculate automatically.",
        ),
        (
            "ny.nyc.eic",
            "New York City Earned Income Credit amount (computed automatically from Form IT-215 if eligible).\nExample: Leave blank to calculate automatically.",
        ),
        (
            "ny.nyc.eic_it215",
            "NYC Earned Income Credit from Form IT-215 (only needed when overriding the computed figure).\nExample: Leave blank unless entering a Form IT-215 override.",
        ),
        (
            "ny.nyc.tax_elimination_credit",
            "New York City Tax Elimination Credit (computed automatically for eligible NYC residents).\nExample: Leave blank to calculate automatically.",
        ),
        (
            "ny.nyc.tax_elimination_credit_it270",
            "New York City Tax Elimination Credit amount from Form IT-270 if overriding.\nExample: Leave blank unless filing Form IT-270.",
        ),
        (
            "ny.nyc.ubt_credit_it219",
            "NYC Unincorporated Business Tax (UBT) Credit from Form IT-219 for partners or sole proprietors who paid NYC UBT.\nExample: Enter $0.00 unless you have a Form IT-219 credit.",
        ),
        (
            "ny.yonkers.full_year_resident",
            "Choose Yes if your permanent home was inside the City of Yonkers for the entire tax year.\nExample: Choose \"No\" if you lived anywhere outside Yonkers.",
        ),
        (
            "ny.yonkers.living_quarters",
            "Choose Yes if you or your spouse maintained a home or apartment inside the City of Yonkers during the year.\nExample: Choose \"No\" if you did not live in Yonkers.",
        ),
        (
            "ny.yonkers.maintained_quarters",
            "Indicates whether living quarters were maintained in Yonkers during the tax year.\nExample: Leave blank ($0.00) if you lived outside Yonkers.",
        ),
        (
            "ny.yonkers.worked_in_yonkers",
            "Choose Yes only if you lived outside Yonkers but earned wages or self-employment income inside the City of Yonkers (Form Y-203 nonresident earnings tax).\nExample: Choose \"No\" if you did not work in Yonkers.",
        ),
        (
            "ny.yonkers.wages",
            "Wages earned for work performed inside the City of Yonkers while a nonresident (Form Y-203).\nExample: Enter $0.00 if you did not work in Yonkers.",
        ),
        (
            "ny.yonkers.withholding",
            "City of Yonkers tax withheld on your W-2 (Box 19 local tax).\nExample: Enter $0.00 if your W-2 shows no Yonkers tax withheld.",
        ),
        (
            "ny.yonkers_tax_withheld",
            "Total City of Yonkers local tax withheld reported on your W-2(s).\nExample: Enter $0.00 if you had no Yonkers withholding.",
        ),
        (
            "ny.yonkers.months_lived_taxpayer",
            "Number of months you (the primary taxpayer) lived in Yonkers during the year (0–12).\nExample: Enter 0 if you lived outside Yonkers.",
        ),
        (
            "ny.yonkers.months_lived_spouse",
            "Number of months your spouse lived in Yonkers during the year (0–12).\nExample: Enter 0 if your spouse lived outside Yonkers.",
        ),
        (
            "ny.yonkers.joint_mixed_residency",
            "Select only on a joint return when spouses had different Yonkers residency periods.\nExample: Leave unset if neither spouse lived in Yonkers.",
        ),
        (
            "ny.yonkers.part_year",
            "Part-year Yonkers resident income tax surcharge amount (Form IT-360.1).\nExample: Leave blank ($0.00) unless you moved into or out of Yonkers mid-year.",
        ),
        (
            "ny.yonkers.resident_surcharge",
            "Yonkers resident income tax surcharge (computed automatically from your NY tax if you lived in Yonkers).\nExample: Leave blank to calculate automatically.",
        ),
        (
            "ny.yonkers_resident_surcharge",
            "Yonkers resident income tax surcharge (Form IT-201 Line 55).\nExample: Leave blank to calculate automatically.",
        ),
        (
            "ny.yonkers.nonresident_earnings_tax_y203",
            "Yonkers nonresident earnings tax from Form Y-203 (for nonresidents who worked inside Yonkers).\nExample: Enter $0.00 unless you worked in Yonkers while living elsewhere.",
        ),
        (
            "ny.yonkers_nonresident_earnings_tax",
            "Yonkers nonresident earnings tax (Form Y-203 / IT-201 Line 56).\nExample: Enter $0.00 unless you worked in Yonkers while living elsewhere.",
        ),
        (
            "ny.mctmt.zone1.taxpayer_earnings",
            "Your net self-employment earnings in MCTMT Zone 1 (NYC's 5 boroughs) for the Metropolitan Commuter Transportation Mobility Tax.\nExample: Enter $0.00 unless you were self-employed in NYC.",
        ),
        (
            "ny.mctmt.zone1.spouse_earnings",
            "Your spouse's net self-employment earnings in MCTMT Zone 1 (NYC's 5 boroughs).\nExample: Enter $0.00 unless your spouse was self-employed in NYC.",
        ),
        (
            "ny.mctmt.zone1_net_earnings",
            "Total net self-employment earnings in MCTMT Zone 1 (NYC's 5 boroughs).\nExample: Enter $0.00 if you have no self-employment earnings in NYC.",
        ),
        (
            "ny.mctmt_zone1_net_earnings",
            "Total net self-employment earnings in MCTMT Zone 1 (NYC's 5 boroughs).\nExample: Enter $0.00 if you have no self-employment earnings in NYC.",
        ),
        (
            "ny.mctmt.zone2.taxpayer_earnings",
            "Your net self-employment earnings in MCTMT Zone 2 (Dutchess, Nassau, Orange, Putnam, Rockland, Suffolk, or Westchester counties).\nExample: Enter $0.00 unless you were self-employed in those counties.",
        ),
        (
            "ny.mctmt.zone2.spouse_earnings",
            "Your spouse's net self-employment earnings in MCTMT Zone 2 counties.\nExample: Enter $0.00 unless your spouse was self-employed in Zone 2.",
        ),
        (
            "ny.mctmt.zone2_net_earnings",
            "Total net self-employment earnings in MCTMT Zone 2 counties.\nExample: Enter $0.00 if you have no self-employment earnings in Zone 2.",
        ),
        (
            "ny.mctmt_zone2_net_earnings",
            "Total net self-employment earnings in MCTMT Zone 2 counties.\nExample: Enter $0.00 if you have no self-employment earnings in Zone 2.",
        ),
        (
            "ny.it209.claim_credit",
            "Choose Yes to claim the Noncustodial Parent New York State Earned Income Credit (Form IT-209) if you paid child support under a court order for a minor child.\nExample: Most filers choose \"No\".",
        ),
        (
            "ny.it213.claim_credit",
            "Choose Yes to claim the Empire State Child Credit (Form IT-213) if you have qualifying children on your New York return.\nExample: Choose \"Yes\" if you have a qualifying child under age 17 (or check IT-213 age rules).",
        ),
        (
            "ny.it214.claim_credit",
            "Choose Yes to claim the New York Real Property Tax Credit (Form IT-214) if your household gross income was low and you paid NY rent or property taxes.\nExample: Most higher-income filers choose \"No\".",
        ),
        (
            "ny.it215.claim_credit",
            "Choose Yes to claim the New York State Earned Income Credit (Form IT-215), which mirrors a percentage of your federal Earned Income Credit.\nExample: Choose \"No\" if you are not eligible for the federal EIC.",
        ),
        (
            "ny.it216.claim_credit",
            "Choose Yes to claim the New York Child and Dependent Care Credit (Form IT-216) if you paid daycare/care expenses so you could work.\nExample: Choose \"Yes\" if you claimed federal Form 2441 child care expenses.",
        ),
        (
            "ny.it272.claim_credit",
            "Choose Yes to claim the New York College Tuition Credit or itemized deduction (Form IT-272) for qualified undergraduate tuition paid at an eligible college.\nExample: Choose \"Yes\" if you paid college tuition (Form 1098-T) as a full-year NY resident.",
        ),
        (
            "ny.nys_529_contributions",
            "Enter your contributions to New York's 529 College Savings Program this year (up to $5,000 single / $10,000 MFJ deductible on Form IT-201 Line 30).\nExample: Enter $4,000.00 if you contributed $4,000 to a NY 529 plan.",
        ),
        (
            "ny.pension_nys_govt",
            "Enter taxable pensions or annuities received from New York State, local governments, or the federal government (100% exempt from NY state income tax on Form IT-201 Line 26).\nExample: Enter $0.00 if you had no government pension income.",
        ),
        (
            "ny.us_obligation_interest",
            "Enter interest from U.S. government bonds or Treasury bills/notes (such as 1099-INT Box 3) that is exempt from New York State income tax (Form IT-201 Line 28).\nExample: Enter $500.00 if you earned $500 in U.S. Treasury interest.",
        ),
        (
            "ny.it203.required",
            "Indicates whether Form IT-203 (New York Nonresident and Part-Year Resident return) is required instead of Form IT-201.\nExample: Choose \"No\" for full-year New York residents.",
        ),
        (
            "ny.it203.item_b",
            "For Form IT-203 filers, answer Yes if you itemized deductions (Schedule A) on your federal Form 1040 return.\nExample: Choose \"No\" if you took the federal standard deduction.",
        ),
        (
            "ny.it203.item_g_status_tp",
            "For Form IT-203 filers, select the primary taxpayer's New York residency status on December 31.\nExample: Choose \"Nonresident\" if you moved out of NY before December 31.",
        ),
        (
            "ny.it203.item_g_date_tp",
            "For part-year residents on Form IT-203, enter the date you moved into or out of New York State.\nExample: Enter 08/15/2025 if you moved out of NY on August 15, 2025.",
        ),
        (
            "ny.it203.item_h_days",
            "For nonresidents on Form IT-203, enter the number of days you were physically present in New York State during the year.\nExample: Enter 12 if you spent 12 days in NY for work or travel.",
        ),
        // TY2026 NY additions
        (
            "ny.wages.resident_period",
            "Enter the portion of your W-2 wages earned while living in New York as a part-year resident (Form IT-203).\nExample: Leave blank ($0.00) if you lived in NY all year.",
        ),
        (
            "ny.it203.l1.nys_override",
            "Optional manual override for New York-source W-2 wages on Form IT-203 Line 1.\nExample: Leave blank to compute automatically from your W-2s.",
        ),
        (
            "ny.mfs_spouse_itemizes",
            "If filing Married Filing Separately in New York, answer Yes if your spouse itemized deductions on their NY return (both spouses must use the same deduction method).\nExample: Choose \"No\" if your spouse takes the standard deduction.",
        ),
        (
            "ny.bond_interest_non_ny",
            "Enter tax-exempt interest from municipal bonds issued by states OTHER than New York — taxable on your New York return (Form IT-201 Line 20).\nExample: Enter $300.00 if you earned $300 in California muni bond interest.",
        ),
        (
            "ny.public_employee_414h",
            "Enter New York public employee 414(h) retirement contributions shown in W-2 Box 14 (added back on Form IT-201 Line 21).\nExample: Enter $0.00 if your W-2 Box 14 does not show 414(h).",
        ),
        (
            "ny.pension_exclusion_taxpayer",
            "Your qualifying private pension/annuity exclusion (up to $20,000 if age 59½ or older on Form IT-201 Line 29).\nExample: Enter $0.00 if you are under age 59½ or had no private pension.",
        ),
        (
            "ny.pension_exclusion_spouse",
            "Your spouse's qualifying private pension/annuity exclusion (up to $20,000 if age 59½ or older on Form IT-201 Line 29).\nExample: Enter $0.00 if your spouse had no qualifying private pension.",
        ),
        (
            "ny.it213.l1",
            "Empire State Child Credit qualifying child count or base line (Form IT-213 Line 1).\nExample: Leave blank or enter 0 if not claiming Form IT-213.",
        ),
        (
            "ny.it213.l3",
            "Empire State Child Credit qualifying children under age 4 (Form IT-213 Line 3).\nExample: Enter 0 if you have no qualifying children under age 4.",
        ),
        (
            "ny.it215.l10",
            "New York State Earned Income Credit base amount (Form IT-215 Line 10).\nExample: Leave blank to compute automatically from your federal EIC.",
        ),
        (
            "ny.estimated_payments_made",
            "Total New York State quarterly estimated tax payments (Form IT-2105) paid directly to NYS Tax Dept. — do NOT include W-2 withholding.\nExample: Enter $2,000.00 if you paid four $500 estimated payments.",
        ),
        (
            "ny.prior_year_overpayment_applied",
            "Prior-year New York State refund amount you elected to apply toward this year's estimated tax.\nExample: Enter $0.00 if you received your full prior-year refund.",
        ),
        (
            "ny.extension_payment_it370",
            "Payment you sent with Form IT-370 when requesting an automatic extension to file your New York return.\nExample: Enter $0.00 if you did not file Form IT-370.",
        ),
    ];
    for &(fact, help) in ny_help {
        patch_help_if_boilerplate(interview, fact, help);
    }

    let il_help: &[(&str, &str)] = &[
        (
            "il.residency",
            "Choose whether you lived in Illinois for the entire year (Form IL-1040), moved into or out of Illinois mid-year (part-year), or lived outside Illinois while earning IL-source income (nonresident).\nExample: Choose \"Full-year resident\" if your permanent home was in Illinois all year.",
        ),
        (
            "il.estimated_payments",
            "Enter total Illinois quarterly estimated tax payments (Form IL-1040-ES) paid directly — do NOT include W-2 Box 17 Illinois withholding.\nExample: Enter $0.00 if all your IL tax was withheld from paychecks.",
        ),
        (
            "il.other_state_credit_claimed",
            "Choose Yes only if you paid income tax to another state on the same income taxed by Illinois and are claiming Schedule CR.\nExample: Most single-state Illinois residents choose \"No\".",
        ),
        (
            "il.use_tax.method",
            "Illinois use tax applies to physical items bought out-of-state or online without Illinois sales tax. Most people owe $0 because major retailers collect IL sales tax at checkout.\nExample: Choose \"No use tax\" ($0) if all your online orders charged Illinois sales tax.",
        ),
        (
            "il.use_tax.amount",
            "Enter the exact Illinois use tax owed from the IL-1040 Use Tax (UT) Worksheet if you chose the exact worksheet method.\nExample: Enter $62.50 if you bought an untaxed $1,000 item at a 6.25% rate.",
        ),
        (
            "il.retirement.govt_plan_wages",
            "Enter taxable retirement distributions from government/qualified plans eligible for subtraction on Illinois Form IL-1040 Line 5 (most retirement income is tax-free in IL).\nExample: Enter $0.00 if you had no retirement distributions.",
        ),
        (
            "il.retirement.nonqualified_subtraction_excluded",
            "Choose Yes if you had early or nonqualified distributions that do not qualify for Illinois's retirement income subtraction.\nExample: Most filers choose \"No\".",
        ),
        (
            "il.schm.l22.excluded",
            "Illinois Schedule M Line 22 subtractions for specialized federally taxed items exempt in Illinois. Most filers leave this $0.\nExample: Enter $0.00 unless you qualify for a Schedule M Line 22 subtraction.",
        ),
        (
            "il.il_refund_in_sch1_l1",
            "Enter any Illinois state income tax refund that was reported as taxable income on your federal Schedule 1 Line 1 (subtracted on IL-1040).\nExample: Enter $0.00 if you took the federal standard deduction last year.",
        ),
        (
            "il.other_state_refund_in_sch1_l1",
            "Enter any other state's income tax refund included on your federal Schedule 1 Line 1.\nExample: Enter $0.00 if you had no taxable state refund on Schedule 1 Line 1.",
        ),
        (
            "il.schicr.claimed",
            "Choose Yes to claim the Illinois Property Tax Credit or K–12 Education Expense Credit on Schedule ICR.\nExample: Choose \"Yes\" if you paid IL property taxes on your main home.",
        ),
        (
            "il.eitc.claimed",
            "Choose Yes to claim the Illinois Earned Income Credit (a percentage of your federal Earned Income Credit).\nExample: Choose \"No\" if you do not qualify for the federal EIC.",
        ),
        (
            "il.refund.apply_to_estimated_tax",
            "Enter any portion of your Illinois refund you want applied to next year's estimated tax instead of refunded to you.\nExample: Enter $0.00 to receive your full refund.",
        ),
    ];
    for &(fact, help) in il_help {
        patch_help_if_boilerplate(interview, fact, help);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AddDocumentRequest, GetInterviewRequest, NewReturnRequest, Session, SetFactRequest,
    };
    use std::collections::BTreeMap;

    #[test]
    fn ira_and_backdoor_questions_order_taxpayer_before_spouse_and_hide_spouse_on_single() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .expect("create session");
        session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("mfj")),
            })
            .expect("set mfj");

        let page = session
            .get_interview(GetInterviewRequest {
                section: Some("federal".into()),
            })
            .expect("get federal interview");
        let tp_contrib_pos = page
            .questions
            .iter()
            .position(|q| q.fact == "us.ira_contributions.taxpayer")
            .expect("taxpayer IRA contribution question visible");
        let sp_contrib_pos = page
            .questions
            .iter()
            .position(|q| q.fact == "us.ira_contributions.spouse")
            .expect("spouse IRA contribution question visible on MFJ");
        let tp_basis_pos = page
            .questions
            .iter()
            .position(|q| q.fact == "us.ira.taxpayer.prior_basis")
            .expect("taxpayer prior_basis visible");
        let sp_basis_pos = page
            .questions
            .iter()
            .position(|q| q.fact == "us.ira.spouse.prior_basis")
            .expect("spouse prior_basis visible on MFJ");

        assert!(tp_contrib_pos < sp_contrib_pos);
        assert!(tp_basis_pos < sp_basis_pos);
        assert!(!page.questions[tp_contrib_pos].advanced);
        assert!(!page.questions[tp_basis_pos].advanced);
        assert_eq!(
            page.questions[tp_contrib_pos].topic.as_deref(),
            Some("retirement_contrib")
        );
        assert_eq!(
            page.questions[tp_basis_pos].topic.as_deref(),
            Some("retirement_contrib")
        );

        session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .expect("set single");
        let single_page = session
            .get_interview(GetInterviewRequest {
                section: Some("federal".into()),
            })
            .expect("get single interview");
        assert!(
            !single_page
                .questions
                .iter()
                .any(|q| q.fact == "us.ira_contributions.spouse")
        );
    }

    #[test]
    fn dual_mfj_backdoor_roth_and_mega_backdoor_compute_zero_taxable_conversion() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .expect("create session");

        for (id, value) in [
            ("us.filing_status", serde_json::json!("mfj")),
            ("us.taxpayer.dob", serde_json::json!("1990-01-01")),
            ("us.spouse.dob", serde_json::json!("1990-01-01")),
            (
                "us.ira_contributions.taxpayer",
                serde_json::json!("7000.00"),
            ),
            ("us.ira_contributions.spouse", serde_json::json!("7000.00")),
            ("us.ira.taxpayer.prior_basis", serde_json::json!("0.00")),
            ("us.ira.spouse.prior_basis", serde_json::json!("0.00")),
            ("us.ira.taxpayer.year_end_value", serde_json::json!("0.00")),
            ("us.ira.spouse.year_end_value", serde_json::json!("0.00")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .expect("set fact");
        }

        // High-income W-2s (covered by workplace plan, above IRA deduction phaseout)
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "150000.00".into()),
                    ("13.retirement".into(), "true".into()),
                ]),
            })
            .expect("add tp w2");
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "spouse".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "150000.00".into()),
                    ("13.retirement".into(), "true".into()),
                ]),
            })
            .expect("add sp w2");

        // Two Backdoor Roth 1099-Rs (taxpayer + spouse)
        for owner in ["taxpayer", "spouse"] {
            session
                .add_document(AddDocumentRequest {
                    kind: "1099-r".into(),
                    owner: owner.into(),
                    boxes: BTreeMap::from([
                        ("1".into(), "7000.00".into()),
                        ("2a".into(), "7000.00".into()),
                        ("7".into(), "2".into()),
                        ("7.ira_sep_simple".into(), "true".into()),
                        ("is_conversion".into(), "true".into()),
                    ]),
                })
                .expect("add backdoor 1099-r");
        }

        // One Mega Backdoor Roth 401(k) direct rollover 1099-R
        session
            .add_document(AddDocumentRequest {
                kind: "1099-r".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "30000.00".into()),
                    ("2a".into(), "0.00".into()),
                    ("5".into(), "30000.00".into()),
                    ("7".into(), "G".into()),
                    ("7.ira_sep_simple".into(), "false".into()),
                ]),
            })
            .expect("add mega backdoor 1099-r");

        assert_eq!(
            session
                .graph()
                .get_value("us.f8606.taxpayer.l16")
                .as_money(),
            Some(t4a_money::Money::from_dollars(7000))
        );
        assert_eq!(
            session.graph().get_value("us.f8606.spouse.l16").as_money(),
            Some(t4a_money::Money::from_dollars(7000))
        );
        assert_eq!(
            session
                .graph()
                .get_value("us.f8606.taxpayer.l18")
                .as_money(),
            Some(t4a_money::Money::ZERO)
        );
        assert_eq!(
            session.graph().get_value("us.f8606.spouse.l18").as_money(),
            Some(t4a_money::Money::ZERO)
        );
        assert_eq!(
            session.graph().get_value("us.f1040.l4a").as_money(),
            Some(t4a_money::Money::from_dollars(14000))
        );
        assert_eq!(
            session.graph().get_value("us.f1040.l4b").as_money(),
            Some(t4a_money::Money::ZERO)
        );
        assert_eq!(
            session.graph().get_value("us.f1040.l5a").as_money(),
            Some(t4a_money::Money::from_dollars(30000))
        );
        assert_eq!(
            session.graph().get_value("us.f1040.l5b").as_money(),
            Some(t4a_money::Money::ZERO)
        );
        assert_eq!(
            session
                .graph()
                .get_value("us.f5329.additional_tax")
                .as_money(),
            Some(t4a_money::Money::ZERO)
        );

        let ira_blocking: Vec<_> = session
            .get_diagnostics()
            .expect("get diagnostics")
            .into_iter()
            .filter(|d| {
                matches!(
                    d.severity,
                    t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
                ) && d.ids.iter().any(|id| {
                    id.starts_with("us.ira")
                        || id.starts_with("us.f8606")
                        || id.starts_with("us.1099-r")
                })
            })
            .collect();
        assert!(
            ira_blocking.is_empty(),
            "unexpected blocking IRA/1099-R diagnostics: {ira_blocking:?}"
        );
    }

    #[test]
    fn is_state_residency_fact_matches_non_us_two_letter_codes_only() {
        assert!(is_state_residency_fact("ca.residency"));
        assert!(is_state_residency_fact("ca.residency.status"));
        assert!(is_state_residency_fact("ny.residency"));
        assert!(is_state_residency_fact("il.residency"));
        assert!(!is_state_residency_fact("us.residency"));
        assert!(!is_state_residency_fact("us.residency.status"));
        assert!(!is_state_residency_fact("ca.residency.extra"));
        assert!(!is_state_residency_fact("ca.health_coverage.full_year"));
        assert!(!is_state_residency_fact("california.residency"));
        assert!(!is_state_residency_fact("CA.residency"));
    }

    #[test]
    fn state_residency_questions_are_marked_required_for_ty2025_and_ty2026() {
        let states_2025 = vec!["ca".to_string(), "ny".to_string(), "il".to_string()];
        let reg_2025 =
            crate::cached_session_interview(2025, &states_2025).expect("TY2025 interview registry");
        for fact in [
            "ca.residency.status",
            "ca.residency",
            "ny.residency",
            "il.residency",
        ] {
            let q = reg_2025
                .questions()
                .iter()
                .find(|q| q.fact == fact)
                .unwrap_or_else(|| panic!("expected question {fact} in TY2025"));
            assert!(q.required, "expected {fact} to be required in TY2025");
        }

        let states_2026 = vec!["ca".to_string()];
        let reg_2026 =
            crate::cached_session_interview(2026, &states_2026).expect("TY2026 interview registry");
        for fact in ["ca.residency.status", "ca.residency"] {
            let q = reg_2026
                .questions()
                .iter()
                .find(|q| q.fact == fact)
                .unwrap_or_else(|| panic!("expected question {fact} in TY2026"));
            assert!(q.required, "expected {fact} to be required in TY2026");
        }
    }

    #[test]
    fn no_boilerplate_or_missing_help_on_core_federal_ca_ny_il_questions() {
        for tax_year in [2025u32, 2026u32] {
            let mut session = Session::new();
            session
                .new_return(NewReturnRequest {
                    tax_year,
                    states: vec!["ca".into(), "ny".into(), "il".into()],
                })
                .expect("create session");

            // Check federal, california, new_york, and il core views
            for section in ["federal", "california", "new_york", "il"] {
                let page = session
                    .get_interview(GetInterviewRequest {
                        section: Some(section.into()),
                    })
                    .expect("get interview");
                for q in page.questions.iter().filter(|q| !q.advanced) {
                    let help = q.help.as_deref().unwrap_or("");
                    assert!(
                        !is_boilerplate_help(help),
                        "TY{tax_year} {section} {} has missing or boilerplate help: {help:?}",
                        q.fact
                    );
                }
            }

            // Also verify CA Use Tax worksheet follow-ups & part-year nonresident questions
            session
                .set_fact(SetFactRequest {
                    id: "ca.use_tax.method".into(),
                    value: Some(serde_json::json!("worksheet")),
                })
                .expect("set worksheet");
            session
                .set_fact(SetFactRequest {
                    id: "ca.residency.status".into(),
                    value: Some(serde_json::json!("part_year")),
                })
                .expect("set part_year");
            let ca_page = session
                .get_interview(GetInterviewRequest {
                    section: Some("california".into()),
                })
                .expect("get ca interview");
            for ws_fact in [
                "ca.use_tax.local_rate",
                "ca.use_tax.purchases_1000_or_more",
                "ca.use_tax.other_state_tax_paid",
                "ca.use_tax.purchases_under_1000",
            ] {
                if tax_year == 2025 {
                    let q = ca_page
                        .questions
                        .iter()
                        .find(|q| q.fact == ws_fact)
                        .unwrap_or_else(|| panic!("expected {ws_fact} visible on worksheet mode"));
                    assert!(!q.advanced, "expected {ws_fact} non-advanced");
                    assert!(
                        !is_boilerplate_help(q.help.as_deref().unwrap_or("")),
                        "TY{tax_year} {ws_fact} has boilerplate help: {:?}",
                        q.help
                    );
                }
            }
            for q in ca_page.questions.iter().filter(|q| !q.advanced) {
                let help = q.help.as_deref().unwrap_or("");
                assert!(
                    !is_boilerplate_help(help),
                    "TY{tax_year} california (worksheet+part_year) {} has boilerplate help: {help:?}",
                    q.fact
                );
            }
        }
    }
}
