# FBAR (FinCEN Report 114) determination and worksheet — calendar year 2025

| | |
|---|---|
| Form | `fbar` (worksheet only; FinCEN Report 114 is not produced) and the Schedule B Part III answers it drives |
| Sources | `fincen.fbar-instructions.2017`, `fincen.31cfr1010-350.2025`, `fincen.31cfr1010-306.2025`, `congress.pl114-41.2015`, `treasury.rates-of-exchange.2025-12-31`, `treasury.reporting-rates-exchange.2026`, `treasury.tfm-v1p2c3200.2026`, `irs.i1040sb.2025`, `irs.i1040gi.2025`, `irs.i8938.2021`, `irs.8938-fbar-comparison.2026` |
| Author | Claude (t1294), 2026-11-01 |
| Verifier | **verified**: Claude (t1296, second agent), 2026-11-02, against the cached sources pinned below (see Verification log). One interpretation is not stated by any registered source: Open question 4 |
| Scope | Partially supported: individual filers (taxpayer and spouse) with a financial interest in, or signature authority over, foreign accounts held in their own names. Unsupported: FBAR Parts III-V entries, entity filers, interests through an entity or trust, unknown maximum values, Form 8938 production |

The FBAR is **not part of the income tax return**. Each person who must file submits it
themselves, electronically, at FinCEN's BSA E-Filing System (FinCEN p.8, When and Where to
File; i1040sb (2025) p.3: "Do not attach FinCEN Form 114 to your tax return"). This program
never files, signs or submits it. It decides who must file, answers Schedule B line 7a/7b,
and prints a worksheet of what to enter (`t4a fbar <scenario>`,
`t4a_fed_2025::fbar::worksheet`).

Page numbers are the printed page numbers of each source. "FinCEN" below means
`fincen.fbar-instructions.2017` (BSA Electronic Filing Requirements for the FBAR, v1.4, Jan 2017).

## Inputs

Per account `n` (zero-based, at most 100; `us.foreign_account.<n>.*`, a repeat group owning
`us.foreign_account.{i}.` and `id.foreign_account.{i}.`):

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `.owner` | Choice `taxpayer`/`spouse`/`joint` | Joint = owned by taxpayer and spouse together; needs a married filing status. Signature authority is an individual's own, so a `joint` signature-authority entry is an Error: enter it once per spouse | FinCEN p.4 Joint Account; p.5 Signature Authority; p.6 spouses; p.7 signature exceptions |
| `.interest` | Choice `financial_interest`/`signature_authority` | Financial interest (owner of record or legal title) or signature authority only | FinCEN p.5; 31 CFR 1010.350(e)(1), (f)(1) |
| `.other_joint_owners` | Count | Joint owners other than taxpayer and spouse (makes it a Part III account) | FinCEN p.17, Item 24 |
| `.held_through_entity` | Bool | Interest through an agent, corporation, partnership, trust or other entity: **unsupported** | FinCEN p.5 Financial Interest item 2; 31 CFR 1010.350(e)(2) |
| `.country` | Text | Country name, printed on Schedule B line 7b (printable ASCII) | i1040sb (2025) p.3, Line 7b |
| `.country_code` | Text | ISO 3166-1 two-letter code, FBAR item 23 | FinCEN p.9 Addresses; p.16 Item 23 |
| `.account_type` | Choice `bank`/`securities`/`other` | FBAR item 16 | FinCEN pp.15-16; 31 CFR 1010.350(c) |
| `.account_type_other` | Text | Description required for `other` | FinCEN p.16, Item 16 |
| `.currency` | Text | `USD`, or the Treasury table's "Country-Currency" name (e.g. `Korea-Won`) | FinCEN p.10 Step 2 |
| `.max_value` | Money (account currency) | Maximum value during 2025, a reasonable approximation; statements may be used | FinCEN p.10 Step 1 |
| `.amount_unknown` | Bool | Item 15a, value cannot be determined: **unsupported** | FinCEN p.11; p.15 Item 15a |
| `.exchange_rate` / `.exchange_rate_source` | Decimal text / Text | Units of currency per USD and its source; only when the Treasury table has no rate | FinCEN p.10 Step 2 |
| `.may_be_excepted` | Bool | An exception may apply but which is unknown: **unsupported** | FinCEN pp.6-8 |
| `.excepted.ira` | Bool | Held in an IRA of which the filer is owner or beneficiary | FinCEN p.7; 31 CFR 1010.350(g)(4) |
| `.excepted.qualified_plan` | Bool | Held by or for a 401(a)/403(a)/403(b) plan of which the filer is participant or beneficiary | FinCEN p.7; 31 CFR 1010.350(g)(4) |
| `.excepted.military_banking_facility` | Bool | U.S. military banking facility | FinCEN p.8; 31 CFR 1010.350(c)(4)(iii) |
| `.excepted.governmental_entity` | Bool | Account of a U.S. governmental entity | FinCEN pp.6-7; 31 CFR 1010.350(c)(4)(i) |
| `.excepted.international_financial_institution` | Bool | Account of an international financial institution the U.S. is a member of | FinCEN p.7; 31 CFR 1010.350(c)(4)(ii) |
| `.excepted.correspondent_account` | Bool | Correspondent/nostro account used solely for bank-to-bank settlement | FinCEN p.6; 31 CFR 1010.350(c)(4)(iv) |
| `.excepted.signature.bank_officer` | Bool | Signature only: officer/employee of an OCC/Fed/FDIC/OTS/NCUA-examined bank | FinCEN p.7 item 1; 31 CFR 1010.350(f)(2)(i) |
| `.excepted.signature.sec_cftc_institution` | Bool | Signature only: SEC/CFTC registered and examined institution | FinCEN p.7 item 2; (f)(2)(ii) |
| `.excepted.signature.authorized_service_provider` | Bool | Signature only: Authorized Service Provider, for a registered investment company | FinCEN p.7 item 3; (f)(2)(iii) |
| `.excepted.signature.listed_entity` | Bool | Signature only: entity with equity listed on a U.S. national exchange | FinCEN p.7 item 4; (f)(2)(iv) |
| `.excepted.signature.listed_parent_subsidiary` | Bool | Signature only: U.S. subsidiary in its listed parent's consolidated FBAR | FinCEN p.7 item 5; (f)(2)(iv) |
| `.excepted.signature.section_12g_entity` | Bool | Signature only: entity with equity registered under Exchange Act §12(g) | FinCEN p.7 item 6; (f)(2)(v) |

Person and return facts:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.foreign.taxpayer.is_us_person` / `us.foreign.spouse.is_us_person` | Bool | U.S. citizen, or resident alien under 26 U.S.C. 7701(b); required once the person has an account | FinCEN pp.5-6; 31 CFR 1010.350(b) |
| `us.foreign.has_accounts` | Bool | "I have foreign accounts" without details; Yes with no account blocks with a request for the details | i1040sb (2025) p.2 |
| `us.f8938.has_other_assets` | Bool | Specified foreign financial assets outside a financial account, or any specified foreign financial asset of a child whose income is reported on Form 8814. Yes is Unsupported `us.f8938` even with no foreign account | i8938 p.7; p.8 Interests in Assets Generating Certain Unearned Income of Children; IRS comparison page |
| `us.f8938.lives_abroad` | Bool | Tax home abroad and a presence abroad test met (absent = living in the U.S.). On a joint return the help asks for Yes only if both spouses meet it; the U.S. thresholds are lower, so a No can only over-flag | i8938 p.4; p.6 Example 10 |

Identity facts, printed on the worksheet only and never used in the determination
(docs/CONVENTIONS.md#pii; they stay out of scenario files and go in an identity file):
`id.foreign_account.<n>.institution.name` (item 17), `.number` (item 18),
`.institution.address` (19), `.institution.city` (20), `.institution.state` (21),
`.institution.postal_code` (22).

## Lines

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.fbar.accounts` | Checked accounts (internal cache) | Per account: validate facts; choose the rate; convert; apply exceptions. Diagnostics for every missing or unsupported fact | — | FinCEN pp.4-11, 15-16 |
| `us.fbar.account.<n>.max_value_usd` | Item 15, maximum value in USD | `max(0, max_value) ÷ rate`, exact rational, then **rounded up to the next whole dollar** ($15,265.25 → $15,266). Rate: 1 for USD; else the Treasury Reporting Rate effective 2025-12-31 (units per USD); a filer-supplied verifiable rate with its source only when Treasury has none | ceiling, dollars | FinCEN p.10 Monetary amounts, Steps 1-2 and the negative-value NOTE; p.15 Item 15 ("Use the end of the year conversion rate") |
| `us.fbar.<person>.aggregate` | Aggregate maximum value | Σ item 15 of the person's own and joint accounts, joint at **entire** value, excluding excepted accounts | sum of whole dollars | FinCEN pp.10-11; p.6 Certain Accounts Jointly Owned by Spouses ("each spouse must report the entire value"); p.17 Part III Items 15-23 ("Each joint owner must report the entire value") |
| `us.fbar.<person>.required` | FBAR required | U.S. person and aggregate **more than** $10,000 (`fbar.threshold`) | — | FinCEN p.4 Who Must File; p.11; 31 CFR 1010.350(a), 1010.306(c) |
| `us.schb.l7a.account` | Line 7a Question 1 | Yes if any account of a person on this return (both spouses on MFJ; otherwise the taxpayer's own and joint accounts) exists, **regardless of FBAR exceptions**, or `us.foreign.has_accounts` | — | i1040sb (2025) p.2: "Check the Yes box even if you aren't required to file FinCEN Form 114"; p.3: "Don't consider the exceptions relating to signature authority in answering Question 1" |
| `us.schb.l7a.fbar` | Line 7a Question 2 | Only after Q1 Yes. Yes if any person on this return must file; No if none must; absent while undecided | — | i1040sb (2025) p.3, Question 2 |
| `us.schb.l7b` | Line 7b | When Q2 is Yes: country names of the reportable accounts of each required filer on this return, in account order, without repeats | — | i1040sb (2025) p.3, Line 7b |
| `us.schb.l7b.countries.0/1` | Printed lines | The list split at commas over the two printed lines (50 and 80 characters); longer is **unsupported** (separate statement) | — | f1040sb (2025) p.1; i1040sb p.3 |
| `us.schb.l7a.yes/.no`, `.l7a.fbar.yes/.no`, `.l8.yes/.no` | Checkbox pairs | Checked only when Part III is required and the answer matches | — | f1040sb (2025) p.1 Part III |
| `us.f8938.may_be_required` | Form 8938 screen | See Form 8938 below | — | i8938 pp.4-5, 8 |

Parameters: `crates/t4a-fed-2025/fbar-params.toml` (threshold, 25-account rule, due dates,
Form 8938 thresholds, each group with its `source`). Rates:
`crates/t4a-fed-2025/fbar-rates-2025.toml`, generated by `research/extract_treasury_rates_2025.py`
from the hash-checked Treasury table.

## Conditions and edge cases

- **Threshold is "exceeds".** $10,000 exactly is not required; $10,000.01 rounds to $10,001
  and is. Item 15 values are rounded up per account before they are added (FinCEN p.10
  Monetary amounts applies to every recorded maximum value; the threshold sentence on pp.10-11
  compares "the maximum account value ... or aggregate of the maximum account values").
- **Every reportable account is listed**, including ones under $10,000, once the aggregate
  is over the threshold (FinCEN p.10 Step 1: each account is valued separately; pp.15-16).
- **Signature authority** counts toward the aggregate (FinCEN p.4). The six signature
  exceptions (p.7) remove the account from the FBAR only when the interest is signature
  authority; set on a financial interest they are an Error. Part IV (items 34-43, the
  owner's identity and the filer's title) is not prepared: a required FBAR with a
  signature-only account emits **Unsupported** `us.fbar.<person>.part4`.
- **Joint accounts.** Each joint owner reports the entire value (p.17; p.6 for spouses). A required FBAR with
  a Part III account (joint with the spouse, or `other_joint_owners > 0`) emits **Unsupported**
  `us.fbar.<person>.part3`: items 24-33 (principal joint owner) are not prepared. The
  requirement and Schedule B answers are still computed.
- **Spouses** (p.6): the spouse need not file separately only if all of that spouse's
  reportable accounts are jointly owned with the filing spouse, the filing spouse reports them
  on a timely FBAR, and both complete Form 114a (kept, not sent; pp.11-12, 16). The worksheet
  says when this is possible (only when every reportable account of that spouse is a Part III
  account owned jointly with the other spouse; a signature-authority account is not joint
  ownership); the determination still reports each spouse's requirement.
- **25 or more accounts** with a financial interest (item 14a, pp.14-15; 31 CFR
  1010.350(g)(1)): only the count is entered and Parts II/III are not completed, so a
  Part III account does not raise the Part III boundary. Signature authority over 25 or more
  still needs Part IV items 34-43 (p.15), so Part IV stays unsupported.
- **Exchange rates.** The table keeps only rows effective 2025-12-31. Treasury lists an
  amendment as a separate line with a new effective date (treasury.reporting-rates-exchange
  page), so the seven 2026 amendments (e.g. Bulgaria-Lev New 0.86, effective 2026-01-15) do not
  apply to December 31, 2025; each of those currencies also has its 2025-12-31 line. A filer
  rate for a currency the table covers is an Error. A currency the table lacks needs a rate
  and its source (FinCEN p.10 Step 2), else Error. Multiple-exchange-rate countries use the
  rate that would apply on conversion on the last day (p.10); the Treasury table gives one rate.
- **Negative values** are entered as zero (p.10 NOTE).
- **U.S. person** (pp.5-6; 31 CFR 1010.350(b)): asked for each person with an account; unanswered
  is an Error, No means no FBAR for that person.
- **Unsupported:** entity filers and consolidated FBARs (Part V); interests through entities,
  agents or trusts (including the trust-beneficiary exception, p.8); unknown maximum value
  (item 15a); "an exception may apply"; more than 100 accounts; a line 7b list longer than
  two printed lines. Foreign trusts (Schedule B line 8, Forms 3520/3520-A) stay unsupported in
  `schb.rs`.
- **Due date:** April 15, 2026; automatic extension to October 15, 2026, no request needed
  (FinCEN p.4, p.8; P.L. 114-41 §2006(b)(11), 129 Stat. 458-459). FinCEN p.8 says the deadline
  follows the income tax due-date rule for weekends and holidays; the 2025 Form 1040 is due
  April 15, 2026 (i1040gi (2025) p.8). Both dates fall on weekdays (Wednesday and Thursday;
  `due_dates_are_april_15_and_october_15_2026_on_weekdays`).

### Form 8938 (screen only; Form 8938 is not produced)

Thresholds (i8938 p.4), last day / any time: unmarried or MFS living in the U.S. $50,000 /
$75,000; MFJ $100,000 / $150,000; abroad (tax home abroad and a presence abroad test)
$200,000 / $300,000 and $400,000 / $600,000. Head of household and qualifying surviving spouse
use the unmarried amounts (equal to MFS).

The screen sums the item 15 maximum values of the **financial-interest** accounts on this
return, joint accounts once (i8938 p.5, Joint Interest Valuation; p.9, Married Specified
Individuals Filing a Joint Return), and compares the sum with the **last-day** threshold. A sum
of maximum values bounds both the last-day total and the any-time total, and the last-day
threshold is the lower one, so a sum not above it proves Form 8938 is not required (i8938 p.5,
Example 2). Above it, the year-end values would decide, so Form 8938 **may** be required:
Unsupported `us.f8938`, naming Form 8938. `us.f8938.has_other_assets = true` is Unsupported
whether or not there is a foreign account (the IRS comparison page lists foreign stock not in an
account and foreign partnership interests as Form 8938 assets that are not FBAR accounts);
unanswered (with any foreign account) is an Error. A parent who reports a child's income on
Form 8814 has an interest in the child's specified foreign financial assets (i8938 p.8); the
`has_other_assets` question asks about them, because the child's accounts are not entered.
On a joint return the abroad thresholds are used only when the filer says both spouses meet
the test (i8938 p.6 Example 10 describes both spouses living abroad; the instructions do not
address one spouse abroad), so an uncertain case falls to the lower U.S. thresholds.

Where the regimes differ (IRS Comparison of Form 8938 and FBAR Requirements; i8938):
- Signature authority alone is an FBAR interest but not a Form 8938 interest: excluded from the screen.
- FBAR exceptions do not carry over. i8938 p.10 excludes only accounts maintained by a U.S.
  payer (including IRAs and qualified plans at U.S. institutions and foreign branches of U.S.
  institutions), which this program does not determine, so the screen counts excepted accounts
  too. It can only over-trigger the boundary, never hide one.
- On MFS, i8938 p.5 counts half of a joint asset with a spouse who is a specified individual;
  the screen counts the entire value (conservative).
- Form 8938 may use the account statement's conversion rate (i8938 p.9); the screen uses the
  Treasury rate (i8938 p.8, "in most cases").
- Form 8938 is attached to the return and due with it; the FBAR is filed separately with FinCEN.

### California

California has no FBAR equivalent. The registered 2025 FTB Form 540 booklet
(`ftb.p540.2025`), Form 540, Schedule CA (540) and FTB Pub 1001 contain no foreign-account
report, FinCEN or Form 8938 reference (text search of the cached copies, 2026-11-01). No
`t4a-ca-2025` rule or fact changes with this work.

## Worked examples (become tests)

All in `crates/t4a-fed-2025/tests/fbar.rs` unless noted.

| Source | Inputs | Expected |
|---|---|---|
| FinCEN p.10, Monetary amounts | $15,265.25 | $15,266 (`t4a-money` `div_rate_ceil_dollars_rounds_up_exactly`) |
| FinCEN p.4, pp.10-11 | USD accounts 9,999.00 / 9,999.01 / 10,000.00 / 10,000.01 | aggregate 9,999 / 10,000 / 10,000 / 10,001; required only for the last |
| FinCEN p.10 Step 2 + Treasury rate Korea-Won 1,443.75 | 14,437,500 won; 14,437,501 won; 30,000,000 won | $10,000 (not required); $10,001 (required); $20,780 |
| FinCEN pp.10-11, 15 | $6,000 (Korea) + $5,000 (Japan) | aggregate $11,000, both listed, line 7b "Korea, Japan" |
| FinCEN p.4, p.7; i1040sb p.2 | $80,000 signature only; then with the listed-entity exception | required + Part IV boundary, no 8938; then not required, Q1 Yes, Q2 No |
| FinCEN p.16, p.6 | MFJ, joint 30,000,000 won | each spouse $20,780 and required; Part III boundary; spousal option noted |
| FinCEN p.7 IRA; i8938 p.10 | $50,000 in an IRA (excepted) + $3,000 | FBAR not required, Q1 Yes; 8938 screen still counts $53,000 |
| i8938 p.5, Example 2 | unmarried, not abroad, $49,000 | Form 8938 not required |
| i8938 p.4 | $50,000.01 single; MFJ $60,000 joint + $30,000; abroad single $150,000 | may be required; not; not |
| FinCEN pp.14-15 | MFJ, 25 joint $1,000 accounts | required, item 14a count 25, no Part III boundary |
| FinCEN p.10, Monetary amounts | $4,999.50 + $5,000.40 | item 15 $5,000 + $5,001 = $10,001, required (`rounded_item_15_values_are_added_for_the_threshold`) |
| FinCEN pp.6-8; 31 CFR 1010.350(c)(4), (f)(2), (g)(4) | each of the twelve exception flags on a $50,000 financial-interest and signature-only account | the six signature exceptions are an Error on a financial interest; otherwise excepted, not required, Q1 Yes, Q2 No |
| FinCEN pp.5-7 | MFJ joint signature-only entry; joint owned account + spouse signature-only account | Error on `.owner`; Form 114a option offered to the taxpayer only |
| IRS comparison page; i8938 p.7 | no foreign account, other specified foreign assets Yes | Unsupported `us.f8938` |
| FinCEN p.8; P.L. 114-41 | due dates | 2026-04-15 (Wednesday), 2026-10-15 (Thursday) |

## Changes from prior year

The FinCEN instructions are v1.4 (January 2017) and unchanged. The due date and extension
follow P.L. 114-41. The Treasury rates are new each year: this crate holds the 2025-12-31
table only. i8938 is a continuous-use revision (November 2021).

## Open questions

1. **Regulation text vs statute.** 31 CFR 1010.306(c) as of 2025-12-31 still prints June 30.
   P.L. 114-41 §2006(b)(11) directed April 15 with an extension to October 15, and FinCEN's
   instructions apply it (revision 1.4, pp.3-4). Resolved in favour of the statute and FinCEN.
2. **Direction of the Treasury rate.** Resolved (verifier): units of foreign currency per U.S.
   dollar, so USD = foreign amount ÷ rate. TFM 3235.20a describes rates as "the number of units of
   foreign currency corresponding to a given dollar amount"; i8938 p.8 calls the Bureau of the
   Fiscal Service rate the rate "for purchasing U.S. dollars"; and the 2025-12-31 values
   (Korea-Won 1443.75, Euro Zone-Euro 0.851, Japan-Yen 156.61, United Kingdom-Pound 0.743) are
   consistent only with that direction.
3. **Aggregation of rounded values.** Resolved (verifier): FinCEN p.10, Monetary amounts, says to
   record the maximum value of accounts rounded up, and the threshold sentence in the same
   section compares "the aggregate of the maximum account values". The aggregate adds item 15
   values after rounding; this can only push a borderline case towards filing.
4. **Joint return Schedule B — still open.** Line 7a/7b on a joint return answer for both spouses
   named on the return (f1040sb "Name(s) shown on return"). No registered source (i1040sb,
   i1040gi, f1040sb) says so explicitly; the verifier searched them and found no statement
   either way. It matters only when a spouse's own accounts change an answer the taxpayer's
   alone would give. Owner decision wanted before relying on it.
5. **Exceptions and Question 1.** Resolved (verifier): i1040sb p.2 says to check Yes "even if you
   aren't required to file FinCEN Form 114", and p.3 says to disregard the signature-authority
   exceptions. The instructions list no exception to Question 1, so every exception (IRA,
   qualified plan, etc.) leaves Question 1 Yes.
6. **Election to treat a nonresident spouse as resident.** FBAR residency follows 26 U.S.C.
   7701(b) (31 CFR 1010.350(b)(2)); the question asks about the green card and substantial
   presence tests, so an electing spouse answers by those tests. Not separately cited.
7. **Weekday check of the due dates.** Resolved (verifier): both dates are weekdays (test above).
   Legal holidays are not computed; neither date is checked against a holiday source.

## Verification log

Second-agent check, Claude (t1296), 2026-11-02. `cargo xtask fetch-sources` verified all 146
registered hashes, including every source in the header; text was read from the cached copies
(PDF via pdftotext, XML/HTML with tags stripped). Page numbers are printed page numbers.

| Claim | Pinned source | Result |
|---|---|---|
| Threshold "exceeds $10,000"; $10,000 exactly not required | FinCEN p.4 Who Must File; pp.10-11; 31 CFR 1010.306(c); i1040sb p.3 | Confirmed |
| Sum of each account's maximum, each rounded up ($15,265.25 → $15,266), negative → 0 | FinCEN p.10 Monetary amounts, NOTE, Steps 1-2; p.15 Item 15 | Confirmed; rounding-before-adding settled (Open question 3) |
| Treasury rate for the last day of the year; other verifiable rate with its source when none; multiple-rate rule | FinCEN p.10 Step 2 | Confirmed |
| Only rows effective 2025-12-31; later amendments excluded | treasury.reporting-rates-exchange page ("separate line with a new effective date", April 30 example) | Confirmed |
| Rate table: Korea-Won 1443.75, Euro Zone-Euro 0.851, Japan-Yen 156.61, Canada-Dollar 1.369, United Kingdom-Pound 0.743; 167 of 174 rows | treasury.rates-of-exchange.2025-12-31 JSON | Match; `python -I research/extract_treasury_rates_2025.py` regenerates `fbar-rates-2025.toml` identically (line endings aside) |
| Joint accounts: each owner reports the entire value | FinCEN p.6; p.17 Part III Items 15-23 | Confirmed; spec and code cited p.16, corrected to p.17 |
| Form 114a spouse option: all reportable accounts jointly owned with the filing spouse, timely FBAR, 114a kept | FinCEN p.6; pp.11-12; p.16 | Confirmed; worksheet flag fixed to exclude signature-only accounts |
| Signature authority counts; six signature exceptions only without a financial interest | FinCEN p.4, p.5, p.7 items 1-6; 31 CFR 1010.350(f)(2)(i)-(v) | Confirmed; joint signature-authority entry now an Error (exceptions are personal) |
| Account exceptions: IRA, qualified plan, military banking facility, governmental entity, IFI, correspondent | FinCEN pp.6-8; 31 CFR 1010.350(c)(4)(i)-(iv), (g)(4) | Confirmed, each citation matches its paragraph |
| Trust-beneficiary, consolidated FBAR, entity interests unsupported | FinCEN pp.5-8; 31 CFR 1010.350(e)(2), (g)(3), (g)(5) | Confirmed out of scope |
| U.S. person: citizen or 7701(b) resident | FinCEN pp.5-6; 31 CFR 1010.350(b) | Confirmed |
| 25 or more accounts: count only, no Parts II/III; signature 25+ still Part IV items 34-43 | FinCEN pp.14-15 Item 14; 31 CFR 1010.350(g)(1)-(2) | Confirmed |
| Due April 15, 2026, automatic extension to October 15, no request | FinCEN p.4 Purpose, p.8; P.L. 114-41 §2006(b)(11), 129 Stat. 458-459 | Confirmed |
| Schedule B Q1 Yes regardless of exceptions; Q2 per FinCEN; 7b only if required; Part III if a foreign account | i1040sb pp.1-3; f1040sb (2025) p.1 | Confirmed; the signature-exception sentence is on p.3, citation corrected. The Schedule B instructions list no exceptions of their own |
| Form 8938 thresholds $50k/$75k, $100k/$150k, abroad $200k/$300k, $400k/$600k; MFS as unmarried | i8938 p.4; IRS comparison page | Confirmed |
| Screen is conservative (sum of maxima vs last-day threshold; excepted and MFS-joint counted in full; signature-only excluded) | i8938 pp.4-5, Example 2, p.5 Joint Interest Valuation, p.8 currency, p.10 U.S. payer; comparison page | Confirmed, with two fixes: other assets now flagged with no foreign account; help text covers Form 8814 children and joint-return presence abroad |
| California has no FBAR equivalent | ftb.p540.2025, ftb.p1001.2025, Form 540 and Schedule CA (540) blanks | Confirmed: no "FinCEN", "FBAR", "8938", "foreign bank" or "foreign financial account" in any of them |
