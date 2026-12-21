<script lang="ts">
	import type { Locale } from '$lib/i18n';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import FolderIcon from '$lib/components/icons/folder.svelte';
	import FileTextIcon from '$lib/components/icons/file-text.svelte';
	import LockIcon from '$lib/components/icons/lock.svelte';
	import MessageSquareIcon from '$lib/components/icons/message-square.svelte';
	import OrbIcon from '$lib/components/icons/orb.svelte';
	import ShieldCheckIcon from '$lib/components/icons/shield-check.svelte';

	export type BentoVisualName = 'orbs' | 'markdown' | 'teams' | 'plugins';

	let {
		name,
		locale = 'en',
	}: {
		name: BentoVisualName;
		locale?: Locale;
	} = $props();

	const copyByLocale = {
		en: {
			orbTitle: 'Daily briefing',
			orbStep1: 'Checked 14 tasks in Tasks/',
			orbStep2: 'Created Tasks/OpenProfit backups.md',
			orbWait: 'Waiting for approval',
			orbHold: 'Hold',
			orbApprove: 'Approve',
			mdFolder: 'Workspace/',
			mdTitle: '# OpenProfit backups',
			mdMeta: 'Owner: Maya · Due: Today',
			mdDone: 'Check overnight backup log',
			mdTodo: 'Verify snapshot checksum',
			mdFooter: 'Plain .md · edited by Maya and Daily briefing',
			teamName: 'Acme Ops',
			teamBadge: 'End-to-end encrypted',
			teamOwner: 'Owner',
			teamEditor: 'Editor',
			teamFooterLeft: 'Up to 20 members · 1 owner plan',
			teamFooterRight: 'Ciphertext only',
			plugins: ['Tasks', 'Projects', 'Chat', 'Orbs'] as const,
			pluginPrompt: 'Build an invoice tracker plugin',
			pluginBadge: 'Staged',
		},
		fr: {
			orbTitle: 'Point du matin',
			orbStep1: '14 tâches vérifiées dans Tasks/',
			orbStep2: 'Créé Tasks/Sauvegardes OpenProfit.md',
			orbWait: 'En attente d’approbation',
			orbHold: 'Mettre en pause',
			orbApprove: 'Approuver',
			mdFolder: 'Espace/',
			mdTitle: '# Sauvegardes OpenProfit',
			mdMeta: 'Responsable : Maya · Aujourd’hui',
			mdDone: 'Vérifier le journal de nuit',
			mdTodo: 'Valider l’empreinte de copie',
			mdFooter: 'Fichier .md · modifié par Maya et Point du matin',
			teamName: 'Opérations Acme',
			teamBadge: 'Chiffré de bout en bout',
			teamOwner: 'Propriétaire',
			teamEditor: 'Édition',
			teamFooterLeft: 'Jusqu’à 20 membres · 1 forfait',
			teamFooterRight: 'Texte chiffré seul',
			plugins: ['Tâches', 'Projets', 'Chat', 'Orbs'] as const,
			pluginPrompt: 'Crée une extension de suivi des factures',
			pluginBadge: 'Prête',
		},
		es: {
			orbTitle: 'Resumen diario',
			orbStep1: '14 tareas revisadas en Tasks/',
			orbStep2: 'Creado Tasks/Respaldos OpenProfit.md',
			orbWait: 'Esperando tu aprobación',
			orbHold: 'Pausar',
			orbApprove: 'Aprobar',
			mdFolder: 'Carpeta/',
			mdTitle: '# Respaldos OpenProfit',
			mdMeta: 'Responsable: Maya · Hoy',
			mdDone: 'Revisar registro nocturno',
			mdTodo: 'Verificar suma de control',
			mdFooter: 'Archivo .md · editado por Maya y Resumen diario',
			teamName: 'Operaciones Acme',
			teamBadge: 'Cifrado de extremo a extremo',
			teamOwner: 'Titular',
			teamEditor: 'Edición',
			teamFooterLeft: 'Hasta 20 miembros · 1 plan',
			teamFooterRight: 'Solo texto cifrado',
			plugins: ['Tareas', 'Proyectos', 'Chat', 'Orbs'] as const,
			pluginPrompt: 'Crea un plugin para seguir facturas',
			pluginBadge: 'Listo',
		},
	} as const;

	const t = $derived(copyByLocale[locale]);
</script>

{#if name === 'orbs'}
	<div
		class="flex w-full max-w-[390px] flex-col gap-2.5 rounded-2xl border border-[#262228]/[0.08] bg-background p-4 text-left shadow-[0_12px_32px_-12px_rgba(38,34,40,0.12)]"
		aria-hidden="true"
	>
		<div class="flex items-center justify-between gap-2">
			<span class="inline-flex items-center gap-2 text-xs font-semibold text-foreground">
				<span
					class="flex size-6 items-center justify-center rounded-lg bg-[#f4f2ff] text-brand"
				>
					<OrbIcon class="size-3.5" />
				</span>
				<span>{t.orbTitle}</span>
			</span>
			<span
				class="rounded-md border border-border bg-card px-2 py-0.5 font-mono text-[11px] font-medium text-muted-foreground"
			>
				08:00
			</span>
		</div>

		<div class="relative ml-2.5 flex flex-col gap-1.5 border-l border-border pl-3.5">
			<div class="flex items-center gap-2 text-[11.5px] text-muted-foreground">
				<span
					class="flex size-4 shrink-0 items-center justify-center rounded-full bg-[#1e8a5e]/12 text-[#1e8a5e]"
				>
					<CheckIcon class="size-2.5" />
				</span>
				<span class="truncate">{t.orbStep1}</span>
			</div>
			<div class="flex items-center gap-2 text-[11.5px] text-foreground">
				<span
					class="flex size-4 shrink-0 items-center justify-center rounded-full bg-[#1e8a5e]/12 text-[#1e8a5e]"
				>
					<CheckIcon class="size-2.5" />
				</span>
				<span class="truncate font-medium">{t.orbStep2}</span>
			</div>
		</div>

		<div
			class="flex items-center justify-between gap-2 rounded-xl border border-brand/20 bg-[#f6f5ff] px-3 py-2"
		>
			<span class="inline-flex min-w-0 items-center gap-1.5 text-[11.5px] font-medium text-[#4f4cc4]">
				<ShieldCheckIcon class="size-3.5 shrink-0 text-brand" />
				<span class="truncate">{t.orbWait}</span>
			</span>
			<span class="flex shrink-0 items-center gap-1.5">
				<span
					class="rounded-md border border-border bg-background px-2 py-0.5 text-[10.5px] font-semibold text-muted-foreground"
				>
					{t.orbHold}
				</span>
				<span
					class="rounded-md bg-brand px-2 py-0.5 text-[10.5px] font-semibold text-white"
				>
					{t.orbApprove}
				</span>
			</span>
		</div>
	</div>
{:else if name === 'markdown'}
	<div
		class="flex w-full max-w-[390px] flex-col overflow-hidden rounded-2xl border border-[#262228]/[0.08] bg-background text-left shadow-[0_12px_32px_-12px_rgba(38,34,40,0.12)]"
		aria-hidden="true"
	>
		<div class="grid grid-cols-[0.9fr_1.15fr] divide-x divide-border">
			<div class="flex flex-col gap-1 bg-[#fafafc] p-3">
				<span class="mb-1 inline-flex items-center gap-1.5 text-[11px] font-semibold text-muted-foreground">
					<FolderIcon class="size-3.5" />
					<span>{t.mdFolder}</span>
				</span>
				<span class="inline-flex items-center gap-1.5 rounded-md px-1.5 py-1 text-[11px] text-muted-foreground">
					<FileTextIcon class="size-3 shrink-0" />
					<span class="truncate">Notes/Roadmap.md</span>
				</span>
				<span
					class="inline-flex items-center gap-1.5 rounded-md bg-[#efedff] px-1.5 py-1 text-[11px] font-semibold text-foreground"
				>
					<FileTextIcon class="size-3 shrink-0 text-brand" />
					<span class="truncate">Tasks/Backups.md</span>
				</span>
				<span class="inline-flex items-center gap-1.5 rounded-md px-1.5 py-1 text-[11px] text-muted-foreground">
					<FileTextIcon class="size-3 shrink-0" />
					<span class="truncate">Orbs/Memory.md</span>
				</span>
			</div>

			<div class="flex flex-col gap-1.5 p-3 font-mono text-[10.5px] leading-relaxed">
				<span class="font-semibold text-foreground">{t.mdTitle}</span>
				<span class="text-[10px] text-brand">{t.mdMeta}</span>
				<span class="truncate text-muted-foreground">[x] {t.mdDone}</span>
				<span class="truncate text-foreground">[ ] {t.mdTodo}</span>
			</div>
		</div>
		<div class="border-t border-border bg-card px-3 py-1.5 text-[10.5px] text-muted-foreground">
			{t.mdFooter}
		</div>
	</div>
{:else if name === 'teams'}
	<div
		class="flex w-full max-w-[390px] flex-col gap-2.5 rounded-2xl border border-[#262228]/[0.08] bg-background p-4 text-left shadow-[0_12px_32px_-12px_rgba(38,34,40,0.12)]"
		aria-hidden="true"
	>
		<div class="flex items-center justify-between gap-2">
			<span class="inline-flex items-center gap-2 text-xs font-semibold text-foreground">
				<span
					class="flex size-6 items-center justify-center rounded-lg bg-[#f4f2ff] text-brand"
				>
					<LockIcon class="size-3.5" />
				</span>
				<span>{t.teamName}</span>
			</span>
			<span
				class="rounded-full bg-[#f4f2ff] px-2.5 py-0.5 text-[10.5px] font-semibold text-[#4f4cc4]"
			>
				{t.teamBadge}
			</span>
		</div>

		<div class="flex flex-col divide-y divide-border/80">
			<div class="flex items-center justify-between py-1.5 text-[11.5px]">
				<span class="flex items-center gap-2">
					<span
						class="flex size-5 items-center justify-center rounded-full bg-primary text-[10px] font-bold text-primary-foreground"
					>
						M
					</span>
					<span class="font-medium text-foreground">Maya</span>
					<span class="text-muted-foreground">· {t.teamOwner}</span>
				</span>
				<span class="font-mono text-[10.5px] text-muted-foreground">macOS</span>
			</div>
			<div class="flex items-center justify-between py-1.5 text-[11.5px]">
				<span class="flex items-center gap-2">
					<span
						class="flex size-5 items-center justify-center rounded-full bg-[#efedff] text-[10px] font-bold text-brand"
					>
						T
					</span>
					<span class="font-medium text-foreground">Theo</span>
					<span class="text-muted-foreground">· {t.teamEditor}</span>
				</span>
				<span class="font-mono text-[10.5px] text-muted-foreground">Linux</span>
			</div>
			<div class="flex items-center justify-between py-1.5 text-[11.5px]">
				<span class="flex items-center gap-2">
					<span
						class="flex size-5 items-center justify-center rounded-full bg-muted text-[10px] font-bold text-foreground"
					>
						S
					</span>
					<span class="font-medium text-foreground">Sara</span>
					<span class="text-muted-foreground">· {t.teamEditor}</span>
				</span>
				<span class="font-mono text-[10.5px] text-muted-foreground">Windows</span>
			</div>
		</div>

		<div class="flex items-center justify-between border-t border-border pt-2 text-[10.5px] text-muted-foreground">
			<span>{t.teamFooterLeft}</span>
			<span class="font-medium text-foreground">{t.teamFooterRight}</span>
		</div>
	</div>
{:else}
	<div
		class="flex w-full max-w-[390px] flex-col gap-3 rounded-2xl border border-[#262228]/[0.08] bg-background p-4 text-left shadow-[0_12px_32px_-12px_rgba(38,34,40,0.12)]"
		aria-hidden="true"
	>
		<div class="grid grid-cols-2 gap-2">
			{#each t.plugins as label (label)}
				<div
					class="flex items-center justify-between rounded-xl border border-border bg-[#fafafc] px-3 py-2"
				>
					<span class="text-xs font-medium text-foreground">{label}</span>
					<span class="flex h-4 w-7 items-center justify-end rounded-full bg-brand p-0.5">
						<span class="size-3 rounded-full bg-white shadow-xs"></span>
					</span>
				</div>
			{/each}
		</div>

		<div
			class="flex items-center justify-between gap-2 rounded-xl border border-brand/20 bg-[#f6f5ff] px-3 py-2"
		>
			<span class="inline-flex min-w-0 items-center gap-2 text-[11.5px] font-medium text-foreground">
				<MessageSquareIcon class="size-3.5 shrink-0 text-brand" />
				<span class="truncate">{t.pluginPrompt}</span>
			</span>
			<span
				class="shrink-0 rounded-md bg-background px-2 py-0.5 text-[10.5px] font-semibold text-brand ring-1 ring-brand/20"
			>
				{t.pluginBadge}
			</span>
		</div>
	</div>
{/if}
