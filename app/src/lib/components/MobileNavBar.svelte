<script lang="ts">
	import Icon, { type IconName } from './Icon.svelte';
	import { appState, type ScreenType } from '../engine/state.svelte';

	let { onNavigate }: { onNavigate?: () => void } = $props();

	interface MobileTab {
		id: Exclude<ScreenType, 'welcome'>;
		label: string;
		icon: IconName;
		badge?: number;
	}

	const tabs = $derived<MobileTab[]>([
		{ id: 'interview', label: 'Interview', icon: 'interview' },
		{ id: 'documents', label: 'Documents', icon: 'document' },
		{ id: 'forms', label: 'Forms', icon: 'forms' },
		{
			id: 'review',
			label: 'Review',
			icon: 'review',
			badge: appState.diagnostics.length
		},
		{ id: 'export', label: 'Export', icon: 'export' }
	]);

	function selectScreen(id: Exclude<ScreenType, 'welcome'>) {
		appState.activeScreen = id;
		onNavigate?.();
	}
</script>

{#if appState.hasReturn || appState.isMock}
<nav class="mobile-nav-bar" aria-label="Mobile Navigation">
	{#each tabs as tab (tab.id)}
		{@const active = appState.activeScreen === tab.id}
		<button
			type="button"
			class="mobile-nav-btn"
			class:active
			aria-current={active ? 'page' : undefined}
			disabled={!appState.isMock && !appState.hasReturn}
			onclick={() => selectScreen(tab.id)}
		>
			<span class="mobile-nav-icon" aria-hidden="true">
				<Icon name={tab.icon} size={18} />
				{#if tab.badge && tab.badge > 0}
					<span class="mobile-nav-badge tabular-nums">{tab.badge > 99 ? '99+' : tab.badge}</span>
				{/if}
			</span>
			<span class="mobile-nav-label">{tab.label}</span>
			{#if tab.badge && tab.badge > 0}
				<span class="sr-only"> ({tab.badge} {tab.badge === 1 ? 'issue' : 'issues'})</span>
			{/if}
		</button>
	{/each}
</nav>
{/if}

<style>
	.mobile-nav-bar {
		display: none;
	}

	@media (max-width: 768px) {
		.mobile-nav-bar {
			display: grid;
			grid-template-columns: repeat(5, minmax(0, 1fr));
			align-items: stretch;
			position: fixed;
			left: 0;
			right: 0;
			bottom: 0;
			z-index: 35;
			background: var(--bg-surface);
			border-top: 1px solid var(--border-subtle);
			box-shadow: 0 -2px 10px rgb(15 23 42 / 0.08);
			padding: 0.25rem 0.25rem max(0.25rem, env(safe-area-inset-bottom));
			gap: 2px;
		}

		.mobile-nav-btn {
			position: relative;
			display: flex;
			flex-direction: column;
			align-items: center;
			justify-content: center;
			gap: 2px;
			min-height: 44px;
			min-width: 44px;
			padding: 4px 2px;
			border: none;
			border-radius: var(--radius-md);
			background: transparent;
			color: var(--text-muted);
			font-size: 0.6875rem;
			font-weight: 500;
			line-height: 1.1;
			cursor: pointer;
			transition: background 0.14s ease, color 0.14s ease;
		}

		.mobile-nav-btn::before {
			content: '';
			position: absolute;
			top: 0;
			left: 22%;
			right: 22%;
			height: 2.5px;
			border-radius: var(--radius-full);
			background: transparent;
			transition: background 0.14s ease;
		}

		.mobile-nav-btn.active {
			color: var(--primary);
			background: var(--primary-subtle);
			font-weight: 700;
		}

		.mobile-nav-btn.active::before {
			background: var(--primary);
		}

		.mobile-nav-btn:disabled {
			opacity: 0.4;
			cursor: not-allowed;
		}

		.mobile-nav-icon {
			position: relative;
			display: inline-flex;
			align-items: center;
			justify-content: center;
			width: 24px;
			height: 22px;
		}

		.mobile-nav-badge {
			position: absolute;
			top: -3px;
			right: -10px;
			min-width: 16px;
			height: 16px;
			padding: 0 4px;
			border-radius: var(--radius-full);
			background: var(--error);
			color: var(--text-inverse);
			font-size: 0.625rem;
			font-weight: 700;
			line-height: 16px;
			text-align: center;
		}

		.mobile-nav-label {
			max-width: 100%;
			overflow: hidden;
			text-overflow: ellipsis;
			white-space: nowrap;
		}
	}
</style>
