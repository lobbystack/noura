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
	description="How Noura handles data across the local Noura apps, noura.app, and optional end-to-end encrypted sync, plus your privacy choices and rights."
	path="privacy/"
>
	<p class="note">
		Noura runs on your computer, iPhone, or iPad, and your notes, tasks, and
		projects stay in files on your device. If you turn on sync, we store an
		encrypted copy that we can't read. The app sends us no analytics, and we
		don't sell or rent personal information.
	</p>

	<h2 id="who-we-are">Who we are</h2>
	<p>
		{legal.entity} ("Noura", "we", "us") publishes the Noura website and the Noura
		apps for computers, iPhone and iPad, and runs Noura sync. We're based in
		Québec, Canada.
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
		<li>The Noura apps for macOS, Windows, Linux, iPhone, and iPad</li>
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
		close the tab. We count page views and desktop download clicks with
		{legal.analyticsProvider} in cookieless mode, without person profiles or
		stored IP addresses. Your browser sends
		{legal.analyticsProvider} the page address, the referring site, and your
		browser and device details. When you click a desktop download button, it
		also sends the operating system, installer format, and button placement.
		{legal.analyticsProvider} hashes your IP address with a daily salt to count
		visits without a persistent identifier, doesn't store the address, and adds
		no location data in this mode. We use these counts to see which pages people
		visit and which installers they download. The site doesn't record sessions,
		capture form entries or general clicks, run surveys, or evaluate feature
		flags. No workspace or account data is involved.
	</p>
	<p>
		Our hosting provider, {legal.websiteHost}, records standard server logs:
		your IP address, browser type, the page you requested, and the time. We use
		these logs to keep the site running and secure. See the
		<a href={resolve('/cookies/')}>cookie policy</a>. To turn off this counting
		in your browser, add <code>?noph</code> to any noura.app URL.
	</p>

	<h3>When you download or update the app</h3>
	<p>
		GitHub hosts our source code, releases, and update files. When you download
		Noura, or when the app checks for an update, GitHub receives your IP address
		and basic request details. The app checks shortly after it starts and every
		6 hours. The check sends no workspace or usage data. From version 0.8.0 on,
		your system's package manager checks for updates to the Linux <code>.deb</code>
		and <code>.rpm</code> packages, through noura.app and GitHub. Both receive your
		IP address and basic request details. GitHub handles this information under the
		<a
			href="https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement"
			>GitHub Privacy Statement</a
		>. We send GitHub no personal information about our users. If you open an
		issue on GitHub, it's public, and GitHub's own terms govern it.
	</p>
	<p>
		Some features download files on first use. Projects, Graph, Dictation,
		Transcription, Chat, and Orbs come from Noura's own releases on GitHub when
		you add them, when a workspace you open uses one your computer lacks, and
		after an update of Noura. Speech models come from
		<a href="https://huggingface.co/privacy">Hugging Face</a>, Chrome for
		Testing comes from Google's Chrome for Testing storage, and Python, uv,
		Node, and the <code>componentize-qjs</code> plugin compiler (downloaded only
		when AI builds a plugin) come from their publishers on GitHub Releases and
		nodejs.org. Those hosts receive your IP address and basic request details.
		The app fetches its signed toolchain list from GitHub when it starts and
		about once a day, and checks each download against that list or the hash
		pinned in the app.
	</p>
	<p>
		While a plugin that uses AI is on and you've connected an AI provider, the
		app downloads the public list of AI models from
		<a href="https://models.dev">models.dev</a> about once a day. The request
		doesn't say who you are, which providers or models you use, or anything
		about your workspace. models.dev receives your IP address and basic request
		details.
	</p>
	<p>
		On iPhone and iPad, Apple delivers the app and its updates, and all of
		Noura's plugins come with it. The app downloads the public list of AI models
		from models.dev about once a day while a provider is connected.
	</p>

	<h3>When you use the app</h3>
	<p>
		Your workspace is a folder on your device. Unless you turn on sync, we don't
		receive its contents. Noura keeps its local settings and other app data on
		your device too. The app sends us no usage analytics or crash reports. If
		you test Noura through TestFlight, Apple collects crash reports, usage
		information, and the feedback you send, and shares them with us. Dictation,
		transcription, the Orb browser, ChatGPT sign-in, and MCP servers are only on
		computers.
	</p>
	<ul>
		<li>
			<strong>AI chat and Orbs.</strong> AI stays off until you connect an AI
			provider you choose, with your own key or a ChatGPT Plus or Pro plan. When
			you chat or an Orb runs, Noura sends your messages to that provider from
			your device, along with the context the run uses: the
			<code>AGENTS.md</code>
			files it loads, the Agent Skills you turned on, an Orb's instructions and memory,
			the chat's plan, and what the AI's tools read or return, such as notes, tasks,
			files, command output, browser pages, and web search results. Chats, plans,
			run records, Orb files, and grants are stored in your workspace or app data
			and sync with the workspace if you turn on sync; only what a run sends reaches
			the provider. The provider's own privacy policy applies. We don't receive any
			of it.
		</li>
		<li>
			<strong>Chat and Orbs on iPhone and iPad.</strong> Chat sends your messages
			and the notes it reads to the AI provider you connect, with your own key.
			The screen where you connect it names that company, and nothing goes there
			before you press Connect. Disconnect removes the key from the device and
			stops an answer in progress. Orbs don't run on iPhone or iPad. A message
			you send an Orb there goes through encrypted sync to a computer that runs
			it, and that computer sends it to its own AI provider. In a shared
			workspace, that can be another member's computer and provider.
		</li>
		<li>
			<strong>Approvals, modes, and runs.</strong> New Orbs and plain chats start
			in Auto mode: reads and reversible edits run, and Noura asks before consequential
			actions such as deleting files, reading or writing outside an Orb's folders,
			contacting a host or site it wasn't granted, changing an instruction file, or
			spending money. Ask mode asks before reversible changes too. Full access runs
			without asking except payments or purchases; its commands run with your user
			account's permissions, outside the sandbox and workspace, and stay outside Undo
			run. On a computer where Noura can't sandbox commands, each command asks first
			in every mode except Full access. Runs that wait for an approval or a question,
			or for you to sign in or pay, pause inside their conversation. Orbs can also start
			on a schedule or event while Noura is open; after 7 days without you, Noura
			holds their triggers until you answer. Each run has limits on answers, time,
			tokens, and denials, and stops for you when it reaches one. When a chat outgrows
			the model's context window, Noura summarizes older messages and sends that summary
			in place of them; the original messages stay in your chat files. Noura keeps
			an activity log for each run and Undo run copies only on that device; it removes
			undo copies after 30 days, or sooner when they pass 500 MB.
		</li>
		<li>
			<strong>Browser and web pages.</strong> An Orb with its browser on, or a plain
			chat with Browser turned on, gets its own Chrome for Testing profile on your
			device with its own cookies and site data. Sites you visit receive your IP address
			and page requests from your device, as they would from a browser. Noura hides
			password, payment-card, and one-time-code fields from the AI, blacks them out
			in screenshots, and pauses the run so you can sign in or pay yourself. The sites'
			own privacy policies and terms apply. We don't receive any of it.
		</li>
		<li>
			<strong>Web search.</strong> On a computer, web search stays on until you
			turn it off in the AI settings. On iPhone and iPad, Chat can search the
			web while a provider is connected. When a chat or an Orb searches the web,
			Noura sends the query from your device to that chat's AI provider if the
			provider searches the web itself: OpenAI, including your ChatGPT plan,
			Anthropic, DeepSeek, xAI, or OpenRouter. With any other provider, Noura
			sends the query to
			<a href="https://exa.ai/privacy-policy">Exa</a>,
			<a href="https://parallel.ai/privacy-policy">Parallel</a>, or
			<a href="https://www.tavily.com/privacy">Tavily</a>, which need no
			account. On a computer it also does so when the provider's own search
			fails. On iPhone and iPad it doesn't, and the search fails instead. Each
			gets the query and your IP address and handles them under its own privacy
			policy. When the AI reads a web page, that site gets your IP address, as
			it would from your browser, and the page text goes to the AI provider when
			the AI reads it. We don't receive any of it.
		</li>
		<li>
			<strong>Dictation and transcription.</strong> Dictation and Transcription record
			your microphone, and Transcription can also record the sound other apps play.
			Noura turns speech into text on your device with a model you download. Audio,
			recordings in progress, the last dictation, and your speech settings stay in
			app data on your device and don't sync; a transcript and its notes are saved
			in your workspace, which syncs if you turn sync on. When you summarize a meeting,
			Noura sends the transcript, your notes, and meeting details to your chosen AI
			provider.
		</li>
		<li>
			<strong>API keys.</strong> Noura stores provider keys and your ChatGPT sign-in
			in your operating system's credential store. It keeps your ChatGPT account email
			and client registration in its app data. They never reach us. If you continue
			with ChatGPT, OpenAI handles that sign-in.
		</li>
		<li>
			<strong>External AI tools and MCP servers.</strong> If you connect an external
			AI assistant to Noura through the Model Context Protocol (MCP), that assistant
			can read and change your workspace on your device without confirmation prompts,
			under its own privacy policy. If you configure outbound MCP servers for Chat
			or Orbs, Noura stores their credentials in your operating system's credential
			store and talks directly from your device to the servers you configure; we
			never receive that traffic.
		</li>
		<li>
			<strong>Widgets and sharing on iPhone and iPad.</strong> Widgets read a
			small summary of today's tasks and your latest note's title. What you
			share to Noura from another app waits on the device until you open Noura.
		</li>
	</ul>

	<h3 id="sync">When you use sync</h3>
	<p>
		Your devices encrypt your workspace before they upload it. Only your
		devices, the devices of people you invite, and any recovery kit you export
		hold the keys, so we can't read your notes, file names, or attachments. Your
		passkeys stay on your device or authenticator; we store only their public
		keys. To run sync, our server stores:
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
					confirmed the address, the public keys of your passkeys, and the
					signed history of the devices and recovery identity added to or
					removed from your account
				</td>
			</tr>
			<tr>
				<td>Devices</td>
				<td>
					Each device's ID and public keys, the signed list of devices on your
					account, which devices have a session, and a hash of each device's
					sign-in token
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
					membership changes and invitations, which device changed each random
					object ID and how often, whether an object was deleted, padded sizes,
					when you uploaded each attachment, share links (hashed token, expiry,
					and encrypted snapshot), and the encrypted workspace profile
				</td>
			</tr>
			<tr>
				<td>Run leases</td>
				<td>
					In a synced workspace, an opaque random ID for an Orb run's lease,
					which device holds it, and when it started, moved, renewed, or ended
				</td>
			</tr>
			<tr>
				<td>Usage</td>
				<td>
					How much storage each workspace uses, how many workspaces and members
					you have, and your daily transfer amounts, so we can apply your plan's
					limits
				</td>
			</tr>
			<tr>
				<td>Plan</td>
				<td>
					Your plan, subscription status and billing period, price and currency,
					billing country and region, and the customer and subscription IDs from
					{processor}
				</td>
			</tr>
			<tr>
				<td>Consents</td>
				<td>
					Your answers at checkout accepting the plan, renewal, and immediate
					start, with the time, plan, and text version
				</td>
			</tr>
			<tr>
				<td>Activity</td>
				<td>
					The last month your account used sync, how many inactivity warnings it
					got, and the language of your account pages
				</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.syncHost} ({legal.syncHostEntity}) runs the sync server in its data
		centre in
		{legal.syncRegion}, so everything in this table is stored in the United
		States. Cloudflare sits in front of the server and stores our encrypted
		backups in Cloudflare R2, which encrypts stored data at rest. Cloudflare
		sees your IP address and the encrypted requests your devices send. We keep
		encrypted backups for up to 30 days, and they then expire.
	</p>
	<p>
		From Settings > Sync, you can delete a synced copy of a workspace with
		<strong>Delete synced copy</strong>. That removes the workspace from our
		servers and stops sync for it on every device; the files on your devices
		stay. The active copy on our servers becomes inaccessible at once, and our
		routine maintenance reclaims the stored encrypted objects shortly after,
		usually within minutes; the maintenance pass runs every 60 seconds. We keep
		an opaque random ID for the closed workspace to prevent its reuse; it isn't
		linked to your account after closure. Copies can remain in encrypted backups
		for up to 30 days. We don't intend to restore a deleted copy from backups
		except as part of disaster recovery.
	</p>
	<p>
		From Settings > Account, or Settings > Sync &amp; account on iPhone and
		iPad, you can delete your whole sync account with
		<strong>Delete account</strong>, or email us if you can't open the app. If
		you have an active paid subscription, we cancel it with {processor} before
		deleting anything; if cancellation fails, the account stays open so you
		aren't left paying for a deleted account. Deleting your account removes your
		email address, passkeys, devices, active sessions, account records,
		memberships, and every workspace you own along with its encrypted data and
		attachments from our servers. Sync stops and your local files stay
		untouched. Shared workspaces owned by other people stay open for them
		without you; if another owner's workspace still references your account in
		its signed membership history, our server keeps only the cryptographic key
		records needed to verify that history. Copies can remain in encrypted
		backups for up to 30 days until they expire.
	</p>
	<p>
		If you export a recovery kit, we never receive the kit file or its secret.
		The server stores your recovery identity's public key in your account
		history and encrypted copies of workspace keys for it. Anyone with both the
		kit file and its secret can decrypt your synced data and recover a device
		into your account; keep them apart.
	</p>
	<p>
		The server also keeps some data for a short time: sign-in links, codes,
		device grants and challenges for up to 10 minutes, deleted when used;
		request and transfer counters for abuse prevention, which hold a device ID,
		an account ID, or a keyed hash of your IP address, with per-minute counts
		deleted within about a minute after each counting window and daily transfer
		counts reset each UTC day; and server logs for up to 14 days. The logs
		record route templates, request IDs and status codes; they don't hold
		account IDs, record contents, tokens, or workspace data. Run leases are
		deleted 24 hours after the run ends. A share link's encrypted snapshot is
		deleted when the link expires or is revoked. An invitation expires after 7
		days; after it is approved or revoked we keep only its ID until that expiry.
	</p>
	<p>
		The account pages at sync.noura.app use an essential session cookie to keep
		you signed in, a language cookie to remember your choice, and a short-lived
		cookie to carry a checkout choice. They set no analytics cookies. The share
		viewer stores the highest version number of a shared note it showed in your
		browser's local storage. The <a href={resolve('/cookies/')}>cookie policy</a
		>
		describes these.
	</p>
	<p>
		We email you sign-in links and notices about your account, such as a
		workspace reaching its storage limit, a workspace over your plan, or an
		inactive account we're about to clear.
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
			counting website visits and download clicks, preventing abuse, and answering
			your messages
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
					{legal.websiteHost} hosts the website, sits in front of the sync server
					to protect it, and stores our encrypted backups in Cloudflare R2. It sees
					your IP address, the encrypted requests your devices send, and our encrypted
					backups.
				</li>
				<li>
					{legal.analyticsProvider} counts visits and desktop download button clicks
					on noura.app for us. It receives the pageview and download-click data
					described above and stores it in {legal.analyticsRegion}, under its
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
				<td>
					Website, traffic to the sync server, and encrypted backups in
					Cloudflare R2
				</td>
				<td>United States company, with servers worldwide</td>
			</tr>
			<tr>
				<td>{legal.analyticsProvider}</td>
				<td>Cookieless website visit and download click counts</td>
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
					Code, releases, Noura's plugins, toolchain manifest, Python, uv, and
					<code>componentize-qjs</code> release files, and update downloads. It
					gets your IP address from your device.
				</td>
				<td>United States</td>
			</tr>
			<tr>
				<td>Google, Hugging Face, Node.js, and models.dev</td>
				<td>
					Chrome for Testing, speech model, Node, and AI model list downloads.
					They get your IP address from your device.
				</td>
				<td>United States and elsewhere</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.websiteHost}, {legal.analyticsProvider}, {legal.syncHost}, {legal.emailProvider},
		and {processor} each handle your information under a written agreement, their
		data processing terms, that limits them to providing their service to us, requires
		security measures, and requires them to tell us about breaches. We have no such
		agreement with GitHub, Google, Hugging Face, Node.js, or models.dev, which aren't our processors.
		They get your IP address from your device when you download Noura, an update,
		one of Noura's plugins, a toolchain, a speech model, or the list of AI models,
		and handle it under their own privacy statements.
		{processor} also follows its own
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
			Website pageview and download click events in {legal.analyticsProvider}:
			up to 7 years, the
			current events retention period that applies to our project. {legal.analyticsProvider}
			deletes expired events in a monthly cleanup, so they can remain up to about
			two months longer, and its event backups expire in about two weeks.
		</li>
		<li>Sync server logs: up to 14 days</li>
		<li>
			Sign-in links and codes: up to 10 minutes; request counters: per-minute
			counts deleted within about a minute after each window, and daily transfer
			counts reset each UTC day
		</li>
		<li>Run leases: 24 hours after the run ends</li>
		<li>
			Invitations and share links: invitations expire within 7 days; share links
			expire in 1 to 30 days or when revoked, and we delete the snapshot then
		</li>
		<li>
			Your sync account and devices: while your account is open. You can remove
			devices or delete your whole sync account in Settings > Account, or email
			us to ask. If another owner's shared workspace still references your
			account in its signed membership history, we keep only the cryptographic
			key records needed to verify that history.
		</li>
		<li>
			Encrypted workspace data: until you delete a synced copy from Settings >
			Sync, delete your account in Settings > Account (or ask us to close it),
			or a workspace closes under the plan terms. You can also turn off sync for
			a folder and leave a workspace in the app.
		</li>
		<li>
			Encrypted backups: kept for up to 30 days and then they expire; we don't
			intend to restore a deleted copy from them except as part of disaster
			recovery
		</li>
		<li>
			Inactive Free accounts: if a Free account and everyone in the workspaces
			it owns go 10 months without using sync, we send a first warning email,
			and a second at 11 months. At 13 months we close the workspaces the
			account owns and delete their synced data, at least 60 days after the
			first warning. Opening Noura or signing in at sync.noura.app before then
			makes the account active and cancels it, and upgrading to a paid plan
			keeps them too. The files on your devices aren't affected.
		</li>
		<li>
			Plan and billing records: while you have an account, and afterward as long
			as tax and accounting law requires
		</li>
		<li>Consent records for paid plans: 3 years</li>
		<li>Billing event IDs from our payment provider: 100 days</li>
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
		<li>
			delete your information, delete a synced copy from Settings > Sync, or
			delete your sync account in Settings > Account
		</li>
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
		You can delete a synced copy in Settings > Sync or delete your whole sync
		account in Settings > Account at any time. For any other request, email
		<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>. We reply
		within 30 days. You can also complain to your privacy regulator, such as the
		Commission d'accès à l'information du Québec, the Office of the Privacy
		Commissioner of Canada, or your local data protection authority in the EU or
		UK.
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
