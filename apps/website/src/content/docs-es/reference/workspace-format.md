---
title: Formato del espacio de trabajo
navLabel: Formato del espacio
description: Resumen de la estructura v1 basada en archivos, Markdown gestionado, carpetas de metadatos y protocolo de sincronización v2.
tab: reference
group: Referencia y ayuda
order: 1
contentType: Reference
---

Un espacio de trabajo de Noura es una carpeta normal que contiene `.noura/workspace.yaml`. Los archivos Markdown con frontmatter gestionado válido se convierten en objetos tipados; cualquier otro archivo sigue siendo un archivo normal que editores externos, Git y scripts pueden modificar libremente. `crates/workspace-format` es el único analizador y serializador de este formato, validado contra archivos de prueba compartidos.

## Manifiesto del espacio de trabajo

`.noura/workspace.yaml` guarda la identidad del espacio y los módulos activos, manteniendo la raíz limpia para tus propios archivos.

```yaml
id: workspace_01k00000000000000000000000
format_version: 1
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
enabled_plugins:
  - calendar
  - dictation
  - graph
  - projects
  - tasks
  - transcription
ignore: []
```

El nombre visible del espacio se toma del nombre de la carpeta, así que renombrar la carpeta renombra el espacio. `enabled_plugins` almacena identificadores en minúsculas, ordenados y sin duplicados (hasta 64 caracteres). Los ID desconocidos se conservan por compatibilidad futura. Los ID `folders`, `notes` y `sync` están reservados para partes integradas de Noura; `sync` activa la sincronización cifrada para esa réplica y ningún plugin puede declarar ninguno de esos tres nombres.

## Markdown gestionado y sobre de objeto

Cualquier archivo Markdown con claves `id` y `type` válidas en frontmatter se clasifica como objeto gestionado. Los ID combinan el prefijo de tipo en minúsculas, `_` y un ULID en minúsculas. Las marcas de tiempo usan RFC 3339 UTC; los campos de fecha usan `YYYY-MM-DD` para valores de todo el día o RFC 3339 con desfase explícito para eventos con hora.

```markdown
---
id: task_01k00000000000000000000000
type: task
status: todo
priority: medium
project: '[[Release 0.3]]'
due: 2026-09-04
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Resumir los cambios visibles para el usuario.
```

El título de un objeto es su nombre de archivo sin `.md`, salvo los chats, que guardan una clave `title` en frontmatter. Si un archivo no tiene `id`, permanece sin gestionar hasta que se adopte. Los archivos con frontmatter malformado permanecen intactos y siguen siendo buscables como texto sin formato; los ID duplicados quedan intactos y bloquean mutaciones por ID con `identity_conflict` hasta resolverse.

Al guardar sobre un archivo existente, Noura reescribe solo lo que cambió. El frontmatter sin cambios conserva sus bytes y comentarios exactos, y los cuerpos sin cambios conservan sus bytes y saltos de línea. Las marcas de orden de bytes (BOM) y la ausencia de salto de línea final se respetan. Cuando cambian propiedades de un tipo registrado, el frontmatter se serializa en el orden del esquema seguido de las claves desconocidas en orden alfabético.

Los objetos nuevos van por defecto a carpetas en plural con mayúscula inicial como `Notes/Title.md` o `Tasks/Title.md` (los proyectos usan `Projects/Title/Title.md`). Los saneadores eliminan separadores de ruta, caracteres de control, puntos iniciales o finales y caracteres prohibidos en macOS o Windows, limitan nombres a 200 caracteres y añaden `_` a nombres reservados de Windows como `CON` o `NUL`.

## Enlaces, revisiones y metadatos

Los enlaces wiki usan `[[Title]]`, `[[Folder/Title]]`, `[[Title#Heading|label]]`, `[[Title#^block]]` e incrustaciones `![[Title]]`, tanto en el cuerpo como en valores de propiedad. Mover o renombrar un objeto actualiza los enlaces entrantes usando su ID estable incluso si se renombra fuera de Noura. Los *backlinks* salen solo del índice SQLite derivado; las menciones sin enlazar leen hasta 1.000 archivos y devuelven hasta 200 coincidencias.

Cada mutación comprueba el hash BLAKE3 de los bytes actuales del archivo como revisión de contenido para no sobrescribir cambios externos en silencio.

| Ruta | Se sincroniza | Propósito |
| --- | --- | --- |
| `.noura/workspace.yaml` | Local | ID del espacio, versión de formato, `enabled_plugins` e `ignore`. |
| `.noura/settings/<plugin-id>.yaml` | Sí | Ajustes de plugins por espacio de trabajo (y `noura.yaml` del núcleo). |
| `.noura/grants/` y `.noura/approvals/` | Sí | Concesiones firmadas de Orbs y aprobaciones por llamada. |
| `.noura/history/` | No | Instantáneas desplazadas de Markdown y editor sin formato al resolver conflictos. |
| `.noura/chat-mutations/` | No | Intenciones atómicas de dos archivos para actualizaciones de chat. |
| `.noura/undo/<run-id>/` | No | Copias locales para deshacer, depuradas tras 30 días o al superar `500 MB`. |
| `.noura/sync/<device-id>/` | No | Registro de sincronización por dispositivo. |
| `.noura/trash/` | No | Papelera de respaldo cuando la del sistema no está disponible. |
| `.agents/skills/<name>/` | Sí | Carpetas de *skills* validadas por `SKILL.md` y hashes BLAKE3. |
| `.noura-domain` | Sí | Archivo marcador que declara la raíz de un dominio restringido de sincronización. |

Los índices de búsqueda SQLite, bloqueos, ajustes de proveedores y credenciales del sistema operativo nunca se guardan dentro de la carpeta del espacio de trabajo.

## Chats, skills y Orbs

Los chats viven en `Chats/<slug>--<short-id>/chat.md`, con mensajes en `messages/YYYY-MM-DD/chat-message_<ulid>.md`. Los chats efímeros llevan `retention: ephemeral` y `retention_days: 30` y pasan a la papelera cuando vencen sin cambios; los permanentes usan `retention: permanent`.

Las *skills* viven en `.agents/skills/<name>/` con un `SKILL.md` que declara `name` y `description`. Cada carpeta se resume con BLAKE3 (excluyendo `.DS_Store`, `Thumbs.db` y `desktop.ini`; se bloquean enlaces simbólicos, más de 500 archivos o más de `20 MiB`) y se sigue en `.noura/settings/noura.yaml`. Cualquier cambio local o sincronizado desactiva la *skill* hasta que la revises y vuelvas a activarla.

Los Orbs viven en `Orbs/<title>/<title>.md` (`type: orb`) junto a `Memory.md`, `Heartbeat.md` y `Runs/YYYY-MM-DD/orb-run_<ulid>.md`.

## Protocolo de sincronización cifrada v2

El protocolo de sincronización v2 se aprobó el 2026-10-21 y reemplaza al antiguo protocolo v1 sin ruta de migración. Cada petición y respuesta se mantiene en `1 MiB` o menos, y el texto cifrado usa relleno Padmé para ocultar los tamaños exactos del texto en claro.

| Propósito | Primitiva | Crate |
| --- | --- | --- |
| Firmas | Ed25519 (`verify_strict`) | `ed25519-dalek` |
| Envoltura de claves | HPKE base mode con X-Wing (ML-KEM-768 + X25519), HKDF-SHA256, ChaCha20Poly1305 | `hpke` |
| Cifrado de registros | XChaCha20-Poly1305 (nonce aleatorio de 24 bytes) | `chacha20poly1305` |
| Cifrado de adjuntos | STREAM (`StreamBE32`) sobre XChaCha20-Poly1305 | `aead-stream` |
| Hashing y KDF | BLAKE3 (`hash`, `keyed_hash`, `derive_key`) | `blake3` |
| Cuerpos de texto en vivo | Formato de actualización `yrs` v1 (con parche para pares sustitutos) | `yrs` |

El servidor guarda texto cifrado, identificadores `rid` aleatorios, banderas de borrado en claro, longitudes rellenadas, cambios de política de membresía y metadatos de enrutamiento. Nunca almacena tipos de objeto, nombres de archivo ni cuerpos en texto plano. Los clientes detectan entradas omitidas, reordenadas, repetidas, bifurcadas o revertidas.

Lee las especificaciones completas en [docs/workspace-format/v1.md](https://github.com/lobbystack/noura/blob/main/docs/workspace-format/v1.md) y [docs/workspace-format/sync-v2.md](https://github.com/lobbystack/noura/blob/main/docs/workspace-format/sync-v2.md), además de los vectores de prueba compartidos en [docs/workspace-format/fixtures/](https://github.com/lobbystack/noura/tree/main/docs/workspace-format/fixtures).
