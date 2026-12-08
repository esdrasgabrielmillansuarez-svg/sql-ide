# Gobernanza de IA — cortes 1, 2 y 3

> Estado: implementado en el crate `sqlide-ai` y expuesto en la app Tauri.
> Corte 1: política, vista previa, confirmación y registro.
> Corte 2: registro encadenado con verificación y clave del proveedor en el
> llavero del SO.
> Corte 3: checkpoints firmados con Ed25519 y herramienta `sqlide-audit` para
> anclarlos fuera de la máquina. Fecha: 8 de diciembre de 2026.

## Qué problema resuelve

La IA para escribir SQL ya existe en DBeaver, DataGrip, Navicat, Chat2DB y
SqlKit. Lo que un responsable de TI no puede responder con esas herramientas es:

- qué texto salió de la máquina,
- a qué proveedor fue,
- quién lo aprobó,
- qué se ejecutó después,
- cómo se demuestra todo eso sin leer código.

Estos cortes implementan esas cinco respuestas en el escritorio, sin servidor.

## Piezas

| Pieza | Dónde | Qué hace |
|---|---|---|
| Política por perfil | `crates/ai/src/policy.rs` | `off` / `local` / `gateway` / `cloud`; valida endpoint y modelo antes de cualquier envío. |
| Redacción | `crates/ai/src/redact.rs` | Elimina correos, teléfonos, tarjetas y documentos antes de construir el payload. |
| Vista previa | `crates/ai/src/governance.rs` | Devuelve exactamente el texto redactado, el destino y una huella SHA-256. |
| Confirmación | `crates/ai/src/governance.rs` | El primer envío de una huella por conexión exige confirmación explícita. Cambiar texto, esquema o política la invalida. |
| Registro | `crates/ai/src/audit.rs` | JSONL local con `preview`, `blocked`, `sent`, `completed`, `failed`; la petición se guarda ya redactada. |
| Encadenado | `crates/ai/src/audit.rs` | Cada línea incluye `prevHash` y `entryHash` (SHA-256); `verify` detecta líneas editadas, borradas o insertadas. |
| Checkpoint firmado | `crates/ai/src/checkpoint.rs` | JSON con número de entradas, última huella y firma Ed25519; `verify_against` comprueba que el registro actual conserva la entrada anclada. |
| Herramienta de anclaje | `crates/ai/src/bin/audit-checkpoint.rs` | `keygen`, `create` y `verify` sin abrir la app; pensada para TI. |
| Clave del proveedor | `crates/secrets` + `src-tauri` | Se guarda en el llavero del SO por perfil (`ai-key:<id>`); nunca vuelve al WebView ni se escribe en SQLite. |
| Proveedores | `crates/ai/src/providers.rs` | Ollama (`/api/generate`) y API compatible OpenAI (`/chat/completions`); proveedor `echo` para demos sin red. |

La UI está en `src/components/AiPanel.tsx` y los comandos Tauri en
`src-tauri/src/lib.rs` (`get_ai_policy`, `set_ai_policy`, `preview_ai_request`,
`confirm_ai_request`, `run_ai_request`, `list_ai_audit`, `verify_ai_audit`,
`export_ai_audit`, `get_ai_key_state`, `set_ai_key`, `delete_ai_key`,
`get_ai_checkpoint_key_state`, `set_ai_checkpoint_key`,
`delete_ai_checkpoint_key`, `create_ai_checkpoint`, `verify_ai_checkpoint`).

## Cómo se guarda

- **Política:** tabla `settings` de SQLite con clave `ai_policy:<connection_id>` y
  el JSON de `AiPolicy` como valor. Sobrevive al cierre de la app.
- **Confirmaciones:** solo en memoria, por conexión. Se revocan al desconectar, al
  cambiar la política o al cambiar el payload.
- **Clave del proveedor:** llavero del SO con cuenta `ai-key:<connection_id>`.
  `get_ai_key_state` solo devuelve si existe; el valor nunca cruza al WebView.
  Si el llavero no está disponible, la app cae a la variable de entorno.
- **Registro:** `<directorio de datos de la app>/ai-audit.jsonl`, encadenado por
  SHA-256. El botón «Exportar JSONL» copia el archivo a ese mismo directorio con
  marca de tiempo; «Verificar» recorre la cadena y señala la línea donde se rompe.
- **Checkpoint:** `<directorio de datos de la app>/ai-checkpoint-<marca>.json`.
  El botón «Anclar» firma el estado actual y muestra la ruta y el JSON para
  copiarlo. La clave privada Ed25519 vive en el llavero con la cuenta
  `ai-audit-signing-key`; la UI solo muestra la pública.
- **Clave de firma:** se puede generar con `sqlide-audit keygen` y pegar en
  «Anclaje y clave de firma (TI)». En una organización, la firma se hace desde
  una máquina controlada y el checkpoint se archiva fuera de ella.

Ejemplo de línea (hashes acortados):

```json
{"timestamp":"2026-12-08T09:12:44.123Z","connectionId":"pg-local","event":"completed","mode":"local","destination":"local:http://127.0.0.1:11434","payloadHash":"9f2c…","redactions":[{"kind":"email","count":1}],"prompt":"¿cuántas ventas hay? escribe a <email>","sql":"SELECT count(*) FROM ventas;","elapsedMs":812,"prevHash":"6a1d…","entryHash":"c07e…"}
```

Ejemplo de checkpoint (firma acortada):

```json
{
  "version": 1,
  "createdAt": "2026-12-08T09:15:02.004Z",
  "entries": 4,
  "lastHash": "c07e…",
  "publicKey": "3f1a…",
  "signature": "b94d…"
}
```

## Anclaje fuera de la máquina

La cadena de hashes detecta ediciones, pero no puede impedir que alguien
reescriba el archivo entero y recalcule todos los hashes. El checkpoint cierra
ese hueco **si se archiva fuera de la máquina**: el registro nuevo ya no podrá
coincidir con la huella que TI guardó ayer.

```bash
# 1. Generar el par de claves (una vez; la privada va al llavero o gestor de secretos)
cargo run -p sqlide-ai --bin audit-checkpoint -- keygen

# 2. Firmar el estado actual del registro
cargo run -p sqlide-ai --bin audit-checkpoint -- create \
  --log ~/.local/share/<app>/ai-audit.jsonl \
  --key <privada-hex> \
  --out ~/anclas/2026-12-08.json

# 3. Verificar más tarde, con una copia del registro si se hace en otra máquina
cargo run -p sqlide-ai --bin audit-checkpoint -- verify \
  --log ~/.local/share/<app>/ai-audit.jsonl \
  --checkpoint ~/anclas/2026-12-08.json \
  --public-key <pública-hex>
```

`verify` necesita el registro (o una copia exportada) y el checkpoint. No
necesita la clave privada ni la app abierta.

`create` se niega a firmar un registro roto o vacío. `verify` comprueba la firma,
que la clave pública sea la esperada y que el registro actual conserve la entrada
anclada. Si el registro creció desde entonces, el ancla sigue siendo válida
mientras la entrada original permanezca intacta.

La app expone lo mismo sin terminal: «Anclar» crea el checkpoint, y el bloque
«Anclaje y clave de firma (TI)» permite pegar un checkpoint y su clave pública
para verificarlo.

## Demo de 10 minutos para TI

1. Abrir la app y conectar PostgreSQL (solo lectura).
2. En «Asistente IA», dejar el modo en **Desactivada** y pulsar
   «Previsualizar payload». La UI responde «Bloqueado por la política» y el
   registro anota `blocked`.
3. Cambiar a **Local (Ollama)**, guardar la política y previsualizar una pregunta
   con un correo dentro. La vista previa muestra `<email>` y el destino
   `local:http://127.0.0.1:11434`. Nada sale de la máquina.
4. Confirmar y enviar. Se muestra el SQL generado; el registro anota `sent` y
   `completed` con la huella y el SQL.
5. Pulsar «Verificar»: la UI responde «Cadena íntegra: N eventos encadenados».
   Editar una línea del JSONL con un editor y volver a verificar: señala la línea
   y el motivo. Restaurar el archivo antes de continuar.
6. Pulsar «Anclar». La UI pide la clave de firma si no está guardada; se genera
   con `sqlide-audit keygen`, se pega una vez y se guarda en el llavero. El
   checkpoint queda escrito y se puede copiar. Guardarlo fuera de la máquina.
7. Pulsar «Exportar JSONL» y abrir el archivo. La demo termina con dos artefactos
   que TI puede llevarse y verificar por su cuenta, no con una promesa.

Para gateway/cloud, el paso 3 se sustituye por: elegir el modo, guardar endpoint
y modelo, escribir la clave en el campo y pulsar «Guardar clave». La UI confirma
que quedó en el llavero sin mostrarla de nuevo.

Sin Ollama ni PostgreSQL se puede validar la gobernanza así:

```bash
SQLIDE_AI_PROVIDER=echo npm run tauri dev
```

El proveedor `echo` devuelve `SELECT 1 AS demo;` sin red, pero mantiene política,
vista previa, confirmación y registro.

## Variables de entorno

| Variable | Uso |
|---|---|
| `SQLIDE_AI_PROVIDER=echo` | Fuerza el proveedor de demo; no hace red. |
| `SQLIDE_AI_API_KEY` | Clave para `gateway` o `cloud` si no hay clave en el llavero. |
| `OPENAI_API_KEY` | Alternativa si no existe la anterior. |

La clave se busca primero en el llavero del perfil. La variable de entorno es un
fallback para CI, demos y equipos que ya distribuyen la clave por su gestor de
secretos; no se escribe en disco.

## Límites actuales (honestos)

- **No se envían filas de muestra.** El campo `allowSamples` existe y la UI avisa
  de que están desactivadas. Enviar muestras exige primero elegir tablas,
  ejecutar un `LIMIT` y redactar cada celda; no entra en este corte.
- **La política es local al perfil**, no una política de organización firmada. La
  política firmada con Ed25519 y el bloqueo de configuraciones es trabajo de v1.
- **No hay gateway propio**: se usa cualquier endpoint compatible con OpenAI. La
  integración específica con Azure OpenAI / Vertex / Bedrock queda pendiente.
- **La redacción es por patrón**, no por tipo de columna. Puede dejar pasar un
  nombre propio o redactar de más un número con formato de teléfono.
- **El checkpoint está firmado, pero la clave privada vive en la máquina.** La
  firma demuestra que el checkpoint no cambió y que lo emitió quien tiene la
  clave; no demuestra por sí sola que el registro no se reescribió. Eso lo da el
  **archivo del checkpoint fuera de la máquina**. Por eso la app insiste en
  archivar el JSON y en firmar desde una máquina controlada.
- **La clave de firma no está ligada todavía a una política de organización.**
  Cualquiera con acceso al llavero puede firmar un checkpoint nuevo. La política
  firmada (Ed25519) que fija la clave pública esperada y bloquea la app al
  arrancar es el siguiente paso.
- **No hay prueba contra un PostgreSQL real en este entorno** (no hay servidor ni
  Docker). La capa de IA sí está probada con servidores HTTP simulados, el
  proveedor `echo` y una prueba de extremo a extremo de la herramienta
  `sqlide-audit`; la introspección y la ejecución ya estaban verificadas por
  separado.

## Siguiente corte

1. Muestras por tabla con `LIMIT` y redacción por celda.
2. Política de organización firmada que fije la clave pública de los checkpoints
   y bloquee la app al arrancar.
3. Anclaje automático de la última huella en un destino externo (S3, SIEM,
   correo firmado) en lugar de un archivo manual.
4. Prueba end-to-end contra PostgreSQL y Ollama reales.
5. Endurecer el fallback de clave: rechazar variables de entorno cuando la
   política de equipo exija llavero.
