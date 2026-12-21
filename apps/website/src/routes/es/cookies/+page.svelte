<script lang="ts">
	import { resolve } from '$app/paths';
	import LegalPage from '$lib/components/LegalPage.svelte';
	import { siteConfig } from '$lib/site-config';

	const legal = siteConfig.legal;
</script>

<LegalPage
	locale="es"
	title="Política de cookies"
	description="Cómo noura.app evita las cookies y el almacenamiento del navegador, cuenta las visitas y los clics de descarga sin cookies y cómo gestionar las cookies en tu navegador."
	path="es/cookies/"
>
	<p class="note">
		noura.app no usa cookies. Cuenta las páginas vistas y los clics en botones
		de descarga sin cookies y no guarda ningún identificador de analítica en tu
		navegador.
	</p>

	<h2>Qué son las cookies</h2>
	<p>
		Las cookies son pequeños archivos que un sitio web guarda en tu navegador.
		Otras herramientas, como el almacenamiento local, guardan información en tu
		dispositivo de forma parecida. Esta política cubre ambos casos.
	</p>

	<h2>En noura.app</h2>
	<p>
		El sitio no instala cookies ni utiliza almacenamiento local. SvelteKit, el
		framework que genera el sitio, guarda la posición de desplazamiento y el
		estado de la página en el almacenamiento de sesión de la pestaña actual, y
		el navegador lo borra al cerrarla. Contamos las páginas vistas y los clics
		en botones de descarga con {legal.analyticsProvider} en modo sin cookies,
		que no guarda cookies, no crea perfiles de persona ni conserva
		identificadores en tu navegador. La
		<a href={resolve('/es/privacy/')}>política de privacidad</a> describe qué
		datos recibe {legal.analyticsProvider}.
	</p>

	<h2>En sync.noura.app</h2>
	<p>
		Las páginas de cuenta en sync.noura.app usan cookies esenciales para que el
		servicio funcione: <code>noura_session</code> mantiene tu sesión iniciada,
		<code>noura_lang</code> recuerda el idioma que elegiste y
		<code>noura_upgrade</code> conserva el plan seleccionado hasta el pago
		durante un máximo de 30 minutos. Todas usan SameSite, las cookies de sesión y
		de plan son HttpOnly y la de sesión es Secure sobre HTTPS. Allí no usamos
		cookies de analítica ni de publicidad. El visor de enlaces compartidos en
		<code>/s/…</code> guarda en el almacenamiento local de tu navegador la
		versión más alta de una nota compartida que ha mostrado, bajo una clave
		derivada del hash del token del enlace, para avisarte si una visita
		posterior muestra una versión anterior.
	</p>

	<h2>Otros sitios</h2>
	<p>
		Los enlaces a GitHub y a otros sitios llevan a servicios con sus propias
		políticas de cookies. GitHub puede guardar cookies cuando descargas Noura o
		visitas nuestro repositorio.
	</p>

	<h2>Tus opciones</h2>
	<p>
		Puedes bloquear o borrar cookies desde los ajustes de tu navegador. El sitio
		y su conteo de visitas no dependen de ellas, así que siguen funcionando si
		las bloqueas. Para desactivar el conteo de visitas durante una sesión del
		navegador, añade <code>?noph</code> a cualquier dirección de noura.app o
		bloquea <code>us.i.posthog.com</code> en tu navegador. Las páginas de cuenta
		de sincronización necesitan sus cookies para iniciar sesión y pagar; si las
		bloqueas, dejan de funcionar.
	</p>

	<h2>Preguntas</h2>
	<p>
		Escríbenos a <a href={`mailto:${legal.contactEmail}`}
			>{legal.contactEmail}</a
		>. La <a href={resolve('/es/privacy/')}>política de privacidad</a> explica
		cómo tratamos la información personal.
	</p>
</LegalPage>

<style>
	code {
		font-size: 14px;
	}
</style>
