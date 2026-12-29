<script lang="ts">
	import { resolve } from '$app/paths';
	import LegalPage from '$lib/components/LegalPage.svelte';
	import { addressEs } from '$lib/legal-address';
	import { siteConfig } from '$lib/site-config';

	const legal = siteConfig.legal;
	const processor = legal.paymentProcessor;
	const email = legal.contactEmail;
</script>

<LegalPage
	locale="es"
	title="Política de privacidad"
	description="Cómo trata Noura tus datos en la aplicación local, en noura.app y en la sincronización cifrada opcional, junto con tus derechos."
	path="es/privacy/"
>
	<p class="note">
		Noura funciona en tu equipo, iPhone o iPad, y tus notas, tareas y proyectos
		permanecen en archivos dentro de tu dispositivo. Si activas la
		sincronización, guardamos una copia cifrada que no podemos leer. La
		aplicación no nos envía analítica y no vendemos ni alquilamos información
		personal.
	</p>

	<h2 id="who-we-are">Quiénes somos</h2>
	<p>
		{legal.entity} («Noura», «nosotros») publica el sitio web de Noura y las
		aplicaciones de Noura para ordenador, iPhone e iPad, y opera el servicio de
		sincronización de Noura. Nuestra empresa tiene sede en Québec, Canadá.
	</p>
	<p>
		{legal.privacyOfficerEs} es responsable de la protección de los datos
		personales y atiende solicitudes en
		<a href={`mailto:${email}`}>{email}</a> o por correo postal en
		{legal.entity}, {addressEs}.
	</p>

	<h2 id="scope">Qué cubre esta política</h2>
	<ul>
		<li>El sitio noura.app</li>
		<li>Las aplicaciones Noura para macOS, Windows, Linux, iPhone e iPad</li>
		<li>La sincronización de Noura, el servicio alojado en sync.noura.app</li>
	</ul>
	<p>
		La aplicación funciona sin cuenta. La sincronización es opcional y requiere
		una cuenta gratuita. Si alojas tu propio servidor de sincronización, no
		recibimos ninguno de sus datos y esta política no se aplica a ese servidor.
	</p>

	<h2 id="collect">Qué datos recopilamos</h2>

	<h3>Cuando visitas noura.app</h3>
	<p>
		El sitio no instala cookies ni guarda identificadores de analítica en tu
		navegador. SvelteKit, el framework que genera el sitio, guarda la posición
		de desplazamiento y el estado de la página en el almacenamiento de sesión de
		la pestaña actual, que el navegador borra al cerrarla. Contamos las páginas
		vistas y los clics en los botones de descarga de la aplicación de escritorio
		con {legal.analyticsProvider} en modo sin cookies, sin perfiles de persona
		ni almacenamiento de direcciones IP. Tu navegador envía a
		{legal.analyticsProvider} la dirección de la página, el sitio de origen y
		datos básicos sobre tu navegador y dispositivo. Cuando pulsas un botón de
		descarga, también envía el sistema operativo, el formato del instalador y la
		ubicación del botón. {legal.analyticsProvider} calcula un hash de tu
		dirección IP con una sal que rota cada día para contar visitas sin un
		identificador persistente; no guarda la IP ni añade datos de ubicación en
		este modo. Esos conteos nos dicen qué páginas se visitan y qué instaladores
		se descargan. El sitio no graba sesiones, no captura campos de formulario ni
		clics generales, no muestra encuestas y no evalúa indicadores de funciones.
		No interviene ningún dato de cuenta ni de tu espacio de trabajo.
	</p>
	<p>
		Nuestro proveedor de alojamiento, {legal.websiteHost}, mantiene registros de
		servidor habituales: tu dirección IP, el tipo de navegador, la página
		solicitada y la hora. Los usamos para mantener el sitio activo y seguro.
		Consulta la <a href={resolve('/es/cookies/')}>política de cookies</a>. Para
		desactivar el conteo en tu navegador, añade <code>?noph</code> a cualquier
		dirección de noura.app.
	</p>

	<h3>Cuando descargas o actualizas la aplicación</h3>
	<p>
		GitHub aloja nuestro código fuente, las versiones publicadas y los archivos
		de actualización. Cuando descargas Noura o cuando la aplicación comprueba si
		hay una actualización, GitHub recibe tu dirección IP y los datos básicos de
		la solicitud. La aplicación comprueba al poco de iniciarse y después cada 6
		horas. Esta comprobación no envía datos de tu espacio de trabajo ni de uso.
		A partir de la versión 0.8.0, el gestor de paquetes de tu sistema busca
		actualizaciones de los paquetes Linux <code>.deb</code> y <code>.rpm</code>, a través de
		noura.app y GitHub. Ambos reciben tu dirección IP y los datos básicos de la
		solicitud. GitHub trata
		esa información según su
		<a
			href="https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement"
			>declaración de privacidad</a
		>
		(en inglés). No enviamos a GitHub datos personales de nuestros usuarios. Si
		abres un informe (<em>issue</em>) en GitHub, es público y se rige por las
		condiciones de GitHub.
	</p>
	<p>
		Algunas funciones descargan archivos la primera vez que las usas. Proyectos,
		Grafo, Dictado, Transcripción, Chat y Orbs vienen de las versiones de Noura
		publicadas en GitHub cuando los añades, cuando un espacio que abres usa uno
		que falta en tu ordenador y después de una actualización de Noura. Los
		modelos de voz provienen de
		<a href="https://huggingface.co/privacy">Hugging Face</a>, Chrome for
		Testing proviene del almacenamiento de Chrome for Testing de Google, y
		Python, uv, Node y el compilador de plugins <code>componentize-qjs</code>
		(descargado solo cuando la IA compila un plugin) provienen de sus editores
		en GitHub Releases y nodejs.org. Esos servidores reciben tu dirección IP y
		los datos básicos de la solicitud. La aplicación descarga su manifiesto
		firmado de herramientas desde GitHub al iniciarse y aproximadamente una vez
		al día, y verifica cada descarga contra ese manifiesto o el hash fijado en
		la aplicación.
	</p>
	<p>
		Mientras un plugin que usa IA está activado y tienes conectado un proveedor
		de IA, la aplicación descarga aproximadamente una vez al día la lista
		pública de modelos de IA de
		<a href="https://models.dev">models.dev</a>. La solicitud no indica quién
		eres, qué proveedores o modelos usas ni nada sobre tu espacio de trabajo.
		models.dev recibe tu dirección IP y los datos básicos de la solicitud.
	</p>
	<p>
		En iPhone e iPad, Apple distribuye la aplicación y sus actualizaciones, y
		todos los plugins de Noura vienen incluidos. La aplicación descarga la lista
		pública de modelos de IA de models.dev aproximadamente una vez al día
		mientras haya un proveedor conectado.
	</p>

	<h3>Cuando usas la aplicación</h3>
	<p>
		Tu espacio de trabajo es una carpeta en tu dispositivo. Salvo que actives la
		sincronización, nunca recibimos su contenido. Noura también guarda sus
		ajustes locales y otros datos de aplicación en tu dispositivo. La aplicación
		no nos envía datos de uso ni informes de fallos. Si pruebas Noura mediante
		TestFlight, Apple recopila informes de fallos, datos de uso y los
		comentarios que envías, y los comparte con nosotros. El dictado, la
		transcripción, el navegador de los Orbs, el inicio de sesión con ChatGPT y
		los servidores MCP solo están disponibles en ordenadores.
	</p>
	<ul>
		<li>
			<strong>Chat de IA y Orbs.</strong> La IA permanece desactivada hasta que
			conectas el proveedor que elijas, con tu propia clave o un plan ChatGPT
			Plus o Pro. Cuando chateas o se ejecuta un Orb, Noura envía tus mensajes
			desde tu dispositivo a ese proveedor junto con el contexto que usa la
			ejecución: los archivos <code>AGENTS.md</code> que carga, las Agent Skills
			que activaste, las instrucciones y la memoria del Orb, el plan de la
			conversación y lo que leen o devuelven las herramientas de la IA (como tus
			notas, tareas, archivos, salidas de comandos, páginas web y resultados de
			búsqueda). Los chats, planes, registros de ejecución, archivos de Orbs y
			permisos se guardan en tu espacio de trabajo o en los datos de la
			aplicación, y se sincronizan si activas la sincronización; al proveedor
			solo llega lo que envía cada ejecución. Se aplica la política de privacidad
			del proveedor. Nosotros no recibimos nada de esto.
		</li>
		<li>
			<strong>Chat y Orbs en iPhone e iPad.</strong> Chat envía tus mensajes y
			las notas que lee al proveedor de IA que conectas, con tu propia clave. La
			pantalla donde lo conectas nombra a esa empresa, y no se envía nada antes
			de que pulses Connect. Disconnect elimina la clave del dispositivo y
			detiene cualquier respuesta en curso. Los Orbs no se ejecutan en iPhone ni
			en iPad. Un mensaje que envías a un Orb desde allí pasa por la
			sincronización cifrada a un ordenador que lo ejecuta, y ese ordenador lo
			envía a su propio proveedor de IA. En un espacio de trabajo compartido,
			puede ser el ordenador y el proveedor de otro miembro.
		</li>
		<li>
			<strong>Aprobaciones, modos y ejecuciones.</strong> Los nuevos Orbs y los
			chats normales arrancan en modo Auto: las lecturas y los cambios
			reversibles se ejecutan, y Noura pregunta antes de cualquier acción
			importante como borrar archivos, leer o escribir fuera de las carpetas de
			un Orb, contactar un host o sitio no autorizado, editar un archivo de
			instrucciones o gastar dinero. El modo Ask también pregunta antes de los
			cambios reversibles. El acceso completo (Full access) se ejecuta sin
			preguntar, salvo para pagos o compras; sus comandos corren con los
			permisos de tu usuario, fuera del entorno aislado y de la carpeta de
			trabajo, y no los cubre Undo run. En un equipo donde Noura no pueda aislar
			comandos, cada comando pide aprobación en todos los modos salvo Full
			access. Las ejecuciones que esperan aprobación, respuesta, inicio de
			sesión o pago aparecen en Waiting for you. Los Orbs también pueden
			arrancar por horario o evento mientras Noura está abierto; tras 7 días sin
			respuesta tuya, Noura pausa sus disparadores hasta que respondas. Cada
			ejecución tiene límites de respuestas, tiempo, tokens y rechazos, y se
			detiene cuando alcanza alguno. Cuando una conversación supera la ventana
			de contexto del modelo, Noura resume los mensajes antiguos y envía ese
			resumen; los originales permanecen en tus archivos de chat. Noura guarda
			un registro de actividad por ejecución y conserva las copias de Undo run
			solo en este dispositivo; borra esas copias a los 30 días, o antes si
			superan los 500 MB.
		</li>
		<li>
			<strong>Navegador y páginas web.</strong> Un Orb con el navegador activado
			y un chat normal que use herramientas de navegador obtienen su propio
			perfil de Chrome for Testing en tu dispositivo, con sus propias cookies y
			datos de sitios. Los sitios que visitas reciben tu dirección IP y las
			solicitudes desde tu dispositivo, como desde cualquier navegador. Noura
			oculta a la IA los campos de contraseña, tarjeta y código de un solo uso,
			los tapa en las capturas de pantalla y pausa la ejecución para que inicies
			sesión o pagues tú. Se aplican las políticas y condiciones de cada sitio.
			Nosotros no recibimos nada de esto.
		</li>
		<li>
			<strong>Búsqueda web.</strong> En un ordenador, la búsqueda web sigue
			activa hasta que la desactivas en los ajustes de IA. En iPhone e iPad,
			Chat puede buscar en la web mientras haya un proveedor conectado. Cuando
			una conversación o un Orb busca en la web, Noura envía la consulta desde
			tu dispositivo al proveedor de IA de esa conversación si este incluye
			búsqueda propia: OpenAI (incluido tu plan de ChatGPT), Anthropic, DeepSeek,
			xAI u OpenRouter. Con cualquier otro proveedor, Noura envía la consulta a
			<a href="https://exa.ai/privacy-policy">Exa</a>,
			<a href="https://parallel.ai/privacy-policy">Parallel</a> o
			<a href="https://www.tavily.com/privacy">Tavily</a>, que no requieren
			cuenta. En un ordenador también lo hace cuando falla la búsqueda propia
			del proveedor. En iPhone e iPad no lo hace, y la búsqueda falla en su
			lugar. Cada servicio recibe la consulta y tu dirección IP y las trata
			según su propia política de privacidad (en inglés). Cuando la IA lee una
			página web, ese sitio recibe tu dirección IP como desde un navegador, y el
			texto de la página se envía al proveedor de IA cuando la IA lo lee.
			Nosotros no recibimos nada de esto.
		</li>
		<li>
			<strong>Dictado y transcripción.</strong> El dictado y la transcripción
			graban tu micrófono, y la transcripción también puede grabar el audio de
			otras aplicaciones. Noura transcribe en tu dispositivo con un modelo que
			tú descargas. El audio, las grabaciones en curso, el último dictado y tus
			ajustes de voz quedan en los datos de la aplicación de tu dispositivo y no
			se sincronizan; la transcripción y sus notas se guardan en tu espacio de
			trabajo, que se sincroniza si activas la sincronización. Cuando resumes
			una reunión, Noura envía la transcripción, tus notas y los detalles de la
			reunión al proveedor de IA que elegiste.
		</li>
		<li>
			<strong>Claves de API.</strong> Noura guarda las claves de proveedores y
			tu inicio de sesión de ChatGPT en el almacén de credenciales de tu sistema
			operativo. Guarda el correo de tu cuenta de ChatGPT y el registro del
			cliente en los datos de la aplicación. Nunca nos llegan. Si continúas con
			ChatGPT, OpenAI gestiona ese inicio de sesión.
		</li>
		<li>
			<strong>Herramientas externas de IA y servidores MCP.</strong> Si conectas
			un asistente de IA externo a Noura mediante el Model Context Protocol (MCP),
			ese asistente puede leer y editar tu espacio de trabajo en tu dispositivo sin
			confirmaciones, bajo su propia política de privacidad. Si configuras servidores
			MCP salientes para Chat u Orbs, Noura guarda sus credenciales en el almacén
			de credenciales de tu sistema operativo y se comunica directamente desde tu
			dispositivo con los servidores que configuras; nosotros nunca recibimos ese
			tráfico.
		</li>
		<li>
			<strong>Widgets y compartir en iPhone e iPad.</strong> Los widgets leen un
			breve resumen de las tareas de hoy y el título de tu última nota. Lo que
			compartes con Noura desde otra aplicación espera en el dispositivo hasta
			que abres Noura.
		</li>
	</ul>

	<h3 id="sync">Cuando usas la sincronización</h3>
	<p>
		Tus dispositivos cifran tu espacio de trabajo antes de subirlo. Solo tus
		dispositivos, los de las personas que invitas y cualquier kit de
		recuperación que exportes tienen las claves, así que no podemos leer tus
		notas, nombres de archivo ni adjuntos. Tus llaves de acceso (passkeys)
		permanecen en tu dispositivo o autenticador; nosotros solo guardamos sus
		claves públicas. Para operar la sincronización, nuestro servidor guarda:
	</p>
	<table>
		<thead>
			<tr><th>Qué</th><th>Detalles</th></tr>
		</thead>
		<tbody>
			<tr>
				<td>Cuenta</td>
				<td>
					Tu correo electrónico, un identificador de cuenta derivado de él, si
					la dirección está confirmada, las claves públicas de tus llaves de
					acceso y el historial firmado de los dispositivos y la identidad de
					recuperación añadidos o quitados de tu cuenta
				</td>
			</tr>
			<tr>
				<td>Dispositivos</td>
				<td>
					El identificador y las claves públicas de cada dispositivo, la lista
					firmada de dispositivos de tu cuenta, qué dispositivos tienen sesión
					activa y un hash del token de sesión de cada uno
				</td>
			</tr>
			<tr>
				<td>Datos cifrados del espacio de trabajo</td>
				<td>
					Tus archivos, adjuntos, historial de versiones y nombre del espacio,
					todo cifrado y con relleno para que solo veamos su tamaño aproximado
				</td>
			</tr>
			<tr>
				<td>Registros de sincronización</td>
				<td>
					Identificadores de espacios de trabajo, propietario, miembros y
					roles, cambios de miembros e invitaciones, qué dispositivo editó cada
					identificador aleatorio de objeto y cuántas veces, si un objeto fue
					eliminado, tamaños con relleno, cuándo subiste cada adjunto, enlaces
					compartidos (hash del token, vencimiento e instantánea cifrada) y el
					perfil cifrado del espacio
				</td>
			</tr>
			<tr>
				<td>Concesiones de ejecución</td>
				<td>
					En un espacio sincronizado, un identificador aleatorio opaco para la
					concesión de una ejecución de Orb, qué dispositivo la posee y cuándo
					empezó, se movió, se renovó o terminó
				</td>
			</tr>
			<tr>
				<td>Uso</td>
				<td>
					El almacenamiento usado por cada espacio, cuántos espacios y miembros
					tienes y tus transferencias diarias, para aplicar los límites de tu
					plan
				</td>
			</tr>
			<tr>
				<td>Plan</td>
				<td>
					Tu plan, el estado y periodo de facturación de tu suscripción, el
					precio y la moneda, tu país y región de facturación y tus
					identificadores de cliente y suscripción en {processor}
				</td>
			</tr>
			<tr>
				<td>Consentimientos</td>
				<td>
					Tus respuestas en el pago aceptando el plan, la renovación y el inicio
					inmediato, con la hora, el plan y la versión del texto
				</td>
			</tr>
			<tr>
				<td>Actividad</td>
				<td>
					El último mes en que tu cuenta usó la sincronización, cuántos avisos
					de inactividad enviamos y el idioma de tus páginas de cuenta
				</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.syncHost} ({legal.syncHostEntity}) opera el servidor de
		sincronización en su centro de datos de {legal.syncRegionEs}, por lo que
		todo lo de la tabla anterior se guarda en Estados Unidos. Cloudflare se
		sitúa delante del servidor y guarda nuestras copias de seguridad cifradas
		en Cloudflare R2, que cifra los datos en reposo. Cloudflare ve tu dirección
		IP y las solicitudes cifradas de tus dispositivos. Conservamos las copias de
		seguridad cifradas durante un máximo de 30 días y luego vencen.
	</p>
	<p>
		Desde Settings &gt; Sync puedes borrar la copia sincronizada de un espacio
		de trabajo con <strong>Delete synced copy</strong>. Esto retira el espacio
		de nuestros servidores y detiene la sincronización en todos los dispositivos;
		los archivos locales permanecen intactos. La copia activa en nuestros
		servidores deja de ser accesible al instante y el mantenimiento recoge los
		objetos cifrados poco después, normalmente en unos minutos; corre cada 60
		segundos. Conservamos un identificador aleatorio opaco del espacio cerrado
		para evitar que se reutilice; deja de estar ligado a tu cuenta tras el
		cierre. Pueden quedar copias en los respaldos cifrados hasta 30 días. No
		tenemos previsto restaurar una copia borrada desde respaldos salvo en una
		recuperación ante desastres.
	</p>
	<p>
		Desde Settings &gt; Account, o Settings &gt; Sync &amp; account en iPhone e
		iPad, puedes eliminar toda tu cuenta de sincronización con
		<strong>Delete account</strong>, o escribirnos si no puedes abrir la
		aplicación. Si tienes una suscripción de pago activa, la
		cancelamos en {processor} antes de borrar nada; si la cancelación falla, la
		cuenta permanece abierta para que no sigas pagando por una cuenta borrada.
		Al eliminar tu cuenta borramos de nuestros servidores tu correo electrónico,
		llaves de acceso, dispositivos, sesiones activas, registros de cuenta,
		membresías y cada espacio de trabajo que posees junto con sus datos cifrados
		y adjuntos. La sincronización se detiene y tus archivos locales quedan
		intactos. Los espacios compartidos que pertenecen a otras personas siguen
		abiertos para ellas sin ti; si el espacio de otro propietario aún menciona
		tu cuenta en su historial firmado de miembros, nuestro servidor conserva
		solo los registros de claves criptográficas necesarios para verificar ese
		historial. Pueden quedar copias en los respaldos cifrados durante un máximo
		de 30 días, hasta que venzan.
	</p>
	<p>
		Si exportas un kit de recuperación, nunca recibimos el archivo del kit ni su
		secreto. El servidor guarda la clave pública de tu identidad de recuperación
		en el historial de tu cuenta y copias cifradas de las claves de tus espacios
		para ella. Quien tenga tanto el archivo del kit como su secreto puede
		descifrar tus datos sincronizados y recuperar un dispositivo en tu cuenta;
		guárdalos por separado.
	</p>
	<p>
		El servidor también conserva ciertos datos de forma breve: enlaces, códigos,
		autorizaciones de dispositivo y desafíos de acceso durante un máximo de 10
		minutos (se borran en cuanto se usan); contadores de solicitudes y
		transferencias para evitar abusos, que contienen un ID de dispositivo, ID de
		cuenta o un hash cifrado de tu dirección IP (los contadores por minuto se
		borran al minuto siguiente de cada periodo y los de transferencia diaria se
		reinician cada día UTC); y registros del servidor durante un máximo de 14
		días. Los registros muestran plantillas de ruta, ID de solicitud y códigos
		de estado; no contienen ID de cuenta, contenido, tokens ni datos de espacio.
		Las concesiones de ejecución se borran 24 horas después de finalizar. La
		instantánea cifrada de un enlace compartido se borra cuando vence o se
		revoca. Una invitación vence a los 7 días; tras aprobarse o revocarse, solo
		conservamos su identificador hasta que venza.
	</p>
	<p>
		Las páginas de cuenta en sync.noura.app usan una cookie de sesión esencial
		para mantenerte conectado, una cookie de idioma para recordar tu elección y
		una cookie breve para conservar el plan elegido hasta el pago. No usan
		cookies de analítica. El visor de enlaces compartidos guarda en el
		almacenamiento local de tu navegador el número de versión más alto de una
		nota compartida que mostró. La
		<a href={resolve('/es/cookies/')}>política de cookies</a> las describe.
	</p>
	<p>
		Te enviamos por correo enlaces de inicio de sesión y avisos de tu cuenta,
		por ejemplo cuando un espacio se acerca al límite de almacenamiento, supera
		tu plan o estamos por vaciar una cuenta inactiva.
	</p>

	<h3 id="payments">Cuando compras un plan de sincronización</h3>
	<p>
		{processor} vende nuestros planes de sincronización como vendedor oficial (<em
			>merchant of record</em
		>). Cuando compras uno, {processor} recopila tu nombre, correo electrónico,
		dirección de facturación, datos de pago y cualquier número fiscal que
		indiques, y los trata según su propia
		<a href={legal.paymentProcessorPrivacyUrl}>política de privacidad</a>
		(en inglés). {processor} nos envía tu correo, el plan comprado, tus ID de
		cliente y suscripción y el estado de la suscripción. Nunca recibimos tu
		número completo de tarjeta.
	</p>

	<h3>Cuando nos escribes</h3>
	<p>
		Si nos escribes, recibimos tu correo electrónico y tu mensaje. Los usamos
		para responderte.
	</p>

	<h2 id="use">Cómo usamos la información</h2>
	<p>Usamos la información personal para:</p>
	<ul>
		<li>
			operar, proteger y corregir el sitio, la aplicación y la sincronización;
		</li>
		<li>
			iniciar tu sesión, sincronizar tus espacios y aplicar los límites y la
			facturación de tu plan;
		</li>
		<li>enviarte enlaces de inicio de sesión y avisos de tu cuenta;</li>
		<li>responder tus mensajes;</li>
		<li>prevenir fraudes y abusos;</li>
		<li>
			cumplir obligaciones legales, como la conservación de registros fiscales.
		</li>
	</ul>
	<p>No usamos tu información para publicidad ni creamos perfiles sobre ti.</p>
	<p>
		Obtenemos estos datos de ti cuando visitas el sitio, inicias sesión, usas la
		sincronización, compras un plan o nos escribes, y de {processor} cuando
		pagas. Los usamos para estos fines y te pediríamos consentimiento antes de
		usarlos para cualquier otro fin.
	</p>

	<h3 id="legal-bases">Bases legales según el RGPD</h3>
	<p>Si te aplica el RGPD, nos basamos en:</p>
	<ul>
		<li>
			<strong>nuestro contrato contigo</strong>, para gestionar tu cuenta,
			sincronizar tus espacios, aplicar tu plan y enviarte avisos de cuenta;
		</li>
		<li>
			<strong>nuestro interés legítimo</strong> en mantener el sitio y la
			sincronización seguros, contar las visitas al sitio y los clics de
			descarga, prevenir abusos y responder tus mensajes;
		</li>
		<li>
			<strong>nuestras obligaciones legales</strong>, como llevar registros
			fiscales y contables.
		</li>
	</ul>

	<h2 id="share">Con quién compartimos los datos</h2>
	<p>Solo compartimos información personal con:</p>
	<ul>
		<li>
			los proveedores que operan partes de Noura para nosotros:
			<ul>
				<li>
					{legal.websiteHost} aloja el sitio, protege el acceso al servidor de
					sincronización y guarda nuestros respaldos cifrados en Cloudflare R2.
					Ve tu dirección IP, las solicitudes cifradas de tus dispositivos y los
					respaldos cifrados.
				</li>
				<li>
					{legal.analyticsProvider} cuenta las visitas y los clics de descarga
					de noura.app para nosotros. Recibe los datos de página y de clic de
					descarga descritos arriba y los guarda en {legal.analyticsRegionEs},
					según su
					<a href={legal.analyticsProviderPrivacyUrl}
						>política de privacidad</a
					>
					(en inglés).
				</li>
				<li>
					{legal.syncHost} ({legal.syncHostEntity}) opera los servidores de
					sincronización en {legal.syncRegionEs}, Estados Unidos, donde se
					guardan los datos de tu cuenta y tus espacios cifrados.
				</li>
				<li>
					{legal.emailProvider} entrega nuestros enlaces de acceso y correos de
					cuenta, por lo que recibe tu dirección y esos mensajes.
				</li>
				<li>
					Nuestro proveedor de correo entrega los mensajes que nos envías.
				</li>
			</ul>
		</li>
		<li>
			{processor}, que vende los planes de sincronización como vendedor oficial
			y trata tus datos de pago como responsable independiente;
		</li>
		<li>las autoridades, cuando lo exija la ley;</li>
		<li>
			un comprador o sucesor, si Noura se vende o se fusiona, con las mismas
			protecciones descritas aquí.
		</li>
	</ul>
	<p>
		Los miembros de un espacio compartido pueden ver que formas parte de él y tu
		rol. Nunca vendemos ni alquilamos información personal.
	</p>

	<h2 id="location">Dónde guardamos los datos</h2>
	<p>
		Nuestra empresa está en Québec, pero la mayoría de los proveedores de arriba
		almacenan o procesan datos fuera de Québec. Tus datos pueden transferirse
		fuera de Québec y de Canadá:
	</p>
	<table>
		<thead>
			<tr><th>Proveedor</th><th>Qué procesa</th><th>Dónde</th></tr>
		</thead>
		<tbody>
			<tr>
				<td>{legal.websiteHost}</td>
				<td>
					El sitio, el tráfico hacia el servidor de sincronización y los
					respaldos cifrados en Cloudflare R2
				</td>
				<td>Empresa estadounidense, servidores en todo el mundo</td>
			</tr>
			<tr>
				<td>{legal.analyticsProvider}</td>
				<td>Conteos de páginas vistas y clics de descarga sin cookies</td>
				<td>{legal.analyticsRegionEs}</td>
			</tr>
			<tr>
				<td>{legal.syncHost}</td>
				<td>
					Los servidores de sincronización, con los datos de tu cuenta y tus
					espacios cifrados
				</td>
				<td>Estados Unidos ({legal.syncRegionEs})</td>
			</tr>
			<tr>
				<td>{legal.emailProvider}</td>
				<td>Correos de acceso y de cuenta</td>
				<td>Estados Unidos</td>
			</tr>
			<tr>
				<td>{processor}</td>
				<td>Pagos, impuestos y facturas de los planes</td>
				<td>Estados Unidos</td>
			</tr>
			<tr>
				<td>GitHub</td>
				<td>
					Código, versiones publicadas, plugins de Noura, manifiesto de herramientas, descargas de
					Python, uv y <code>componentize-qjs</code>, y actualizaciones. Recibe
					tu dirección IP desde tu dispositivo.
				</td>
				<td>Estados Unidos</td>
			</tr>
			<tr>
				<td>Google, Hugging Face, Node.js y models.dev</td>
				<td>
					Descargas de Chrome for Testing, modelos de voz, Node y la lista de
					modelos de IA. Reciben tu
					dirección IP desde tu dispositivo.
				</td>
				<td>Estados Unidos y otros países</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.websiteHost}, {legal.analyticsProvider}, {legal.syncHost},
		{legal.emailProvider} y {processor} tratan tus datos bajo un acuerdo escrito
		de tratamiento de datos que los limita a prestarnos su servicio, exige
		medidas de seguridad y les obliga a notificarnos cualquier incidente. No
		tenemos ese tipo de acuerdo con GitHub, Google, Hugging Face, Node.js ni models.dev, que
		no actúan en nuestro nombre: reciben tu dirección IP cuando descargas Noura,
		una actualización, un plugin de Noura, una herramienta, un modelo de voz o
		la lista de modelos de IA, y la tratan según su
		propia política de privacidad. {processor} también aplica su propia
		<a href={legal.paymentProcessorPrivacyUrl}>política de privacidad</a> como
		vendedor de tu plan. Puedes consultar el
		<a href={legal.syncHostDpaUrl}>acuerdo de tratamiento de datos</a> y la
		<a href={legal.syncHostPrivacyUrl}>política de privacidad</a> de
		{legal.syncHost} (en inglés).
	</p>
	<p>
		Para personas en la Unión Europea y el Reino Unido, nos apoyamos en
		decisiones de adecuación cuando existen (como para Canadá y empresas
		estadounidenses certificadas bajo el Marco de Privacidad de Datos UE–EE.
		UU.) y, en caso contrario, en las cláusulas contractuales tipo de la
		Comisión Europea incluidas en los acuerdos de nuestros proveedores.
	</p>

	<h2 id="retention">Cuánto tiempo conservamos los datos</h2>
	<ul>
		<li>Registros del servidor web: 30 días</li>
		<li>
			Eventos de páginas vistas y clics de descarga en
			{legal.analyticsProvider}: hasta 7 años, el
			periodo de retención aplicable actualmente a nuestro proyecto.
			{legal.analyticsProvider} borra los eventos vencidos en una limpieza
			mensual, por lo que pueden durar hasta unos dos meses adicionales, y sus
			respaldos expiran en unas dos semanas.
		</li>
		<li>Registros del servidor de sincronización: hasta 14 días</li>
		<li>
			Enlaces y códigos de acceso: hasta 10 minutos; contadores de solicitudes:
			los conteos por minuto se borran al minuto siguiente y los de
			transferencia diaria se reinician cada día UTC
		</li>
		<li>Concesiones de ejecución: 24 horas después de que finalicen</li>
		<li>
			Invitaciones y enlaces compartidos: las invitaciones vencen en 7 días; los
			enlaces compartidos vencen entre 1 y 30 días o se revocan, y borramos la
			instantánea en ese momento
		</li>
		<li>
			Tu cuenta de sincronización y dispositivos: mientras la cuenta esté
			abierta. Puedes quitar dispositivos o eliminar toda tu cuenta de
			sincronización desde Settings &gt; Account, o escribirnos para
			solicitarlo. Si un espacio compartido que pertenece a otra persona aún
			menciona tu cuenta en su historial firmado de miembros, conservamos solo
			los registros de claves criptográficas necesarios para verificar ese
			historial.
		</li>
		<li>
			Datos cifrados de los espacios: hasta que borres una copia sincronizada en
			Settings &gt; Sync, elimines tu cuenta en Settings &gt; Account (o nos
			pidas cerrarla) o un espacio se cierre según las condiciones del plan.
			También puedes desactivar la sincronización de una carpeta y salir de un
			espacio desde la aplicación.
		</li>
		<li>
			Respaldos cifrados: hasta 30 días, luego vencen; no tenemos previsto
			restaurar una copia borrada desde respaldos salvo en una recuperación ante
			desastres
		</li>
		<li>
			Cuentas Gratis inactivas: si una cuenta Gratis y todas las personas en los
			espacios que posee pasan 10 meses sin usar la sincronización, enviamos un
			primer aviso por correo y un segundo a los 11 meses. A los 13 meses
			cerramos esos espacios y borramos sus datos sincronizados, al menos 60 días
			después del primer aviso. Abrir Noura o iniciar sesión en sync.noura.app
			antes de esa fecha reactiva la cuenta y cancela el borrado, y pasar a un
			plan de pago también los conserva. Los archivos en tus dispositivos no se
			ven afectados.
		</li>
		<li>
			Registros de plan y facturación: mientras tengas cuenta y durante el
			tiempo que exijan las leyes fiscales y contables
		</li>
		<li>Registros de consentimiento para planes de pago: 3 años</li>
		<li>ID de eventos de facturación de nuestro procesador: 100 días</li>
		<li>Correos que nos envías: el tiempo necesario para responderte</li>
	</ul>
	<p>
		Cuando dejamos de necesitar datos para estos fines, los destruimos o los
		anonimizamos.
	</p>

	<h2 id="governance">Cómo gestionamos los datos personales</h2>
	<ul>
		<li>
			{legal.privacyOfficerEs} supervisa la protección de datos en
			{legal.entity} y aprueba nuestras prácticas.
		</li>
		<li>
			Solo damos acceso a los sistemas con datos personales a quienes operan el
			servicio cuando su trabajo lo requiere.
		</li>
		<li>
			Conservamos y eliminamos los datos según el calendario anterior y llevamos
			un registro de incidentes de privacidad.
		</li>
		<li>
			Si tienes una queja sobre cómo tratamos tus datos, escribe a
			<a href={`mailto:${email}`}>{email}</a>. La persona responsable revisa tu
			queja y te responde en un plazo de 30 días. Si no quedas conforme, puedes
			acudir a una autoridad de control, como explica la siguiente sección.
		</li>
	</ul>

	<h2 id="security">Cómo los protegemos</h2>
	<p>
		Tus dispositivos cifran el espacio de trabajo de extremo a extremo, así que
		una intrusión en nuestros servidores no expone su contenido. Inicias sesión
		con una llave de acceso (passkey) o un enlace por correo, por lo que no
		guardamos contraseñas. Limitamos el acceso del equipo a los sistemas con
		datos personales y nuestros servicios usan conexiones cifradas. Si un
		incidente de privacidad supone un riesgo de daño grave, te avisamos a ti y a
		las autoridades competentes según exige la ley.
	</p>

	<h2 id="rights">Tus derechos</h2>
	<p>
		La ley de privacidad del sector privado de Québec (modificada por la Ley
		25), la ley federal canadiense PIPEDA y, si vives en la Unión Europea o el
		Reino Unido, el RGPD te otorgan derechos sobre tus datos personales. Puedes
		pedirnos:
	</p>
	<ul>
		<li>saber qué datos personales tenemos sobre ti y recibir una copia;</li>
		<li>corregir datos inexactos;</li>
		<li>
			borrar tus datos, borrar una copia sincronizada desde Settings &gt; Sync o
			eliminar tu cuenta de sincronización en Settings &gt; Account;
		</li>
		<li>recibir tus datos en un formato estructurado y de uso común;</li>
		<li>
			dejar de difundir un dato sobre ti o desindexar un enlace, cuando la ley
			lo prevea;
		</li>
		<li>
			detener un uso concreto o retirar un consentimiento previo. En la Unión
			Europea y el Reino Unido también puedes oponerte al tratamiento basado en
			nuestro interés legítimo y pedir la limitación del tratamiento.
		</li>
	</ul>
	<p>
		Como no podemos leer los datos cifrados de tus espacios de trabajo, la copia
		que te entregamos permanece cifrada. Tus dispositivos tienen los archivos
		legibles. No tomamos decisiones sobre ti basadas únicamente en tratamiento
		automatizado.
	</p>
	<p>
		Puedes borrar una copia sincronizada en Settings &gt; Sync o eliminar toda
		tu cuenta de sincronización en Settings &gt; Account en cualquier momento.
		Para cualquier otra solicitud, escribe a
		<a href={`mailto:${email}`}>{email}</a>. Respondemos en un plazo de 30 días.
		También puedes presentar una reclamación ante una autoridad de protección de
		datos, como la Commission d’accès à l’information du Québec, el Comisionado
		de Privacidad de Canadá o la autoridad de tu país en la Unión Europea o el
		Reino Unido.
	</p>

	<h2 id="children">Menores</h2>
	<p>
		Noura no está dirigido a menores de 16 años y no recopilamos sus datos
		personales a sabiendas. Si crees que un menor nos proporcionó datos,
		escríbenos y los eliminaremos.
	</p>

	<h2 id="changes">Cambios en esta política</h2>
	<p>
		Publicamos las actualizaciones en esta página y cambiamos la fecha de
		vigencia en la parte superior. Si un cambio afecta cómo tratamos tu cuenta
		de sincronización, también te escribiremos.
	</p>

	<h2 id="contact">Contacto</h2>
	<p>
		{legal.entity}, {addressEs}. Correo:
		<a href={`mailto:${email}`}>{email}</a>.
	</p>
</LegalPage>

<style>
	code {
		font-size: 14px;
	}
</style>
