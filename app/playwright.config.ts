import os from 'node:os';
import { defineConfig, devices } from '@playwright/test';

function getPort(): number {
	if (process.env.PORT) return parseInt(process.env.PORT, 10);
	const match = process.cwd().match(/[\\/]ws(\d+)/i);
	if (match) return 4200 + parseInt(match[1], 10) * 20;
	return 4173;
}

const port = getPort();
const baseURL = `http://127.0.0.1:${port}`;
const defaultWorkers = process.env.CI
	? Math.max(2, Math.min(4, os.cpus().length))
	: Math.max(2, Math.min(8, Math.floor(os.cpus().length / 2.5)));
const workers = process.env.PW_WORKERS ? parseInt(process.env.PW_WORKERS, 10) : defaultWorkers;

export default defineConfig({
	testDir: './e2e',
	fullyParallel: true,
	forbidOnly: !!process.env.CI,
	retries: 0,
	workers,
	timeout: 90_000,
	expect: { timeout: 15_000 },
	reporter: process.env.T4A_E2E_FAST_REPORTER === '1'
		? [['dot']]
		: [['list'], ['html', { open: 'never' }]],
	use: {
		baseURL,
		trace: 'retain-on-failure',
		screenshot: 'only-on-failure'
	},
	projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
	webServer: {
		command: `node scripts/e2e-webserver.mjs --port ${port}`,
		url: baseURL,
		reuseExistingServer: false,
		timeout: 180_000
	}
});
