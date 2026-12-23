export interface BoxHelpEntry {
	/** Brief, active-voice instruction telling the user what to enter or verify. */
	summary: string;
	/** Concrete plain-English example so a first-time filer knows what to look for. */
	example: string;
	/** Optional IRS form/box reference shown as a quiet badge. */
	formNote?: string;
}

export const BOX_HELP: Record<string, Record<string, BoxHelpEntry>> = {
	w2: {
		a: {
			summary: 'Masked here for privacy. Enter your full SSN in Personal & Family → 1. About You.',
			example: 'Your SSN is printed on your final PDF return from your Personal & Family profile.',
			formNote: 'Form W-2, Box a'
		},
		b: {
			summary: 'Enter the 9-digit Employer Identification Number printed in Box b of your W-2.',
			example: 'Format: XX-XXXXXXX (two digits, a dash, then seven digits). Used to identify your employer and check excess Social Security tax across jobs.',
			formNote: 'Form W-2, Box b'
		},
		c: {
			summary: 'Enter your employer’s legal name exactly as printed in Box c.',
			example: 'Acme Corp, 100 Main St, San Jose, CA 95113.',
			formNote: 'Form W-2, Box c'
		},
		'1': {
			summary: 'Enter your taxable federal wages, tips, bonuses, and vested RSU/ESPP income from Box 1.',
			example: 'If your salary was $120,000 and you contributed $20,000 pre-tax to a 401(k), Box 1 typically shows $100,000.',
			formNote: 'Form W-2, Box 1 → Form 1040, Line 1a'
		},
		'2': {
			summary: 'Enter the federal income tax already withheld from your paychecks in Box 2.',
			example: 'If your employer withheld $18,500 across the year, enter $18,500.00.',
			formNote: 'Form W-2, Box 2 → Form 1040, Line 25a'
		},
		'3': {
			summary: 'Enter wages subject to Social Security tax from Box 3 (capped at the annual wage base).',
			example: 'If you earned $200,000 in 2025, Box 3 is capped at $176,100.00.',
			formNote: 'Form W-2, Box 3'
		},
		'4': {
			summary: 'Enter Social Security tax withheld from Box 4 (6.2% of Box 3).',
			example: 'On $176,100 of wages in 2025, Box 4 is $10,918.20. If you had two employers, excess withholding is refunded.',
			formNote: 'Form W-2, Box 4'
		},
		'5': {
			summary: 'Enter wages subject to Medicare tax from Box 5 (no annual cap; includes pre-tax 401(k)).',
			example: 'Used to compute Additional Medicare Tax (0.9%) if total Medicare wages exceed $200k single / $250k MFJ.',
			formNote: 'Form W-2, Box 5 → Form 8959'
		},
		'6': {
			summary: 'Enter Medicare tax withheld from Box 6 (1.45% plus any 0.9% Additional Medicare Tax withheld).',
			example: 'On $100,000 of Medicare wages, Box 6 is $1,450.00.',
			formNote: 'Form W-2, Box 6'
		},
		'7': {
			summary: 'Enter tips you reported to your employer from Box 7 (leave blank if $0).',
			example: 'A server who reported $4,200 in cash/card tips enters $4,200.00.',
			formNote: 'Form W-2, Box 7'
		},
		'8': {
			summary: 'Enter allocated tips from Box 8 if your employer reported them (leave blank if $0).',
			example: 'Only applies to certain large food/beverage establishments; usually blank.',
			formNote: 'Form W-2, Box 8'
		},
		'10': {
			summary: 'Enter employer-provided dependent care benefits (DCFSA) from Box 10.',
			example: 'If you contributed $5,000 to a Dependent Care FSA through payroll, enter $5,000.00.',
			formNote: 'Form W-2, Box 10 → Form 2441'
		},
		'11': {
			summary: 'Enter distributions from nonqualified deferred compensation plans from Box 11 (leave blank if $0).',
			example: 'Executive deferred-comp payout shown in Box 11; most employees leave this blank.',
			formNote: 'Form W-2, Box 11'
		},
		'12': {
			summary: 'Add every letter code and dollar amount printed in Boxes 12a–12d.',
			example: 'Code D = 401(k) contributions ($23,500), Code W = employer + payroll HSA ($4,300), Code DD = health insurance cost.',
			formNote: 'Form W-2, Boxes 12a–12d'
		},
		'13': {
			summary: 'Check the exact boxes that are marked with an X in Box 13 of your W-2.',
			example: 'Check “Retirement plan” if you or your employer contributed to a 401(k)/403(b) — this affects traditional IRA deductibility.',
			formNote: 'Form W-2, Box 13'
		},
		'14': {
			summary: 'Add any labeled items printed in Box 14 (such as CA SDI, VPDI, or RSU memos).',
			example: 'Label: CA SDI, Amount: $1,450.00 (or Label: VPDI, Amount: $1,200.00).',
			formNote: 'Form W-2, Box 14'
		},
		'15': {
			summary: 'Enter the 2-letter state postal abbreviation printed in Box 15.',
			example: 'CA for California, NY for New York, TX for Texas.',
			formNote: 'Form W-2, Box 15'
		},
		'16': {
			summary: 'Enter your state taxable wages from Box 16 (may differ from Box 1 in states like CA/NJ).',
			example: 'In California, HSA payroll contributions are state-taxable so Box 16 is often higher than Box 1.',
			formNote: 'Form W-2, Box 16'
		},
		'17': {
			summary: 'Enter the state income tax withheld from Box 17.',
			example: 'Credited directly against your state tax return (e.g., CA Form 540 or NY IT-201).',
			formNote: 'Form W-2, Box 17'
		},
		'18': {
			summary: 'Enter local/city taxable wages from Box 18 if your W-2 reports city tax.',
			example: 'Common for NYC, Yonkers, Philadelphia, or Ohio municipal taxes; leave blank if empty.',
			formNote: 'Form W-2, Box 18'
		},
		'19': {
			summary: 'Enter local/city income tax withheld from Box 19 (leave blank if $0).',
			example: 'NYC resident tax withheld on a New York W-2.',
			formNote: 'Form W-2, Box 19'
		},
		'20': {
			summary: 'Enter the city or locality name printed in Box 20.',
			example: 'NYC, YONKERS, or PHILA.',
			formNote: 'Form W-2, Box 20'
		}
	},

	'1099-b': {
		entry_mode: {
			summary:
				'Choose Individual transaction to enter each sale line with Boxes 1a, 1b, and 1c so it prints directly on Form 8949. Choose Category summary only if you want to enter totals and attach your broker’s Form 1099-B detail statement when mailing your return.',
			example:
				'Noncovered (Box B/E) or adjusted (Box A/D) sales in summary mode trigger Form 8949 Code M (“See Attached Statement”) under IRS Exception 2. Covered Box A/D sales with no adjustments go straight to Schedule D Lines 1a/8a.',
			formNote: 'Form 8949 Instructions (Exception 2)'
		},
		'1a': {
			summary: 'Enter the description of property sold exactly as shown in Box 1a (shares, ticker, or security name).',
			example: '100 sh AAPL or 25.5 sh VTI.',
			formNote: 'Form 1099-B, Box 1a → Form 8949, col. (a)'
		},
		'1b': {
			summary: 'Enter the date you acquired the shares (YYYY-MM-DD) from Box 1b, or “Various” if multiple lots were combined.',
			example: '2024-03-15. Using “Various” on a noncovered or adjusted sale requires attaching your broker’s transaction detail statement under Form 8949 Exception 2.',
			formNote: 'Form 1099-B, Box 1b → Form 8949, col. (b)'
		},
		'1c': {
			summary: 'Enter the date you sold or disposed of the shares (YYYY-MM-DD) from Box 1c.',
			example: '2025-08-20.',
			formNote: 'Form 1099-B, Box 1c → Form 8949, col. (c)'
		},
		'1d': {
			summary: 'Enter the total cash you received from the sale (after broker commissions) from Box 1d.',
			example: 'If you sold 100 shares at $150 each with $0 commission, Box 1d is $15,000.00.',
			formNote: 'Form 1099-B, Box 1d'
		},
		'1e': {
			summary: 'Enter the cost basis your broker reported to the IRS in Box 1e (covered securities only).',
			example: 'If you bought 100 shares on the open market for $10,000, Box 1e shows $10,000.00.',
			formNote: 'Form 1099-B, Box 1e → Form 8949, col. (e)'
		},
		correct_basis: {
			summary:
				'Enter your actual cost basis when your broker left Box 1e blank (noncovered shares). For RSU or ESPP sales, enter the fair market value already taxed on your W-2 so you are not taxed twice.',
			example:
				'You sold 100 vested RSU shares for $15,000 (Box 1d). Your W-2 already taxed $12,000 at vest, and your broker’s supplemental statement shows $12,000 adjusted basis → enter $12,000.00 here (only $3,000 is capital gain).',
			formNote: 'Prints on Form 8949, col. (e) (Box B/E)'
		},
		'1g': {
			summary:
				'Enter any wash-sale loss disallowed from Box 1g, plus any wash sale you triggered by buying the same or identical stock in another account (including spouse or IRA) within 30 days before or after a loss sale.',
			example:
				'You sold XYZ at a $600 loss on May 10 and bought XYZ again on May 25 → enter $600.00 here (the loss is deferred, not deductible this year).',
			formNote: 'Form 1099-B, Box 1g → Form 8949, col. (g)'
		},
		'2': {
			summary: 'Select whether you held the shares for 1 year or less (short-term) or more than 1 year (long-term).',
			example: 'Shares bought Jan 10, 2025 and sold Nov 1, 2025 are short-term; sold Jan 11, 2026 are long-term.',
			formNote: 'Form 1099-B, Box 2'
		},
		'4': {
			summary: 'Enter any federal income tax withheld from the sale in Box 4 (usually $0.00).',
			example: 'Only applies if backup withholding was taken by your broker.',
			formNote: 'Form 1099-B, Box 4'
		},
		'5_12': {
			summary:
				'Check your 1099-B summary section: turn ON if Box 12 is checked (“Basis reported to the IRS” — covered security). Turn OFF if Box 5 is checked (“Noncovered security” — basis NOT reported to the IRS).',
			example:
				'Regular brokerage stock buys are usually Covered (ON → Box 1e). Employer RSU/ESPP sales are often Noncovered (OFF → enter your W-2/supplemental basis in the Cost basis box).',
			formNote: 'Form 1099-B, Boxes 5 & 12 → Form 8949 Box A/D vs B/E'
		},
		records_complete: {
			summary:
				'Check that proceeds (1d), cost basis, and holding period match your broker statement and supplemental equity-comp records before turning this on.',
			example:
				'For RSU/ESPP sales, compare the broker’s supplemental “Adjusted Cost Basis” against your W-2 income so you don’t overpay tax.',
			formNote: 'Schedule D / Form 8949 verification'
		},
		wash_sale_reviewed: {
			summary:
				'Check all accounts (yours, your spouse’s, and IRAs) for purchases of the same or substantially identical stock within 30 days before or after any loss sale, and enter any disallowed loss in Box 1g.',
			example:
				'If you had no loss sales or didn’t rebuy the same stock/ETF within 30 days, leave Box 1g at $0.00 and turn this switch on.',
			formNote: 'IRC § 1091 wash-sale rule'
		}
	},

	'1099-div': {
		'1a': {
			summary: 'Enter total ordinary dividends from Box 1a (this already includes Box 1b qualified dividends).',
			example: 'If Box 1a is $2,400 and Box 1b is $1,800, enter $2,400.00 here and $1,800.00 in Box 1b.',
			formNote: 'Form 1099-DIV, Box 1a → Form 1040, Line 3b'
		},
		'1b': {
			summary: 'Enter the portion of Box 1a dividends eligible for lower capital-gains tax rates.',
			example: 'Must be less than or equal to Box 1a (e.g., $1,800.00 of $2,400.00 total dividends).',
			formNote: 'Form 1099-DIV, Box 1b → Form 1040, Line 3a'
		},
		'2a': {
			summary: 'Enter total capital gain distributions paid by mutual funds or ETFs from Box 2a.',
			example: 'Taxed at long-term capital gain rates even if you didn’t sell any shares yourself.',
			formNote: 'Form 1099-DIV, Box 2a → Schedule D, Line 13'
		},
		'4': {
			summary: 'Enter any federal income tax withheld from dividends in Box 4 (usually $0.00).',
			example: 'Applies only if backup withholding was deducted.',
			formNote: 'Form 1099-DIV, Box 4'
		},
		'5': {
			summary: 'Enter Section 199A (REIT) dividends from Box 5 that may qualify for the 20% QBI deduction.',
			example: 'Common if you hold a REIT fund like VNQ; enter the exact Box 5 dollar amount.',
			formNote: 'Form 1099-DIV, Box 5 → Form 8995'
		},
		'7': {
			summary: 'Enter foreign income tax withheld on international funds or stocks from Box 7.',
			example: 'If your international ETF paid $45.00 in foreign tax, enter $45.00 to claim the Foreign Tax Credit.',
			formNote: 'Form 1099-DIV, Box 7 → Form 1116 / Sch. 3'
		},
		'2b': {
			summary: 'Enter unrecaptured Section 1250 real-estate gain from Box 2b (included inside Box 2a).',
			example: 'Mostly appears on REIT statements; leave blank if $0.00.',
			formNote: 'Form 1099-DIV, Box 2b'
		},
		'2c': {
			summary: 'Enter Section 1202 qualified small business stock gain from Box 2c (leave blank if $0.00).',
			example: 'Rare on retail brokerage statements; leave blank when printed as $0.00.',
			formNote: 'Form 1099-DIV, Box 2c'
		},
		'2d': {
			summary: 'Enter collectibles (28% rate) gain from Box 2d (included inside Box 2a; leave blank if $0.00).',
			example: 'Can appear on precious-metals funds; leave blank if empty.',
			formNote: 'Form 1099-DIV, Box 2d'
		},
		'12': {
			summary: 'Enter tax-exempt municipal bond fund dividends from Box 12.',
			example: 'Exempt from federal income tax, but reported on Form 1040 Line 2a and may be taxable by your state.',
			formNote: 'Form 1099-DIV, Box 12 → Form 1040, Line 2a'
		},
		'13': {
			summary: 'Enter specified private activity bond dividends from Box 13 (included inside Box 12).',
			example: 'Used for Alternative Minimum Tax (Form 6251); leave blank if $0.00.',
			formNote: 'Form 1099-DIV, Box 13 → Form 6251'
		},
		'8': {
			summary: 'Enter the foreign country or “RIC” printed in Box 8 when Box 7 has foreign tax.',
			example: 'For an international mutual fund or ETF, brokers typically print “RIC” or “Various”.',
			formNote: 'Form 1099-DIV, Box 8'
		},
		'2e': {
			summary: 'Enter Section 897 ordinary dividends from Box 2e (nonresident real-property rules; usually blank).',
			example: 'Leave blank unless your statement shows a non-zero amount in Box 2e.',
			formNote: 'Form 1099-DIV, Box 2e'
		},
		'2f': {
			summary: 'Enter Section 897 capital gain from Box 2f (usually blank).',
			example: 'Leave blank unless your statement shows a non-zero amount in Box 2f.',
			formNote: 'Form 1099-DIV, Box 2f'
		},
		'3': {
			summary: 'Enter nondividend distributions (return of capital) from Box 3.',
			example: 'Not taxed immediately; reduces your cost basis in the shares until basis reaches $0.',
			formNote: 'Form 1099-DIV, Box 3'
		},
		'6': {
			summary: 'Enter investment expenses from Box 6 (only for certain nonpublic funds; usually blank).',
			example: 'Leave blank if Box 6 is empty or $0.00.',
			formNote: 'Form 1099-DIV, Box 6'
		},
		'9': {
			summary: 'Enter cash liquidation distributions from Box 9 (leave blank if $0.00).',
			example: 'Only applies if a corporation you owned liquidated and paid cash.',
			formNote: 'Form 1099-DIV, Box 9'
		},
		'10': {
			summary: 'Enter noncash liquidation distributions from Box 10 (leave blank if $0.00).',
			example: 'Fair market value of property distributed in a corporate liquidation.',
			formNote: 'Form 1099-DIV, Box 10'
		},
		'11': {
			summary: 'Check only if the FATCA filing requirement box (Box 11) is checked on your 1099-DIV.',
			example: 'Used for certain foreign financial accounts; usually unchecked for US brokers.',
			formNote: 'Form 1099-DIV, Box 11'
		},
		'14': {
			summary: 'Enter the 2-letter state code from Box 14 if state tax was withheld.',
			example: 'CA or NY — enter the two-letter state code printed on your form.',
			formNote: 'Form 1099-DIV, Box 14'
		},
		'15': {
			summary: 'Enter the payer’s state ID number from Box 15 if printed.',
			example: 'Copy the state ID shown next to Box 14.',
			formNote: 'Form 1099-DIV, Box 15'
		},
		'16': {
			summary: 'Enter state income tax withheld from dividends in Box 16 (leave blank if $0.00).',
			example: 'Credited on your state return.',
			formNote: 'Form 1099-DIV, Box 16'
		},
		foreign_tax_eligible: {
			summary:
				'Turn on after confirming the foreign tax was a legally required income tax, you held the stock/fund at least 16 days around the dividend date, and no part was subsidized or refunded.',
			example: 'Standard US-listed international ETFs (VXUS, IXUS) held all year normally qualify.',
			formNote: 'Form 1116 Instructions'
		},
		foreign_tax_refundable_excess: {
			summary: 'Enter any foreign tax withheld above the treaty rate that you have a right to reclaim from the foreign country.',
			example: 'Enter $0.00 for normal US mutual funds/ETFs where you cannot claim a foreign refund.',
			formNote: 'IRC § 901 / Form 1116'
		},
		foreign_tax_related_payment: {
			summary: 'Enter any foreign tax tied to an obligation to make related payments on substantially similar property.',
			example: 'Enter $0.00 unless you engaged in short sales or securities-lending dividend arbitrage.',
			formNote: 'IRC § 901(k)'
		}
	},

	'1099-int': {
		'1': {
			summary: 'Enter taxable interest earned from banks, savings accounts, CDs, or bonds from Box 1.',
			example: 'High-yield savings account paid $1,250.40 in interest → enter $1,250.40.',
			formNote: 'Form 1099-INT, Box 1 → Form 1040, Line 2b'
		},
		'2': {
			summary: 'Enter any penalty you paid for withdrawing a CD or time deposit early from Box 2.',
			example: 'If your bank charged a $75.00 penalty for breaking a CD early, enter $75.00 (deductible on Schedule 1).',
			formNote: 'Form 1099-INT, Box 2 → Schedule 1, Line 18'
		},
		'3': {
			summary: 'Enter interest from U.S. Savings Bonds and Treasury bills/notes from Box 3.',
			example: 'T-bill interest is federally taxable but exempt from state income tax (e.g., subtracted on CA Schedule CA).',
			formNote: 'Form 1099-INT, Box 3'
		},
		'4': {
			summary: 'Enter any federal income tax withheld from interest in Box 4 (usually $0.00).',
			example: 'Only applies if backup withholding was deducted.',
			formNote: 'Form 1099-INT, Box 4'
		},
		'6': {
			summary: 'Enter foreign tax paid on foreign bonds or accounts from Box 6 (leave blank if $0.00).',
			example: 'If $18.00 of foreign tax was withheld on a foreign bond, enter $18.00.',
			formNote: 'Form 1099-INT, Box 6'
		},
		'7': {
			summary: 'Enter the foreign country name printed in Box 7 when Box 6 has foreign tax.',
			example: 'Canada, UK, or Various.',
			formNote: 'Form 1099-INT, Box 7'
		},
		'8': {
			summary: 'Enter tax-exempt interest from municipal bonds from Box 8.',
			example: 'Exempt from federal income tax; reported on Form 1040 Line 2a.',
			formNote: 'Form 1099-INT, Box 8 → Form 1040, Line 2a'
		}
	},

	'1099-g': {
		'1': {
			summary: 'Enter total unemployment compensation received during the year from Box 1.',
			example: 'Taxable on your federal return (exempt in California).',
			formNote: 'Form 1099-G, Box 1 → Schedule 1, Line 7'
		},
		'2': {
			summary: 'Enter state or local income tax refunds received from Box 2.',
			example: 'Only federally taxable if you itemized deductions last year and deducted state income taxes.',
			formNote: 'Form 1099-G, Box 2 → Schedule 1, Line 1'
		},
		'3': {
			summary: 'Enter the 4-digit prior tax year printed in Box 3 that your Box 2 state/local tax refund relates to.',
			example: 'On a 2025 Form 1099-G for a 2024 state tax refund received in 2025, Box 3 is 2024. Leave blank if Box 2 is $0.00.',
			formNote: 'Form 1099-G, Box 3'
		},
		'4': {
			summary: 'Enter federal income tax withheld from unemployment payments in Box 4.',
			example: 'If you elected 10% federal withholding on $5,000 of benefits, Box 4 is $500.00.',
			formNote: 'Form 1099-G, Box 4'
		},
		'11': {
			summary: 'Enter state income tax withheld from Box 11 (leave blank if $0.00).',
			example: 'Credited on your state tax return.',
			formNote: 'Form 1099-G, Box 11'
		}
	},

	'1099-r': {
		'1': {
			summary: 'Enter the total gross distribution from your IRA, 401(k), pension, or annuity in Box 1.',
			example: 'If you rolled over or withdrew $25,000 from a 401(k), Box 1 shows $25,000.00.',
			formNote: 'Form 1099-R, Box 1 → Form 1040, Line 4a/5a'
		},
		'2a': {
			summary: 'Enter the taxable portion of the distribution from Box 2a.',
			example: 'For a direct rollover (Code G), Box 2a is $0.00; for a normal traditional IRA withdrawal, Box 2a usually equals Box 1.',
			formNote: 'Form 1099-R, Box 2a → Form 1040, Line 4b/5b'
		},
		'4': {
			summary: 'Enter federal income tax withheld from the distribution in Box 4.',
			example: 'Credited toward your federal tax payments.',
			formNote: 'Form 1099-R, Box 4'
		},
		'5': {
			summary: 'Enter employee after-tax or designated Roth contributions recovered tax-free from Box 5 (leave blank if $0.00).',
			example: 'For an after-tax 401(k) direct rollover (Code G) with $0 taxable gain, Box 5 typically matches Box 1.',
			formNote: 'Form 1099-R, Box 5'
		},
		'7': {
			summary: 'Select the distribution code printed in Box 7 and check the IRA/SEP/SIMPLE box if marked.',
			example:
				'Backdoor Roth IRA: Code 2 or 7 + check Converted to a Roth IRA (auto-checks IRA/SEP/SIMPLE and shows Form 8606 fields below). Mega Backdoor Roth (401(k)): Code G + IRA/SEP/SIMPLE unchecked + Box 2a = $0.',
			formNote: 'Form 1099-R, Box 7'
		},
		is_conversion: {
			summary:
				'Check this box if this Traditional, SEP, or SIMPLE IRA distribution was converted directly into a Roth IRA (including a Backdoor Roth IRA). Checking it automatically checks IRA/SEP/SIMPLE and reveals the Form 8606 fields right below.',
			example:
				'For a $7,000 Backdoor Roth IRA, check this box and fill in your Traditional IRA contribution, prior-year basis (Set $0 if none), and Dec 31 IRA balance (Set $0 if emptied) directly below.',
			formNote: 'Form 1099-R → Form 8606, Part II (Lines 8 & 16)'
		},
		has_qcd: {
			summary:
				'Check this box if you were at least age 70½ and had part or all of this IRA distribution sent directly to a qualified charity (QCD). QCDs reduce taxable IRA income on Form 1040 Line 4b without itemizing.',
			example:
				'If Box 1 is $25,000 and your custodian mailed $10,000 directly to a charity, check this box and enter $10,000 in QCD amount. Annual limit is $108,000 per person for 2025 ($111,000 for 2026).',
			formNote: 'Form 1040 Line 4a/4b; IRC § 408(d)(8)'
		},
		qcd_amount: {
			summary:
				'Enter the dollar amount sent directly from your IRA trustee to a qualified charity during the tax year. Leave blank or match Box 1 if the entire distribution was a QCD.',
			example: 'Enter $10,000.00 if $10,000 of a $25,000 distribution went directly to charity.',
			formNote: 'Notice 2024-80 / Form 1040 Instructions'
		},
		'14': {
			summary: 'Enter state income tax withheld from the distribution in Box 14.',
			example: 'Credited on your state income tax return.',
			formNote: 'Form 1099-R, Box 14'
		},
		'15': {
			summary:
				'Enter only the 2-letter state abbreviation from Box 15 (you do not need the payer’s state ID number).',
			example: 'Enter CA (not "CA / 123-4567") so Box 14 state tax withholding is credited to California.',
			formNote: 'Form 1099-R, Box 15'
		}
	},

	'ssa-1099': {
		'5': {
			summary: 'Enter your net Social Security benefits for the year from Box 5 (Box 3 minus Box 4).',
			example: 'Up to 85% may be federally taxable depending on your other income (exempt in California).',
			formNote: 'Form SSA-1099, Box 5 → Form 1040, Line 6a'
		},
		'6': {
			summary: 'Enter any voluntary federal income tax withheld from your Social Security benefits in Box 6.',
			example: 'Only filled if you filed Form W-4V to withhold federal tax.',
			formNote: 'Form SSA-1099, Box 6'
		},
		'3': {
			summary: 'Enter total Social Security benefits paid before repayments from Box 3.',
			example: 'Shown in the pink/blue Box 3 on your SSA-1099.',
			formNote: 'Form SSA-1099, Box 3'
		},
		'4': {
			summary: 'Enter any Social Security benefits you repaid to SSA during the year from Box 4.',
			example: 'Leave at $0.00 if you did not repay prior benefits.',
			formNote: 'Form SSA-1099, Box 4'
		}
	},

	'1099-nec': {
		'1': {
			summary: 'Enter freelance, consulting, or contractor income paid to you from Box 1.',
			example: 'A client paid you $12,000 for contract work → enter $12,000.00 (reported on Schedule C).',
			formNote: 'Form 1099-NEC, Box 1 → Schedule C'
		},
		'4': {
			summary: 'Enter any federal income tax withheld from Box 4 (usually $0.00 for contractors).',
			example: 'Only applies if backup withholding was deducted.',
			formNote: 'Form 1099-NEC, Box 4'
		}
	},

	'1099-misc': {
		'1': {
			summary: 'Enter rental payments received from Box 1 (leave blank if $0.00).',
			example: 'Office or equipment rent paid to you.',
			formNote: 'Form 1099-MISC, Box 1'
		},
		'2': {
			summary: 'Enter royalty income (books, music, patents, oil/gas) from Box 2.',
			example: 'Book publisher paid $850 in royalties → enter $850.00.',
			formNote: 'Form 1099-MISC, Box 2'
		},
		'3': {
			summary: 'Enter prizes, awards, referral bonuses, or other income from Box 3.',
			example: 'A $1,000 sweepstakes prize or settlement payment reported in Box 3.',
			formNote: 'Form 1099-MISC, Box 3 → Schedule 1, Line 8z'
		},
		'4': {
			summary: 'Enter federal income tax withheld from Box 4 (usually $0.00).',
			example: 'Credited on Form 1040 Line 25b.',
			formNote: 'Form 1099-MISC, Box 4'
		},
		'8': {
			summary:
				'Enter substitute payments received in lieu of dividends or tax-exempt interest from Box 8 (common on consolidated brokerage 1099-MISC statements when shares are loaned).',
			example: 'Brokerage securities-lending payment of $18.40 → enter $18.40.',
			formNote: 'Form 1099-MISC, Box 8 → Schedule 1, Line 8z'
		},
		'16': {
			summary: 'Enter state income tax withheld from Box 16 (leave blank if $0.00).',
			example: 'Check your consolidated 1099-MISC or standalone state copy.',
			formNote: 'Form 1099-MISC, Box 16'
		}
	},

	'1099-k': {
		'1a': {
			summary: 'Enter gross card and third-party network payments (e.g., Stripe, PayPal, eBay) from Box 1a.',
			example: 'Gross sales before fees and refunds; deduct fees/expenses on Schedule C if business income.',
			formNote: 'Form 1099-K, Box 1a'
		},
		'4': {
			summary: 'Enter any federal income tax withheld from Box 4 (usually $0.00).',
			example: 'Only applies if backup withholding was deducted.',
			formNote: 'Form 1099-K, Box 4'
		}
	},

	w2g: {
		'1': {
			summary: 'Enter reportable gambling winnings from Box 1.',
			example: 'Casino slot jackpot or lottery win of $2,500 → enter $2,500.00.',
			formNote: 'Form W-2G, Box 1 → Schedule 1, Line 8b'
		},
		'4': {
			summary: 'Enter federal income tax withheld from the winnings in Box 4.',
			example: 'Standard 24% withholding on a $5,000 win is $1,200.00.',
			formNote: 'Form W-2G, Box 4'
		},
		'15': {
			summary: 'Enter state income tax withheld from the winnings in Box 15.',
			example: 'Credited on your state return.',
			formNote: 'Form W-2G, Box 15'
		}
	},

	'1098': {
		'1': {
			summary: 'Enter mortgage interest you paid to this lender during the year from Box 1.',
			example: 'If your mortgage was transferred mid-year, add both lenders’ Form 1098s — Box 1 amounts are summed automatically. Interest on up to $750,000 of debt ($1M pre-Dec 16, 2017) is deductible.',
			formNote: 'Form 1098, Box 1 → Schedule A, Line 8a'
		},
		'2': {
			summary: 'Enter the outstanding mortgage principal shown in Box 2 (Jan 1 balance, origination date balance, or transfer acquisition date balance).',
			example: 'If your loan was transferred mid-year, enter each form’s printed Box 2 as-is. Schedule A uses the single-loan average balance — do NOT add both Box 2 balances together.',
			formNote: 'Form 1098, Box 2 → Pub. 936 Table 1'
		},
		'3': {
			summary: 'Enter the original mortgage origination date from Box 3.',
			example: 'Determines your debt limit: loans originated after Dec. 15, 2017 have a $750,000 federal cap; earlier loans have a $1,000,000 cap.',
			formNote: 'Form 1098, Box 3'
		},
		'4': {
			summary: 'Enter any refund or credit of overpaid prior-year mortgage interest from Box 4.',
			example: 'Leave blank if $0.00. Refunds of previously itemized interest may require recovery reporting on Schedule 1 Line 8z (Pub. 525).',
			formNote: 'Form 1098, Box 4 → Schedule 1, Line 8z (if previously deducted)'
		},
		'5': {
			summary: 'Enter mortgage insurance premiums (PMI/MIP) from Box 5 if printed.',
			example: 'Leave blank if Box 5 is empty or $0.00.',
			formNote: 'Form 1098, Box 5'
		},
		'6': {
			summary: 'Enter deductible discount points paid this year to purchase your principal residence from Box 6.',
			example: 'Refinance points are usually NOT reported in Box 6 — enter those in Home Mortgage & Property Taxes → Mortgage & Refinance Points (Line 8c).',
			formNote: 'Form 1098, Box 6 → Schedule A, Line 8a'
		},
		'7': {
			summary: 'Check if Box 7 is checked on your Form 1098 (securing property address matches borrower address).',
			example: 'Leave unchecked if Box 7 is blank or a different address appears in Box 8.',
			formNote: 'Form 1098, Box 7'
		},
		'9': {
			summary: 'Enter the number of properties securing this mortgage from Box 9 (if more than one).',
			example: 'Leave blank or enter 1 for a single home mortgage.',
			formNote: 'Form 1098, Box 9'
		},
		'10': {
			summary: 'Enter any informational notes printed in Box 10 (such as real estate taxes paid from escrow).',
			example: 'Box 10 is informational and not reported to the IRS. To deduct property taxes, also enter them under Real Estate Taxes in Schedule A Line 5b.',
			formNote: 'Form 1098, Box 10 (informational)'
		},
		'11': {
			summary: 'If this lender acquired or took over your mortgage during the year, enter the acquisition date from Box 11.',
			example: 'Helps Tax Return 4 All recognize a mid-year servicing transfer so your loan balance is never double-counted across both Form 1098s.',
			formNote: 'Form 1098, Box 11 (transfer date)'
		}
	},

	'1098-e': {
		'1': {
			summary: 'Enter qualified student loan interest paid during the year from Box 1.',
			example: 'Up to $2,500 is deductible as an adjustment to income (subject to MAGI phaseout) even if you take the standard deduction.',
			formNote: 'Form 1098-E, Box 1 → Schedule 1, Line 21'
		}
	},

	'1098-t': {
		'1': {
			summary: 'Enter payments received by the school for qualified tuition and fees from Box 1.',
			example: 'Used to calculate the American Opportunity (AOTC) or Lifetime Learning education credit.',
			formNote: 'Form 1098-T, Box 1 → Form 8863'
		},
		'5': {
			summary: 'Enter scholarships or grants reported in Box 5.',
			example: 'Tax-free scholarships reduce the tuition expenses eligible for education credits.',
			formNote: 'Form 1098-T, Box 5 → Form 8863'
		}
	},

	'1099-sa': {
		'1': {
			summary: 'Enter total HSA/MSA distributions (withdrawals) made during the year from Box 1.',
			example: 'Tax-free if spent on qualified medical expenses (reported on Form 8889 Part II).',
			formNote: 'Form 1099-SA, Box 1 → Form 8889, Line 14a'
		},
		'2': {
			summary: 'Enter earnings on excess contributions withdrawn before the tax deadline from Box 2.',
			example: 'Usually $0.00 unless you removed an excess HSA contribution.',
			formNote: 'Form 1099-SA, Box 2'
		},
		'3': {
			summary: 'Select the distribution code printed in Box 3.',
			example: 'Code 1 = normal distribution (most common); Code 2 = return of excess contributions.',
			formNote: 'Form 1099-SA, Box 3'
		},
		'5': {
			summary: 'Select the checked account type from Box 5 (HSA is standard for almost all filers).',
			example: 'Check your Form 1099-SA Box 5: HSA, Archer MSA, or MA MSA (Archer/MA MSA require Form 8853).',
			formNote: 'Form 1099-SA, Box 5'
		}
	},

	'5498-sa': {
		'1': {
			summary: 'Enter employee/self-employed Archer MSA contributions from Box 1 (leave blank or $0.00 for an HSA).',
			example: 'Most filers have an HSA rather than an Archer MSA, so Box 1 is usually $0.00.',
			formNote: 'Form 5498-SA, Box 1'
		},
		'2': {
			summary: 'Enter total HSA contributions made during the tax year from Box 2 (includes employer + your own).',
			example: 'Note: W-2 Box 12 Code W contributions are already counted — enter only direct out-of-pocket contributions in the interview.',
			formNote: 'Form 5498-SA, Box 2'
		},
		'3': {
			summary: 'Enter contributions made between Jan 1 and April 15 of next year designated for this tax year.',
			example: 'A $1,000 HSA contribution made in March 2026 for tax year 2025 appears in Box 3.',
			formNote: 'Form 5498-SA, Box 3'
		},
		'4': {
			summary: 'Enter HSA rollover contributions from Box 4 (does not count against your annual limit).',
			example: 'Moving funds from one HSA custodian to another within 60 days.',
			formNote: 'Form 5498-SA, Box 4'
		},
		'5': {
			summary: 'Enter the December 31 fair market value of your HSA from Box 5 (informational unless excess tax applies).',
			example: 'Your year-end HSA account balance (e.g., $14,250.00).',
			formNote: 'Form 5498-SA, Box 5'
		},
		'6': {
			summary: 'Select the checked account type from Box 6 (HSA is standard for almost all filers).',
			example: 'Check your Form 5498-SA Box 6: HSA, Archer MSA, or MA MSA (Archer/MA MSA require Form 8853).',
			formNote: 'Form 5498-SA, Box 6'
		}
	}
};

export function getBoxHelp(kind: string, boxKey: string): BoxHelpEntry | undefined {
	return BOX_HELP[kind.toLowerCase()]?.[boxKey];
}
