# IRS e-Services Software Developer Registration Guide (Tier B)

Step-by-step guide for enrolling as an IRS e-file **Software Developer** so you can download official **Modernized e-File (MeF) XML Schemas and Business Rules** (`.xlsm`, `.csv`, `.pdf`, and Diff files) from the IRS **Secure Object Repository (SOR) Mailbox** for offline conformance testing.

Grounded in **IRS Publication 3112 (Rev. 11-2026)** ([`irs.p3112.2026`](../research/sources/ats-2026.toml), pp. 3, 6–7, 9–10, 16–21, 25), **Publication 1436 (Rev. 10-2026)** (`irs.p1436.2026`), and **Publication 4164**.

---

## Why Do This (Even Without e-File)

- **Cost:** Free.
- **Payoff:** Unlocks the IRS **SOR Mailbox**, which delivers the official TY2025 and TY2026 Form 1040 **MeF Business Rules** (~1,000+ cross-field validation rules such as `F1040-*`, `F8812-*`, `IND-*`, `R0000-*`) covering calculation identities, checkbox mutual exclusivity, mandatory attachment triggers, and eligibility consistency.
- **How Tax Return 4 All uses it:** We keep those packages locally (gitignored under `private/irs-mef/<year>/`) and build an offline MeF Business-Rule Conformance Checker across our fixtures and fuzzed returns. **No live return filing or transmission is required** to use these rules for offline testing.

---

## Prerequisites

Per **Pub 3112 (Rev. 11-2026) p. 7**, every Principal and Responsible Official (RO) on an IRS e-file application must:

1. Be a **U.S. citizen** or an alien lawfully admitted for permanent residence (`8 USC 1101(a)(20)`).
2. Be **at least 18 years old** on the application date.
3. Meet any applicable state/local licensing or bonding requirements for return preparation (if applicable).
4. Have an **ID.me** or **Login.gov** account verified with government ID + multi-factor authentication.
5. Have your **entity / sole-proprietor details** ready (legal name, mailing/physical address, and EIN if applying under an LLC/company; individual details if applying as a sole proprietor).
6. Keep the **IRS e-Help Desk** number handy: **`866-255-0654`**.

---

## Step 1 — Create/Verify Your IRS e-Services Account

1. Go to `https://www.irs.gov/e-services`.
2. Select the option to sign in to **e-Services**.
3. Sign in with **ID.me** (or **Login.gov**) and complete identity verification + MFA if you have not already done so.
4. Once inside e-Services, complete or confirm your e-Services user profile.

---

## Step 2 — Submit the IRS e-file Application (Software Developer ONLY)

1. In e-Services, open **e-file Provider Services → e-file Application**.
2. Enter your firm/organization identification (legal name, EIN if applicable, physical and mailing addresses).
3. Add yourself as both **Principal** and **Responsible Official (RO)** (Pub 3112 p. 6).
4. Under **Provider Options**, select **ONLY `Software Developer`**:
   - A *Software Developer* "writes either origination or transmission software according to the IRS e-file specifications" (Pub 3112 p. 5).
   - **Do NOT select** *ERO*, *Transmitter*, *Intermediate Service Provider*, or *Online Provider* unless you actually plan to originate or transmit live taxpayer returns directly to the IRS.
5. **Suitability & Fingerprinting — Exact Pub 3112 Language (Do Not Assume Without Checking):**
   - On **Suitability**, Pub 3112 (Rev. 11-2026) p. 21 states verbatim:
     > *"All Providers, except those that function solely as Software Developers, must pass a suitability check on the firm as well as all Principals and Responsible Officials of the firm prior to acceptance to participate in IRS e-file."*
   - On **Fingerprinting**, Pub 3112 (Rev. 11-2026) pp. 3, 6–7 states that new Principals and ROs on an e-file application must use the IRS Authorized Vendor for electronic fingerprinting unless they provide qualifying professional credentials (attorney, CPA, or enrolled agent in good standing).
   - **Action:** After selecting *Software Developer* only, check your **Application Summary** page carefully. If a fingerprinting scheduling link appears, follow it; if none is required for Software-Developer-only status, proceed directly to signing.
6. Verify your **MeF / Software Developer authorities** (Pub 3112 p. 9): confirm your Principal/RO entry has Software Developer / MeF software package permissions so you can access SOR downloads later.
7. Answer the personal declaration questions, acknowledge the perjury declaration, sign with your e-file PIN, and **Submit**.

---

## Step 3 — Wait for Approval & Record Your Identifiers

- Per **Pub 3112 (Rev. 11-2026) p. 10**, standard application processing can take **up to 45 days**.
- Check status periodically under **e-Services → Application Summary**.
- Upon approval, the IRS notifies you and displays your assigned **ETIN** (Electronic Transmitter Identification Number) and, when you add software packages in e-Services, your **Software ID (SIN)** (Pub 3112 pp. 10, 17).
- If the application stalls or you need clarification on Software-Developer-only fingerprinting or SOR access, call the **IRS e-Help Desk at `866-255-0654`**.

---

## Step 4 — Download MeF 1040 Schemas & Business Rules from the SOR Mailbox

1. Log in to IRS **e-Services** and open your **Secure Object Repository (SOR) Mailbox**.
2. **⚠ 60-day purge warning:** The IRS automatically purges messages and attached schema/business-rule packages from the SOR Mailbox after **60 days**. Download every new release promptly.
3. Navigate to the IRS landing pages to see the latest version numbers and release memos:
   - Search `irs.gov` for *"Tax year 2026 Modernized e-File schema and business rules for individual tax returns and extensions"*
   - Search `irs.gov` for *"Tax year 2025 Modernized e-File schema and business rules for individual tax returns and extensions"*
4. Download the `.zip` packages for **Form 1040 Individual MeF**, containing:
   - XML Schemas (`.xsd`)
   - **Business Rules** (`.xlsm` / `.csv` / `.pdf`)
   - Schema & Business Rule **Diff** files between versions

*(Optional: you can also subscribe to IRS **QuickAlerts** and **MeF Bulletins** — Pub 3112 p. 3 — so you get notified when new schema/rule revisions drop into SOR.)*

---

## Step 5 — Store Packages Locally (Do NOT Commit to Public Git)

1. Place downloaded SOR archives outside git tracking inside the repo's gitignored directory:
   ```text
   private/irs-mef/2025/
   private/irs-mef/2026/
   ```
   (Verify `git status` shows nothing untracked — `/private/` is gitignored in `.gitignore`.)
2. Do **not** commit raw IRS SOR-restricted packages to the public GitHub repository unless redistribution terms are explicitly verified.
3. Once you have the Business Rules `.csv`/`.xlsm` locally, we can parse them into an offline **MeF Business-Rule Conformance Checker** (`crates/t4a-testkit`) that validates every fixture and fuzzed return against IRS rules (calculation checks, checkbox exclusivity, attachment triggers) without sending anything over the network.

---

## Step 6 — Optional: Live ATS XML Testing & State PATS / LOIs

- **Live IRS ATS XML Transmission (Deferred):** Only needed if Tax Return 4 All ever adds e-file. That requires an MeF XML serializer, test EFIN/ETIN, A2A/ISS transmission plumbing, and passing ATS questionnaires in e-Services (Pub 1436 / Pub 4164).
- **State Software Developer / PATS Programs (Optional):**
  - **California FTB PATS:** Requires a Letter of Intent (LOI) and credentials per FTB Pub 1345 / Pub 1436X.
  - **New York NYS-DTF MeF ATS:** Requires NYS Software Developer registration & LOI.
  - **FTA State Exchange System (SES):** Multi-state hub for participating state MeF schemas and test cases (requires approved Software Developer credentials).
