<script lang="ts">
	import { onMount } from 'svelte';
	import Icon from './Icon.svelte';
	import UnlockReturnDialog from './UnlockReturnDialog.svelte';
	import { appState, errorMessage } from '../engine/state.svelte';
	import { isPassphraseRequiredError } from '../util/crypto';
	import type { HistorySnapshotMeta } from '../engine/types';

	let busyId = $state<string | null>(null);
	let savingSettings = $state(false);
	let snapshotBusy = $state(false);
	let clearBusy = $state(false);
	let dialogError = $state('');
	let statusNote = $state('');
	let pendingUnlockSnapshot = $state<HistorySnapshotMeta | null>(null);
	let unlockBusy = $state(false);
	let unlockError = $state('');

	let maxAgeDays = $state(appState.historyMaxAgeDays);
	let maxSnapshots = $state(appState.historyMaxSnapshots);
	let intervalSecs = $state(appState.autoSaveIntervalSecs);

	$effect(() => {
		maxAgeDays = appState.historyMaxAgeDays;
		maxSnapshots = appState.historyMaxSnapshots;
		intervalSecs = appState.autoSaveIntervalSecs;
	});

	onMount(() => {
		void appState.loadAutoSaveState();
	});

	function closeDialog() {
		if (busyId || unlockBusy || snapshotBusy || clearBusy) return;
		appState.historyDialogOpen = false;
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape' && !pendingUnlockSnapshot) {
			event.preventDefault();
			closeDialog();
		}
	}

	function fileDisplayName(path: string): string {
		const parts = path.split(/[\\/]/);
		return parts[parts.length - 1] || path;
	}

	function formatTimestamp(ms: number): string {
		return new Date(ms).toLocaleString(undefined, {
			month: 'short',
			day: 'numeric',
			hour: 'numeric',
			minute: '2-digit',
			second: '2-digit'
		});
	}

	function formatSize(bytes: number): string {
		if (bytes < 1024) return `${bytes} B`;
		return `${(bytes / 1024).toFixed(1)} KB`;
	}

	function formatJurisdictions(jurisdictions: string[]): string {
		return jurisdictions.map((j) => j.toUpperCase()).join(', ');
	}

	async function handleToggleEnabled(event: Event) {
		const target = event.currentTarget as HTMLInputElement;
		await persistSettings({ enabled: target.checked });
	}

	async function handleIntervalChange(event: Event) {
		const target = event.currentTarget as HTMLSelectElement;
		const secs = Number.parseInt(target.value, 10);
		if (Number.isFinite(secs)) {
			await persistSettings({ interval_secs: secs });
		}
	}

	async function handleRetentionApply(event?: SubmitEvent) {
		event?.preventDefault();
		await persistSettings({
			max_age_days: Number(maxAgeDays) || 14,
			max_snapshots: Number(maxSnapshots) || 50
		});
	}

	async function persistSettings(update: {
		enabled?: boolean;
		interval_secs?: number;
		max_age_days?: number;
		max_snapshots?: number;
	}) {
		savingSettings = true;
		dialogError = '';
		statusNote = '';
		try {
			const res = await appState.updateAutoSaveSettings(update);
			if (res && res.pruned_count > 0) {
				statusNote = `Updated settings and pruned ${res.pruned_count} older ${
					res.pruned_count === 1 ? 'snapshot' : 'snapshots'
				}.`;
			} else {
				statusNote = 'Auto-save preferences saved.';
			}
		} catch (err) {
			dialogError = errorMessage(err);
		} finally {
			savingSettings = false;
		}
	}

	async function handleSaveNow() {
		if (!appState.hasReturn || snapshotBusy) return;
		snapshotBusy = true;
		dialogError = '';
		statusNote = '';
		try {
			const saved = await appState.runAutoSaveNow(true);
			statusNote = saved ? 'Snapshot saved to encrypted history.' : 'No changes to record.';
		} catch (err) {
			dialogError = errorMessage(err);
		} finally {
			snapshotBusy = false;
		}
	}

	async function handleRestore(snap: HistorySnapshotMeta) {
		if (busyId) return;
		dialogError = '';
		statusNote = '';
		if (snap.encrypted_with_passphrase) {
			pendingUnlockSnapshot = snap;
			unlockError = '';
			return;
		}
		busyId = snap.id;
		try {
			await appState.restoreHistorySnapshot({ id: snap.id });
			appState.historyDialogOpen = false;
		} catch (err) {
			if (isPassphraseRequiredError(err)) {
				pendingUnlockSnapshot = snap;
				unlockError = '';
			} else {
				dialogError = errorMessage(err);
			}
		} finally {
			busyId = null;
		}
	}

	async function handleUnlockRestore(passphrase: string) {
		if (!pendingUnlockSnapshot) return;
		unlockBusy = true;
		unlockError = '';
		try {
			await appState.restoreHistorySnapshot({
				id: pendingUnlockSnapshot.id,
				passphrase
			});
			pendingUnlockSnapshot = null;
			appState.historyDialogOpen = false;
		} catch (err) {
			unlockError = errorMessage(err);
		} finally {
			unlockBusy = false;
		}
	}

	async function handleDelete(snap: HistorySnapshotMeta) {
		if (busyId) return;
		busyId = snap.id;
		dialogError = '';
		statusNote = '';
		try {
			await appState.deleteHistorySnapshot(snap.id);
		} catch (err) {
			dialogError = errorMessage(err);
		} finally {
			busyId = null;
		}
	}

	async function handleClearAll() {
		if (clearBusy || appState.historySnapshots.length === 0) return;
		clearBusy = true;
		dialogError = '';
		statusNote = '';
		try {
			const count = await appState.clearHistorySnapshots();
			statusNote = `Cleared ${count} saved ${count === 1 ? 'snapshot' : 'snapshots'}.`;
		} catch (err) {
			dialogError = errorMessage(err);
		} finally {
			clearBusy = false;
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="history-backdrop">
	<div
		class="history-panel"
		role="dialog"
		tabindex="-1"
		aria-modal="true"
		aria-labelledby="history-modal-title"
	>
		<div class="history-header">
			<div class="history-title-wrap">
				<span class="history-icon" aria-hidden="true"><Icon name="history" size={18} /></span>
				<div>
					<h2 id="history-modal-title" class="history-title">Auto-Save &amp; Version History</h2>
					<p class="history-subtitle">
						Snapshots stay encrypted locally at rest and expire automatically after {appState.historyMaxAgeDays} days or {appState.historyMaxSnapshots} saves.
					</p>
				</div>
			</div>
			<div class="history-header-actions">
				{#if appState.hasReturn && appState.engine.autosaveReturn}
					<button
						type="button"
						class="btn-secondary"
						disabled={snapshotBusy}
						onclick={handleSaveNow}
					>
						<Icon name="save" size={14} />
						<span>{snapshotBusy ? 'Saving…' : 'Save snapshot now'}</span>
					</button>
				{/if}
				<button
					type="button"
					class="btn-icon-close"
					aria-label="Close version history"
					onclick={closeDialog}
				>
					<Icon name="close" size={16} />
				</button>
			</div>
		</div>

		<form class="settings-section" onsubmit={handleRetentionApply}>
			<div class="settings-row">
				<label class="switch-label" for="autosave-enabled-switch">
					<input
						id="autosave-enabled-switch"
						type="checkbox"
						role="switch"
						class="t4a-switch"
						checked={appState.autoSaveEnabled}
						disabled={savingSettings}
						onchange={handleToggleEnabled}
					/>
					<span>Auto-save</span>
				</label>

				<div class="inline-field">
					<label class="inline-label" for="autosave-interval-select">Every</label>
					<select
						id="autosave-interval-select"
						class="compact-select"
						value={String(intervalSecs)}
						disabled={!appState.autoSaveEnabled || savingSettings}
						onchange={handleIntervalChange}
					>
						<option value="10">10 sec</option>
						<option value="15">15 sec</option>
						<option value="30">30 sec</option>
						<option value="60">1 min</option>
						<option value="300">5 min</option>
					</select>
				</div>

				<div class="inline-field">
					<label class="inline-label" for="history-max-age-input">Keep</label>
					<input
						id="history-max-age-input"
						type="number"
						min="1"
						max="365"
						class="compact-number"
						bind:value={maxAgeDays}
						disabled={savingSettings}
					/>
					<span class="inline-unit">days</span>
				</div>

				<div class="inline-field">
					<label class="inline-label" for="history-max-count-input">Max</label>
					<input
						id="history-max-count-input"
						type="number"
						min="1"
						max="500"
						class="compact-number"
						bind:value={maxSnapshots}
						disabled={savingSettings}
					/>
					<span class="inline-unit">saves</span>
				</div>

				<button type="submit" class="btn-secondary btn-compact" disabled={savingSettings}>
					{savingSettings ? 'Saving…' : 'Apply retention'}
				</button>
			</div>

			{#if statusNote}
				<p class="history-status" role="status">{statusNote}</p>
			{/if}
			{#if dialogError}
				<p class="history-error" role="alert">{dialogError}</p>
			{/if}
		</form>

		<div class="snapshots-section">
			<div class="snapshots-heading-row">
				<span class="section-heading">Saved Versions ({appState.historySnapshots.length})</span>
			</div>

			{#if appState.historySnapshots.length === 0}
				<div class="empty-history">
					No saved versions yet. As you edit a return, auto-save and manual saves are recorded here encrypted locally.
				</div>
			{:else}
				<ul class="snapshot-list">
					{#each appState.historySnapshots as snap (snap.id)}
						<li class="snapshot-row">
							<div class="snapshot-meta">
								<div class="snapshot-top">
									<span class="snapshot-time tabular-nums">{formatTimestamp(snap.created_at_ms)}</span>
									<span class="snapshot-trigger">
										{snap.trigger === 'auto' ? 'Auto-save' : 'Manual save'}
									</span>
									<span class="snapshot-scope">
										TY{snap.tax_year} · {formatJurisdictions(snap.jurisdictions)}
									</span>
									{#if snap.encrypted_with_passphrase}
										<span class="snapshot-lock" title="Passphrase encrypted" aria-label="Passphrase encrypted">
											<Icon name="lock" size={12} />
										</span>
									{/if}
								</div>
								<div class="snapshot-sub">
									<span>{snap.source_path ? fileDisplayName(snap.source_path) : 'Unsaved draft'}</span>
									<span>· {snap.fact_count} {snap.fact_count === 1 ? 'fact' : 'facts'}</span>
									<span>· {snap.document_count} {snap.document_count === 1 ? 'doc' : 'docs'}</span>
									<span class="tabular-nums">· {formatSize(snap.size_bytes)}</span>
								</div>
							</div>
							<div class="snapshot-actions">
								<button
									type="button"
									class="btn-secondary btn-compact"
									disabled={busyId !== null}
									onclick={() => void handleRestore(snap)}
								>
									<Icon name="undo" size={13} />
									<span>{busyId === snap.id ? 'Restoring…' : 'Restore'}</span>
								</button>
								<button
									type="button"
									class="btn-delete btn-compact"
									aria-label={`Delete snapshot from ${formatTimestamp(snap.created_at_ms)}`}
									disabled={busyId !== null}
									onclick={() => void handleDelete(snap)}
								>
									<Icon name="trash" size={13} />
									<span>Delete</span>
								</button>
							</div>
						</li>
					{/each}
				</ul>
			{/if}
		</div>

		<div class="history-footer">
			<div>
				{#if appState.historySnapshots.length > 0}
					<button
						type="button"
						class="btn-delete"
						disabled={clearBusy || busyId !== null}
						onclick={handleClearAll}
					>
						<Icon name="trash" size={14} />
						<span>{clearBusy ? 'Clearing…' : 'Clear history'}</span>
					</button>
				{/if}
			</div>
			<button type="button" class="btn-secondary" onclick={closeDialog}>Close</button>
		</div>
	</div>
</div>

{#if pendingUnlockSnapshot}
	<UnlockReturnDialog
		filePath={pendingUnlockSnapshot.source_path ?? `Snapshot (${formatTimestamp(pendingUnlockSnapshot.created_at_ms)})`}
		busy={unlockBusy}
		error={unlockError}
		onUnlock={handleUnlockRestore}
		onCancel={() => {
			pendingUnlockSnapshot = null;
			unlockError = '';
		}}
	/>
{/if}

<style>
	.history-backdrop {
		position: fixed;
		inset: 0;
		z-index: 60;
		background: var(--bg-overlay);
		backdrop-filter: blur(4px);
		display: flex;
		align-items: center;
		justify-content: center;
		padding: var(--space-4);
	}

	.history-panel {
		width: 100%;
		max-width: 760px;
		max-height: min(86vh, 720px);
		background: var(--bg-surface);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-xl);
		box-shadow: var(--shadow-xl);
		padding: var(--space-4);
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.history-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.history-title-wrap {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2-5);
		flex: 1 1 0;
		min-width: 0;
	}

	.history-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 32px;
		height: 32px;
		border-radius: var(--radius-md);
		background: var(--primary-subtle);
		color: var(--primary);
		flex-shrink: 0;
	}

	.history-title {
		margin: 0;
		font-size: var(--text-md);
		font-weight: 700;
		color: var(--text-primary);
	}

	.history-subtitle {
		margin: 2px 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-muted);
		line-height: 1.4;
	}

	.history-header-actions {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		flex-shrink: 0;
	}

	.btn-icon-close {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 32px;
		height: 32px;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		background: transparent;
		color: var(--text-muted);
		cursor: pointer;
	}

	.btn-icon-close:hover {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.settings-section {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-3);
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.settings-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-3);
	}

	.switch-label {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
		cursor: pointer;
	}

	.inline-field {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
	}

	.inline-label,
	.inline-unit {
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.compact-select {
		height: 30px;
		padding: 0 var(--space-2);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		max-width: 8.5rem;
	}

	.compact-number {
		width: 4.5rem;
		height: 30px;
		padding: 0 var(--space-2);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
	}

	.history-status {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--refund);
	}

	.history-error {
		margin: 0;
		padding: var(--space-2) var(--space-2-5);
		border: 1px solid var(--owed-border);
		border-radius: var(--radius-md);
		background: var(--owed-bg);
		color: var(--owed);
		font-size: var(--text-xs);
	}

	.snapshots-section {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-3);
		display: flex;
		flex-direction: column;
		min-height: 0;
		flex: 1;
	}

	.snapshots-heading-row {
		margin-bottom: var(--space-2);
	}

	.section-heading {
		font-size: 11px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}

	.empty-history {
		padding: var(--space-4) 0;
		font-size: var(--text-sm);
		color: var(--text-muted);
	}

	.snapshot-list {
		list-style: none;
		margin: 0;
		padding: 0;
		overflow-y: auto;
		max-height: 360px;
	}

	.snapshot-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-2-5) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.snapshot-row:last-child {
		border-bottom: none;
	}

	.snapshot-meta {
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.snapshot-top {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-sm);
	}

	.snapshot-time {
		font-weight: 600;
		color: var(--text-primary);
	}

	.snapshot-trigger {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--primary);
	}

	.snapshot-scope {
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.snapshot-lock {
		display: inline-flex;
		color: var(--text-muted);
	}

	.snapshot-sub {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1);
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.snapshot-actions {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		flex-shrink: 0;
	}

	.history-footer {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-3);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
	}

	.btn-secondary,
	.btn-delete {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		min-height: 32px;
		padding: 0 var(--space-3);
		border-radius: var(--radius-md);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-secondary {
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	.btn-secondary:hover:not(:disabled) {
		background: var(--bg-hover);
		border-color: var(--border-strong);
	}

	.btn-delete {
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--owed);
	}

	.btn-delete:hover:not(:disabled) {
		background: var(--owed-bg);
		border-color: var(--owed-border);
	}

	.btn-compact {
		min-height: 30px;
		padding: 0 var(--space-2-5);
	}

	button:disabled {
		opacity: 0.55;
		cursor: not-allowed;
	}

	@media (max-width: 640px) {
		.history-header {
			flex-wrap: wrap;
		}
		.snapshot-row {
			flex-direction: column;
			align-items: flex-start;
		}
	}
</style>
