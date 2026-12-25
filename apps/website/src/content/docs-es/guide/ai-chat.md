---
title: Chat de IA y proveedores
navLabel: Chat de IA y proveedores
description: Activa el plugin Chat, conecta más de 300 proveedores en la nube, ChatGPT Plus o Pro u Ollama, configura la búsqueda web y gestiona los modos de aprobación del chat.
tab: guide
group: IA y Orbs
order: 9
contentType: How-to
---

Los plugins **Chat** y **Orbs** añaden el chat del espacio de trabajo y los Orbs a Noura. Como todo tu segundo cerebro personal o espacio de empresa vive como Markdown simple en una sola carpeta, la IA trabaja en el formato que mejor maneja. Dentro de esa carpeta puede crear y asignar tareas, redactar y actualizar documentación, organizar proyectos, guardar lo que quieras que recuerde y ayudar a personalizar Noura con nuevos plugins.

Conecta una clave API de más de 300 proveedores de texto incluidos desde `models.dev`, inicia sesión con una suscripción ChatGPT Plus o Pro, o ejecuta modelos locales sin conexión mediante Ollama o un servidor compatible con OpenAI. Las claves API se guardan en el almacén de credenciales del sistema operativo y el núcleo de Noura comprueba cada llamada a herramientas fuera del entorno aislado del plugin.

## Activar el plugin Chat

Los espacios de trabajo nuevos mantienen los plugins **Chat** y **Orbs** desactivados para que Noura nunca envíe contenido a un proveedor antes de que configures uno.

1. Abre **Settings > Plugins**.
2. Activa **Chat** para el espacio de trabajo actual.
3. Selecciona **Chat** dentro de **Settings > Plugins** para configurar proveedores, modelos activos y búsqueda web. Las habilidades (*skills*) y los controles de Orbs están en **Orbs**.

Todos los ajustes de IA viven en **Settings > Plugins > Chat** y **Settings > Plugins > Orbs**.

## Conectar un proveedor de IA

### Usar clave de un proveedor en la nube

Noura incluye el catálogo de `models.dev` con 303 proveedores compatibles con texto. Once proveedores nativos aparecen primero: **Anthropic**, **Cohere**, **DeepSeek**, **Fireworks AI**, **Google Gemini**, **Groq**, **Mistral**, **OpenAI**, **OpenRouter**, **Together AI** y **xAI**.

1. Abre **Settings > Plugins > Chat**.
2. Escribe un nombre en **Search providers** (o elige una fila destacada) y haz clic en la fila para expandirla.
3. Pega tu clave (por ejemplo, `your_api_key_here`) en **API key** y pulsa **Save key**.
4. Baja hasta **Models**, expande tu proveedor y activa los modelos que quieras ver en los selectores. Usa el botón **More** de la fila del proveedor para **Turn all on** o **Turn all off**.

Noura guarda las claves directamente en el llavero o almacén de credenciales de tu sistema operativo. Nunca aparecen en archivos Markdown, índices SQLite, registros ni instantáneas de sincronización.

### Continuar con ChatGPT Plus o Pro

Si ya tienes una suscripción ChatGPT Plus o Pro, puedes usarla en lugar de una clave API de OpenAI.

1. Abre **Settings > Plugins > Chat** y expande **OpenAI**.
2. Pulsa **Sign in with ChatGPT**.
3. Completa el inicio de sesión en tu navegador. Noura marca la fila con **ChatGPT plan** y te avisa una vez de que las peticiones cuentan dentro de tu plan.

Usa **Manage usage** o **Sign out** dentro de la fila **OpenAI** en cualquier momento.

### Usar Ollama o un servidor personalizado

Para inferencia sin conexión o puntos finales autoalojados, conecta Ollama o cualquier servidor compatible con OpenAI.

1. Abre **Settings > Plugins > Chat** y expande **Local or custom**.
2. Elige **Ollama** o **OpenAI-compatible**.
3. Introduce **Address** (déjalo en blanco para Ollama para usar `http://localhost:11434/v1/`), el nombre en **Model** y opcionalmente una **API key** para servidores personalizados.
4. Pulsa **Save provider**.

Al usar Ollama, el contexto del espacio de trabajo nunca sale de tu ordenador.

## Configurar la búsqueda web

La búsqueda web viene activada por defecto para los chats y no requiere clave API aparte. Cuando tu proveedor ofrece búsqueda integrada, Noura la usa; si no, recurre a un grupo de búsqueda sin clave y muestra las fuentes de cada respuesta. Desactiva **Web search** en **Settings > Plugins > Chat** para bloquear el acceso web.

## Chatear con tu espacio de trabajo

Abre la página **Chat** desde el carril de navegación para empezar un chat. Los chats normales pertenecen al Orb predeterminado y se guardan como archivos Markdown en `Chats/<slug>--<short-id>/chat.md`, con mensajes en `messages/YYYY-MM-DD/chat-message_<ulid>.md`.

Pulsa la etiqueta con el nombre del Orb en la parte superior del hilo para abrir su panel lateral. Desde allí puedes cambiar de modelo, ajustar el esfuerzo de razonamiento, revisar ejecuciones y disparadores recientes, renombrar un chat normal o marcarlo para eliminarse tras 30 días (`retention: ephemeral`).

## Modos de aprobación en el chat

El núcleo de Noura verifica cada llamada a herramientas antes de ejecutarla según lo que declara la herramienta y lo que toca la llamada, no según lo que escribe el modelo.

| Clase de llamada | Auto (predeterminado) | Ask | Full access |
| --- | --- | --- | --- |
| **Read** | Se ejecuta | Se ejecuta | Se ejecuta |
| **Reversible change** | Se ejecuta | Pregunta | Se ejecuta |
| **Consequential** (borrar, fuera de ámbito, nuevo host, superficie de instrucciones, externa, no declarada, gasto) | Pregunta | Pregunta | Se ejecuta, salvo **spend**, que pregunta |

Cuando una acción requiere confirmación, la hoja de aprobación (o la lista **Waiting for you** en las páginas **Chat** y **Orbs** y en la página de inicio de **Files**) enfoca primero **Deny**. Pulsa **Allow** para aprobar una vez, o abre su menú para elegir **Allow for this run**, **Allow for 1 hour**, **Allow today** o **Always allow** (cuando un archivo de Orb puede almacenar el sitio o concesión).

## Siguientes pasos

Automatiza tareas repetitivas con Orbs definidos en archivos o conecta clientes de IA externos.

- Crea rutinas programadas y activadas por eventos en [Orbs](/es/docs/guide/orbs/).
- Conecta asistentes externos por stdio con [Servidor MCP](/es/docs/guide/mcp-server/).
- Revisa los límites de seguridad de proveedores en [Arquitectura y seguridad](/es/docs/reference/architecture-and-security/).
