<script lang="ts">
	import { resolve } from '$app/paths';
	import LegalPage from '$lib/components/LegalPage.svelte';
	import { siteConfig } from '$lib/site-config';

	const legal = siteConfig.legal;
	const processor = legal.paymentProcessor;
</script>

<LegalPage
	title="Terms and conditions"
	description="The rules for using the noura website, the desktop app, and noura sync, including subscriptions and refunds."
	path="terms/"
>
	<p class="note">
		The noura app is free, open source, and in early alpha. Keep backups of your
		files. Sync is optional. Paid sync plans renew until you cancel, and you can
		get a refund within 14 days of any charge.
	</p>

	<h2 id="agreement">1. Agreement</h2>
	<p>
		These terms form an agreement between you and {legal.entity} ("noura", "we", "us"),
		based in {legal.address}. They cover the noura.app website, the noura
		desktop app you download from us, and noura sync, the hosted sync service at
		sync.noura.app. By using any of them, you accept these terms. If you don't
		accept them, don't use them.
	</p>

	<h2 id="license">2. The software license</h2>
	<p>
		The noura source code, including the sync server, is available under the
		<a href={`${siteConfig.githubUrl}/blob/main/LICENSE`}>MIT license</a>. That
		license governs how you may use, copy, change, and share the code. These
		terms don't limit your rights under it. They add rules for the website, for
		the builds we publish, and for the sync service we run.
	</p>

	<h2 id="alpha">3. Alpha software</h2>
	<p>
		We're still building noura. Features may change, break, or disappear, and
		bugs may affect your files. Keep your own backups. The app stores your
		workspace as ordinary files, so any backup tool you already use will work.
	</p>

	<h2 id="updates">4. Updates</h2>
	<p>
		The desktop app checks for new versions and downloads them in the
		background. It installs an update only after you choose to restart. We sign
		every update, and the app refuses updates without a valid signature. The
		Linux <code>.deb</code> package doesn't update itself. Install new versions from
		the website.
	</p>

	<h2 id="content">5. Your content</h2>
	<p>
		You own everything you create in noura. We claim no rights to it. When you
		turn on sync, your devices encrypt your workspace before they upload it, and
		we store only that encrypted copy, which we can't read. You're responsible
		for the content you keep in your workspace, for who you invite to it, and
		for what you choose to send to AI providers or other tools.
	</p>

	<h2 id="accounts">6. Your sync account</h2>
	<p>
		The app needs no account. Sync needs one. You sign in with an email address,
		plus a passkey or email sign-in links. An account is for one person. Keep
		your email and your devices secure, because anyone who controls them can
		reach your account.
	</p>
	<p>
		Only your devices hold the keys to your synced data. If you lose every
		device and your recovery kit, we can't decrypt your synced data for you.
		Your files stay on any computer that still has them.
	</p>

	<h2 id="subscriptions">7. Sync plans and subscriptions</h2>
	<p>
		Sync has a Free plan and paid plans. The <a href={resolve('/pricing/')}
			>pricing page</a
		> lists each plan's price, billing periods, and limits. Prices are in US dollars,
		per person.
	</p>
	<ul>
		<li>
			<strong>Billing periods.</strong> You pay for a paid plan monthly or yearly.
			We charge you when the subscription starts, then at the start of each new period.
		</li>
		<li>
			<strong>Automatic renewal.</strong> Your subscription renews for the same period
			at the then-current price until you cancel. By subscribing, you authorize a
			charge for each renewal.
		</li>
		<li>
			<strong>Taxes.</strong> Sales tax or VAT is added at checkout where it applies,
			based on where you live.
		</li>
		<li>
			<strong>Price changes.</strong> If we change the price of your plan, we'll email
			you at least 30 days before the new price applies. The change takes effect at
			your next renewal after that notice. If you don't want the new price, cancel
			before then.
		</li>
		<li>
			<strong>Changing plans.</strong> You can upgrade or move to another billing
			period from your account. Checkout shows what you'll pay before you confirm.
		</li>
	</ul>

	<h2 id="seller">8. Who sells your subscription</h2>
	<p>
		{processor} processes our orders as merchant of record. That means {processor}
		sells you the subscription, takes your payment, charges any sales tax or VAT,
		and sends your invoices and receipts. We provide the sync service itself and remain
		responsible for it.
	</p>
	<p>
		When you buy a plan, {processor}'s
		<a href={legal.paymentProcessorTermsUrl}>buyer terms</a> also apply to the purchase.
		If they conflict with these terms about the sync service, these terms apply. Nothing
		in either limits your rights under consumer protection law.
	</p>

	<h2 id="cancellation">9. Cancellation</h2>
	<p>
		You can cancel a paid plan at any time from your account at sync.noura.app,
		or by emailing <a href={`mailto:${legal.contactEmail}`}
			>{legal.contactEmail}</a
		>. You keep the plan until the end of the period you paid for. Your account
		then moves to the Free plan, and we don't charge you again.
	</p>

	<h2 id="refunds">10. Refunds</h2>
	<p>
		You can get a full refund of any charge, the first one or a renewal, if you
		ask within 14 days of that charge. Email <a
			href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a
		> from the address on your account. You don't need to give a reason.
	</p>
	<ul>
		<li>
			We issue refunds through {processor}, to the payment method you used,
			including the tax you paid on that charge. Your bank may take a few days
			to show it.
		</li>
		<li>
			When we refund a charge, the paid period it covered ends and your account
			moves to the Free plan.
		</li>
		<li>
			After 14 days, we don't refund the rest of a period, but you can cancel so
			the plan doesn't renew.
		</li>
		<li>
			If we end your paid plan for a reason that isn't your breach of these
			terms, we refund the unused part of the period you paid for.
		</li>
	</ul>
	<p>
		This policy doesn't limit any refund the law gives you, such as for a
		service we fail to provide.
	</p>

	<h2 id="withdrawal">11. Right of withdrawal in the EU and UK</h2>
	<p>
		If you're a consumer in the European Union or the United Kingdom, you have
		the right to withdraw from a subscription within 14 days of buying it,
		without giving a reason. To withdraw, email
		<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a> with a clear
		statement that you're withdrawing.
	</p>
	<p>
		Sync starts as soon as you pay. Before you pay, checkout asks you to
		confirm:
	</p>
	<blockquote>
		“I ask noura to start my sync subscription right away, during the 14-day
		withdrawal period. I understand that if I withdraw within 14 days, I get a
		full refund.”
	</blockquote>
	<p>
		Because our refund policy returns the full amount within 14 days, you pay
		nothing for the days you used when you withdraw.
	</p>

	<h2 id="limits">12. Storage and limits</h2>
	<p>
		Each plan has limits on synced workspaces, storage, file size, and members,
		as the pricing page shows. Storage counts only against the owner of a
		workspace, and it includes that workspace's version history. Joining someone
		else's workspace is free and uses none of your storage. You can use sync on
		any number of devices.
	</p>
	<p>
		If you go over a limit, including after you move to a smaller plan, sync
		pauses new changes until you free up space or upgrade. Your files stay on
		your computer, and you can keep working in them.
	</p>
	<p>
		If a Free account stays inactive for 12 months, we may delete its synced
		copy on our servers. We'll email you before we do, and signing in again
		keeps it. The files on your devices aren't affected.
	</p>

	<h2 id="acceptable-use">13. Fair use and acceptable use</h2>
	<p>
		Sync is for keeping your workspaces on your devices and sharing them with
		the people you invite. When you use the website or sync, don't:
	</p>
	<ul>
		<li>
			break the law, or store or share content that infringes anyone's rights
		</li>
		<li>
			spread malware, or use sync as public file hosting or a content delivery
			network
		</li>
		<li>
			share one account among several people, or open several Free accounts to
			get around a plan's limits
		</li>
		<li>
			attack, overload, or probe our systems without permission. To report a
			security issue, follow our
			<a href={`${siteConfig.githubUrl}/blob/main/SECURITY.md`}
				>security policy</a
			>.
		</li>
		<li>get around rate limits, quotas, or access controls</li>
		<li>resell sync or access to it without our written permission</li>
	</ul>
	<p>
		We can't read your encrypted data, so we act on reports and on what our
		servers can see, such as request volume and sizes.
	</p>

	<h2 id="termination">14. Suspension and closing an account</h2>
	<p>
		You can stop using noura at any time, and you can ask us to delete your sync
		account. Your files stay on your devices and remain yours.
	</p>
	<p>
		We may suspend or close a sync account that breaks these terms, that we
		reasonably believe is involved in fraud or abuse, or when the law requires
		it. We'll tell you why and give you a chance to fix the problem first,
		unless the breach is serious, the law prevents it, or waiting would harm
		others. Closing an account ends sync for it and deletes its data on our
		servers. It doesn't touch the files on your devices.
	</p>

	<h2 id="availability">15. Service availability</h2>
	<p>
		We work to keep sync running, but we don't promise it will always be
		available or free of errors. We may take it offline for maintenance, and we
		may change its features. The app keeps working offline while sync is down.
	</p>
	<p>
		If we stop offering hosted sync, we'll email you at least 30 days before,
		and refund the unused part of any period you paid for. Because the sync
		server is open source, you can also <a href={siteConfig.selfHostingUrl}
			>run your own</a
		>.
	</p>

	<h2 id="third-parties">16. Third-party services</h2>
	<p>
		noura can connect to services we don't control, such as the AI providers you
		choose, AI assistants you connect through MCP, and GitHub, which hosts our
		downloads. {processor} handles payments for sync plans. Their own terms and privacy
		policies apply, and we aren't responsible for them.
	</p>

	<h2 id="warranty">17. No warranty</h2>
	<p>
		To the extent the law allows, we provide noura "as is" and "as available",
		without warranties of any kind, including fitness for a particular purpose
		and non-infringement. We don't promise that noura will be error-free or
		always available.
	</p>

	<h2 id="liability">18. Limit of liability</h2>
	<p>
		To the extent the law allows, noura is not liable for indirect, incidental,
		special, or consequential damages, or for lost data or profits. Our total
		liability for any claim related to the website, the app, or sync is limited
		to the greater of the amount you paid us in the 12 months before the claim
		or CAD $50.
	</p>
	<p>
		Nothing in these terms limits rights you have under consumer protection laws
		that can't be waived by contract, including Québec's Consumer Protection
		Act.
	</p>

	<h2 id="law">19. Governing law</h2>
	<p>
		The laws of {legal.governingLaw} govern these terms. If you're a consumer, you
		keep the protection of the mandatory laws of the place where you live, and you
		may bring a claim in your local courts.
	</p>

	<h2 id="changes">20. Changes to these terms</h2>
	<p>
		We'll post changes on this page and update the effective date. If a change
		affects a paid plan you have, we'll email you at least 30 days before it
		takes effect, and you can cancel before then. If you keep using noura after
		a change takes effect, the new terms apply.
	</p>

	<h2 id="contact">21. Contact</h2>
	<p>
		{legal.entity}, {legal.address}. For support, billing, refunds, and
		questions about these terms, email
		<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>.
	</p>
</LegalPage>

<style>
	code {
		font-size: 14px;
	}
	blockquote {
		margin: 0 0 16px;
		padding: 14px 18px;
		border-left: 3px solid var(--lavender);
		border-radius: 0 12px 12px 0;
		background: var(--mist);
		color: #3c3b41;
	}
</style>
