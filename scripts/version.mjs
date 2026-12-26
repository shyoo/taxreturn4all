// The one place Tax Return 4 All's version is decided, and it is decided by git, not by a file.
//
// Modeled on Warmstart's tag-driven versioning:
//   - a release build is told its version by the environment (`T4A_VERSION`, from the tag name);
//   - any other build asks `git describe --tags --match v* --long --dirty`:
//       - on a clean tagged commit (`v0.1.0`), it resolves to `0.1.0`;
//       - past a tag, it resolves to `<tag>+<count>.g<sha>[.dirty]`;
//   - before any `v*` tag exists, it starts at the `0.1.1` baseline (`0.1.1+g<sha>[.dirty]`),
//     falling back to `0.1.1` when git is unavailable.
//
//   node scripts/version.mjs        # prints the full version (e.g. 0.1.1+g1a2b3c4)
//   node scripts/version.mjs --base # prints the Tauri/installer-safe version without +metadata
//   node scripts/version.mjs --core # prints the X.Y.Z core version without -prerelease or +metadata
//   node scripts/version.mjs --wix  # prints a WiX .msi-safe version (numeric prerelease <= 65535)

import { execFileSync, spawnSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

export const BASE_VERSION = '0.1.1';

const SEMVER = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+([0-9A-Za-z.-]+))?$/;

/** Is this a valid semver string? */
export function isSemver(value) {
	return typeof value === 'string' && SEMVER.test(value);
}

/** Strip `+...` build metadata so installers / Tauri bundle config accept the version cleanly. */
export function stripBuildMetadata(version) {
	if (!isSemver(version)) {
		throw new Error(`not a semver version: ${JSON.stringify(version)}`);
	}
	const plus = version.indexOf('+');
	return plus === -1 ? version : version.slice(0, plus);
}

/** Strip `-...` prerelease and `+...` build metadata, returning the `X.Y.Z` core semver. */
export function stripPrerelease(version) {
	const base = stripBuildMetadata(version);
	const dash = base.indexOf('-');
	return dash === -1 ? base : base.slice(0, dash);
}

/**
 * Convert a semver string into a WiX `.msi`-safe version.
 *
 * WiX rejects non-numeric prerelease identifiers (such as `0.1.1-rc.3`) and numeric
 * identifiers above 65535. For numeric-ending prereleases we keep the trailing integer
 * (`0.1.1-rc.3` -> `0.1.1-3`); otherwise we strip the prerelease tag (`0.1.1-alpha` -> `0.1.1`).
 */
export function toWixVersion(version) {
	const base = stripBuildMetadata(version);
	const match = /^(\d+\.\d+\.\d+)(?:-(.+))?$/.exec(base);
	if (!match) {
		throw new Error(`not a semver version: ${JSON.stringify(version)}`);
	}
	const [, core, prerelease] = match;
	if (!prerelease) return base;
	const trailingNumber = /(?:^|\.)(\d+)$/.exec(prerelease);
	if (trailingNumber) {
		const num = Number(trailingNumber[1]);
		if (Number.isInteger(num) && num >= 0 && num <= 65535) {
			return `${core}-${num}`;
		}
	}
	return core;
}

/**
 * `git describe --tags --match v* --long --dirty` -> a semver string.
 *
 * `v0.1.0-7-gcced61f` -> `0.1.0+7.gcced61f`
 * `v0.2.0-rc.1-0-gabc1234` -> `0.2.0-rc.1`
 * `v0.1.0-0-gabc1234-dirty` -> `0.1.0+dirty`
 */
export function versionFromDescribe(description) {
	let rest = description.trim();
	const dirty = rest.endsWith('-dirty');
	if (dirty) rest = rest.slice(0, -'-dirty'.length);
	const found = /^v?(.+)-(\d+)-g([0-9a-f]+)$/.exec(rest);
	if (!found) return null;
	const [, tag, count, sha] = found;
	if (!isSemver(tag) || tag.includes('+')) return null;
	const metadata = [];
	if (Number(count) > 0) metadata.push(count, `g${sha}`);
	if (dirty) metadata.push('dirty');
	return metadata.length === 0 ? tag : `${tag}+${metadata.join('.')}`;
}

const git = (cwd, ...argv) =>
	execFileSync('git', argv, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();

function isTrackedDirty(cwd) {
	const res = spawnSync('git', ['diff-index', '--quiet', 'HEAD', '--'], {
		cwd,
		stdio: 'ignore'
	});
	return res.status !== 0 && res.status !== null;
}

/**
 * Resolve the version this checkout builds as. `T4A_VERSION` (with or without a leading `v`)
 * wins when set.
 */
export function resolveVersion({ cwd = process.cwd(), env = process.env } = {}) {
	const told = (env.T4A_VERSION ?? '').trim().replace(/^v/, '');
	if (told) {
		if (!isSemver(told)) {
			throw new Error(`T4A_VERSION is not a semver version: ${JSON.stringify(told)}`);
		}
		return told;
	}
	try {
		const described = versionFromDescribe(
			git(cwd, 'describe', '--tags', '--match', 'v*', '--long', '--dirty')
		);
		if (described) return described;
	} catch {
		// No git, no v* tag reachable yet, or a shallow checkout: fall through to BASE_VERSION.
	}
	try {
		const sha = git(cwd, 'rev-parse', '--short', 'HEAD');
		const metadata = [`g${sha}`];
		if (isTrackedDirty(cwd)) metadata.push('dirty');
		return `${BASE_VERSION}+${metadata.join('.')}`;
	} catch {
		return BASE_VERSION;
	}
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
	const args = process.argv.slice(2);
	const version = resolveVersion();
	if (args.includes('--wix')) {
		console.log(toWixVersion(version));
	} else if (args.includes('--core')) {
		console.log(stripPrerelease(version));
	} else if (args.includes('--base')) {
		console.log(stripBuildMetadata(version));
	} else {
		console.log(version);
	}
}
