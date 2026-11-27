<script lang="ts">
	import { resolve } from '$app/paths';
	import { siteConfig } from '$lib/site-config';
	import { openCookieSettings } from '$lib/cookie-consent.svelte';

	const legal = siteConfig.legal;
</script>

<footer>
	<div class="footer-brand">
		<span class="wordmark">noura</span>
		<p>The open workspace for humans and AI.</p>
	</div>
	<div class="footer-links">
		<nav aria-label="Product">
			<p>Product</p>
			<a href={resolve('/#download')}>Download</a>
			<a href={resolve('/pricing/')}>Pricing</a>
			<a href={siteConfig.githubUrl}>GitHub</a>
			<a href={siteConfig.releasesUrl}>Releases</a>
			<a href={`${siteConfig.githubUrl}/blob/main/SECURITY.md`}>Security</a>
		</nav>
		<nav aria-label="Support">
			<p>Support</p>
			<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>
			<a href={`${siteConfig.githubUrl}/issues`}>Report an issue</a>
			<a href={siteConfig.selfHostingUrl}>Self-hosting</a>
		</nav>
		<nav aria-label="Legal">
			<p>Legal</p>
			<a href={resolve('/terms/')}>Terms and conditions</a>
			<a href={resolve('/terms/#refunds')}>Refund policy</a>
			<a href={resolve('/privacy/')}>Privacy policy</a>
			<a href={resolve('/cookies/')}>Cookie policy</a>
			<button type="button" onclick={openCookieSettings}>Cookie settings</button
			>
			<a href={`${siteConfig.githubUrl}/blob/main/LICENSE`}>MIT license</a>
		</nav>
	</div>
	<p class="copyright">
		© {new Date().getFullYear()}
		{legal.entity}, {legal.address}. The noura app is free and open source.
	</p>
</footer>

<style>
	footer {
		margin: 0 24px 24px;
		padding: 48px;
		border-radius: 28px;
		background: #f6f5f8;
		display: grid;
		grid-template-columns: 1fr auto;
		gap: 40px 70px;
	}
	.wordmark {
		display: block;
		font-size: 22px;
		font-weight: 780;
		line-height: 1;
		letter-spacing: -0.045em;
	}
	.footer-brand p {
		margin: 12px 0 0;
		color: #6f6d76;
		font-size: 14px;
	}
	.footer-links {
		display: flex;
		gap: 72px;
	}
	nav {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 12px;
	}
	nav p {
		margin: 0 0 4px;
		color: #86848c;
		font-size: 13px;
		font-weight: 650;
	}
	nav a,
	nav button {
		padding: 0;
		border: 0;
		background: none;
		color: #3c3b41;
		text-decoration: none;
		font-size: 14px;
		font-weight: 620;
		cursor: pointer;
	}
	nav a:hover,
	nav button:hover {
		color: var(--ink);
	}
	.copyright {
		grid-column: 1/-1;
		margin: 0;
		padding-top: 24px;
		border-top: 1px solid #e0dfe4;
		color: #86848c;
		font-size: 13px;
	}
	@media (max-width: 900px) {
		footer {
			margin: 0 10px 10px;
			grid-template-columns: 1fr;
		}
	}
	@media (max-width: 600px) {
		footer {
			padding: 32px 24px;
		}
		.footer-links {
			flex-wrap: wrap;
			gap: 40px 48px;
		}
	}
</style>
