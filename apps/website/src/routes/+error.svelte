<script lang="ts">
	import { page } from '$app/state';
	import NotFoundView from '$lib/components/NotFoundView.svelte';
</script>

<NotFoundView status={page.status} />
