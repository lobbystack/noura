<script lang="ts">
	import * as Sheet from '$lib/components/ui/sheet';
	import { Separator } from '$lib/components/ui/separator';
	import type { DocTab, TabNav } from '$lib/docs-types';
	import { cn } from '$lib/utils';

	let {
		tabs,
		activeTab,
		currentPath,
		mobileOpen = $bindable(false),
	}: {
		tabs: ReadonlyArray<TabNav>;
		activeTab: DocTab | null;
		currentPath: string;
		mobileOpen?: boolean;
	} = $props();

	const normalizedPath = $derived(
		currentPath.endsWith('/') ? currentPath : `${currentPath}/`,
	);

	const desktopTab = $derived(tabs.find((tab) => tab.id === activeTab) ?? null);

	const visibleDesktopTabs = $derived(
		desktopTab && desktopTab.groups.length > 0
			? [desktopTab]
			: tabs.filter((tab) => tab.groups.length > 0),
	);
</script>

{#snippet navLinks(list: ReadonlyArray<TabNav>, onSelect?: () => void)}
	<div class="flex flex-col gap-6">
		{#each list as tab (tab.id)}
			{#if tab.groups.length > 0}
				<div class="flex flex-col gap-4">
					{#if list.length > 1}
						<a
							href={tab.href}
							onclick={onSelect}
							class="text-[12px] font-bold tracking-[0.04em] text-brand uppercase no-underline hover:underline"
						>
							{tab.label}
						</a>
					{/if}
					{#each tab.groups as group (group.label)}
						<div class="flex flex-col gap-1">
							<p
								class="m-0 px-2.5 pb-1 text-[12px] font-semibold text-foreground"
							>
								{group.label}
							</p>
							<ul class="m-0 flex list-none flex-col gap-0.5 p-0">
								{#each group.items as item (item.href)}
									{@const active = normalizedPath === item.href}
									<li>
										<a
											href={item.href}
											onclick={onSelect}
											aria-current={active ? 'page' : undefined}
											class={cn(
												'block rounded-[6px] px-2.5 py-1.5 text-[13.5px] leading-snug no-underline transition-colors',
												active
													? 'bg-secondary font-semibold text-brand'
													: 'font-normal text-muted-foreground hover:bg-muted hover:text-foreground',
											)}
										>
											{item.navLabel}
										</a>
									</li>
								{/each}
							</ul>
						</div>
					{/each}
				</div>
			{/if}
		{/each}
	</div>
{/snippet}

<aside
	class="hidden w-[256px] shrink-0 border-r border-border lg:block"
	aria-label="Documentation sidebar"
>
	<div
		class="sticky top-14 max-h-[calc(100vh-3.5rem)] overflow-y-auto px-4 py-7"
	>
		{#if visibleDesktopTabs.length > 0}
			{@render navLinks(visibleDesktopTabs)}
		{:else}
			<div class="flex flex-col gap-2 px-2.5">
				<p class="m-0 text-[12px] font-semibold text-foreground">Sections</p>
				<ul class="m-0 flex list-none flex-col gap-0.5 p-0">
					{#each tabs as tab (tab.id)}
						<li>
							<a
								href={tab.href}
								class="block rounded-[6px] px-2.5 py-1.5 text-[13.5px] text-muted-foreground no-underline transition-colors hover:bg-muted hover:text-foreground"
							>
								{tab.label}
							</a>
						</li>
					{/each}
				</ul>
			</div>
		{/if}

		<Separator class="my-6" />

		<nav class="flex flex-col gap-1 px-2.5" aria-label="Quick links">
			<a
				href="/docs/"
				class={cn(
					'rounded-[6px] py-1 text-[13px] no-underline transition-colors',
					normalizedPath === '/docs/'
						? 'font-semibold text-brand'
						: 'text-muted-foreground hover:text-foreground',
				)}
			>
				All docs
			</a>
			<a
				href="/"
				class="rounded-[6px] py-1 text-[13px] text-muted-foreground no-underline transition-colors hover:text-foreground"
			>
				noura.app
			</a>
		</nav>
	</div>
</aside>

<Sheet.Root bind:open={mobileOpen}>
	<Sheet.Content side="left" class="w-80 overflow-y-auto p-0">
		<Sheet.Header class="border-b border-border px-5 py-4">
			<Sheet.Title class="text-base font-bold tracking-tight">
				Documentation
			</Sheet.Title>
			<Sheet.Description class="sr-only">
				Browse documentation sections and guides.
			</Sheet.Description>
		</Sheet.Header>

		<nav class="flex flex-col gap-5 px-4 py-5" aria-label="Mobile docs menu">
			<div class="flex flex-col gap-1">
				{#each tabs as tab (tab.id)}
					{@const tabActive = activeTab === tab.id}
					<a
						href={tab.href}
						onclick={() => (mobileOpen = false)}
						class={cn(
							'rounded-[6px] px-2.5 py-1.5 text-[14px] no-underline transition-colors',
							tabActive
								? 'bg-secondary font-semibold text-brand'
								: 'font-medium text-foreground hover:bg-muted',
						)}
					>
						{tab.label}
					</a>
				{/each}
			</div>

			{#if tabs.some((tab) => tab.groups.length > 0)}
				<Separator />
				{@render navLinks(tabs, () => (mobileOpen = false))}
			{/if}
		</nav>
	</Sheet.Content>
</Sheet.Root>
