<script lang="ts">
	import { resolve } from '$app/paths';
	import LegalPage from '$lib/components/LegalPage.svelte';
	import { address } from '$lib/legal-address';
	import { siteConfig } from '$lib/site-config';

	const legal = siteConfig.legal;
	const processor = legal.paymentProcessor;
	const email = legal.contactEmail;
</script>

<LegalPage
	title="Terms and conditions"
	description="The rules for using the Noura website, the desktop app, and Noura sync, including subscriptions, cancellation and refunds."
	path="terms/"
>
	<p class="note">
		The Noura app is free, open source, and in early alpha. Keep backups of your
		files. Sync is optional. Paid sync plans renew until you cancel, and you can
		get a full refund within 14 days of any charge.
	</p>

	<h2 id="agreement">1. Agreement</h2>
	<p>
		These terms form an agreement between you and {legal.entity} ("Noura", "we", "us").
		They cover the noura.app website, the Noura desktop app you download from us,
		and Noura sync, the hosted sync service at sync.noura.app. By using any of them,
		you accept these terms. If you don't accept them, don't use them.
	</p>
	<p>
		These terms exist in English and in <a href={resolve('/fr/terms/')}
			>French</a
		>. If you live in Québec, we give you the French version first, and you
		choose whether the English version binds you. If the two versions differ,
		the one more favourable to you applies.
	</p>

	<h2 id="merchant">2. Who we are</h2>
	<p>
		{legal.entity}, {address}.
		{#if legal.phone}Phone {legal.phone}.{/if}
		Email <a href={`mailto:${email}`}>{email}</a> for support, billing, refunds, complaints,
		and anything else about these terms.
	</p>

	<h2 id="license">3. The software license</h2>
	<p>
		The Noura source code, including the sync server, is available under the
		<a href={`${siteConfig.githubUrl}/blob/main/LICENSE`}>MIT license</a>. That
		license governs how you may use, copy, change, and share the code. These
		terms don't limit your rights under it. They add rules for the website, for
		the builds we publish, and for the sync service we run.
	</p>

	<h2 id="alpha">4. Alpha software</h2>
	<p>
		We're still building Noura. Features may change, break, or disappear, and
		bugs may affect your files. Keep your own backups. The app stores your
		workspace as ordinary files, so any backup tool you already use will work.
	</p>

	<h2 id="updates">5. Updates</h2>
	<p>
		The desktop app checks for new versions and downloads them in the
		background. It installs an update only after you choose to restart. We sign
		every update, and the app refuses updates without a valid signature. The
		Linux <code>.deb</code> package doesn't update itself. Install new versions from
		the website.
	</p>

	<h2 id="content">6. Your content</h2>
	<p>
		You own everything you create in Noura. We claim no rights to it. When you
		turn on sync, your devices encrypt your workspace before they upload it, and
		the only copy we store is that encrypted one, which we can't read. You're
		responsible for the content you keep in your workspace, for who you invite
		to it, and for what you choose to send to AI providers or other tools.
	</p>

	<h2 id="accounts">7. Your sync account</h2>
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

	<h2 id="subscriptions">8. Sync plans and subscriptions</h2>
	<p>
		Sync keeps your workspaces on your devices through our servers, encrypted
		end to end, and lets you share a workspace with the people you invite. It
		has a Free plan and paid plans. The <a href={resolve('/pricing/')}
			>pricing page</a
		> lists each plan's price, billing periods, and limits on workspaces, storage,
		file size, and members.
	</p>
	<ul>
		<li>
			<strong>Prices and tax.</strong> Prices are in US dollars, per person. Our merchant
			of record adds sales tax or VAT at checkout where it applies, and checkout shows
			the total before you pay. There are no other fees.
		</li>
		<li>
			<strong>Billing periods.</strong> You pay for a paid plan monthly or yearly,
			in advance. We charge you when the subscription starts, and sync starts right
			away. After that, we charge at the start of each new period.
		</li>
		<li>
			<strong>Automatic renewal.</strong> A monthly plan renews every month, and a
			yearly plan every year, at the price in effect, until you cancel. By subscribing,
			you authorize a charge for each renewal. If you live in Québec, a yearly plan
			continues after its first year with no fixed end date: we still bill it a year
			in advance, and you can cancel it at any time for a refund of the unused part.
		</li>
		<li>
			<strong>Renewal reminders.</strong> Before a yearly plan renews, we email you
			twice: between 90 and 60 days before, and again between 45 and 15 days before.
			Each reminder gives the renewal date, the amount, and how to cancel.
		</li>
		<li>
			<strong>Changing plans.</strong> You can upgrade or move to another billing
			period from your account. Checkout shows what you'll pay before you confirm.
		</li>
	</ul>

	<h2 id="seller">9. Who sells your subscription</h2>
	<p>
		{processor} processes our orders as merchant of record. That means {processor}
		sells you the subscription, takes your payment, charges any sales tax or VAT,
		and sends your invoices and receipts. We provide the sync service itself and remain
		responsible for it.
	</p>
	<p>
		When you buy a plan, {processor}'s
		<a href={legal.paymentProcessorTermsUrl}>buyer terms</a> also apply to the
		purchase. If they conflict with these terms about the sync service, these
		terms apply. Nothing in either one limits the rights consumer protection law
		gives you. In particular, if you're a consumer in Québec, no clause in these
		terms or in {processor}'s buyer terms can require you to go to arbitration,
		stop you from going to court, or stop you from bringing or joining a class
		action.
	</p>

	<h2 id="changes">10. Changes to prices and these terms</h2>
	<p>We can change four parts of a paid plan:</p>
	<ul>
		<li>its price</li>
		<li>its limits on workspaces, storage, file size, and members</li>
		<li>the features of the sync service</li>
		<li>the other clauses of these terms</li>
	</ul>
	<p>
		If a change raises what you pay or reduces what we provide, we email you at
		least 30 days before it takes effect, and we remind you again in the last 30
		days. The notice sets out the new clause, or the old and new versions side
		by side, the date it takes effect, and your right to refuse it. A new price
		starts with your first renewal after that date.
	</p>
	<p>
		When we announce a price change, anyone subscribed to that plan can end it
		that day with the <strong>End today</strong> button on the cancel page in their
		account, from the announcement until 30 days after the change takes effect. We
		refund the part of the period you paid for and didn't use, with no cost or penalty.
	</p>
	<p>
		For any other change that reduces what we provide, you have the same right
		for the same period, by email: write to <a href={`mailto:${email}`}
			>{email}</a
		>, and we end your plan that day and refund the unused part, with no cost or
		penalty. We post other changes on this page, with a new effective date.
	</p>

	<h2 id="cancellation">11. Cancellation</h2>
	<p>
		You can cancel a paid plan at any time with the <strong>Cancel plan</strong>
		button in your account at sync.noura.app, or by emailing
		<a href={`mailto:${email}`}>{email}</a>. We confirm each cancellation by
		email.
	</p>
	<p>
		Unless you live in Québec, the plan stays active until the end of the period
		you paid for. Your account then moves to the Free plan, and we don't charge
		you again.
	</p>
	<p>
		If you live in Québec, the cancel page gives you two choices:
		<strong>End today</strong>, or <strong>End on</strong> the last day of the period
		you paid for. If you end it today, we refund the part of the period you didn't
		use, with no cancellation fee. Your subscription ends that day, and your account
		moves to the Free plan. If you cancel by email, tell us which you want.
	</p>

	<h2 id="refunds">12. Refunds</h2>
	<p>
		You can get a full refund of any charge, the first one or a renewal, within
		14 days of that charge. Use the <strong>Refund last payment</strong> button
		in your account at sync.noura.app, or email
		<a href={`mailto:${email}`}>{email}</a> from the address on your account. You
		don't need to give a reason.
	</p>
	<p>
		If you're a consumer in the EU or UK and you bought your plan less than 14
		days ago, your account shows <strong>Withdraw from contract here</strong> instead.
		It gives the same full refund, as section 13 explains.
	</p>
	<ul>
		<li>
			We send each refund within 15 days of your request, through {processor},
			to the payment method you used, including the tax you paid on that charge.
			Your bank may take a few more days to show it.
		</li>
		<li>
			Every refund we issue ends your subscription, whether it follows a request
			under this section, a Québec cancellation (section 11), or an EU or UK
			withdrawal (section 13). The paid period stops, we don't charge you again,
			and your account moves to the Free plan. If you then own more synced
			workspaces than Free allows, section 14 explains what happens to the
			others.
		</li>
		<li>
			After 14 days, you can still cancel so the plan doesn't renew. If you live
			in Québec, you can instead end it today and get the unused part refunded,
			as section 11 explains.
		</li>
		<li>
			If we end your paid plan for a reason that isn't your breach of these
			terms, or you refuse a change under section 10, we refund the unused part
			of the period you paid for.
		</li>
		<li>
			If you dispute a charge with your bank, the dispute decides that charge
			instead.
		</li>
	</ul>
	<p>
		This policy doesn't limit any refund the law gives you, such as for a
		service we fail to provide.
	</p>

	<h2 id="withdrawal">13. Right of withdrawal in the EU and UK</h2>
	<p>
		If you're a consumer in the European Union or the United Kingdom, you can
		withdraw from a paid plan within 14 days of the day you buy it, without
		giving a reason.
	</p>
	<p>
		To withdraw, use the <strong>Withdraw from contract here</strong> button in
		your account at sync.noura.app, then <strong>Confirm withdrawal</strong>, or
		send us a clear statement by email to
		<a href={`mailto:${email}`}>{email}</a>, or by mail to {legal.entity}, {address}.
		You can use the model form below, but you don't have to. You meet the
		deadline if you send your statement before the 14 days end.
	</p>
	<p>
		If you withdraw, we refund everything you paid for the plan, including tax,
		within 14 days of receiving your statement, to the payment method you used.
		We charge no fee. Your subscription ends, and your account moves to the Free
		plan.
	</p>
	<p>
		Sync starts as soon as you pay. Before you pay, checkout asks you to
		confirm:
	</p>
	<blockquote>
		“I ask Noura to start my sync subscription right away, during the 14-day
		withdrawal period. I understand that if I withdraw within 14 days, I get a
		full refund.”
	</blockquote>
	<p>
		Because we refund the full amount, you pay nothing for the days you used
		before you withdraw.
	</p>
	<div class="form-box">
		<p><strong>Model withdrawal form</strong></p>
		<p>
			(Complete and return this form only if you wish to withdraw from the
			contract.)
		</p>
		<p>
			To {legal.entity}, {address}, {email}:
		</p>
		<p>
			I/We hereby give notice that I/We withdraw from my/our contract for the
			provision of the following service: Noura sync, plan ______.
		</p>
		<p>Ordered on ______</p>
		<p>Name of consumer(s) ______</p>
		<p>Address of consumer(s) ______</p>
		<p>Signature of consumer(s) (only if this form is sent on paper) ______</p>
		<p>Date ______</p>
	</div>

	<h2 id="limits">14. Storage and limits</h2>
	<p>
		Each plan has limits on synced workspaces, storage, file size, and members,
		as the pricing page shows. Storage counts against the workspace's owner, and
		it includes that workspace's version history. Joining someone else's
		workspace is free and uses none of your storage. You can use sync on any
		number of devices.
	</p>
	<p>
		If you use more storage than your plan includes, including after you move to
		a smaller plan, sync pauses new changes until you free up space or upgrade.
		Your files stay on your computer, and you can keep working in them.
	</p>
	<p id="over-plan">
		If your plan changes and you own more synced workspaces than it allows, for
		example when a paid plan ends and your account moves to Free, you choose
		which workspaces stay active. If you don't choose, your oldest ones stay
		active. The others become read-only on our servers, and no one can sync new
		changes to them. We email the owner and every member when this starts, and
		again 60 and 85 days later. On day 90, we close those workspaces on our
		servers. Members keep their local folders, and any of them can turn sync on
		again for their folder. To keep the workspaces, upgrade before day 90.
	</p>
	<p>
		If a Free account doesn't use sync for 12 months, we delete its synced data
		from our servers. We email you at least 60 days before, and signing in
		before then cancels the deletion. The files on your devices aren't affected.
	</p>

	<h2 id="acceptable-use">15. Fair use and acceptable use</h2>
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

	<h2 id="termination">16. Suspension and closing an account</h2>
	<p>
		You can stop using Noura at any time, and you can ask us to delete your sync
		account. Your files stay on your devices and remain yours.
	</p>
	<p>
		If you commit a serious breach of section 15, or break it more than once, we
		may suspend or close your sync account. We'll first tell you what the breach
		is and give you a reasonable time to fix it, unless the law prevents that or
		waiting would put other people or our systems at risk. If you disagree,
		email us, and a person reviews the decision. Closing an account ends sync
		for it and deletes its data on our servers. It doesn't touch the files on
		your devices.
	</p>
	<p>
		If you haven't broken these terms and we decide to close your account or end
		your paid plan, we email you at least 60 days before and refund the unused
		part of any period you paid for.
	</p>

	<h2 id="availability">17. Service availability</h2>
	<p>
		We work to keep sync running, and we may take it offline for short
		maintenance windows. The app keeps working offline while sync is down. If we
		stop offering hosted sync, we'll email you at least 60 days before, and
		refund the unused part of any period you paid for. Because the sync server
		is open source, you can also <a href={siteConfig.selfHostingUrl}
			>run your own</a
		>.
	</p>

	<h2 id="third-parties">18. Third-party services</h2>
	<p>
		Noura can connect to services we don't control, such as the AI providers you
		choose, AI assistants you connect through MCP, and GitHub, which hosts our
		downloads. {processor} handles payments for sync plans. Their own terms and privacy
		policies apply to what they do.
	</p>

	<h2 id="your-rights">19. Rights the law gives you</h2>
	<p>
		The laws of the place where you live may give you rights that a contract
		can't take away, such as a legal warranty that the service matches its
		description. Nothing in these terms limits those rights. Sections 20 and 21
		apply as far as those laws allow.
	</p>

	<h2 id="warranty">20. No warranty</h2>
	<p class="qc-notice">
		If you are a consumer in Québec, this section doesn't apply to you.
	</p>
	<p>
		To the extent the law allows, we provide Noura "as is" and "as available",
		without warranties of any kind, including fitness for a particular purpose
		and non-infringement. We don't promise that Noura will be error-free or
		always available.
	</p>

	<h2 id="liability">21. Limit of liability</h2>
	<p class="qc-notice">
		If you are a consumer in Québec, this section doesn't apply to you.
	</p>
	<p>
		To the extent the law allows, Noura is not liable for indirect, incidental,
		special, or consequential damages, or for lost data or profits. Our total
		liability for any claim related to the website, the app, or sync is limited
		to the greater of the amount you paid us in the 12 months before the claim
		or CAD $50.
	</p>

	<h2 id="law">22. Governing law and disputes</h2>
	<p>
		The laws of {legal.governingLaw} govern these terms. If you're a consumer, you
		also keep the protection of the mandatory laws of the place where you live, and
		you may bring a claim in your local courts.
	</p>

	<h2 id="contact">23. Contact</h2>
	<p>
		{legal.entity}, {address}.
		{#if legal.phone}Phone {legal.phone}.{/if}
		Email <a href={`mailto:${email}`}>{email}</a>.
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
	.form-box {
		margin: 0 0 16px;
		padding: 18px 20px 4px;
		border: 1px solid var(--line);
		border-radius: 12px;
		font-size: 15px;
	}
	.form-box p {
		margin: 0 0 12px;
	}
	.qc-notice {
		padding: 10px 14px;
		border-radius: 10px;
		background: #fff4e5;
		color: #5c3b00;
		font-weight: 650;
	}
</style>
