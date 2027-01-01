<script lang="ts">
	import Icon from '../components/Icon.svelte';
	import UnlockReturnDialog from '../components/UnlockReturnDialog.svelte';
	import { appState, errorMessage } from '../engine/state.svelte';
	import { inferLegacyResumeState, normalizeInterviewPage } from '../engine/guided';
	import { MockEngine } from '../engine/mock';
	import { readFileAsBase64 } from '../util/bytes';
	import { isPassphraseRequiredError } from '../util/crypto';
	import type { ReturnHandle, StateMeta } from '../engine/types';

	let selectedYear = $state(2025);
	let selectedStates = $state<string[]>(['ca']);
	let availableJurisdictions = $state<StateMeta[]>([]);
	let loadingJurisdictions = $state(true);
	let jurisdictionsError = $state('');
	let searchQuery = $state('');
	let filePath = $state('');
	let busy = $state(false);
	let pendingUnlockPath = $state<string | null>(null);
	let pendingUnlockBytes = $state<{ name: string; bytes_base64: string } | null>(null);
	let fileInputEl: HTMLInputElement | null = $state(null);
	let unlockBusy = $state(false);
	let unlockError = $state('');

	$effect(() => {
		const year = selectedYear;
		let cancelled = false;
		loadingJurisdictions = true;
		jurisdictionsError = '';
		appState.engine
			.listJurisdictions({ tax_year: year })
			.then((list) => {
				if (!cancelled) {
					availableJurisdictions = list;
					const validCodes = new Set(list.map((m) => m.code));
					selectedStates = selectedStates.filter((code) => validCodes.has(code));
				}
			})
			.catch((err) => {
				if (!cancelled) {
					jurisdictionsError = errorMessage(err);
				}
			})
			.finally(() => {
				if (!cancelled) {
					loadingJurisdictions = false;
				}
			});
		return () => {
			cancelled = true;
		};
	});

	const filteredJurisdictions = $derived.by(() => {
		const q = searchQuery.trim().toLowerCase();
		if (!q) return availableJurisdictions;
		return availableJurisdictions.filter(
			(m) =>
				m.code.toLowerCase().includes(q) ||
				m.display_name.toLowerCase().includes(q) ||
				m.primary_form.toLowerCase().includes(q)
		);
	});

	const selectedJurisdictionChips = $derived(
		selectedStates.map((code) => {
			const meta = availableJurisdictions.find((m) => m.code === code);
			return {
				code,
				displayName: meta ? meta.display_name : code.toUpperCase()
			};
		})
	);

	function formatJurisdictionLabel(meta: StateMeta): string {
		if (meta.code === 'ca') return 'California Form 540 (Full-year resident)';
		if (meta.code === 'ny') return 'New York Form IT-201 (Full-year resident)';
		if (meta.regime === 'no_income_tax' || !meta.primary_form) {
			return `${meta.display_name} (No state income tax)`;
		}
		const primary = meta.forms.find((f) => f.id === meta.primary_form);
		if (primary) {
			const shortForm = primary.label.split('—')[0].trim();
			return `${meta.display_name} ${shortForm}`;
		}
		return `${meta.display_name} (${meta.primary_form})`;
	}

	function toggleState(code: string) {
		if (selectedStates.includes(code)) {
			selectedStates = selectedStates.filter((s) => s !== code);
		} else {
			selectedStates = [...selectedStates, code];
		}
	}

	async function handleStartNew() {
        busy = true;
        try {
            const handle = await appState.newReturn({ tax_year: selectedYear, states: selectedStates });
            await ready(handle.tax_year);
        } catch (error) { appState.error = errorMessage(error); }
        finally { busy = false; }
    }
    async function ready(
        taxYear = selectedYear,
        options?: { handle?: ReturnHandle; isOpened?: boolean }
    ) {
        appState.taxYear = taxYear;
        appState.interviewDrafts = {};
        appState.selectedInstances = {};
        appState.interviewFocusGroup = null;
        appState.interviewRevision += 1;
        appState.resetGuidedState();
        appState.activeForm = 'us.f1040';
        appState.hasReturn = true;
        appState.error = '';
        appState.autosaveStatus = 'unsaved';
        await appState.init();
        appState.activeInterviewSection = appState.isMock ? 'personal' : 'federal';
        appState.activeScreen = 'interview';

        if (options?.isOpened) {
            const handle = options.handle;
            if (handle?.resume) {
                appState.applyResumeState(handle.resume, handle.states);
            } else if (!appState.isMock) {
                try {
                    const page = normalizeInterviewPage(
                        await appState.engine.getInterview({ section: 'federal' }),
                        taxYear
                    );
                    appState.applyResumeState(inferLegacyResumeState(page), handle?.states ?? []);
                } catch {
                    // Best-effort legacy resume inference; keep Step 1 fallback if interview load fails
                }
            }
        }
    }
    async function pickReturnFile(): Promise<string | null> {
        if (appState.isMock) return null;
        const { open } = await import('@tauri-apps/plugin-dialog');
        let defaultPath: string | undefined;
        try {
            const dir = await appState.engine.getDefaultSaveDir?.();
            if (dir && dir.trim()) defaultPath = dir.trim();
        } catch {
            // Fall back to OS default picker location when save directory lookup fails.
        }
        const selected = await open({
            multiple: false,
            ...(defaultPath ? { defaultPath } : {}),
            filters: [{ name: 'Tax return', extensions: ['t4a'] }]
        });
        return typeof selected === 'string' && selected ? selected : null;
    }
    async function openReturnAtPath(path: string) {
        busy = true;
        appState.error = '';
        try {
            const handle = await appState.openReturn({ path });
            await ready(handle.tax_year, { handle, isOpened: true });
            appState.autosaveStatus = 'saved';
        } catch (error) {
            if (isPassphraseRequiredError(error)) {
                pendingUnlockBytes = null;
                pendingUnlockPath = path;
                unlockError = '';
            } else {
                appState.error = errorMessage(error);
            }
        } finally {
            busy = false;
        }
    }
    async function handleDeviceFileChange(event: Event) {
        const input = event.currentTarget as HTMLInputElement;
        const file = input.files?.[0];
        input.value = '';
        if (!file) return;
        busy = true;
        appState.error = '';
        let bytesBase64 = '';
        try {
            bytesBase64 = await readFileAsBase64(file);
            const handle = await appState.openReturnBytes({ bytes_base64: bytesBase64 });
            await ready(handle.tax_year, { handle, isOpened: true });
            appState.autosaveStatus = 'saved';
        } catch (error) {
            if (isPassphraseRequiredError(error) && bytesBase64) {
                pendingUnlockPath = null;
                pendingUnlockBytes = { name: file.name, bytes_base64: bytesBase64 };
                unlockError = '';
            } else {
                appState.error = errorMessage(error);
            }
        } finally {
            busy = false;
        }
    }
    async function handleOpen() {
        let path = filePath.trim();
        if (!appState.isMock && !path) {
            try {
                const selected = await pickReturnFile();
                if (!selected) return;
                filePath = selected;
                path = selected;
            } catch (error) {
                appState.error = errorMessage(error);
                return;
            }
        }
        if (!path) return;
        await openReturnAtPath(path);
    }
    async function handleUnlock(passphrase: string) {
        if (!pendingUnlockPath && !pendingUnlockBytes) return;
        unlockBusy = true;
        unlockError = '';
        try {
            const handle = pendingUnlockPath
                ? await appState.openReturn({ path: pendingUnlockPath, passphrase })
                : await appState.openReturnBytes({
                      bytes_base64: pendingUnlockBytes!.bytes_base64,
                      passphrase
                  });
            pendingUnlockPath = null;
            pendingUnlockBytes = null;
            await ready(handle.tax_year, { handle, isOpened: true });
            appState.autosaveStatus = 'saved';
        } catch (error) {
            unlockError = errorMessage(error);
        } finally {
            unlockBusy = false;
        }
    }
    function handleUnlockCancel() {
        pendingUnlockPath = null;
        pendingUnlockBytes = null;
        unlockError = '';
    }

	async function handleDemo() {
		if (appState.engine instanceof MockEngine) {
			appState.engine.resetToDefaults();
		}
		appState.clearYoyComparison();
		appState.currentSavePath = null;
		appState.currentSavePassphrase = undefined;
		await ready(2025);
	}
</script>

<div class="welcome-container">
	<div class="welcome-hero">
		<div class="hero-badge">Free & Local-First Tax Return Verifier & Planner</div>
		<h1 class="hero-title">Verify and plan your tax return line by line.</h1>
		<p class="hero-subtitle">
			Independently compute official IRS and state tax forms directly from primary tax-agency
			sources, inspect every formula and citation, and export filled reference PDFs. No accounts,
			no upsells, and zero telemetry — your financial data stays on your machine.
		</p>
	</div>

	<div
		class="beta-disclaimer"
		role="region"
		aria-label="Verification tool notice"
		data-testid="beta-disclaimer"
	>
		<span class="beta-disclaimer-icon" aria-hidden="true"><Icon name="warning" size={16} /></span>
		<p class="beta-disclaimer-text">
			<strong>Not recommended for filing — use for independent verification and planning only.</strong>
			Rules are source-cited and automated, but have not been audited by a CPA/EA, long-tail edge
			cases may be unsupported, and e-file is not supported (with no plans to add it). Provided
			<strong>“AS IS” with no warranty of any kind</strong> —
			<strong>use at your own risk</strong>. It is not tax or legal advice.
		</p>
	</div>

	<div class="cards-grid">
		<!-- Start New Return Card -->
		<div class="setup-card">
			<div class="card-header">
				<span class="card-icon" aria-hidden="true"><Icon name="newReturn" /></span>
				<h2 class="card-title">Start a New Return</h2>
			</div>

			<div class="form-group">
				<label for="tax-year-select" class="form-label">Tax Year</label>
				<select id="tax-year-select" class="form-select" bind:value={selectedYear}>
					<option value={2025}>2025 (Primary)</option>
					<option value={2026}>2026 (Preview — Verification &amp; Planning)</option>
				</select>
				{#if selectedYear >= 2026}
					<p class="year-preview-note">
						TY2026 Preview: live tax calculations, Forms View tracing, and planning work now. Filled TY2026 PDF forms will become available once final IRS and state forms are ready — use for verification only, not real filing.
					</p>
				{/if}
			</div>

			<div class="form-group">
				<span class="form-label">Filing Jurisdictions</span>
				<div class="jurisdiction-options">
					<div class="jur-checkbox disabled">
						<input type="checkbox" id="jur-us" checked disabled />
						<label for="jur-us">Federal Form 1040 (Always included)</label>
					</div>

					<div class="jur-search-row">
						<input
							id="jur-search"
							type="search"
							class="form-input jur-search-input"
							placeholder="Search states or territories (e.g. TX, California)..."
							aria-label="Search state jurisdictions"
							bind:value={searchQuery}
						/>
						{#if searchQuery.trim()}
							<button
								type="button"
								class="jur-clear-btn"
								onclick={() => (searchQuery = '')}
								aria-label="Clear jurisdiction search"
							>
								Clear
							</button>
						{/if}
					</div>

					{#if selectedJurisdictionChips.length > 0}
						<div class="selected-states-bar" aria-label="Selected state jurisdictions">
							{#each selectedJurisdictionChips as chip (chip.code)}
								<button
									type="button"
									class="selected-chip"
									onclick={() => toggleState(chip.code)}
									aria-label={`Remove ${chip.displayName}`}
								>
									<span>{chip.displayName} ({chip.code.toUpperCase()})</span>
									<span aria-hidden="true">×</span>
								</button>
							{/each}
						</div>
					{/if}

					{#if jurisdictionsError}
						<p class="jur-status-error" role="alert">{jurisdictionsError}</p>
					{:else if loadingJurisdictions}
						<p class="jur-status">Loading available jurisdictions...</p>
					{:else if availableJurisdictions.length === 0 && !searchQuery.trim()}
						<p class="jur-status">
							State modules for {selectedYear} will be added when final state forms release. Federal {selectedYear} calculations are ready.
						</p>
					{:else if filteredJurisdictions.length === 0}
						<p class="jur-status">No jurisdictions match "{searchQuery.trim()}".</p>
					{:else}
						<div class="jurisdiction-list-wrap">
							<div class="jurisdiction-list" role="group" aria-label="State and territory jurisdictions">
								{#each filteredJurisdictions as meta (meta.code)}
									<label class="jur-checkbox" for={`jur-${meta.code}`}>
										<input
											type="checkbox"
											id={`jur-${meta.code}`}
											checked={selectedStates.includes(meta.code)}
											onchange={() => toggleState(meta.code)}
										/>
										<span>{formatJurisdictionLabel(meta)}</span>
									</label>
								{/each}
							</div>
						</div>
					{/if}
					{#if selectedYear === 2026 && availableJurisdictions.length > 0 && !loadingJurisdictions && !jurisdictionsError}
						<p class="jur-status">
							Additional TY2026 state modules will be added as final state forms release.
						</p>
					{/if}
				</div>
			</div>

			<div class="action-buttons">
				<button type="button" class="btn btn-primary" onclick={handleStartNew} disabled={busy}>
					Start {selectedYear} Return →
				</button>
				{#if appState.isMock}<button type="button" class="btn btn-subtle" onclick={handleDemo}>
					Explore Interactive Demo Return
				</button>{/if}
			</div>
		</div>

		<!-- Open Existing Return Card -->
		<div class="setup-card">
			<div class="card-header">
				<span class="card-icon" aria-hidden="true"><Icon name="folder" /></span>
				<h2 class="card-title">Open Saved Return</h2>
			</div>

			<p class="card-desc">
				Load a previously saved encrypted or plain local return file (<code class="code-tag">.t4a</code>).
			</p>

			<div class="form-group">
				<label for="file-path-input" class="form-label path-label-secondary">File Path</label>
				<div class="manual-path-row">
					<input
						id="file-path-input"
						type="text"
						class="form-input path-input"
						placeholder={`return-${selectedYear}.t4a`}
						bind:value={filePath}
						disabled={busy}
					/>
					{#if !appState.isMock}
						<button
							type="button"
							class="btn btn-subtle"
							disabled={busy}
							onclick={async () => {
								try {
									const selected = await pickReturnFile();
									if (selected) filePath = selected;
								} catch (error) {
									appState.error = errorMessage(error);
								}
							}}
						>
							Browse…
						</button>
					{/if}
				</div>
			</div>

			<div class="action-buttons open-primary-actions">
				<button
					type="button"
					class="btn btn-primary"
					disabled={busy || (appState.isMock && !filePath.trim())}
					onclick={handleOpen}
				>
					Open Return File
				</button>
				<input
					bind:this={fileInputEl}
					type="file"
					accept=".t4a"
					aria-label="Choose .t4a file from device"
					class="sr-only"
					onchange={handleDeviceFileChange}
				/>
				{#if appState.isMock}
					<button
						type="button"
						class="btn btn-subtle"
						disabled={busy || !appState.engine.openReturnBytes}
						onclick={() => fileInputEl?.click()}
					>
						Choose .t4a from device
					</button>
				{/if}
			</div>

			{#if appState.engine.listHistorySnapshots && (appState.hasReturn || appState.currentSavePath || appState.historySnapshots.length > 0)}
				<div class="welcome-history-row">
					<div class="welcome-history-meta">
						<Icon name="history" size={14} />
						<span>
							{#if appState.historySnapshots.length > 0}
								{appState.historySnapshots.length} auto-saved {appState.historySnapshots.length === 1 ? 'draft' : 'drafts'} on this device
							{:else}
								Auto-save &amp; version history
							{/if}
						</span>
					</div>
					<button
						type="button"
						class="btn-history-link"
						disabled={busy}
						onclick={() => appState.openHistoryDialog()}
					>
						Version history…
					</button>
				</div>
			{/if}

			<div class="privacy-callout">
				<div class="privacy-icon" aria-hidden="true"><Icon name="lock" /></div>
				<div class="privacy-text">
					<strong>Strict Offline Guarantee:</strong> All computations run locally on your CPU.
					Never connects to third-party ad networks or commercial servers.
				</div>
			</div>
		</div>
	</div>
</div>

{#if pendingUnlockPath || pendingUnlockBytes}
	<UnlockReturnDialog
		filePath={pendingUnlockPath ?? pendingUnlockBytes!.name}
		busy={unlockBusy}
		error={unlockError}
		onUnlock={handleUnlock}
		onCancel={handleUnlockCancel}
	/>
{/if}

<style>
	.welcome-container {
		max-width: 980px;
		width: 100%;
		min-width: 0;
		margin: 0 auto;
		padding: var(--space-4) var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-5);
	}

	.welcome-hero {
		text-align: center;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: var(--space-2);
		min-width: 0;
		max-width: 100%;
	}

	.hero-badge {
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		color: var(--primary);
		background: var(--primary-subtle);
		padding: 2px var(--space-2-5);
		border-radius: var(--radius-full);
		max-width: 100%;
		white-space: normal;
	}

	.hero-title {
		font-size: var(--text-2xl);
		font-weight: var(--weight-display);
		letter-spacing: var(--tracking-tight);
		color: var(--text-primary);
		margin: 0;
		max-width: 700px;
		line-height: 1.2;
	}

	.hero-subtitle {
		font-size: var(--text-sm);
		color: var(--text-secondary);
		margin: 0;
		max-width: 640px;
		line-height: 1.45;
	}

	.beta-disclaimer {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2-5);
		padding: var(--space-2-5) var(--space-3-5);
		border-radius: var(--radius-md);
		background: var(--warning-bg);
		border: 1px solid var(--warning-border);
		border-left: 3px solid var(--warning);
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.45;
	}

	.beta-disclaimer-icon {
		display: inline-flex;
		color: var(--warning);
		margin-top: 1px;
		flex-shrink: 0;
	}

	.beta-disclaimer-text {
		margin: 0;
	}

	.cards-grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
		gap: var(--space-4);
		min-width: 0;
	}

	@media (max-width: 768px) {
		.welcome-container {
			padding: var(--space-3);
		}

		.cards-grid {
			grid-template-columns: minmax(0, 1fr);
		}
	}

	.setup-card {
		min-width: 0;
		max-width: 100%;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		padding: var(--space-4);
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		box-shadow: var(--shadow-sm);
	}

	.card-header {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.card-icon {
		display: inline-flex;
		color: var(--primary);
	}

	.card-title {
		margin: 0;
		font-size: var(--text-lg);
		font-weight: 700;
		color: var(--text-primary);
	}

	.card-desc {
		margin: 0;
		font-size: var(--text-sm);
		color: var(--text-secondary);
		line-height: 1.5;
	}

	.code-tag {
		font-family: var(--font-mono);
		background: var(--bg-surface-sunken);
		padding: 2px 6px;
		border-radius: var(--radius-sm);
		font-size: var(--text-xs);
	}

	.form-group {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.form-label {
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.form-select,
	.form-input {
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
		outline: none;
	}

	.form-select:focus,
	.form-input:focus {
		border-color: var(--primary);
		box-shadow: 0 0 0 2px var(--primary-subtle);
	}

	.path-label-secondary {
		font-size: var(--text-xs);
		color: var(--text-muted);
		font-weight: 500;
	}

	.path-input {
		width: 100%;
		min-width: 0;
	}

	.open-primary-actions {
		margin-top: 0;
	}

	.jurisdiction-options {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.jur-search-row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.jur-search-input {
		flex: 1;
	}

	.jur-clear-btn {
		padding: var(--space-1-5) var(--space-2-5);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.jur-clear-btn:hover {
		color: var(--text-primary);
		border-color: var(--primary);
	}

	.selected-states-bar {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1-5);
	}

	.selected-chip {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		padding: 2px var(--space-2);
		border-radius: var(--radius-full);
		border: 1px solid var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.selected-chip:hover {
		background: var(--primary);
		color: var(--primary-contrast);
	}

	.jurisdiction-list-wrap {
		position: relative;
	}

	.jurisdiction-list-wrap::after {
		content: '';
		position: absolute;
		left: 1px;
		right: 1px;
		bottom: 1px;
		height: 22px;
		border-radius: 0 0 calc(var(--radius-md) - 1px) calc(var(--radius-md) - 1px);
		background: linear-gradient(to bottom, transparent, var(--bg-surface-sunken));
		pointer-events: none;
	}

	.jurisdiction-list {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		max-height: 218px;
		overflow-y: auto;
		padding: var(--space-2) var(--space-2) var(--space-4) var(--space-2);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		background: var(--bg-surface-sunken);
	}

	.manual-path-row {
		display: flex;
		gap: var(--space-2);
		align-items: center;
	}

	.manual-path-row .path-input {
		flex: 1 1 0;
		min-width: 0;
	}

	.jur-status {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.jur-status-error {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--owed);
	}

	.jur-checkbox {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-height: 36px;
		padding: var(--space-1) var(--space-2);
		border-radius: var(--radius-sm);
		font-size: var(--text-sm);
		color: var(--text-primary);
		cursor: pointer;
	}

	.jur-checkbox:hover:not(.disabled) {
		background: var(--bg-hover);
	}

	.jur-checkbox input[type='checkbox'] {
		width: 18px;
		height: 18px;
		margin: 0;
		flex-shrink: 0;
		cursor: pointer;
	}

	.jur-checkbox.disabled {
		opacity: 0.7;
		cursor: default;
	}

	@media (max-width: 768px) {
		.jur-checkbox {
			min-height: 44px;
		}
	}

	.action-buttons {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		margin-top: var(--space-2);
	}

	.btn {
		padding: var(--space-2-5) var(--space-4);
		border-radius: var(--radius-md);
		font-size: var(--text-sm);
		font-weight: 600;
		cursor: pointer;
		border: 1px solid transparent;
		transition: all 0.15s ease;
		text-align: center;
	}

	.btn-primary {
		background: var(--primary);
		color: var(--primary-contrast);
	}

	.btn-primary:hover {
		background: var(--primary-hover);
	}

	.btn-subtle {
		background: transparent;
		color: var(--primary);
		font-weight: 500;
	}

	.btn-subtle:hover {
		background: var(--primary-subtle);
	}

	.welcome-history-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		flex-wrap: wrap;
		margin-top: var(--space-3);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.welcome-history-meta {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.btn-history-link {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		min-height: 30px;
		padding: 0 var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-history-link:hover:not(:disabled) {
		background: var(--bg-hover);
		border-color: var(--primary);
	}

	.privacy-callout {
		margin-top: auto;
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-3);
		border-radius: var(--radius-md);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.privacy-icon {
		display: inline-flex;
		color: var(--primary);
	}

	.year-preview-note {
		margin: var(--space-1-5) 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		background: var(--bg-surface-sunken);
		border-left: 3px solid var(--warning, #d97706);
		padding: var(--space-1-5) var(--space-2);
		border-radius: var(--radius-sm);
		line-height: 1.4;
	}
</style>
