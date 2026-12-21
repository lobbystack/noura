<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import DocsHeader from '$lib/components/docs/DocsHeader.svelte';
	import DocsSearchModal from '$lib/components/docs/DocsSearchModal.svelte';
	import DocsSidebar from '$lib/components/docs/DocsSidebar.svelte';
	import LanguageSwitcher from '$lib/components/LanguageSwitcher.svelte';
	import { DOC_THEME_STORAGE_KEY } from '$lib/docs-types';
	import { langTag, localeLabel } from '$lib/i18n';

	let { data, children } = $props();

	let searchOpen = $state(false);
	let mobileOpen = $state(false);
	let isDark = $state(false);

	const normalizedPath = $derived(
		page.url.pathname.endsWith('/')
			? page.url.pathname
			: `${page.url.pathname}/`,
	);

	const baseSlugPath = $derived(
		normalizedPath.startsWith('/docs/') ? normalizedPath : '/docs/',
	);

	const languageOptions = $derived([
		{
			code: 'en' as const,
			label: localeLabel.en,
			lang: langTag.en,
			href: baseSlugPath,
		},
		{
			code: 'fr' as const,
			label: localeLabel.fr,
			lang: langTag.fr,
			href: `/fr${baseSlugPath}`,
		},
		{
			code: 'es' as const,
			label: localeLabel.es,
			lang: langTag.es,
			href: `/es${baseSlugPath}`,
		},
	]);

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

	<footer
		class="mx-auto max-w-[1380px] border-t border-border/70 px-4 py-6 md:px-6"
	>
		<div class="flex items-center justify-end">
			<LanguageSwitcher
				currentLocale="en"
				options={languageOptions}
				ariaLabel="Language"
			/>
		</div>
	</footer>
</div>

<DocsSearchModal bind:open={searchOpen} />
