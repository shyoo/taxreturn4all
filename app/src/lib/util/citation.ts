/**
 * Format raw internal source citation keys (e.g. `irs.i1040se.2025 pp.1-12`, `ftb.p540.2025`)
 * into calm, plain-English titles suitable for taxpayer-facing popovers and review cards.
 */

const EXACT_FORM_NAMES: Record<string, string> = {
	f1040: 'Form 1040',
	f1040sa: 'Schedule A',
	f1040sb: 'Schedule B',
	f1040sc: 'Schedule C',
	f1040sd: 'Schedule D',
	f1040se: 'Schedule E',
	f1040sf: 'Schedule F',
	f1040sh: 'Schedule H',
	f1040sse: 'Schedule SE',
	f1040s1: 'Schedule 1',
	f1040s2: 'Schedule 2',
	f1040s3: 'Schedule 3',
	f1040s8812: 'Schedule 8812',
	f1116: 'Form 1116',
	f5329: 'Form 5329',
	f8889: 'Form 8889',
	f8960: 'Form 8960',
	f8962: 'Form 8962',
	f1040x: 'Form 1040-X',
	f1040es: 'Form 1040-ES',
	f1098: 'Form 1098',
	f1098e: 'Form 1098-E',
	f1098t: 'Form 1098-T',
	f1099b: 'Form 1099-B',
	f1099div: 'Form 1099-DIV',
	f1099g: 'Form 1099-G',
	f1099int: 'Form 1099-INT',
	f1099k: 'Form 1099-K',
	f1099misc: 'Form 1099-MISC',
	f1099nec: 'Form 1099-NEC',
	f1099oid: 'Form 1099-OID',
	f1099r: 'Form 1099-R',
	f1099sa: 'Form 1099-SA',
	f5498sa: 'Form 5498-SA',
	fw2: 'Form W-2',
	fw2g: 'Form W-2G',
	f540: 'CA Form 540',
	f540nr: 'CA Form 540NR',
	schca: 'CA Schedule CA (540)',
	p540: 'CA FTB Form 540 Booklet',
	p540nr: 'CA FTB Form 540NR Booklet',
	it201: 'NY Form IT-201',
	it203: 'NY Form IT-203',
	it196: 'NY Form IT-196'
};

const INST_NAMES: Record<string, string> = {
	i1040: 'Form 1040 Instructions',
	i1040gi: 'Form 1040 Instructions',
	i1040sca: 'Schedule A Instructions',
	i1040scb: 'Schedule B Instructions',
	i1040sc: 'Schedule C Instructions',
	i1040sd: 'Schedule D Instructions',
	i1040se: 'Schedule E Instructions',
	i1040sf: 'Schedule F Instructions',
	i1040sh: 'Schedule H Instructions',
	i1040sse: 'Schedule SE Instructions',
	i1040s1: 'Schedule 1 Instructions',
	i1040s2: 'Schedule 2 Instructions',
	i1040s3: 'Schedule 3 Instructions',
	i1040s8812: 'Schedule 8812 Instructions',
	i1040x: 'Form 1040-X Instructions',
	i1099b: 'Form 1099-B Instructions',
	i1099r: 'Form 1099-R Instructions',
	i1116: 'Form 1116 Instructions',
	i2441: 'Form 2441 Instructions',
	i4562: 'Form 4562 Instructions',
	i5329: 'Form 5329 Instructions',
	i8283: 'Form 8283 Instructions',
	i8582: 'Form 8582 Instructions',
	i8606: 'Form 8606 Instructions',
	i8863: 'Form 8863 Instructions',
	i8880: 'Form 8880 Instructions',
	i8889: 'Form 8889 Instructions',
	i8949: 'Form 8949 Instructions',
	i8960: 'Form 8960 Instructions',
	i8962: 'Form 8962 Instructions',
	i8995: 'Form 8995 Instructions',
	i8995a: 'Form 8995-A Instructions',
	iw2: 'Form W-2 Instructions'
};

function formatSingleCitation(raw: string): string {
	const trimmed = raw.trim();
	if (!trimmed) return '';
	// Match tokens like `irs.i1040se.2025 pp.1-12`, `irs.blank.f8889.2025 p.1`, `ftb.p540.2025`,
	// or `irs.i5329.2025 p.8 line 43` without eating trailing spaces before `line`.
	let out = trimmed.replace(
		/\b(irs|ftb|nys|ny|ca)\.(?:blank\.)?([a-z0-9_-]+)\.(\d{4})\b([ \t]+pp?\.[ \t]*[\d–-]+(?:[ \t]*,[ \t]*[\d–-]+)*)?/gi,
		(_full, agencyRaw: string, docRaw: string, year: string, pagesRaw?: string) => {
			const agency = agencyRaw.toLowerCase();
			const doc = docRaw.toLowerCase().replace(/-/g, '');
			let title: string;
			if (doc in INST_NAMES) {
				title = `${agency === 'irs' ? 'IRS ' : ''}${INST_NAMES[doc]} (${year})`;
			} else if (doc in EXACT_FORM_NAMES) {
				title = `${agency === 'irs' ? 'IRS ' : ''}${EXACT_FORM_NAMES[doc]} (${year})`;
			} else if (/^rp-(\d+)-(\d+)$/i.test(docRaw) && agency === 'irs') {
				const [, num, part] = docRaw.match(/^rp-(\d+)-(\d+)$/i)!;
				title = `IRS Rev. Proc. ${num}-${part} (${year})`;
			} else if (/^p\d+[a-z]*$/.test(doc) && agency === 'irs') {
				title = `IRS Pub. ${doc.slice(1).toUpperCase()} (${year})`;
			} else if (/^i\d+[a-z]*$/.test(doc) && agency === 'irs') {
				title = `IRS Form ${doc.slice(1).toUpperCase()} Instructions (${year})`;
			} else if (/^f\d+[a-z]*$/.test(doc) && agency === 'irs') {
				title = `IRS Form ${doc.slice(1).toUpperCase()} (${year})`;
			} else if (agency === 'ftb') {
				title = `CA FTB ${docRaw.toUpperCase()} (${year})`;
			} else if (agency === 'nys' || agency === 'ny') {
				title = `NYS Dept. of Tax ${docRaw.toUpperCase()} (${year})`;
			} else {
				title = `${agency.toUpperCase()} ${docRaw.toUpperCase()} (${year})`;
			}
			const pages = (pagesRaw ?? '').trim().replace(/-/g, '–');
			return pages ? `${title} ${pages}` : title;
		}
	);
	// Also humanize bare IRS instruction/form tokens like `i1116 (2025)` or `i8960 (2025) p.18`.
	out = out.replace(
		/(?<![A-Za-z0-9.])(i\d+[a-z]*|f(?:1040(?:s[a-z0-9]+|x|es)?|\d{3,4}[a-z]*))\s*\((\d{4})\)([ \t]+pp?\.[ \t]*[\d–-]+(?:[ \t]*,[ \t]*[\d–-]+)*)?/gi,
		(full, docRaw: string, year: string, pagesRaw?: string) => {
			const doc = docRaw.toLowerCase();
			let title: string | null = null;
			if (doc in INST_NAMES) title = `IRS ${INST_NAMES[doc]} (${year})`;
			else if (doc in EXACT_FORM_NAMES) title = `IRS ${EXACT_FORM_NAMES[doc]} (${year})`;
			else if (/^i\d+[a-z]*$/.test(doc)) title = `IRS Form ${doc.slice(1).toUpperCase()} Instructions (${year})`;
			else if (/^f\d+[a-z]*$/.test(doc)) title = `IRS Form ${doc.slice(1).toUpperCase()} (${year})`;
			if (!title) return full;
			const pages = (pagesRaw ?? '').trim().replace(/-/g, '–');
			return pages ? `${title} ${pages}` : title;
		}
	);
	// Ensure whitespace separates page numbers from trailing `line N` tokens.
	out = out.replace(/(\bpp?\.\s*[\d–-]+)(line\b)/gi, '$1 $2');
	return out;
}

export function formatCitation(raw: string | null | undefined): string {
	if (!raw) return '';
	return raw
		.split(';')
		.map((part) => formatSingleCitation(part))
		.filter(Boolean)
		.join(' · ');
}
