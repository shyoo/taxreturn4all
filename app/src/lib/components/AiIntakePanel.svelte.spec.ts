import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import AiIntakePanel from './AiIntakePanel.svelte';
import type { PublicAgentSettings, SettingsUpdatePayload } from '../engine/types';
import { CUSTOM_MODEL_SENTINEL } from '../engine/agentProviders';

afterEach(() => {
	cleanup();
	vi.restoreAllMocks();
});

function makeSettings(overrides: Partial<PublicAgentSettings> = {}): PublicAgentSettings {
	return {
		provider_id: 'free:chatgpt',
		model: '',
		has_api_key: false,
		ready: true,
		base_url: '',
		mcp_enabled: false,
		pseudonymize_pii: true,
		cli_binary_override: '',
		configured: false,
		...overrides
	};
}

describe('AiIntakePanel model dropdown', () => {
	it('offers provider-specific model presets in a dropdown for CLI and API providers', async () => {
		const savedPayloads: SettingsUpdatePayload[] = [];
		const onSaveSettings = vi.fn(async (update: SettingsUpdatePayload) => {
			savedPayloads.push(update);
			return makeSettings({
				provider_id: update.provider_id ?? 'cli:agy',
				model: update.model ?? '',
				configured: true
			});
		});

		render(AiIntakePanel, { onSaveSettings });

		await fireEvent.click(screen.getByRole('button', { name: 'AI Settings' }));
		const modal = screen.getByRole('dialog', { name: 'AI Intake Settings' });
		expect(modal).toBeTruthy();

		// Free web provider hides model selector.
		expect(modal.querySelector('#ai-model-select')).toBeNull();

		// Switching to Antigravity CLI shows curated model dropdown without custom input.
		const providerSelect = modal.querySelector('#ai-provider-select') as HTMLSelectElement;
		await fireEvent.change(providerSelect, { target: { value: 'cli:agy' } });

		const modelSelect = modal.querySelector('#ai-model-select') as HTMLSelectElement;
		expect(modelSelect).toBeTruthy();
		expect(modal.querySelector('#ai-model-input')).toBeNull();

		const optionValues = Array.from(modelSelect.options).map((o) => o.value);
		expect(optionValues).toContain('');
		expect(optionValues).toContain('gemini-4-neon-high');
		expect(optionValues).toContain('claude-sonnet-5-5-high');
		expect(optionValues).toContain(CUSTOM_MODEL_SENTINEL);

		// Pick a preset model and save.
		await fireEvent.change(modelSelect, { target: { value: 'gemini-4-neon-high' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Save AI Settings' }));

		await waitFor(() => expect(onSaveSettings).toHaveBeenCalledTimes(1));
		expect(savedPayloads[0]).toMatchObject({
			provider_id: 'cli:agy',
			model: 'gemini-4-neon-high'
		});
		expect(
			screen.getByText('Gemini 4 Neon (High)', { selector: '.status-strip strong' })
		).toBeTruthy();
	});

	it('reveals custom model text input when Custom model is selected and restores custom saved values', async () => {
		const onSaveSettings = vi.fn(async (update: SettingsUpdatePayload) =>
			makeSettings({
				provider_id: update.provider_id ?? 'openai_compatible',
				model: update.model ?? '',
				configured: true
			})
		);

		render(AiIntakePanel, {
			initialSettings: makeSettings({
				provider_id: 'openai_compatible',
				model: 'my-custom-vision-v2',
				configured: true
			}),
			onSaveSettings
		});

		await fireEvent.click(screen.getByRole('button', { name: 'AI Settings' }));
		const modal = screen.getByRole('dialog', { name: 'AI Intake Settings' });
		const modelSelect = modal.querySelector('#ai-model-select') as HTMLSelectElement;
		const customInput = modal.querySelector('#ai-model-input') as HTMLInputElement;

		expect(modelSelect.value).toBe(CUSTOM_MODEL_SENTINEL);
		expect(customInput).toBeTruthy();
		expect(customInput.value).toBe('my-custom-vision-v2');

		// Editing custom model and saving persists trimmed value.
		await fireEvent.input(customInput, { target: { value: '  qwen3-vl-local  ' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Save AI Settings' }));

		await waitFor(() => expect(onSaveSettings).toHaveBeenCalledTimes(1));
		expect(onSaveSettings).toHaveBeenCalledWith(
			expect.objectContaining({
				provider_id: 'openai_compatible',
				model: 'qwen3-vl-local'
			})
		);
	});

	it('resets incompatible preset model when switching to a different provider', async () => {
		render(AiIntakePanel, {
			initialSettings: makeSettings({
				provider_id: 'openai',
				model: 'gpt-4.1',
				configured: true
			})
		});

		await fireEvent.click(screen.getByRole('button', { name: 'AI Settings' }));
		const modal = screen.getByRole('dialog', { name: 'AI Intake Settings' });
		const providerSelect = modal.querySelector('#ai-provider-select') as HTMLSelectElement;
		const modelSelect = modal.querySelector('#ai-model-select') as HTMLSelectElement;

		expect(modelSelect.value).toBe('gpt-4.1');

		await fireEvent.change(providerSelect, { target: { value: 'anthropic' } });
		expect(modelSelect.value).toBe('');
		expect(modelSelect.options[0].textContent).toBe('Default (claude-sonnet-4-5)');
		expect(modal.querySelector('#ai-model-input')).toBeNull();
	});

	it('replaces built-in defaults with live-discovered models from onLoadProviders', async () => {
		const onLoadProviders = vi.fn(async () => [
			{
				id: 'cli:agy',
				display_name: 'Antigravity CLI (agy)',
				kind: 'cli_subscription' as const,
				default_model: '',
				recommended_models: [
					{ id: 'gemini-5-alpha-high', label: 'Gemini 5 Alpha (High)' },
					{ id: 'claude-opus-5-5-high', label: 'Claude Opus 5.5 (High)' }
				],
				requires_api_key: false,
				supports_base_url: false
			}
		]);
		const onSaveSettings = vi.fn(async (update: SettingsUpdatePayload) =>
			makeSettings({
				provider_id: update.provider_id ?? 'cli:agy',
				model: update.model ?? '',
				configured: true
			})
		);

		render(AiIntakePanel, { onLoadProviders, onSaveSettings });

		await waitFor(() => expect(onLoadProviders).toHaveBeenCalledTimes(1));
		await fireEvent.click(screen.getByRole('button', { name: 'AI Settings' }));

		const modal = screen.getByRole('dialog', { name: 'AI Intake Settings' });
		const providerSelect = modal.querySelector('#ai-provider-select') as HTMLSelectElement;
		await fireEvent.change(providerSelect, { target: { value: 'cli:agy' } });

		const modelSelect = modal.querySelector('#ai-model-select') as HTMLSelectElement;
		const optionValues = Array.from(modelSelect.options).map((o) => o.value);
		expect(optionValues).toContain('gemini-5-alpha-high');
		expect(optionValues).not.toContain('gemini-4-neon-high');

		await fireEvent.change(modelSelect, { target: { value: 'gemini-5-alpha-high' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Save AI Settings' }));

		await waitFor(() => expect(onSaveSettings).toHaveBeenCalledTimes(1));
		expect(onSaveSettings).toHaveBeenCalledWith(
			expect.objectContaining({
				provider_id: 'cli:agy',
				model: 'gemini-5-alpha-high'
			})
		);
		expect(
			screen.getByText('Gemini 5 Alpha (High)', { selector: '.status-strip strong' })
		).toBeTruthy();
	});
});

describe('AiIntakePanel input redundancy removal', () => {
	it('omits duplicate Selected filename text and redundant Optional note placeholder prefix', async () => {
		const { container } = render(AiIntakePanel, { focusFormLabel: 'W-2' });

		const fileInput = container.querySelector('#ai-doc-file-input') as HTMLInputElement;
		const syntheticFile = new File(['%PDF-1.4'], 'W2 - Synthetic Corp-2025.pdf', {
			type: 'application/pdf'
		});
		Object.defineProperty(fileInput, 'files', {
			value: [syntheticFile],
			configurable: true
		});
		await fireEvent.change(fileInput);

		expect(container.querySelector('.file-summary')).toBeNull();
		expect(screen.queryByText(/Selected:\s*W2/i)).toBeNull();

		const noteInput = screen.getByLabelText('Optional Note for AI') as HTMLInputElement;
		expect(noteInput.placeholder).toBe('e.g. Extract W-2 boxes from this statement');
		expect(noteInput.placeholder).not.toMatch(/^Optional note/i);
	});

	it('keeps status metadata calm (omits MCP Off) and exposes an inline PII Masking slide switch', async () => {
		const onSaveSettings = vi.fn(async (update: SettingsUpdatePayload) =>
			makeSettings({
				provider_id: 'cli:agy',
				pseudonymize_pii: update.pseudonymize_pii ?? false,
				mcp_enabled: false,
				configured: true
			})
		);

		const { container } = render(AiIntakePanel, {
			initialSettings: makeSettings({
				provider_id: 'cli:agy',
				pseudonymize_pii: true,
				mcp_enabled: false,
				configured: true
			}),
			onSaveSettings
		});

		const strip = container.querySelector('.status-strip');
		expect(strip).toBeTruthy();
		expect(strip?.textContent).toContain('Antigravity CLI (agy)');
		expect(strip?.textContent).not.toContain('MCP Access: Off');

		const piiSwitch = screen.getByRole('switch', { name: 'PII Masking' }) as HTMLInputElement;
		expect(piiSwitch.checked).toBe(true);
		await fireEvent.click(piiSwitch);

		await waitFor(() =>
			expect(onSaveSettings).toHaveBeenCalledWith({ pseudonymize_pii: false })
		);
		expect(piiSwitch.checked).toBe(false);
	});
});

describe('AiIntakePanel thinking bubble & intermediate output', () => {
	it('streams live thinking messages while running and exposes raw intermediate output for verification', async () => {
		let resolveExtraction!: (val: {
			outcome: 'staged';
			raw_text: string;
			intake: {
				schema_version: number;
				tax_year: number;
				source_provider: string;
				documents: { kind: string; owner: string; boxes: Record<string, string>; confidence_notes: string[] }[];
				facts: Record<string, string>;
				notes: string[];
			};
		}) => void;

		const rawJson = JSON.stringify(
			{
				schema_version: 1,
				tax_year: 2025,
				source_provider: 'cli:agy',
				documents: [{ kind: 'w2', owner: 'taxpayer', boxes: { '1': '95000.00' }, confidence_notes: [] }],
				facts: {},
				notes: []
			},
			null,
			2
		);

		const onExtractWithAi = vi.fn(
			async (req: {
				providerId: string;
				promptNote: string;
				files: { filename: string; mime_type: string; bytes_base64: string }[];
				runId?: string;
				onProgress?: (ev: {
					run_id: string;
					kind: 'status' | 'thinking' | 'output' | 'completed' | 'error';
					phase: string;
					message: string;
					detail?: string | null;
				}) => void;
			}) => {
				req.onProgress?.({
					run_id: req.runId ?? 'test',
					kind: 'thinking',
					phase: 'invoke',
					message: 'Running Antigravity CLI (agy) — waiting for agent response…'
				});
				return await new Promise<typeof resolveExtraction extends (v: infer T) => void ? T : never>(
					(resolve) => {
						resolveExtraction = resolve;
					}
				);
			}
		);

		const { container } = render(AiIntakePanel, {
			initialSettings: makeSettings({
				provider_id: 'cli:agy',
				configured: true
			}),
			onExtractWithAi
		});

		await fireEvent.click(screen.getByRole('button', { name: 'Extract Draft with AI' }));

		const bubble = await screen.findByRole('status', { name: 'AI extraction activity' });
		expect(bubble.classList.contains('is-running')).toBe(true);
		expect(bubble.textContent).toContain('Thinking · Running Antigravity CLI (agy)');
		expect(container.querySelector('.thinking-dot')).toBeTruthy();

		resolveExtraction({
			outcome: 'staged',
			raw_text: rawJson,
			intake: {
				schema_version: 1,
				tax_year: 2025,
				source_provider: 'cli:agy',
				documents: [{ kind: 'w2', owner: 'taxpayer', boxes: { '1': '95000.00' }, confidence_notes: [] }],
				facts: {},
				notes: []
			}
		});

		await waitFor(() => expect(bubble.classList.contains('is-running')).toBe(false));
		expect(screen.getByText(/Intermediate output & raw response/i)).toBeTruthy();
		expect(container.querySelector('.intermediate-pre')?.textContent).toContain('"95000.00"');
	});

	it('allows removing an invalid extracted box and re-validates so Approve unlocks', async () => {
		const onValidateStaged = vi.fn(async (intake) => {
			const hasBad = Boolean(intake.documents[0]?.boxes['bad_box']);
			return {
				valid: !hasBad,
				sanitized: structuredClone(intake),
				issues: hasBad
					? [{ severity: 'error' as const, field: 'documents[0].boxes.bad_box', message: 'unknown box key' }]
					: []
			};
		});

		render(AiIntakePanel, {
			initialSettings: makeSettings({ provider_id: 'free:chatgpt', configured: true }),
			onValidateStaged
		});

		const pasteBox = screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i);
		await fireEvent.input(pasteBox, {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [{ kind: 'w2', owner: 'taxpayer', boxes: { '1': '50000.00', bad_box: 'oops' } }],
					facts: {}
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));

		const saveBtn = (await screen.findByRole('button', {
			name: 'Save'
		})) as HTMLButtonElement;
		const discardBtn = screen.getByRole('button', { name: 'Discard' });
		// Discard appears before Save inside the right-aligned .review-actions bar
		expect(
			discardBtn.compareDocumentPosition(saveBtn) & Node.DOCUMENT_POSITION_FOLLOWING
		).toBeTruthy();
		expect(saveBtn.disabled).toBe(true);

		await fireEvent.click(screen.getByRole('button', { name: 'Remove w2 box bad_box' }));
		await waitFor(() => expect(saveBtn.disabled).toBe(false));
	});

	it('renders extracted box keys in natural alphanumeric order', async () => {
		const { container } = render(AiIntakePanel, {
			initialSettings: makeSettings({ provider_id: 'free:chatgpt', configured: true })
		});

		const pasteBox = screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i);
		await fireEvent.input(pasteBox, {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [
						{
							kind: '1099-r',
							owner: 'taxpayer',
							boxes: {
								'1': '7003.27',
								'7': '2',
								'12': 'false',
								'16': '7003.27',
								'2a': '7003.27',
								'2b.taxable_not_determined': 'true',
								'2b.total_distribution': 'true',
								'7.ira_sep_simple': 'true',
								payer: 'VANGUARD FIDUCIARY TRUST COMPANY'
							}
						}
					],
					facts: {}
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));

		await screen.findByRole('region', { name: 'Review Staged AI Draft' });
		const renderedKeys = Array.from(container.querySelectorAll('.draft-table tbody .box-key code')).map(
			(el) => el.textContent?.trim()
		);
		expect(renderedKeys).toEqual([
			'1',
			'2a',
			'2b.taxable_not_determined',
			'2b.total_distribution',
			'7',
			'7.ira_sep_simple',
			'12',
			'16',
			'payer'
		]);
	});

	it('allows changing a staged document owner before applying to the return', async () => {
		const appliedDrafts: Array<{ documents: Array<{ owner: string }> }> = [];
		const onValidateStaged = vi.fn(async (intake) => ({
			valid: true,
			sanitized: structuredClone(intake),
			issues: []
		}));
		const onApplyStaged = vi.fn(async (intake: { documents: Array<{ owner: string }> }) => {
			appliedDrafts.push(intake);
			return {
				documents_added: 1,
				facts_applied: 0
			};
		});

		render(AiIntakePanel, {
			initialSettings: makeSettings({ provider_id: 'free:chatgpt', configured: true }),
			onValidateStaged,
			onApplyStaged
		});

		const pasteBox = screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i);
		await fireEvent.input(pasteBox, {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [{ kind: '1099-r', owner: 'taxpayer', boxes: { '1': '15000.00', '2a': '15000.00' } }],
					facts: {}
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));

		const ownerSelect = (await screen.findByLabelText('1099-r owner')) as HTMLSelectElement;
		expect(ownerSelect.value).toBe('taxpayer');
		await fireEvent.change(ownerSelect, { target: { value: 'spouse' } });

		await waitFor(() => expect(ownerSelect.value).toBe('spouse'));
		await fireEvent.click(screen.getByRole('button', { name: 'Save' }));

		await waitFor(() => expect(onApplyStaged).toHaveBeenCalledTimes(1));
		expect(appliedDrafts[0].documents[0].owner).toBe('spouse');
	});

	it('renders top-level extraction notes and disables Save when 0 documents and 0 facts are extracted', async () => {
		const onValidateStaged = vi.fn(async (intake) => ({
			valid: true,
			sanitized: structuredClone(intake),
			issues: []
		}));

		render(AiIntakePanel, {
			focusFormLabel: '1099-B',
			initialSettings: makeSettings({ provider_id: 'free:chatgpt', configured: true }),
			onValidateStaged
		});

		const pasteBox = screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i);
		await fireEvent.input(pasteBox, {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [],
					facts: {},
					notes: [
						'No Form 1099-B activity found: all Short-Term and Long-Term summary totals are $0.00. Other nonzero forms on this statement: 1099-DIV.'
					]
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));

		const notesRegion = await screen.findByRole('status', { name: 'Extraction notes' });
		expect(notesRegion.textContent).toContain('No Form 1099-B activity to import');
		expect(notesRegion.textContent).toContain('all Short-Term and Long-Term summary totals are $0.00');
		const saveBtn = screen.getByRole('button', { name: 'Save' }) as HTMLButtonElement;
		expect(saveBtn.disabled).toBe(true);
	});

	it('propagates defaultOwner and custom ownerLabels into extracted drafts when AI defaults to taxpayer', async () => {
		const appliedDrafts: Array<{ documents: Array<{ owner: string }> }> = [];
		const onValidateStaged = vi.fn(async (intake) => ({
			valid: true,
			sanitized: structuredClone(intake),
			issues: []
		}));
		const onApplyStaged = vi.fn(async (intake: { documents: Array<{ owner: string }> }) => {
			appliedDrafts.push(intake);
			return { documents_added: 1, facts_applied: 0 };
		});

		render(AiIntakePanel, {
			focusFormLabel: '1099-R',
			defaultOwner: 'spouse',
			ownerLabels: {
				taxpayer: 'Alex (You)',
				spouse: 'Jordan (Spouse)',
				joint: 'Joint (Both)'
			},
			initialSettings: makeSettings({ provider_id: 'free:chatgpt', configured: true }),
			onValidateStaged,
			onApplyStaged
		});

		const pasteBox = screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i);
		await fireEvent.input(pasteBox, {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [
						{ kind: '1099-r', owner: 'taxpayer', boxes: { '1': '5000.00', '2a': '5000.00' } }
					],
					facts: {}
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));

		const ownerSelect = (await screen.findByLabelText('1099-r owner')) as HTMLSelectElement;
		expect(ownerSelect.value).toBe('spouse');
		expect(ownerSelect.options[1].textContent).toBe('Jordan (Spouse)');

		await fireEvent.click(screen.getByRole('button', { name: 'Save' }));
		await waitFor(() => expect(onApplyStaged).toHaveBeenCalledTimes(1));
		expect(appliedDrafts[0].documents[0].owner).toBe('spouse');
	});

	it('reviews multi-form consolidated 1099 drafts, removes individual forms, and passes kinds on Save', async () => {
		const appliedDrafts: Array<{ documents: Array<{ kind: string }> }> = [];
		const appliedCallbacks: Array<{
			documents_added: number;
			facts_applied: number;
			kinds?: string[];
		}> = [];
		const onValidateStaged = vi.fn(async (intake) => ({
			valid: true,
			sanitized: structuredClone(intake),
			issues: []
		}));
		const onApplyStaged = vi.fn(async (intake: { documents: Array<{ kind: string }> }) => {
			appliedDrafts.push(intake);
			return { documents_added: intake.documents.length, facts_applied: 0 };
		});
		const onApplied = vi.fn(
			async (res: { documents_added: number; facts_applied: number; kinds?: string[] }) => {
				appliedCallbacks.push(res);
			}
		);

		render(AiIntakePanel, {
			focusFormLabel: 'Consolidated 1099',
			initialSettings: makeSettings({ provider_id: 'free:chatgpt', configured: true }),
			onValidateStaged,
			onApplyStaged,
			onApplied
		});

		const pasteBox = screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i);
		await fireEvent.input(pasteBox, {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [
						{ kind: '1099-int', owner: 'taxpayer', boxes: { '1': '125.00' } },
						{ kind: '1099-div', owner: 'taxpayer', boxes: { '1a': '320.00' } },
						{ kind: '1099-b', owner: 'taxpayer', boxes: { '1d': '1500.00', '1e': '1200.00', '2': 'short', '12': 'true' } },
						{ kind: '1099-misc', owner: 'taxpayer', boxes: { '8': '18.40' } }
					],
					facts: {}
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));

		expect(
			await screen.findByText(/Extracted 4 forms \(1099-INT, 1099-DIV, 1099-B, 1099-MISC\)/i)
		).toBeTruthy();

		// Remove 1099-misc and confirm revalidation updates summary and Save payload.
		await fireEvent.click(screen.getByRole('button', { name: 'Remove 1099-misc document' }));
		await waitFor(() =>
			expect(screen.getByText(/Extracted 3 forms \(1099-INT, 1099-DIV, 1099-B\)/i)).toBeTruthy()
		);

		await fireEvent.click(screen.getByRole('button', { name: 'Save' }));
		await waitFor(() => expect(onApplyStaged).toHaveBeenCalledTimes(1));
		expect(appliedDrafts[0].documents.map((d) => d.kind)).toEqual([
			'1099-int',
			'1099-div',
			'1099-b'
		]);
		expect(appliedCallbacks[0]).toMatchObject({
			documents_added: 3,
			facts_applied: 0,
			kinds: ['1099-int', '1099-div', '1099-b']
		});
	});

	it('shows IRS Exception 2 warning in Draft Review only for summarized/incomplete non-direct 1099-B entries', async () => {
		render(AiIntakePanel, { taxYear: 2025 });

		// Summarized noncovered 1099-B triggers warning.
		const textarea = screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i);
		await fireEvent.input(textarea, {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [
						{
							kind: '1099-b',
							owner: 'taxpayer',
							boxes: {
								entry_mode: 'summary',
								'1d': '12000.00',
								correct_basis: '9500.00',
								'2': 'long',
								'5': 'true',
								'12': 'false'
							}
						}
					],
					facts: {}
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));
		const warn = await screen.findByTestId('ai-draft-1099b-exception2-warning');
		expect(warn.textContent).toContain('Exception 2');
		expect(warn.textContent).toContain('Code M');

		// Complete individual noncovered 1099-B clears the warning.
		await fireEvent.click(screen.getByRole('button', { name: 'Discard' }));
		await fireEvent.input(screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i), {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [
						{
							kind: '1099-b',
							owner: 'taxpayer',
							boxes: {
								entry_mode: 'individual',
								'1a': '50 sh AAPL',
								'1b': '2024-01-10',
								'1c': '2025-07-15',
								'1d': '12000.00',
								correct_basis: '9500.00',
								'2': 'long',
								'5': 'true',
								'12': 'false'
							}
						}
					],
					facts: {}
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));
		await screen.findByText(/Verify every box against your statement/i);
		expect(screen.queryByTestId('ai-draft-1099b-exception2-warning')).toBeNull();
	});

	it('coalesces same-broker 1099-B rows into one card and auto-skips exact duplicate 1099-DIV on save', async () => {
		const onApplyStaged = vi.fn(async (intake: { documents: Array<{ kind: string }> }) => ({
			documents_added: intake.documents.length,
			facts_applied: 0
		}));

		render(AiIntakePanel, {
			taxYear: 2025,
			existingDocuments: [
				{
					id: 'existing-div-1',
					kind: '1099-div',
					owner: 'taxpayer',
					title: '1099-DIV',
					data: {
						payer_name: 'Fidelity Brokerage Services LLC',
						box1a_ordinary_dividends: '420.50',
						box1b_qualified_dividends: '310.00'
					}
				}
			],
			onApplyStaged
		});

		await fireEvent.input(screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i), {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [
						{
							kind: '1099-b',
							owner: 'taxpayer',
							boxes: {
								payer: 'Synthetic Broker',
								'1a': '10 sh AAPL',
								'1b': '2024-01-10',
								'1c': '2025-05-10',
								'1d': '1800.00',
								'1e': '1500.00',
								'2': 'long',
								'12': 'true'
							}
						},
						{
							kind: '1099-b',
							owner: 'taxpayer',
							boxes: {
								payer: 'Synthetic Broker',
								'1a': '20 sh MSFT',
								'1b': '2025-01-05',
								'1c': '2025-06-05',
								'1d': '8000.00',
								'1e': '7000.00',
								'2': 'short',
								'12': 'true'
							}
						},
						{
							kind: '1099-div',
							owner: 'taxpayer',
							boxes: {
								payer: 'Fidelity',
								'1a': '420.50',
								'1b': '310.00'
							}
						}
					],
					facts: {}
				})
			}
		});

		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));
		const dupBanner = await screen.findByTestId('ai-draft-duplicate-banner');
		expect(dupBanner.textContent?.replace(/\s+/g, ' ')).toContain(
			'1 exact duplicate form skipped automatically'
		);
		expect(document.querySelectorAll('.draft-doc-card')).toHaveLength(2);
		expect(document.querySelectorAll('.multi-1099b-table tbody tr')).toHaveLength(2);

		await fireEvent.click(screen.getByRole('button', { name: 'Save' }));
		await waitFor(() => expect(onApplyStaged).toHaveBeenCalledTimes(1));
		expect(onApplyStaged.mock.calls[0][0].documents.map((d) => d.kind)).toEqual(['1099-b']);
	});
});
