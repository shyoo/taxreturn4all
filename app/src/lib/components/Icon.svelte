<script lang="ts" module>
	// Original, code-native pictograms: one grid, stroke weight and color model.
	const paths = {
		document: 'M14 3H6v18h12V7l-4-4Zm0 0v5h4M9 12h6M9 16h6',
		newReturn: 'M12 21H5V3h9l4 4v5M14 3v5h4M18 15v6M15 18h6',
		folder: 'M3 8V5h6l2 3h10v3M3 8h8M3 8v12h16l3-9H8l-3 9',
		lock: 'M7 10V7a5 5 0 0 1 10 0v3M5 10h14v11H5V10Zm7 4v3',
		search: 'M16 16l5 5M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0Z',
		moon: 'M21 13A9 9 0 0 1 11 3a9 9 0 1 0 10 10Z',
		sun: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M5 19l1.5-1.5M17.5 6.5 19 5',
		undo: 'M9 4 4 9l5 5M4 9h10a6 6 0 0 1 0 12h-3',
		check: 'm5 12 4 4L19 6',
		close: 'm6 6 12 12M6 18 18 6',
		calculator: 'M5 2h14v20H5V2Zm3 3h8v4H8V5Zm0 8h1m6 0h1m-8 4h1m6 0h1',
		mail: 'M3 5h18v14H3V5Zm0 0 9 8 9-8',
		error: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 5v5m0 3h.01',
		warning: 'm12 3 10 18H2L12 3Zm0 6v5m0 3h.01',
		info: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 8v6m0-10h.01',
		unsupported: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18ZM6 6l12 12',
		home: 'M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1v-9.5Z',
		interview: 'M4 5h16M4 12h10M4 19h7M17 15l2 2 4-4',
		forms: 'M4 4h16v16H4V4Zm0 5h16M10 9v11',
		review: 'M12 3 4 6v6c0 5 3.5 8.5 8 9 4.5-.5 8-4 8-9V6l-8-3Zm-3 9 2 2 4-4',
		export: 'M12 3v12m0 0-4-4m4 4 4-4M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2',
		panelLeft: 'M4 4h16v16H4V4Zm5 0v16',
		panelRight: 'M4 4h16v16H4V4Zm11 0v16',
		save: 'M5 3h11l3 3v15H5V3Zm3 0v6h8V3M8 21v-7h8v7',
		chevronRight: 'm9 6 6 6-6 6',
		chevronDown: 'm6 9 6 6 6-6',
		arrowLeft: 'M19 12H5m0 0 6 6m-6-6 6-6',
		trash: 'M3 6h18M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2m-9 0h10l-1 14a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1L7 6Zm3 4v6m4-6v6',
		edit: 'M12 20h9M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z',
		sparkles: 'M10 3l1.6 5.4L17 10l-5.4 1.6L10 17l-1.6-5.4L3 10l5.4-1.6L10 3Zm8 10 .9 2.6 2.6.9-2.6.9L18 20l-.9-2.6-2.6-.9 2.6-.9.9-2.6ZM19 3v4M17 5h4',
		settings: 'M4 6h16M4 12h16M4 18h16M9 6a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm10 6a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm-8 6a2 2 0 1 1-4 0 2 2 0 0 1 4 0Z',
		trace: 'M4 7h6m4 0h6M4 17h6m4 0h6M10 7a2 2 0 1 0 4 0 2 2 0 0 0-4 0Zm0 10a2 2 0 1 0 4 0 2 2 0 0 0-4 0Zm2-8v6',
		history: 'M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5m4-1v5l3 2',
		handPointer: 'M10 11V4a1.5 1.5 0 0 1 3 0v6m0 0V8.5a1.5 1.5 0 0 1 3 0V11m0 0V9.5a1.5 1.5 0 0 1 3 0V14a6 6 0 0 1-6 6h-2a6 6 0 0 1-5.2-3l-2.3-4a1.5 1.5 0 0 1 2.6-1.5L10 14',
		plus: 'M12 5v14M5 12h14',
		refresh: 'M21 12a9 9 0 0 1-15.5 6.3L3 16m0 5v-5h5M3 12a9 9 0 0 1 15.5-6.3L21 8m0-5v5h-5'
	};
	export type IconName = keyof typeof paths;
</script>

<script lang="ts">
	let { name, size = 18 }: { name: IconName; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor"
	stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
	<path d={paths[name]} />
</svg>

<style>
	svg { display: inline-block; flex-shrink: 0; vertical-align: middle; }
</style>
