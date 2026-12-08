# SQL IDE — esqueleto Rust + Tauri

Esqueleto funcional del IDE SQL de escritorio definido en
[`PLAN-SQL-IDE.md`](./PLAN-SQL-IDE.md) (v0.3: gobernanza de IA primero,
PostgreSQL como único motor del MVP y de la v1).

## Qué incluye

- Workspace Rust con crates separados: `core`, `drivers`, `ai`, `storage`,
  `secrets`, `license`.
- App **Tauri 2 + React + TypeScript**.
- Driver **PostgreSQL** real:
  - conexión con TLS y modo solo lectura,
  - introspección de tablas, columnas, tipos y claves primarias,
  - ejecución de SQL con streaming por lotes (`tauri::ipc::Channel`),
  - límite de filas y timeout de sentencia,
  - **cancelación real** de la consulta en curso (`pg_cancel_backend`).
- **Perfiles guardados** en SQLite local y **contraseñas en el llavero del SO**
  (Keychain / Credential Manager / Secret Service).
- **Historial de consultas** (SQL, filas, duración) en SQLite, sin resultados.
- UI: formulario de conexión, conexiones guardadas, árbol de esquema, historial,
  **editor Monaco** con autocompletado de tablas/columnas y **grid virtualizado**
  de resultados.
- **Gobernanza de IA** (tres cortes):
  - política por perfil `off` / `local` / `gateway` / `cloud`,
  - vista previa exacta del payload con huella SHA-256,
  - confirmación obligatoria la primera vez por conexión,
  - redacción de correos, teléfonos, tarjetas y documentos,
  - registro JSONL exportable (`preview`, `blocked`, `sent`, `completed`, `failed`)
    **encadenado por SHA-256** y con verificación de integridad,
  - **checkpoints firmados con Ed25519** y anclaje fuera de la máquina,
  - clave del proveedor en el llavero del SO, nunca en el WebView ni en SQLite,
  - proveedores Ollama y API compatible OpenAI, más `echo` para demos sin red.
- **Herramienta `sqlide-audit`** (`cargo run -p sqlide-ai --bin audit-checkpoint`)
  para que TI genere claves, firme checkpoints y los verifique sin abrir la app.
- Contratos base (`Driver`, `AiProvider`, `HistoryStore`, `ProfileStore`,
  `SecretStore`) para añadir motores y proveedores sin tocar la UI.

## Documentación de producto

- [`PLAN-SQL-IDE.md`](./PLAN-SQL-IDE.md): plan de producto, alcance y ruta.
- [`docs/GUION-ENTREVISTAS.md`](./docs/GUION-ENTREVISTAS.md): guion para validar el
  dolor y el precio con analistas reales antes de invertir más.
- [`docs/ANALISIS-COMPETITIVO.md`](./docs/ANALISIS-COMPETITIVO.md): mercado,
  precios de lista (dic-2026), huecos, riesgos y posicionamiento.
- [`docs/GOBERNANZA-IA.md`](./docs/GOBERNANZA-IA.md): qué se implementó, demo de
  10 minutos para TI, formato del registro y límites actuales.

## Requisitos

- **Rust 1.88+** (`rustup`; lo exige `keyring` 4.2)
- **Node 18+**
- Dependencias de Tauri según el sistema:
  - **Linux**: `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
  - **macOS**: Xcode Command Line Tools
  - **Windows**: WebView2 + Visual Studio C++ Build Tools

## Arrancar en desarrollo

```bash
npm install
npm run tauri dev
```

## Compilar instaladores

```bash
npm run tauri build
```

## Verificar el núcleo Rust sin WebKit

Útil en CI o en servidores sin entorno gráfico:

```bash
cargo check -p sqlide-core -p sqlide-drivers -p sqlide-ai -p sqlide-storage -p sqlide-secrets -p sqlide-license
cargo test -p sqlide-ai -p sqlide-storage -p sqlide-secrets
```

## Estructura

```
.
├── Cargo.toml                  # workspace
├── crates/
│   ├── core/                   # DTOs + trait Driver + errores
│   ├── drivers/                # implementación PostgreSQL (sqlx)
│   ├── ai/                     # gobernanza, redacción, auditoría, checkpoints y proveedores
│   ├── storage/                # SQLite: perfiles, historial y ajustes (sqlx)
│   ├── secrets/                # llavero del SO (keyring 4)
│   └── license/                # verificación offline (stub Ed25519)
├── src-tauri/                  # app Tauri, comandos y capabilities
│   ├── src/lib.rs              # comandos de conexión, consulta, IA y auditoría
│   └── capabilities/default.json
├── src/                        # React + TypeScript
│   ├── App.tsx
│   ├── lib/api.ts              # invoke + Channel tipados
│   └── components/
│       ├── ConnectionForm.tsx
│       ├── SavedConnections.tsx
│       ├── HistoryList.tsx
│       ├── SchemaTree.tsx
│       ├── QueryPanel.tsx
│       ├── SqlEditor.tsx       # Monaco + autocompletado desde el esquema
│       ├── AiPanel.tsx         # política, vista previa, envío y auditoría
│       └── ResultsTable.tsx    # grid virtualizado
├── docs/
│   ├── GUION-ENTREVISTAS.md
│   ├── ANALISIS-COMPETITIVO.md
│   └── GOBERNANZA-IA.md
└── PLAN-SQL-IDE.md             # plan de producto
```

## Flujo actual

1. La UI envía host, puerto, base, usuario y contraseña a `connect`.
2. Rust abre un pool `sqlx`, aplica `default_transaction_read_only` si corresponde
   y guarda el driver en memoria.
3. `list_schema` consulta `information_schema` y devuelve tablas/columnas.
4. `run_query` ejecuta SQL y reenvía lotes de filas al WebView por un `Channel`.
5. Mientras corre, `cancel_query` pide al backend que cancele esa sesión; la UI
   muestra «Consulta cancelada» y conserva las filas ya recibidas.
6. Al terminar, la consulta se anota en el historial local (SQL, filas y duración).

### Flujo de IA

1. La UI pide la política del perfil (`get_ai_policy`); por defecto está
   desactivada.
2. Al previsualizar, Rust introspecta el esquema, construye un contexto acotado,
   lo redacta y devuelve el payload exacto con una huella SHA-256. La UI no puede
   saltarse este paso.
3. La primera vez que se envía una huella por conexión, el usuario confirma
   (`confirm_ai_request`). Cambiar el texto, el esquema o la política la invalida.
4. `run_ai_request` vuelve a calcular la huella y aborta si no coincide; después
   llama al proveedor permitido y anota `sent` y `completed`/`failed`.
5. Para gateway/cloud, la clave se guarda en el llavero desde la UI. La lectura
   ocurre en Rust; la clave no vuelve al WebView.
6. «Verificar» recorre la cadena del registro y señala la primera línea alterada.
7. «Anclar» firma un checkpoint (entradas + última huella) con Ed25519 y lo
   escribe junto a los datos de la app. Ese JSON debe archivarse fuera de la
   máquina: es lo que demuestra que el registro existía en ese estado.
8. «Exportar JSONL» copia el registro a un archivo que TI puede llevarse.

> La contraseña se envía una sola vez al núcleo Rust y **no** se persiste en el
> frontend ni en SQLite: se guarda en el llavero del sistema. Si el llavero no
> está disponible (SSH, CI, contenedores) el perfil se guarda igualmente y la
> contraseña queda solo en memoria hasta cerrar la aplicación; la UI avisa de
> ello en lugar de fallar.

## Estado y siguientes pasos

- [x] Workspace Rust + Tauri 2 + React.
- [x] Driver PostgreSQL con introspección y streaming.
- [x] UI de conexión, conexiones guardadas, esquema, historial, consulta y resultados.
- [x] Modo solo lectura y límite de filas.
- [x] Monaco Editor + autocompletado desde el esquema.
- [x] Grid virtualizado (TanStack Virtual) para miles de filas.
- [x] `keyring` para credenciales + SQLite para perfiles e historial.
- [x] Cancelación real de consultas en PostgreSQL.
- [x] **Gobernanza de IA**: política por perfil, vista previa del payload,
  redacción, confirmación y registro encadenado exportable.
- [x] Checkpoints firmados con Ed25519 y herramienta de anclaje `sqlide-audit`.
- [x] Clave del proveedor en el llavero del SO, con fallback a variables de entorno.
- [x] Proveedores Ollama y API compatible OpenAI + `echo` para demos sin red.
- [ ] Cifrado del archivo local (SQLCipher) para el historial.
- [ ] Filas de muestra con redacción por celda.
- [ ] Política de organización firmada y bloqueo al arrancar.
- [ ] Anclaje automático de la última huella en un destino externo.
- [ ] Driver MySQL y pruebas de integración con `testcontainers`.
- [ ] Prueba end-to-end contra PostgreSQL y Ollama reales.

## Notas sobre la cancelación de consultas

- Cada ejecución toma una **conexión exclusiva** del pool y lee su
  `pg_backend_pid()`. El PID es el de la sesión que realmente ejecuta el SQL, no
  el del pool.
- Cancelar abre una conexión aparte (pool de 1) y llama a `pg_cancel_backend(pid)`
  solo si el PID sigue siendo nuestro (`application_name`) y sigue `active`. Así
  no se cancela un PID reciclado por otro cliente.
- `57014` (query canceled) lo producen tanto la cancelación del usuario como el
  `statement_timeout`; una bandera atómica distingue ambos casos. Una cancelación
  del usuario devuelve `cancelled: true` y la UI la muestra como aviso, no como
  error.
- `statement_timeout` y `default_transaction_read_only` se envían como parámetros
  de arranque (`options`), no con `SET`: `SET` solo afecta a una conexión y el pool
  abre hasta cinco.

## Notas de implementación del editor

- Monaco se importa por módulos (`editor.api` + contribuciones concretas) en vez
  de `editor.main`, así no se empaquetan 90 gramáticas ni los workers de
  JSON/CSS/HTML/TypeScript. El bundle queda en ~4 MB (1 MB gzip) y funciona
  **offline**, sin CDN.
- `monaco-editor` está fijado a una versión exacta porque los imports apuntan a
  rutas internas del paquete, que no son API estable entre versiones.
- El CSS de la app evita clases que Monaco usa internamente (`.main`, `.editor`,
  `.tree`, `.type`, `.empty`, `.error`): se renombraron a `.workspace`,
  `.sql-editor`, `.schema-tree`, `.column-type`, `.results-empty` y
  `.error-banner`.

## Notas de almacenamiento

- SQLite se abre con **una sola conexión** (`max_connections = 1`): el patrón de
  escritorio no necesita más y evita bloqueos de escritura.
- La base vive en el directorio de datos de la app (`sqlide.db`). Si no se puede
  crear, la app arranca con una base efímera en memoria y lo registra en el log;
  conectarse y consultar sigue funcionando, solo se pierden perfiles e historial.
- El historial guarda **SQL y métricas**, nunca filas de resultados.
- `keyring` 4.2 usa `zbus` en Linux, así que no requiere `libdbus` del sistema.
- Las operaciones con el llavero son bloqueantes y se ejecutan en
  `spawn_blocking` para no detener el runtime de Tokio.

## Notas de gobernanza de IA

- La política se guarda en la tabla `settings` de SQLite (`ai_policy:<id>`) y las
  confirmaciones viven solo en memoria: se revocan al desconectar o al cambiarla.
- La clave del proveedor se guarda en el llavero con la cuenta `ai-key:<id>`. La
  UI solo recibe `stored: true/false`; el valor no cruza al WebView. Si el llavero
  no existe, se usa `SQLIDE_AI_API_KEY` (o `OPENAI_API_KEY`) como fallback.
- `SQLIDE_AI_PROVIDER=echo` permite probar política, vista previa, confirmación y
  registro sin Ollama, sin red y sin PostgreSQL.
- El registro está en `<datos de la app>/ai-audit.jsonl`. Cada línea lleva
  `prevHash` y `entryHash`; «Verificar» detecta líneas editadas, borradas o
  insertadas, y «Exportar JSONL» crea una copia con marca de tiempo.
- «Anclar» firma un checkpoint con Ed25519 y lo escribe en
  `<datos de la app>/ai-checkpoint-<marca>.json`. La clave privada vive en el
  llavero con la cuenta `ai-audit-signing-key`; la UI solo muestra la pública.
  El checkpoint debe archivarse fuera de la máquina: es el ancla del registro.
- La misma operación existe en la CLI:
  `cargo run -p sqlide-ai --bin audit-checkpoint -- keygen|create|verify`.
- Las filas de muestra aún no se envían: el campo existe, pero la UI lo declara
  desactivado para no prometer una función que no está terminada.

Detalle completo, formato del registro y demo para TI en
[`docs/GOBERNANZA-IA.md`](./docs/GOBERNANZA-IA.md).

## Nota sobre este entorno

El esqueleto se generó en un entorno Linux **sin** `webkit2gtk` ni `gtk3`, por lo
que la ventana Tauri no se pudo abrir aquí. El código Rust compila
(`cargo check`/`clippy` de todo el workspace) y el frontend se verificó en un
navegador con datos simulados; para ejecutar la ventana hace falta instalar las
dependencias de Tauri indicadas arriba.
