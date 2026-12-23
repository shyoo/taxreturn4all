import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import UnsavedChangesDialog from './UnsavedChangesDialog.svelte';
import { appState } from '../engine/state.svelte';
import { MockEngine } from '../engine/mock';

beforeEach(() => {
	appState.engine = new MockEngine();
	appState.isMock = false;
	appState.hasReturn = true;
	appState.currentSavePath = null;
	appState.currentSavePassphrase = undefined;
	appState.autosaveStatus = 'unsaved';
	appState.interviewPending = false;
	appState.interviewDrafts = {};
	appState.saveDialogOpen = false;
	appState.closePromptOpen = true;
	appState.closeAfterSave = false;
});

afterEach(cleanup);

describe('UnsavedChangesDialog and close-guard state', () => {
	it('cancels on Cancel button or Escape key without confirming close', async () => {
		const confirmSpy = vi.fn(async () => {});
		appState.engine.confirmCloseWindow = confirmSpy;

		render(UnsavedChangesDialog);
		expect(screen.getByRole('dialog', { name: 'Unsaved changes' })).toBeTruthy();

		await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
		expect(appState.closePromptOpen).toBe(false);
		expect(appState.closeAfterSave).toBe(false);
		expect(confirmSpy).not.toHaveBeenCalled();

		appState.closePromptOpen = true;
		await fireEvent.keyDown(window, { key: 'Escape' });
		expect(appState.closePromptOpen).toBe(false);
		expect(confirmSpy).not.toHaveBeenCalled();
	});

	it('opens SaveReturnDialog flagged for close when Save & close is clicked without a saved path', async () => {
		render(UnsavedChangesDialog);

		await fireEvent.click(screen.getByRole('button', { name: 'Save & close' }));
		expect(appState.closePromptOpen).toBe(false);
		expect(appState.closeAfterSave).toBe(true);
		expect(appState.saveDialogOpen).toBe(true);
	});

	it('saves directly and closes when Save & close is clicked with an existing currentSavePath', async () => {
		const saveSpy = vi.spyOn(appState.engine, 'saveReturn');
		const confirmSpy = vi.fn(async () => {});
		appState.engine.confirmCloseWindow = confirmSpy;
		appState.currentSavePath = 'C:\\Returns\\existing.t4a';
		appState.currentSavePassphrase = 'pw';

		render(UnsavedChangesDialog);

		await fireEvent.click(screen.getByRole('button', { name: 'Save & close' }));
		await waitFor(() => expect(confirmSpy).toHaveBeenCalledTimes(1));
		expect(saveSpy).toHaveBeenCalledWith({
			path: 'C:\\Returns\\existing.t4a',
			passphrase: 'pw',
			resume: expect.objectContaining({
				screen: expect.any(String)
			})
		});
		expect(appState.saveDialogOpen).toBe(false);
		expect(appState.autosaveStatus).toBe('saved');
	});

	it('confirms close immediately on Close without saving', async () => {
		const confirmSpy = vi.fn(async () => {});
		appState.engine.confirmCloseWindow = confirmSpy;

		render(UnsavedChangesDialog);

		await fireEvent.click(screen.getByRole('button', { name: 'Close without saving' }));
		await waitFor(() => expect(confirmSpy).toHaveBeenCalledTimes(1));
		expect(appState.closePromptOpen).toBe(false);
		expect(appState.closeAfterSave).toBe(false);
	});

	it('closes immediately on requestClose only when return is clean', async () => {
		const confirmSpy = vi.fn(async () => {});
		appState.engine.confirmCloseWindow = confirmSpy;

		appState.closePromptOpen = false;
		appState.autosaveStatus = 'saved';
		expect(appState.hasUnsavedChanges).toBe(false);

		appState.requestClose();
		await waitFor(() => expect(confirmSpy).toHaveBeenCalledTimes(1));
		expect(appState.closePromptOpen).toBe(false);

		appState.autosaveStatus = 'unsaved';
		expect(appState.hasUnsavedChanges).toBe(true);
		appState.requestClose();
		expect(appState.closePromptOpen).toBe(true);
		expect(confirmSpy).toHaveBeenCalledTimes(1);
	});
});
