<script lang="ts">
	import Icon from './Icon.svelte';
	import { appState } from '../engine/state.svelte';
	import { FORM_TAB_LABELS } from '../engine/guided';
	import SaveReturnDialog from './SaveReturnDialog.svelte';
	import RefundMeter from './RefundMeter.svelte';

	let {
		mobileMenuOpen = false,
		onToggleMobileMenu
	}: {
		mobileMenuOpen?: boolean;
		onToggleMobileMenu?: () => void;
	} = $props();

	const SCREEN_LABELS: Record<string, string> = {
		welcome: 'Start / Open Return',
		interview: 'Guided Interview',
		documents: 'Tax Documents',
		forms: 'Forms View',
		review: 'Review & Audit',
		export: 'Export PDF'
	};

	const STAGE_LABELS: Record<string, string> = {
		personal: 'Personal & Family',
		income: 'Wages & Income',
		deductions: 'Deductions & Credits',
		other: 'Other Taxes & Payments',
		state: 'State Return'
	};

	const breadcrumbSub = $derived.by(() => {
		if (appState.activeScreen === 'interview') {
			if (appState.activeGuidedStage === 'state') {
				if (appState.activeInterviewSection === 'california') return 'California';
				if (appState.activeInterviewSection === 'new_york') return 'New York';
				const jur = appState.summary.jurisdictions.find(
					(j) => j.id.toLowerCase() === appState.activeInterviewSection.toLowerCase()
				);
				return jur ? jur.label : appState.activeInterviewSection.toUpperCase();
			}
			return STAGE_LABELS[appState.activeGuidedStage] ?? '';
		}
		if (appState.activeScreen === 'forms') {
			return FORM_TAB_LABELS[appState.activeForm]?.split('(')[0].trim() ?? appState.activeForm;
		}
		return '';
	});

	const showRefundMeter = $derived(appState.hasReturn || appState.isMock);

	const canToggleInspector = $derived(
		appState.viewportWide &&
			appState.activeScreen !== 'welcome' &&
			(appState.hasReturn || appState.isMock)
	);
</script>

{#if appState.saveDialogOpen}<SaveReturnDialog />{/if}

<header class="top-bar">
	<div class="top-bar-left">
		{#if onToggleMobileMenu}
			<button
				type="button"
				class="util-btn mobile-menu-btn"
				onclick={onToggleMobileMenu}
				aria-label="Menu / Sections"
				aria-expanded={mobileMenuOpen}
				title="Menu / Sections"
			>
				<Icon name="panelLeft" size={16} />
				<span class="mobile-menu-label">Sections</span>
			</button>
		{/if}
		<div class="breadcrumb" aria-label="Current location">
			<span class="crumb-root" class:hide-narrow={Boolean(breadcrumbSub)}>{SCREEN_LABELS[appState.activeScreen] ?? 'Tax Return 4 All'}</span>
			{#if breadcrumbSub}
				<span class="crumb-sep" aria-hidden="true"><Icon name="chevronRight" size={14} /></span>
				<span class="crumb-sub">{breadcrumbSub}</span>
			{/if}
		</div>
		{#if appState.isMock}
			<span class="demo-pill">Demo data · not a tax return</span>
		{/if}
	</div>

	{#if showRefundMeter}
		<div class="top-bar-center">
			<RefundMeter />
		</div>
	{/if}

	<div class="top-bar-right">
		<button
			type="button"
			class="util-btn"
			disabled={!appState.canUndo}
			onclick={() => appState.undo()}
			title="Undo last edit (Ctrl+Z)"
			aria-label="Undo last edit"
		>
			<Icon name="undo" size={15} />
			<span class="btn-label">Undo</span>
		</button>

		<div class="palette-btn-wrap">
			<button
				type="button"
				class="util-btn palette-btn"
				onclick={() => (appState.commandPaletteOpen = true)}
				title="Search sections, forms, and tax fields (Ctrl+K)"
			>
				<Icon name="search" size={15} />
				<span class="btn-label">Search</span>
			</button>
			<kbd class="shortcut-kbd" aria-hidden="true">Ctrl K</kbd>
		</div>

		{#if canToggleInspector}
			<button
				type="button"
				class="util-btn inspector-toggle"
				class:active={appState.inspectorOpen}
				onclick={() => (appState.inspectorOpen = !appState.inspectorOpen)}
				title={appState.inspectorOpen ? 'Hide live inspector' : 'Show live inspector'}
				aria-label={appState.inspectorOpen ? 'Hide live inspector' : 'Show live inspector'}
				aria-pressed={appState.inspectorOpen}
			>
				<Icon name="panelRight" size={16} />
			</button>
		{/if}
	</div>
</header>

{#if appState.error}
	<div class="global-error-bar" role="alert">
		<Icon name="error" size={15} />
		<span>{appState.error}</span>
		<button
			type="button"
			class="error-dismiss"
			onclick={() => (appState.error = '')}
			aria-label="Dismiss error"
		>
			<Icon name="close" size={14} />
		</button>
	</div>
{/if}

<style>
	.top-bar {
		height: var(--topbar-height);
		background: var(--bg-surface);
		border-bottom: 1px solid var(--border-subtle);
		padding: 0 var(--space-5);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4);
		position: sticky;
		top: 0;
		z-index: 20;
		flex-shrink: 0;
	}

	.top-bar-left {
		display: flex;
		align-items: center;
		gap: var(--space-2-5);
		min-width: 0;
	}

	.breadcrumb {
		display: flex;
		align-items: center;
		gap: var(--space-1);
		font-size: var(--text-sm);
		min-width: 0;
	}

	.crumb-root {
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
	}

	.crumb-sep {
		color: var(--text-muted);
		display: inline-flex;
	}

	.crumb-sub {
		color: var(--text-secondary);
		font-weight: 500;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.demo-pill {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--owed);
		background: var(--owed-bg);
		border: 1px solid var(--owed-border);
		padding: 2px 8px;
		border-radius: var(--radius-full);
		white-space: nowrap;
	}

	.top-bar-center {
		display: flex;
		align-items: center;
		justify-content: center;
		min-width: 0;
	}

	.top-bar-right {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		flex-shrink: 0;
	}

	.util-btn {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		min-height: 34px;
		padding: 0 var(--space-2-5);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		border-radius: var(--radius-md);
		font-size: var(--text-xs);
		font-weight: 500;
		cursor: pointer;
		transition: all 0.14s ease;
	}

	.util-btn:hover:not(:disabled) {
		background: var(--bg-surface);
		color: var(--text-primary);
		border-color: var(--border-default);
	}

	.util-btn:disabled {
		opacity: 0.4;
		cursor: not-allowed;
	}

	.inspector-toggle {
		padding: 0 var(--space-2);
	}

	.inspector-toggle.active {
		background: var(--primary-subtle);
		border-color: var(--primary);
		color: var(--primary);
	}

	.palette-btn-wrap {
		position: relative;
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		min-height: 34px;
		padding: 0 var(--space-2) 0 var(--space-2-5);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
		border-radius: var(--radius-md);
		transition: all 0.14s ease;
	}

	.palette-btn-wrap:hover {
		background: var(--bg-surface);
		border-color: var(--border-default);
	}

	.palette-btn-wrap .palette-btn {
		position: static;
		min-height: 32px;
		padding: 0;
		border: none;
		background: transparent;
	}

	.palette-btn-wrap .palette-btn::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: var(--radius-md);
	}

	.palette-btn-wrap .palette-btn:hover:not(:disabled) {
		background: transparent;
		border-color: transparent;
		color: var(--text-primary);
	}

	.shortcut-kbd {
		position: relative;
		pointer-events: none;
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		background: var(--bg-surface);
		border: 1px solid var(--border-default);
		border-radius: 4px;
		padding: 1px 5px;
		color: var(--text-muted);
	}

	.global-error-bar {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-5);
		background: var(--error-bg);
		color: var(--error);
		border-bottom: 1px solid var(--error-border);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.error-dismiss {
		margin-left: auto;
		background: transparent;
		border: none;
		color: var(--error);
		cursor: pointer;
		min-width: 28px;
		min-height: 28px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		border-radius: var(--radius-sm);
	}

	.mobile-menu-btn {
		display: none;
	}

	@media (max-width: 1279px) {
		.inspector-toggle {
			display: none;
		}
	}

	@media (max-width: 1100px) {
		.top-bar {
			height: auto;
			padding: var(--space-2) var(--space-4);
			flex-wrap: wrap;
		}
		.btn-label {
			display: none;
		}
	}

	@media (max-width: 640px) {
		.crumb-root.hide-narrow,
		.crumb-sep {
			display: none;
		}
	}

	@media (max-width: 768px) {
		.top-bar {
			padding: var(--space-1-5) var(--space-3);
			gap: var(--space-1-5);
			max-width: 100%;
		}
		.top-bar-left {
			flex: 1 1 0;
			min-width: 0;
			gap: var(--space-1-5);
		}
		.top-bar-right {
			gap: var(--space-1);
		}
		.mobile-menu-btn {
			display: inline-flex;
			flex-shrink: 0;
			padding: 0 var(--space-2);
		}
		.mobile-menu-label {
			font-size: var(--text-xs);
			font-weight: 600;
		}
		.breadcrumb {
			overflow: hidden;
		}
		.crumb-root {
			overflow: hidden;
			text-overflow: ellipsis;
		}
		.demo-pill {
			display: none;
		}
		.top-bar-center {
			order: 3;
			flex: 1 1 100%;
			justify-content: flex-start;
			overflow-x: auto;
		}
		.top-bar-center :global(.meter-wrapper) {
			flex-wrap: wrap;
			max-width: 100%;
		}
		.top-bar-center :global(.meter-popover) {
			left: 0;
			right: auto;
			width: min(320px, calc(100vw - 1.5rem));
		}
		.util-btn,
		.error-dismiss {
			min-height: 44px;
			min-width: 44px;
		}
		.palette-btn-wrap {
			min-height: 44px;
			min-width: 44px;
			padding: 0 var(--space-2);
			justify-content: center;
		}
		.palette-btn-wrap .palette-btn {
			min-height: 44px;
			min-width: 0;
		}
		.shortcut-kbd {
			display: none;
		}
		.global-error-bar {
			padding: var(--space-2) var(--space-3);
		}
	}
</style>
