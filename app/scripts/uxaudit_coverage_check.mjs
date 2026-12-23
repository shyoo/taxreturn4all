#!/usr/bin/env node
/**
 * uxaudit_coverage_check.mjs — Verifies every captured screen in manifest.json has a
 * non-empty audit entry in the markdown report, and prints severity counts.
 */
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { REPO_ROOT } from './uxaudit_driver.mjs';
import { checkAuditCoverage } from './uxaudit_probe.mjs';

function parseArgs(argv) {
	let manifestPath = '';
	let reportPath = '';
	for (let i = 0; i < argv.length; i += 1) {
		if (argv[i] === '--manifest' && argv[i + 1]) manifestPath = argv[++i];
		else if (argv[i] === '--report' && argv[i + 1]) reportPath = argv[++i];
	}
	if (!manifestPath || !reportPath) {
		throw new Error('Usage: node app/scripts/uxaudit_coverage_check.mjs --manifest <manifest.json> --report <report.md>');
	}
	return {
		manifestPath: resolve(REPO_ROOT, manifestPath),
		reportPath: resolve(REPO_ROOT, reportPath)
	};
}

async function main() {
	const { manifestPath, reportPath } = parseArgs(process.argv.slice(2));
	const manifest = JSON.parse(await readFile(manifestPath, 'utf8'));
	const report = await readFile(reportPath, 'utf8');
	const result = checkAuditCoverage(manifest, report);

	console.log(`Screens covered: ${result.coveredIds.length}/${result.totalScreens}`);
	console.log(
		`Severities: 🔴 ${result.severityCounts.blocker} · 🟠 ${result.severityCounts.broken} · 🟡 ${result.severityCounts.confusing} · 🔵 ${result.severityCounts.polish}`
	);
	if (result.missingIds.length > 0) {
		console.error(`Missing screen sections: ${result.missingIds.join(', ')}`);
	}
	if (result.emptyIds.length > 0) {
		console.error(`Empty/placeholder screen sections: ${result.emptyIds.join(', ')}`);
	}
	if (!result.ok) {
		process.exit(1);
	}
}

main().catch((err) => {
	console.error(err.message || err);
	process.exit(1);
});
