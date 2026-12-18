<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import DocsHeader from '$lib/components/docs/DocsHeader.svelte';
	import DocsSearchModal from '$lib/components/docs/DocsSearchModal.svelte';
	import DocsSidebar from '$lib/components/docs/DocsSidebar.svelte';
	import { DOC_THEME_STORAGE_KEY, type DocTab } from '$lib/docs-types';

	let { data, children } = $props();

	let searchOpen = $state(false);
	let mobileOpen = $state(false);
	let isDark = $state(false);

	const normalizedPath = $derived(
		page.url.pathname.endsWith('/')
			? page.url.pathname
			: `${page.url.pathname}/`,
	);
	const isLanding = $derived(normalizedPath === '/docs/');
	const activeTab = $derived<DocTab | null>(
		(page.data.doc?.tab as DocTab | undefined) ?? null,
	);

	function applyTheme(dark: boolean) {
		isDark = dark;
		document.documentElement.classList.toggle('dark', dark);
	}

	function toggleTheme() {
		const next = !isDark;
		applyTheme(next);
		try {
			window.localStorage.setItem(
				DOC_THEME_STORAGE_KEY,
				next ? 'dark' : 'light',
			);
		} catch {
			// Ignore storage errors in restricted contexts.
		}
	}

	onMount(() => {
		let stored: string | null = null;
		try {
			stored = window.localStorage.getItem(DOC_THEME_STORAGE_KEY);
		} catch {
			stored = null;
		}
		if (stored === 'dark' || stored === 'light') {
			applyTheme(stored === 'dark');
		} else {
			applyTheme(window.matchMedia('(prefers-color-scheme: dark)').matches);
		}

		const onClick = async (event: MouseEvent) => {
			const target = event.target;
			if (!(target instanceof Element)) return;
			const button = target.closest<HTMLButtonElement>('[data-copy-code]');
			if (!button) return;

			const container = button.closest<HTMLElement>('[data-code]');
			const code =
				container?.dataset.code ??
				button.closest('.docs-code-block')?.querySelector('pre')?.textContent ??
				'';
			if (!code) return;

			try {
				await navigator.clipboard.writeText(code);
				button.dataset.copied = 'true';
				const label = button.querySelector('.docs-copy-label');
				if (label) label.textContent = 'Copied';
				window.setTimeout(() => {
					delete button.dataset.copied;
					if (label) label.textContent = 'Copy';
				}, 1800);
			} catch {
				// Ignore clipboard errors in restricted contexts.
			}
		};

		document.addEventListener('click', onClick);

		return () => {
			document.removeEventListener('click', onClick);
			document.documentElement.classList.remove('dark');
		};
	});

	function handleKeydown(event: KeyboardEvent) {
		if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
			event.preventDefault();
			searchOpen = !searchOpen;
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

<svelte:head>
	<!-- eslint-disable-next-line svelte/no-at-html-tags -->
	{@html `<script>(function(){try{if(!location.pathname.startsWith('/docs'))return;var s=localStorage.getItem('${DOC_THEME_STORAGE_KEY}');var d=s==='dark'||(!s&&window.matchMedia('(prefers-color-scheme: dark)').matches);document.documentElement.classList.toggle('dark',d);}catch(e){}})();<\/script>`}
</svelte:head>

<div class="min-h-screen bg-background text-foreground">
	<DocsHeader
		tabs={data.tabs}
		{activeTab}
		{isDark}
		{isLanding}
		onOpenSearch={() => (searchOpen = true)}
		onToggleTheme={toggleTheme}
		onOpenMobileNav={() => (mobileOpen = true)}
	/>

	<div class="mx-auto flex max-w-[1440px]">
		<DocsSidebar
			tabs={data.tabs}
			{activeTab}
			currentPath={normalizedPath}
			bind:mobileOpen
		/>

		<div class="flex min-w-0 flex-1">
			{@render children()}
		</div>
	</div>
</div>

<DocsSearchModal bind:open={searchOpen} />
