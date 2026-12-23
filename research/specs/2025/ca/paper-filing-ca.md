# California Form 540 Paper Filing — TY2025

| | |
|---|---|
| Form | `paper-filing-ca` |
| Sources | `ftb.p540.2025`, `ftb.blank.f540.2025`, `ftb.f540es.2025`, `ftb.f3582.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Codex second-agent review, 2026-10-22; cached 540 booklet pp.20–23,77, assembly diagram p.23, 2025 540-ES vouchers, and 3582 pp.1–2; unsupported boundaries below |
| Scope | Verified paper mailing, six-side assembly, signatures and voucher distinction. Automated PDF export and substitute-form approval are outside the calculation module. |

## Mailing and assembly

FTB 540 Booklet (2025) p.23 gives these exact addresses:

- Amount due: FRANCHISE TAX BOARD, PO BOX 942867, SACRAMENTO CA 94267-0001.
- Refund or no amount due: FRANCHISE TAX BOARD, PO BOX 942840, SACRAMENTO CA 94240-0001.

Send all six sides of Form 540. The p.23 assembly diagram places withholding
forms at the lower front of Side 1, followed by all six Form 540 sides, supporting
California schedules, federal return if required, and other state return if required.
It does not specify a numerical/alphabetical order for every California schedule.
Attach all W-2/W-2G forms and Forms 1099/592-B/593 showing California withholding.
The p.21 line 113 instructions require a completed FTB 5805 to be attached to the
back of Form 540 when a waiver, annualized method, or farmer/fisherman method is
claimed, including when no penalty is owed.

The p.23 federal-copy question excludes Schedule A/B when deciding whether another
federal form or schedule requires attaching the complete federal return. If no
other federal schedules/forms were attached, do not attach Form 1040/1040-SR.
If California itemizes while federal takes the standard deduction, complete and
attach federal Schedule A. Attach only documents specifically required.

Enclose payment without stapling it (p.23 diagram). Payment is payable to Franchise
Tax Board in US dollars drawn against a US financial institution (pp.20–21).

## Signatures

Booklet p.22: sign Side 6; both spouses/RDPs sign joint returns. Include preferred
phone/email. A paid preparer signs and supplies required identifying information.
A third-party designee requires the Yes box, name and telephone number; the
limited authorization does not permit receipt of refunds or binding the taxpayer.

## Payment voucher and electronic payments

FTB 3582 (2025) p.1 is exclusively for electronically filed returns with a balance
due paid by check/money order. It is not the voucher for a paper Form 540 packet.
Its instructions prohibit mailing a paper copy of the electronically filed return.

Mandatory electronic payments apply after an estimate/extension payment exceeding
$20,000 or an original return tax liability over $80,000; the first triggering
payment need not be electronic. Subsequent payments are subject to the mandate,
with waiver provisions and a 1% noncompliance penalty (3582 p.1).

The registered `ftb.f540es.2025` source contains **TY2025**, not TY2026, vouchers:
April 15, 2025; June 16, 2025; September 15, 2025; January 15, 2026.
Its address is PO BOX 942867, SACRAMENTO CA 94267-0008. A 2026 estimated-payment
schedule requires a separately registered, cached 2026 source and is unsupported
by this specification's current sources.

## Printed official PDF and barcode boundary

Booklet p.77 explicitly permits downloading and printing forms for submission.
The reviewed sources do not establish the original specification's categorical
claim that only commercial substitute forms require a 2D barcode, nor do they
establish approval of this application's filled PDF output. Substitute-form and
barcode approval claims are unsupported until applicable FTB guidance is
registered and reviewed. The session PDF export remains an explicit stub; this
calculation implementation does not certify a complete filing packet.

## Worked examples

The original $450-refund and $850-balance package examples were synthetic
illustrations, not FTB worked examples. Verified routing: refund/no balance uses
the 94240-0001 address; balance due uses 94267-0001. These are assembly requirements,
not tax computation answer keys.

## Open questions

- Corrected the unsupported universal numerical/alphabetical schedule order to
  the actual p.23 diagram; added conditional other-state-return attachment.
- Removed unsupported substitute-form/2D-barcode legal conclusions pending a
  registered source and review.
- Corrected the source-year mismatch: cached 2025 540-ES does not support 2026
  voucher dates or a 2026 estimated-tax computation.
- Added the first-triggering-payment exception to mandatory electronic payment.
- Automated PDF assembly/export, barcode compliance, amended returns and 540NR
  remain unsupported by this calculation work.
