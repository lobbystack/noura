<script lang="ts">
	import { resolve } from '$app/paths';
	import LegalPage from '$lib/components/LegalPage.svelte';
	import { address } from '$lib/legal-address';
	import { siteConfig } from '$lib/site-config';

	const legal = siteConfig.legal;
	const processor = legal.paymentProcessor;
</script>

<LegalPage
	title="Privacy policy"
	seoTitle="Privacy Policy & Local-First Data Handling · Noura"
	description="How Noura handles data across the local desktop app, noura.app, and optional end-to-end encrypted sync, plus your privacy choices and rights."
	path="privacy/"
>
	<p class="note">
		Noura runs on your computer, and your notes, tasks, and projects stay in
		files on your device. If you turn on sync, we store an encrypted copy that
		we can't read. The app sends us no analytics, and we don't sell or rent
		personal information.
	</p>

	<h2 id="who-we-are">Who we are</h2>
	<p>
		{legal.entity} ("Noura", "we", "us") publishes the Noura website and the Noura
		desktop app, and runs Noura sync. We're based in Québec, Canada.
	</p>
	<p>
		{legal.privacyOfficer}, is responsible for protecting personal information
		and answers requests at
		<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>, or by
		mail at
		{legal.entity}, {address}.
	</p>

	<h2 id="scope">What this policy covers</h2>
	<ul>
		<li>The website at noura.app</li>
		<li>The Noura desktop app for macOS, Windows, and Linux</li>
		<li>Noura sync, the hosted sync service at sync.noura.app</li>
	</ul>
	<p>
		The app works without an account. Sync is optional and needs a free account.
		If you run your own sync server, we receive none of its data, and this
		policy doesn't cover it.
	</p>

	<h2 id="collect">What we collect</h2>

	<h3>When you visit noura.app</h3>
	<p>
		The site sets no cookies and stores no analytics identifier in your browser.
		SvelteKit, the framework behind the site, keeps scroll position and page
		state in session storage for the current tab; the browser clears it when you
		close the tab. We count page views with {legal.analyticsProvider} in cookieless
		mode. Your browser sends {legal.analyticsProvider} the page address, the referring
		site, and your browser and device details. {legal.analyticsProvider} hashes your
		IP address with a daily salt to count visits without a persistent identifier,
		does not store the address, and adds no location data in this mode. We use these
		counts to see which pages people visit. The site does not record sessions, capture
		clicks or form entries, run surveys, or evaluate feature flags. No workspace or
		account data is involved.
	</p>
	<p>
		Our hosting provider, {legal.websiteHost}, records standard server logs:
		your IP address, browser type, the page you requested, and the time.
		{legal.websiteHost} Web Analytics also sends cookieless page view and performance
		measurements to {legal.websiteHost}. We use these logs and measurements to
		keep the site running and secure. See the
		<a href={resolve('/cookies/')}>cookie policy</a>. To turn off visit counting
		in your browser, add <code>?noph</code> to any noura.app URL.
	</p>

	<h3>When you download or update the app</h3>
	<p>
		GitHub hosts our source code, releases, and update files. When you download
		Noura, or when the app checks for an update, GitHub receives your IP address
		and basic request details. The app checks shortly after it starts and every
		6 hours. The check sends no workspace or usage data. The Linux <code
			>.deb</code
		>
		package doesn't check for updates. GitHub handles this information under the
		<a
			href="https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement"
			>GitHub Privacy Statement</a
		>. We send GitHub no personal information about our users. If you open an
		issue on GitHub, it's public, and GitHub's own terms govern it.
	</p>

	<h3>When you use the desktop app</h3>
	<p>
		Your workspace is a folder on your device. Unless you turn on sync, we don't
		receive its contents. The app sends us no usage analytics or crash reports.
	</p>
	<ul>
		<li>
			<strong>AI chat.</strong> AI stays off until you connect an AI provider
			you choose, with your own key or your ChatGPT plan. When you chat, Noura
			sends your messages, your workspace's <code>AGENTS.md</code>, and what the
			AI reads with its tools, such as your tasks, from your device to that
			provider. Orbs you set up send the same kinds of content when they run. In
			a chat, Noura asks before the AI changes your workspace, unless you turn
			that off. The provider's own privacy policy applies. We don't receive any
			of it.
		</li>
		<li>
			<strong>Web search.</strong> Web search stays on until you turn it off in
			the AI settings. When a chat or an Orb searches the web, Noura sends the
			query from your device to that chat's AI provider if the provider searches
			the web itself: OpenAI, including your ChatGPT plan, Anthropic, DeepSeek,
			xAI, or OpenRouter. With any other provider, or when that search fails,
			Noura sends the query to
			<a href="https://exa.ai/privacy-policy">Exa</a>,
			<a href="https://parallel.ai/privacy-policy">Parallel</a>, or
			<a href="https://www.tavily.com/privacy">Tavily</a>, which need no
			account. Each gets the query and your IP address and handles them under
			its own privacy policy. When the AI reads a web page, that site gets your
			IP address, as it would from your browser. We don't receive any of it.
		</li>
		<li>
			<strong>API keys.</strong> Noura stores provider keys and your ChatGPT sign-in
			in your operating system's credential store. They never reach us. If you continue
			with ChatGPT, OpenAI handles that sign-in.
		</li>
		<li>
			<strong>External AI tools.</strong> If you connect an AI assistant to Noura
			through the Model Context Protocol (MCP), that assistant can read and change
			your workspace on your device. Noura doesn't ask before any of its actions.
			The assistant's own privacy policy covers what it sends to its provider.
		</li>
	</ul>

	<h3 id="sync">When you use sync</h3>
	<p>
		Your devices encrypt your workspace before they upload it. Only your devices
		and the devices of people you invite hold the keys, so we can't read your
		notes, file names, or attachments. To run sync, our server stores:
	</p>
	<table>
		<thead>
			<tr><th>What</th><th>Details</th></tr>
		</thead>
		<tbody>
			<tr>
				<td>Account</td>
				<td>
					Your email address, an account ID derived from it, whether you
					confirmed the address, and the public keys of your passkeys
				</td>
			</tr>
			<tr>
				<td>Devices</td>
				<td>
					Each device's ID and public keys, the signed list of devices on your
					account, and a hash of each device's sign-in token
				</td>
			</tr>
			<tr>
				<td>Encrypted workspace data</td>
				<td>
					Your files, attachments, version history, and workspace name, all
					encrypted and padded so we see only approximate sizes
				</td>
			</tr>
			<tr>
				<td>Sync records</td>
				<td>
					Workspace IDs, who owns each workspace, its members and their roles,
					which device made each change and in what order, when you uploaded
					each attachment, and open invitations and share links
				</td>
			</tr>
			<tr>
				<td>Usage</td>
				<td>
					How much storage each workspace uses, and how many workspaces and
					members you have, so we can apply your plan's limits
				</td>
			</tr>
			<tr>
				<td>Plan</td>
				<td>
					Your plan, and the customer and subscription IDs from {processor}
				</td>
			</tr>
			<tr>
				<td>Activity</td>
				<td>The last month your account used sync</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.syncHost} ({legal.syncHostEntity}) runs the sync server in its data
		centre in
		{legal.syncRegion}, so everything in this table is stored in the United
		States.
	</p>
	<p>
		The server also keeps some data for a short time: sign-in links and codes
		for up to 10 minutes, request counters for abuse prevention, which hold a
		device ID, an account ID, or a keyed hash of your IP address, for about a
		minute after each counting window, and server logs for up to 14 days. The
		logs record which kind of request arrived and its result. They don't hold
		account IDs or workspace data.
	</p>
	<p>
		We email you sign-in links and notices about your account, such as a
		workspace reaching its storage limit or an inactive account we're about to
		clear.
	</p>

	<h3 id="payments">When you buy a sync plan</h3>
	<p>
		{processor} sells our sync plans as merchant of record. When you buy one, {processor}
		collects your name, email address, billing address, payment details, and any tax
		ID you give, and handles them under its own
		<a href={legal.paymentProcessorPrivacyUrl}>privacy policy</a>. {processor} tells
		us your email address, the plan you bought, your customer and subscription IDs,
		and whether your subscription is active. We don't receive your full card number.
	</p>

	<h3>When you email us</h3>
	<p>
		If you write to us, we receive your email address and your message. We use
		them to reply.
	</p>

	<h2 id="use">How we use information</h2>
	<p>We use personal information to:</p>
	<ul>
		<li>run, secure, and fix the website, the app, and sync</li>
		<li>
			sign you in, sync your workspaces, and apply your plan's limits and
			billing
		</li>
		<li>send you sign-in links and notices about your account</li>
		<li>answer your messages</li>
		<li>prevent fraud and abuse</li>
		<li>meet our legal obligations, such as keeping tax records</li>
	</ul>
	<p>
		We don't use your information for advertising, and we don't build profiles
		about you.
	</p>
	<p>
		We collect this information from you when you visit the site, sign in, use
		sync, buy a plan, or write to us, and from {processor} when you pay. We use it
		for these purposes, and we'd ask for your consent before using it for any other.
	</p>

	<h3 id="legal-bases">Legal bases under the GDPR</h3>
	<p>If the GDPR applies to you, we rely on:</p>
	<ul>
		<li>
			<strong>our contract with you</strong> to run your sync account, sync your workspaces,
			apply your plan, and send account notices
		</li>
		<li>
			<strong>our legitimate interest</strong> in keeping the website and sync secure,
			counting website visits, preventing abuse, and answering your messages
		</li>
		<li>
			<strong>legal obligations</strong>, such as keeping tax and accounting
			records
		</li>
	</ul>

	<h2 id="share">Who we share it with</h2>
	<p>We share personal information only with:</p>
	<ul>
		<li>
			service providers that run parts of Noura for us:
			<ul>
				<li>
					{legal.websiteHost} hosts the website and sits in front of the sync server
					to protect it. It sees your IP address and the encrypted requests your devices
					send.
				</li>
				<li>
					{legal.analyticsProvider} counts visits to noura.app for us. It receives
					the pageview data described above and stores it in {legal.analyticsRegion},
					under its
					<a href={legal.analyticsProviderPrivacyUrl}>privacy policy</a>.
				</li>
				<li>
					{legal.syncHost} ({legal.syncHostEntity}) runs the sync servers in {legal.syncRegion},
					in the United States, which store your account data and encrypted
					workspace data.
				</li>
				<li>
					{legal.emailProvider} delivers our sign-in links and account emails, so
					it receives your email address and those messages.
				</li>
				<li>Our email provider delivers the messages you send us.</li>
			</ul>
		</li>
		<li>
			{processor}, which sells sync plans as merchant of record and handles your
			payment information as its own controller
		</li>
		<li>authorities, when the law requires it</li>
		<li>
			a buyer or successor, if Noura is sold or merged, under the same
			protections described here
		</li>
	</ul>
	<p>
		Members of a workspace you share can see that you belong to it and your role
		there. We never sell or rent personal information.
	</p>

	<h2 id="location">Where we store it</h2>
	<p>
		We're based in Québec, but most of the providers above store or handle
		information outside Québec, so your information may leave Québec and Canada:
	</p>
	<table>
		<thead>
			<tr><th>Provider</th><th>What it handles</th><th>Where</th></tr>
		</thead>
		<tbody>
			<tr>
				<td>{legal.websiteHost}</td>
				<td>Website and traffic to the sync server</td>
				<td>United States company, with servers worldwide</td>
			</tr>
			<tr>
				<td>{legal.analyticsProvider}</td>
				<td>Cookieless website visit counts</td>
				<td>{legal.analyticsRegion}</td>
			</tr>
			<tr>
				<td>{legal.syncHost}</td>
				<td
					>Sync servers, with your account data and encrypted workspace data</td
				>
				<td>United States ({legal.syncRegion})</td>
			</tr>
			<tr>
				<td>{legal.emailProvider}</td>
				<td>Sign-in and account emails</td>
				<td>United States</td>
			</tr>
			<tr>
				<td>{processor}</td>
				<td>Payments, tax, and invoices for sync plans</td>
				<td>United States</td>
			</tr>
			<tr>
				<td>GitHub</td>
				<td>
					Code, releases, and update downloads. It gets your IP address from
					your device.
				</td>
				<td>United States</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.websiteHost}, {legal.syncHost}, {legal.emailProvider}, and {processor}
		each handle your information under a written agreement, their data processing
		terms, that limits them to providing their service to us, requires security measures,
		and requires them to tell us about breaches. We have no such agreement with GitHub,
		which isn't our processor. It gets your IP address from your device when you download
		Noura or an update, and handles it under its own privacy statement. {processor}
		also follows its own
		<a href={legal.paymentProcessorPrivacyUrl}>privacy policy</a> as the seller
		of your plan. You can read {legal.syncHost}'s
		<a href={legal.syncHostDpaUrl}>data processing agreement</a> and
		<a href={legal.syncHostPrivacyUrl}>privacy policy</a>.
	</p>
	<p>
		For people in the EU and UK, we rely on adequacy decisions where they exist,
		such as for Canada and for US companies certified under the EU-US Data
		Privacy Framework, and otherwise on the European Commission's standard
		contractual clauses in the providers' data processing terms.
	</p>

	<h2 id="retention">How long we keep it</h2>
	<ul>
		<li>Website server logs: 30 days</li>
		<li>
			Website pageview events in {legal.analyticsProvider}: up to 7 years, the
			retention period set for our project
		</li>
		<li>Sync server logs: up to 14 days</li>
		<li>Sign-in links and codes: up to 10 minutes</li>
		<li>
			Your sync account, devices, and encrypted workspace data: until you delete
			them or close your account. Copies can remain in our backups until those
			backups expire.
		</li>
		<li>
			Inactive Free accounts: if a Free account doesn't use sync for 12 months,
			we delete its synced data from our servers. We email you at least 60 days
			before, and signing in before then cancels the deletion. The files on your
			devices aren't affected.
		</li>
		<li>
			Plan and billing records: while you have an account, and afterward as long
			as tax and accounting law requires
		</li>
		<li>Emails you send us: as long as we need them to answer you</li>
	</ul>

	<p>
		When we no longer need information for these purposes, we delete it or
		anonymize it.
	</p>

	<h2 id="governance">How we manage personal information</h2>
	<ul>
		<li>
			{legal.privacyOfficer}, is responsible for protecting personal information
			at {legal.entity} and approves how we handle it.
		</li>
		<li>
			We give the people who run the service access to the systems that hold
			personal information, for the work that needs it.
		</li>
		<li>
			We keep and delete information on the schedule above, and we keep a
			register of any security incident.
		</li>
		<li>
			To complain about how we handle your information, email
			<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>. The
			person responsible reviews it and answers within 30 days. If you're not
			satisfied, you can go to a regulator, as the next section explains.
		</li>
	</ul>

	<h2 id="security">How we protect it</h2>
	<p>
		Your devices encrypt your workspace end to end, so a breach of our servers
		wouldn't expose its contents. You sign in with a passkey or an email link,
		so we store no passwords. We limit staff access to the systems that hold
		personal information, and our services use encrypted connections. If a
		breach creates a risk of serious harm, we'll notify you and the relevant
		authorities as the law requires.
	</p>

	<h2 id="rights">Your rights</h2>
	<p>
		Québec's Act respecting the protection of personal information in the
		private sector (as amended by Law 25), Canada's PIPEDA, and, if you live in
		the European Union or the United Kingdom, the GDPR give you rights over your
		personal information. You can ask us to:
	</p>
	<ul>
		<li>
			tell you what personal information we hold about you and give you a copy
		</li>
		<li>correct information that's wrong</li>
		<li>delete your information or close your sync account</li>
		<li>give you your information in a structured, portable format</li>
		<li>
			stop spreading information about you, or de-index a link to it, where the
			law allows
		</li>
		<li>
			stop a particular use, or withdraw consent you gave. In the EU and UK, you
			can also object to processing based on our legitimate interest and ask us
			to restrict processing.
		</li>
	</ul>
	<p>
		We can't read your encrypted workspace data, so a copy we send you stays
		encrypted. Your devices hold the readable files. We make no decisions about
		you by automated processing alone.
	</p>
	<p>
		Email <a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>. We
		reply within 30 days. You can also complain to your privacy regulator, such
		as the Commission d'accès à l'information du Québec, the Office of the
		Privacy Commissioner of Canada, or your local data protection authority in
		the EU or UK.
	</p>

	<h2 id="children">Children</h2>
	<p>
		Noura isn't meant for children under 16, and we don't knowingly collect
		their personal information. If you think a child has given us information,
		contact us and we'll delete it.
	</p>

	<h2 id="changes">Changes to this policy</h2>
	<p>
		We'll post updates on this page and change the effective date at the top. If
		a change affects how we handle your sync account, we'll also email you.
	</p>

	<h2 id="contact">Contact</h2>
	<p>
		{legal.entity}, {address}. Email
		<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>.
	</p>
</LegalPage>

<style>
	code {
		font-size: 14px;
	}
</style>
