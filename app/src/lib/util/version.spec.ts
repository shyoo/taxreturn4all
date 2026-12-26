import { describe, expect, it } from 'vitest';
import {
	BASE_VERSION,
	isSemver,
	resolveVersion,
	stripBuildMetadata,
	stripPrerelease,
	toWixVersion,
	versionFromDescribe
} from '../../../../scripts/version.mjs';
import {
	bumpTriple,
	compareVersions,
	parseTag,
	planRelease
} from '../../../../scripts/release-tag.mjs';
import { formatDisplayVersion, isDevVersion } from './version';

describe('version resolution', () => {
	it('validates semver strings and strips build metadata', () => {
		expect(BASE_VERSION).toBe('0.1.1');
		expect(isSemver('0.1.0')).toBe(true);
		expect(isSemver('0.2.0-rc.1')).toBe(true);
		expect(isSemver('0.1.0+7.gabc1234.dirty')).toBe(true);
		expect(isSemver('v0.1.0')).toBe(false);
		expect(isSemver('not-a-version')).toBe(false);

		expect(stripBuildMetadata('0.1.0')).toBe('0.1.0');
		expect(stripBuildMetadata('0.2.0-rc.1+3.gabc1234')).toBe('0.2.0-rc.1');
		expect(stripPrerelease('0.1.4')).toBe('0.1.4');
		expect(stripPrerelease('0.1.4-rc.1')).toBe('0.1.4');
		expect(stripPrerelease('0.1.4-rc.2+3.gabc1234')).toBe('0.1.4');
		expect(() => stripPrerelease('invalid')).toThrow(/not a semver version/);
	});

	it('converts prerelease versions to WiX-safe numeric identifiers', () => {
		expect(toWixVersion('0.1.1')).toBe('0.1.1');
		expect(toWixVersion('0.1.1+2.gabc1234')).toBe('0.1.1');
		expect(toWixVersion('0.1.1-rc.3')).toBe('0.1.1-3');
		expect(toWixVersion('0.1.1-rc.3+2.gabc1234')).toBe('0.1.1-3');
		expect(toWixVersion('0.1.1-beta.12')).toBe('0.1.1-12');
		expect(toWixVersion('0.1.1-alpha')).toBe('0.1.1');
		expect(toWixVersion('0.1.1-rc.70000')).toBe('0.1.1');
	});

	it('parses git describe output including prereleases, counts, and dirty state', () => {
		expect(versionFromDescribe('v0.1.0-0-gabc1234')).toBe('0.1.0');
		expect(versionFromDescribe('v0.1.0-7-gabc1234')).toBe('0.1.0+7.gabc1234');
		expect(versionFromDescribe('v0.2.0-rc.1-0-gabc1234')).toBe('0.2.0-rc.1');
		expect(versionFromDescribe('v0.2.0-rc.1-2-gabc1234-dirty')).toBe('0.2.0-rc.1+2.gabc1234.dirty');
		expect(versionFromDescribe('v0.1.0-0-gabc1234-dirty')).toBe('0.1.0+dirty');
		expect(versionFromDescribe('garbage')).toBeNull();
	});

	it('honors T4A_VERSION override and falls back cleanly outside git', () => {
		expect(resolveVersion({ env: { T4A_VERSION: 'v0.1.0' } })).toBe('0.1.0');
		expect(resolveVersion({ env: { T4A_VERSION: '0.2.0-rc.2' } })).toBe('0.2.0-rc.2');
		expect(() => resolveVersion({ env: { T4A_VERSION: 'bad' } })).toThrow(
			/T4A_VERSION is not a semver version/
		);
		expect(resolveVersion({ cwd: 'C:\\path-does-not-exist-t4a', env: {} })).toBe('0.1.1');
	});
});

describe('release-tag planning', () => {
	it('parses tags, compares semver precedence, and bumps triples', () => {
		expect(parseTag('v0.1.0')).toEqual({
			name: 'v0.1.0',
			version: '0.1.0',
			triple: [0, 1, 0],
			prerelease: null
		});
		expect(parseTag('v0.2.0-rc.1')?.prerelease).toBe('rc.1');
		expect(parseTag('0.1.0')).toBeNull();

		expect(compareVersions('0.1.0-rc.1', '0.1.0-rc.2')).toBeLessThan(0);
		expect(compareVersions('0.1.0-rc.2', '0.1.0')).toBeLessThan(0);
		expect(compareVersions('0.1.0', '0.1.1-rc.1')).toBeLessThan(0);
		expect(compareVersions('0.1.1-rc.1', '0.1.1')).toBeLessThan(0);

		expect(bumpTriple([0, 1, 0], 'patch')).toEqual([0, 1, 1]);
		expect(bumpTriple([0, 1, 3], 'minor')).toEqual([0, 2, 0]);
		expect(bumpTriple([0, 2, 3], 'major')).toEqual([1, 0, 0]);
	});

	it('plans initial 0.1.1 baseline, subsequent bumps, rcs, and promotion on rc commit', () => {
		const head = '1111111111111111111111111111111111111111';
		const rcCommit = '2222222222222222222222222222222222222222';

		expect(planRelease({ tags: [], request: 'patch', head })).toMatchObject({
			version: '0.1.1',
			commit: head,
			since: null
		});
		expect(planRelease({ tags: [], request: 'rc', head })).toMatchObject({
			version: '0.1.1-rc.1',
			commit: head
		});

		const withBaseline = [{ name: 'v0.1.0', commit: head }];
		expect(planRelease({ tags: withBaseline, request: 'patch', head })).toMatchObject({
			version: '0.1.1',
			since: 'v0.1.0'
		});
		expect(planRelease({ tags: withBaseline, request: 'minor', head })).toMatchObject({
			version: '0.2.0',
			since: 'v0.1.0'
		});
		expect(planRelease({ tags: withBaseline, request: 'rc', head })).toMatchObject({
			version: '0.1.1-rc.1',
			since: 'v0.1.0'
		});

		const withOpenRc = [
			{ name: 'v0.1.0', commit: head },
			{ name: 'v0.1.1-rc.1', commit: rcCommit }
		];
		expect(planRelease({ tags: withOpenRc, request: 'rc', head })).toMatchObject({
			version: '0.1.1-rc.2',
			commit: head
		});
		expect(planRelease({ tags: withOpenRc, request: 'promote', head })).toMatchObject({
			version: '0.1.1',
			commit: rcCommit,
			since: 'v0.1.0'
		});
		expect(() => planRelease({ tags: withBaseline, request: '0.1.0', head })).toThrow(
			/never goes backwards/
		);
	});
});

describe('formatDisplayVersion', () => {
	it('separates short semver from build metadata', () => {
		expect(formatDisplayVersion('0.1.0')).toEqual({
			short: '0.1.0',
			full: '0.1.0',
			hasBuildMeta: false
		});
		expect(formatDisplayVersion('v0.1.0+5.gabc1234.dirty')).toEqual({
			short: '0.1.0',
			full: '0.1.0+5.gabc1234.dirty',
			hasBuildMeta: true
		});
		expect(isDevVersion('0.1.4+2.gdda281b')).toBe(true);
		expect(isDevVersion('1.4.2+2')).toBe(true);
		expect(isDevVersion('0.1.4+dirty')).toBe(true);
		expect(isDevVersion('0.1.4-rc.1+2')).toBe(true);
		expect(isDevVersion('0.1.4')).toBe(false);
		expect(isDevVersion('v0.1.4')).toBe(false);
		expect(isDevVersion('0.1.4-rc.1')).toBe(false);
		expect(isDevVersion('0.1.4+')).toBe(false);
	});
});
