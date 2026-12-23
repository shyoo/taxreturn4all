/**
 * Concise, official IRS box descriptions for source tax documents shown in
 * AI draft review tables (`AiIntakePanel.svelte`) and local PDF scan previews
 * (`ImportPanels.svelte`).
 */
const BOX_LABELS: Record<string, Record<string, string>> = {
	w2: {
		b: 'Employer EIN',
		c: 'Employer name',
		'1': 'Wages, tips, other compensation',
		'2': 'Federal income tax withheld',
		'3': 'Social security wages',
		'4': 'Social security tax withheld',
		'5': 'Medicare wages and tips',
		'6': 'Medicare tax withheld',
		'7': 'Social security tips',
		'8': 'Allocated tips',
		'10': 'Dependent care benefits',
		'11': 'Nonqualified plans',
		'13.statutory': 'Statutory employee',
		'13.retirement': 'Retirement plan',
		'13.sick_pay': 'Third-party sick pay',
		'14': 'Other (Box 14)',
		'15': 'State',
		'16': 'State wages, tips, etc.',
		'17': 'State income tax withheld',
		'18': 'Local wages, tips, etc.',
		'19': 'Local income tax',
		'20': 'Locality name'
	},
	'1099-int': {
		payer: 'Payer name',
		'1': 'Interest income',
		'2': 'Early withdrawal penalty',
		'3': 'Interest on U.S. Savings Bonds',
		'4': 'Federal income tax withheld',
		'5': 'Investment expenses',
		'6': 'Foreign tax paid',
		'7': 'Foreign country or U.S. possession',
		'8': 'Tax-exempt interest',
		'9': 'Private activity bond interest',
		'10': 'Market discount',
		'11': 'Bond premium',
		'12': 'Bond premium on Treasury obligations',
		'13': 'Bond premium on tax-exempt bond',
		'17': 'State tax withheld'
	},
	'1099-div': {
		payer: 'Payer name',
		'1a': 'Total ordinary dividends',
		'1b': 'Qualified dividends',
		'2a': 'Total capital gain distributions',
		'2b': 'Unrecaptured Sec. 1250 gain',
		'2c': 'Section 1202 gain',
		'2d': 'Collectibles (28%) gain',
		'2e': 'Section 897 ordinary dividends',
		'2f': 'Section 897 capital gain',
		'3': 'Nondividend distributions',
		'4': 'Federal income tax withheld',
		'5': 'Section 199A dividends',
		'6': 'Investment expenses',
		'7': 'Foreign tax paid',
		'8': 'Foreign country or U.S. possession',
		'9': 'Cash liquidation distributions',
		'10': 'Noncash liquidation distributions',
		'11': 'FATCA filing requirement',
		'12': 'Exempt-interest dividends',
		'13': 'Private activity bond dividends',
		'16': 'State tax withheld'
	},
	'1099-b': {
		payer: 'Broker / payer name',
		'1a': 'Description of property',
		'1b': 'Date acquired',
		'1c': 'Date sold or disposed',
		'1d': 'Proceeds',
		'1e': 'Cost or other basis (IRS-reported)',
		'1f': 'Accrued market discount',
		'1g': 'Wash sale loss disallowed',
		'2': 'Holding period (short / long)',
		'3.collectibles': 'Collectibles',
		'3.qof': 'Qualified Opportunity Fund',
		'4': 'Federal income tax withheld',
		'5': 'Noncovered security (basis not reported to IRS)',
		'7': 'Loss not allowed based on Box 1d',
		'12': 'Basis reported to IRS (covered security)',
		'14': 'State name',
		'15': 'State ID number',
		'16': 'State tax withheld',
		correct_basis: 'Cost basis not reported to IRS (Form 8949 col. e)',
		entry_mode: 'Entry mode (individual / summary)'
	},
	'1099-r': {
		payer: 'Payer name',
		'1': 'Gross distribution',
		'2a': 'Taxable amount',
		'2b.taxable_not_determined': 'Taxable amount not determined',
		'2b.not_determined': 'Taxable amount not determined',
		'2b.total_distribution': 'Total distribution',
		'3': 'Capital gain',
		'4': 'Federal income tax withheld',
		'5': 'Employee contributions / premiums',
		'6': 'Net unrealized appreciation',
		'7': 'Distribution code',
		'7.ira_sep_simple': 'IRA / SEP / SIMPLE',
		is_conversion: 'Converted from Traditional IRA to Roth IRA (Backdoor Roth)',
		has_qcd: 'Qualified charitable distribution (QCD)',
		qcd_amount: 'QCD amount transferred directly to charity',
		'12': 'FATCA filing requirement',
		'14': 'State tax withheld',
		'15': 'State (2-letter code)',
		'16': 'State distribution'
	},
	'1099-nec': {
		payer: 'Payer name',
		'1': 'Nonemployee compensation',
		'2': 'Direct sales indicator',
		'4': 'Federal income tax withheld',
		'5': 'State tax withheld'
	},
	'1099-misc': {
		payer: 'Payer name',
		'1': 'Rents',
		'2': 'Royalties',
		'3': 'Other income',
		'4': 'Federal income tax withheld',
		'8': 'Substitute payments in lieu of dividends or interest',
		'16': 'State tax withheld'
	},
	'1099-g': {
		payer: 'Payer name',
		'1': 'Unemployment compensation',
		'2': 'State/local income tax refunds',
		'3': 'Box 2 tax year',
		'4': 'Federal income tax withheld',
		'11': 'State income tax withheld'
	},
	'1099-k': {
		payer: 'Filer / PSE name',
		'1a': 'Gross payment card/third-party',
		'4': 'Federal income tax withheld',
		'8': 'State income tax withheld'
	},
	'1099-sa': {
		payer: 'Trustee / payer name',
		'1': 'Gross distribution',
		'2': 'Earnings on excess contributions',
		'3': 'Distribution code',
		'4': 'FMV on date of death',
		'5': 'Account type',
		'5.hsa': 'HSA account',
		'5.archer_msa': 'Archer MSA',
		'5.ma_msa': 'Medicare Advantage MSA'
	},
	'5498-sa': {
		payer: 'Trustee name',
		'1': 'Employee/self-employed MSA',
		'2': 'Total contributions made in tax year',
		'3': 'Prior-year contributions made after year-end',
		'4': 'Rollover contributions',
		'5': 'Fair market value of HSA/MSA',
		'6': 'Account type',
		'6.hsa': 'HSA account',
		'6.archer_msa': 'Archer MSA',
		'6.ma_msa': 'Medicare Advantage MSA'
	},
	'ssa-1099': {
		payer: 'Social Security Administration',
		'3': 'Benefits paid',
		'4': 'Benefits repaid',
		'5': 'Net benefits',
		'6': 'Voluntary federal tax withheld'
	},
	'1098': {
		payer: 'Lender / recipient name',
		'1': 'Mortgage interest received',
		'2': 'Outstanding mortgage principal',
		'3': 'Mortgage origination date',
		'4': 'Refund of overpaid interest',
		'5': 'Mortgage insurance premiums',
		'6': 'Points paid on purchase',
		'7': 'Property address same as borrower',
		'9': 'Number of properties securing loan',
		'10': 'Other (e.g. escrow property taxes)',
		'11': 'Mortgage acquisition date'
	},
	'1098-e': {
		payer: 'Lender name',
		'1': 'Student loan interest received'
	},
	'1098-t': {
		payer: 'Educational institution',
		'1': 'Payments received for qualified tuition',
		'5': 'Scholarships or grants'
	},
	w2g: {
		payer: 'Payer name',
		'1': 'Reportable winnings',
		'4': 'Federal income tax withheld',
		'15': 'State income tax withheld'
	}
};

/**
 * Returns a concise human-readable description for a source document box key,
 * or `null` if no built-in label exists.
 */
export function describeDocumentBox(kind: string, boxKey: string): string | null {
	const normKind = kind.trim().toLowerCase();
	const exact = BOX_LABELS[normKind]?.[boxKey];
	if (exact) return exact;

	if (normKind === '1099-b') {
		const lineMatch = /^lines\.(\d+)\.(.+)$/.exec(boxKey);
		if (lineMatch) {
			const innerLabel = BOX_LABELS['1099-b']?.[lineMatch[2]] ?? lineMatch[2];
			return `Line ${Number(lineMatch[1]) + 1} — ${innerLabel}`;
		}
	}

	if (normKind === 'w2') {
		const letterMatch = /^12([a-d])\.(code|amount|year)$/.exec(boxKey);
		if (letterMatch) {
			const part =
				letterMatch[2] === 'code' ? 'Code' : letterMatch[2] === 'amount' ? 'Amount' : 'Year';
			return `Box 12${letterMatch[1]} ${part}`;
		}
		const indexedMatch = /^12\.(\d+)\.(code|amount|year)$/.exec(boxKey);
		if (indexedMatch) {
			const part =
				indexedMatch[2] === 'code' ? 'Code' : indexedMatch[2] === 'amount' ? 'Amount' : 'Year';
			return `Box 12 item ${Number(indexedMatch[1]) + 1} ${part}`;
		}
		const box14Match = /^14\.(\d+)\.(label|code|amount)$/.exec(boxKey);
		if (box14Match) {
			const part =
				box14Match[2] === 'amount' ? 'Amount' : box14Match[2] === 'code' ? 'Code' : 'Label';
			return `Box 14 item ${Number(box14Match[1]) + 1} ${part}`;
		}
	}

	return null;
}
