---
title: Servidor MCP
navLabel: Servidor MCP
description: Conecta clientes de IA de escritorio externos a un espacio de trabajo de Noura por stdio usando el servidor Model Context Protocol integrado.
tab: guide
group: IA y Orbs
order: 11
contentType: How-to
---

Noura incluye un servidor Model Context Protocol (MCP) integrado por stdio para un espacio de trabajo a la vez. El binario de escritorio (`noura mcp`) y el binario independiente `noura-mcp` comparten la misma implementación en `crates/mcp-server`, exponiendo 7 herramientas del núcleo más las herramientas aprobadas de cada plugin activo. Cada escritura pasa por `app-core` y queda grabada en disco de forma duradera antes de que la herramienta responda.

## Comando y opciones

Indica el directorio del espacio de trabajo con `--workspace` y, si quieres, anula la carpeta de perfil del dispositivo con `--app-data`.

```sh
noura mcp --workspace /path/to/your_workspace
noura-mcp --workspace /path/to/your_workspace --app-data /path/to/your_app_data
```

Stdout transporta únicamente tramas del protocolo MCP; los avisos, errores y diagnósticos `RUST_LOG` (`warn` por defecto) salen por stderr para que los clientes los guarden en sus registros.

Comprueba la ruta del binario que configuras en el cliente:

- macOS: mueve Noura a `/Applications` antes de configurar un cliente MCP. Abrirlo desde la imagen de disco descargada activa `AppTranslocation`, cuya ruta temporal cambia en cada arranque.
- Linux: si usas un AppImage, apunta el cliente al archivo `.AppImage` y no a la ruta temporal `/tmp/.mount_...`. Las instalaciones por paquete usan `/usr/bin/noura`.
- Windows: apunta el cliente a la ruta instalada de `noura.exe`.

## Configurar un cliente MCP

Abre **Settings > External tools** en Noura para copiar una configuración prellenada para tu ejecutable instalado y ejecutar **Test connection**. La prueba lanza el comando exactamente como un cliente MCP e informa del nombre y la versión del servidor.

Para clientes como Claude Desktop o Cursor que leen un mapa JSON `mcpServers`, añade una entrada así:

```json
{
	"mcpServers": {
		"noura": {
			"command": "/Applications/Noura.app/Contents/MacOS/noura",
			"args": ["mcp", "--workspace", "/path/to/your_workspace"]
		}
	}
}
```

## Herramientas del núcleo

El servidor registra estas 7 herramientas del núcleo al instante, incluso antes de que los plugins activos terminen de arrancar.

| Herramienta | Parámetros | Indicador solo lectura | Comportamiento |
| --- | --- | --- | --- |
| `workspace.search` | `query`, opcionales `type`, `folder`, `tag` | No | Busca notas y archivos; cada término coincide como texto plano, con coincidencia parcial por prefijo. |
| `workspace.read` | `id` o `path` | No | Lee una nota, tarea, proyecto o archivo Markdown con propiedades, cuerpo y `revision`. |
| `notes.create` | `title`, opcionales `body`, `folder` | No | Crea una nota Markdown nueva cuyo nombre deriva de `title` (no debe existir aún ahí). |
| `notes.update` | `id`, `expected_revision`, opcionales `title`, `body`, `properties` | No | Actualiza título, cuerpo o propiedades (`null` elimina una clave) si el archivo sigue coincidiendo con `expected_revision`. |
| `links.backlinks` | `id` o `path` | Sí | Lista las notas que enlazan a un archivo, con contexto (`before`, `highlight`, `after`) o nombre de propiedad. |
| `links.outgoing` | `id` o `path` | Sí | Lista los enlaces de una nota en orden, incluidos los destinos sin resolver. |
| `links.unlinked` | `id` o `path` | Sí | Lista hasta 200 notas que mencionan el título o alias de un archivo sin enlazar, más una bandera `complete`. |

Pasa siempre `id` o `path` a `workspace.read` y a las tres herramientas `links.*`. Omitir ambos o pasar ambos devuelve `id_or_path_required`.

## Herramientas de plugins

Las herramientas exportadas por plugins activos aparecen como `<plugin_id>.<tool_name>`, por ejemplo `tasks.list`, usando el JSON Schema del plugin y las capacidades aprobadas en este dispositivo. Las herramientas de un plugin creado por la IA solo funcionan en Noura, así que el servidor no las ofrece. El servidor responde a `initialize` de MCP antes de que los *workers* de plugins terminen de cargar, así que las herramientas del núcleo responden al instante mientras la primera llamada a `list_tools` o a una herramienta de plugin espera a que arranquen.

Si un plugin declara una herramienta cuyo nombre completo coincide con una del núcleo, prevalece la del núcleo y la del plugin se omite. Si un plugin se desactiva o desinstala tras el arranque, llamar a su herramienta devuelve `plugin_disabled` o `plugin_not_installed`, elimina sus herramientas del enrutador y envía `notifications/tools/list_changed` al cliente.

## Revisiones, errores y seguridad

`notes.update` comprueba `expected_revision` (el hash BLAKE3 que devuelve `workspace.read`). Si otra aplicación editó la nota antes, la actualización falla en lugar de sobrescribir esos cambios.

> [!WARNING] Conectar un cliente MCP externo le concede permiso para leer y modificar el espacio de trabajo de inmediato sin pedir confirmación en cada llamada. Conecta únicamente aplicaciones de confianza.

Las escrituras MCP siguen las mismas reglas de ruta que la aplicación de escritorio y rechazan `.noura`, rutas de salto (`..`), enlaces simbólicos en destinos de mutación y nombres reservados como `AGENTS.md`. Los errores devuelven JSON con campos estables `code` y `message`, incluido `tool_stopped` si un *worker* termina antes de responder.

Aprende cómo declaran esquemas y efectos las herramientas de plugins en [Capacidades e interfaces](/es/docs/plugins/capabilities-and-interfaces/), y revisa los límites de seguridad en [Arquitectura y seguridad](/es/docs/reference/architecture-and-security/).
