import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, rm, readFile, writeFile, cp, mkdir, rename } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createHash } from 'node:crypto';
import { chromium, expect, type Page } from '@playwright/test';

function buildSyntheticW2Pdf(): Buffer {
 const lines = [
  [50, 750, 'Form W-2 Wage and Tax Statement 2025'],
  [50, 720, "a Employee's social security number"],
  [50, 704, '900-00-0000'], // pii-ok: synthetic test SSN
  [50, 664, 'Synthetic Acme Corp 94105'],
  [300, 680, '1 Wages, tips, other compensation'],
  [305, 662, '$92,500.00'],
  [470, 680, '2 Federal income tax withheld'],
  [475, 662, '$14,250.50'],
  [50, 470, '15 State'],
  [120, 470, 'CA'],
  [200, 470, '16 State wages, tips, etc.'],
  [360, 470, '92,500.00'],
  [50, 445, '17 State income tax'],
  [200, 445, '$4,100.00'],
 ] as const;
 const ops = lines
  .map(([x, y, txt]) => `BT /F1 10 Tf 1 0 0 1 ${x} ${y} Tm (${txt.replace(/([()\\])/g, '\\$1')}) Tj ET`)
  .join('\n');
 const header = '%PDF-1.4\n';
 const objs = [
  '1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n',
  '2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n',
  '3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n',
  '4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n',
  `5 0 obj\n<< /Length ${Buffer.byteLength(ops, 'latin1')} >>\nstream\n${ops}\nendstream\nendobj\n`,
 ];
 const chunks: string[] = [header];
 const offsets: number[] = [];
 let pos = Buffer.byteLength(header, 'latin1');
 for (const obj of objs) {
  offsets.push(pos);
  chunks.push(obj);
  pos += Buffer.byteLength(obj, 'latin1');
 }
 const xrefOffset = pos;
 const xref = [
  `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n`,
  ...offsets.map(o => `${String(o).padStart(10, '0')} 00000 n \n`),
  `trailer\n<< /Size ${objs.length + 1} /Root 1 0 R >>\nstartxref\n${xrefOffset}\n%%EOF\n`,
 ].join('');
 chunks.push(xref);
 return Buffer.from(chunks.join(''), 'latin1');
}

async function nativeDialog(pid: number, action: 'select' | 'cancel', path = '') {
 const child = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File',
  resolve('scripts/native_dialog.ps1'), '-AppProcessId', String(pid), '-Action', action,
  ...(path ? ['-FilePath', path] : [])], { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
 let output = '';
 child.stdout.on('data', chunk => { output += chunk; });
 child.stderr.on('data', chunk => { output += chunk; });
 const [code] = await once(child, 'exit');
 if (code !== 0) throw new Error(`Native dialog automation failed: ${output}`);
 console.log(output.trim());
}
async function sendWindowClose(pid: number) {
 const script = `
  $ErrorActionPreference = 'Stop'
  Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class WinCloseHelper {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc callback, IntPtr data);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int count);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam);
    public static IntPtr FindMain(uint targetPid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hwnd, _) => {
            uint wp; GetWindowThreadProcessId(hwnd, out wp);
            if (wp == targetPid && IsWindowVisible(hwnd)) {
                var sb = new StringBuilder(256);
                GetWindowText(hwnd, sb, sb.Capacity);
                if (sb.ToString().Contains("Tax Return 4 All")) { found = hwnd; return false; }
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
'@
  $hwnd = [WinCloseHelper]::FindMain(${pid})
  if ($hwnd -eq [IntPtr]::Zero) { throw "No visible Tax Return 4 All main window for PID ${pid}" }
  if (-not [WinCloseHelper]::PostMessage($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)) {
      throw "PostMessage(WM_CLOSE) failed for PID ${pid}"
  }
 `;
 const child = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', script], {
  windowsHide: true, stdio: ['ignore', 'pipe', 'pipe']
 });
 let output = '';
 child.stdout.on('data', chunk => { output += chunk; });
 child.stderr.on('data', chunk => { output += chunk; });
 const [code] = await once(child, 'exit');
 if (code !== 0) throw new Error(`WM_CLOSE helper failed: ${output}`);
}
const group = (page: Page, id: string) => page.locator(`[id="group-${id}"]`);
const input = (page: Page, id: string) => page.locator(`[id="input-${id}"]`);
async function answer(page: Page, id: string, value: string) {
 await input(page, id).focus(); await input(page, id).fill(value); await input(page, id).blur();
 await expect(page.locator('.questions-list')).toBeEnabled();
}
async function openStage(page: Page, name: string) {
 await page.locator('.interview-sidebar').getByRole('button', { name, exact: true }).click();
}
async function openTopic(page: Page, topicTitle: string) {
 const back = page.getByRole('button', { name: '← Back to topics', exact: true });
 if (await back.isVisible()) {
  if (await page.getByRole('heading', { name: topicTitle, exact: true }).isVisible()) return;
  await back.click();
 }
 await page.locator('.topic-card').filter({ hasText: topicTitle }).getByRole('button', { name: /^(?:Start|Review)\s*→$/ }).click();
}
async function invoke(page: Page, command: string, args: Record<string, unknown> = {}) {
 return page.evaluate(async ({ command, args }) => {
  const w = window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<unknown> } };
  try { return await w.__TAURI_INTERNALS__.invoke(command, args); }
  catch (error) { throw new Error(JSON.stringify(error), { cause: error }); }
 }, { command, args });
}
async function main() {
 if (process.platform !== 'win32') throw new Error('Requires Windows and an interactive desktop');
 // npm test:desktop builds this checkout immediately before invoking this script.
 const sourceExe = resolve('src-tauri/target/release/taxreturn4all.exe');
 const testDir = await mkdtemp(join(tmpdir(), 't4a-desktop-val-'));
 const stagedDir = join(testDir, 'application');
 let app: ReturnType<typeof spawn> | undefined;
 let browser: Awaited<ReturnType<typeof chromium.connectOverCDP>> | undefined;
 try {
  await mkdir(stagedDir);
  const exe = join(stagedDir, 'taxreturn4all.exe');
  await cp(sourceExe, exe);
  await cp(resolve('src-tauri/target/release/forms'), join(stagedDir, 'forms'), { recursive: true });
  const sha = (bytes: Buffer) => createHash('sha256').update(bytes).digest('hex');
  const hash = sha(await readFile(sourceExe));
  expect(sha(await readFile(exe))).toBe(hash);
  console.log(`Staged current release: ${exe}\nSHA-256: ${hash}`);
  // A profile-specific DevToolsActivePort must identify the endpoint before connection.
  const profile = join(testDir, 'webview-profile');
  app = spawn(exe, [], { cwd: stagedDir, windowsHide: true, stdio: 'ignore', env: {
   ...process.env, T4A_ROOT: join(testDir, 'absent-root'),
   WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=0',
   WEBVIEW2_USER_DATA_FOLDER: profile
  } });
  await once(app, 'spawn');
  const pid = app.pid!;
  let endpoint = '';
  await expect(async () => {
   if (app!.exitCode !== null) throw new Error(`App exited ${app!.exitCode}`);
   const active = await readFile(join(profile, 'EBWebView', 'DevToolsActivePort'), 'utf8');
   const [actualPort, socket] = active.trim().split(/\r?\n/);
   const port = Number(actualPort);
   expect(port).toBeGreaterThan(0);
   const version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
   expect(new URL(version.webSocketDebuggerUrl).pathname).toBe(socket);
   endpoint = version.webSocketDebuggerUrl;
  }).toPass({ timeout: 35000 });
  browser = await chromium.connectOverCDP(endpoint);
  const context = browser.contexts()[0];
  await expect.poll(() => context.pages().length).toBeGreaterThan(0);
  const page = context.pages()[0]; page.setDefaultTimeout(20000);
  await expect(page).toHaveTitle(/Tax Return 4 All/);
  expect(new URL(page.url()).hostname).toBe('tauri.localhost');
  await expect(page.locator('main.page-container')).toBeVisible();
  await expect(page.locator('aside.app-sidebar')).toBeVisible();
  await expect(page.locator('header.top-bar')).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Main Navigation' }).locator('.nav-tab')).toHaveCount(6);
  await expect(async () => {
   await page.bringToFront();
   await page.locator('#jur-wy').focus();
   await expect(page.locator('#jur-wy')).toBeFocused({ timeout: 1000 });
  }).toPass({ timeout: 10000 });
  await page.keyboard.press('Tab');
  await expect(page.getByRole('button', { name: /Start 2025 Return/ })).toBeFocused();
  await page.keyboard.press('Enter'); await expect(page.locator('#q-us\\.taxpayer\\.dob')).toBeVisible();
  console.log('PASS: staged WebView2, DOM landmarks, Tab/Enter and real new_return dispatch');
  // Blank return must refuse export under eager fixed-point diagnostics, then export cleanly once baseline facts are supplied.
  await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
  const pdf = join(testDir, 'synthetic.pdf');
  await page.locator('#export-path-input').fill(pdf);
  await page.getByRole('button', { name: /Generate Filled Tax Forms/ }).click();
  await expect(page.locator('[role="alert"]')).toContainText('Filing export refused', { timeout: 15000 });
  for (const [id, value] of Object.entries({
   'us.filing_status': 'single',
   'us.taxpayer.marital_status_dec31': 'single',
   'us.taxpayer.dob': '1990-01-01',
   'us.eic.opt_out': 'true',
   'ca.residency': 'full_year_resident',
   'ca.health_coverage.full_year': 'true'
  })) {
   await invoke(page, 'set_fact', { id, value });
  }
  await page.getByRole('button', { name: /Generate Filled Tax Forms/ }).click();
  await expect(page.locator('.export-success')).toBeVisible({ timeout: 45000 });
  expect((await readFile(pdf)).subarray(0, 5).toString()).toBe('%PDF-');
  await rename(join(stagedDir, 'forms'), join(stagedDir, 'forms-unavailable'));
  try {
   await expect(invoke(page, 'export_pdf', { path: join(testDir, 'must-not-export.pdf') }))
    .rejects.toThrow('forms/2025');
  } finally { await rename(join(stagedDir, 'forms-unavailable'), join(stagedDir, 'forms')); }
  console.log('PASS: blank-return export refusal, bundled PDF export, and missing-resource negative control');
  await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
  await openStage(page, 'Deductions & Credits');
  await openTopic(page, 'Education Credits & Students (Form 8863)');
  const students = group(page, 'us.edu.student');
  await students.getByRole('button', { name: 'Add student', exact: true }).focus();
  await page.keyboard.press('Enter');
  await expect(students.getByRole('status')).toHaveText('1 of 5 added');
  await answer(page, 'us.edu.student.0.qee_paid_2025', '2500');
  await students.getByRole('button', { name: 'Add another student', exact: true }).click();
  await answer(page, 'us.edu.student.1.qee_paid_2025', '3500');
  await students.getByRole('button', { name: 'Remove Student 1', exact: true }).click();
  await expect(students.getByRole('status')).toHaveText('1 of 5 added');
  await expect(input(page, 'us.edu.student.0.qee_paid_2025')).toHaveValue('$3,500.00');
  await openStage(page, 'Wages & Income');
  await openTopic(page, 'Self-Employment & Freelance (Schedule C)');
  const businesses = group(page, 'us.schc');
  await businesses.getByRole('button', { name: 'Add business', exact: true }).click();
  await answer(page, 'us.schc.0.gross_receipts', '65000');
  const vehicles = group(page, 'us.schc.0.vehicle');
  await vehicles.getByRole('button', { name: 'Add vehicle', exact: true }).click();
  await answer(page, 'us.schc.0.vehicle.0.parking_tolls', '350');
  await expect(vehicles.getByRole('status')).toHaveText('1 of 1 added');
  console.log('PASS: student removal/renumbering, business and nested vehicle entry');
  const passwordlessSaved = join(testDir, 'passwordless.t4a');
  await page.getByRole('button', { name: 'Save return', exact: true }).click();
  const lockCheckbox = page.getByLabel('Lock this file with a passphrase');
  await expect(lockCheckbox).not.toBeChecked();
  await expect(page.locator('#save-passphrase')).toHaveCount(0);
  const saveButton = page.getByRole('button', { name: 'Choose file and save', exact: true });
  await saveButton.click(); await nativeDialog(pid, 'select', passwordlessSaved);
  await expect(page.locator('.save-panel')).toHaveCount(0);
  const passwordlessBytes = await readFile(passwordlessSaved);
  expect(passwordlessBytes.subarray(0, 10).toString()).toBe('T4A_ENC_02');
  expect(passwordlessBytes[10]).toBe(0x01);
  expect(passwordlessBytes.includes(Buffer.from('us.schc.0.gross_receipts'))).toBe(false);
  await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Start / Open', exact: true }).click();
  await page.getByRole('button', { name: /Start 2025 Return/ }).click();
  await openStage(page, 'Deductions & Credits');
  await openTopic(page, 'Education Credits & Students (Form 8863)');
  await expect(group(page, 'us.edu.student').getByRole('status')).toHaveText('0 of 5 added');
  await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Start / Open', exact: true }).click();
  const openButton = page.getByRole('button', { name: 'Open Return File', exact: true });
  await openButton.click(); await nativeDialog(pid, 'select', passwordlessSaved);
  await expect(page.getByRole('dialog', { name: 'Unlock encrypted return' })).toHaveCount(0);
  await openStage(page, 'Deductions & Credits');
  await openTopic(page, 'Education Credits & Students (Form 8863)');
  await expect(input(page, 'us.edu.student.0.qee_paid_2025')).toHaveValue('$3,500.00');
  await openStage(page, 'Wages & Income');
  await openTopic(page, 'Self-Employment & Freelance (Schedule C)');
  await expect(input(page, 'us.schc.0.gross_receipts')).toHaveValue('$65,000.00');
  await expect(input(page, 'us.schc.0.vehicle.0.parking_tolls')).toHaveValue('$350.00');
  console.log('PASS: passwordless T4A_ENC_02 mode 0x01 native save/open without passphrase');

  const saved = join(testDir, 'synthetic.t4a');
  const passphrase = 'SyntheticDesktopPassphraseTY2025!#';
  await page.getByRole('button', { name: 'Save options', exact: true }).click();
  await page.getByRole('menuitem', { name: /Save as…/ }).click();
  await lockCheckbox.check();
  await page.locator('#save-passphrase').fill(passphrase);
  await page.locator('#save-passphrase-confirm').fill(passphrase);
  await saveButton.click(); await nativeDialog(pid, 'cancel');
  await expect(saveButton).toBeEnabled({ timeout: 20000 });
  await expect(lockCheckbox).toBeChecked();
  await expect(page.locator('#save-passphrase')).toHaveValue(passphrase);
  await expect(page.locator('#save-passphrase-confirm')).toHaveValue(passphrase);
  await saveButton.click(); await nativeDialog(pid, 'select', saved);
  await expect(page.locator('.save-panel')).toHaveCount(0);
  const bytes = await readFile(saved);
  expect(bytes.subarray(0, 10).toString()).toBe('T4A_ENC_02');
  expect(bytes[10]).toBe(0x02);
  expect(bytes.includes(Buffer.from('us.schc.0.gross_receipts'))).toBe(false);
  await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Start / Open', exact: true }).click();
  await expect(page.locator('#file-path-input')).toHaveValue('');
  await openButton.click(); await nativeDialog(pid, 'cancel');
  await expect(openButton).toBeEnabled();
  await openButton.click(); await nativeDialog(pid, 'select', saved);
  const unlockDialog = page.getByRole('dialog', { name: 'Unlock encrypted return' });
  await expect(unlockDialog).toBeVisible();
  await unlockDialog.locator('#unlock-passphrase').fill('wrong-synthetic-passphrase');
  await unlockDialog.getByRole('button', { name: 'Unlock and open', exact: true }).click();
  await expect(unlockDialog.locator('.unlock-error[role="alert"]')).toContainText('invalid passphrase or corrupted data');
  await unlockDialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(unlockDialog).toHaveCount(0);
  // Replace the in-memory return so success cannot be explained by retained state.
  await page.getByRole('button', { name: /Start 2025 Return/ }).click();
  await openStage(page, 'Deductions & Credits');
  await openTopic(page, 'Education Credits & Students (Form 8863)');
  await expect(group(page, 'us.edu.student').getByRole('status')).toHaveText('0 of 5 added');
  await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Start / Open', exact: true }).click();
  await page.locator('#file-path-input').fill('');
  await openButton.click(); await nativeDialog(pid, 'select', saved);
  await expect(unlockDialog).toBeVisible();
  await unlockDialog.locator('#unlock-passphrase').fill(passphrase);
  await unlockDialog.getByRole('button', { name: 'Unlock and open', exact: true }).click();
  await expect(unlockDialog).toHaveCount(0);
  await openStage(page, 'Deductions & Credits');
  await openTopic(page, 'Education Credits & Students (Form 8863)');
  await expect(input(page, 'us.edu.student.0.qee_paid_2025')).toHaveValue('$3,500.00');
  await openStage(page, 'Wages & Income');
  await openTopic(page, 'Self-Employment & Freelance (Schedule C)');
  await expect(input(page, 'us.schc.0.gross_receipts')).toHaveValue('$65,000.00');
  await expect(input(page, 'us.schc.0.vehicle.0.parking_tolls')).toHaveValue('$350.00');
  console.log('PASS: native save/open selection and cancellation, encrypted file, wrong-passphrase rejection and restored inputs');
  await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Start / Open', exact: true }).click();
  await page.getByLabel('Tax Year').selectOption('2026');
  await expect(page.getByLabel(/Illinois Form IL-1040/)).toBeVisible();
  const ca2026 = page.getByLabel('California Form 540 (Full-year resident)');
  if (await ca2026.isChecked()) await ca2026.uncheck();
  await page.getByLabel(/Illinois Form IL-1040/).check();
  await page.getByRole('button', { name: 'Start 2026 Return →' }).click();
  await expect(page.locator('.brand-year')).toContainText('TY2026');
  for (const [id, value] of Object.entries({
   'us.filing_status': 'single',
   'us.taxpayer.marital_status_dec31': 'never_married',
   'us.taxpayer.dob': { date: '1988-05-14' },
   'us.taxpayer.is_blind': false,
   'us.taxpayer.can_be_claimed_as_dependent': false,
   'us.taxpayer.ssn_valid_for_employment': true,
   'il.residency': 'full_year_resident',
  })) {
   await invoke(page, 'set_fact', { id, value });
  }
  await invoke(page, 'add_document', {
   kind: 'w2', owner: 'taxpayer',
   data: { '1': '60000.00', '15': 'IL', '16': '60000.00', '17': '2000.00' },
  });
  const summary2026 = await invoke(page, 'get_summary') as { jurisdictions: Array<{ id: string; total_tax: string }> };
  expect(summary2026.jurisdictions.find(j => j.id === 'us')?.total_tax).toBe('5020.00');
  expect(Number(summary2026.jurisdictions.find(j => j.id === 'il')?.total_tax)).toBeGreaterThan(2000);
  const yoy = await invoke(page, 'compare_prior_return', { path: saved, passphrase }) as {
   prior_tax_year: number; current_tax_year: number; lines: Array<{ id: string }>;
  };
  expect(yoy.prior_tax_year).toBe(2025);
  expect(yoy.current_tax_year).toBe(2026);
  expect(yoy.lines.length).toBeGreaterThan(0);
  const syntheticW2Pdf = join(testDir, 'synthetic-w2.pdf');
  await writeFile(syntheticW2Pdf, buildSyntheticW2Pdf());
  const pdfPreview = await invoke(page, 'preview_pdf_documents', { path: syntheticW2Pdf }) as {
   documents: Array<{ kind: string; boxes: Record<string, string> }>;
  };
  expect(pdfPreview.documents).toHaveLength(1);
  expect(pdfPreview.documents[0]?.kind).toBe('w2');
  expect(pdfPreview.documents[0]?.boxes['1']).toBe('92500.00');
  expect(JSON.stringify(pdfPreview)).not.toContain('900-00-0000'); // pii-ok: negative assertion for synthetic test SSN
  const agentProviders = await invoke(page, 'list_agent_providers') as Array<{ id: string }>;
  expect(agentProviders.some(p => p.id === 'free:chatgpt')).toBe(true);
  expect(agentProviders.some(p => p.id === 'openai')).toBe(true);
  expect(agentProviders.some(p => p.id === 'cli:claude')).toBe(true);
  const agentSettings = await invoke(page, 'get_agent_settings') as Record<string, unknown>;
  expect(agentSettings['pseudonymize_pii']).toBe(true);
  expect(agentSettings['mcp_enabled']).toBe(false);
  expect('api_key' in agentSettings).toBe(false);
  console.log('PASS: TY2026 live computation (US+IL), YoY comparison against encrypted 2025 .t4a, synthetic W-2 PDF preview, and BYOA IPC');
  await expect(page.locator('.autosave-indicator')).toContainText('Unsaved');
  await sendWindowClose(pid);
  const closeDialog = page.getByRole('dialog', { name: 'Unsaved changes' });
  await expect(closeDialog).toBeVisible({ timeout: 10000 });
  expect(app.exitCode).toBeNull();
  await closeDialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(closeDialog).toHaveCount(0);
  expect(app.exitCode).toBeNull();
  await sendWindowClose(pid);
  await expect(closeDialog).toBeVisible({ timeout: 10000 });
  const exited = once(app, 'exit');
  await closeDialog.getByRole('button', { name: 'Close without saving', exact: true }).click();
  const [exitCode] = await exited;
  expect(exitCode).toBe(0);
  console.log('PASS: OS WM_CLOSE prompts on unsaved changes, Cancel keeps app open, Close without saving exits cleanly');
  console.log('Desktop smoke passed. Installer and human screen-reader usability remain unproven.');
 } finally {
  await browser?.close().catch(() => {});
  if (app?.pid && app.exitCode === null) { const exited = once(app, 'exit'); app.kill(); await exited; }
  await rm(testDir, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
 }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
