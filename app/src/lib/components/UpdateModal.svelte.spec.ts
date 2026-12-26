import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import UpdateModal from './UpdateModal.svelte';
import { appState } from '../engine/state.svelte';
import { MockEngine } from '../engine/mock';

beforeEach(() => {
	appState.engine = new MockEngine();
	appState.isMock = false;
	appState.hasReturn = true;
	appState.autosaveStatus = 'saved';
	appState.updateDialogOpen = true;
	appState.autoCheckUpdates = true;
	appState.updateCheck = null;
	appState.updateChecking = false;
	appState.updateInstalling = false;
	appState.updateProgress = null;
	appState.updateError = '';
});

afterEach(() => {
	cleanup();
	vi.restoreAllMocks();
});

describe('UpdateModal', () => {
	it('shows up-to-date status and auto-check switch toggle', async () => {
		const saveSpy = vi.spyOn(appState.engine, 'saveUpdateSettings');
		appState.updateCheck = {
			current_version: '0.1.1',
			latest_version: '0.1.1',
			update_available: false,
			release_url: 'https://github.com/shyoo/taxreturn4all/releases/tag/v0.1.1',
			release_notes: '',
			published_at: null,
			asset_name: null,
			asset_url: null,
			asset_size: null,
			asset_sha256: null,
			install_kind: 'per_user_nsis',
			can_auto_install_no_uac: true,
			install_note: 'Per-user install · Updates automatically with no UAC admin prompt.'
		};

		render(UpdateModal);

		expect(screen.getByRole('dialog', { name: 'Software Updates' })).toBeTruthy();
		expect(screen.getByText(/You are on the latest release/i)).toBeTruthy();

		const toggle = screen.getByRole('switch', {
			name: /Check for updates automatically on launch/i
		}) as HTMLInputElement;
		expect(toggle.checked).toBe(true);

		await fireEvent.click(toggle);
		expect(saveSpy).toHaveBeenCalledWith({ auto_check: false });
	});

	it('shows Update & Restart button, SHA-256 verification, and unsaved warning when an update is available', async () => {
		appState.autosaveStatus = 'unsaved';
		appState.updateCheck = {
			current_version: '0.1.1',
			latest_version: '0.1.2',
			update_available: true,
			release_url: 'https://github.com/shyoo/taxreturn4all/releases/tag/v0.1.2',
			release_notes: '## What is new\n- Bug fixes',
			published_at: '2026-12-25T00:00:00Z',
			asset_name: 'Tax-Return-4-All_0.1.2_x64-setup.exe',
			asset_url:
				'https://github.com/shyoo/taxreturn4all/releases/download/v0.1.2/Tax-Return-4-All_0.1.2_x64-setup.exe',
			asset_size: 18_000_000,
			asset_sha256: '111ff57088fa40a0d34048731884b7f8f66d0eaf0f3b3acaa0f3d5331f8ad7ed',
			install_kind: 'system_readonly',
			can_auto_install_no_uac: true,
			install_note:
				'Installed in a protected folder (e.g. Program Files). Clicking Update & Restart installs a per-user copy under %LOCALAPPDATA% with no UAC prompt; you can optionally uninstall the old machine-wide copy later.'
		};
		const installSpy = vi.spyOn(appState.engine, 'installUpdate');

		render(UpdateModal);

		expect(screen.getByText(/Version v0\.1\.2 is available/i)).toBeTruthy();
		expect(screen.getByText(/SHA256SUMS\.txt/i)).toBeTruthy();
		expect(screen.getAllByText(/Program Files/i).length).toBeGreaterThanOrEqual(1);
		expect(screen.getByText(/no UAC prompt/i)).toBeTruthy();
		expect(screen.getByText(/unsaved changes/i)).toBeTruthy();

		const updateBtn = screen.getByRole('button', { name: /Update & Restart/i });
		await fireEvent.click(updateBtn);
		expect(installSpy).toHaveBeenCalledTimes(1);
	});

	it('shows dev-build notice and hides Update & Restart on versions with +build metadata', () => {
		appState.updateCheck = {
			current_version: '0.1.4+2.gdda281b',
			latest_version: '0.1.4',
			update_available: true,
			release_url: 'https://github.com/shyoo/taxreturn4all/releases/tag/v0.1.4',
			release_notes: '',
			published_at: '2026-12-25T00:00:00Z',
			asset_name: 'Tax-Return-4-All_0.1.4_x64-setup.exe',
			asset_url:
				'https://github.com/shyoo/taxreturn4all/releases/download/v0.1.4/Tax-Return-4-All_0.1.4_x64-setup.exe',
			asset_size: 18_000_000,
			asset_sha256: '111ff57088fa40a0d34048731884b7f8f66d0eaf0f3b3acaa0f3d5331f8ad7ed',
			install_kind: 'per_user_nsis',
			can_auto_install_no_uac: true,
			install_note: 'Per-user install · Updates automatically with no UAC admin prompt.'
		};

		render(UpdateModal);

		expect(screen.getByText(/Development build \(v0\.1\.4\+2\.gdda281b\)/i)).toBeTruthy();
		expect(screen.getByText(/Auto-updates are disabled on local\/dev builds/i)).toBeTruthy();
		expect(screen.queryByRole('button', { name: /Update & Restart/i })).toBeNull();
		expect(screen.getByRole('button', { name: /View on GitHub/i })).toBeTruthy();
	});
});
