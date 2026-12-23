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
	title="Términos y condiciones"
	description="Las reglas de uso del sitio web de Noura, la aplicación de escritorio y la sincronización de Noura, incluidos suscripciones, cancelación y reembolsos."
	path="es/terms/"
>
	<p class="note">
		La aplicación Noura es gratuita, de código abierto y está en fase alfa.
		Mantén copias de seguridad de tus archivos. La sincronización es opcional.
		Los planes de pago se renuevan hasta que los canceles, y puedes pedir un
		reembolso completo dentro de los 14 días posteriores a cualquier cargo.
	</p>

	<h2 id="agreement">1. Acuerdo</h2>
	<p>
		Estos términos forman un acuerdo entre tú y {legal.entity} («Noura»,
		«nosotros»). Cubren el sitio noura.app, la aplicación de escritorio Noura
		para macOS, Windows y Linux que descargas desde nuestros canales y la
		sincronización de Noura, el servicio alojado en sync.noura.app. Al usar
		cualquiera de ellos aceptas estos términos. Si no los aceptas, no los uses.
	</p>
	<p>
		Estos términos existen en <a href={resolve('/terms/')}>inglés</a>,
		<a href={resolve('/fr/terms/')}>francés</a> y español. Si vives en Québec,
		te ofrecemos primero la versión francesa y tú decides si te vincula la
		versión inglesa. Si las versiones difieren, se aplica la que te resulte más
		favorable.
	</p>

	<h2 id="merchant">2. Quiénes somos</h2>
	<p>
		{legal.entity}, {addressEs}.
		{#if legal.phone}Teléfono: {legal.phone}.{/if}
		Escribe a <a href={`mailto:${email}`}>{email}</a> para soporte, facturación,
		reembolsos, quejas y cualquier otra consulta sobre estos términos.
	</p>

	<h2 id="license">3. Licencia del software</h2>
	<p>
		El código fuente de Noura, incluido el servidor de sincronización, se ofrece
		bajo la
		<a href={`${siteConfig.githubUrl}/blob/main/LICENSE`}>licencia MIT</a>. Esa
		licencia rige cómo puedes usar, copiar, modificar y compartir el código.
		Estos términos no limitan los derechos que te otorga; añaden reglas para el
		sitio web, las versiones que publicamos y el servicio de sincronización que
		operamos.
	</p>

	<h2 id="alpha">4. Software en fase alfa</h2>
	<p>
		Noura sigue en desarrollo. Algunas funciones pueden cambiar, fallar o
		desaparecer, y los errores pueden afectar tus archivos. Eso incluye las
		funciones de IA, los Orbs, los complementos y las herramientas que ejecutan
		comandos o usan un navegador. Haz tus propias copias de seguridad. La
		aplicación guarda tu espacio de trabajo como archivos comunes, así que sirve
		cualquier herramienta de respaldo habitual.
	</p>

	<h2 id="updates">5. Actualizaciones</h2>
	<p>
		La aplicación de escritorio busca nuevas versiones y las descarga en segundo
		plano. Solo instala una actualización cuando eliges reiniciar. Firmamos cada
		actualización y la aplicación rechaza cualquiera sin firma válida. Los
		paquetes Linux <code>.deb</code>, <code>.rpm</code> y Arch no se actualizan
		solos. El gestor de paquetes de tu sistema instala las nuevas versiones si
		tiene nuestro repositorio. Si no, instálalas desde el sitio web. Las
		actualizaciones pueden cambiar funciones y
		comportamientos, y estos términos cubren la aplicación actualizada.
	</p>

	<h2 id="content">6. Tu contenido</h2>
	<p>
		Todo lo que creas en Noura te pertenece: notas, tareas, proyectos, chats,
		planes, archivos de Orbs y registros de ejecución. No reclamamos derechos
		sobre ese contenido. Al activar la sincronización, tus dispositivos cifran
		el espacio de trabajo antes de subirlo y la única copia que guardamos es esa
		copia cifrada, que no podemos leer. Eres responsable del contenido de tu
		espacio, de los Orbs que creas o activas, de las acciones que apruebas o les
		permites ejecutar, de las personas que invitas y de lo que decides enviar a
		proveedores de IA, sitios web u otras herramientas. Si creas un enlace
		compartido, cualquiera con ese enlace puede leer la instantánea de la nota
		hasta que venza o se revoque; tú eres responsable de con quién lo compartes.
	</p>

	<h2 id="ai-orbs">7. Funciones de IA y Orbs</h2>
	<p>
		Las funciones de IA de Noura se conectan al proveedor de IA que elijas. La
		IA puede leer archivos, editar tu espacio de trabajo, buscar en la web,
		abrir páginas, ejecutar comandos y llamar a herramientas mediante Orbs y
		complementos. Las respuestas y acciones de la IA pueden ser incorrectas,
		incompletas o dañinas, y ninguna IA está libre de errores. Revisa las
		respuestas, aprobaciones y cambios antes de confiar en ellos. Eres
		responsable de las instrucciones que envías, las aprobaciones que das y el
		uso que haces de las respuestas y acciones de la IA y de los Orbs.
	</p>
	<p>
		Tú eliges tu proveedor junto con su cuenta, clave o plan, y pagas sus
		tarifas. Las condiciones y la política de privacidad del proveedor se
		aplican a tu uso. Noura envía al proveedor el contenido descrito en la
		política de privacidad, como tus mensajes, archivos <code>AGENTS.md</code>,
		Agent Skills activadas, instrucciones y memoria de un Orb, planes y los
		archivos o contenidos web que lea cada ejecución.
	</p>
	<p>
		Un Orb corre en tu dispositivo mientras Noura está abierto y puede activarse
		por horario o tras un evento. Tú defines qué puede hacer mediante su
		archivo, carpetas, hosts, herramientas, disparadores y permisos firmados. En
		modo Auto, las lecturas y cambios reversibles se ejecutan dentro de ese
		alcance, y Noura pregunta antes de acciones importantes como borrar
		archivos, salir del alcance, contactar un host o sitio nuevo o gastar
		dinero. El modo Ask también pregunta antes de cambios reversibles. El acceso
		completo (Full access) ejecuta herramientas y comandos sin preguntar, salvo
		pagos o compras; sus comandos corren con tu usuario y permisos, fuera del
		entorno aislado y de la carpeta de trabajo, pueden acceder a la red
		directamente y no los cubre Undo run. En un equipo donde Noura no pueda
		aislar comandos, cada comando pide aprobación en todos los modos salvo Full
		access. Revisa cada solicitud y rechaza lo que no entiendas o no quieras.
	</p>
	<p>
		Por defecto los comandos corren dentro de un entorno aislado del sistema
		operativo y solo llegan a la red a través del proxy de Noura. Herramientas
		descargadas como Chrome for Testing, Python, uv y Node son software de
		terceros regido por sus propias licencias. El navegador de un Orb es un
		perfil independiente de Chrome for Testing en tu dispositivo con sus propias
		cookies y datos de sitios. Noura oculta a la IA los campos de contraseña,
		tarjeta y códigos de un solo uso y pausa la ejecución para que inicies
		sesión o pagues tú, pero sigues siendo responsable de lo que hace el
		navegador y de cumplir las condiciones de los sitios que visitas. El acceso
		automatizado, la extracción de datos, la mensajería, las compras y las
		acciones en cuentas pueden estar restringidos por la ley o por los términos
		de cada sitio.
	</p>
	<p>
		La búsqueda web y la lectura de páginas usan la búsqueda de tu proveedor o
		servicios sin clave como Exa, Parallel y Tavily, y acceden a sitios de
		terceros. No controlamos esos servicios ni esos sitios y no garantizamos que
		los resultados, el contenido o los enlaces sean exactos, completos o
		seguros. Se aplican sus propios términos y políticas de privacidad.
	</p>
	<p>
		Si conectas un asistente externo de IA mediante el Model Context Protocol
		(MCP) o llamas a herramientas externas desde un complemento, ese servicio
		puede leer y modificar tu espacio en tu dispositivo. Noura no te pide
		confirmación antes de cada acción MCP; conecta únicamente asistentes y
		herramientas en los que confíes y revisa sus condiciones y políticas de
		privacidad.
	</p>
	<p>
		Cada ejecución tiene límites de respuestas, tiempo de trabajo, tokens y
		llamadas rechazadas, y se detiene cuando alcanza alguno o te hace una
		pregunta. Cuando una conversación supera la ventana de contexto del modelo,
		Noura resume los mensajes antiguos y envía ese resumen al proveedor; los
		originales permanecen en tus archivos de chat. Undo run revierte los cambios
		de archivo registrados por una ejecución, salvo que hayas editado el archivo
		después, y no cubre comandos ejecutados con acceso completo.
	</p>
	<p>
		Si usas dictado o transcripción, Noura graba tu micrófono, y la
		transcripción puede grabar el audio del sistema y transcribir la voz en tu
		dispositivo. Al resumir una reunión, se envía la transcripción y tus notas
		al proveedor de IA que elegiste. Eres responsable de contar con permiso
		para grabar a las personas y conversaciones que registres.
	</p>

	<h2 id="accounts">8. Tu cuenta de sincronización</h2>
	<p>
		La aplicación no requiere cuenta. La sincronización sí. Inicias sesión con
		un correo electrónico y una llave de acceso (passkey) o enlaces enviados por
		correo. Cada cuenta es para una sola persona. Protege tu correo, tus
		dispositivos y tu kit de recuperación: quien los controle puede acceder a tu
		cuenta o a tus datos.
	</p>
	<p>
		Tus dispositivos y cualquier kit de recuperación que exportes guardan las
		claves de tus datos sincronizados. Las llaves de acceso que usas en las
		páginas de cuenta permanecen en tu dispositivo o autenticador; nosotros
		guardamos sus claves públicas. Si exportas un kit de recuperación, guarda el
		archivo y su secreto por separado: quien tenga ambos puede descifrar tus
		datos sincronizados y recuperar un dispositivo en tu cuenta. Si pierdes
		todos tus dispositivos y tu kit de recuperación, no podemos descifrar tus
		datos sincronizados por ti. Tus archivos permanecen en cualquier equipo
		que aún los tenga.
	</p>
	<p>
		Puedes borrar la copia sincronizada de un espacio en Settings &gt; Sync con
		<strong>Delete synced copy</strong>. Esto quita el espacio de nuestros
		servidores y detiene su sincronización en todos los dispositivos; los
		archivos locales permanecen intactos. La copia activa deja de ser accesible
		de inmediato y el mantenimiento recoge los objetos cifrados poco después,
		normalmente en unos minutos; corre cada 60 segundos. Conservamos un
		identificador aleatorio opaco del espacio cerrado para impedir su
		reutilización; deja de estar vinculado a tu cuenta tras el cierre. Pueden
		quedar copias en los respaldos cifrados hasta 30 días. No tenemos previsto
		restaurar una copia borrada desde respaldos salvo en una recuperación ante
		desastres.
	</p>
	<p>
		Puedes eliminar toda tu cuenta de sincronización desde Settings &gt; Account
		con <strong>Delete account</strong>, o escribir a
		<a href={`mailto:${email}`}>{email}</a> si no puedes abrir la aplicación. Al
		eliminar tu cuenta se cancela cualquier suscripción de pago activa antes de
		borrar de nuestros servidores tus datos de cuenta y los espacios que posees,
		sin tocar tus archivos locales. Las páginas de cuenta en sync.noura.app usan
		una cookie de sesión esencial; cierra sesión cuando termines en un equipo
		compartido.
	</p>

	<h2 id="subscriptions">9. Planes de sincronización y suscripciones</h2>
	<p>
		La sincronización mantiene tus espacios actualizados entre dispositivos a
		través de nuestros servidores con cifrado de extremo a extremo y te permite
		compartir un espacio con las personas que invites. Incluye un plan Gratis y
		planes de pago. La <a href={resolve('/es/pricing/')}>página de precios</a>
		muestra el costo de cada plan, sus periodos de facturación y los límites de
		espacios, almacenamiento, tamaño de archivo y miembros.
	</p>
	<ul>
		<li>
			<strong>Precios e impuestos.</strong> Los precios están en dólares
			estadounidenses por persona. Los impuestos sobre las ventas o el IVA se
			añaden al pagar cuando correspondan, y ves el total antes de confirmar. No
			hay otros cargos.
		</li>
		<li>
			<strong>Periodos de facturación.</strong> Los planes de pago se cobran por
			adelantado cada mes o cada año. Cobramos al iniciar la suscripción y la
			sincronización se activa de inmediato. Después cobramos al inicio de cada
			nuevo periodo.
		</li>
		<li>
			<strong>Renovación automática.</strong> Un plan mensual se renueva cada
			mes y uno anual cada año al precio vigente, hasta que lo canceles. Al
			suscribirte autorizas el cobro de cada renovación. Si vives en Québec, un
			plan anual continúa tras el primer año por tiempo indefinido: seguimos
			facturando un año por adelantado y puedes cancelarlo en cualquier momento
			con reembolso de la parte no utilizada.
		</li>
		<li>
			<strong>Recordatorios de renovación.</strong> Antes de renovar un plan
			anual te escribimos dos veces: entre 90 y 60 días antes, y entre 45 y 15
			días antes. Cada aviso indica la fecha, el importe y cómo cancelar.
		</li>
		<li>
			<strong>Cambios de plan.</strong> Puedes mejorar tu plan o cambiar el
			periodo de facturación desde tu cuenta. Ves el importe antes de confirmar.
		</li>
	</ul>

	<h2 id="seller">10. Quién vende la suscripción</h2>
	<p>
		{processor} procesa los pedidos como vendedor oficial (<em>merchant of
		record</em>). Por tanto, {processor} te vende la suscripción, cobra el pago,
		recauda impuestos o IVA y emite facturas y recibos. Nosotros prestamos el
		servicio de sincronización y seguimos siendo responsables de él.
	</p>
	<p>
		Cuando compras un plan también se aplican las
		<a href={legal.paymentProcessorTermsUrl}>condiciones de compra</a> de
		{processor} (en inglés). Si hay conflicto con estos términos respecto al
		servicio de sincronización, prevalecen estos términos. Ninguno de los dos
		limita los derechos que te conceda la ley de protección al consumidor. En
		particular, si eres consumidor en Québec, ninguna cláusula de estos
		términos ni de {processor} puede obligarte a acudir a arbitraje, impedirte
		demandar ante tribunales o impedirte iniciar o participar en una demanda
		colectiva.
	</p>

	<h2 id="changes">11. Cambios en precios y condiciones</h2>
	<p>Podemos cambiar cuatro elementos de un plan de pago:</p>
	<ul>
		<li>su precio;</li>
		<li>sus límites de espacios, almacenamiento, tamaño de archivo y miembros;</li>
		<li>las funciones del servicio de sincronización;</li>
		<li>las demás cláusulas de estos términos.</li>
	</ul>
	<p>
		Si un cambio sube lo que pagas o reduce lo que ofrecemos, te avisamos por
		correo al menos 30 días antes de que entre en vigor y te enviamos un
		recordatorio entre 30 y 7 días antes. El aviso incluye la nueva cláusula (o
		la versión anterior junto a la nueva), la fecha de entrada en vigor y tu
		derecho a rechazar el cambio. Un nuevo precio empieza en tu primera
		renovación posterior a esa fecha.
	</p>
	<p>
		Cuando anunciamos un cambio de precio, cualquier suscriptor de ese plan
		puede finalizarlo ese mismo día con el botón <strong>End today</strong> en
		la página de cancelación de su cuenta, desde el anuncio hasta 30 días
		después de que entre en vigor. Reembolsamos la parte no utilizada del
		periodo pagado sin costo ni penalización.
	</p>
	<p>
		Para cualquier otro cambio que reduzca lo que ofrecemos, tienes el mismo
		derecho durante el mismo plazo escribiendo a
		<a href={`mailto:${email}`}>{email}</a>: finalizamos tu plan ese día y te
		reembolsamos la parte no utilizada sin costo ni penalización. El resto de
		cambios se publica en esta página con una nueva fecha de vigencia.
	</p>

	<h2 id="cancellation">12. Cancelación</h2>
	<p>
		Puedes cancelar un plan de pago en cualquier momento con el botón
		<strong>Cancel plan</strong> en tu cuenta de sync.noura.app o escribiendo a
		<a href={`mailto:${email}`}>{email}</a>. Confirmamos cada cancelación por
		correo.
	</p>
	<p>
		Salvo que vivas en Québec, el plan sigue activo hasta el final del periodo
		pagado. Después tu cuenta pasa al plan Gratis y no volvemos a cobrarte.
	</p>
	<p>
		Si vives en Québec, la página de cancelación ofrece dos opciones:
		<strong>End today</strong> o <strong>End on</strong> el último día del
		periodo pagado. Si eliges terminarlo hoy, te reembolsamos la parte no
		utilizada sin tarifa de cancelación. La suscripción termina ese día y tu
		cuenta pasa al plan Gratis. Si cancelas por correo, dinos qué prefieres.
	</p>

	<h2 id="refunds">13. Reembolsos</h2>
	<p>
		Puedes pedir el reembolso completo de cualquier cargo (el primero o una
		renovación) dentro de los 14 días siguientes. Usa el botón
		<strong>Refund last payment</strong> en tu cuenta de sync.noura.app o
		escribe a <a href={`mailto:${email}`}>{email}</a> desde el correo de tu
		cuenta. No hace falta dar ningún motivo.
	</p>
	<p>
		Si eres consumidor en la Unión Europea o el Reino Unido y compraste tu plan
		hace menos de 14 días, tu cuenta muestra en su lugar el botón
		<strong>Withdraw from contract here</strong>. Ofrece el mismo reembolso
		completo, como explica la sección 14.
	</p>
	<ul>
		<li>
			Enviamos cada reembolso en un plazo de 15 días desde tu solicitud, a
			través de {processor}, al mismo medio de pago que usaste, incluidos los
			impuestos cobrados. Tu banco puede tardar unos días más en reflejarlo.
		</li>
		<li>
			Todo reembolso pone fin a tu suscripción, ya sea por esta sección, por una
			cancelación en Québec (sección 12) o por un desistimiento en la UE o el
			Reino Unido (sección 14). El periodo pagado termina, no volvemos a
			cobrarte y tu cuenta pasa al plan Gratis. Si en ese momento tienes más
			espacios sincronizados de los que permite el plan Gratis, la sección 15
			explica qué ocurre con los demás.
		</li>
		<li>
			Pasados 14 días siempre puedes cancelar para que no se renueve. Si vives
			en Québec, también puedes terminar el plan hoy y recibir el reembolso de
			la parte no utilizada, según la sección 12.
		</li>
		<li>
			Si terminamos tu plan de pago por un motivo distinto a un incumplimiento
			de estos términos, o si rechazas un cambio conforme a la sección 11, te
			reembolsamos la parte no utilizada del periodo pagado.
		</li>
		<li>
			Si disputas un cargo ante tu banco, esa disputa decide ese cargo.
		</li>
	</ul>
	<p>
		Esta política no limita ningún reembolso que te reconozca la ley, por
		ejemplo si no prestamos el servicio.
	</p>

	<h2 id="withdrawal">
		14. Derecho de desistimiento en la Unión Europea y el Reino Unido
	</h2>
	<p>
		Si eres consumidor en la Unión Europea o el Reino Unido, puedes desistir de
		un plan de pago en los 14 días siguientes a la compra, sin dar ningún
		motivo.
	</p>
	<p>
		Para desistir, usa el botón <strong>Withdraw from contract here</strong> en
		tu cuenta de sync.noura.app y luego <strong>Confirm withdrawal</strong>, o
		envíanos una declaración clara por correo electrónico a
		<a href={`mailto:${email}`}>{email}</a> o por correo postal a
		{legal.entity}, {addressEs}. Puedes usar el modelo de formulario de abajo,
		pero no es obligatorio. Cumples el plazo si envías tu declaración antes de
		que terminen los 14 días.
	</p>
	<p>
		Si desistes, te reembolsamos todo lo que pagaste por el plan, impuestos
		incluidos, en un plazo de 14 días tras recibir tu declaración y en el mismo
		medio de pago. No cobramos ninguna tarifa. Tu suscripción termina y tu
		cuenta pasa al plan Gratis.
	</p>
	<p>
		La sincronización empieza en cuanto pagas. Antes de cobrar, el pago te pide
		confirmar:
	</p>
	<blockquote>
		«Pido a Noura que inicie mi suscripción de sincronización de inmediato,
		durante el plazo de desistimiento de 14 días. Entiendo que si desisto dentro
		de los 14 días recibiré un reembolso completo.»
	</blockquote>
	<p>
		Como reembolsamos el importe completo, no pagas nada por los días que usaste
		el servicio antes de desistir.
	</p>
	<div class="form-box">
		<p><strong>Modelo de formulario de desistimiento</strong></p>
		<p>
			(Completa y envía este formulario solo si deseas desistir del contrato.)
		</p>
		<p>A la atención de {legal.entity}, {addressEs}, {email}:</p>
		<p>
			Por la presente le notifico/notificamos que desisto/desistimos de mi/nuestro
			contrato de prestación del siguiente servicio: Noura sync, plan ______.
		</p>
		<p>Pedido el ______</p>
		<p>Nombre del consumidor o consumidores ______</p>
		<p>Domicilio del consumidor o consumidores ______</p>
		<p>
			Firma del consumidor o consumidores (solo si se presenta en papel) ______
		</p>
		<p>Fecha ______</p>
	</div>

	<h2 id="limits">15. Almacenamiento y límites</h2>
	<p>
		Cada plan fija límites de espacios sincronizados, almacenamiento, tamaño de
		archivo y miembros, tal como indica la página de precios. El almacenamiento
		cuenta para el propietario del espacio e incluye su historial de versiones.
		Unirse al espacio de otra persona es gratis y no consume tu espacio. Puedes
		usar la sincronización en todos los dispositivos que quieras.
	</p>
	<p>
		Si superas el almacenamiento incluido en tu plan, incluso después de bajar a
		un plan menor, la sincronización pausa los cambios nuevos hasta que liberes
		espacio o subas de plan. Tus archivos siguen en tu equipo y puedes seguir
		trabajando en ellos.
	</p>
	<p id="over-plan">
		Si tu plan cambia y posees más espacios sincronizados de los permitidos (por
		ejemplo, cuando termina un plan de pago y pasas a Gratis), eliges qué
		espacios siguen activos. Si no eliges, se quedan activos los más antiguos.
		Los demás pasan a solo lectura en nuestros servidores y nadie puede
		sincronizar nuevos cambios en ellos. Escribimos al propietario y a todos los
		miembros al inicio, y de nuevo a los 60 y 85 días. El día 90 cerramos esos
		espacios en nuestros servidores. Los miembros conservan sus carpetas locales
		y cualquiera puede volver a activar la sincronización de su carpeta. Para
		conservar esos espacios, sube de plan antes del día 90.
	</p>
	<p>
		Si una cuenta Gratis y todas las personas en los espacios que posee pasan 10
		meses sin usar la sincronización, enviamos un primer aviso por correo y un
		segundo a los 11 meses. A los 13 meses cerramos los espacios que posee la
		cuenta y borramos sus datos sincronizados, al menos 60 días después del
		primer aviso. Abrir Noura o iniciar sesión en sync.noura.app antes de esa
		fecha reactiva la cuenta y cancela el cierre; subir a un plan de pago
		también los conserva. Los archivos en tus dispositivos no se ven afectados.
	</p>

	<h2 id="acceptable-use">16. Uso justo y aceptable</h2>
	<p>
		La sincronización sirve para mantener tus espacios en tus dispositivos y
		compartirlos con quienes invites. Estas reglas también se aplican a los
		Orbs, los comandos y las acciones del navegador. Cuando uses el sitio, la
		aplicación, los Orbs o la sincronización, no debes:
	</p>
	<ul>
		<li>
			infringir la ley ni guardar o compartir contenido que vulnere derechos de
			terceros;
		</li>
		<li>
			usar un Orb para infringir las condiciones de un sitio, acceder a una
			cuenta o sistema sin permiso, o atacar, sobrecargar o sondear sistemas de
			terceros sin autorización;
		</li>
		<li>
			distribuir software malicioso ni usar la sincronización como alojamiento
			público de archivos o red de entrega de contenido;
		</li>
		<li>
			compartir una sola cuenta entre varias personas ni abrir varias cuentas
			Gratis para eludir los límites de un plan;
		</li>
		<li>
			atacar, sobrecargar o sondear nuestros sistemas sin permiso. Para informar
			una vulnerabilidad, sigue nuestra
			<a href={`${siteConfig.githubUrl}/blob/main/SECURITY.md`}
				>política de seguridad</a
			>
			(en inglés);
		</li>
		<li>eludir límites de tasa, cuotas o controles de acceso;</li>
		<li>
			revender la sincronización o su acceso sin nuestro permiso por escrito.
		</li>
	</ul>
	<p>
		Como no podemos leer tus datos cifrados, actuamos a partir de denuncias y de
		lo que ven nuestros servidores, como el volumen de solicitudes y el tamaño
		de los datos.
	</p>

	<h2 id="termination">17. Suspensión y cierre de una cuenta</h2>
	<p>
		Puedes dejar de usar Noura en cualquier momento. Puedes borrar una copia
		sincronizada desde Settings &gt; Sync, desactivar la sincronización de una
		carpeta, salir de un espacio, quitar dispositivos o eliminar toda tu cuenta
		de sincronización desde Settings &gt; Account (o escribir a
		<a href={`mailto:${email}`}>{email}</a> para pedirnos que la cerremos). Tus
		archivos permanecen en tus dispositivos y siguen siendo tuyos.
	</p>
	<p>
		Si cometes una infracción grave de la sección 16, o la incumples más de una
		vez, podemos suspender o cerrar tu cuenta de sincronización. Primero te
		indicaremos cuál fue el incumplimiento y te daremos un plazo razonable para
		corregirlo, salvo que la ley lo impida o esperar ponga en riesgo a otras
		personas o a nuestros sistemas. Si no estás de acuerdo, escríbenos y una
		persona revisará la decisión. Cerrar una cuenta detiene su sincronización y
		borra sus datos en nuestros servidores. No toca los archivos de tus
		dispositivos.
	</p>
	<p>
		Si no has incumplido estos términos y decidimos cerrar tu cuenta o terminar
		tu plan de pago, te avisamos por correo al menos 60 días antes y te
		reembolsamos la parte no utilizada de cualquier periodo pagado.
	</p>

	<h2 id="availability">18. Disponibilidad del servicio</h2>
	<p>
		Trabajamos para mantener la sincronización activa, aunque podemos detenerla
		durante ventanas cortas de mantenimiento. La aplicación sigue funcionando sin
		conexión mientras tanto. Si dejamos de ofrecer la sincronización alojada, te
		avisaremos por correo al menos 60 días antes y te reembolsaremos la parte no
		utilizada de cualquier periodo pagado. Como el servidor de sincronización es
		de código abierto, también puedes
		<a href={siteConfig.selfHostingUrl}>alojar el tuyo</a> (guía en inglés).
	</p>
	<p>
		Las funciones de IA y los Orbs también dependen de tu dispositivo, del
		proveedor de IA que elijas, de servicios de búsqueda de terceros y de sitios
		web que no controlamos. No garantizamos que estén disponibles, sean exactos
		ni funcionen sin interrupciones.
	</p>

	<h2 id="third-parties">19. Servicios de terceros</h2>
	<p>
		Noura puede conectarse a servicios que no controlamos. Eso incluye los
		proveedores de IA que elijas, servicios de búsqueda web como Exa, Parallel y
		Tavily, los sitios y páginas que tú o un Orb abran o lean, los asistentes
		de IA conectados por MCP, complementos y sus terceros, servidores de
		descarga como GitHub, Google, Hugging Face y Node.js, y {processor}, que
		gestiona los pagos de los planes de sincronización. Sus propios términos y
		políticas de privacidad se aplican a lo que hacen y a tu uso de esos
		servicios. Eres responsable de cumplirlos.
	</p>

	<h2 id="your-rights">20. Derechos que te reconoce la ley</h2>
	<p>
		Las leyes del lugar donde vives pueden otorgarte derechos irrenunciables,
		como una garantía legal de que el servicio coincide con su descripción. Nada
		en estos términos limita esos derechos. Las secciones 21 y 22 se aplican en
		la medida en que esas leyes lo permitan.
	</p>

	<h2 id="warranty">21. Ausencia de garantía</h2>
	<p class="qc-notice">
		Si eres consumidor en Québec, esta sección no se aplica a ti.
	</p>
	<p>
		En la medida permitida por la ley, ofrecemos Noura «tal cual» y «según
		disponibilidad», sin garantías de ningún tipo, incluidas las de idoneidad
		para un fin concreto y ausencia de infracción. No prometemos que Noura esté
		libre de errores ni siempre disponible.
	</p>

	<h2 id="liability">22. Limitación de responsabilidad</h2>
	<p class="qc-notice">
		Si eres consumidor en Québec, esta sección no se aplica a ti.
	</p>
	<p>
		En la medida permitida por la ley, Noura no responde por daños indirectos,
		incidentales, especiales ni consecuentes, ni por pérdida de datos o
		beneficios. Nuestra responsabilidad total por cualquier reclamación ligada al
		sitio, la aplicación o la sincronización se limita al mayor de estos dos
		importes: lo que nos pagaste en los 12 meses anteriores a la reclamación o
		50 dólares canadienses (CAD).
	</p>

	<h2 id="law">23. Ley aplicable y disputas</h2>
	<p>
		Las leyes de {legal.governingLawEs} rigen estos términos. Si eres
		consumidor, también conservas la protección de las leyes imperativas del
		lugar donde vives y puedes acudir a los tribunales locales.
	</p>

	<h2 id="contact">24. Contacto</h2>
	<p>
		{legal.entity}, {addressEs}.
		{#if legal.phone}Teléfono: {legal.phone}.{/if}
		Correo: <a href={`mailto:${email}`}>{email}</a>.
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
