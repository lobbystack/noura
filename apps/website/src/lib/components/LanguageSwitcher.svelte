<script lang="ts">
	import { tick } from 'svelte';
	import type { Locale } from '$lib/i18n';
	import { cn } from '$lib/utils';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import ChevronDownIcon from '$lib/components/icons/chevron-down.svelte';

	export interface LanguageOption {
		code: Locale;
		label: string;
		lang: string;
		href: string;
	}

	let {
		currentLocale,
		options,
		ariaLabel,
		direction = 'up',
		align = 'right',
		class: className = '',
	}: {
		currentLocale: Locale;
		options: ReadonlyArray<LanguageOption>;
		ariaLabel: string;
		direction?: 'up' | 'down';
		align?: 'left' | 'right';
		class?: string;
	} = $props();

	const menuId = $props.id();

	let open = $state(false);
	let rootEl = $state<HTMLDivElement | null>(null);
	let triggerEl = $state<HTMLButtonElement | null>(null);
	let menuEl = $state<HTMLDivElement | null>(null);

	const current = $derived(
		options.find((item) => item.code === currentLocale) ?? options[0],
	);

	function getOptionLinks(): HTMLAnchorElement[] {
		if (!menuEl) return [];
		return Array.from(menuEl.querySelectorAll<HTMLAnchorElement>('[role="option"]'));
	}

	async function openMenu(focusTarget: 'active' | 'first' | 'last' = 'active') {
		open = true;
		await tick();
		const links = getOptionLinks();
		if (links.length === 0) return;
		if (focusTarget === 'first') {
			links[0].focus();
		} else if (focusTarget === 'last') {
			links.at(-1)?.focus();
		} else {
			const activeIndex = options.findIndex((o) => o.code === currentLocale);
			(links[activeIndex >= 0 ? activeIndex : 0] ?? links[0]).focus();
		}
	}

	function closeMenu(restoreFocus = false) {
		open = false;
		if (restoreFocus) {
			triggerEl?.focus();
		}
	}

	function toggleMenu() {
		if (open) {
			closeMenu();
		} else {
			open = true;
		}
	}

	function handleTriggerKeydown(event: KeyboardEvent) {
		if (event.key === 'ArrowUp') {
			event.preventDefault();
			void openMenu('last');
		} else if (event.key === 'ArrowDown') {
			event.preventDefault();
			void openMenu('first');
		} else if (event.key === 'Escape' && open) {
			event.preventDefault();
			closeMenu();
		}
	}

	function handleMenuKeydown(event: KeyboardEvent) {
		const links = getOptionLinks();
		if (links.length === 0) return;
		const currentIndex = links.indexOf(document.activeElement as HTMLAnchorElement);

		if (event.key === 'Escape') {
			event.preventDefault();
			closeMenu(true);
		} else if (event.key === 'ArrowDown') {
			event.preventDefault();
			const next = currentIndex < 0 ? 0 : (currentIndex + 1) % links.length;
			links[next].focus();
		} else if (event.key === 'ArrowUp') {
			event.preventDefault();
			const prev =
				currentIndex < 0
					? links.length - 1
					: (currentIndex - 1 + links.length) % links.length;
			links[prev].focus();
		} else if (event.key === 'Home') {
			event.preventDefault();
			links[0].focus();
		} else if (event.key === 'End') {
			event.preventDefault();
			links.at(-1)?.focus();
		}
	}

	function handleWindowClick(event: MouseEvent) {
		if (!open || !rootEl) return;
		if (event.target instanceof Node && !rootEl.contains(event.target)) {
			closeMenu();
		}
	}

	function handleWindowKeydown(event: KeyboardEvent) {
		if (!open || event.key !== 'Escape') return;
		event.preventDefault();
		const restoreFocus =
			document.activeElement instanceof Node &&
			rootEl?.contains(document.activeElement);
		closeMenu(Boolean(restoreFocus));
	}

	function handleFocusOut(event: FocusEvent) {
		if (!open || !rootEl) return;
		const next = event.relatedTarget;
		if (next instanceof Node && rootEl.contains(next)) return;
		closeMenu();
	}
</script>

<svelte:window onclick={handleWindowClick} onkeydown={handleWindowKeydown} />

{#snippet flagBadge(code: Locale)}
	<span class="flag-badge" aria-hidden="true">
		{#if code === 'en'}
			<svg viewBox="0 0 20 20" class="size-full" aria-hidden="true">
				<rect width="20" height="20" fill="#ffffff" />
				<rect y="0" width="20" height="2.2" fill="#d22f3c" />
				<rect y="4.4" width="20" height="2.2" fill="#d22f3c" />
				<rect y="8.8" width="20" height="2.2" fill="#d22f3c" />
				<rect y="13.2" width="20" height="2.2" fill="#d22f3c" />
				<rect y="17.6" width="20" height="2.4" fill="#d22f3c" />
				<rect width="10.2" height="11" fill="#234890" />
				<circle cx="2.5" cy="2.6" r="0.7" fill="#ffffff" />
				<circle cx="5.2" cy="2.6" r="0.7" fill="#ffffff" />
				<circle cx="7.9" cy="2.6" r="0.7" fill="#ffffff" />
				<circle cx="3.85" cy="5.4" r="0.7" fill="#ffffff" />
				<circle cx="6.55" cy="5.4" r="0.7" fill="#ffffff" />
				<circle cx="2.5" cy="8.2" r="0.7" fill="#ffffff" />
				<circle cx="5.2" cy="8.2" r="0.7" fill="#ffffff" />
				<circle cx="7.9" cy="8.2" r="0.7" fill="#ffffff" />
			</svg>
		{:else if code === 'fr'}
			<svg viewBox="0 0 20 20" class="size-full" aria-hidden="true">
				<rect width="6.7" height="20" x="0" fill="#214694" />
				<rect width="6.6" height="20" x="6.7" fill="#ffffff" />
				<rect width="6.7" height="20" x="13.3" fill="#d6313e" />
			</svg>
		{:else}
			<svg viewBox="0 0 20 20" class="size-full" aria-hidden="true">
				<rect width="20" height="5" y="0" fill="#c7282f" />
				<rect width="20" height="10" y="5" fill="#f3c422" />
				<rect width="20" height="5" y="15" fill="#c7282f" />
				<rect x="5.4" y="8" width="2.4" height="3.6" rx="1" fill="#b43a2f" />
				<rect x="5.9" y="8.8" width="1.4" height="1.8" rx="0.4" fill="#e6b235" />
			</svg>
		{/if}
	</span>
{/snippet}

<div
	bind:this={rootEl}
	class={cn('relative inline-flex', className)}
	onfocusout={handleFocusOut}
>
	<button
		bind:this={triggerEl}
		type="button"
		class="switcher-trigger group"
		data-open={open ? 'true' : undefined}
		aria-haspopup="listbox"
		aria-expanded={open}
		aria-controls={menuId}
		aria-label={`${ariaLabel}: ${current.label}`}
		onclick={toggleMenu}
		onkeydown={handleTriggerKeydown}
	>
		<span class="switcher-segment switcher-label">
			{@render flagBadge(current.code)}
			<span class="truncate">{current.label}</span>
		</span>
		<span class="switcher-segment switcher-chevron" aria-hidden="true">
			<ChevronDownIcon
				class={cn(
					'size-3.5 transition-transform duration-150',
					open && 'rotate-180',
				)}
			/>
		</span>
	</button>

	{#if open}
		<div
			bind:this={menuEl}
			id={menuId}
			role="listbox"
			aria-label={ariaLabel}
			tabindex="-1"
			onkeydown={handleMenuKeydown}
			class={cn(
				'switcher-menu absolute z-50 min-w-full rounded-xl border border-border bg-popover p-1.5',
				direction === 'up' ? 'bottom-[calc(100%+8px)]' : 'top-[calc(100%+8px)]',
				align === 'right' ? 'right-0' : 'left-0',
			)}
		>
			{#each options as item (item.code)}
				{@const selected = item.code === currentLocale}
				<a
					role="option"
					aria-selected={selected}
					href={item.href}
					hreflang={item.lang}
					lang={item.lang}
					onclick={() => closeMenu()}
					class={cn(
						'flex items-center justify-between gap-3 rounded-lg px-2.5 py-2 text-[13px] font-semibold whitespace-nowrap no-underline transition-colors',
						selected
							? 'bg-secondary text-secondary-foreground'
							: 'text-foreground/80 hover:bg-muted hover:text-foreground',
					)}
				>
					<span class="inline-flex items-center gap-2.5">
						{@render flagBadge(item.code)}
						<span>{item.label}</span>
					</span>
					{#if selected}
						<CheckIcon class="size-3.5 shrink-0 text-brand" />
					{/if}
				</a>
			{/each}
		</div>
	{/if}
</div>

<style>
	.switcher-trigger {
		display: inline-flex;
		align-items: center;
		gap: 2px;
		padding: 0;
		border: 0;
		border-radius: 8px;
		background: transparent;
		cursor: pointer;
		appearance: none;
	}
	.switcher-trigger:focus-visible {
		outline: 2px solid var(--ring);
		outline-offset: 2px;
	}
	.switcher-segment {
		display: inline-flex;
		align-items: center;
		height: 36px;
		background: color-mix(in srgb, var(--lavender-light) 58%, var(--muted));
		color: color-mix(in srgb, var(--foreground) 85%, transparent);
		font-size: 13px;
		font-weight: 600;
		line-height: 1;
		transition:
			background-color 150ms ease,
			color 150ms ease;
	}
	.switcher-trigger:hover .switcher-segment,
	.switcher-trigger[data-open='true'] .switcher-segment {
		background: color-mix(in srgb, var(--lavender-light) 88%, var(--muted));
		color: var(--foreground);
	}
	:global(.dark) .switcher-segment {
		background: var(--secondary);
		color: var(--foreground);
	}
	:global(.dark) .switcher-trigger:hover .switcher-segment,
	:global(.dark) .switcher-trigger[data-open='true'] .switcher-segment {
		background: var(--accent);
	}
	.switcher-label {
		min-width: 134px;
		gap: 10px;
		padding: 0 14px 0 11px;
		border-radius: 8px 3px 3px 8px;
	}
	.switcher-chevron {
		justify-content: center;
		width: 36px;
		border-radius: 3px 8px 8px 3px;
		color: var(--muted-foreground);
	}
	.switcher-trigger:hover .switcher-chevron,
	.switcher-trigger[data-open='true'] .switcher-chevron {
		color: var(--foreground);
	}
	.flag-badge {
		position: relative;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 18px;
		height: 18px;
		flex-shrink: 0;
		overflow: hidden;
		border-radius: 9999px;
	}
	.flag-badge::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: 9999px;
		pointer-events: none;
		box-shadow: inset 0 0 0 1px rgba(15, 15, 16, 0.12);
	}
	:global(.dark) .flag-badge::after {
		box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.18);
	}
	.switcher-menu {
		box-shadow:
			0 12px 32px rgba(22, 22, 26, 0.08),
			0 2px 6px rgba(22, 22, 26, 0.04);
		animation: switcher-in 120ms ease-out;
	}
	:global(.dark) .switcher-menu {
		box-shadow:
			0 16px 36px rgba(0, 0, 0, 0.48),
			0 2px 8px rgba(0, 0, 0, 0.28);
	}
	@keyframes switcher-in {
		from {
			opacity: 0;
			transform: translateY(4px);
		}
		to {
			opacity: 1;
			transform: translateY(0);
		}
	}
</style>
