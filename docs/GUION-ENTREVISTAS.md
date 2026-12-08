# Guion de entrevistas — IDE SQL con asistencia IA

**Objetivo:** validar si el dolor existe, cómo se resuelve hoy y si alguien pagaría
por una herramienta de escritorio con IA *antes* de invertir más en el producto.

**Decisiones que informa**

1. ¿El problema principal es escribir SQL, entender datos ajenos, revisar el trabajo
   de otros o gobernar el acceso?
2. ¿La IA es un factor de compra o un adorno que se prueba y se abandona?
3. ¿Qué frena la adopción en una empresa mediana/grande: precio, seguridad,
   proveedor cloud, instalación o hábito?
4. ¿Cuál es el precio ancla y quién firma?

**Regla de oro:** entrevistamos para **entender**, no para vender. Nada de demo ni
de describir la solución antes del cierre.

---

## 1. Perfil a reclutar

Busca 6–8 personas, no 20. La calidad de la muestra importa más que el volumen.

| Criterio | Incluir | Evitar |
|---|---|---|
| Rol | Analista de datos, analytics engineer, BI/insights, data analyst embebido en negocio | DBA puro, ingeniero de plataforma, estudiante |
| Empresa | 200–5.000 empleados, con datos en Postgres/MySQL/SQL Server y algo de nube | Startups de 5 personas, FAANG |
| Uso de SQL | ≥3 días por semana, consultas propias (no solo dashboards) | Quien solo consume dashboards |
| Herramientas | Mezcla: DBeaver, DataGrip, TablePlus, pgAdmin, VS Code, notebooks | Solo una herramienta |
| IA | Mezcla: usuarios entusiastas, escépticos y bloqueados por políticas | Solo entusiastas |

**Filtro telefónico (2 minutos):** "¿Cuándo fue la última vez que escribiste una
consulta SQL tú mismo? ¿Qué herramienta abriste? ¿Quién te dio acceso a esa base?"

Si no recuerda una consulta concreta de las últimas dos semanas, no es el perfil.

**Reclutamiento:** comunidades de datos locales, LinkedIn, clientes de consultoras,
referidos de la propia red. Incentivo de 40–60 € o donación equivalente. Evita
reclutar solo de tu red inmediata: sesga hacia gente que ya te quiere complacer.

---

## 2. Logística

- 35–40 minutos, videollamada, cámara opcional.
- Grabar solo con consentimiento explícito; si dice no, tomar notas en vivo.
- Pedir permiso para mirar su pantalla **compartiendo ellos** (no tomar control).
- Empezar avisando: "No hay respuestas correctas. No vengo a vender nada; estoy
  intentando entender cómo trabajáis de verdad."
- Una persona modera, otra toma notas si es posible. Nunca dos moderadores
  hablando.

**Consentimiento mínimo:** uso interno de la grabación, sin atribución nominal en
materiales, derecho a parar o borrar en cualquier momento.

---

## 3. Reglas para el entrevistador

1. **Pregunta por el pasado, no por el futuro.** "¿Qué hiciste la última vez?" gana
   a "¿usarías una función que...?".
2. **Pide la anécdota completa.** Fecha, objetivo, herramienta, pasos, quién más
   intervino, cuánto tardó, qué salió mal.
3. **No aceptes generalidades.** Ante "a veces es lento", responde "cuéntame la
   última vez".
4. **Silencio incómodo = oro.** Deja tres segundos después de cada respuesta.
5. **Profundiza tres veces.** "¿Por qué?", "¿qué pasó después?", "¿cómo lo resolviste?".
6. **No valides.** Nada de "qué buena idea" ni "eso lo arreglamos nosotros".
7. **No preguntes por el precio al principio.** Antes, el coste actual del problema.

---

## 4. Guion (40 minutos)

### Apertura (3 min)

- Preséntate en una frase, sin cargo comercial.
- Explica el objetivo: entender su día a día con SQL.
- Consentimiento de grabación y confidencialidad.
- "¿Te parece bien que empecemos por la última consulta que escribiste?"

### Bloque 1 — Contexto y flujo real (10 min)

1. Cuéntame tu rol y para qué equipo trabajas. ¿Quién consume lo que produces?
2. ¿Qué herramientas tienes abiertas un día normal? ¿Cuál usas para SQL?
3. Recuérdame la última consulta que escribiste que no fuera trivial.
   - ¿Qué querías responder?
   - ¿De dónde salió el esquema? ¿Cómo supiste qué tablas usar?
   - ¿La escribiste desde cero, la copiaste, la generó alguien?
   - ¿Cuánto tardaste? ¿Dónde se atascó?
   - ¿Qué hiciste con el resultado? ¿Lo pegaste en un Excel, un Slack, un dashboard?
4. ¿Quién más toca esa consulta después? ¿Cómo la comparte o la revisa?
5. ¿Cuántas bases distintas tocas en una semana? ¿Cambias de motor?

### Bloque 2 — Fricciones y coste actual (10 min)

6. Cuéntame la última vez que perdiste más de una hora por una consulta.
   ¿Qué falló: sintaxis, esquema, permisos, rendimiento, datos?
7. ¿Qué haces cuando no entiendes una tabla o una columna? ¿A quién preguntas?
8. ¿Has lanzado alguna vez una consulta que no debías? ¿Qué pasó?
   (Buscar: producción, bloqueos, coste, datos sensibles.)
9. ¿Cómo evitas tocar producción por error? ¿Réplica, solo lectura, permisos,
   revisión, miedo?
10. Cuando una consulta tarda, ¿qué haces? ¿Esperas, la paras, la reescribes?
11. ¿Cómo explicas el resultado a alguien que no es técnico? ¿Capturas, exportas,
    reconstruyes en una hoja?
12. ¿Qué parte del trabajo te resulta más tediosa: explorar el esquema, escribir
    joins, depurar, formatear, documentar, repetir consultas?

### Bloque 3 — IA, confianza y seguridad (8 min)

13. ¿Has usado IA para SQL? ¿Con qué herramienta y para qué?
14. Cuéntame un caso en el que la IA acertó y otro en el que falló.
15. Cuando falla, ¿cómo te das cuenta? ¿Qué compruebas antes de ejecutar?
16. ¿Qué datos o consultas **no** enviarías a un servicio externo? ¿Por qué?
17. Si la IA pudiera correr en tu portátil sin enviar nada fuera, ¿cambiaría tu
    respuesta? ¿Qué te haría desconfiar igualmente?
18. ¿Qué tendría que hacer una herramienta para que la recomendaras a un colega?
19. ¿Qué te haría dejar de usarla al segundo día?

### Bloque 4 — Compra y alternativas (6 min)

20. ¿Quién paga las herramientas de datos en tu empresa? ¿Tú, tu manager, TI,
    compras centrales?
21. ¿Qué habéis evaluado o descartado en los últimos dos años? ¿Por qué?
22. ¿Qué pasa si quieres instalar una herramienta de escritorio nueva? ¿Hay
    revisión de seguridad, licencias, antivirus, lista blanca?
23. Si esta herramienta costara lo mismo que una licencia de DBeaver/DataGrip,
    ¿quién tendría que aprobarlo? ¿Qué preguntarían?
24. ¿Qué presupuesto anual por analista te parecería razonable, y cuál te parecería
    caro? (Preguntar después de haber cuantificado el tiempo perdido.)
25. ¿Qué te haría elegir una licencia perpetua frente a una suscripción?

### Cierre (3 min)

26. ¿Hay algo importante que no te haya preguntado?
27. ¿Conoces a alguien con un trabajo parecido a quien merezca la pena escuchar?
28. ¿Puedo escribirte si me surge una duda concreta al sintetizar?

---

## 5. Sondas (usar cuando la respuesta es corta)

- "¿Por qué?"
- "¿Qué pasó después?"
- "¿Cómo lo resolviste esa vez?"
- "¿Quién más estaba involucrado?"
- "¿Cuánto tiempo te costó, aproximadamente?"
- "¿Eso pasa siempre o fue una excepción?"
- "¿Qué harías distinto si volvieras a empezar?"
- "¿Me enseñas cómo lo haces ahora?" (compartir pantalla)
- "¿Qué querías decir con 'lento'?" (concretar adjetivos)

---

## 6. Señales: dolor real vs cortesía

| Señal fuerte | Señal débil |
|---|---|
| Anécdota concreta, con fecha y nombres | Opinión general ("sería útil") |
| Ya paga o improvisa una solución (scripts, Excel, extensión) | "Estaría bien tenerlo" |
| Menciona el problema sin que preguntes | Solo lo menciona al insistir |
| Sabe cuánto cuesta el problema (horas, errores) | No ha medido nunca el impacto |
| Ha evaluado y descartado alternativas | No conoce el mercado |
| Restricciones concretas de seguridad | "Depende" sin ejemplos |

**Umbral de decisión:** si menos de 4 de 8 personas describen la misma fricción
*sin que la nombres*, no es un problema lo bastante grande para un producto nuevo.
Si 6 de 8 mencionan gobernanza/seguridad como bloqueo de la IA, ese es el
posicionamiento, no una feature secundaria.

---

## 7. Síntesis (el mismo día)

Rellena una fila por entrevista:

| Campo | Qué anotar |
|---|---|
| Perfil | Rol, empresa, tamaño, motores |
| Herramienta actual | Nombre, versión si la sabe, por qué la usa |
| Consulta narrada | Una frase + pasos + tiempo |
| Fricción principal | En sus palabras, no en las tuyas |
| Coste | Horas/semana o incidente concreto |
| IA | Usa / probó y abandonó / bloqueado por política |
| Restricción | Qué no puede enviar fuera, quién aprueba |
| Alternativas | Qué evaluó y por qué descartó |
| Precio | Ancla mencionada, quién firma |
| Cita literal | Una frase que puedas reutilizar sin atribuir |

Después agrupa por tema y cuenta **cuántas personas independientes** lo mencionan.
Una idea repetida por el mismo perfil no es un patrón; dos perfiles distintos sí.

**Entregable:** una página con los tres hallazgos que cambian el plan, las citas que
los sostienen y las dos cosas que dejamos de asumir.

---

## 8. Versión corta (15 minutos)

Para una primera llamada o un cliente con poco tiempo:

1. ¿Cuál es tu rol y qué herramienta abres para SQL? (2 min)
2. Cuéntame la última consulta que te costó más de lo esperado. (5 min)
3. ¿Qué haces cuando no entiendes el esquema? (2 min)
4. ¿Usas IA para SQL? ¿Qué te frena? (3 min)
5. ¿Quién decide comprar herramientas como esta y qué preguntaría? (2 min)
6. ¿A quién más debería escuchar? (1 min)

No sustituye a la entrevista completa: sirve para decidir a quién merece la pena
entrevistar en profundidad.
