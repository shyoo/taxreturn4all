import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import Sidebar from './Sidebar.svelte';
import { appState } from '../engine/state.svelte';
import { MockEngine } from '../engine/mock';
import { APP_VERSION, formatDisplayVersion } from '../util/version';

beforeEach(() => {
	appState.engine = new MockEngine();
	appState.isMock = false;
	appState.hasReturn = true;
	appState.taxYear = 2025;
	appState.sidebarCollapsed = false;
	appState.currentSavePath = null;
	appState.currentSavePassphrase = undefined;
	appState.autosaveStatus = 'unsaved';
	appState.interviewPending = false;
	appState.interviewDrafts = {};
	appState.saveDialogOpen = false;
	appState.error = '';
});

afterEach(() => {
	cleanup();
	vi.restoreAllMocks();
});

describe('Sidebar split save button', () => {
	it('opens SaveReturnDialog when no file path is associated yet', async () => {
		const saveSpy = vi.spyOn(appState.engine, 'saveReturn');
		render(Sidebar);

		await fireEvent.click(screen.getByRole('button', { name: 'Save return' }));
		expect(appState.saveDialogOpen).toBe(true);
		expect(saveSpy).not.toHaveBeenCalled();
	});

	it('saves directly to currentSavePath without opening dialog when a file is already loaded', async () => {
		appState.currentSavePath = 'C:\\Returns\\household-2025.t4a';
		appState.currentSavePassphrase = 'saved-secret';
		const saveSpy = vi.spyOn(appState.engine, 'saveReturn');
		render(Sidebar);

		expect(screen.getByText('household-2025.t4a')).toBeTruthy();

		await fireEvent.click(screen.getByRole('button', { name: 'Save return' }));

		await waitFor(() => expect(saveSpy).toHaveBeenCalledTimes(1));
		expect(saveSpy).toHaveBeenCalledWith({
			path: 'C:\\Returns\\household-2025.t4a',
			passphrase: 'saved-secret',
			resume: expect.objectContaining({
				screen: expect.any(String)
			})
		});
		expect(appState.saveDialogOpen).toBe(false);
		expect(appState.autosaveStatus).toBe('saved');
	});

	it('offers Save and Save as… in the split dropdown menu', async () => {
		appState.currentSavePath = 'C:\\Returns\\household-2025.t4a';
		const saveSpy = vi.spyOn(appState.engine, 'saveReturn');
		render(Sidebar);

		await fireEvent.click(screen.getByRole('button', { name: 'Save options' }));
		const menu = screen.getByRole('menu', { name: 'Save options' });
		expect(menu).toBeTruthy();
		expect(screen.getByRole('menuitem', { name: /Save household-2025\.t4a/i })).toBeTruthy();

		await fireEvent.click(screen.getByRole('menuitem', { name: /Save as…/i }));
		expect(appState.saveDialogOpen).toBe(true);
		expect(saveSpy).not.toHaveBeenCalled();
		expect(screen.queryByRole('menu', { name: 'Save options' })).toBeNull();
	});

	it('opens Version history & auto-save dialog from the Save options menu', async () => {
		appState.historyDialogOpen = false;
		render(Sidebar);

		await fireEvent.click(screen.getByRole('button', { name: 'Save options' }));
		const historyItem = screen.getByRole('menuitem', { name: /Version history…/i });
		expect(historyItem.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');

		await fireEvent.click(historyItem);
		expect(appState.historyDialogOpen).toBe(true);
		expect(screen.queryByRole('menu', { name: 'Save options' })).toBeNull();
	});
});

describe('Sidebar foldable tree navigation', () => {
	it('folds and expands Guided Interview tree and jumps directly to stages from other screens', async () => {
		appState.activeScreen = 'forms';
		appState.activeInterviewSection = 'federal';
		appState.activeGuidedStage = 'personal';
		appState.activePersonalStep = 0;
		render(Sidebar);

		const toggleInterviewBtn = screen.getByRole('button', {
			name: 'Collapse Guided Interview sections'
		});
		expect(toggleInterviewBtn.getAttribute('aria-expanded')).toBe('true');

		await fireEvent.click(screen.getByRole('button', { name: 'Wages & Income' }));
		expect(appState.activeScreen).toBe('interview');
		expect(appState.activeInterviewSection).toBe('federal');
		expect(appState.activeGuidedStage).toBe('income');

		await fireEvent.click(toggleInterviewBtn);
		expect(
			screen.getByRole('button', { name: 'Expand Guided Interview sections' }).getAttribute('aria-expanded')
		).toBe('false');
		expect(screen.queryByRole('button', { name: 'Wages & Income' })).toBeNull();

		await fireEvent.click(screen.getByRole('button', { name: 'Expand Guided Interview sections' }));
		expect(screen.getByRole('button', { name: 'Wages & Income' })).toBeTruthy();
	});

	it('expands Personal & Family steps and jumps directly to 3. Family & Dependents', async () => {
		appState.activeScreen = 'documents';
		appState.activeInterviewSection = 'federal';
		appState.activeGuidedStage = 'income';
		appState.activePersonalStep = 0;
		render(Sidebar);

		const stepsToggle = screen.getByRole('button', { name: 'Expand Personal & Family steps' });
		expect(stepsToggle.getAttribute('aria-expanded')).toBe('false');
		expect(screen.queryByRole('button', { name: '3. Family & Dependents' })).toBeNull();

		await fireEvent.click(stepsToggle);
		const step3 = screen.getByRole('button', { name: '3. Family & Dependents' });
		await fireEvent.click(step3);

		expect(appState.activeScreen).toBe('interview');
		expect(appState.activeInterviewSection).toBe('federal');
		expect(appState.activeGuidedStage).toBe('personal');
		expect(appState.activePersonalStep).toBe(2);
	});

	it('folds and expands Tax Documents tree via its chevron button', async () => {
		appState.activeScreen = 'interview';
		render(Sidebar);

		const expandDocs = screen.getByRole('button', { name: 'Expand Tax Documents sections' });
		expect(expandDocs.getAttribute('aria-expanded')).toBe('false');
		expect(screen.queryByRole('button', { name: 'AI & File Imports' })).toBeNull();

		await fireEvent.click(expandDocs);
		const aiImportBtn = screen.getByRole('button', { name: 'AI & File Imports' });
		const aiImportSvg = aiImportBtn.querySelector('svg');
		expect(aiImportSvg).toBeTruthy();
		expect(aiImportSvg?.getAttribute('aria-hidden')).toBe('true');
		await fireEvent.click(aiImportBtn);
		expect(appState.activeScreen).toBe('documents');
		expect(appState.activeDocumentsSection).toBe('import');

		await fireEvent.click(
			screen.getByRole('button', { name: 'Collapse Tax Documents sections' })
		);
		expect(screen.queryByRole('button', { name: 'AI & File Imports' })).toBeNull();
	});

	it('does not render Power Tools or Advanced Search under Guided Interview', () => {
		appState.activeScreen = 'interview';
		render(Sidebar);

		expect(screen.queryByText('Power Tools')).toBeNull();
		expect(screen.queryByRole('button', { name: /Advanced:\s*Search all fields/i })).toBeNull();
	});

	it('displays the build version in the left-bottom sidebar footer in expanded and collapsed modes', () => {
		const formatted = formatDisplayVersion(APP_VERSION);
		render(Sidebar);

		const badge = screen.getByTestId('app-version');
		expect(screen.getByText('Tax Return 4 All')).toBeTruthy();
		expect(badge.textContent?.trim()).toBe(`v${formatted.full}`);
		expect(badge.getAttribute('title')).toBe(`Tax Return 4 All v${formatted.full}`);

		appState.sidebarCollapsed = true;
		cleanup();
		render(Sidebar);

		const collapsedBadge = screen.getByTestId('app-version');
		expect(collapsedBadge.textContent?.trim()).toBe(`v${formatted.short}`);
		expect(collapsedBadge.getAttribute('title')).toBe(`Tax Return 4 All v${formatted.full}`);
	});

	it('uses semantic nav buttons with aria-current instead of tab role', () => {
		appState.activeScreen = 'forms';
		render(Sidebar);

		const nav = screen.getByRole('navigation', { name: 'Main Navigation' });
		expect(nav.querySelectorAll('[role="tab"]')).toHaveLength(0);
		const formsBtn = screen.getByRole('button', { name: 'Forms View' });
		expect(formsBtn.getAttribute('aria-current')).toBe('page');
	});

	it('opens UpdateModal from the Check for updates button and Update pill', async () => {
		appState.updateDialogOpen = false;
		appState.updateCheck = null;
		render(Sidebar);

		await fireEvent.click(screen.getByRole('button', { name: 'Check for updates' }));
		expect(appState.updateDialogOpen).toBe(true);

		appState.updateDialogOpen = false;
		appState.updateCheck = {
			current_version: '0.1.1',
			latest_version: '0.1.2',
			update_available: true,
			release_url: 'https://github.com/shyoo/taxreturn4all/releases/tag/v0.1.2',
			release_notes: '',
			install_kind: 'per_user_nsis',
			can_auto_install_no_uac: true,
			install_note: 'Per-user install · Updates automatically with no UAC admin prompt.'
		};
		cleanup();
		render(Sidebar, { props: { appVersion: '0.1.1' } });

		const updateBtn = screen.getByTestId('update-available-btn');
		expect(updateBtn.textContent).toContain('Update v0.1.2');
		await fireEvent.click(updateBtn);
		expect(appState.updateDialogOpen).toBe(true);
	});

	it('never shows the Update pill on a dev build with +build metadata', () => {
		appState.updateCheck = {
			current_version: '0.1.4+2.gdda281b',
			latest_version: '0.1.4',
			update_available: true,
			release_url: 'https://github.com/shyoo/taxreturn4all/releases/tag/v0.1.4',
			release_notes: '',
			install_kind: 'per_user_nsis',
			can_auto_install_no_uac: true,
			install_note: 'Per-user install · Updates automatically with no UAC admin prompt.'
		};
		render(Sidebar, { props: { appVersion: '0.1.4+2.gdda281b' } });

		expect(screen.queryByTestId('update-available-btn')).toBeNull();
		expect(screen.getByRole('button', { name: 'Check for updates' })).toBeTruthy();

		cleanup();
		appState.updateCheck.current_version = '0.1.1';
		render(Sidebar, { props: { appVersion: '1.4.2+2' } });
		expect(screen.queryByTestId('update-available-btn')).toBeNull();
	});
});
