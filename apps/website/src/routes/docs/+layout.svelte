<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import DocsHeader from '$lib/components/docs/DocsHeader.svelte';
	import DocsSearchModal from '$lib/components/docs/DocsSearchModal.svelte';
	import DocsSidebar from '$lib/components/docs/DocsSidebar.svelte';
	import GlobeIcon from '$lib/components/icons/globe.svelte';
	import { DOC_THEME_STORAGE_KEY } from '$lib/docs-types';

	let { data, children } = $props();

	let searchOpen = $state(false);
	let mobileOpen = $state(false);
	let isDark = $state(false);

	const normalizedPath = $derived(
		page.url.pathname.endsWith('/')
			? page.url.pathname
			: `${page.url.pathname}/`,
	);

	const spanishHref = $derived(
		normalizedPath.startsWith('/docs/') ? `/es${normalizedPath}` : '/es/docs/',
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
		applyTheme(stored === 'dark');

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
	{@html `<script>(function(){try{if(!location.pathname.startsWith('/docs'))return;var d=localStorage.getItem('${DOC_THEME_STORAGE_KEY}')==='dark';document.documentElement.classList.toggle('dark',d);}catch(e){}})();<\/script>`}
</svelte:head>

<div class="min-h-screen bg-background text-foreground">
	<DocsHeader
		{isDark}
		onOpenSearch={() => (searchOpen = true)}
		onToggleTheme={toggleTheme}
		onOpenMobileNav={() => (mobileOpen = true)}
	/>

	<div class="mx-auto flex max-w-[1380px]">
		<DocsSidebar
			tabs={data.tabs}
			currentPath={normalizedPath}
			bind:mobileOpen
		/>

		<div class="flex min-w-0 flex-1">
			{@render children()}
		</div>
	</div>
</div>

<DocsSearchModal bind:open={searchOpen} />

<a
	href={spanishHref}
	hreflang="es"
	aria-label="Ver en español"
	class="fixed right-4 bottom-4 z-30 inline-flex h-8 items-center gap-1.5 rounded-full border border-border/80 bg-background/95 px-3 text-xs font-semibold text-muted-foreground no-underline shadow-sm backdrop-blur-sm transition-colors hover:bg-muted hover:text-foreground"
>
	<GlobeIcon class="size-3.5 shrink-0" />
	<span>ES</span>
</a>
