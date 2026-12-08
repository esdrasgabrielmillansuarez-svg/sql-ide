# Análisis competitivo — IDE SQL de escritorio con asistencia IA

**Fecha de corte:** 7 de diciembre de 2026.
**Pregunta que responde:** ¿dónde puede ganar un IDE SQL de escritorio nuevo, con IA,
vendido a analistas de empresas medianas y grandes?

**Nota sobre precios:** son precios de lista en USD, sin impuestos, consultados en
páginas oficiales o en verificadores que citan la página del proveedor con fecha.
Los precios cambian y las promociones también; antes de decidir nada hay que
revisar la página del proveedor el día de la compra. Cada cifra lleva su fuente al
final.

---

## 1. Resumen ejecutivo

1. **La categoría está llena y el suelo de precio es cero.** DBeaver Community es
   gratis y open source; DataGrip es gratis para uso no comercial desde octubre de
   2025; pgAdmin es gratis. Un editor SQL «bonito con chat» no es una propuesta de
   valor en 2026.
2. **La IA ya no diferencia por sí sola.** DataGrip, DBeaver, Navicat, TablePlus,
   Beekeeper, Chat2DB, SqlKit y Rowpilot tienen generación de SQL, explicación o
   agentes. La IA es una casilla, no un producto.
3. **El hueco real es la gobernanza de esa IA en el escritorio del analista:**
   qué sale de la máquina, con qué credenciales, qué se audita, quién aprueba el
   proveedor de modelo y cómo se demuestra que una consulta no tocó producción.
   Casi todos los incumbentes añaden IA *encima* de una herramienta pensada para
   desarrolladores o DBA; ninguno vende la gobernanza como eje principal.
4. **El competidor más incómodo es SqlKit:** open source, Apache-2.0, Rust + Tauri
   v2, 70+ motores, estudio de datos agéntico, MCP y claves propias. Publicado en
   enero de 2026. Nuestra supuesta ventaja técnica (Rust/Tauri, binario pequeño,
   sin Electron) ya está ocupada.
5. **Consecuencia:** no competir por cobertura de motores ni por «el mejor editor».
   Competir por **un flujo de analista** (entender un esquema ajeno, escribir una
   consulta defendible, revisarla y compartirla) con **gobernanza de IA y datos
   como producto**, empezando por PostgreSQL.

---

## 2. Mapa del mercado

Cuatro capas, con compradores distintos:

| Capa | Ejemplos | Quién paga | Qué compra |
|---|---|---|---|
| Cliente SQL universal | DBeaver, DataGrip, Navicat, TablePlus, pgAdmin | Desarrollador o su manager | Productividad individual y cobertura de motores |
| Cliente SQL con IA «nativa» | SqlKit, Rowpilot, Chat2DB, Beekeeper, AI2SQL | Analista o equipo pequeño | Escribir SQL más rápido sin salir de la herramienta |
| IDE en la nube / colaborativo | DBeaver Team Edition, CloudBeaver, Hex | TI / plataforma de datos | Acceso centralizado, permisos, historial compartido |
| BI y notebooks | Hex, Metabase, ThoughtSpot, Databricks Genie | Negocio / data team | Respuestas y dashboards, no edición de SQL |

Nuestro producto vive entre la primera y la segunda capa, y quiere vender a la
tercera (equipo/TI) sin construir un servidor. Eso obliga a que la versión de
escritorio sea **autosuficiente y auditable**, no un cliente tonto de un backend
nuestro.

---

## 3. Tabla comparativa

| Herramienta | Modelo | Motores | IA | Precio de lista | Fuerte | Débil frente a nosotros |
|---|---|---|---|---|---|---|
| **DBeaver Community** | Open source (Apache-2.0) | Muchos vía JDBC | Asistente IA en ediciones PRO; Community sin el paquete completo | 0 USD | Gratis, cobertura enorme, comunidad | UI de desarrollador/DBA, IA de pago, gobernanza no es el eje |
| **DBeaver Lite / Enterprise / Ultimate** | Suscripción por usuario | Muchos | Asistente IA, proveedor propio | 113 / 255 / 510 USD año | Ecosistema y funciones DBA | Precio y complejidad; sin foco en analista |
| **DataGrip** | Suscripción; gratis no comercial | 30+ vía JDBC | AI Assistant (JetBrains AI, aparte) | 109 / 87 / 65 USD año (individual); 259 USD org | Editor y refactor muy buenos | Curva de aprendizaje, precio organizativo, IA atada a JetBrains |
| **TablePlus** | Licencia perpetua | Postgres, MySQL, SQL Server, SQLite, Redis, etc. | Limitada | 99 USD (1 equipo), 129 USD (2), 79 USD/asiento equipo | Rápido, nativo, precio simple | Poca profundidad analítica y de gobernanza |
| **Navicat Premium 18** | Suscripción o perpetua | Muchos | IA desde 17.2.2 (NL→SQL, diff, formato) | 999,99 USD/año Enterprise; 1.999 USD perpetua | Funciones de administración y modelado | Precio alto, pesado, orientado a DBA |
| **pgAdmin 4** | Open source | Solo PostgreSQL | No | 0 USD | Primera parte, administración | No es un IDE de analista; sin IA |
| **Azure Data Studio** | Retirado el 28-feb-2026 | SQL Server / Azure | — | — | — | Desaparece: deja usuarios buscando reemplazo |
| **SqlKit** | Open source (Apache-2.0) | 70+ (nativos + JDBC) | Agente, BYO key, MCP | 0 USD (open source) | Tauri+Rust, agéntico, cobertura | Proyecto joven; gobernanza empresarial sin madurar |
| **Rowpilot** | Desktop, planes de pago | Postgres, MySQL, SQLite, DuckDB + ficheros | Agente BYO (Claude, Codex, Ollama…) | No publicado en la página revisada | Local-first, keychain, solo lectura | Cobertura y equipo reducidos |
| **Chat2DB** | Open source + cloud | 30+ | Text-to-SQL | Plan comunitario gratis | Open source, IA integrada | Calidad y gobernanza variables |
| **Beekeeper Studio** | Open source + pago | Postgres, MySQL, SQLite, SQL Server… | IA con controles de PII (pago) | 9 USD/usuario/mes | Precio bajo, controles de PII | No es un IDE profundo |
| **AI2SQL** | SaaS + desktop | 10+ | NL→SQL, lectura de esquema | 9 / 19 / 39 USD/mes | Precio y rapidez | No es un IDE; sin flujo de trabajo completo |
| **Hex** | SaaS | Almacenes y Postgres | Agente y notebooks | 36 USD/editor/mes Pro; 75 Team | Colaboración y narrativa | No es un cliente SQL de escritorio |

---

## 4. Fichas

### DBeaver

El rival a batir en cobertura y en precio. La edición Community es Apache-2.0 y
cubre el trabajo relacional diario; las ediciones PRO son suscripciones por
usuario con nombre (Lite 113 USD/año, Enterprise 255, Ultimate 510). **No venden
licencias perpetuas desde la versión 23.3**: si se deja de pagar, se pierde el
acceso, no solo las actualizaciones. El asistente de IA está en Lite y superiores,
con opción de proveedor propio, incluido Ollama.

**Lectura:** es la opción por defecto de miles de analistas, pero su centro de
gravedad es el desarrollador y el DBA. La IA es un complemento de una herramienta
que ya existía. Su Team Edition exige desplegar un servidor, lo que deja fuera a
equipos que solo quieren escritorio.

### DataGrip

El mejor editor SQL del mercado para quien lo domina. Desde el 1 de octubre de
2025 es **gratis para uso no comercial** (aprendizaje, hobby, open source sin
beneficio, creación de contenido), con licencia de un año renovable y telemetría
obligatoria. Comercial: 109 USD el primer año individual, 87 el segundo y 65 desde
el tercero; 259 USD por usuario y año en organizaciones. El AI Assistant se paga
aparte (JetBrains AI Pro, 10 USD/mes en la página de compra).

**Lectura:** el precio individual es bajo y el gratuito presiona hacia abajo
cualquier propuesta de pago. Su debilidad no es la calidad, es el encaje: asume un
usuario técnico que quiere un IDE, no un analista que quiere respuestas. La IA
depende de un proveedor y de una suscripción adicional, y la gobernanza se resuelve
a nivel de organización, no en la herramienta.

### TablePlus

Licencia perpetua con un año de actualizaciones: 99 USD un equipo, 129 USD dos
equipos, 79 USD por asiento en equipos desde tres. Nativo y rápido. La IA es
limitada y no es el eje.

**Lectura:** marca el ancla psicológica del mercado: «pago una vez y es mío». Un
producto por suscripción tiene que justificar por qué el mantenimiento continuo
(gobernanza, modelos, auditoría) vale más que eso.

### Navicat Premium

La navaja suiza clásica de bases de datos. Premium Enterprise cuesta 999,99 USD al
año o 1.999 USD en perpetua con un año de mantenimiento; Standard 749,99 USD al
año. Añadió IA en la versión 17.2.2 (marzo de 2025): lenguaje natural a SQL,
depuración, revisión con diff.

**Lectura:** precio de empresa grande y funciones de administración. No compite por
el analista que solo quiere consultar y entender. Su IA demuestra que añadir un
chat es fácil; lo difícil es que TI la apruebe.

### pgAdmin 4

Gratuito, oficial de PostgreSQL, orientado a administración. Sin IA.

**Lectura:** es el «suelo» del segmento PostgreSQL. Cualquier usuario de Postgres
puede trabajar gratis; nuestro producto tiene que ser claramente mejor en la tarea
concreta del analista, no en administración.

### Azure Data Studio

**Retirado el 28 de febrero de 2026.** Microsoft empuja a VS Code con la extensión
MSSQL. Deja un hueco real de usuarios de SQL Server/Azure que buscan reemplazo,
pero es un hueco de otro motor: nosotros empezamos por PostgreSQL. Es una
oportunidad de fase 2, no de lanzamiento.

### SqlKit (el competidor a vigilar)

Apache-2.0, Rust + Tauri v2, 70+ motores, «Agentic Data Studio», MCP, claves de
modelo propias, credenciales locales y confirmación de operaciones destructivas.
Publicado en enero de 2026, con cientos de commits y descargas.

**Lectura:** valida la tesis técnica y a la vez la commoditiza. Si nuestro plan era
«Rust + Tauri + IA + MCP», ya existe gratis. La diferencia tendrá que estar en el
producto para analistas y en la gobernanza vendible a TI, no en el stack.

### Rowpilot

Editor SQL de escritorio con agente, ficheros locales (Parquet, CSV, XLSX), DuckDB,
almacenamiento remoto, llavero del sistema y fuentes marcadas como solo lectura.
Apunta al mismo «local-first, tus claves, tus datos».

**Lectura:** confirma que la privacidad local es un ángulo real, y que ya hay
oferta. No basta con decir «no enviamos tus datos»; hay que demostrarlo y
venderlo con controles.

### Hex, Metabase, ThoughtSpot, Databricks Genie

No son clientes SQL: son plataformas de análisis y BI. Hex cobra 36 USD/editor/mes
(Pro) y 75 (Team). Comptien por el presupuesto de «responder preguntas con datos»,
no por el de «editar SQL».

**Lectura:** el enemigo presupuestario a medio plazo no es DBeaver, es la narrativa
de «no necesitas escribir SQL». Nuestro producto debe posicionarse como la
herramienta de quien **sí** escribe SQL y necesita que ese SQL sea correcto,
seguro y explicable.

---

## 5. Qué está commodity

- Resaltado, autocompletado, formateo, historial, exportar CSV, pestañas.
- Chat que genera SQL a partir de una pregunta.
- Conexión a muchos motores vía JDBC.
- Ejecutar y ver resultados en un grid.

Nada de esto sostiene un precio por sí solo en 2026.

---

## 6. Huecos donde sí hay espacio

### 6.1 Gobernanza de IA en el escritorio (el hueco principal)

Ningún competidor vende esto como producto principal. Las preguntas que TI hace y
nadie responde bien en una app de escritorio:

- ¿Qué texto y qué metadatos salen de la máquina cuando el analista pide ayuda?
- ¿Se puede forzar un modelo local o un gateway corporativo y bloquear el resto?
- ¿Queda un registro auditable de qué se preguntó, qué se ejecutó y con qué
  credenciales?
- ¿Se puede demostrar que una sesión fue solo lectura y que no se enviaron filas?
- ¿Quién aprueba el proveedor de modelo y cómo se rota la clave?

**Producto:** política de IA por perfil (off / local / gateway / cloud con clave
propia), vista previa de lo que se enviará, registro local exportable, y un modo
«empresa» que impide configuraciones no aprobadas. Esto se vende a TI, no al
analista, y justifica el precio de Team.

### 6.2 Comprensión de esquema ajeno

El analista de una empresa mediana hereda bases con cientos de tablas sin
documentación. DataGrip y DBeaver muestran el esquema; ninguno responde bien
«¿qué tablas son relevantes para esta pregunta y por qué?» con evidencia. Ahí la
IA aporta valor verificable: ranking de tablas, joins probables, columnas
ambiguas, aviso de duplicados.

### 6.3 Consulta defendible y revisable

Poca gente revisa SQL de analistas. Un flujo ligero —explicar la consulta, señalar
riesgos (falta de filtro, join que multiplica filas, `SELECT *` sobre tabla
grande), comparar el resultado con el de otra versión— diferencia más que otro
tema de color.

### 6.4 Seguridad por defecto demostrable

Solo lectura real (no un checkbox), límite de filas, cancelación, timeout,
credenciales en el llavero, historial sin resultados. Ya lo tenemos construido,
pero **es paridad, no ventaja**: Rowpilot y SqlKit también lo ofrecen. Sirve para
no perder, no para ganar.

### 6.5 Precio simple para equipos pequeños

DBeaver y Navicat empujan a suscripciones anuales; TablePlus ofrece perpetua. Un
equipo de 5–30 analistas que quiere escritorio, no un servidor, tiene un hueco de
empaquetado: licencia de equipo sencilla, sin desplegar infraestructura, con
gobernanza incluida.

---

## 7. Dónde NO competir

- **Cobertura de motores.** SqlKit anuncia 70+; DBeaver, decenas. Perseguir eso
  con un equipo pequeño es una carrera perdida. PostgreSQL primero, MySQL después,
  y solo añadir motores cuando un cliente pague por ellos.
- **Administración de bases de datos.** Backups, réplicas, usuarios, planes de
  ejecución. Es el terreno de pgAdmin, Navicat y DBeaver Enterprise.
- **Modelado ER y migraciones.** Fuera de alcance.
- **BI y dashboards.** Otro comprador y otro presupuesto.
- **«El editor más rápido».** TablePlus y DataGrip ya lo son; el usuario no cambia
  por milisegundos.

---

## 8. Riesgos competitivos

| Riesgo | Probabilidad | Impacto | Mitigación |
|---|---|---|---|
| SqlKit madura y añade gobernanza empresarial | Media-alta | Alto | Elegir un nicho (vertical o flujo) y ganar ahí antes de que lo haga |
| DataGrip gratuito + AI Assistant barato fija el precio a 0 | Alta | Alto | No competir por editor; cobrar por gobernanza, auditoría y flujo de equipo |
| DBeaver añade gobernanza de IA en Team Edition | Media | Alto | Velocidad y foco; integrarse con el gateway del cliente antes |
| Los modelos mejoran y el «text-to-SQL» deja de tener valor | Media | Medio | El valor debe estar en verificación, contexto y control, no en generar texto |
| El comprador exige SOC 2 / ISO antes de comprar | Alta en empresa grande | Alto | Empezar por empresas medianas y por un modo local que reduzca el alcance de la auditoría |
| Un incumbente baja el precio a la mitad | Media | Medio | Precio por equipo con valor claro; no entrar en guerra de precios |

---

## 9. Implicaciones para el producto

Ordenadas por lo que cambia el plan, no por lo fácil que es hacerlas:

1. **Definir el usuario y el trabajo.** «Analista que escribe SQL 3+ días por
   semana en una empresa de 200–5.000 empleados» es el perfil. El trabajo inicial:
   entender un esquema ajeno y producir una consulta defendible.
2. **Convertir la gobernanza de IA en una pantalla, no en una nota al pie.**
   Política por perfil, vista previa de lo que se envía, registro exportable. Es
   lo que se enseña en una demo a TI.
3. **Demostrar el modo local de punta a punta.** Ollama o modelo local, sin red,
   con la misma calidad de flujo. Si el analista tiene que elegir entre privacidad
   y utilidad, pierde la privacidad.
4. **Construir el flujo de revisión.** Explicar, señalar riesgos y comparar dos
   versiones del resultado. Es más defendible que «genera SQL».
5. **Mantener el alcance de motores corto.** PostgreSQL completo y bien hecho;
   MySQL cuando haya demanda pagada. El resto, vía JDBC solo si un cliente lo
   exige.
6. **Medir el tiempo hasta la primera consulta útil** (instalar → conectar →
   entender → ejecutar). Es la métrica que separa una herramienta de analista de
   un IDE de desarrollador.

---

## 10. Implicaciones de precio y empaquetado

Anclas observadas: 0 USD (DBeaver Community, pgAdmin, DataGrip no comercial),
99–129 USD perpetua (TablePlus), 109 USD/año individual (DataGrip), 113 USD/año
(DBeaver Lite), 255 USD/año (DBeaver Enterprise), 999 USD/año (Navicat).

Propuesta coherente con esas anclas:

| Edición | Precio orientativo | Qué incluye | A quién |
|---|---|---|---|
| **Free** | 0 | 1 conexión, solo lectura, IA local, sin equipo | Prueba y adopción individual |
| **Pro** | 8–12 €/mes o 99 €/año | Conexiones ilimitadas, IA con clave propia, historial, exportación | Analista individual |
| **Team** | 20–25 €/asiento/mes | Política de IA, registro exportable, gateway, perfiles compartidos, soporte | Equipo de 5–50 |
| **Enterprise** | A medida | SSO, auditoría avanzada, despliegue interno, SLA | TI / empresa grande |

Reglas:

- El precio de Pro no puede superar el de DataGrip individual (109 USD/año) sin una
  razón visible.
- La diferencia entre Pro y Team debe ser **gobernanza**, no «más conexiones».
- Evitar la perpetua en Pro: el valor continuo (modelos, políticas, auditoría) no
  encaja con pago único. Si se ofrece, que sea una perpetual fallback tras 12
  meses, como hace JetBrains.
- No vender «ilimitado» de IA: el coste del modelo se traslada o se limita.

---

## 11. Qué validar en las entrevistas

Estas son las hipótesis de este análisis que el
[guion de entrevistas](./GUION-ENTREVISTAS.md) debe confirmar o romper:

1. El analista menciona la gobernanza/seguridad **antes** que las funciones.
2. La compra la bloquea TI, no el analista, en empresas de más de 500 empleados.
3. El modo local se percibe como solución, no como versión de segunda.
4. El flujo de revisión (explicar y comparar) se usa de verdad, no solo se celebra.
5. El precio ancla está más cerca de 100 USD/año que de 500.
6. El usuario cambiaría de herramienta por comprensión de esquema, no por editor.

Si 1 y 2 no se cumplen, el posicionamiento «gobernanza para TI» es una hipótesis
nuestra, no un dolor del mercado, y hay que reescribir el plan.

---

## 12. Fuentes

Consultadas el 7 de diciembre de 2026.

- DBeaver, comparativa de ediciones y compra: <https://dbeaver.com/edition/>,
  <https://dbeaver.com/buy/>. Precios de lista verificados el 8-oct-2026 en
  <https://codewithsql.com/sql-tools/dbeaver/pricing>.
- DataGrip, precios y licencia no comercial:
  <https://www.jetbrains.com/datagrip/buy/>. Cifras verificadas el 8-oct-2026 en
  <https://codewithsql.com/sql-tools/datagrip/pricing>.
- TablePlus, precios: <https://tableplus.com/pricing>.
- Navicat Premium, precios: <https://www.navicat.com/en/store/navicat-premium-plan>.
  Lista de precios 2026: <https://www.auroraedtech.com/images/documents/Navicat_Pricebook_2026-09-17.pdf>.
- Navicat AI (17.2.2): <https://www.navicat.com/en/products/query-editing>.
- Azure Data Studio, retirada el 28-feb-2026:
  <https://azure.microsoft.com/en-us/products/data-studio>.
- SqlKit: <https://github.com/geek-fun/sqlkit> y
  <https://www.geekfun.club/blog/introducing-sqlkit>.
- Rowpilot: <https://rowpilot.com/>.
- Beekeeper Studio y comparativa de editores:
  <https://www.aifordatabase.com/blog/best-sql-editors-compared>.
- Hex, precios: <https://hex.tech/pricing/>.
- AI2SQL y generadores: <https://builder.ai2sql.io/blog/best-ai-sql-tools-2026>.
