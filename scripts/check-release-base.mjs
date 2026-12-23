// Is this checkout a safe base to cut a release from?
//
// Modeled on Warmstart's check-release-base gate:
//   - refuses if the trunk's checked-out branch is ahead of `origin/<target>` (unpushed commits);
//   - refuses if HEAD is behind `origin/<target>` (stale base);
//   - refuses if the trunk has uncommitted tracked changes.
//
// The facts are read out of git, from a worktree or the trunk alike, because branch refs are
// shared through the common directory. Any problem is printed and exits 1.
//
//   node scripts/check-release-base.mjs [--repo <path>] [--target <branch>] [--no-fetch]

import { execFileSync } from 'node:child_process';
import { dirname } from 'node:path';
import { pathToFileURL } from 'node:url';

const run = (cwd, ...argv) =>
	execFileSync('git', argv, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();

/**
 * Measure the trunk and current checkout relative to `origin/<target>`.
 */
export function measure(repo, { target = 'main', fetch = true } = {}) {
	if (fetch) run(repo, 'fetch', '--quiet', 'origin', target);
	const trunk = dirname(run(repo, 'rev-parse', '--path-format=absolute', '--git-common-dir'));
	let trunkBranch = target;
	try {
		trunkBranch = run(trunk, 'rev-parse', '--abbrev-ref', 'HEAD');
	} catch {
		// Bare or detached trunk: judge the target branch ref instead.
	}
	const counts = (range) =>
		run(repo, 'rev-list', '--left-right', '--count', range).split(/\s+/).map(Number);
	const [trunkBehind, trunkAhead] = counts(`origin/${target}...${trunkBranch}`);
	const [headBehind] = counts(`origin/${target}...HEAD`);
	let trunkDirty = [];
	try {
		// Not through `run`: porcelain's leading space is data (` M file`), and trim eats it.
		trunkDirty = execFileSync('git', ['status', '--porcelain', '--untracked-files=no'], {
			cwd: trunk,
			encoding: 'utf8',
			stdio: ['ignore', 'pipe', 'pipe']
		})
			.split(/\r?\n/)
			.filter(Boolean)
			.map((line) => line.slice(3));
	} catch {
		// No working tree there: nothing can be dirty.
	}
	return { trunk, trunkBranch, trunkAhead, trunkBehind, headBehind, trunkDirty };
}

/** Return refusal sentences; an empty list means the release base is safe. */
export function judge({ trunkAhead, headBehind, trunkDirty, trunkBranch }, target = 'main') {
	const problems = [];
	if (trunkAhead > 0) {
		problems.push(
			`the trunk's ${trunkBranch} is ${trunkAhead} commit(s) ahead of origin/${target}: a release cut now would not ` +
				`contain them. Push the trunk first (/push there), then cut.`
		);
	}
	if (headBehind > 0) {
		problems.push(
			`this branch is ${headBehind} commit(s) behind origin/${target}: rebase onto it before cutting a release, ` +
				`or the release is tagged on a base origin has already moved past.`
		);
	}
	if (trunkDirty.length > 0) {
		const named = trunkDirty.slice(0, 3).join(', ') + (trunkDirty.length > 3 ? ', …' : '');
		problems.push(
			`the trunk has ${trunkDirty.length} uncommitted change(s) (${named}): commit or discard them so what ships ` +
				`is what the trunk runs.`
		);
	}
	return problems;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
	const args = process.argv.slice(2);
	const option = (name, fallback) => {
		const idx = args.indexOf(name);
		return idx !== -1 && idx + 1 < args.length ? args[idx + 1] : fallback;
	};
	const target = option('--target', 'main');
	const facts = measure(option('--repo', process.cwd()), {
		target,
		fetch: !args.includes('--no-fetch')
	});
	const problems = judge(facts, target);
	if (problems.length === 0) {
		if (facts.trunkBehind > 0) {
			console.log(
				`note: the trunk's ${facts.trunkBranch} is ${facts.trunkBehind} commit(s) behind origin/${target}; pull it before building locally.`
			);
		}
		console.log(
			`release base ok: the trunk (${facts.trunk}) has nothing origin/${target} lacks, and HEAD contains origin/${target}.`
		);
	} else {
		for (const problem of problems) console.error(`⛔ ${problem}`);
		console.error('Refusing to prepare a release from this base.');
		process.exit(1);
	}
}
