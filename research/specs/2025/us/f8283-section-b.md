# Form 8283 (Section B) — Noncash Contributions Over $5,000 & Appraisal Rules — TY2025

| | |
|---|---|
| Form | `f8283` (Section B, Parts I–V) |
| Sources | `irs.f8283.2025`, `irs.i8283.2025`, `irs.p526.2025`, `irs.i1040sca.2025` |
| Author | Track A Spec Author, 2026-11-20 |
| Verifier | Track A Spec Verifier (2026-11-19 — independently verified against `irs.f8283.2025.pdf`, `irs.i8283.2025.pdf`, `irs.p526.2025.pdf`, `irs.i1040sca.2025.pdf`) |
| Scope | Extends [`f8283-charity-carryover.md`](f8283-charity-carryover.md) with TY2025 Form 8283 Section B (`us.f8283.b.*`): Section A vs. Section B routing (items or similar-item groups `> $5,000`, single clothing/household items `> $500` not in good used condition, publicly traded securities retained on Section A), Part I Property Type checkboxes (`a`–`l` / `b(1)`) and Line 3 rows `0..3` (`A`–`C` + continuation statement), Part II Partial Interests & Restricted Use (`l4a`–`l4e`, `l5a`–`l5c`), Part III Taxpayer Statement (`<= $500` items in a `> $5,000` group), Part IV Declaration of Appraiser, Part V Donee Acknowledgment (including unrelated-use basis cap and Form 1098-C vehicle rules), and explicit `Unsupported` / `Error` boundaries. |

---

## Scope & Relationship to Section A (`f8283-charity-carryover.md`)

1. **Coexistence with Section A:** Form 8283 Page 1 contains both **Section A** (`us.f8283.a.*`) and **Section B, Part I** (`us.f8283.b.l2.*`, `us.f8283.b.l3.*`), while Page 2 contains **Section B, Parts II–V**. A single return may report Section A items (e.g., publicly traded securities of any dollar amount, or unrelated noncash items `<= $5,000`) alongside Section B items (`> $5,000` appraised property) (`irs.f8283.2025` pp. 1–2; `irs.i8283.2025` pp. 2–3).
2. **Pre-limit aggregation into Schedule A:** Valid Section A claims and valid Section B claims combine to form `us.f8283.noncash_before_limits`, feeding the Schedule A percentage-limit categories (`ordinary_first`, `capital_gain_first`, `capital_gain_other`) and Worksheet 2 / FIFO carryover ledger (`us.scha.l12`, `us.scha.ws.charity_carryover.*`) specified in [`f8283-charity-carryover.md`](f8283-charity-carryover.md).
3. **Separate Section B form per donee and per unrelated item (`irs.i8283.2025` pp. 2, 8–9):** A separate Form 8283 Section B is required for each donee organization and for each item of property that is not part of a group of similar items given to the same donee. Within a single donee and a single group of similar items (e.g., rare books donated to one library), multiple rows (`0..3`, i.e., `0..=2` on Page 1 rows `A`–`C` plus row `3` continuation) appear on the same Section B. Single-Section-B scope uses `us.f8283.b.*`; returns requiring multiple separate Section B forms (multiple `> $5,000` donees or multiple unrelated `> $5,000` items) emit `Unsupported` until multi-instance Section B (`us.f8283.b.<k>.*`) is enabled.

---

## Routing Rules: Section A vs. Section B

Per `irs.i8283.2025` pp. 1–3, 6–9 and `irs.p526.2025` pp. 31–34, noncash contributions are routed after applying any required valuation reductions (ordinary income / short-term capital gain, unrelated-use tangible personal property, or 50% basis election) and **before** AGI percentage limits:

1. **Form 8283 Trigger (`us.f8283.required`):** `true` iff `us.f8283.noncash_before_limits > $500` (`us.param.charity.form8283`), or any single clothing/household item not in good used condition `> $500`, or `us.f8283.l0.has_noncash_carryover = true` (`irs.i8283.2025` pp. 1, 12).
2. **Similar-Item Grouping (`similar_group_id`):** Combine claimed deductions across all items of the same general category/type (`similar_group_id`, e.g., books, paintings, coins, clothing, jewelry, nonpublicly traded stock, land, buildings) even if donated to **multiple donees** (`irs.i8283.2025` pp. 2–3, 9).
   - If `group_fmv > $5,000` (`us.param.charity.appraisal`) and the items are not exempt Section A property, **all items in that `similar_group_id` route to Section B** (including any individual item in the group valued at `<= $5,000` or `<= $500`).
3. **Publicly Traded Securities Exception (`is_publicly_traded_security = true`):**
   - Publicly traded securities (exchange-listed with daily quotations, regularly traded OTC with published quotations, daily-quoted mutual funds, or Regs. § 1.170A-13(c)(7)(xi)(B) securities) stay on **Section A even if claimed deduction `> $5,000`** (`irs.i8283.2025` pp. 2–3, 9).
   - When held `> 12` months without a 50% basis election, Section A Column `(g)` donor basis is omitted (`irs.i8283.2025` p. 8). When held `<= 12` months, deduction is limited to donor basis and Column `(e)` is omitted (`irs.i8283.2025` pp. 3, 8).
   - Note: Digital assets (crypto, stablecoins, NFTs) are **not** publicly traded securities for Form 8283 unless they are publicly traded stock or indebtedness; digital assets `> $5,000` route to **Section B** (Line 2 box `k`) and require a qualified appraisal (`irs.i8283.2025` p. 9; `irs.p526.2025` p. 33).
4. **Other Statutory Section A Exceptions Over `$5,000` (`irs.i8283.2025` pp. 2–3, 7, 9):**
   - **Qualified vehicle (`> $500`) limited to gross proceeds from sale** with Form 1098-C (or § 170(f)(12)(B)(iii) CWA) attached → **Section A** (`irs.i8283.2025` pp. 3, 7).
   - **Qualified vehicle `> $5,000` NOT limited to gross proceeds** (i.e., Form 1098-C certifies Exception 1 significant intervening use / material improvement, or Exception 2 transfer to needy individual significantly below FMV) → **Section B** (Line 2 box `i`, qualified appraisal + Parts IV & V + Form 1098-C attached) (`irs.i8283.2025` pp. 7, 9).
   - **Certain intellectual property** (§ 170(e)(1)(B)(iii)) and **inventory / § 1221(a)(1) property** → **Section A** (`irs.i8283.2025` pp. 2–4; IP remains `Unsupported` in engine scope).
5. **Clothing & Household Items Not in Good Used Condition (§ 170(f)(16)):**
   - Claimed value `<= $500`: Disallowed (`$0`, blocking `Error` if claimed) (`irs.i8283.2025` p. 6; `irs.p526.2025` p. 11).
   - Single item claimed value `> $500`: Routes to **Section B** (Line 2 box `j`), allowable **only** with a qualified appraisal attached to the return (`irs.i8283.2025` pp. 3, 6, 8–9; `irs.p526.2025` p. 33).

---

## Inputs

### Section B Header & Part I — Property Type & Line 3 Rows (`0..3`, i.e., `0..=2` on Page 1 `A`–`C` + `3` continuation)

| Fact id | Type | Meaning | Default / Constraint | Source |
|---|---|---|---|---|
| `us.f8283.b.l2.property_type` | Enum | Line 2 property type box (`a`, `b`, `c`, `d`, `e`, `f`, `g`, `h`, `i`, `j`, `k`, `l`); only one box checked per Section B (except `b` + `b(1)`) | Required if Section B active | `irs.f8283.2025` p. 1, Line 2; `irs.i8283.2025` p. 9 |
| `us.f8283.b.l2.certified_historic_structure` | Bool | Line 2 box `b(1)` Certified historic structure (only when `property_type == b`) | `false`; `true` → `Unsupported` | `irs.f8283.2025` p. 1, Line 2b(1); `irs.i8283.2025` p. 6 |
| `us.f8283.b.l2.nps_number` | Text | National Park Service project number (`NPS #`) or `"00000"` for single-building listing | Required if `b(1) = true` (`Unsupported`) | `irs.f8283.2025` p. 1, Line 2b(1); `irs.i8283.2025` p. 6 |
| `us.f8283.b.l3.<r>.description` | Text | Col (a): Detailed description of donated property (`r in 0..4`, i.e. `0..=3`) | Required before sending to donee | `irs.f8283.2025` p. 1, Line 3(a); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.condition` | Text | Col (b): Summary of overall physical condition at time of gift (tangible personal or real property) | Required for tangible personal or real property | `irs.f8283.2025` p. 1, Line 3(b); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.appraised_fmv` | Money | Col (c): Appraised fair market value from qualified appraisal (allocable share if jointly owned) | `> 0` for active rows | `irs.f8283.2025` p. 1, Line 3(c); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.date_acquired` | Text | Col (d): Date acquired (`YYYY-MM`, `"Various"` if similar group held `>= 12` mos, or completion date if donor-created) | Required unless reasonable-cause statement attached | `irs.f8283.2025` p. 1, Line 3(d); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.acquisition_manner` | Enum | Col (e): How acquired (`purchase`, `exchange`, `gift`, `inheritance`, `capital_contribution`) | Required unless reasonable-cause statement attached | `irs.f8283.2025` p. 1, Line 3(e); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.basis` | Money | Col (f): Donor's cost or adjusted basis (allocable share if jointly owned) | `>= 0`; required unless reasonable-cause statement attached | `irs.f8283.2025` p. 1, Line 3(f); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.bargain_sale_received` | Money | Col (g): Amount received for bargain sales | `$0`; `> $0` → `Unsupported` | `irs.f8283.2025` p. 1, Line 3(g); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.qcc_relevant_basis` | Money | Col (h): Qualified conservation contribution relevant basis (pass-through QCCs only) | `$0`; non-zero → `Unsupported` | `irs.f8283.2025` p. 1, Line 3(h); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.amount_claimed` | Money | Col (i): Amount claimed as a deduction (pass-through entity / K-1 member share on official form; individual donor reduced/claimed amount if explicitly supplied) | Optional for direct individual; required for pass-through (`Unsupported`) | `irs.f8283.2025` p. 1, Line 3(i); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.category` | Enum | Schedule A percentage-limit category (`ordinary_first`, `capital_gain_first`, `capital_gain_other`) | Default `capital_gain_first` for held `> 12` mos; `ordinary_other` → `Unsupported` | `irs.p526.2025` pp. 24–25 |
| `us.f8283.b.l3.<r>.held_over_12_months` | Bool | Asset held `> 12` months before contribution date | `true` for LTCG property; `false` caps deduction at `basis` | `irs.i8283.2025` p. 3; `irs.p526.2025` p. 19 |
| `us.f8283.b.l3.<r>.is_tangible_personal_property` | Bool | Property is tangible personal property (subject to Part V unrelated-use basis limitation) | `true` for boxes `a`, `c`, `e`, `g`, `i`, `j`; `false` for real estate (`b`, `d`), securities (`f`), intellectual property (`h`), and digital assets (`k`) | `irs.i8283.2025` pp. 4, 11; `irs.p526.2025` pp. 16, 19–20 |
| `us.f8283.b.l3.<r>.is_clothing_or_household` | Bool | Item is clothing or household item under § 170(f)(16) | `false` (or `true` when `l2.property_type == j`) | `irs.i8283.2025` p. 6 |
| `us.f8283.b.l3.<r>.is_good_used_condition` | Bool | Clothing/household item is in good used condition or better | `true`; `false` on single item `> $500` requires attached qualified appraisal (`Unsupported` unless attached) | `irs.i8283.2025` pp. 6, 8–9 |
| `us.f8283.b.l3.<r>.similar_group_id` | Text | Identifier linking items in a similar-item group | `""` or shared group key | `irs.i8283.2025` pp. 2–3, 9 |
| `us.f8283.b.l3.<r>.acknowledgment` | Bool | § 170(f)(8) Contemporaneous Written Acknowledgment (CWA) obtained by filing deadline (separate from Part V) | Required `true` when gift `>= $250`; `false` → blocking `Error` | `irs.i8283.2025` p. 11; `irs.p526.2025` pp. 30–32 |
| `us.f8283.b.l3.<r>.reasonable_cause_attached` | Bool | Reasonable-cause statement attached for omitting Col `(d)`, `(e)`, or `(f)` | `false`; `true` → `Unsupported` attachment check | `irs.i8283.2025` p. 10, 12 |

### Section B Part II — Partial Interests & Restricted Use (`us.f8283.b.l4a..l4e`, `l5a..l5c`)

| Fact id | Type | Meaning | Default / Constraint | Source |
|---|---|---|---|---|
| `us.f8283.b.has_partial_interest` | Bool | Taxpayer contributed less than entire interest in Section B property (other than QCC) | `false`; `true` → `Unsupported` | `irs.f8283.2025` p. 2, Part II; `irs.i8283.2025` p. 3, 10 |
| `us.f8283.b.l4a` | Text | Line 4a: Letter from Section B Part I (`A`–`C`) identifying partial-interest property | `""`; non-empty triggers Part II (`Unsupported`) | `irs.f8283.2025` p. 2, Line 4a |
| `us.f8283.b.l4b.1` | Money | Line 4b(1): Total amount claimed as deduction for this tax year | `$0` | `irs.f8283.2025` p. 2, Line 4b(1) |
| `us.f8283.b.l4b.2` | Money | Line 4b(2): Total amount claimed as deduction for any prior tax years | `$0` | `irs.f8283.2025` p. 2, Line 4b(2) |
| `us.f8283.b.l4c.name` | Text | Line 4c: Prior-year donee organization name (if different from Part V donee) | `""` | `irs.f8283.2025` p. 2, Line 4c |
| `us.f8283.b.l4c.address` | Text | Line 4c: Prior-year donee street address | `""` | `irs.f8283.2025` p. 2, Line 4c |
| `us.f8283.b.l4c.city_state_zip` | Text | Line 4c: Prior-year donee city, state, and ZIP code | `""` | `irs.f8283.2025` p. 2, Line 4c |
| `us.f8283.b.l4d` | Text | Line 4d: For tangible property, place where property is located or kept | `""` | `irs.f8283.2025` p. 2, Line 4d |
| `us.f8283.b.l4e` | Text | Line 4e: Name of any person other than donee having actual possession | `""` | `irs.f8283.2025` p. 2, Line 4e |
| `us.f8283.b.l5a` | Bool | Line 5a: Temporary or permanent restriction on donee's right to use or dispose of property | `false`; `true` → `Unsupported` | `irs.f8283.2025` p. 2, Line 5a; `irs.i8283.2025` p. 10 |
| `us.f8283.b.l5b` | Bool | Line 5b: Gave non-donee right to income, possession, vote, purchase/acquire, or designate | `false`; `true` → `Unsupported` | `irs.f8283.2025` p. 2, Line 5b; `irs.i8283.2025` p. 10 |
| `us.f8283.b.l5c` | Bool | Line 5c: Restriction limiting donated property for a particular use | `false`; `true` → `Unsupported` | `irs.f8283.2025` p. 2, Line 5c; `irs.i8283.2025` p. 10 |

### Section B Part III — Taxpayer (Donor) Statement (`us.f8283.b.p3.*`)

| Fact id | Type | Meaning | Default / Constraint | Source |
|---|---|---|---|---|
| `us.f8283.b.p3.items` | Text | Part I letter(s) and description of items appraised at `<= $500` (items in a set/nonpublic stock count as one item) | Auto-derived or explicit when any Part I row has `appraised_fmv <= $500` | `irs.f8283.2025` p. 2, Part III; `irs.i8283.2025` pp. 10–11 |
| `us.f8283.b.p3.donor_signed` | Bool | Donor signed Part III declaration (exempts donee from Form 8282 on `<= $500` items) | Required `true` whenever `us.f8283.b.p3.required = true`; `false` → blocking `Error` | `irs.f8283.2025` p. 2, Part III; `irs.i8283.2025` pp. 11–12 |
| `us.f8283.b.p3.date_signed` | Date | Date donor signed Part III | Required if `donor_signed = true` | `irs.f8283.2025` p. 2, Part III |

### Section B Part IV — Declaration of Appraiser (`us.f8283.b.p4.*`)

| Fact id | Type | Meaning | Default / Constraint | Source |
|---|---|---|---|---|
| `us.f8283.b.p4.appraiser_name` | Text | Qualified appraiser's full name | Required if Section B active | `irs.f8283.2025` p. 2, Part IV; `irs.p526.2025` p. 32 |
| `us.f8283.b.p4.title` | Text | Appraiser's professional title | Required if Section B active | `irs.f8283.2025` p. 2, Part IV |
| `us.f8283.b.p4.identifying_number` | Text | Appraiser's SSN or EIN (`irs.i8283.2025` p. 11) | Required if Section B active | `irs.f8283.2025` p. 2, Part IV; `irs.i8283.2025` p. 11 |
| `us.f8283.b.p4.business_address` | Text | Appraiser's business street address | Required if Section B active | `irs.f8283.2025` p. 2, Part IV |
| `us.f8283.b.p4.city_state_zip` | Text | Appraiser's city or town, state, and ZIP code | Required if Section B active | `irs.f8283.2025` p. 2, Part IV |
| `us.f8283.b.p4.signed` | Bool | Qualified appraiser signed Part IV declaration | Required `true` when Section B active; `false` → blocking `Error` | `irs.f8283.2025` p. 2, Part IV; `irs.i8283.2025` pp. 1, 11–12 |
| `us.f8283.b.p4.date_signed` | Date | Date appraiser signed Part IV (not earlier than 60 days before contribution) | Required if `signed = true` | `irs.f8283.2025` p. 2, Part IV; `irs.i8283.2025` p. 9; `irs.p526.2025` p. 34 |
| `us.f8283.b.p4.appraisal_received_on_time` | Bool | Written qualified appraisal received before return due date (including extensions) | `true`; `false` → blocking `Error` | `irs.i8283.2025` p. 9; `irs.p526.2025` p. 34 |
| `us.f8283.b.p4.fee_not_percentage` | Bool | Appraisal fee was not based on a percentage of appraised value | `true`; `false` → blocking `Error` | `irs.f8283.2025` p. 2, Part IV; `irs.i8283.2025` p. 11 |
| `us.f8283.b.p4.appraisal_attached` | Bool | Complete signed appraisal PDF attached (required when art `>= $20,000`, bad-condition clothing/household `> $500`, historic exterior easement, or deduction `> $500,000`) | `false`; `false` when attachment mandatory → `Unsupported` | `irs.i8283.2025` pp. 8–9, 12 |
| `us.f8283.b.p4.multiple_appraisers` | Bool | More than one appraiser contributed and must all sign Part IV | `false`; `true` → `Unsupported` | `irs.i8283.2025` p. 11 |

### Section B Part V — Donee Acknowledgment & Vehicle 1098-C (`us.f8283.b.p5.*`)

| Fact id | Type | Meaning | Default / Constraint | Source |
|---|---|---|---|---|
| `us.f8283.b.p5.date_received` | Date | Date donee organization received the donated property | Required if Section B active (`YYYY-MM-DD`, in TY2025) | `irs.f8283.2025` p. 2, Part V; `irs.p526.2025` p. 32 |
| `us.f8283.b.p5.unrelated_use` | Bool | Donee intends to use the property for an unrelated use (`Yes` = `true`, `No` = `false`) | `false`; if `true` on tangible personal property, deduction limited to `basis` | `irs.f8283.2025` p. 2, Part V; `irs.i8283.2025` pp. 4, 11 |
| `us.f8283.b.p5.donee_name` | Text | Name of charitable organization (donee) | Required if Section B active | `irs.f8283.2025` p. 2, Part V |
| `us.f8283.b.p5.donee_ein` | Text | Donee Employer Identification Number (EIN) | Required if Section B active | `irs.f8283.2025` p. 2, Part V; `irs.p526.2025` p. 32 |
| `us.f8283.b.p5.donee_address` | Text | Donee street address | Required if Section B active | `irs.f8283.2025` p. 2, Part V |
| `us.f8283.b.p5.donee_city_state_zip` | Text | Donee city or town, state, and ZIP code | Required if Section B active | `irs.f8283.2025` p. 2, Part V |
| `us.f8283.b.p5.authorized_title` | Text | Title of authorized donee official | Required if `signed = true` | `irs.f8283.2025` p. 2, Part V; `irs.i8283.2025` p. 11 |
| `us.f8283.b.p5.signed` | Bool | Authorized donee official signed Part V acknowledgment | Required `true` when Section B active; `false` → blocking `Error` (unless impossible explanation attached) | `irs.f8283.2025` p. 2, Part V; `irs.i8283.2025` p. 11 |
| `us.f8283.b.p5.date_signed` | Date | Date donee official signed Part V | Required if `signed = true` | `irs.f8283.2025` p. 2, Part V; `irs.p526.2025` p. 32 |
| `us.f8283.b.p5.impossible_explanation_attached` | Bool | Detailed statement attached explaining why donee signature was impossible (`i8283 p. 11`) | `false`; `true` → `Unsupported` statement check | `irs.i8283.2025` p. 11 |
| `us.f8283.b.vehicle_1098c_attached` | Bool | Copy B of Form 1098-C (or § 170(f)(12)(B) CWA) attached for vehicle `> $500` | Required `true` when `l2.property_type == i`; `false` → blocking `Error` | `irs.i8283.2025` pp. 7, 9; `irs.p526.2025` pp. 11–12 |
| `us.f8283.b.vehicle_exception_applies` | Bool | Form 1098-C certifies Exception 1 (significant intervening use / material improvement) or Exception 2 (needy individual transfer) | Required `true` for vehicle `> $5,000` on Section B (otherwise limited to gross proceeds on Section A) | `irs.i8283.2025` pp. 3, 7, 9 |

---

## Lines

| Line id | Label / Description | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f8283.b.required` | Form 8283 Section B required | `true` if any non-exempt item or `similar_group_id` total `> $5,000` (`us.param.charity.appraisal`), or any single clothing/household item not in good used condition `> $500`, or any Section B row `0..3` is active | bool | `irs.f8283.2025` p. 1; `irs.i8283.2025` pp. 2–3, 8 |
| `us.f8283.b.row_count` | Active Section B Line 3 rows (`0..4`) | Count of active rows `r in 0..4` (`0..=3`); `> 4` → `Unsupported` | count | `irs.f8283.2025` p. 1; `irs.i8283.2025` p. 2 |
| `us.f8283.b.has_overflow_statement` | Section B Line 3 continuation statement needed | `us.f8283.b.row_count == 4` (row `r = 3` overflows Page 1 printed rows `A`–`C`) | bool | `irs.f8283.2025` p. 1; `irs.i8283.2025` p. 2 |
| `us.f8283.b.l2.box_checked` | Line 2 checked property type box | `us.f8283.b.l2.property_type` (`a`–`l`; only one box except `b` + `b(1)`) | enum | `irs.f8283.2025` p. 1, Line 2; `irs.i8283.2025` p. 9 |
| `us.f8283.b.l3.<r>.description` | Line 3 Row `r` Col (a) description | Passthrough `description` (`r in 0..4`) | text | `irs.f8283.2025` p. 1, Line 3(a) |
| `us.f8283.b.l3.<r>.condition` | Line 3 Row `r` Col (b) physical condition | Passthrough `condition` | text | `irs.f8283.2025` p. 1, Line 3(b) |
| `us.f8283.b.l3.<r>.appraised_fmv` | Line 3 Row `r` Col (c) appraised FMV | Passthrough `appraised_fmv` | dollars | `irs.f8283.2025` p. 1, Line 3(c) |
| `us.f8283.b.l3.<r>.date_acquired` | Line 3 Row `r` Col (d) date acquired | Passthrough `date_acquired` (`"Various"` allowed for similar group held `>= 12` mos) | text | `irs.f8283.2025` p. 1, Line 3(d); `irs.i8283.2025` p. 10 |
| `us.f8283.b.l3.<r>.acquisition_manner` | Line 3 Row `r` Col (e) how acquired | Passthrough `acquisition_manner` | text | `irs.f8283.2025` p. 1, Line 3(e) |
| `us.f8283.b.l3.<r>.basis` | Line 3 Row `r` Col (f) donor cost/adjusted basis | Passthrough `basis` | dollars | `irs.f8283.2025` p. 1, Line 3(f) |
| `us.f8283.b.l3.<r>.bargain_sale_received` | Line 3 Row `r` Col (g) bargain sale amount received | Passthrough `bargain_sale_received` (`$0`; `> $0` → `Unsupported`) | dollars | `irs.f8283.2025` p. 1, Line 3(g) |
| `us.f8283.b.l3.<r>.qcc_relevant_basis` | Line 3 Row `r` Col (h) QCC relevant basis | Passthrough `qcc_relevant_basis` (`$0`; non-zero → `Unsupported`) | dollars | `irs.f8283.2025` p. 1, Line 3(h) |
| `us.f8283.b.l3.<r>.deductible_claim` | Pre-AGI-limit deductible amount for Row `r` | If gates pass: if `!held_over_12_months` OR `category == ordinary_first` OR (`is_tangible_personal_property` AND `us.f8283.b.p5.unrelated_use`) OR (`category == capital_gain_first` AND `us.scha.charity.elects_50pct_basis`): `min(appraised_fmv, basis)`; else `appraised_fmv` *(partial § 1245 recapture or non-stock `capital_gain_other` gifts to private nonoperating foundations are `Unsupported` unless pre-reduced)* | dollars | `irs.i8283.2025` pp. 3–4, 11; `irs.p526.2025` pp. 19–20, 25 |
| `us.f8283.b.l3.<r>.amount_claimed` | Line 3 Row `r` Col (i) pass-through share | Blank (`absent`) for direct individual filers per `i8283 p. 10`; pass-through share is `Unsupported` | dollars | `irs.i8283.2025` p. 10, Col (i) |
| `us.f8283.b.l3_total_claimed` | Total pre-AGI-limit Section B claimed deduction | `sum_{r in 0..row_count} us.f8283.b.l3.<r>.deductible_claim` | dollars | `irs.i8283.2025` p. 1; `irs.p526.2025` p. 25 |
| `us.f8283.b.p3.required` | Part III Taxpayer Statement triggered | `true` iff any active Section B row `r` has `appraised_fmv <= $500` (with items in a set/nonpublic stock combined as one item) | bool | `irs.f8283.2025` p. 2, Part III; `irs.i8283.2025` pp. 10–11 |
| `us.f8283.b.p3.items` | Part III listed `<= $500` item(s) | Auto-formatted `"Property <Letter>: <description>"` (or explicit `p3.items`) when `p3.required = true` | text | `irs.i8283.2025` p. 11 |
| `us.f8283.b.category_total.<cat>` | Total valid Section B claim by Schedule A category | Sum of `us.f8283.b.l3.<r>.deductible_claim` for `<cat>` in `{ordinary_first, capital_gain_first, capital_gain_other}` | dollars | `irs.p526.2025` pp. 24–25 |
| `us.f8283.noncash_before_limits` | Combined Section A + Section B pre-AGI noncash total | `us.f8283.a.l1_total_claimed + us.f8283.b.l3_total_claimed` (replaces Section-A-only sum in [`f8283-charity-carryover.md`](f8283-charity-carryover.md)) | dollars | `irs.i1040sca.2025` p. 10; `irs.f8283.2025` p. 1 Note |

---

## Conditions, Validation Gates, and Edge Cases

### Validation Gates & `Error` Conditions (Deduction Disallowed)

| Condition | Outcome | Source Citation |
|---|---|---|
| **Missing Part IV Appraiser Signature (`p4.signed = false`), missing appraiser TIN/address, percentage-based fee (`fee_not_percentage = false`), or appraisal not received by due date (`appraisal_received_on_time = false`)** | **Blocking `Error`** (`deductible_claim = $0`). Incomplete Section B / missing qualified appraisal causes disallowance under IRC § 170(f)(11) & `Failure To File Form 8283`. | `irs.i8283.2025` pp. 1, 9, 11–12; `irs.p526.2025` pp. 32–34 |
| **Missing Part V Donee Signature (`p5.signed = false` and `impossible_explanation_attached = false`) or missing donee EIN / receipt date** | **Blocking `Error`** (`deductible_claim = $0`). Donee must sign Part V acknowledging § 170(c) status and Form 8282 3-year reporting obligation. | `irs.i8283.2025` pp. 1, 11–12; `irs.p526.2025` pp. 32–33 |
| **Missing Part III Donor Signature (`p3.required = true` and `p3.donor_signed = false`)** | **Blocking `Error`**. Required for any Section B item appraised at `<= $500` inside a `> $5,000` similar-item group. | `irs.f8283.2025` p. 2, Part III; `irs.i8283.2025` pp. 10–12 |
| **Missing § 170(f)(8) CWA (`acknowledgment = false`)** | **Blocking `Error`** (`deductible_claim = $0`). Form 8283 Part V does **not** substitute for a contemporaneous written acknowledgment. | `irs.i8283.2025` p. 11; `irs.i1040sca.2025` pp. 9–11 |
| **Qualified vehicle `> $500` without Form 1098-C / § 170(f)(12)(B) CWA (`vehicle_1098c_attached = false`)** | **Blocking `Error`** (`deductible_claim = $0`). No deduction allowed without Form 1098-C Copy B or qualifying CWA. | `irs.i8283.2025` p. 7; `irs.p526.2025` pp. 11–12 |
| **Unrelated-use tangible personal property (`p5.unrelated_use = true` and `is_tangible_personal_property = true`)** | **Deduction reduced to basis (`min(appraised_fmv, basis)`)**; if `basis = $0` or absent, emit `Error`. Also note 3-year Form 8282 disposition recapture rules (`i8283 pp. 11–12`). | `irs.i8283.2025` pp. 4, 11; `irs.p526.2025` pp. 19–20 |
| **Multiple boxes checked on Line 2 (other than `b` + `b(1)`)** | **Blocking `Error`**; file separate Forms 8283 for different property types. | `irs.i8283.2025` p. 9 |
| **Nonresponsive entry (blank required box or `"available upon request"`)** | **Blocking `Error`**; treated as incomplete filing. | `irs.i8283.2025` pp. 2, 12 |

### Explicit `Unsupported` Boundaries (Out of Automated Scope)

| Condition | Outcome | Source Citation |
|---|---|---|
| **Qualified conservation contributions (`l2.property_type == b` or `b(1)`, `> $5,000`, or pass-through § 170(h)(7) 2.5× relevant-basis disallowance)** | **`Unsupported` diagnostic** (`us.f8283.b.l2.property_type`). Requires before-and-after valuation statement, easement deed, Form 8283-V `$500` fee for historic exterior `> $10,000`, and § 170(h)(7) ultimate-member relevant-basis test (`col (h)`). | `irs.i8283.2025` pp. 1, 4–6, 9–10; `irs.p526.2025` pp. 14–16, 32 |
| **Art contribution of `$20,000` or more (`l2.property_type == a`) without confirmed signed appraisal attachment (`p4.appraisal_attached = false`)** | **`Unsupported` diagnostic** (`us.f8283.b.p4.appraisal_attached`). Complete signed appraisal must be attached to the return (and high-res photograph provided upon request). | `irs.i8283.2025` pp. 8–9 |
| **Deduction of more than `$500,000` for an item or similar-item group** without `p4.appraisal_attached = true` | **`Unsupported` diagnostic** (`us.f8283.b.p4.appraisal_attached`). Qualified appraisal must be attached to the return under § 170(f)(11)(D). | `irs.i8283.2025` pp. 9, 12; `irs.p526.2025` p. 34 |
| **Clothing/household item `> $500` not in good used condition (`is_clothing_or_household = true`, `is_good_used_condition = false`, `appraised_fmv > $500`) without confirmed appraisal attachment (`p4.appraisal_attached = false`)** | **`Unsupported` diagnostic**. Requires qualified appraisal attached to return alongside Section B. | `irs.i8283.2025` pp. 3, 6, 8–9, 12; `irs.p526.2025` p. 33 |
| **Part II Partial Interests (`has_partial_interest = true` / `l4a` non-empty) or Restricted Use (`l5a`, `l5b`, or `l5c = true`)** | **`Unsupported` diagnostic** (`us.f8283.b.l4a` / `l5a..l5c`). Requires legal restriction statement and § 170(f)(3) partial-interest valuation. | `irs.f8283.2025` p. 2, Part II; `irs.i8283.2025` pp. 3, 10 |
| **Intellectual property (`box h`, Form 8899), Bargain sales (`col (g) > 0`), Pass-through K-1 allocations (`l0.*` / `col (i)`), Multiple donees/Section B forms, `row_count > 4`, Multiple appraisers (`p4.multiple_appraisers`), Donee signature impossible statement (`p5.impossible_explanation_attached`), Reasonable-cause omission statement (`reasonable_cause_attached`)** | **`Unsupported` diagnostic**. | `irs.i8283.2025` pp. 1–2, 6, 8–12 |

---

## Worked Examples

1. **Appraised Collectible / Decorative Art Gift `> $5,000` (`CB1`-pattern, `irs.i8283.2025` pp. 8–11; `irs.p526.2025` pp. 24–25, 32):**
   - Single donor (`AGI = $30,000`) donates an antique silver tea service held 8 years (`appraised_fmv = $12,000`, `basis = $3,500`, `capital_gain_first`), Line 2 box `c` (`Art (contribution of less than $20,000)` — per `irs.i8283.2025` p. 9, antiques, decorative arts, and silver are classified under Art rather than Collectibles), `p4.signed = true`, `p5.signed = true`, `p5.unrelated_use = false`, `acknowledgment = true`.
   - Section B Line 3 Row `0` (`A`): `appraised_fmv = $12,000`, `deductible_claim = $12,000` (`us.f8283.b.p3.required = false` since `$12,000 > $500`).
   - Schedule A 30% capital-gain limit: `30% * $30,000 = $9,000` → `us.scha.l12 = $9,000`, and `$3,000` carries forward to TY2026 (`2025` `capital_gain_first`).
2. **Rare Books Similar-Item Group Including Item `<= $500` (`CB2`-pattern; cf. `irs.i8283.2025` p. 11 Example):**
   - Donor gives 3 rare books to one college library (`similar_group_id = "rare_books"`): Book A `$3,800`, Book B `$2,400`, Book C `$400` (total `$6,600 > $5,000`).
   - Because group total `> $5,000`, all 3 books appear on Section B Part I Line 3 Rows `A`–`C` (`0..=2`). Book C (`$400 <= $500`) triggers **Part III** (`us.f8283.b.p3.required = true`, `p3.items = "Property C: Victorian field guide"`, `p3.donor_signed = true`), exempting the donee from Form 8282 upon disposing of Book C.

*(See [`F8283B-CA-CHARITY-SCENARIOS-2025.md`](../../../F8283B-CA-CHARITY-SCENARIOS-2025.md) Scenarios `CB1`–`CB4` for full end-to-end derivations.)*

---

## Changes from Prior Year

- **Form 8283 (Rev. December 2025):** Section B Part I Line 2 retains boxes `a`–`j` plus **`k` (Digital assets)** and **`l` (Other)** (`irs.f8283.2025` p. 1). Digital assets `> $5,000` (other than publicly traded stock or indebtedness) require a qualified appraisal and Section B (`irs.i8283.2025` p. 9; `irs.p526.2025` p. 33).
- **Pass-through QCC 2.5× relevant-basis rule (Line 3 Col `(h)` & `(i)`):** Retained in Section B Part I (`irs.f8283.2025` p. 1; `irs.i8283.2025` pp. 1, 5–6, 10) and marked `Unsupported` here.

---

## Open Questions

1. **Art `$50,000+` Statement of Value / Art Advisory Panel threshold:** `irs.i8283.2025` pp. 8–9 specifies **`$20,000` or more** for attaching a complete signed appraisal for art (Line 2 box `a`) and **`> $500,000`** for mandatory appraisal attachment across all property types (`i8283` p. 9; `p526` p. 34). Neither `irs.i8283.2025` nor `irs.p526.2025` in the cached corpus cites a `$50,000` art threshold (which appears in IRS Pub 561 / Rev. Proc. 96-15 for optional IRS Statement of Value requests). If `Pub 561` is fetched into `research/sources/`, verify whether `$50,000+` art requires any additional diagnostic beyond the `$20,000+` appraisal-attachment gate already enforced here.
2. **Multi-Section-B PDF export (`forms/2025/f8283.fields.toml`):** Currently `forms/2025/f8283.fields.toml` maps only Page 1 Section A (`us.f8283.a.l1.{0..3}.*`). Verified AcroForm widgets on `irs.f8283.2025.pdf` for Wave 3/4 mapping:
   - **Page 1 Section B Line 2:** `Lines2a-c[0].c1_6[0..2]` (`on_state` `"1".."3"` = `a`, `b`, `c`), `Lines2a-c[0].c1_7[0]` (`"1"` = `b(1)`), `Lines2a-c[0].f1_41[0]` (`NPS #`), `Lines2d-h[0].c1_6[0..4]` (`"4".."8"` = `d`–`h`), `Lines2i-l[0].c1_6[0..3]` (`"9".."12"` = `i`–`l`).
   - **Page 1 Section B Line 3:** `Table_Line3_ColsA-C[0].{Row3A[0].f1_42..44, Line3B[0].f1_45..47, Line3C[0].f1_48..50}` (note `Line3B`/`Line3C` naming in official PDF) and `Table_Line3_ColsD-I[0].{Row3A[0].f1_51..56, Row3B[0].f1_57..62, Row3C[0].f1_63..68}`.
   - **Page 2 Header & Parts II–V:** Header `f2_1[0]`, `f2_2[0]`; Part II `f2_3[0]` (`4a`), `f2_4[0]` (`4b(1)`), `f2_5[0]` (`4b(2)`), `f2_6[0]..f2_8[0]` (`4c` name/addr/city-state-zip), `f2_9[0]` (`4d`), `f2_10[0]..f2_11[0]` (`4e`), `c2_1[0..1]` (`5a`), `c2_2[0..1]` (`5b`), `c2_3[0..1]` (`5c`); Part III `f2_12[0]` (items); Part IV `f2_13[0]..f2_17[0]` (appraiser name, title, business address, identifying number, city/state/zip); Part V `f2_18[0]` (date received), `c2_4[0..1]` (`"1"` Yes / `"2"` No unrelated use), `f2_19[0]..f2_23[0]` (donee name, EIN, address, city/state/zip, authorized title). Note: Signature and Date lines in Parts III, IV, and V have no AcroForm widgets.
3. **Prior-year noncash carryover attachment (`us.f8283.l0.prior_8283_copies_attached`):** Per `irs.i8283.2025` p. 12, carrying over a prior-year Section B contribution also requires attaching a copy of the prior-year Form 8283 and, if an appraisal was required to be attached to the prior-year return, a copy of that appraisal.

---

## Verification Log

- **Verifier:** Track A Spec Verifier (two-person rule)
- **Date:** `2026-11-19`
- **Cached Sources Checked:**
  - `irs.f8283.2025.pdf` (pp. 1–2 text & AcroForm widgets)
  - `irs.i8283.2025.pdf` (pp. 1–12)
  - `irs.p526.2025.pdf` (pp. 11–16, 19–36)
  - `irs.i1040sca.2025.pdf` (pp. 9–12)
- **Checks Performed & Passed:**
  - Verified Section A vs. Section B routing thresholds (`$500` Form 8283 trigger before AGI limits, `$5,000` appraisal threshold across `similar_group_id` even across multiple donees, `$500` clothing/household not-in-good-used-condition disallowance vs. `> $500` Section B + attached appraisal exception, publicly traded securities Section A retention, Form 1098-C vehicle `> $500` gross-proceeds vs. Exception 1/2 Section B routing) against `irs.i8283.2025.pdf` pp. 1–3, 6–9 and `irs.p526.2025.pdf` pp. 11–12, 31–34.
  - Verified Line 2 boxes `a`–`l` and `b(1)` (`NPS #` / `"00000"` single-building exception), Line 3 columns `(a)`–`(i)` (including pass-through-only Col `(h)` QCC relevant basis and Col `(i)` amount claimed), Part II (`4a`–`4e`, `5a`–`5c`), Part III (`<= $500` item statement, set/nonpublic-stock aggregation rule, Form 8282 exemption), Part IV (appraiser declaration, 60-day earliest signing window, due-date receipt, non-percentage fee, `$20,000+` art / `> $500,000` appraisal attachment), and Part V (donee acknowledgment, unrelated-use basis limitation, Form 8282 3-year notice) against `irs.f8283.2025.pdf` pp. 1–2 and `irs.i8283.2025.pdf` pp. 4–12.
  - Inspected all AcroForm widgets on `irs.f8283.2025.pdf` Pages 1 and 2 and recorded exact field paths in Open Question 2.
- **Corrections Made:**
  1. Updated `is_tangible_personal_property` default note to explicitly list `b` (conservation), `h` (intellectual property), and `k` (digital assets) alongside `d` and `f` as non-tangible-personal-property (`irs.p526.2025` p. 16).
  2. Added `category == ordinary_first` to the `min(appraised_fmv, basis)` cap in `us.f8283.b.l3.<r>.deductible_claim` and noted partial § 1245 / private nonoperating foundation reduction boundaries (`irs.p526.2025` p. 19).
  3. Corrected Worked Example 1 (`CB1`-pattern antique sterling silver tea service) Line 2 box from `g` (`Collectibles`) to `c` (`Art (contribution of less than $20,000)`) per `irs.i8283.2025.pdf` p. 9 ("Art includes ... antiques, decorative arts, ... silver").
  4. Clarified Worked Example 2 header as `CB2`-pattern (`$6,600` total with Property C `$400`) vs. `irs.i8283.2025` p. 11 Example (`$6,000` total with Property A `$400`).
