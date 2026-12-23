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
		They cover the noura.app website, the Noura desktop app for macOS, Windows, and
		Linux that you download from us, and Noura sync, the hosted sync service at sync.noura.app.
		By using any of them, you accept these terms. If you don't accept them, don't
		use them.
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
		bugs may affect your files. This includes AI features, Orbs, plugins, and
		tools that run commands or use a browser. Keep your own backups. The app
		stores your workspace as ordinary files, so any backup tool you already use
		will work.
	</p>

	<h2 id="updates">5. Updates</h2>
	<p>
		The desktop app checks for new versions and downloads them in the
		background. It installs an update only after you choose to restart. We sign
		every update, and the app refuses updates without a valid signature. The
		Linux <code>.deb</code>, <code>.rpm</code>, and Arch packages don't update
		themselves. Your system's package manager installs new versions if it has
		our repository. Otherwise, install them from the website. Updates can change
		features and behavior, and these terms cover the updated app.
	</p>

	<h2 id="content">6. Your content</h2>
	<p>
		You own everything you create in Noura, including your notes, tasks,
		projects, chats, plans, Orb files, and run records. We claim no rights to
		it. When you turn on sync, your devices encrypt your workspace before they
		upload it, and the only copy we store is that encrypted one, which we can't
		read. You're responsible for the content you keep in your workspace, for the
		Orbs you create or enable, for the actions you approve or let them take, for
		who you invite to a workspace, and for what you choose to send to AI
		providers, websites, or other tools. If you create a share link, anyone with
		the link can read the snapshot of that note until the link expires or is
		revoked; you're responsible for who you give it to.
	</p>

	<h2 id="ai-orbs">7. AI features and Orbs</h2>
	<p>
		Noura's AI features connect to the AI provider you choose. The AI can read
		files, change your workspace, search the web, open web pages, run commands,
		and call tools through Orbs and plugins. AI output and actions can be wrong,
		incomplete, or harmful, and no AI is error-free. Review answers, approvals,
		and changes before you rely on them. You're responsible for the prompts you
		send, the approvals you give, and how you use the output and actions of AI
		features and Orbs.
	</p>
	<p>
		You choose your provider and its account, key, or plan, and you pay its
		charges. The provider's terms and privacy policy apply to your use of it.
		Noura sends the provider the content described in the privacy policy, such
		as your messages, <code>AGENTS.md</code> files, enabled Agent Skills, Orb instructions
		and memory, plans, and the files and web content a run reads.
	</p>
	<p>
		An Orb runs on your device while Noura is open, and triggers can start it on
		a schedule or after an event. You set what each Orb may do by its file, its
		folders, hosts, tools, and triggers, and by the grants you sign. In Auto
		mode, reads and changes you can undo run inside that scope, and Noura asks
		before consequential actions such as deleting files, reaching outside the
		scope, contacting a new host or site, or spending money. Ask mode also asks
		before reversible changes. Full access runs tools and commands without
		asking except payments or purchases; its commands run with your account and
		permissions, outside Noura's sandbox and workspace, can reach the network
		directly, and are not covered by Undo run. On a computer where Noura can't
		sandbox commands, each command asks first in every mode except Full access.
		Check every approval, and deny anything you don't understand or want.
	</p>
	<p>
		Commands run in an operating-system sandbox by default, and sandboxed
		commands reach the network only through Noura's proxy. Downloaded tools such
		as Chrome for Testing, Python, uv, and Node are third-party software under
		their own licenses. A browser used by an Orb is a separate Chrome for
		Testing profile on your device with its own cookies and site data. Noura
		hides password, payment-card, and one-time-code fields from the AI and
		pauses so you can sign in or pay yourself, but you remain responsible for
		what the browser does and for following the terms of the websites you use.
		Automated access, scraping, messaging, purchases, and account actions may be
		restricted by a site's terms or by law.
	</p>
	<p>
		Web search and page reads use your provider's own search or keyless services
		such as Exa, Parallel, and Tavily, and read pages from third-party websites.
		We don't control those services or sites, and we don't guarantee that search
		results, page content, or links are accurate, complete, or safe. Their terms
		and privacy policies apply.
	</p>
	<p>
		If you connect an external AI assistant through the Model Context Protocol
		(MCP), or call external tools through a plugin, that tool can read and
		change your workspace on your device. Noura doesn't ask you before each MCP
		action, so connect only assistants and tools you trust, and review their
		terms and privacy policies.
	</p>
	<p>
		Every run has limits on answers, working time, tokens, and denied calls, and
		pauses for you when it reaches one or asks you a question. When a chat grows
		past the model's context window, Noura summarizes older messages and sends
		the summary to the provider in place of them; the original messages stay in
		your chat files. Undo run reverses file changes a run logged unless you
		changed the file since, and doesn't cover Full access commands.
	</p>
	<p>
		If you use Dictation or Transcription, Noura records your microphone, and
		Transcription can record system audio, and transcribes speech on your
		device. A meeting summary sends the transcript and your notes to your chosen
		AI provider. You're responsible for having the right to record the people
		and conversations you record.
	</p>

	<h2 id="accounts">8. Your sync account</h2>
	<p>
		The app needs no account. Sync needs one. You sign in with an email address,
		plus a passkey or email sign-in links. An account is for one person. Keep
		your email, your devices, and your recovery kit secure, because anyone who
		controls them can reach your account or your data.
	</p>
	<p>
		Your devices and any recovery kit you export hold the keys to your synced
		data. Passkeys you use on the sync account pages stay on your device or
		authenticator; we store their public keys. If you export a recovery kit,
		keep its file and secret apart: anyone with both can decrypt your synced
		data and recover a device into your account. If you lose every device and
		your recovery kit, we can't decrypt your synced data for you. Your files
		stay on any computer that still has them.
	</p>
	<p>
		You can delete a synced copy of a workspace from Settings > Sync with
		<strong>Delete synced copy</strong>. That removes the workspace from our
		servers and stops sync for it on every device, while the files on your
		devices stay. The active copy on our servers becomes inaccessible at once,
		and our routine maintenance reclaims the stored encrypted objects shortly
		after, usually within minutes; the maintenance pass runs every 60 seconds.
		We keep an opaque random ID for the closed workspace to prevent its reuse;
		it isn't linked to your account after closure. Copies can remain in
		encrypted backups for up to 30 days. We don't intend to restore a deleted
		copy from backups except as part of disaster recovery.
	</p>
	<p>
		You can delete your whole sync account from Settings > Account with
		<strong>Delete account</strong>, or email
		<a href={`mailto:${email}`}>{email}</a> if you can't open the app. Deleting
		your account cancels any active paid subscription before removing your
		account records and owned workspaces from our servers, while leaving your
		local files intact. The sync account pages at sync.noura.app use an
		essential session cookie; sign out when you finish on a shared computer.
	</p>

	<h2 id="subscriptions">9. Sync plans and subscriptions</h2>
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

	<h2 id="seller">10. Who sells your subscription</h2>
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

	<h2 id="changes">11. Changes to prices and these terms</h2>
	<p>We can change four parts of a paid plan:</p>
	<ul>
		<li>its price</li>
		<li>its limits on workspaces, storage, file size, and members</li>
		<li>the features of the sync service</li>
		<li>the other clauses of these terms</li>
	</ul>
	<p>
		If a change raises what you pay or reduces what we provide, we email you at
		least 30 days before it takes effect, and we remind you again between 30 and
		7 days before. The notice sets out the new clause, or the old and new
		versions side by side, the date it takes effect, and your right to refuse
		it. A new price starts with your first renewal after that date.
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

	<h2 id="cancellation">12. Cancellation</h2>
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

	<h2 id="refunds">13. Refunds</h2>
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
		It gives the same full refund, as section 14 explains.
	</p>
	<ul>
		<li>
			We send each refund within 15 days of your request, through {processor},
			to the payment method you used, including the tax you paid on that charge.
			Your bank may take a few more days to show it.
		</li>
		<li>
			Every refund we issue ends your subscription, whether it follows a request
			under this section, a Québec cancellation (section 12), or an EU or UK
			withdrawal (section 14). The paid period stops, we don't charge you again,
			and your account moves to the Free plan. If you then own more synced
			workspaces than Free allows, section 15 explains what happens to the
			others.
		</li>
		<li>
			After 14 days, you can still cancel so the plan doesn't renew. If you live
			in Québec, you can instead end it today and get the unused part refunded,
			as section 12 explains.
		</li>
		<li>
			If we end your paid plan for a reason that isn't your breach of these
			terms, or you refuse a change under section 11, we refund the unused part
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

	<h2 id="withdrawal">14. Right of withdrawal in the EU and UK</h2>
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

	<h2 id="limits">15. Storage and limits</h2>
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
		If a Free account and everyone in the workspaces it owns go 10 months
		without using sync, we send a first warning email, and a second at 11
		months. At 13 months we close the workspaces the account owns and delete
		their synced data, at least 60 days after the first warning. Opening Noura
		or signing in at sync.noura.app before then makes the account active and
		cancels it, and upgrading to a paid plan keeps them too. The files on your
		devices aren't affected.
	</p>

	<h2 id="acceptable-use">16. Fair use and acceptable use</h2>
	<p>
		Sync is for keeping your workspaces on your devices and sharing them with
		the people you invite. These rules also apply to Orbs, commands, and browser
		actions. When you use the website, app, Orbs, or sync, don't:
	</p>
	<ul>
		<li>
			break the law, or store or share content that infringes anyone's rights
		</li>
		<li>
			use an Orb to break a website's terms, access an account or system you
			aren't allowed to use, or attack, overload, or probe anyone's systems
			without permission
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

	<h2 id="termination">17. Suspension and closing an account</h2>
	<p>
		You can stop using Noura at any time. You can delete a synced copy of a
		workspace from Settings > Sync, turn off sync for a folder, leave a
		workspace, remove devices, or delete your whole sync account from Settings >
		Account (or email <a href={`mailto:${email}`}>{email}</a> to ask us to close
		it). Your files stay on your devices and remain yours.
	</p>
	<p>
		If you commit a serious breach of section 16, or break it more than once, we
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

	<h2 id="availability">18. Service availability</h2>
	<p>
		We work to keep sync running, and we may take it offline for short
		maintenance windows. The app keeps working offline while sync is down. If we
		stop offering hosted sync, we'll email you at least 60 days before, and
		refund the unused part of any period you paid for. Because the sync server
		is open source, you can also <a href={siteConfig.selfHostingUrl}
			>run your own</a
		>.
	</p>
	<p>
		AI features and Orbs also depend on your device, your chosen AI provider,
		third-party search services, and websites we don't control. We don't promise
		that they will be available, accurate, or uninterrupted.
	</p>

	<h2 id="third-parties">19. Third-party services</h2>
	<p>
		Noura can connect to services we don't control. These include the AI
		providers you choose, web search services such as Exa, Parallel, and Tavily,
		websites and pages you or an Orb open or read, AI assistants you connect
		through MCP, plugins and their third parties, download hosts such as GitHub,
		Google, Hugging Face, and Node.js, and {processor}, which handles payments
		for sync plans. Their own terms and privacy policies apply to what they do
		and to your use of them. You're responsible for complying with them.
	</p>

	<h2 id="your-rights">20. Rights the law gives you</h2>
	<p>
		The laws of the place where you live may give you rights that a contract
		can't take away, such as a legal warranty that the service matches its
		description. Nothing in these terms limits those rights. Sections 21 and 22
		apply as far as those laws allow.
	</p>

	<h2 id="warranty">21. No warranty</h2>
	<p class="qc-notice">
		If you are a consumer in Québec, this section doesn't apply to you.
	</p>
	<p>
		To the extent the law allows, we provide Noura "as is" and "as available",
		without warranties of any kind, including fitness for a particular purpose
		and non-infringement. We don't promise that Noura will be error-free or
		always available.
	</p>

	<h2 id="liability">22. Limit of liability</h2>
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

	<h2 id="law">23. Governing law and disputes</h2>
	<p>
		The laws of {legal.governingLaw} govern these terms. If you're a consumer, you
		also keep the protection of the mandatory laws of the place where you live, and
		you may bring a claim in your local courts.
	</p>

	<h2 id="contact">24. Contact</h2>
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
