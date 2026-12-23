import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import HistoryModal from './HistoryModal.svelte';
import { appState } from '../engine/state.svelte';
import { MockEngine } from '../engine/mock';

beforeEach(async () => {
	appState.engine = new MockEngine();
	appState.isMock = false;
	appState.hasReturn = true;
	appState.taxYear = 2025;
	appState.currentSavePath = null;
	appState.currentSavePassphrase = undefined;
	appState.autosaveStatus = 'unsaved';
	appState.interviewPending = false;
	appState.interviewDrafts = {};
	appState.historyDialogOpen = true;
	appState.error = '';
	await appState.loadAutoSaveState();
});

afterEach(() => {
	appState.clearAutoSaveTimer();
	cleanup();
	vi.restoreAllMocks();
});

describe('HistoryModal and Auto-Save retention', () => {
	it('renders accessible role="switch", retention bounds, and snapshots with pictograms', async () => {
		await appState.setFact('us.personal.first_name', 'Alpha');
		await appState.runAutoSaveNow(true);
		await appState.setFact('us.personal.first_name', 'Beta');
		await appState.runAutoSaveNow(true);

		render(HistoryModal);

		const switchEl = screen.getByRole('switch', { name: 'Auto-save' }) as HTMLInputElement;
		expect(switchEl.checked).toBe(true);

		await fireEvent.click(switchEl);
		await waitFor(() => expect(appState.autoSaveEnabled).toBe(false));

		const maxAgeInput = screen.getByLabelText('Keep') as HTMLInputElement;
		const maxCountInput = screen.getByLabelText('Max') as HTMLInputElement;
		await fireEvent.input(maxAgeInput, { target: { value: '7' } });
		await fireEvent.input(maxCountInput, { target: { value: '1' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Apply retention' }));

		await waitFor(() => {
			expect(appState.historyMaxAgeDays).toBe(7);
			expect(appState.historyMaxSnapshots).toBe(1);
			expect(appState.historySnapshots.length).toBe(1);
		});

		const restoreBtn = screen.getByRole('button', { name: 'Restore' });
		expect(restoreBtn.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');

		const deleteBtn = screen.getByRole('button', { name: /Delete snapshot from/i });
		expect(deleteBtn.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');

		await fireEvent.click(screen.getByRole('button', { name: 'Clear history' }));
		await waitFor(() => expect(appState.historySnapshots.length).toBe(0));
	});

	it('prompts UnlockReturnDialog before restoring a passphrase-encrypted snapshot and restores facts', async () => {
		await appState.setFact('us.personal.first_name', 'EncryptedAlex');
		await appState.saveReturnToPath({ path: 'C:\\Returns\\sec.t4a', passphrase: 'secret' });
		await appState.setFact('us.personal.first_name', 'ChangedAfter');
		await appState.runAutoSaveNow(true);

		await appState.loadAutoSaveState();
		expect(appState.historySnapshots.length).toBe(2);

		render(HistoryModal);
		const restoreButtons = screen.getAllByRole('button', { name: 'Restore' });
		// Restore the older snapshot
		await fireEvent.click(restoreButtons[1]);

		const unlockDialog = screen.getByRole('dialog', { name: 'Unlock encrypted return' });
		expect(unlockDialog).toBeTruthy();

		const pwInput = screen.getByLabelText('Passphrase');
		await fireEvent.input(pwInput, { target: { value: 'secret' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Unlock and open' }));

		await waitFor(() => expect(appState.historyDialogOpen).toBe(false));
		expect(appState.currentSavePath).toBe('C:\\Returns\\sec.t4a');
		expect(appState.currentSavePassphrase).toBe('secret');
		const interview = await appState.engine.getInterview({ section: 'personal' });
		const firstNameQ = interview.questions.find((q) => q.fact === 'us.personal.first_name');
		expect(firstNameQ?.value).toBe('EncryptedAlex');
	});

	it('auto-save timer runs automatically after idle interval when enabled', async () => {
		vi.useFakeTimers();
		try {
			await appState.updateAutoSaveSettings({ enabled: true, interval_secs: 5 });
			await appState.setFact('us.personal.first_name', 'TimedDraft');

			expect(appState.historySnapshots.length).toBe(0);
			await vi.advanceTimersByTimeAsync(5100);

			await waitFor(() => expect(appState.historySnapshots.length).toBe(1));
			expect(appState.historySnapshots[0].trigger).toBe('auto');
			expect(appState.lastAutoSaveAt).not.toBeNull();
		} finally {
			vi.useRealTimers();
		}
	});
});
