<script lang="ts">
	import '@fontsource-variable/inter';
	import '@fontsource-variable/jetbrains-mono';
	import '../lib/styles/tokens.css';
	import { onMount } from 'svelte';
	import { appState } from '../lib/engine/state.svelte';
	import Sidebar from '../lib/components/Sidebar.svelte';
	import TopBar from '../lib/components/TopBar.svelte';
	import MobileNavBar from '../lib/components/MobileNavBar.svelte';
	import InspectorPane from '../lib/components/InspectorPane.svelte';
	import CommandPalette from '../lib/components/CommandPalette.svelte';
	import ExplainDrawer from '../lib/components/ExplainDrawer.svelte';
	import UnsavedChangesDialog from '../lib/components/UnsavedChangesDialog.svelte';
	import HistoryModal from '../lib/components/HistoryModal.svelte';
	import UpdateModal from '../lib/components/UpdateModal.svelte';
	import { APP_VERSION, isDevVersion } from '../lib/util/version';

	let { children } = $props();
	let mobileMenuOpen = $state(false);

	$effect(() => {
		appState.syncCloseGuard();
	});

	onMount(() => {
		appState.init();
		void appState.loadAutoSaveState();
		const cleanups: Array<() => void> = [];
		if (typeof window !== 'undefined') {
			if (typeof window.matchMedia === 'function') {
				const mq = window.matchMedia('(min-width: 1280px)');
				const sync = () => {
					appState.viewportWide = mq.matches;
				};
				sync();
				mq.addEventListener('change', sync);
				cleanups.push(() => mq.removeEventListener('change', sync));
			}

			const onDomCloseRequested = () => {
				appState.requestClose();
			};
			window.addEventListener('t4a:close-requested', onDomCloseRequested);
			cleanups.push(() => window.removeEventListener('t4a:close-requested', onDomCloseRequested));

			const onKeyDown = (event: KeyboardEvent) => {
				if (
					(event.ctrlKey || event.metaKey) &&
					!event.altKey &&
					event.key.toLowerCase() === 's' &&
					!appState.isMock &&
					appState.hasReturn &&
					!appState.saveDialogOpen &&
					!appState.closePromptOpen
				) {
					event.preventDefault();
					if (event.shiftKey) {
						appState.openSaveAsDialog();
					} else {
						void appState.saveCurrentOrPrompt();
					}
				}
			};
			window.addEventListener('keydown', onKeyDown);
			cleanups.push(() => window.removeEventListener('keydown', onKeyDown));

			const tauriInternals = (
				window as unknown as {
					__TAURI_INTERNALS__?: { transformCallback?: unknown };
				}
			).__TAURI_INTERNALS__;
			const isRealTauriRuntime =
				typeof tauriInternals === 'object' &&
				tauriInternals !== null &&
				typeof tauriInternals.transformCallback === 'function';

			if (isRealTauriRuntime) {
				let disposed = false;
				let unlistenClose: (() => void) | null = null;
				let unlistenUpdateProgress: (() => void) | null = null;
				void import('@tauri-apps/api/event').then(async ({ listen }) => {
					const unlisten = await listen('t4a://close-requested', () => {
						appState.requestClose();
					});
					const unlistenProg = await listen<{
						stage: string;
						percent?: number | null;
						message: string;
					}>('t4a://update-progress', (ev) => {
						if (ev.payload) {
							appState.updateProgress = ev.payload;
						}
					});
					if (disposed) {
						unlisten();
						unlistenProg();
					} else {
						unlistenClose = unlisten;
						unlistenUpdateProgress = unlistenProg;
					}
				});
				const updateTimer = isDevVersion(APP_VERSION)
					? null
					: setTimeout(() => {
							void appState.loadUpdateSettings().then(() => {
								if (!disposed && appState.autoCheckUpdates) {
									void appState.checkForUpdates({ silent: true });
								}
							});
						}, 2500);
				cleanups.push(() => {
					disposed = true;
					if (updateTimer !== null) clearTimeout(updateTimer);
					unlistenClose?.();
					unlistenUpdateProgress?.();
				});
			} else if (!('__TAURI_INTERNALS__' in window)) {
				const onBeforeUnload = (event: BeforeUnloadEvent) => {
					if (!appState.hasUnsavedChanges) return;
					event.preventDefault();
					event.returnValue = '';
				};
				window.addEventListener('beforeunload', onBeforeUnload);
				cleanups.push(() => window.removeEventListener('beforeunload', onBeforeUnload));
			}
		}
		return () => {
			for (const cleanup of cleanups) cleanup();
		};
	});
</script>

<div class="app-shell">
	<Sidebar bind:mobileOpen={mobileMenuOpen} />
	<div class="shell-column">
		<TopBar
			{mobileMenuOpen}
			onToggleMobileMenu={() => (mobileMenuOpen = !mobileMenuOpen)}
		/>
		<div class="shell-workspace">
			<div class="app-viewport">
				{@render children?.()}
			</div>
			<InspectorPane />
		</div>
	</div>
	<MobileNavBar onNavigate={() => (mobileMenuOpen = false)} />
	<CommandPalette />
	<ExplainDrawer />
	{#if appState.closePromptOpen}<UnsavedChangesDialog />{/if}
	{#if appState.historyDialogOpen}<HistoryModal />{/if}
	{#if appState.updateDialogOpen}<UpdateModal />{/if}
</div>

<style>
	.app-shell {
		min-height: 100vh;
		display: flex;
		flex-direction: row;
		background-color: var(--bg-canvas);
		color: var(--text-primary);
	}

	.shell-column {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}

	.shell-workspace {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: row;
		align-items: stretch;
	}

	.app-viewport {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}

	@media (max-width: 900px) {
		.app-shell {
			flex-direction: column;
		}
	}

	@media (max-width: 768px) {
		.app-shell {
			overflow-x: clip;
		}
		.shell-column,
		.shell-workspace,
		.app-viewport {
			max-width: 100%;
		}
		.app-viewport {
			padding-bottom: calc(4.75rem + env(safe-area-inset-bottom));
		}
	}
</style>
