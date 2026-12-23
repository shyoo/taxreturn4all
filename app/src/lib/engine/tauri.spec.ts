import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { TauriEngine, toBoxes } from './tauri';
import type { BlankCacheEntry, ReturnHandle, Summary, Delta, StateMeta, StateFormMeta } from './types';
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const ipc = vi.mocked(invoke);
const engine = new TauriEngine();
beforeEach(() => ipc.mockReset());
describe('Tauri IPC contract', () => {
    it('preserves structured handles, decimal money, and snake_case arguments', async () => {
        const handle: ReturnHandle = { id: 'return-2025', tax_year: 2025, states: ['ca'] };
        ipc.mockResolvedValueOnce(handle);
        expect(await engine.newReturn({ tax_year: 2025, states: ['ca'] })).toEqual(handle);
        expect(ipc).toHaveBeenLastCalledWith('new_return', { tax_year: 2025, states: ['ca'] });
        const summary: Summary = { jurisdictions: [{ id: 'ca', label: 'California', total_tax: '523.00', agi: '40000.00', refund_or_owed: '+1477.00' }] };
        ipc.mockResolvedValueOnce(summary);
        expect(await engine.getSummary()).toEqual(summary);
        const delta: Delta = { changed: [{ id: 'us.f1040.l1a', value: '40000.00' }], summary, diagnostics_changed: true };
        ipc.mockResolvedValueOnce(delta);
        expect(await engine.addDocument({ kind: 'w2', owner: 'spouse', data: { '1': '40000.00' } })).toEqual(delta);
        expect(ipc).toHaveBeenLastCalledWith('add_document', { kind: 'w2', owner: 'spouse', data: { '1': '40000.00' } });
        ipc.mockResolvedValueOnce(delta);
        await engine.removeDocument({ doc_id: 'doc-0' });
        expect(ipc).toHaveBeenLastCalledWith('remove_document', { doc_id: 'doc-0' });
    });
    it('passes encryption options and propagates structured errors', async () => {
        ipc.mockResolvedValueOnce({});
        await engine.saveReturn({ path: 'synthetic.t4a', passphrase: 'synthetic' });
        expect(ipc).toHaveBeenLastCalledWith('save_return', { path: 'synthetic.t4a', passphrase: 'synthetic' });
        const error = { code: 'crypto', message: 'Cannot decrypt return' };
        ipc.mockRejectedValueOnce(error);
        await expect(engine.openReturn({ path: 'synthetic.t4a', passphrase: 'wrong' })).rejects.toEqual(error);
    });
    it('roundtrips editable document boxes without competing aliases', async () => {
        ipc.mockResolvedValueOnce([{ id: 'doc-0', kind: 'w2', owner: 'taxpayer', data: { '1': '40000.00', '17': '2000.00' } }]);
        const [doc] = await engine.getDocuments();
        doc.data.wages_tips = '41000.00';
        await engine.updateDocument(doc);
        expect(ipc).toHaveBeenLastCalledWith('update_document', { doc_id: 'doc-0', data: { '1': '41000.00', '17': '2000.00' }, owner: 'taxpayer' });
        expect(toBoxes({ box1_interest: '123.45' })).toEqual({ '1': '123.45' });
    });
    it('maps 1099-G unemployment and withholding to boxes 1 and 4 only for that kind', async () => {
        ipc.mockResolvedValueOnce([
            { id: 'doc-0', kind: 'w2', owner: 'taxpayer', data: { '1': '7300.00', '4': '200.00' } },
            { id: 'doc-1', kind: '1099-g', owner: 'taxpayer', data: { '1': '8502.00', '4': '920.00' } }
        ]);
        const [w2, g] = await engine.getDocuments();
        expect(w2.data).toEqual({ wages_tips: '7300.00', ss_tax: '200.00' });
        expect(g.data).toEqual({ box1_unemployment: '8502.00', box4_withholding: '920.00' });
        await engine.updateDocument(g);
        expect(ipc).toHaveBeenLastCalledWith('update_document', { doc_id: 'doc-1', data: { '1': '8502.00', '4': '920.00' }, owner: 'taxpayer' });
    });
    it('roundtrips 1099-R, SSA-1099, and extended W-2/1099-INT/DIV/NEC boxes', async () => {
        ipc.mockResolvedValueOnce([
            {
                id: 'doc-0',
                kind: '1099-r',
                owner: 'taxpayer',
                data: {
                    payer: 'Fidelity',
                    '1': '15000.00',
                    '2a': '15000.00',
                    '4': '1500.00',
                    '7': '7',
                    '7.ira_sep_simple': 'true',
                    is_conversion: 'true'
                }
            },
            {
                id: 'doc-1',
                kind: 'ssa-1099',
                owner: 'taxpayer',
                data: { '5': '22000.00', '6': '1200.00' }
            }
        ]);
        const [r, ssa] = await engine.getDocuments();
        expect(r.data).toEqual({
            payer_name: 'Fidelity',
            box1_gross: '15000.00',
            box2a_taxable: '15000.00',
            box4_withholding: '1500.00',
            box7_code: '7',
            box7_ira_sep_simple: 'true',
            is_conversion: 'true'
        });
        expect(ssa.data).toEqual({ box5_net_benefits: '22000.00', box6_withholding: '1200.00' });
        r.owner = 'spouse';
        await engine.updateDocument(r);
        expect(ipc).toHaveBeenLastCalledWith('update_document', {
            doc_id: 'doc-0',
            data: {
                payer: 'Fidelity',
                '1': '15000.00',
                '2a': '15000.00',
                '4': '1500.00',
                '7': '7',
                '7.ira_sep_simple': 'true',
                is_conversion: 'true'
            },
            owner: 'spouse'
        });
    });
    it('roundtrips 1099-B and deduction forms (1098, 1098-E, 1098-T, 1099-SA, 5498-SA)', async () => {
        ipc.mockResolvedValueOnce([
            {
                id: 'doc-b',
                kind: '1099-b',
                owner: 'taxpayer',
                data: {
                    payer: 'Vanguard',
                    entry_mode: 'individual',
                    '1a': '100 sh VTI',
                    '1b': '2024-03-15',
                    '1c': '2025-08-20',
                    '1d': '12000.00',
                    correct_basis: '9000.00',
                    '2': 'short',
                    '5': 'true',
                    '12': 'false',
                    records_complete: 'true',
                    wash_sale_reviewed: 'true'
                }
            },
            {
                id: 'doc-1098',
                kind: '1098',
                owner: 'taxpayer',
                data: { payer: 'First Bank', '1': '14500.00', '2': '320000.00' }
            }
        ]);
        const [b, m] = await engine.getDocuments();
        expect(b.title).toBe('1099-B: Vanguard');
        expect(b.data).toEqual({
            payer_name: 'Vanguard',
            entry_mode: 'individual',
            box1a_description: '100 sh VTI',
            box1b_date_acquired: '2024-03-15',
            box1c_date_sold: '2025-08-20',
            box1d_proceeds: '12000.00',
            correct_basis: '9000.00',
            box2_term: 'short',
            box5_noncovered: 'true',
            box12_basis_reported: 'false',
            records_complete: 'true',
            wash_sale_reviewed: 'true'
        });
        expect(m.title).toBe('1098: First Bank');
        expect(m.data).toEqual({
            payer_name: 'First Bank',
            box1_mortgage_interest: '14500.00',
            box2_mortgage_principal: '320000.00'
        });
        await engine.updateDocument(b);
        expect(ipc).toHaveBeenLastCalledWith('update_document', {
            doc_id: 'doc-b',
            data: {
                payer: 'Vanguard',
                entry_mode: 'individual',
                '1a': '100 sh VTI',
                '1b': '2024-03-15',
                '1c': '2025-08-20',
                '1d': '12000.00',
                correct_basis: '9000.00',
                '2': 'short',
                '5': 'true',
                '12': 'false',
                records_complete: 'true',
                wash_sale_reviewed: 'true'
            },
            owner: 'taxpayer'
        });
        await engine.updateDocument(m);
        expect(ipc).toHaveBeenLastCalledWith('update_document', {
            doc_id: 'doc-1098',
            data: { payer: 'First Bank', '1': '14500.00', '2': '320000.00' },
            owner: 'taxpayer'
        });
    });
    it('preserves null form values, explanations, interview values and diagnostics', async () => {
        const form = { form: 'us.sch1', title: 'Schedule 1', lines: [{ id: 'us.sch1.l1', label: 'Taxable refunds', value: null, computed: true }] };
        ipc.mockResolvedValueOnce(form);
        expect(await engine.getForm({ form: 'us.sch1' })).toEqual(form);
        const explanation = { id: 'us.sch1.l1', label: 'Taxable refunds', value: null, formula: 'input', inputs: [], citations: [{ text: 'Form 1040' }] };
        ipc.mockResolvedValueOnce(explanation);
        expect(await engine.explain({ id: explanation.id })).toEqual(explanation);
        const page = { section: 'federal', title: 'Federal', progress: { done: 1, total: 2 }, questions: [{ fact: 'us.taxpayer.dob', kind: 'date', label: 'Birth date', value: { date: '1980-06-15' }, required: true }] };
        ipc.mockResolvedValueOnce(page);
        expect(await engine.getInterview()).toEqual(page);
        const diagnostics = [{ severity: 'unsupported', message: 'Unsupported input', ids: ['us.schf.l34'] }];
        ipc.mockResolvedValueOnce(diagnostics);
        expect(await engine.getDiagnostics()).toEqual(diagnostics);
        ipc.mockResolvedValueOnce({ pages: 3, forms: ['us.f1040'] });
        expect(await engine.exportPdf({ path: 'synthetic.pdf' })).toEqual({ pages: 3, forms: ['us.f1040'] });
    });
    it('adds and removes repeatable group entries by concrete group path', async () => {
        const delta: Delta = { changed: [], summary: { jurisdictions: [] }, diagnostics_changed: false };
        ipc.mockResolvedValueOnce({ group: 'us.schc.1.vehicle', index: 0, delta });
        expect(await engine.addGroupInstance({ group: 'us.schc.1.vehicle' })).toEqual({ group: 'us.schc.1.vehicle', index: 0, delta });
        expect(ipc).toHaveBeenLastCalledWith('add_group_instance', { group: 'us.schc.1.vehicle' });
        ipc.mockResolvedValueOnce({ group: 'us.edu.student', index: 1, delta });
        await engine.removeGroupInstance({ group: 'us.edu.student', index: 1 });
        expect(ipc).toHaveBeenLastCalledWith('remove_group_instance', { group: 'us.edu.student', index: 1 });
        const error = { code: 'invalid_group', message: 'us.schc supports at most 5 business entries' };
        ipc.mockRejectedValueOnce(error);
        await expect(engine.addGroupInstance({ group: 'us.schc' })).rejects.toEqual(error);
    });
    it('discovers available jurisdictions and active forms via IPC', async () => {
        const metas: StateMeta[] = [
            {
                code: 'ca',
                display_name: 'California',
                tax_year: 2025,
                regime: 'progressive',
                primary_form: 'ca.f540',
                supported_residencies: ['full_year_resident', 'part_year_resident', 'nonresident'],
                forms: [{ id: 'ca.f540', label: 'Form 540 — California Resident Income Tax Return' }]
            },
            {
                code: 'tx',
                display_name: 'Texas',
                tax_year: 2025,
                regime: 'no_income_tax',
                primary_form: '',
                supported_residencies: ['full_year_resident', 'part_year_resident', 'nonresident'],
                forms: []
            }
        ];
        ipc.mockResolvedValueOnce(metas);
        expect(await engine.listJurisdictions({ tax_year: 2025 })).toEqual(metas);
        expect(ipc).toHaveBeenLastCalledWith('list_jurisdictions', { tax_year: 2025 });

        ipc.mockResolvedValueOnce(metas);
        expect(await engine.listJurisdictions()).toEqual(metas);
        expect(ipc).toHaveBeenLastCalledWith('list_jurisdictions', { tax_year: undefined });

        const forms: StateFormMeta[] = [
            { id: 'us.f1040', label: 'Form 1040 — U.S. Individual Income Tax Return' },
            { id: 'ca.f540', label: 'Form 540 — California Resident Income Tax Return' }
        ];
        ipc.mockResolvedValueOnce(forms);
        expect(await engine.listForms()).toEqual(forms);
        expect(ipc).toHaveBeenLastCalledWith('list_forms', {});
    });

    it('invokes bytes-based mobile IPC and BYOA agent commands cleanly', async () => {
        ipc.mockResolvedValueOnce('VDRB');
        expect(await engine.saveReturnBytes({})).toBe('VDRB');
        expect(ipc).toHaveBeenLastCalledWith('save_return_bytes', { passphrase: undefined });

        const handle: ReturnHandle = { id: 'return-2025', tax_year: 2025, states: [] };
        ipc.mockResolvedValueOnce(handle);
        expect(await engine.openReturnBytes({ bytes_base64: 'VDRB' })).toEqual(handle);
        expect(ipc).toHaveBeenLastCalledWith('open_return_bytes', { bytes_base64: 'VDRB', passphrase: undefined });

        ipc.mockResolvedValueOnce({ bytes_base64: 'JVBERg==', pages: 2, forms: ['f1040'] });
        expect(await engine.exportPdfBytes()).toEqual({ bytes_base64: 'JVBERg==', pages: 2, forms: ['f1040'] });
        expect(ipc).toHaveBeenLastCalledWith('export_pdf_bytes', {});

        const pubSettings = {
            provider_id: 'openai',
            model: 'gpt-4.1',
            has_api_key: true,
            ready: true,
            mcp_enabled: false,
            pseudonymize_pii: true
        };
        ipc.mockResolvedValueOnce(pubSettings);
        expect(await engine.saveAgentSettings({ provider_id: 'openai', api_key: 'secret-test' })).toEqual(pubSettings);
        expect(ipc).toHaveBeenLastCalledWith('save_agent_settings', {
            update: { provider_id: 'openai', api_key: 'secret-test' }
        });
    });

    it('lists and downloads state form blanks via Tauri IPC', async () => {
        const blanks: BlankCacheEntry[] = [
            {
                source_id: 'ildor.il1040.2025',
                jurisdiction: 'il',
                form: 'il1040',
                filename: 'ildor.il1040.2025.pdf',
                sha256: '7af662f99b31f6aa0d00df5ae93c2a50c4c15e01a0c1dcf5f722fc0bde0799cd',
                url: 'https://tax.illinois.gov/content/dam/soi/en/web/tax/forms/incometax/documents/currentyear/individual/il-1040.pdf',
                cached: false,
                verified: false
            }
        ];
        ipc.mockResolvedValueOnce(blanks);
        expect(await engine.listStateFormBlanks({ jurisdiction: 'il' })).toEqual(blanks);
        expect(ipc).toHaveBeenLastCalledWith('list_state_form_blanks', { jurisdiction: 'il' });

        const verified: BlankCacheEntry = { ...blanks[0], cached: true, verified: true };
        ipc.mockResolvedValueOnce(verified);
        expect(await engine.downloadStateFormBlank({ source_id: 'ildor.il1040.2025' })).toEqual(verified);
        expect(ipc).toHaveBeenLastCalledWith('download_state_form_blank', { source_id: 'ildor.il1040.2025' });
    });

    it('invokes close-guard dirty state and confirm close commands', async () => {
        ipc.mockResolvedValueOnce({});
        await engine.setUnsavedChanges(true);
        expect(ipc).toHaveBeenLastCalledWith('set_unsaved_changes', { dirty: true });

        ipc.mockResolvedValueOnce({});
        await engine.setUnsavedChanges(false);
        expect(ipc).toHaveBeenLastCalledWith('set_unsaved_changes', { dirty: false });

        ipc.mockResolvedValueOnce({});
        await engine.confirmCloseWindow();
        expect(ipc).toHaveBeenLastCalledWith('confirm_close_window', {});
    });

    it('forwards resume metadata on saveReturn and saveReturnBytes when provided', async () => {
        const resume = {
            screen: 'interview',
            interview_section: 'federal',
            guided_stage: 'personal',
            personal_step: 2
        };
        ipc.mockResolvedValueOnce({});
        await engine.saveReturn({ path: 'synthetic.t4a', passphrase: 'pw', resume });
        expect(ipc).toHaveBeenLastCalledWith('save_return', {
            path: 'synthetic.t4a',
            passphrase: 'pw',
            resume
        });

        ipc.mockResolvedValueOnce('AQID');
        expect(await engine.saveReturnBytes({ passphrase: 'pw', resume })).toBe('AQID');
        expect(ipc).toHaveBeenLastCalledWith('save_return_bytes', { passphrase: 'pw', resume });
    });

    it('roundtrips extended W-2 boxes (7, 8, 11, 12a-12d, 13, 14, 18-20) and omits blank values', async () => {
        ipc.mockResolvedValueOnce([
            {
                id: 'doc-0',
                kind: 'w2',
                owner: 'taxpayer',
                data: {
                    '1': '95000.00',
                    '7': '250.00',
                    '8': '0.00',
                    '11': '1200.00',
                    '12a.code': 'C',
                    '12a.amount': '180.00',
                    '12b.code': 'D',
                    '12b.amount': '23500.00',
                    '12c.code': 'DD',
                    '12c.amount': '14200.00',
                    '12d.code': 'W',
                    '12d.amount': '4300.00',
                    '12.4.code': 'TP',
                    '12.4.amount': '4000.00',
                    '12.5.code': 'TT',
                    '12.5.amount': '2500.00',
                    '13.statutory': 'false',
                    '13.retirement': 'true',
                    '13.sick_pay': 'true',
                    '14.0.label': 'VPDI',
                    '14.0.amount': '1120.00',
                    '18': '95000.00',
                    '19': '950.00',
                    '20': 'NYC'
                }
            }
        ]);
        const [w2] = await engine.getDocuments();
        expect(w2.data).toEqual({
            wages_tips: '95000.00',
            box7_ss_tips: '250.00',
            box8_allocated_tips: '0.00',
            box11_nonqualified_plans: '1200.00',
            box12a_code: 'C',
            box12a_amount: '180.00',
            box12b_code: 'D',
            box12b_amount: '23500.00',
            box12c_code: 'DD',
            box12c_amount: '14200.00',
            box12d_code: 'W',
            box12d_amount: '4300.00',
            '12.4.code': 'TP',
            '12.4.amount': '4000.00',
            '12.5.code': 'TT',
            '12.5.amount': '2500.00',
            box13_statutory: 'false',
            box13_retirement: 'true',
            box13_sick_pay: 'true',
            '14.0.label': 'VPDI',
            '14.0.amount': '1120.00',
            local_wages: '95000.00',
            local_withholding: '950.00',
            locality: 'NYC'
        });

        w2.data.box8_allocated_tips = '   ';
        w2.data.employer_ein = '  ';
        w2.data['14.1.label'] = '';
        ipc.mockResolvedValueOnce({ changed: [], summary: { jurisdictions: [] }, diagnostics_changed: false });
        await engine.updateDocument(w2);
        expect(ipc).toHaveBeenLastCalledWith('update_document', {
            doc_id: 'doc-0',
            data: {
                '1': '95000.00',
                '7': '250.00',
                '11': '1200.00',
                '12a.code': 'C',
                '12a.amount': '180.00',
                '12b.code': 'D',
                '12b.amount': '23500.00',
                '12c.code': 'DD',
                '12c.amount': '14200.00',
                '12d.code': 'W',
                '12d.amount': '4300.00',
                '12.4.code': 'TP',
                '12.4.amount': '4000.00',
                '12.5.code': 'TT',
                '12.5.amount': '2500.00',
                '13.statutory': 'false',
                '13.retirement': 'true',
                '13.sick_pay': 'true',
                '14.0.label': 'VPDI',
                '14.0.amount': '1120.00',
                '18': '95000.00',
                '19': '950.00',
                '20': 'NYC'
            },
            owner: 'taxpayer'
        });
    });

    it('invokes auto-save settings and version history commands cleanly', async () => {
        ipc.mockResolvedValueOnce({ enabled: true, interval_secs: 15, max_age_days: 14, max_snapshots: 50 });
        const settings = await engine.getAutoSaveSettings();
        expect(settings.max_age_days).toBe(14);
        expect(ipc).toHaveBeenLastCalledWith('get_autosave_settings', {});

        ipc.mockResolvedValueOnce({
            settings: { enabled: true, interval_secs: 30, max_age_days: 14, max_snapshots: 25 },
            pruned_count: 1
        });
        const updated = await engine.saveAutoSaveSettings({ interval_secs: 30, max_snapshots: 25 });
        expect(updated.pruned_count).toBe(1);
        expect(ipc).toHaveBeenLastCalledWith('save_autosave_settings', {
            update: { interval_secs: 30, max_snapshots: 25 }
        });

        const resume = { screen: 'interview', interview_section: 'federal', guided_stage: 'personal', personal_step: 1 };
        ipc.mockResolvedValueOnce({ saved_to_file: true, history_saved: true, snapshot: null, pruned_count: 0, autosaved_at_ms: 1234 });
        await engine.autosaveReturn({ path: 'ret.t4a', passphrase: 'sec', resume, force: true });
        expect(ipc).toHaveBeenLastCalledWith('autosave_return', {
            path: 'ret.t4a',
            passphrase: 'sec',
            resume,
            force: true
        });

        ipc.mockResolvedValueOnce([]);
        expect(await engine.listHistorySnapshots()).toEqual([]);
        expect(ipc).toHaveBeenLastCalledWith('list_history_snapshots', {});

        ipc.mockResolvedValueOnce({ handle: { id: 'r1', tax_year: 2025, states: [] }, snapshot: { id: 's1' } });
        await engine.restoreHistorySnapshot({ id: 's1', passphrase: 'sec' });
        expect(ipc).toHaveBeenLastCalledWith('restore_history_snapshot', { id: 's1', passphrase: 'sec' });

        ipc.mockResolvedValueOnce({ deleted: true });
        await engine.deleteHistorySnapshot({ id: 's1' });
        expect(ipc).toHaveBeenLastCalledWith('delete_history_snapshot', { id: 's1' });

        ipc.mockResolvedValueOnce({ deleted_count: 2 });
        await engine.clearHistorySnapshots();
        expect(ipc).toHaveBeenLastCalledWith('clear_history_snapshots', {});
    });

    it('roundtrips extended Form 1099-DIV boxes (2b, 2c, 2d, 5, 8, 12, 13, state) and omits blank values', async () => {
        ipc.mockResolvedValueOnce([
            {
                id: 'doc-div-0',
                kind: '1099-div',
                owner: 'taxpayer',
                data: {
                    payer: 'Synthetic Brokerage LLC',
                    '1a': '6420.50',
                    '1b': '4810.25',
                    '2a': '500.00',
                    '2b': '50.00',
                    '2c': '0.00',
                    '2d': '25.00',
                    '4': '0.00',
                    '5': '215.40',
                    '7': '18.50',
                    '8': 'Various',
                    '12': '100.00',
                    '13': '10.00',
                    '14': 'CA',
                    '16': '35.00'
                }
            }
        ]);

        const [div] = await engine.getDocuments();
        expect(div.data).toEqual({
            payer_name: 'Synthetic Brokerage LLC',
            box1a_ordinary_dividends: '6420.50',
            box1b_qualified_dividends: '4810.25',
            box2a_cap_gain_dist: '500.00',
            box2b_unrecap_1250: '50.00',
            box2c_section_1202: '0.00',
            box2d_collectibles: '25.00',
            box4_withholding: '0.00',
            box5_section_199a: '215.40',
            box7_foreign_tax: '18.50',
            box8_foreign_country: 'Various',
            box12_exempt_interest_div: '100.00',
            box13_private_activity_div: '10.00',
            box14_div_state: 'CA',
            box16_div_state_withholding: '35.00'
        });

        delete div.data.box2c_section_1202;
        ipc.mockResolvedValueOnce({ changed: [], summary: { jurisdictions: [] }, diagnostics_changed: false });
        await engine.updateDocument(div);
        expect(ipc).toHaveBeenLastCalledWith('update_document', {
            doc_id: 'doc-div-0',
            data: {
                payer: 'Synthetic Brokerage LLC',
                '1a': '6420.50',
                '1b': '4810.25',
                '2a': '500.00',
                '2b': '50.00',
                '2d': '25.00',
                '4': '0.00',
                '5': '215.40',
                '7': '18.50',
                '8': 'Various',
                '12': '100.00',
                '13': '10.00',
                '14': 'CA',
                '16': '35.00'
            },
            owner: 'taxpayer'
        });
    });
    it('roundtrips 1099-DIV and 1099-INT foreign tax creditability fields', async () => {
        ipc.mockResolvedValueOnce([
            {
                id: 'doc-div-ft',
                kind: '1099-div',
                owner: 'taxpayer',
                data: {
                    payer: 'Synthetic Brokerage LLC',
                    '1a': '2500.00',
                    '7': '24.50',
                    'foreign_tax.is_eligible': 'true',
                    'foreign_tax.refundable_excess': '0.00',
                    'foreign_tax.related_payment_tax': '0.00'
                }
            },
            {
                id: 'doc-int-ft',
                kind: '1099-int',
                owner: 'taxpayer',
                data: {
                    payer: 'Synthetic Bank',
                    '1': '400.00',
                    '6': '12.00',
                    '7': 'Various',
                    'foreign_tax.is_eligible': 'true',
                    'foreign_tax.refundable_excess': '1.50',
                    'foreign_tax.related_payment_tax': '0.00'
                }
            }
        ]);

        const [div, intDoc] = await engine.getDocuments();
        expect(div.data).toEqual({
            payer_name: 'Synthetic Brokerage LLC',
            box1a_ordinary_dividends: '2500.00',
            box7_foreign_tax: '24.50',
            foreign_tax_eligible: 'true',
            foreign_tax_refundable_excess: '0.00',
            foreign_tax_related_payment: '0.00'
        });
        expect(intDoc.data).toEqual({
            payer_name: 'Synthetic Bank',
            box1_interest: '400.00',
            box6_int_foreign_tax: '12.00',
            box7_int_foreign_country: 'Various',
            foreign_tax_eligible: 'true',
            foreign_tax_refundable_excess: '1.50',
            foreign_tax_related_payment: '0.00'
        });

        ipc.mockResolvedValueOnce({ changed: [], summary: { jurisdictions: [] }, diagnostics_changed: true });
        await engine.updateDocument(div);
        expect(ipc).toHaveBeenLastCalledWith('update_document', {
            doc_id: 'doc-div-ft',
            data: {
                payer: 'Synthetic Brokerage LLC',
                '1a': '2500.00',
                '7': '24.50',
                'foreign_tax.is_eligible': 'true',
                'foreign_tax.refundable_excess': '0.00',
                'foreign_tax.related_payment_tax': '0.00'
            },
            owner: 'taxpayer'
        });

        ipc.mockResolvedValueOnce({ changed: [], summary: { jurisdictions: [] }, diagnostics_changed: true });
        await engine.updateDocument(intDoc);
        expect(ipc).toHaveBeenLastCalledWith('update_document', {
            doc_id: 'doc-int-ft',
            data: {
                payer: 'Synthetic Bank',
                '1': '400.00',
                '6': '12.00',
                '7': 'Various',
                'foreign_tax.is_eligible': 'true',
                'foreign_tax.refundable_excess': '1.50',
                'foreign_tax.related_payment_tax': '0.00'
            },
            owner: 'taxpayer'
        });
    });

    it('invokes get_default_save_dir to resolve default save directory', async () => {
        ipc.mockResolvedValueOnce('C:\\Users\\Synthetic\\Documents\\Tax Return 4 All');
        expect(await engine.getDefaultSaveDir()).toBe(
            'C:\\Users\\Synthetic\\Documents\\Tax Return 4 All'
        );
        expect(ipc).toHaveBeenLastCalledWith('get_default_save_dir', {});
    });
});
