# Plan de producto — IDE SQL de escritorio en Rust

> Documento vivo. Versión 0.3 — 7 de diciembre de 2026.
> Objetivo: definir qué construimos, por qué, cómo y en qué orden.
>
> **Cambio de rumbo en v0.3:** el análisis competitivo
> ([`docs/ANALISIS-COMPETITIVO.md`](./docs/ANALISIS-COMPETITIVO.md)) mostró que
> «IDE SQL + IA» ya está commodity: DBeaver y pgAdmin son gratis, DataGrip es
> gratis para uso no comercial y SqlKit (Rust + Tauri, open source) ya ocupa
> nuestra tesis técnica. A partir de aquí la diferenciación es **gobernanza de la
> IA en el escritorio** y **flujo de analista**, no cobertura de motores ni el
> stack. PostgreSQL es el único motor del MVP y de la v1.
>
> **Estado de implementación:** esqueleto Rust + Tauri creado en `crates/` y
> `src-tauri/` (ver `README.md`). Ya funcionan conexión PostgreSQL, introspección
> de esquema, ejecución con streaming, cancelación real, perfiles en SQLite,
> credenciales en el llavero, Monaco con autocompletado, grid virtualizado y
> **tres cortes de gobernanza de IA**: política por perfil, vista previa con
> huella, redacción, confirmación, registro JSONL **encadenado y verificable**,
> **checkpoints firmados con Ed25519** y anclaje fuera de la máquina, clave del
> proveedor en el llavero y proveedores Ollama/OpenAI compatible + `echo`.
> Pendiente: muestras redactadas, política de organización firmada, anclaje
> automático y MySQL.

---

## 1. Resumen ejecutivo

**Visión:** el IDE SQL de escritorio para el analista que tiene que **entender un
esquema ajeno, producir una consulta defendible y demostrar que no tocó lo que no
debía**, con una IA que se puede apagar, confinar o auditar.

**Usuario:** analista de datos en empresa mediana/grande (200–5.000 empleados) que
escribe SQL 3+ días por semana contra PostgreSQL y hoy usa DBeaver, DataGrip,
TablePlus o pgAdmin.

**Dolor principal:** el esquema no está documentado, los joins se descubren por
prueba y error y el trabajo no se revisa. La IA ayuda a escribir, pero TI no puede
responder qué sale de la máquina, quién lo aprobó ni qué se ejecutó.

**Propuesta de valor:** *"IA con contexto real, bajo políticas que TI puede
demostrar."*
- **Gobernanza primero:** política por perfil (off / local / gateway / cloud con
  clave propia), vista previa exacta de lo que se envía, registro local exportable.
- **Contexto real:** tablas, columnas, tipos, claves y relaciones; ranking de
  tablas relevantes con evidencia, no solo autocompletado.
- **Consulta defendible:** explicar, señalar riesgos y comparar versiones antes de
  compartir.
- **Seguridad por defecto:** solo lectura real, límite de filas, timeout y
  cancelación en el servidor.

**Qué NO es la ventaja:** el stack. Rust + Tauri da un binario pequeño y buena
concurrencia, pero SqlKit ya es open source sobre la misma base. Tampoco lo es la
cantidad de motores: DBeaver y SqlKit anuncian decenas. La ventaja tiene que estar
en el producto que se enseña a TI y en el flujo que usa el analista a diario.

**Stack:** núcleo en **Rust** (Tokio + SQLx) y shell **Tauri 2**, con UI web
(React + TypeScript + Monaco). Un solo binario pequeño, sin runtime de Node, con
acceso nativo a keychain, TLS y red.

**Modelo de negocio:** app de escritorio con suscripción por asiento
(freemium → Pro → Team → Enterprise). El producto se instala; la licencia se valida
offline. La diferencia entre Pro y Team es **gobernanza**, no «más conexiones».

---

## 2. Decisiones de producto clave

| Decisión | Elección | Por qué |
|---|---|---|
| Formato | App de escritorio | Acceso directo a red corporativa, VPN/SSH, keychain del SO y datos locales. |
| Núcleo | **Rust + Tauri 2** | Binario pequeño, bajo consumo de memoria, seguridad de memoria y control fino de concurrencia. |
| UI | React + TypeScript en WebView | Monaco y el ecosistema de componentes maduran la experiencia de editor. |
| Plataformas | macOS + Windows primero; Linux después | Cubre ~95% de analistas corporativos. |
| Estrategia de datos | Local-first | El motor de consulta corre en la máquina; nada se sube salvo lo que el usuario autorice. |
| IA | Opcional y con proveedor configurable | Cloud (API key propia), gateway empresarial o modelo local (Ollama). |
| **Diferenciación** | **Gobernanza de IA + flujo de analista** | Es lo que TI compra y lo que el analista usa a diario; la IA y el stack ya son commodity. |
| **Cobertura de motores** | **Solo PostgreSQL en MVP y v1** | Perseguir 70 motores es una carrera perdida contra DBeaver y SqlKit. MySQL solo con demanda pagada. |
| Base de datos inicial | PostgreSQL primero, luego MySQL | Mejor relación esfuerzo/cobertura y `sqlx` maduro. MySQL se añade cuando un cliente lo pague. |
| Precio | Por asiento, con tier gratuito | Ancla: DataGrip 109 USD/año, DBeaver Lite 113, TablePlus 99 perpetua. Pro no debe superar 109 sin justificar gobernanza. |

**No-goals del MVP:** dashboards, scheduling, colaboración en tiempo real, marketplace de plugins, versión móvil, integración dbt/Git, administración de servidores.

### Modelo de precio (borrador para validar en Fase 0)

| Edición | Precio orientativo | Qué incluye | A quién |
|---|---|---|---|
| **Free** | 0 | 1 conexión, solo lectura, IA local, sin equipo | Prueba y adopción individual |
| **Pro** | 8–12 €/mes o 99 €/año | Conexiones ilimitadas, IA con clave propia, historial, exportación | Analista individual |
| **Team** | 20–25 €/asiento/mes | Política de IA, registro exportable, gateway, perfiles compartidos, soporte | Equipo de 5–50 |
| **Enterprise** | A medida | SSO, auditoría avanzada, despliegue interno, SLA | TI / empresa grande |

Reglas: precios en EUR (las anclas de la tabla están en USD); Pro no supera el
ancla de DataGrip individual (109 USD/año) sin una razón visible; la diferencia
Pro → Team es gobernanza; no se vende «IA ilimitada» porque el coste del modelo se
traslada o se limita.

---

## 3. Personas y trabajos por hacer (JTBD)

### Persona primaria — "Ana, analista senior"
- 3–8 años de experiencia, escribe SQL a diario, conoce 2–3 dialectos.
- Trabaja contra 3–6 fuentes: warehouse, réplica de producción, hojas exportadas.
- **JTBD:**
  1. *Cuando me piden una métrica nueva, quiero encontrar las tablas correctas y escribir la consulta sin adivinar.*
  2. *Cuando una consulta falla o tarda, quiero entender por qué y corregirla rápido.*
  3. *Cuando comparto un resultado, quiero poder explicar cómo lo obtuve y que otro lo revise.*
  4. *Cuando uso IA, quiero saber exactamente qué información sale de mi equipo y poder apagarla sin dejar de trabajar.*

### Persona secundaria — "Luis, líder de datos"
- Decide la compra y responde por seguridad y cumplimiento ante TI.
- **JTBD:**
  1. *Cuando evalúo una herramienta con IA, quiero poder demostrar qué sale de la máquina, quién lo aprobó y qué se ejecutó.*
  2. *Cuando la despliego, quiero forzar políticas (modelo local, gateway, solo lectura) sin depender de la buena voluntad de cada analista.*
  3. *Cuando renuevo, quiero justificar el precio con control y auditoría, no con «tiene chat».*

### Anti-persona
- Ingeniero de datos que necesita orquestación/ETL → no es nuestro usuario.
- Usuario de BI que solo consume dashboards → no es nuestro usuario.
- Equipo que quiere administrar servidores, backups y réplicas → no es nuestro usuario.

---

## 4. Alcance por versión

> **Regla de alcance v0.3:** el MVP tiene que demostrar dos cosas: que el analista
> trabaja mejor y que TI puede gobernar la IA. Todo lo que no aporte a una de las
> dos se pospone, incluidos motores adicionales.

### MVP (validar con 10 design partners)
**Conexión y seguridad**
- [ ] PostgreSQL únicamente (TLS, CA personalizada y túnel SSH).
- [ ] Credenciales en el keychain del SO (nunca en texto plano ni en el WebView).
- [ ] Modo solo lectura por conexión + límite de filas + timeout + cancelación.

**Gobernanza de IA (el diferenciador)**
- [ ] Política por perfil: `off`, `local`, `gateway`, `cloud BYO key`.
- [ ] Vista previa exacta del payload antes del primer envío por conexión.
- [ ] Registro local exportable: qué se preguntó, qué se envió, qué se ejecutó y cuándo.
- [ ] Redacción de literales y patrones PII antes de enviar.
- [ ] Modo local con Ollama, sin red, con el mismo flujo que cloud.

**Editor y comprensión**
- [ ] Monaco con resaltado, formato y autocompletado de esquema.
- [ ] Multi-pestaña, ejecutar todo o selección.
- [ ] Explorador de esquema con búsqueda, tipos, PK/FK y conteo aproximado.
- [ ] Ranking de tablas relevantes para una pregunta, con la razón (columnas que
  encajan, FKs, comentarios).

**Resultados y revisión**
- [ ] Grid virtualizado (miles de filas sin bloquear la UI).
- [ ] Exportar CSV/JSON.
- [ ] Historial de consultas y consultas guardadas.
- [ ] Avisos de riesgo antes de ejecutar (join que multiplica filas,
  `SELECT *` sobre tabla grande, filtro ausente).

**IA (opt-in)**
- [ ] Lenguaje natural → SQL con contexto de esquema.
- [ ] Explicar consulta en lenguaje claro.
- [ ] Corregir error de ejecución.
- [ ] Proveedores: OpenAI/Anthropic (API key propia) y Ollama local.

**Producto**
- [ ] Instaladores firmados y notarizados, auto-actualización.
- [ ] Telemetría y crash reports opcionales (off por defecto).
- [ ] Onboarding: conectar → entender el esquema → primera consulta → primera
  consulta con IA en <10 min.

### v1.0 (primer producto de pago)
- **Gobernanza de equipo:** política de organización firmada, bloqueo de
  configuraciones no aprobadas, gateway empresarial (Azure OpenAI / Vertex /
  Bedrock) y auditoría exportable con formato estable.
- Licenciamiento offline + portal de cuenta.
- Consultas y snippets compartidos sin desplegar servidor (export/import firmado).
- Gráficas básicas sobre resultados (barras, líneas).
- Integración Git para versionar consultas guardadas.

### Futuro (post-v1)
- SQL Server (aprovechando la retirada de Azure Data Studio), Snowflake y BigQuery.
- dbt y catálogo de datos.
- Colaboración (comentarios, sesiones compartidas).
- Catálogo semántico de métricas.
- Marketplace de plantillas y conectores.
- Linux y modo portable.

---

## 5. Arquitectura técnica

### ¿Por qué Rust?

**A favor**
- **Un solo binario nativo** (~10–25 MB) sin runtime de Node ni proceso auxiliar; arranque en milisegundos.
- **Memoria y CPU:** ideal para grids de resultados grandes, muchas pestañas y consultas concurrentes.
- **Seguridad:** sin GC, sin `eval`, modelo de permisos explícito; menos superficie de ataque que Electron.
- **Concurrencia real:** Tokio permite cancelar consultas, hacer streaming por lotes y aislar conexiones sin bloquear la UI.
- **Confianza empresarial:** binario firmado, dependencias auditables (`cargo-audit`, `cargo-deny`), sin ejecución de JavaScript en el backend.

**En contra (y cómo lo manejamos)**
- **Ecosistema de drivers empresariales menos maduro** que Node (Kerberos, SSO, MFA). → El MVP es solo PostgreSQL; MySQL y los almacenes entran con demanda pagada y, si hace falta Kerberos, con sidecar ODBC.
- **Curva de aprendizaje y velocidad de iteración.** → La UI sigue en TypeScript; el núcleo Rust se mantiene pequeño y con traits estables.
- **Compilación más lenta.** → Workspace dividido en crates, `cargo check` en el loop, `sccache` en CI.
- **WebView distinto por SO** (WKWebView, WebView2, WebKitGTK). → Matriz de pruebas de humo en los 3 sistemas; Monaco es el componente más sensible.

> **Alternativas descartadas:** GUI 100% Rust (`egui`, `iced`, `gpui`). Ninguna ofrece hoy un editor de código y un grid de datos al nivel de Monaco + virtualización web; el costo de reconstruirlos supera el beneficio. Tauri conserva lo mejor de ambos mundos: núcleo Rust, UI web madura.

> **Aviso de posicionamiento:** Rust + Tauri es una decisión de ingeniería, no una
> ventaja competitiva. SqlKit ya es Apache-2.0 sobre Tauri v2 y Rust, con 70+
> motores. Si el producto se explica por el stack, compite contra un proyecto
> open source gratuito con más alcance. La ventaja se explica por gobernanza y
> flujo de analista.

### Stack recomendado (MVP)

| Capa | Tecnología | Nota |
|---|---|---|
| Shell | **Tauri 2** | Bundler, updater, capabilities/ACL, canales IPC. |
| Núcleo | **Rust** + Tokio + serde | Async, cancelación, streaming. |
| UI | React + TypeScript + Vite | Monaco, TanStack Table, Zustand. |
| Editor | Monaco Editor | Resaltado y autocompletado por dialecto. |
| Grid | TanStack Table + virtualización | Paginación y render por ventana. |
| Drivers | `sqlx` (PostgreSQL ya; MySQL solo con demanda) | Un trait común; no prometer cobertura masiva. |
| SSH | `russh` (puro Rust) o `ssh2` | Túnel local por conexión. |
| TLS | `rustls` + `rustls-native-certs` + CA custom | Sin OpenSSL del sistema. |
| Secretos | `keyring` | Keychain / Credential Manager / Secret Service. |
| Almacenamiento local | `sqlx` + SQLite (WAL) | Perfiles e historial; SQLCipher pendiente. `sqlx` ya reserva `libsqlite3-sys`, así que no se añade `rusqlite`. |
| Parser SQL | `sqlparser-rs` | Clasificar SELECT/DML/DDL por dialecto. |
| IA | `reqwest` + SSE; trait `AiProvider` | OpenAI, Anthropic, Azure, Ollama. |
| IPC tipado | `tauri-specta` / `specta` | Genera tipos TS desde Rust. |
| Tests | `cargo test`, `sqlx::test`, `testcontainers-rs`, Playwright | Integración real contra contenedores. |
| Calidad | `clippy`, `rustfmt`, `cargo-audit`, `cargo-deny` | En CI y pre-commit. |
| CI/CD | GitHub Actions + `tauri-apps/tauri-action` | Matriz macOS/Windows/Linux. |
| Observabilidad | `sentry-rust` + PostHog (opt-in) | Crash reports y producto. |

### Diagrama de componentes

```
┌──────────────────────────────────────────────────────────────┐
│ WebView (React + TS)                                         │
│  Monaco · Explorador · Grid · Historial · Panel IA           │
└───────────────────────────┬──────────────────────────────────┘
                            │ Tauri IPC: comandos + canales/eventos
┌───────────────────────────▼──────────────────────────────────┐
│ Núcleo Rust (Tokio)                                          │
│  ConnectionManager · QueryEngine · PolicyEngine              │
│  SecretStore · License · Updater · Telemetry                 │
└───────┬───────────────────────────────┬──────────────────────┘
        │                               │
┌───────▼──────────────┐        ┌───────▼──────────────────────┐
│ Drivers              │        │ AI Gateway                   │
│  sqlx · tiberius     │        │  context builder             │
│  pool · cancelación  │        │  redaction · providers       │
│  streaming · SSH     │        │  cache · rate limits         │
└───────┬──────────────┘        └───────┬──────────────────────┘
        │                               │
┌───────▼───────────────────────────────▼──────────────────────┐
│ SO: keyring · rustls · FS (SQLite cifrado)                   │
└──────────────────────────────────────────────────────────────┘
```

### Estructura del workspace

```
sqlide/
├── Cargo.toml              # workspace
├── crates/
│   ├── core/               # dominio: DTOs, trait Driver, errores
│   ├── drivers/            # implementaciones por motor (PostgreSQL)
│   ├── ai/                 # contexto, redacción, proveedores
│   ├── storage/            # SQLite: perfiles + historial (sqlx)
│   ├── secrets/            # llavero del SO + fallback en memoria
│   └── license/            # verificación offline Ed25519
├── src-tauri/              # app Tauri, comandos, capabilities
├── src/                    # frontend React + TS
└── docs/                   # guion de entrevistas y análisis competitivo
```

### Contratos internos clave

**Trait de driver** (permite agregar dialectos sin tocar la UI):

```rust
#[async_trait]
pub trait Driver: Send + Sync {
    /// Lee tablas, columnas, tipos y claves primarias.
    async fn introspect(&self) -> Result<Schema, CoreError>;

    /// Ejecuta SQL y envía los resultados por lotes a `out`.
    async fn execute(
        &self,
        sql: &str,
        opts: &ExecOptions,
        out: mpsc::Sender<ResultBatch>,
    ) -> Result<QuerySummary, CoreError>;

    /// Cancela la consulta en curso, si el motor lo permite.
    async fn cancel(&self) -> Result<(), CoreError>;
}
```

**Trait de proveedor de IA** (cloud, gateway o local):

```rust
#[async_trait]
pub trait AiProvider: Send + Sync {
    fn capabilities(&self) -> AiCapabilities;
    async fn complete(
        &self,
        req: AiRequest,
        out: mpsc::Sender<AiChunk>,
    ) -> Result<String, AiError>;
}
```

**Contrato de gobernanza (implementado):** [`Governance`](./crates/ai/src/governance.rs)
recibe la política del perfil, decide si el proveedor está permitido, construye el
payload redactado, lo registra y exige confirmar una huella SHA-256 antes del
primer envío. El registro encadena cada evento con el anterior, `verify` detecta
manipulación y [`AuditCheckpoint`](./crates/ai/src/checkpoint.rs) firma su estado
con Ed25519 para anclarlo fuera de la máquina. Lo que falta para v1 es la política
de organización firmada que fije la clave pública y el bloqueo al arrancar, no el
flujo básico.

### Decisiones técnicas críticas

1. **Aislamiento del WebView:** Tauri 2 con `capabilities` mínimas; el frontend nunca recibe credenciales ni abre conexiones. Toda operación sensible pasa por comandos Rust tipados.
2. **Ejecución y cancelación:** cada consulta toma una conexión exclusiva del pool, guarda su `pg_backend_pid()` y lo cancela desde una conexión aparte con `pg_cancel_backend`, comprobando `application_name` y `state = 'active'` para no matar un PID reciclado. Una cancelación del usuario no es un error: se devuelve `cancelled: true`.
3. **Streaming de resultados:** `tauri::ipc::Channel<ResultBatch>` con lotes de 2–5k filas; la UI virtualiza y descarta lo que no está en pantalla. Para volúmenes grandes, evolucionar a Arrow IPC.
4. **Límites y timeouts:** `statement_timeout` y `default_transaction_read_only` se envían como parámetros de arranque (`options`), no con `SET`: `SET` solo afecta a una conexión y el pool abre hasta cinco. Además, tope de filas en el cliente. No envolver la consulta del usuario en un `LIMIT` que cambie su semántica.
5. **Credenciales:** crate `secrets` sobre `keyring`; el perfil solo guarda una referencia. Si el llavero no está disponible, la contraseña vive en memoria hasta cerrar la app y la UI lo avisa. Ningún log ni mensaje de error incluye contraseñas.
6. **Seguridad SQL:** el modo solo lectura se impone en el servidor con `default_transaction_read_only=on` en los parámetros de arranque, no solo en la UI. `sqlparser-rs` se usa (o se usará) para avisos y confirmaciones, no como única barrera.
7. **TLS y SSH:** `rustls` con raíces nativas y CA personalizada; túnel con `russh` para no depender de binarios externos.
8. **Actualizaciones:** `tauri-plugin-updater` con firmas minisign, canales estable/beta y verificación de integridad.
9. **Licencia:** claves Ed25519 verificadas offline; el servidor solo emite y renueva.
10. **IPC tipado:** `tauri-specta` genera los tipos TypeScript desde Rust; evita drift entre backend y frontend.

### Build vs. extender
- **Construir desde cero (recomendado):** control total de la UX AI-first, del modelo de privacidad y de la distribución.
- **Fork de DBeaver:** descartado; Java/Eclipse RCP, UX y empaquetado muy pesados para el objetivo.
- **Extensión de VS Code:** descartado para MVP; no es una app de escritorio propia y la experiencia de analista no es el foco de VS Code.

---

## 6. Capa de IA: gobernanza, diseño y evaluación

**Punto de partida:** generar SQL ya lo hacen DBeaver, DataGrip, Navicat, Chat2DB
y SqlKit. La IA no vende por sí sola; vende **el control sobre la IA**. Por eso la
capa de gobernanza se implementa antes que el proveedor y se enseña en la primera
demo a TI.

### Gobernanza como producto (artefactos concretos)

| Artefacto | Qué resuelve | Dónde vive |
|---|---|---|
| Política por perfil | Forzar `off`/`local`/`gateway`/`cloud` y bloquear el resto | Archivo firmado + UI de solo lectura |
| Vista previa del payload | Enseñar exactamente qué texto y metadatos salen | Diálogo antes del primer envío por conexión |
| Registro de IA | Responder «qué se preguntó, qué se envió, qué se ejecutó y cuándo» | JSONL local encadenado, verificable, con checkpoints Ed25519 exportables |
| Redacción | Quitar literales y PII antes de enviar | Capa Rust previa al proveedor |
| Gateway | Enrutar a Azure OpenAI / Vertex / Bedrock con logging corporativo | Configuración de perfil |
| Modo local | Demostrar que se puede trabajar sin red | Ollama, sin llamadas salientes |

**Criterio de aceptación:** un responsable de TI puede instalar la app, aplicar una
política, pedir una consulta con IA y exportar el registro **sin leer código ni
tocar la base de datos**. Si eso no se consigue en una demo de 10 minutos, la
gobernanza no está terminada.

### Flujo de una consulta asistida
1. El usuario escribe una pregunta en lenguaje natural.
2. La política del perfil decide si hay proveedor permitido; si no, la UI lo dice
   antes de escribir nada.
3. El *context builder* arma un payload mínimo:
   - dialecto y versión,
   - tablas/columnas relevantes (búsqueda semántica + reglas),
   - tipos, PK/FK y comentarios,
   - opcionalmente 3–5 filas de muestra **solo si el usuario lo activa**.
4. La *redaction layer* elimina literales, correos, teléfonos y patrones PII (crate `regex` + reglas por tipo de columna).
5. Se muestra una **vista previa exacta** del payload antes de enviarlo (primera vez por conexión).
6. El proveedor genera SQL estructurado (no texto libre).
7. Se valida sintáctica y semánticamente contra el esquema; si falla, se reintenta con el error.
8. Se ejecuta solo con confirmación del usuario si no es SELECT.
9. Se anota en el registro: pregunta, payload enviado (o su hash), SQL y resultado
   de la ejecución.

### Modos de privacidad (configurables por conexión y por organización)
| Modo | Qué sale de la máquina | Uso típico |
|---|---|---|
| Off | Nada | Empresas reguladas |
| Local | Nada (modelo en la máquina vía Ollama) | Datos sensibles, sin costo por token |
| Cloud BYO key | Esquema + pregunta (+ muestras si se activa) | Analista individual |
| Gateway empresa | Igual, pero a un endpoint corporativo con logging | Compra enterprise |

### Funciones de IA priorizadas
El orden de implementación es el de gobernanza, no el de demo:

1. Política + vista previa + registro (sin esto no se activa ningún proveedor).
2. Explicar consulta (onboarding y revisión; menos riesgo de alucinación).
3. Corregir error de ejecución (alto ahorro de tiempo).
4. NL → SQL con contexto de esquema.
5. Ranking de tablas relevantes con evidencia.
6. Optimizar consulta (índices, joins, subconsultas).
7. Documentar tablas/columnas a partir de esquema y uso.
8. Sugerir gráfica a partir del resultado.

### Implementación en Rust
- `AiProvider` como trait; un módulo por proveedor (`openai`, `anthropic`, `azure`, `ollama`).
- `reqwest` con streaming SSE; chunks reenviados a la UI por `Channel`.
- Prompts versionados en archivos; el benchmark corre con `cargo test --features eval`.
- Caché local de embeddings de esquema en SQLite para no reindexar en cada consulta.

### Evaluación (no lanzar IA sin esto)
- **Benchmark propio:** 100 preguntas sobre 3 esquemas reales (e-commerce, SaaS, finanzas), con respuesta SQL esperada.
- **Métricas:** execution accuracy (resultado igual), column hallucination rate (<2%), latencia p95 (<5 s), costo por consulta, tasa de aceptación.
- **Regresión:** correr el benchmark en CI ante cada cambio de prompt/modelo.
- **Human eval:** 20 consultas reales por release revisadas por 2 analistas.

---

## 7. Seguridad y requisitos empresariales

- Credenciales en `keyring`; cifrado en reposo de la base local con SQLCipher.
- Tauri 2 `capabilities`/ACL: solo los comandos necesarios, sin plugin de shell ni acceso remoto.
- CSP estricta; sin contenido remoto ni navegación fuera de la app.
- Soporte de proxy corporativo y CA personalizada con `rustls`.
- **Registro de auditoría local exportable** (quién, qué conexión, qué consulta,
  qué se envió a la IA, cuándo) en un formato estable, documentado, encadenado
  por SHA-256 y anclado con checkpoints Ed25519 verificables fuera de la máquina.
- **Política de IA firmada** (Ed25519) que la app verifica al arrancar: modo
  permitido, hosts, proveedor, si se permiten muestras y si se puede desactivar.
- Políticas por archivo/gestión (MDM-friendly): hosts permitidos, IA on/off,
  read-only forzado, gateway obligatorio.
- `cargo-audit` y `cargo-deny` en CI; SBOM generado en cada release.
- Firma de código y notarización; verificación de integridad de actualizaciones con minisign.
- Documento de seguridad público + cuestionario de seguridad listo para procurement.

**Checklist para la conversación con TI** (si no se puede responder «sí» a todas,
la versión Team no está lista):

- [ ] ¿Se puede bloquear todo proveedor externo con una política y comprobarlo?
- [ ] ¿Se puede ver el payload exacto que se envió en una sesión pasada?
- [ ] ¿El registro es exportable sin acceso a la base de datos?
- [ ] ¿Está claro qué se ejecutó y con qué credenciales?
- [ ] ¿La app falla cerrada si la política no se puede verificar?

---

## 8. Roadmap por fases

> Sin fecha límite dura. Duraciones estimadas para **1 desarrollador full-time con experiencia en Rust**; con 2 devs se comprimen ~40%.

### Fase 0 — Descubrimiento y validación (2–3 semanas)
**Objetivo:** confirmar el dolor, el comprador y el willingness-to-pay antes de
invertir más en producto.
- 6–8 entrevistas en profundidad con el guion de
  [`docs/GUION-ENTREVISTAS.md`](./docs/GUION-ENTREVISTAS.md) (no 15 llamadas
  superficiales).
- Teardown de competidores con fecha y precio: DBeaver, DataGrip, TablePlus,
  Navicat, pgAdmin y **SqlKit** (el competidor más directo).
- Validar específicamente: ¿la gobernanza de IA bloquea compras? ¿Quién firma?
  ¿Cuánto vale el problema al año?
- Landing + waitlist + 5–10 design partners comprometidos.
**Salida:** informe con hipótesis confirmadas/refutadas y lista de partners. Si la
gobernanza no aparece como dolor, reescribir el posicionamiento antes de seguir.

### Fase 1 — Definición y arquitectura (1–2 semanas)
- Personas, alcance MVP congelado, criterios de aceptación.
- **Modelo de gobernanza:** formato de política, campos del registro, qué se
  considera «fallar cerrado».
- Decisiones de stack, workspace Rust y modelo de privacidad.
- Repositorio, CI, `clippy`/`fmt`/`audit`, firma de código y pipeline de releases.
- Prototipo de UI de los 3 flujos críticos: conectar, entender esquema, pedir con IA
  y exportar el registro.
**Salida:** spec del MVP + arquitectura aprobada + repo Tauri empaquetado y firmado.

### Fase 2 — Spike técnico (4–5 semanas, parcialmente hecho)
**Objetivo:** matar los riesgos técnicos antes del grueso del trabajo.
- [x] `sqlx` contra Postgres: conectar, ejecutar, cancelar, streaming por `Channel`.
- [x] Monaco con autocompletado desde `information_schema`.
- [x] Grid virtualizado.
- [x] `keyring` + perfiles en SQLite.
- [x] **Gobernanza de IA (cortes 1, 2 y 3):** política por perfil, vista previa
  con huella, redacción, confirmación, registro JSONL encadenado y verificable,
  checkpoints firmados con Ed25519, anclaje externo, clave del proveedor en el
  llavero y proveedores Ollama/OpenAI-compatible + `echo`.
- [ ] Túnel SSH con `russh`.
- [ ] Muestras por tabla con `LIMIT` y redacción por celda.
- [ ] Política de organización firmada y bloqueo al arrancar.
- [ ] Anclaje automático de la última huella en un destino externo.
- [ ] Prueba de IA contra Ollama y PostgreSQL reales (hoy: servidores HTTP
  simulados y proveedor `echo`).
- [ ] Medir: tiempo de arranque, RAM con 1M filas, latencia de autocompletado,
  tamaño del binario.
**Salida:** prototipo funcional + informe de riesgos resueltos.

### Fase 3 — MVP (10–14 semanas)
- Implementar el alcance del MVP de la sección 4, **solo PostgreSQL**.
- Tests de integración con `testcontainers-rs` (Postgres).
- Beta interna con datos sintéticos y esquemas reales anonimizados.
- Demo de gobernanza de 10 minutos: aplicar política, bloquear proveedor, exportar
  registro.
**Salida:** build instalable para macOS y Windows, con onboarding y telemetría opt-in.

### Fase 4 — Beta privada (4–6 semanas)
- 10 design partners usan la app a diario.
- Instrumentación: activación, retención, uso de IA, políticas aplicadas, errores.
- Iteración semanal; cerrar brechas de UX y de comprensión de esquema.
- Benchmark de IA v1 y ajuste de prompts.
**Salida:** 60% de retención semanal en beta, NPS > 30, 0 incidentes de seguridad,
y al menos 3 equipos que hayan aplicado una política real.

### Fase 5 — v1.0 de pago (10–14 semanas)
- **Gobernanza de equipo:** política firmada, gateway, auditoría exportable,
  bloqueo de configuraciones no aprobadas.
- Licenciamiento offline, snippets compartidos, gráficas básicas.
- Documentación, sitio web, precios, soporte, cuestionario de seguridad.
- Proceso de release estable + canal beta.
- MySQL, SQL Server, Snowflake y BigQuery quedan para después: no entran por
  simetría, solo con demanda pagada.
**Salida:** producto vendible con contrato de soporte y página de seguridad.

### Fase 6 — Escala y enterprise (continuo)
- SSO, gateway de IA corporativo, despliegue MDM.
- Integraciones (dbt, Git, catálogo).
- Programa de partners y expansión a Linux.

---

## 9. Backlog priorizado (épicas)

| # | Épica | Fase | Prioridad | Estimación |
|---|---|---|---|---|
| 1 | Gestor de conexiones + `keyring` + SSL/SSH | MVP | P0 | 2,5 sem |
| 2 | Introspección y explorador de esquema | MVP | P0 | 2 sem |
| 3 | Editor SQL + autocompletado + formato | MVP | P0 | 3 sem |
| 4 | Motor de consultas + cancelación + streaming | MVP | P0 | 3 sem |
| 5 | Grid de resultados + exportación | MVP | P0 | 2 sem |
| 6 | Historial + consultas guardadas | MVP | P1 | 1 sem |
| 7 | **Política de IA por perfil (off/local/gateway/cloud)** | MVP | P0 | 2 sem |
| 8 | **Vista previa de payload + redacción** | MVP | P0 | 1,5 sem |
| 9 | **Registro de IA y ejecución, exportable** | MVP | P0 | 2 sem |
| 10 | Capa IA: explicar + corregir + NL→SQL | MVP | P0 | 4 sem |
| 11 | Ranking de tablas relevantes con evidencia | MVP | P1 | 2 sem |
| 12 | Avisos de riesgo de consulta | MVP | P1 | 1,5 sem |
| 13 | Empaquetado, firma y auto-update | MVP | P0 | 1,5 sem |
| 14 | Onboarding + telemetría opt-in | MVP | P1 | 1 sem |
| 15 | **Política firmada + bloqueo de configuración** | v1 | P0 | 2 sem |
| 16 | **Gateway IA empresarial (Azure/Vertex/Bedrock)** | v1 | P0 | 3 sem |
| 17 | Licenciamiento offline + portal | v1 | P0 | 2 sem |
| 18 | Snippets de equipo (export/import firmado) | v1 | P1 | 2 sem |
| 19 | Gráficas sobre resultados | v1 | P1 | 2 sem |
| 20 | MySQL (solo con demanda pagada) | v2 | P2 | 3 sem |
| 21 | SQL Server / Snowflake / BigQuery | v2 | P2 | 6 sem |

**Regla de priorización:** nada entra al MVP si no ayuda a *conectar → entender →
consultar → revisar → demostrar control*. La cobertura de motores no es una
prioridad: es una consecuencia de la demanda.

---

## 10. Métricas de éxito

### Activación (primeras 24 h)
- % que conecta una BD en <5 min.
- % que ejecuta su primera consulta en <10 min.
- % que entiende el esquema (abre el explorador o pide una explicación) en la
  primera sesión (objetivo >50%).
- % que usa IA en la primera sesión (objetivo >40%), separando local de cloud.

### Retención y uso
- Retención semanal de analistas activos (objetivo beta: >60%).
- Consultas por usuario/semana.
- Sesiones por semana y duración.
- Tasa de aceptación de sugerencias IA (>30%).
- Consultas guardadas y reutilizadas.
- % de sesiones con política de IA aplicada y sin avisos de configuración.

### Gobernanza (las métricas que justifican el plan Team)
- % de equipos que aplican una política distinta de «todo permitido».
- % de sesiones con IA en modo local o gateway.
- Nº de registros exportados por equipo/mes.
- Tiempo medio de una demo de gobernanza (objetivo <10 min).
- Nº de bloqueos de proveedor o configuración no aprobada.

### Calidad
- Crash-free sessions >99.5%.
- p95 de overhead de ejecución (sin contar la BD) <300 ms.
- Execution accuracy de IA >80% en el benchmark.
- Tasa de alucinación de columnas <2%.
- RAM en reposo <150 MB; arranque <1,5 s.

### Negocio
- Waitlist → beta: >30%.
- Beta → pago: >15%.
- CAC y churn mensual (<3% objetivo).
- NPS >40 en v1.
- % de ingresos que vienen de Team/Enterprise (objetivo v1: >40%).

---

## 11. Riesgos y mitigaciones

| Riesgo | Prob. | Impacto | Mitigación |
|---|---|---|---|
| **SqlKit (open source, Rust+Tauri, 70+ motores) madura y añade gobernanza** | Media-alta | Alto | Elegir un nicho y ganar ahí; vender gobernanza y flujo, no stack ni cobertura; velocidad de iteración. |
| **El suelo de precio es cero (DBeaver, pgAdmin, DataGrip no comercial)** | Alta | Alto | No cobrar por el editor; cobrar por política, auditoría, gateway y soporte de equipo. |
| Drivers empresariales (Kerberos, SSO, MFA) poco maduros en Rust | Media | Medio | Postgres es el único motor del MVP; los demás solo con demanda pagada. |
| Diferencias de WebView (WKWebView / WebView2 / WebKitGTK) | Media | Medio | Matriz de smoke tests en los 3 SO; probar Monaco y grid temprano; fallback de renderizado. |
| Curva de Rust y velocidad de iteración | Media | Medio | Núcleo pequeño con traits estables; UI en TS; pair programming y documentación interna. |
| Tiempos de compilación | Media | Bajo | Workspace por crates, `cargo check` en el loop, `sccache` en CI. |
| Madurez/cambios de crates (Tauri, sqlx, rustls) | Media | Medio | Versiones fijadas, `cargo-deny`, tests de integración; actualizar por release, no a diario. |
| IA imprecisa o alucina columnas | Alta | Alto | Validación contra esquema + benchmark + reintento con error + mostrar confianza; nunca ejecutar sin confirmar. |
| Incidente de seguridad con credenciales | Media | Muy alto | `keyring`, cero credenciales en WebView/logs, `cargo-audit`, pentest antes de v1. |
| **La gobernanza no es un dolor real (hipótesis nuestra)** | Media | Muy alto | Validarla en Fase 0 antes de construirla; si no aparece, reescribir el posicionamiento. |
| Scope creep hacia BI o hacia cobertura de motores | Alta | Medio | No-goals explícitos; revisión de alcance en cada fase. |
| Distribución y firma en Windows/macOS | Media | Medio | Resolver en Fase 1; certificados y notarización tempranos. |
| Modelo de negocio (disposición a pagar) | Media | Alto | Validar precio en Fase 0 con 10 partners; tier gratuito generoso. |

---

## 12. Equipo y costos estimados

### Equipo mínimo
| Rol | Dedicación | Nota |
|---|---|---|
| Full-stack/desktop (tú) | 1.0 | Rust + Tauri + React; experiencia previa en Rust recomendada. |
| Diseño de producto/UX | 0.2–0.3 | Puede ser freelance por fase. |
| Data/AI engineer | 0.3 | Benchmark, prompts, evaluación. |
| QA manual | 0.2 | Beta y matriz de drivers. |

### Costos anuales aproximados (solo dev)
| Concepto | Costo |
|---|---|
| Apple Developer Program | ~US$99 |
| Certificado de firma Windows (EV) | ~US$300–500 |
| CI (GitHub Actions) | US$0–50/mes |
| Sentry + PostHog | US$0–50/mes |
| APIs de IA para desarrollo/eval | US$50–200/mes |
| Dominio, landing, correo | ~US$100/año |
| **Total** | **< US$1.500/año** |

### Tiempo estimado a v1.0
- 1 dev **con experiencia en Rust**: **7–10 meses**.
- 1 dev **aprendiendo Rust**: **10–14 meses**.
- 2 devs: **4–6 meses**.
- Con diseñador y QA parciales: **4–5 meses** (2 devs).

> Comparado con Electron, Rust/Tauri suma ~2–4 semanas al MVP por drivers y WebView, pero reduce tamaño, RAM y superficie de ataque. La gobernanza añade ~3–4 semanas frente al plan anterior, compensadas con creces al no construir MySQL, SQL Server, Snowflake ni BigQuery en v1.

---

## 13. Próximos 14 días (arranque concreto)

> El esqueleto técnico y **tres cortes de gobernanza** ya existen (conexión,
> esquema, streaming, cancelación, Monaco, grid, llavero, política por perfil,
> vista previa con huella, registro JSONL encadenado, verificación y checkpoints
> Ed25519). El cuello de botella ya no es el código: es validar el posicionamiento
> y cerrar los huecos que separan el esqueleto de la v1.

1. **Día 1–2:** reclutar 6–8 analistas con el filtro del
   [`guion`](./docs/GUION-ENTREVISTAS.md); fijar incentivo y consentimiento.
2. **Día 3–6:** 4 entrevistas + teardown práctico de DBeaver, DataGrip y **SqlKit**
   (instalarlo, conectar un esquema real, probar su IA y anotar fricción).
3. **Día 7–8:** sintetizar; responder explícitamente: ¿la gobernanza de IA bloquea
   compras? ¿quién firma? ¿qué precio ancla aparece?
4. **Día 9–10:** si el dolor se confirma, congelar el alcance del MVP v0.3 y el
   formato de política y registro de auditoría.
5. **Día 11–14:** si el dolor se confirma, cerrar el siguiente corte técnico:
   - muestras por tabla con `LIMIT` y redacción por celda,
   - política de organización firmada (Ed25519) con la clave pública de los
     checkpoints y bloqueo al arrancar,
   - anclaje automático de la última huella en un destino externo (S3, SIEM),
   - prueba end-to-end con PostgreSQL y Ollama reales.
6. **En paralelo:** landing con waitlist, 5 design partners y certificados de firma.

**Criterio de continuar:** al menos 4 de 8 analistas describen la fricción sin que
la nombres, y al menos 3 de 8 (o su responsable) mencionan seguridad/gobernanza
como condición de compra. Si no se cumple, no se sigue construyendo gobernanza a
ciegas: se reescribe el posicionamiento.

---

## 14. Preguntas abiertas

- ¿El primer mercado es LatAm, España o global? Afecta precios, soporte e idioma.
- **¿La gobernanza de IA es un dolor real o una hipótesis nuestra?** Lo responde la
  Fase 0, no una reunión interna.
- ¿Quién firma en una empresa de 500–5.000 empleados: el líder de datos, TI o
  compras centrales? Cambia el mensaje y el precio.
- ¿Hay acceso a un esquema real de empresa para el benchmark de IA?
- ¿El fundador programa a tiempo completo o es un proyecto paralelo?
- ¿Se busca inversión o bootstrapping? Cambia el ritmo y el alcance de v1.
- ¿Hay requisitos regulatorios concretos (GDPR, HIPAA, SOC 2) en los primeros clientes?
- ¿El equipo tiene experiencia previa en Rust y en Tauri? Define el cronograma real.

---

## Anexo — Ruta reducida si es un proyecto académico

Si el objetivo es entregar un proyecto de curso en lugar de un producto comercial:
1. Alcance: Postgres únicamente, conexión local, editor + ejecución + grid + historial.
2. Stack: Tauri 2 + Rust (`sqlx`, `keyring`) + React + Monaco.
3. IA: solo NL→SQL con API key propia y sin redacción avanzada (documentar la limitación); la gobernanza se puede simular con un selector de modo y un registro local.
4. Entrega: app Tauri empaquetada + informe de arquitectura + benchmark de 20 preguntas.
5. Tiempo: 6–8 semanas; sin firma de código ni auto-update.
6. Valor académico: demostrar separación WebView/núcleo, seguridad de credenciales con `keyring`, streaming por canales, cancelación de consultas, y una capa de política que decida qué se envía a la IA.
