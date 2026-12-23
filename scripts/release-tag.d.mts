export interface ParsedTag {
	name: string;
	version: string;
	triple: [number, number, number];
	prerelease: string | null;
}

export interface ReleasePlan {
	version: string;
	commit: string;
	since: string | null;
	why: string;
}

export function parseTag(name: string): ParsedTag | null;
export function compareVersions(a: string, b: string): number;
export function bumpTriple(
	triple: [number, number, number],
	kind: 'patch' | 'minor' | 'major'
): [number, number, number];
export function parseGitHubRepo(remoteUrl: string): string | null;
export function planRelease(options: {
	tags: Array<{ name: string; commit: string }>;
	request: string;
	bump?: 'patch' | 'minor' | 'major' | null;
	head: string;
}): ReleasePlan;
export function readTags(cwd: string): Array<{ name: string; commit: string }>;
