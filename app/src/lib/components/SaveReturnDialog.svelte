<script lang="ts">
    import { onMount, tick } from 'svelte';
    import { save } from '@tauri-apps/plugin-dialog';
    import Icon from './Icon.svelte';
    import { appState, errorMessage } from '../engine/state.svelte';
    import { base64ToBytes, downloadBytesAsFile } from '../util/bytes';
    import { fileDisplayName, joinDefaultSavePath } from '../util/crypto';

    let lockWithPassphrase = $state(Boolean(appState.currentSavePassphrase));
    let passphrase = $state(appState.currentSavePassphrase ?? '');
    let confirmPassphrase = $state(appState.currentSavePassphrase ?? '');
    let busy = $state(false);
    let error = $state('');
    let passphraseInputEl: HTMLInputElement | null = $state(null);

    const passphraseMismatch = $derived(
        lockWithPassphrase && confirmPassphrase.length > 0 && passphrase !== confirmPassphrase
    );
    const canSave = $derived(
        !busy &&
            (!lockWithPassphrase ||
                (passphrase.length > 0 && passphrase === confirmPassphrase))
    );

    onMount(async () => {
        await tick();
    });

    function handleLockToggle() {
        if (lockWithPassphrase) {
            queueMicrotask(() => {
                passphraseInputEl?.focus();
            });
        } else {
            passphrase = '';
            confirmPassphrase = '';
        }
    }

    function handleKeydown(event: KeyboardEvent) {
        if (event.key === 'Escape' && !busy) {
            event.preventDefault();
            appState.closeAfterSave = false;
            appState.saveDialogOpen = false;
        }
    }

    function finishSave() {
        const shouldClose = appState.closeAfterSave;
        appState.closeAfterSave = false;
        passphrase = '';
        confirmPassphrase = '';
        lockWithPassphrase = false;
        appState.autosaveStatus = 'saved';
        appState.saveDialogOpen = false;
        if (shouldClose) {
            void appState.confirmCloseWindow();
        }
    }

    async function downloadReturnBytes(pass: string | undefined) {
        if (!appState.engine.saveReturnBytes) {
            throw new Error('Bytes-based download is not supported by this engine.');
        }
        appState.autosaveStatus = 'saving';
        const b64 = await appState.saveReturnBytes({ passphrase: pass });
        const bytes = base64ToBytes(b64);
        const filename = appState.currentSavePath
            ? fileDisplayName(appState.currentSavePath)
            : `return-${appState.taxYear}.t4a`;
        downloadBytesAsFile(bytes, filename, 'application/octet-stream');
        appState.currentSavePassphrase = pass || undefined;
        finishSave();
    }

    async function saveReturn(event?: SubmitEvent) {
        event?.preventDefault();
        if (!canSave) return;
        if (appState.interviewPending || Object.keys(appState.interviewDrafts).length) {
            error = 'Finish or retry unsaved interview answers before saving.';
            return;
        }
        error = '';
        busy = true;
        const pass = lockWithPassphrase ? passphrase : undefined;
        try {
            let path: string | null = null;
            const filename = `return-${appState.taxYear}.t4a`;
            let defaultPath = appState.currentSavePath ?? filename;
            if (!appState.currentSavePath) {
                try {
                    const dir = await appState.engine.getDefaultSaveDir?.();
                    defaultPath = joinDefaultSavePath(dir, filename);
                } catch {
                    // Fall back to bare filename if default save dir lookup fails.
                }
            }
            try {
                path = await save({
                    defaultPath,
                    filters: [{ name: 'Tax return', extensions: ['t4a'] }]
                });
            } catch (dialogErr) {
                if (appState.engine.saveReturnBytes) {
                    await downloadReturnBytes(pass);
                    return;
                }
                throw dialogErr;
            }
            if (!path) return;
            await appState.saveReturnToPath({
                path,
                passphrase: pass
            });
            finishSave();
        } catch (err) {
            error = errorMessage(err);
            appState.autosaveStatus = 'error';
        } finally {
            busy = false;
        }
    }
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="save-backdrop">
    <div
        class="save-panel"
        role="dialog"
        tabindex="-1"
        aria-modal="true"
        aria-labelledby="save-title"
        aria-describedby="save-desc"
    >
        <div class="save-header">
            <span class="save-icon" aria-hidden="true"><Icon name="save" size={18} /></span>
            <h2 id="save-title" class="save-title">Save tax return</h2>
        </div>

        <p id="save-desc" class="save-desc">
            Your return is automatically encrypted so other programs cannot read your tax data.
        </p>

        <form class="save-form" onsubmit={saveReturn}>
            <label class="save-checkbox-row">
                <input
                    type="checkbox"
                    class="save-checkbox"
                    bind:checked={lockWithPassphrase}
                    onchange={handleLockToggle}
                    disabled={busy}
                />
                <span class="save-checkbox-label">Lock this file with a passphrase</span>
            </label>

            {#if lockWithPassphrase}
                <div class="save-field">
                    <label for="save-passphrase" class="save-label">Passphrase</label>
                    <input
                        bind:this={passphraseInputEl}
                        id="save-passphrase"
                        type="password"
                        class="save-input"
                        autocomplete="new-password"
                        bind:value={passphrase}
                        disabled={busy}
                    />
                </div>

                <div class="save-field">
                    <label for="save-passphrase-confirm" class="save-label">Confirm passphrase</label>
                    <input
                        id="save-passphrase-confirm"
                        type="password"
                        class="save-input"
                        autocomplete="new-password"
                        bind:value={confirmPassphrase}
                        disabled={busy}
                    />
                </div>

                {#if passphraseMismatch}
                    <p class="save-error" role="alert">Passphrases do not match.</p>
                {/if}

                <p class="save-hint">
                    Keep your passphrase safe. You will need it to reopen this file.
                </p>
            {/if}

            {#if error}
                <p class="save-error" role="alert">{error}</p>
            {/if}

            <div class="save-actions">
                <button
                    type="button"
                    class="btn-cancel"
                    disabled={busy}
                    onclick={() => {
                        appState.closeAfterSave = false;
                        appState.saveDialogOpen = false;
                    }}
                >
                    Cancel
                </button>
                <button type="submit" class="btn-save" disabled={!canSave}>
                    {busy ? 'Saving...' : 'Choose file and save'}
                </button>
            </div>
        </form>
    </div>
</div>

<style>
    .save-backdrop {
        position: fixed;
        inset: 0;
        z-index: 100;
        background: rgba(15, 23, 42, 0.52);
        display: grid;
        place-items: center;
        padding: var(--space-4);
    }

    .save-panel {
        width: 100%;
        max-width: 28rem;
        background: var(--bg-surface);
        color: var(--text-primary);
        border: 1px solid var(--border-default);
        border-radius: var(--radius-xl);
        box-shadow: var(--shadow-lg);
        padding: var(--space-5);
        display: flex;
        flex-direction: column;
        gap: var(--space-3);
    }

    .save-header {
        display: flex;
        align-items: center;
        gap: var(--space-2-5);
    }

    .save-icon {
        width: 32px;
        height: 32px;
        border-radius: var(--radius-md);
        background: var(--primary-subtle);
        color: var(--primary);
        display: inline-flex;
        align-items: center;
        justify-content: center;
        flex-shrink: 0;
    }

    .save-title {
        margin: 0;
        font-size: var(--text-lg);
        font-weight: 700;
        color: var(--text-primary);
    }

    .save-desc,
    .save-hint {
        margin: 0;
        font-size: var(--text-sm);
        color: var(--text-secondary);
        line-height: 1.45;
    }

    .save-hint {
        font-size: var(--text-xs);
    }

    .save-form {
        display: flex;
        flex-direction: column;
        gap: var(--space-3);
    }

    .save-checkbox-row {
        display: flex;
        align-items: center;
        gap: var(--space-2);
        cursor: pointer;
        user-select: none;
    }

    .save-checkbox {
        width: 16px;
        height: 16px;
        margin: 0;
        accent-color: var(--primary);
        cursor: pointer;
    }

    .save-checkbox-label {
        font-size: var(--text-sm);
        font-weight: 600;
        color: var(--text-primary);
    }

    .save-field {
        display: flex;
        flex-direction: column;
        gap: var(--space-1-5);
    }

    .save-label {
        font-size: var(--text-xs);
        font-weight: 600;
        color: var(--text-secondary);
    }

    .save-input {
        width: 100%;
        box-sizing: border-box;
        padding: var(--space-2) var(--space-3);
        border: 1px solid var(--border-default);
        border-radius: var(--radius-md);
        background: var(--bg-surface);
        color: var(--text-primary);
        font-size: var(--text-sm);
    }

    .save-input:focus {
        outline: 2px solid var(--primary);
        outline-offset: -1px;
    }

    .save-error {
        margin: 0;
        padding: var(--space-2) var(--space-2-5);
        border-radius: var(--radius-md);
        border: 1px solid var(--error-border);
        background: var(--error-bg);
        color: var(--error);
        font-size: var(--text-xs);
        font-weight: 500;
    }

    .save-actions {
        display: flex;
        justify-content: flex-end;
        flex-wrap: wrap;
        gap: var(--space-2);
        margin-top: var(--space-1);
    }

    .btn-cancel,
    .btn-save {
        padding: var(--space-2) var(--space-4);
        border-radius: var(--radius-md);
        font-size: var(--text-sm);
        font-weight: 600;
        cursor: pointer;
    }

    .btn-cancel {
        background: var(--bg-surface-sunken);
        border: 1px solid var(--border-default);
        color: var(--text-primary);
    }

    .btn-save {
        background: var(--primary);
        border: 1px solid var(--primary);
        color: var(--primary-contrast);
    }

    .btn-save:hover:not(:disabled) {
        background: var(--primary-hover);
    }

    .btn-save:disabled,
    .btn-cancel:disabled {
        opacity: 0.55;
        cursor: not-allowed;
    }
</style>
