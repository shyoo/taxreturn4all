import { describe, expect, it } from 'vitest';
import {
	BASE_VERSION,
	isSemver,
	resolveVersion,
	stripBuildMetadata,
	versionFromDescribe
} from '../../../../scripts/version.mjs';
import {
	bumpTriple,
	compareVersions,
	parseGitHubRepo,
	parseTag,
	planRelease
} from '../../../../scripts/release-tag.mjs';
import { judge } from '../../../../scripts/check-release-base.mjs';
import {
	findMatchingRcTags,
	validatePromotableAssets
} from '../../../../scripts/release-promote.mjs';

describe('scripts/version.mjs', () => {
	it('uses 0.1.1 as the baseline version and validates semver strings', () => {
		expect(BASE_VERSION).toBe('0.1.1');
		expect(isSemver('0.1.1')).toBe(true);
		expect(isSemver('0.1.1-rc.1')).toBe(true);
		expect(isSemver('0.1.1+4.gabc1234.dirty')).toBe(true);
		expect(isSemver('v0.1.1')).toBe(false);
		expect(isSemver('0.1')).toBe(false);
		expect(stripBuildMetadata('0.1.1+4.gabc1234')).toBe('0.1.1');
		expect(stripBuildMetadata('0.2.0-rc.1+dirty')).toBe('0.2.0-rc.1');
		expect(() => stripBuildMetadata('invalid')).toThrow(/not a semver version/);
	});

	it('parses git describe output and honors T4A_VERSION override', () => {
		expect(versionFromDescribe('v0.1.1-0-gabc1234')).toBe('0.1.1');
		expect(versionFromDescribe('v0.1.1-3-gabc1234')).toBe('0.1.1+3.gabc1234');
		expect(versionFromDescribe('v0.2.0-rc.1-0-gabc1234-dirty')).toBe('0.2.0-rc.1+dirty');
		expect(versionFromDescribe('v0.2.0-rc.1-2-gabc1234-dirty')).toBe('0.2.0-rc.1+2.gabc1234.dirty');
		expect(versionFromDescribe('not-describe')).toBeNull();
		expect(resolveVersion({ env: { T4A_VERSION: 'v0.1.1-rc.1' } })).toBe('0.1.1-rc.1');
		expect(resolveVersion({ cwd: 'C:\\definitely-missing-t4a-dir', env: {} })).toBe('0.1.1');
	});
});

describe('scripts/release-tag.mjs', () => {
	it('parses GitHub HTTPS and SSH remote URLs', () => {
		expect(parseGitHubRepo('https://github.com/shyoo/taxreturn4all.git')).toBe(
			'shyoo/taxreturn4all'
		);
		expect(parseGitHubRepo('https://github.com/shyoo/taxreturn4all')).toBe('shyoo/taxreturn4all');
		expect(parseGitHubRepo('git@github.com:shyoo/taxreturn4all.git')).toBe('shyoo/taxreturn4all');
		expect(parseGitHubRepo('ssh://git@github.com/shyoo/taxreturn4all.git')).toBe(
			'shyoo/taxreturn4all'
		);
		expect(parseGitHubRepo('https://gitlab.com/org/repo.git')).toBeNull();
		expect(parseGitHubRepo('')).toBeNull();
	});

	it('orders semver versions properly including prereleases', () => {
		expect(parseTag('v0.1.1-rc.1')).toEqual({
			name: 'v0.1.1-rc.1',
			version: '0.1.1-rc.1',
			triple: [0, 1, 1],
			prerelease: 'rc.1'
		});
		expect(compareVersions('0.1.1-rc.1', '0.1.1-rc.2')).toBeLessThan(0);
		expect(compareVersions('0.1.1-rc.2', '0.1.1-rc.10')).toBeLessThan(0);
		expect(compareVersions('0.1.1-rc.10', '0.1.1')).toBeLessThan(0);
		expect(compareVersions('0.1.1', '0.1.2-rc.1')).toBeLessThan(0);
		expect(compareVersions('0.1.2-rc.1', '0.2.0-rc.1')).toBeLessThan(0);
		expect(compareVersions('0.2.0', '0.2.0')).toBe(0);
		expect(bumpTriple([0, 1, 1], 'patch')).toEqual([0, 1, 2]);
		expect(bumpTriple([0, 1, 1], 'minor')).toEqual([0, 2, 0]);
		expect(bumpTriple([0, 1, 1], 'major')).toEqual([1, 0, 0]);
	});

	it('plans rc, promote, patch, minor, major, and literal versions from the 0.1.1 baseline', () => {
		const head = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
		const rcCommit = 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';

		expect(planRelease({ tags: [], request: 'patch', head })).toMatchObject({
			version: '0.1.1',
			commit: head,
			since: null
		});
		expect(planRelease({ tags: [], request: 'minor', head })).toMatchObject({
			version: '0.2.0',
			commit: head,
			since: null
		});
		expect(planRelease({ tags: [], request: 'major', head })).toMatchObject({
			version: '1.0.0',
			commit: head,
			since: null
		});
		expect(planRelease({ tags: [], request: 'rc', head })).toMatchObject({
			version: '0.1.1-rc.1',
			commit: head,
			since: null
		});
		expect(planRelease({ tags: [], request: 'rc', bump: 'minor', head })).toMatchObject({
			version: '0.2.0-rc.1',
			commit: head,
			since: null
		});

		const withRc = [{ name: 'v0.1.1-rc.1', commit: rcCommit }];
		expect(planRelease({ tags: withRc, request: 'rc', head })).toMatchObject({
			version: '0.1.1-rc.2',
			commit: head
		});
		expect(planRelease({ tags: withRc, request: 'promote', head })).toMatchObject({
			version: '0.1.1',
			commit: rcCommit
		});

		const withFinal = [{ name: 'v0.1.1', commit: rcCommit }];
		expect(planRelease({ tags: withFinal, request: 'patch', head })).toMatchObject({
			version: '0.1.2',
			since: 'v0.1.1'
		});
		expect(planRelease({ tags: withFinal, request: 'rc', head })).toMatchObject({
			version: '0.1.2-rc.1',
			since: 'v0.1.1'
		});
		expect(planRelease({ tags: withFinal, request: 'rc', bump: 'minor', head })).toMatchObject({
			version: '0.2.0-rc.1',
			since: 'v0.1.1'
		});
		expect(planRelease({ tags: withFinal, request: '0.3.0-rc.1', head })).toMatchObject({
			version: '0.3.0-rc.1',
			since: 'v0.1.1'
		});
		expect(() => planRelease({ tags: withFinal, request: 'promote', head })).toThrow(
			/nothing to promote/
		);
		expect(() => planRelease({ tags: withFinal, request: '0.1.1', head })).toThrow(
			/never goes backwards/
		);
	});
});

describe('scripts/check-release-base.mjs', () => {
	it('accepts a clean synced base and refuses ahead, behind, or dirty trunks', () => {
		expect(
			judge({
				trunkBranch: 'main',
				trunkAhead: 0,
				headBehind: 0,
				trunkDirty: []
			})
		).toEqual([]);

		const ahead = judge({
			trunkBranch: 'main',
			trunkAhead: 2,
			headBehind: 0,
			trunkDirty: []
		});
		expect(ahead).toHaveLength(1);
		expect(ahead[0]).toMatch(/2 commit\(s\) ahead of origin\/main/);

		const behind = judge(
			{
				trunkBranch: 'main',
				trunkAhead: 0,
				headBehind: 3,
				trunkDirty: []
			},
			'release'
		);
		expect(behind).toHaveLength(1);
		expect(behind[0]).toMatch(/3 commit\(s\) behind origin\/release/);

		const dirty = judge({
			trunkBranch: 'main',
			trunkAhead: 1,
			headBehind: 1,
			trunkDirty: ['a.rs', 'b.rs', 'c.rs', 'd.rs']
		});
		expect(dirty).toHaveLength(3);
		expect(dirty[2]).toMatch(/4 uncommitted change\(s\) \(a\.rs, b\.rs, c\.rs, …\)/);
	});
});

describe('scripts/release-promote.mjs', () => {
	it('finds matching RC tags on the same commit sorted highest first', () => {
		const sha = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
		const otherSha = 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';
		const tags = [
			{ name: 'v0.1.4-rc.1', commit: sha },
			{ name: 'v0.1.4-rc.3', commit: sha },
			{ name: 'v0.1.4-rc.2', commit: otherSha },
			{ name: 'v0.1.4-rc.10', commit: sha },
			{ name: 'v0.1.5-rc.1', commit: sha },
			{ name: 'v0.1.4', commit: sha }
		];

		expect(findMatchingRcTags({ tags, commit: sha, targetVersion: '0.1.4' })).toEqual([
			'v0.1.4-rc.10',
			'v0.1.4-rc.3',
			'v0.1.4-rc.1'
		]);
		expect(findMatchingRcTags({ tags, commit: sha, targetVersion: '0.1.4-rc.1' })).toEqual([]);
		expect(findMatchingRcTags({ tags, commit: otherSha, targetVersion: '0.1.4' })).toEqual([
			'v0.1.4-rc.2'
		]);
		expect(findMatchingRcTags({ tags, commit: 'cccccccccccccccccccccccccccccccccccccccc', targetVersion: '0.1.4' })).toEqual([]);
	});

	it('validates promotable RC SHA256SUMS and rejects legacy -rc. or partial-platform releases', () => {
		const h = 'a'.repeat(64);
		const validSums = [
			`${h}  Tax-Return-4-All_0.1.4_x64-setup.exe`,
			`${h}  Tax-Return-4-All_0.1.4_x64_en-US.msi`,
			`${h}  Tax-Return-4-All_0.1.4_x64-portable.zip`,
			`${h}  Tax-Return-4-All_0.1.4_aarch64.dmg`,
			`${h}  Tax-Return-4-All_0.1.4_x64.dmg`,
			`${h}  Tax-Return-4-All_0.1.4_amd64.deb`
		].join('\n');
		expect(validatePromotableAssets(validSums, '0.1.4')).toMatchObject({ ok: true });

		const withoutLinux = validSums.split('\n').slice(0, -1).join('\n');
		expect(validatePromotableAssets(withoutLinux, '0.1.4')).toMatchObject({
			ok: false,
			reason: expect.stringMatching(/linux=false/)
		});
		expect(validatePromotableAssets(validSums.replace('_amd64.deb', '_arm64.deb'), '0.1.4'))
			.toMatchObject({ ok: false, reason: expect.stringMatching(/linux=false/) });

		const legacyRcSums = [
			`${h}  Tax-Return-4-All_0.1.4-rc.1_x64-setup.exe`,
			`${h}  Tax-Return-4-All_0.1.4-rc.1_aarch64.dmg`
		].join('\n');
		expect(validatePromotableAssets(legacyRcSums, '0.1.4')).toMatchObject({
			ok: false,
			reason: expect.stringMatching(/-rc\./)
		});

		const windowsOnly = `${h}  Tax-Return-4-All_0.1.4_x64-setup.exe`;
		expect(validatePromotableAssets(windowsOnly, '0.1.4')).toMatchObject({
			ok: false,
			reason: expect.stringMatching(/macos=false/)
		});

		const wrongVersion = [
			`${h}  Tax-Return-4-All_0.1.3_x64-setup.exe`,
			`${h}  Tax-Return-4-All_0.1.3_aarch64.dmg`
		].join('\n');
		expect(validatePromotableAssets(wrongVersion, '0.1.4')).toMatchObject({
			ok: false,
			reason: expect.stringMatching(/_0\.1\.4_/)
		});

		expect(validatePromotableAssets('', '0.1.4')).toMatchObject({ ok: false });
	});
});
