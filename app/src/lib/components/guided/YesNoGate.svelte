<script lang="ts">
	interface Props {
		id: string;
		question: string;
		help?: string;
		value: boolean | null;
		yesLabel?: string;
		noLabel?: string;
		disabled?: boolean;
		invalid?: boolean;
		onchange: (next: boolean) => void;
	}

	let {
		id,
		question,
		help,
		value,
		yesLabel = 'Yes',
		noLabel = 'No',
		disabled = false,
		invalid = false,
		onchange
	}: Props = $props();
</script>

<div class="yesno-gate" class:is-invalid={invalid} role="group" aria-labelledby={`gate-q-${id}`}>
	<div class="gate-copy">
		<span id={`gate-q-${id}`} class="gate-question">{question}</span>
		{#if help}
			<p class="gate-help">{help}</p>
		{/if}
	</div>
	<div class="gate-pills" role="radiogroup" aria-labelledby={`gate-q-${id}`}>
		<label class="gate-pill" class:selected={value === true}>
			<input
				type="radio"
				name={`gate-${id}`}
				value="yes"
				checked={value === true}
				{disabled}
				onchange={() => onchange(true)}
			/>
			<span>{yesLabel}</span>
		</label>
		<label class="gate-pill" class:selected={value === false}>
			<input
				type="radio"
				name={`gate-${id}`}
				value="no"
				checked={value === false}
				{disabled}
				onchange={() => onchange(false)}
			/>
			<span>{noLabel}</span>
		</label>
	</div>
</div>

<style>
	.yesno-gate {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.gate-copy {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.gate-question {
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
		line-height: 1.35;
	}

	.gate-help {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.gate-pills {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.gate-pill {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		padding: var(--space-1-5) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
		cursor: pointer;
		transition: border-color 0.15s ease, background-color 0.15s ease;
	}

	.gate-pill:hover {
		border-color: var(--primary);
	}

	.gate-pill.selected {
		border-color: var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.gate-pill input {
		margin: 0;
		accent-color: var(--primary);
	}

	.yesno-gate.is-invalid .gate-question {
		color: var(--error);
	}

	.yesno-gate.is-invalid .gate-pill:not(.selected) {
		border-color: var(--error-border);
	}
</style>
