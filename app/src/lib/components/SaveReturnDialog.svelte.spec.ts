import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import SaveReturnDialog from './SaveReturnDialog.svelte';
import { appState } from '../engine/state.svelte';
import { MockEngine } from '../engine/mock';
import { save } from '@tauri-apps/plugin-dialog';

vi.mock('@tauri-apps/plugin-dialog', () => ({
	save: vi.fn()
}));

const mockedSave = vi.mocked(save);

beforeEach(() => {
	mockedSave.mockReset();
	appState.engine = new MockEngine();
	appState.isMock = false;
	appState.hasReturn = true;
	appState.taxYear = 2025;
	appState.currentSavePath = null;
	appState.currentSavePassphrase = undefined;
	appState.autosaveStatus = 'unsaved';
	appState.interviewPending = false;
	appState.interviewDrafts = {};
	appState.saveDialogOpen = true;
	appState.closeAfterSave = false;
	appState.error = '';
});

afterEach(() => {
	cleanup();
	vi.restoreAllMocks();
});

describe('SaveReturnDialog', () => {
	it('does not render a confusing Download .t4a file button', () => {
		render(SaveReturnDialog);
		expect(screen.getByRole('dialog', { name: 'Save tax return' })).toBeTruthy();
		expect(screen.queryByRole('button', { name: /Download \.t4a file/i })).toBeNull();
		expect(screen.getByRole('button', { name: 'Choose file and save' })).toBeTruthy();
	});

	it('defaults Save dialog path to currentSavePath and pre-fills passphrase for Save as', async () => {
		appState.currentSavePath = 'C:\\Returns\\my-2025.t4a';
		appState.currentSavePassphrase = 'existing-passphrase';
		mockedSave.mockResolvedValue('C:\\Returns\\my-2025-copy.t4a');
		const saveSpy = vi.spyOn(appState.engine, 'saveReturn');

		render(SaveReturnDialog);
		const lockBox = screen.getByLabelText('Lock this file with a passphrase') as HTMLInputElement;
		expect(lockBox.checked).toBe(true);
		expect((screen.getByLabelText('Passphrase') as HTMLInputElement).value).toBe('existing-passphrase');

		await fireEvent.click(screen.getByRole('button', { name: 'Choose file and save' }));

		await waitFor(() => expect(saveSpy).toHaveBeenCalledTimes(1));
		expect(mockedSave).toHaveBeenCalledWith({
			defaultPath: 'C:\\Returns\\my-2025.t4a',
			filters: [{ name: 'Tax return', extensions: ['t4a'] }]
		});
		expect(saveSpy).toHaveBeenCalledWith({
			path: 'C:\\Returns\\my-2025-copy.t4a',
			passphrase: 'existing-passphrase',
			resume: expect.objectContaining({
				screen: expect.any(String)
			})
		});
		expect(appState.currentSavePath).toBe('C:\\Returns\\my-2025-copy.t4a');
		expect(appState.currentSavePassphrase).toBe('existing-passphrase');
		expect(appState.autosaveStatus).toBe('saved');
		expect(appState.saveDialogOpen).toBe(false);
	});

	it('falls back to bytes download when native save dialog is unavailable', async () => {
		mockedSave.mockRejectedValue(new Error('Native dialog unavailable'));
		const saveBytesSpy = vi.spyOn(appState.engine, 'saveReturnBytes');
		const createObjectUrlSpy = vi
			.spyOn(URL, 'createObjectURL')
			.mockReturnValue('blob:synthetic-t4a');
		const revokeSpy = vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
		const clickSpy = vi
			.spyOn(HTMLAnchorElement.prototype, 'click')
			.mockImplementation(() => {});

		render(SaveReturnDialog);
		await fireEvent.click(screen.getByRole('button', { name: 'Choose file and save' }));

		await waitFor(() => expect(saveBytesSpy).toHaveBeenCalledTimes(1));
		expect(createObjectUrlSpy).toHaveBeenCalledTimes(1);
		expect(clickSpy).toHaveBeenCalledTimes(1);
		expect(appState.autosaveStatus).toBe('saved');
		expect(appState.saveDialogOpen).toBe(false);
		revokeSpy.mockRestore();
	});

	it('defaults Save dialog path using getDefaultSaveDir and falls back to bare filename on error', async () => {
		const dirSpy = vi
			.spyOn(appState.engine, 'getDefaultSaveDir')
			.mockResolvedValue('C:\\Users\\Synthetic\\Documents\\Tax Return 4 All');
		mockedSave.mockResolvedValue(null);

		render(SaveReturnDialog);
		await fireEvent.click(screen.getByRole('button', { name: 'Choose file and save' }));

		await waitFor(() => expect(dirSpy).toHaveBeenCalledTimes(1));
		expect(mockedSave).toHaveBeenLastCalledWith({
			defaultPath: 'C:\\Users\\Synthetic\\Documents\\Tax Return 4 All\\return-2025.t4a',
			filters: [{ name: 'Tax return', extensions: ['t4a'] }]
		});

		dirSpy.mockRejectedValueOnce(new Error('No document dir'));
		await fireEvent.click(screen.getByRole('button', { name: 'Choose file and save' }));
		await waitFor(() => expect(mockedSave).toHaveBeenCalledTimes(2));
		expect(mockedSave).toHaveBeenLastCalledWith({
			defaultPath: 'return-2025.t4a',
			filters: [{ name: 'Tax return', extensions: ['t4a'] }]
		});
	});
});
