<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';

	const notFound = $derived(page.status === 404);
	const heading = $derived(
		notFound ? 'Page not found' : 'Something went wrong',
	);
</script>

<svelte:head>
	<title>{heading} · noura</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<main id="main" class="error">
	<p class="kicker">{page.status}</p>
	<h1>{heading}</h1>
	<p><a href={resolve('/')}>Go to the homepage</a></p>
</main>

<style>
	.error {
		max-width: 760px;
		min-height: 50vh;
		margin: 0 auto;
		padding: 120px 24px;
	}
	.kicker {
		margin: 0 0 16px;
		color: #6663d8;
		font-size: 14px;
		font-weight: 720;
	}
	h1 {
		margin: 0 0 24px;
		font-size: clamp(40px, 4.6vw, 62px);
		line-height: 1.05;
		letter-spacing: -0.05em;
		font-weight: 560;
	}
	a {
		color: #4f4cc4;
		font-weight: 650;
	}
</style>
