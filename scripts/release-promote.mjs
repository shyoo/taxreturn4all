// Zero-rebuild RC promotion eligibility helpers for `.github/workflows/release.yml`.
//
// When a final release tag (`vX.Y.Z`) points at the exact commit of an existing
// `vX.Y.Z-rc.N` pre-release whose artifacts were built with the core `X.Y.Z` version
// (and include Windows, macOS, and Linux installers), `release.yml` can skip rebuilding
// and republish those verified artifacts directly.
//
//   node scripts/release-promote.mjs candidates --tag <vX.Y.Z> --commit <sha>
//   node scripts/release-promote.mjs validate-sums --file <path> --core <X.Y.Z>

import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { parseTag, readTags } from './release-tag.mjs';

const FINAL_CORE_RE = /^\d+\.\d+\.\d+$/;
const SHA256_LINE_RE = /^([0-9a-fA-F]{64})\s+\*?(.+)$/;

/**
 * Find `v<targetVersion>-rc.<N>` tags pointing to `commit`, ordered highest RC number first.
 * Returns `[]` if `targetVersion` is invalid or carries a prerelease suffix.
 */
export function findMatchingRcTags({ tags, commit, targetVersion }) {
	const cleanTarget = String(targetVersion ?? '')
		.trim()
		.replace(/^v/, '');
	const cleanCommit = String(commit ?? '').trim();
	if (!FINAL_CORE_RE.test(cleanTarget) || !cleanCommit) return [];

	const rcPrefix = `v${cleanTarget}-rc.`;
	const matches = [];
	for (const entry of tags ?? []) {
		if (!entry || entry.commit !== cleanCommit) continue;
		const name = String(entry.name ?? '');
		if (!name.startsWith(rcPrefix)) continue;
		const parsed = parseTag(name);
		if (!parsed || !parsed.prerelease) continue;
		const rcMatch = /^rc\.(\d+)$/.exec(parsed.prerelease);
		if (!rcMatch) continue;
		matches.push({ name, rcNum: Number(rcMatch[1]) });
	}
	matches.sort((a, b) => b.rcNum - a.rcNum);
	return matches.map((m) => m.name);
}

/**
 * Validate a `SHA256SUMS.txt` file from a candidate RC release before zero-rebuild promotion.
 * Rejects legacy RCs whose filenames still contain `-rc.` or do not match `_<coreVersion>_`,
 * and requires a Windows installer, a macOS `.dmg`, and a Linux amd64 `.deb`.
 */
export function validatePromotableAssets(sha256sumsText, coreVersion) {
	const cleanCore = String(coreVersion ?? '')
		.trim()
		.replace(/^v/, '');
	if (!FINAL_CORE_RE.test(cleanCore)) {
		return { ok: false, files: [], reason: `invalid core version: ${JSON.stringify(coreVersion)}` };
	}

	const files = [];
	for (const rawLine of String(sha256sumsText ?? '').split(/\r?\n/)) {
		const line = rawLine.trim();
		if (!line) continue;
		const match = SHA256_LINE_RE.exec(line);
		if (!match) continue;
		const filename = match[2].trim();
		if (filename) files.push(filename);
	}

	if (files.length === 0) {
		return { ok: false, files, reason: 'SHA256SUMS.txt lists no valid checksummed artifacts.' };
	}

	const expectedToken = `_${cleanCore}_`;
	for (const name of files) {
		if (/-rc\./i.test(name)) {
			return {
				ok: false,
				files,
				reason: `artifact "${name}" was built with a prerelease -rc. version; rebuild required.`
			};
		}
		if (!name.includes(expectedToken)) {
			return {
				ok: false,
				files,
				reason: `artifact "${name}" does not carry core version token "${expectedToken}".`
			};
		}
	}

	const hasWindows = files.some((f) => f.endsWith('-setup.exe') || f.endsWith('.msi'));
	const hasMacos = files.some((f) => f.endsWith('.dmg'));
	const hasLinux = files.some((f) => f.endsWith('_amd64.deb'));
	if (!hasWindows || !hasMacos || !hasLinux) {
		return {
			ok: false,
			files,
			reason: `incomplete platform coverage (windows=${hasWindows}, macos=${hasMacos}, linux=${hasLinux}).`
		};
	}

	return { ok: true, files };
}

function getOption(args, name) {
	const idx = args.indexOf(name);
	return idx !== -1 && idx + 1 < args.length ? args[idx + 1] : null;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
	const [command, ...rest] = process.argv.slice(2);
	if (command === 'candidates') {
		const tag = getOption(rest, '--tag');
		const commit = getOption(rest, '--commit');
		if (!tag || !commit) {
			console.error('usage: release-promote.mjs candidates --tag <vX.Y.Z> --commit <sha>');
			process.exit(1);
		}
		const matches = findMatchingRcTags({
			tags: readTags(process.cwd()),
			commit,
			targetVersion: tag
		});
		for (const name of matches) {
			console.log(name);
		}
	} else if (command === 'validate-sums') {
		const file = getOption(rest, '--file');
		const core = getOption(rest, '--core');
		if (!file || !core) {
			console.error('usage: release-promote.mjs validate-sums --file <path> --core <X.Y.Z>');
			process.exit(1);
		}
		const contents = readFileSync(file, 'utf8');
		const result = validatePromotableAssets(contents, core);
		if (!result.ok) {
			console.error(result.reason ?? 'RC artifacts are not promotable.');
			process.exit(1);
		}
	} else {
		console.error(
			'usage: release-promote.mjs candidates --tag <vX.Y.Z> --commit <sha> | validate-sums --file <path> --core <X.Y.Z>'
		);
		process.exit(1);
	}
}
