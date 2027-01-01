<script lang="ts">
	import { appState } from '../lib/engine/state.svelte';
	import WelcomeView from '../lib/views/WelcomeView.svelte';
	import InterviewView from '../lib/views/InterviewView.svelte';
	import DocumentsView from '../lib/views/DocumentsView.svelte';
	import FormsView from '../lib/views/FormsView.svelte';
	import ReviewView from '../lib/views/ReviewView.svelte';
	import ExportView from '../lib/views/ExportView.svelte';
</script>

<svelte:head>
	<title>Tax Return 4 All — Independent US Tax Return Verifier & Planner</title>
	<meta name="description" content="Free, local-first independent US federal and state tax return verifier and planner with line-by-line citations and filled PDF forms for review." />
</svelte:head>

<main class="page-container">
	{#if appState.activeScreen === 'welcome'}
		<WelcomeView />
	{:else if appState.activeScreen === 'interview'}
		<InterviewView />
	{:else if appState.activeScreen === 'documents'}
		<DocumentsView />
	{:else if appState.activeScreen === 'forms'}
		<FormsView />
	{:else if appState.activeScreen === 'review'}
		<ReviewView />
	{:else if appState.activeScreen === 'export'}
		<ExportView />
	{/if}
</main>

<style>
	.page-container {
		flex: 1;
		display: flex;
		flex-direction: column;
	}
</style>
