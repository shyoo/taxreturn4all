<script lang="ts">
	import Icon from './Icon.svelte';
	import { appState } from '../engine/state.svelte';
	import type { InstallKind } from '../engine/types';
	import { isDevVersion } from '../util/version';

	const check = $derived(appState.updateCheck);
	const isDevBuild = $derived(Boolean(check && isDevVersion(check.current_version)));
	const hasUpdate = $derived(Boolean(check?.update_available) && !isDevBuild);
	const canInstall = $derived(
		Boolean(
			hasUpdate &&
				check?.can_auto_install_no_uac &&
				check?.asset_name &&
				check?.asset_url &&
				check?.asset_sha256
		)
	);
	const isReadOnlyMac = $derived(check?.install_kind === 'macos_readonly');

	function closeDialog() {
		if (appState.updateInstalling) return;
		appState.updateDialogOpen = false;
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape') {
			event.preventDefault();
			closeDialog();
		}
	}

	function formatSize(bytes?: number | null): string {
		if (!bytes || bytes <= 0) return '';
		const mb = bytes / (1024 * 1024);
		return `${mb.toFixed(1)} MB`;
	}

	function installKindLabel(kind?: InstallKind): string {
		switch (kind) {
			case 'per_user_nsis':
				return 'Per-user install · No UAC prompt';
			case 'portable':
				return 'Portable install · No UAC prompt';
			case 'system_readonly':
				return 'Protected folder (Program Files)';
			case 'macos_app':
				return 'macOS app bundle';
			case 'macos_readonly':
				return 'Read-only app folder';
			default:
				return 'Manual download';
		}
	}

	async function handleToggleAutoCheck(event: Event) {
		const target = event.currentTarget as HTMLInputElement;
		await appState.setAutoCheckUpdates(target.checked);
	}

	function handleSaveFirst() {
		appState.updateDialogOpen = false;
		void appState.saveCurrentOrPrompt();
	}
</script>

<svelte:window onkeydown={handleKeydown} />

<div
	class="modal-backdrop"
	role="presentation"
	onclick={(e) => {
		if (e.target === e.currentTarget) closeDialog();
	}}
>
	<div
		class="update-dialog"
		role="dialog"
		aria-modal="true"
		aria-labelledby="update-dialog-title"
		tabindex="-1"
	>
		<div class="dialog-header">
			<div class="dialog-title-group">
				<Icon name="refresh" size={18} />
				<h2 id="update-dialog-title">Software Updates</h2>
			</div>
			<button
				type="button"
				class="icon-close-btn"
				onclick={closeDialog}
				disabled={appState.updateInstalling}
				aria-label="Close updates dialog"
			>
				<Icon name="close" size={16} />
			</button>
		</div>

		<div class="dialog-body">
			<div class="version-summary-row">
				<div class="version-item">
					<span class="meta-label">Installed</span>
					<span class="meta-value tabular-nums">
						v{check?.current_version ?? '0.1.1'}
					</span>
				</div>
				{#if check?.latest_version}
					<div class="version-item">
						<span class="meta-label">Latest release</span>
						<span class="meta-value tabular-nums">v{check.latest_version}</span>
					</div>
				{/if}
				{#if check?.install_kind}
					<div class="version-item">
						<span class="meta-label">Install mode</span>
						<span class="meta-value">{installKindLabel(check.install_kind)}</span>
					</div>
				{/if}
			</div>

			{#if appState.updateError}
				<div class="status-note is-error" role="alert">
					<Icon name="error" size={15} />
					<span>{appState.updateError}</span>
				</div>
			{:else if appState.updateInstalling && appState.updateProgress}
				<div class="progress-section" role="status" aria-live="polite">
					<div class="progress-copy">
						<span>{appState.updateProgress.message}</span>
						{#if appState.updateProgress.percent !== null && appState.updateProgress.percent !== undefined}
							<span class="tabular-nums">{appState.updateProgress.percent}%</span>
						{/if}
					</div>
					<div class="progress-track" aria-hidden="true">
						<div
							class="progress-fill"
							style={`width: ${Math.max(4, Math.min(100, appState.updateProgress.percent ?? 10))}%`}
						></div>
					</div>
				</div>
			{:else if appState.updateChecking}
				<div class="status-note" role="status">
					<Icon name="refresh" size={15} />
					<span>Checking GitHub Releases for updates…</span>
				</div>
			{:else if hasUpdate && check}
				<div class="status-note is-available">
					<Icon name="export" size={15} />
					<span>
						<strong>Version v{check.latest_version} is available.</strong>
						{#if check.asset_name}
							{check.asset_name}
							{#if check.asset_size}({formatSize(check.asset_size)}){/if}
						{/if}
					</span>
				</div>

				{#if check.install_note}
					<p class="helper-text">{check.install_note}</p>
				{/if}

				{#if check.asset_sha256}
					<p class="verify-caption">
						Verified via <code>SHA256SUMS.txt</code> before installing:
						<code class="sha-preview">{check.asset_sha256.slice(0, 16)}…</code>
					</p>
				{:else}
					<p class="helper-text is-warning">
						No SHA-256 checksum was found for this asset. Download manually from GitHub Releases to inspect before running.
					</p>
				{/if}

				{#if appState.hasReturn && appState.hasUnsavedChanges}
					<div class="status-note is-warning" role="alert">
						<Icon name="warning" size={15} />
						<div class="unsaved-row">
							<span>You have unsaved changes in your open return. Save before restarting.</span>
							<button type="button" class="btn-secondary-compact" onclick={handleSaveFirst}>
								Save return first
							</button>
						</div>
					</div>
				{/if}

				{#if check.release_notes?.trim()}
					<div class="notes-section">
						<h3 class="section-heading">Release notes</h3>
						<pre class="notes-body">{check.release_notes.trim().slice(0, 2000)}</pre>
					</div>
				{/if}
			{:else if isDevBuild && check}
				<div class="status-note is-current">
					<Icon name="info" size={15} />
					<span>
						Development build (v{check.current_version}). Auto-updates are disabled on local/dev
						builds. Latest published release: v{check.latest_version}.
					</span>
				</div>
				{#if check.install_note}
					<p class="helper-text">{check.install_note}</p>
				{/if}
			{:else if check}
				<div class="status-note is-current">
					<Icon name="check" size={15} />
					<span>You are on the latest release (v{check.current_version}).</span>
				</div>
				{#if check.install_note}
					<p class="helper-text">{check.install_note}</p>
				{/if}
			{/if}

			<div class="dialog-actions">
				{#if canInstall && !isReadOnlyMac}
					<button
						type="button"
						class="btn-primary-action"
						disabled={appState.updateInstalling || appState.updateChecking}
						onclick={() => void appState.installAvailableUpdate()}
					>
						<Icon name="export" size={15} />
						<span>{appState.updateInstalling ? 'Updating…' : 'Update & Restart'}</span>
					</button>
				{:else if hasUpdate && isReadOnlyMac && check?.asset_sha256}
					<button
						type="button"
						class="btn-primary-action"
						disabled={appState.updateInstalling}
						onclick={() => void appState.installAvailableUpdate()}
					>
						<Icon name="export" size={15} />
						<span>Download Verified DMG</span>
					</button>
				{/if}

				<button
					type="button"
					class="btn-secondary-action"
					disabled={appState.updateChecking || appState.updateInstalling}
					onclick={() => void appState.checkForUpdates({ silent: false })}
				>
					<Icon name="refresh" size={14} />
					<span>{appState.updateChecking ? 'Checking…' : 'Check now'}</span>
				</button>

				{#if check?.release_url}
					<button
						type="button"
						class="btn-secondary-action"
						onclick={() => void appState.openReleaseUrl(check.release_url)}
					>
						<span>View on GitHub</span>
					</button>
				{/if}
			</div>
		</div>

		<div class="dialog-footer">
			<label class="auto-check-row">
				<input
					type="checkbox"
					role="switch"
					class="t4a-switch"
					checked={appState.autoCheckUpdates}
					onchange={handleToggleAutoCheck}
				/>
				<span class="auto-check-text">
					<span class="auto-check-label">Check for updates automatically on launch</span>
					<span class="auto-check-sub">
						Contacts GitHub Releases only — never sends tax return data or telemetry.
					</span>
				</span>
			</label>
		</div>
	</div>
</div>

<style>
	.modal-backdrop {
		position: fixed;
		inset: 0;
		z-index: 120;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 1rem;
		background: rgba(15, 23, 42, 0.45);
		backdrop-filter: blur(2px);
	}

	.update-dialog {
		width: min(560px, 100%);
		max-height: min(88vh, 720px);
		display: flex;
		flex-direction: column;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-xl);
		overflow: hidden;
	}

	.dialog-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem;
		padding: 0.9rem 1.25rem;
		border-bottom: 1px solid var(--border-subtle);
	}

	.dialog-title-group {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		color: var(--text-primary);
	}

	.dialog-title-group h2 {
		margin: 0;
		font-size: var(--text-md);
		font-weight: 600;
	}

	.icon-close-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 30px;
		height: 30px;
		border: none;
		border-radius: var(--radius-md);
		background: transparent;
		color: var(--text-muted);
		cursor: pointer;
	}

	.icon-close-btn:hover:not(:disabled) {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.dialog-body {
		padding: 1rem 1.25rem;
		display: flex;
		flex-direction: column;
		gap: 0.75rem;
		overflow-y: auto;
	}

	.version-summary-row {
		display: flex;
		flex-wrap: wrap;
		gap: 1.25rem;
		padding-bottom: 0.75rem;
		border-bottom: 1px solid var(--border-subtle);
	}

	.version-item {
		display: flex;
		flex-direction: column;
		gap: 0.15rem;
	}

	.meta-label {
		font-size: 11px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}

	.meta-value {
		font-size: var(--text-sm);
		font-weight: 500;
		color: var(--text-primary);
	}

	.status-note {
		display: flex;
		align-items: flex-start;
		gap: 0.5rem;
		font-size: var(--text-sm);
		line-height: 1.45;
		color: var(--text-secondary);
		padding: 0.6rem 0.75rem;
		border-radius: var(--radius-md);
		background: var(--bg-subtle);
	}

	.status-note.is-current {
		color: var(--refund);
		background: var(--refund-bg);
	}

	.status-note.is-available {
		color: var(--primary);
		background: var(--primary-subtle);
	}

	.status-note.is-warning {
		color: var(--owed);
		background: var(--owed-bg, #fffbeb);
	}

	.status-note.is-error {
		color: var(--error);
		background: var(--error-bg, #fef2f2);
	}

	.unsaved-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 0.75rem;
		flex: 1;
	}

	.helper-text {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.helper-text.is-warning {
		color: var(--owed);
	}

	.verify-caption {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.verify-caption code {
		font-family: var(--font-mono, ui-monospace, SFMono-Regular, Menlo, Consolas, monospace);
		font-size: 11px;
	}

	.notes-section {
		padding-top: 0.65rem;
		border-top: 1px solid var(--border-subtle);
	}

	.section-heading {
		margin: 0 0 0.4rem;
		font-size: 11px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}

	.notes-body {
		margin: 0;
		max-height: 180px;
		overflow-y: auto;
		white-space: pre-wrap;
		word-break: break-word;
		font-family: var(--font-body);
		font-size: var(--text-xs);
		line-height: 1.5;
		color: var(--text-secondary);
	}

	.progress-section {
		display: flex;
		flex-direction: column;
		gap: 0.4rem;
	}

	.progress-copy {
		display: flex;
		justify-content: space-between;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.progress-track {
		width: 100%;
		height: 8px;
		border-radius: 999px;
		background: var(--bg-subtle);
		overflow: hidden;
	}

	.progress-fill {
		height: 100%;
		background: var(--primary);
		transition: width 160ms ease;
	}

	.dialog-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem;
		padding-top: 0.25rem;
	}

	.btn-primary-action,
	.btn-secondary-action,
	.btn-secondary-compact {
		display: inline-flex;
		align-items: center;
		gap: 0.35rem;
		font-size: var(--text-sm);
		font-weight: 500;
		border-radius: var(--radius-md);
		cursor: pointer;
		white-space: nowrap;
	}

	.btn-primary-action {
		padding: 0.48rem 0.9rem;
		border: 1px solid var(--primary);
		background: var(--primary);
		color: #ffffff;
	}

	.btn-primary-action:hover:not(:disabled) {
		filter: brightness(0.95);
	}

	.btn-secondary-action {
		padding: 0.48rem 0.85rem;
		border: 1px solid var(--border-default, var(--border-subtle));
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	.btn-secondary-action:hover:not(:disabled) {
		background: var(--bg-hover);
	}

	.btn-secondary-compact {
		padding: 0.25rem 0.6rem;
		font-size: var(--text-xs);
		border: 1px solid var(--border-default, var(--border-subtle));
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	button:disabled {
		opacity: 0.6;
		cursor: not-allowed;
	}

	.dialog-footer {
		padding: 0.75rem 1.25rem;
		border-top: 1px solid var(--border-subtle);
		background: var(--bg-canvas);
	}

	.auto-check-row {
		display: flex;
		align-items: center;
		gap: 0.65rem;
		cursor: pointer;
	}

	.auto-check-text {
		display: flex;
		flex-direction: column;
		gap: 0.1rem;
	}

	.auto-check-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.auto-check-sub {
		font-size: 11px;
		color: var(--text-muted);
	}
</style>
