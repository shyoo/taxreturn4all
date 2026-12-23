import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import CommandPalette from './CommandPalette.svelte';
import TopBar from './TopBar.svelte';
import { appState } from '../engine/state.svelte';
import { MockEngine } from '../engine/mock';
import type { InterviewPage } from '../engine/types';

beforeEach(() => {
	appState.engine = new MockEngine();
	appState.isMock = false;
	appState.hasReturn = true;
	appState.taxYear = 2025;
	appState.activeScreen = 'documents';
	appState.activeInterviewSection = 'federal';
	appState.commandPaletteOpen = false;
	appState.advancedDrawerOpen = false;
	appState.advancedSearchQuery = '';
	appState.focusFactId = null;
	appState.error = '';
});

afterEach(() => {
	cleanup();
	vi.restoreAllMocks();
});

describe('Unified TopBar Search & CommandPalette', () => {
	it('TopBar replaces Quick Jump with a Search button that opens the Search dialog', async () => {
		render(TopBar);

		expect(screen.queryByRole('button', { name: /Quick Jump/i })).toBeNull();
		const searchBtn = screen.getByRole('button', { name: 'Search' });
		expect(searchBtn).toBeTruthy();

		await fireEvent.click(searchBtn);
		expect(appState.commandPaletteOpen).toBe(true);
	});

	it('searches live tax fields alongside navigation items and routes advanced fields to the drawer', async () => {
		const fakePage: InterviewPage = {
			section: 'federal',
			title: 'Federal Return',
			progress: { done: 0, total: 1 },
			questions: [
				{
					fact: 'us.schf.l34',
					kind: 'money',
					label: 'Schedule F net farm profit or loss (line 34)',
					value: null,
					required: false,
					advanced: true,
					citation: 'Schedule F p.2'
				}
			],
			groups: []
		};
		vi.spyOn(appState.engine, 'getInterview').mockResolvedValue(fakePage);

		appState.commandPaletteOpen = true;
		render(CommandPalette);

		const input = screen.getByLabelText('Search tax fields, forms, and sections');
		await waitFor(() => expect(appState.engine.getInterview).toHaveBeenCalled());

		await fireEvent.input(input, { target: { value: 'us.schf.l34' } });

		const fieldOption = await screen.findByRole('option', {
			name: /Schedule F net farm profit or loss \(line 34\)/i
		});
		await fireEvent.click(fieldOption);

		expect(appState.commandPaletteOpen).toBe(false);
		expect(appState.activeScreen).toBe('interview');
		expect(appState.activeInterviewSection).toBe('federal');
		expect(appState.advancedDrawerOpen).toBe(true);
		expect(appState.advancedSearchQuery).toBe('us.schf.l34');
	});
});
