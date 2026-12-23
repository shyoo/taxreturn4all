// Cut a release or bump version tag: decide the version, check the base, tag, optionally push.
// No commit is ever made and no manifest file is edited (`scripts/version.mjs` reads the tag).
//
//   node scripts/release-tag.mjs plan <patch|minor|major|rc|promote|version> [--bump patch|minor|major]
//   node scripts/release-tag.mjs cut <version> (--notes <file> | --message <text>) [--commit <sha>] [--push] [--wait] [--dry-run]

import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { judge, measure } from './check-release-base.mjs';
import { BASE_VERSION } from './version.mjs';

const TAG = /^v(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.]+))?$/;

/** `v0.2.0-rc.1` -> `{ name, version, triple, prerelease }`; anything else -> null. */
export function parseTag(name) {
	const found = TAG.exec(name.trim());
	if (!found) return null;
	const triple = [Number(found[1]), Number(found[2]), Number(found[3])];
	return {
		name: `v${found[1]}.${found[2]}.${found[3]}${found[4] ? `-${found[4]}` : ''}`,
		version: name.trim().slice(1),
		triple,
		prerelease: found[4] ?? null
	};
}

const compareTriples = (a, b) => a[0] - b[0] || a[1] - b[1] || a[2] - b[2];

/** Semver order: `0.1.0-rc.1 < 0.1.0-rc.2 < 0.1.0 < 0.1.1-rc.1 < 0.1.1`. */
export function compareVersions(a, b) {
	const left = parseTag(`v${a}`);
	const right = parseTag(`v${b}`);
	if (!left || !right) throw new Error(`not a version: ${!left ? a : b}`);
	const byTriple = compareTriples(left.triple, right.triple);
	if (byTriple !== 0) return byTriple;
	if (left.prerelease === right.prerelease) return 0;
	if (left.prerelease === null) return 1;
	if (right.prerelease === null) return -1;
	const l = left.prerelease.split('.');
	const r = right.prerelease.split('.');
	for (let i = 0; i < Math.max(l.length, r.length); i++) {
		if (l[i] === undefined) return -1;
		if (r[i] === undefined) return 1;
		const numeric = /^\d+$/.test(l[i]) && /^\d+$/.test(r[i]);
		const c = numeric ? Number(l[i]) - Number(r[i]) : l[i].localeCompare(r[i]);
		if (c !== 0) return c;
	}
	return 0;
}

export function bumpTriple([major, minor, patch], kind) {
	if (kind === 'major') return [major + 1, 0, 0];
	if (kind === 'minor') return [major, minor + 1, 0];
	if (kind === 'patch') return [major, minor, patch + 1];
	throw new Error(`unknown bump: ${kind}`);
}

/** Parse `owner/repo` from a GitHub HTTPS or SSH remote URL; returns null for non-GitHub URLs. */
export function parseGitHubRepo(remoteUrl) {
	const trimmed = String(remoteUrl ?? '').trim();
	const https = /^https?:\/\/github\.com\/([^/\s]+)\/([^/\s]+?)(?:\.git)?\/?$/i.exec(trimmed);
	if (https) return `${https[1]}/${https[2]}`;
	const ssh = /^git@github\.com:([^/\s]+)\/([^/\s]+?)(?:\.git)?$/i.exec(trimmed);
	if (ssh) return `${ssh[1]}/${ssh[2]}`;
	const sshProto = /^ssh:\/\/git@github\.com\/([^/\s]+)\/([^/\s]+?)(?:\.git)?\/?$/i.exec(trimmed);
	if (sshProto) return `${sshProto[1]}/${sshProto[2]}`;
	return null;
}

const rcNumber = (tag) => {
	const found = /^rc\.(\d+)$/.exec(tag.prerelease ?? '');
	return found ? Number(found[1]) : null;
};

/**
 * Decide which version the next tag names, and on which commit.
 *
 * Accepts `request`: `'patch' | 'minor' | 'major' | 'rc' | 'promote'` or a literal `X.Y.Z[-rc.N]`.
 */
export function planRelease({ tags, request, bump = null, head }) {
	const baseline = parseTag(`v${BASE_VERSION}`);
	const baselineTriple = baseline ? baseline.triple : [0, 1, 1];
	const known = tags
		.map((tag) => {
			const parsed = parseTag(tag.name);
			return parsed ? { ...parsed, commit: tag.commit } : null;
		})
		.filter(Boolean);
	known.sort((a, b) => compareVersions(a.version, b.version));
	const finals = known.filter((tag) => tag.prerelease === null);
	const lastFinal = finals.at(-1) ?? null;
	const baseTriple = lastFinal?.triple ?? [0, 0, 0];
	const openRcs = known.filter(
		(tag) => rcNumber(tag) !== null && compareTriples(tag.triple, baseTriple) > 0
	);
	const since = lastFinal?.name ?? null;
	const top = known.at(-1) ?? null;

	if (request === 'patch' || request === 'minor' || request === 'major') {
		if (!lastFinal && openRcs.length === 0) {
			const version =
				request === 'major'
					? '1.0.0'
					: request === 'minor'
						? bumpTriple(baselineTriple, 'minor').join('.')
						: BASE_VERSION;
			return {
				version,
				commit: head,
				since: null,
				why: `initial ${version} baseline`
			};
		}
		const triple = bumpTriple(baseTriple, request);
		const version = triple.join('.');
		if (top && compareVersions(version, top.version) <= 0) {
			throw new Error(
				`v${version} is not above the highest existing tag ${top.name}; use \`promote\` or a higher bump.`
			);
		}
		return {
			version,
			commit: head,
			since,
			why: lastFinal ? `${request} bump from ${lastFinal.name}` : `first ${request} release`
		};
	}

	if (request === 'rc') {
		let triple;
		if (!lastFinal && openRcs.length === 0) {
			if (bump === 'major') triple = [1, 0, 0];
			else if (bump === 'minor') triple = bumpTriple(baselineTriple, 'minor');
			else if (!bump || bump === 'patch') triple = baselineTriple;
			else throw new Error(`unknown bump: ${bump}`);
		} else if (bump) {
			triple = bumpTriple(baseTriple, bump);
		} else if (openRcs.length > 0) {
			triple = openRcs.at(-1).triple;
		} else {
			triple = bumpTriple(baseTriple, 'patch');
		}
		const inSeries = openRcs.filter((tag) => compareTriples(tag.triple, triple) === 0);
		const next = inSeries.length === 0 ? 1 : Math.max(...inSeries.map(rcNumber)) + 1;
		const version = `${triple.join('.')}-rc.${next}`;
		if (top && compareVersions(version, top.version) <= 0) {
			throw new Error(
				`v${version} is not above the highest existing tag ${top.name}; a release never goes backwards.`
			);
		}
		return {
			version,
			commit: head,
			since,
			why:
				inSeries.length === 0
					? `starts the ${triple.join('.')} series`
					: `continues ${inSeries.at(-1).name}`
		};
	}

	if (request === 'promote') {
		const rc = openRcs.at(-1);
		if (!rc) {
			throw new Error(
				`nothing to promote: no rc tag above ${lastFinal?.name ?? 'any final'}. Cut one with \`plan rc\` first.`
			);
		}
		const version = rc.triple.join('.');
		return {
			version,
			commit: rc.commit,
			since,
			why: `promotes ${rc.name}, on its own commit`
		};
	}

	const literal = parseTag(`v${request}`);
	if (!literal) {
		throw new Error(
			`not a version: ${JSON.stringify(request)} (want patch, minor, major, rc, promote, or 1.2.3[-rc.N])`
		);
	}
	if (top && compareVersions(literal.version, top.version) <= 0) {
		throw new Error(
			`${literal.name} is not above the highest existing tag ${top.name}; a release never goes backwards.`
		);
	}
	return { version: literal.version, commit: head, since, why: 'chosen by hand' };
}

const git = (cwd, ...argv) =>
	execFileSync('git', argv, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();

function hasRemote(cwd, remote = 'origin') {
	const out = git(cwd, 'remote');
	return out
		.split(/\r?\n/)
		.map((r) => r.trim())
		.includes(remote);
}

function refExists(cwd, ref) {
	return (
		spawnSync('git', ['rev-parse', '--verify', '--quiet', ref], { cwd, stdio: 'ignore' }).status ===
		0
	);
}

function resolveTargetBranchRef(cwd, preferRemote = false) {
	if (preferRemote && hasRemote(cwd, 'origin') && refExists(cwd, 'refs/remotes/origin/main')) {
		return 'origin/main';
	}
	if (!preferRemote && hasRemote(cwd, 'origin') && refExists(cwd, 'refs/remotes/origin/main')) {
		if (refExists(cwd, 'refs/heads/main')) {
			return 'main';
		}
		return 'origin/main';
	}
	if (refExists(cwd, 'refs/heads/main')) return 'main';
	return 'HEAD';
}

function resolveReleaseRepo(cwd) {
	const envRepo = (process.env.T4A_RELEASE_REPO ?? '').trim();
	if (envRepo) return envRepo;
	if (!hasRemote(cwd, 'origin')) return null;
	try {
		return parseGitHubRepo(git(cwd, 'remote', 'get-url', 'origin'));
	} catch {
		return null;
	}
}

function ciStatus(repository, sha) {
	const out = execFileSync(
		'gh',
		[
			'api',
			`repos/${repository}/actions/workflows/ci.yml/runs?head_sha=${sha}&per_page=10`,
			'--jq',
			'[.workflow_runs[] | {id, event, status, conclusion}]'
		],
		{ encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }
	);
	const runs = JSON.parse(out).filter((run) => run.event === 'push');
	return runs[0] ?? null;
}

function waitForCi(run) {
	const result = spawnSync('gh', ['run', 'watch', String(run.id), '--exit-status'], {
		stdio: 'inherit'
	});
	return result.status === 0;
}

export function readTags(cwd) {
	const out = git(
		cwd,
		'for-each-ref',
		'refs/tags/v*',
		'--format=%(refname:short) %(*objectname)%(objectname)'
	);
	return out
		.split(/\r?\n/)
		.filter(Boolean)
		.map((line) => {
			const [name, shas] = line.split(' ');
			return { name, commit: shas.slice(0, 40) };
		});
}

function usage(message) {
	console.error(`⛔ ${message}`);
	console.error(
		'usage: release-tag.mjs plan <patch|minor|major|rc|promote|version> [--bump patch|minor|major] | cut <version> (--notes <file> | --message <text>) [--commit sha] [--push] [--wait] [--dry-run]'
	);
	process.exit(1);
}

function main(argv) {
	const [command, subject, ...rest] = argv;
	const option = (name) => {
		const idx = rest.indexOf(name);
		return idx !== -1 && idx + 1 < rest.length ? rest[idx + 1] : null;
	};
	const flag = (name) => rest.includes(name);
	const cwd = process.cwd();

	if (command === 'plan') {
		if (!subject) usage('plan needs patch, minor, major, rc, promote, or a version');
		const originPresent = hasRemote(cwd, 'origin');
		if (originPresent) {
			spawnSync('git', ['fetch', '--quiet', '--tags', 'origin'], { cwd, stdio: 'ignore' });
		}
		const targetRef = resolveTargetBranchRef(cwd, false);
		let plan;
		try {
			plan = planRelease({
				tags: readTags(cwd),
				request: subject,
				bump: option('--bump'),
				head: git(cwd, 'rev-parse', targetRef)
			});
		} catch (err) {
			console.error(`⛔ ${err instanceof Error ? err.message : err}`);
			process.exit(1);
		}
		console.log(`version ${plan.version}`);
		console.log(`commit ${plan.commit}`);
		console.log(`target ${targetRef}`);
		console.log(`since ${plan.since ?? '(no final release yet)'}`);
		console.log(`why ${plan.why}`);
		console.log(
			plan.version.includes('-')
				? 'publishes as a pre-release: invisible to /releases/latest'
				: 'publishes as latest: /releases/latest points here'
		);
		return;
	}

	if (command !== 'cut') usage(`unknown command ${JSON.stringify(command ?? '')}`);
	const cleanVersion = (subject ?? '').trim().replace(/^v/, '');
	const tag = parseTag(`v${cleanVersion}`);
	if (!tag) {
		usage(`cut needs a semver version without +metadata, got ${JSON.stringify(subject ?? '')}`);
	}

	const notesPath = option('--notes');
	const inlineMessage = option('--message');
	if (!notesPath && !inlineMessage) usage('cut needs --notes <file> or --message <text>');
	if (notesPath && inlineMessage) usage('pass either --notes or --message, not both');

	const rawBody = notesPath ? readFileSync(notesPath, 'utf8') : inlineMessage;
	const body = rawBody.replace(/\r\n/g, '\n').trim();
	if (!body) usage('release notes/message cannot be empty');
	if (/^#\s/m.test(body)) {
		usage(
			`notes must not contain a top-level # heading; the release title is "Tax Return 4 All ${tag.name}"`
		);
	}

	const doPush = flag('--push');
	const doWait = flag('--wait');
	const dryRun = flag('--dry-run');
	const originPresent = hasRemote(cwd, 'origin');
	const problems = [];

	if (doPush && !originPresent) {
		problems.push('--push was requested, but git remote `origin` is not configured.');
	}

	if (doPush && originPresent) {
		try {
			const facts = measure(cwd, { target: 'main', fetch: true });
			problems.push(...judge(facts, 'main'));
		} catch (err) {
			problems.push(
				`could not verify release base against origin/main: ${err instanceof Error ? err.message : err}`
			);
		}
	}

	if (originPresent) {
		spawnSync('git', ['fetch', '--quiet', '--tags', 'origin'], { cwd, stdio: 'ignore' });
	}

	const targetRef = resolveTargetBranchRef(cwd, doPush);
	const commit = git(cwd, 'rev-parse', option('--commit') ?? targetRef);

	if (spawnSync('git', ['merge-base', '--is-ancestor', commit, targetRef], { cwd }).status !== 0) {
		problems.push(`${commit.slice(0, 7)} is not on \`${targetRef}\`; land changes before tagging.`);
	}
	if (readTags(cwd).some((known) => known.name === tag.name)) {
		problems.push(`${tag.name} already exists locally.`);
	}
	if (doPush && originPresent) {
		const remoteTag = git(cwd, 'ls-remote', '--tags', 'origin', `refs/tags/${tag.name}`);
		if (remoteTag) problems.push(`${tag.name} already exists on origin.`);
	}
	try {
		planRelease({ tags: readTags(cwd), request: tag.version, head: commit });
	} catch (err) {
		problems.push(String(err instanceof Error ? err.message : err));
	}

	const repository = doPush && originPresent ? resolveReleaseRepo(cwd) : null;
	if (doPush && originPresent) {
		if (!repository) {
			problems.push(
				'could not determine GitHub owner/repo from `origin` (set T4A_RELEASE_REPO or configure a GitHub origin URL).'
			);
		} else {
			let run = null;
			try {
				run = ciStatus(repository, commit);
			} catch (err) {
				problems.push(
					`could not query GitHub Actions CI status for ${commit.slice(0, 7)} on ${repository}: ${err instanceof Error ? err.message : err}`
				);
			}
			if (run) {
				if (run.status !== 'completed') {
					if (doWait) {
						console.log(`CI run ${run.id} is ${run.status}; waiting…`);
						if (!waitForCi(run)) problems.push(`CI run ${run.id} did not succeed.`);
					} else {
						problems.push(
							`CI run ${run.id} is still ${run.status}: pass --wait, or \`gh run watch ${run.id}\` and cut again.`
						);
					}
				} else if (run.conclusion !== 'success') {
					problems.push(`CI run ${run.id} concluded ${run.conclusion} on ${commit.slice(0, 7)}.`);
				}
			} else if (problems.every((p) => !p.includes('could not query GitHub Actions CI status'))) {
				problems.push(
					`no CI run found for ${commit.slice(0, 7)} on ${repository}; was it pushed to main?`
				);
			}
		}
	}

	if (problems.length > 0) {
		for (const problem of problems) console.error(`⛔ ${problem}`);
		console.error(`Refusing to tag ${tag.name}.`);
		process.exit(1);
	}

	const message = `Tax Return 4 All ${tag.name}\n\n${body}\n`;
	if (dryRun) {
		console.log(
			`would tag ${tag.name} on ${commit} (target ${targetRef})${doPush ? ' and push to origin' : ' (local only)'}, with message:\n\n${message}`
		);
		return;
	}

	const scratch = mkdtempSync(join(tmpdir(), 't4a-tag-'));
	try {
		const file = join(scratch, 'message.md');
		writeFileSync(file, message);
		// `--cleanup=verbatim`: git would otherwise strip the `#` lines markdown headings are made of.
		git(cwd, 'tag', '--annotate', '--cleanup=verbatim', '--file', file, tag.name, commit);
		if (doPush) {
			git(cwd, 'push', 'origin', `refs/tags/${tag.name}`);
		}
	} finally {
		rmSync(scratch, { recursive: true, force: true });
	}

	console.log(
		`tagged ${tag.name} on ${commit.slice(0, 7)}${doPush ? ' and pushed to origin' : ' (local only)'}.`
	);
	if (doPush && repository) {
		console.log(`The Release workflow is building it: gh run list --workflow release.yml --limit 1`);
		console.log(
			`It publishes to https://github.com/${repository}/releases/tag/${tag.name}${tag.prerelease ? ' as a pre-release' : ' as latest'}.`
		);
	}
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
	main(process.argv.slice(2));
}
