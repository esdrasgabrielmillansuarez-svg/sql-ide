import { useCallback, useEffect, useState } from "react";
import {
  confirmAi,
  createCheckpoint,
  deleteAiKey,
  deleteCheckpointKey,
  exportAiAudit,
  getAiKeyState,
  getAiPolicy,
  getCheckpointKeyState,
  listAiAudit,
  previewAi,
  runAi,
  setAiKey,
  setAiPolicy,
  setCheckpointKey,
  verifyAiAudit,
  verifyCheckpoint,
} from "../lib/api";
import type {
  AiAuditEntry,
  AiCheckpointKeyState,
  AiCheckpointVerify,
  AiCheckpointView,
  AiKeyState,
  AiMode,
  AiPolicy,
  AiPreview,
  AiRunResult,
  AiVerifyReport,
  Redaction,
} from "../types";

interface Props {
  connectionId: string;
  onUseSql: (sql: string) => void;
}

const MODES: Array<{ value: AiMode; label: string; hint: string }> = [
  {
    value: "off",
    label: "Desactivada",
    hint: "No se envía nada. Es el valor por defecto.",
  },
  {
    value: "local",
    label: "Local (Ollama)",
    hint: "El prompt se queda en esta máquina. Nada sale a Internet.",
  },
  {
    value: "gateway",
    label: "Gateway corporativo",
    hint: "Se envía al proxy aprobado por TI (Azure OpenAI, Vertex, Bedrock…).",
  },
  {
    value: "cloud",
    label: "Cloud (clave propia)",
    hint: "API externa con la clave del usuario. Requiere vista previa.",
  },
];

const ENDPOINT_PLACEHOLDER: Record<AiMode, string> = {
  off: "",
  local: "http://127.0.0.1:11434",
  gateway: "https://ai.tuempresa.com/v1",
  cloud: "https://api.openai.com/v1",
};

const MODEL_PLACEHOLDER: Record<AiMode, string> = {
  off: "",
  local: "llama3.2",
  gateway: "gpt-4o",
  cloud: "gpt-4.1-mini",
};

const EVENT_LABEL: Record<string, string> = {
  preview: "vista previa",
  blocked: "bloqueado",
  sent: "enviado",
  completed: "completado",
  failed: "falló",
};

const KIND_LABEL: Record<string, string> = {
  email: "correos",
  telefono: "teléfonos",
  tarjeta: "tarjetas",
  documento: "documentos",
};

export function AiPanel({ connectionId, onUseSql }: Props) {
  const [policy, setPolicy] = useState<AiPolicy | null>(null);
  const [mode, setMode] = useState<AiMode>("off");
  const [endpoint, setEndpoint] = useState("");
  const [model, setModel] = useState("");
  const [allowSamples, setAllowSamples] = useState(false);
  const [prompt, setPrompt] = useState("");
  const [preview, setPreview] = useState<AiPreview | null>(null);
  const [result, setResult] = useState<AiRunResult | null>(null);
  const [audit, setAudit] = useState<AiAuditEntry[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [exportPath, setExportPath] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [keyState, setKeyState] = useState<AiKeyState | null>(null);
  const [verifyReport, setVerifyReport] = useState<AiVerifyReport | null>(null);
  const [checkpointKey, setCheckpointKeyState] = useState<AiCheckpointKeyState | null>(null);
  const [signingKey, setSigningKey] = useState("");
  const [checkpoint, setCheckpoint] = useState<AiCheckpointView | null>(null);
  const [checkpointInput, setCheckpointInput] = useState("");
  const [expectedPublicKey, setExpectedPublicKey] = useState("");
  const [checkpointVerify, setCheckpointVerify] = useState<AiCheckpointVerify | null>(null);

  const refreshAudit = useCallback(async () => {
    try {
      setAudit(await listAiAudit(12));
    } catch {
      // El registro es opcional para trabajar; el error no bloquea el editor.
    }
  }, []);

  useEffect(() => {
    let alive = true;
    setPreview(null);
    setResult(null);
    setPrompt("");
    setError("");
    setNotice("");
    setExportPath("");
    setPolicy(null);
    setApiKey("");
    setKeyState(null);
    setVerifyReport(null);
    setSigningKey("");
    setCheckpoint(null);
    setCheckpointInput("");
    setExpectedPublicKey("");
    setCheckpointVerify(null);

    getAiPolicy(connectionId)
      .then((saved) => {
        if (!alive) return;
        setPolicy(saved);
        setMode(saved.mode);
        setEndpoint(saved.endpoint ?? "");
        setModel(saved.model ?? "");
        setAllowSamples(saved.allowSamples);
      })
      .catch((cause) => {
        if (alive) setError(String(cause));
      });

    getAiKeyState(connectionId)
      .then((state) => {
        if (alive) setKeyState(state);
      })
      .catch(() => {
        // Sin llavero la app sigue funcionando con la clave de entorno.
      });

    getCheckpointKeyState()
      .then((state) => {
        if (alive) setCheckpointKeyState(state);
      })
      .catch(() => {
        // El anclaje es opcional: sin llavero no se pueden firmar checkpoints.
      });

    void refreshAudit();

    return () => {
      alive = false;
    };
  }, [connectionId, refreshAudit]);

  async function handleSavePolicy() {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const saved = await setAiPolicy(connectionId, {
        mode,
        endpoint: endpoint.trim() || null,
        model: model.trim() || null,
        allowSamples,
      });
      setPolicy(saved);
      setMode(saved.mode);
      setEndpoint(saved.endpoint ?? "");
      setModel(saved.model ?? "");
      setAllowSamples(saved.allowSamples);
      setPreview(null);
      setResult(null);
      setNotice(
        "Política guardada. Las confirmaciones de payload anteriores se revocaron.",
      );
      await refreshAudit();
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function handlePreview() {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      setPreview(await previewAi(connectionId, prompt));
      setResult(null);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function handleSend() {
    if (!preview) return;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      if (preview.requiresConfirmation) {
        await confirmAi(connectionId, preview.payloadHash);
      }
      const run = await runAi(connectionId, prompt);
      setResult(run);
      setPreview({ ...preview, requiresConfirmation: false });
      setNotice("SQL generado. Revísalo antes de ejecutarlo.");
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
      void refreshAudit();
    }
  }

  async function handleExport() {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const path = await exportAiAudit();
      setExportPath(path);
      setNotice("Registro de IA exportado en JSONL.");
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
      void refreshAudit();
    }
  }

  async function handleSaveKey() {
    const value = apiKey.trim();
    if (!value) {
      setError("Escribe la clave del proveedor antes de guardarla.");
      return;
    }

    setBusy(true);
    setError("");
    setNotice("");
    try {
      setKeyState(await setAiKey(connectionId, value));
      setApiKey("");
      setNotice("Clave guardada en el llavero del sistema. No se vuelve a mostrar.");
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function handleDeleteKey() {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      setKeyState(await deleteAiKey(connectionId));
      setApiKey("");
      setNotice("Clave borrada del llavero.");
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function handleVerify() {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      setVerifyReport(await verifyAiAudit());
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveSigningKey() {
    const value = signingKey.trim();
    if (!value) {
      setError("Escribe la clave privada Ed25519 antes de guardarla.");
      return;
    }

    setBusy(true);
    setError("");
    setNotice("");
    try {
      setCheckpointKeyState(await setCheckpointKey(value));
      setSigningKey("");
      setCheckpointVerify(null);
      setNotice("Clave de firma guardada en el llavero. La privada no se vuelve a mostrar.");
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function handleDeleteSigningKey() {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      setCheckpointKeyState(await deleteCheckpointKey());
      setSigningKey("");
      setNotice("Clave de firma borrada del llavero.");
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function handleCreateCheckpoint() {
    setBusy(true);
    setError("");
    setNotice("");
    setCheckpointVerify(null);
    try {
      const created = await createCheckpoint();
      setCheckpoint(created);
      setNotice(
        `Checkpoint firmado con ${created.entries} entrada(s). Archívalo fuera de esta máquina.`,
      );
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function handleVerifyCheckpoint() {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const verified = await verifyCheckpoint(
        checkpointInput,
        expectedPublicKey.trim() || null,
      );
      setCheckpointVerify(verified);
      setNotice("Checkpoint válido: el registro conserva la entrada anclada.");
    } catch (cause) {
      setCheckpointVerify(null);
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  const modeInfo = MODES.find((item) => item.value === mode);
  const dirty =
    !policy ||
    policy.mode !== mode ||
    (policy.endpoint ?? "") !== endpoint.trim() ||
    (policy.model ?? "") !== model.trim() ||
    policy.allowSamples !== allowSamples;

  return (
    <section className="panel ai-panel">
      <h2>
        Asistente IA <span className="muted">gobernanza</span>
      </h2>

      <label className="ai-field">
        Modo permitido
        <select
          value={mode}
          onChange={(event) => {
            setMode(event.target.value as AiMode);
            setPreview(null);
            setResult(null);
          }}
        >
          {MODES.map((item) => (
            <option key={item.value} value={item.value}>
              {item.label}
            </option>
          ))}
        </select>
      </label>
      <p className="hint">{modeInfo?.hint}</p>

      {mode !== "off" && (
        <>
          <label className="ai-field">
            Endpoint
            <input
              type="text"
              value={endpoint}
              placeholder={ENDPOINT_PLACEHOLDER[mode]}
              onChange={(event) => {
                setEndpoint(event.target.value);
                setPreview(null);
              }}
            />
          </label>
          <label className="ai-field">
            Modelo
            <input
              type="text"
              value={model}
              placeholder={MODEL_PLACEHOLDER[mode]}
              onChange={(event) => {
                setModel(event.target.value);
                setPreview(null);
              }}
            />
          </label>
          {(mode === "gateway" || mode === "cloud") && (
            <div className="ai-key">
              <label className="ai-field">
                Clave del proveedor
                <input
                  type="password"
                  value={apiKey}
                  autoComplete="off"
                  spellCheck={false}
                  placeholder={keyState?.stored ? "•••••••• (guardada)" : "sk-…"}
                  onChange={(event) => {
                    setApiKey(event.target.value);
                    setPreview(null);
                  }}
                />
              </label>
              <div className="ai-key-actions">
                <button
                  className="ghost"
                  disabled={busy || !apiKey.trim()}
                  onClick={handleSaveKey}
                >
                  Guardar clave
                </button>
                <button
                  className="ghost"
                  disabled={busy || !keyState?.stored}
                  onClick={handleDeleteKey}
                >
                  Borrar clave
                </button>
              </div>
              <p className={`hint ${keyState?.stored ? "ai-key-ok" : ""}`}>
                {keyState?.stored
                  ? "Clave en el llavero del SO. No se envía al WebView ni se guarda en SQLite."
                  : keyState?.warning ?? "No hay clave guardada para este perfil."}
              </p>
            </div>
          )}
        </>
      )}

      <button className="ghost ai-save" disabled={busy || !dirty} onClick={handleSavePolicy}>
        Guardar política
      </button>

      <p className={`hint ${dirty ? "ai-dirty" : ""}`}>
        {dirty
          ? "Hay cambios de política sin guardar: previsualizar y enviar están bloqueados hasta guardarlos."
          : `Política activa: ${
              policy ? MODES.find((m) => m.value === policy.mode)?.label : "cargando…"
            }. Las filas de muestra quedan desactivadas en esta versión.`}
      </p>

      <label className="ai-field">
        Pregunta en lenguaje natural
        <textarea
          value={prompt}
          placeholder="¿Cuánto vendimos por mes en 2026? Quiero solo pedidos pagados."
          onChange={(event) => {
            setPrompt(event.target.value);
            if (preview) setPreview(null);
          }}
        />
      </label>

      <div className="ai-actions">
        <button
          disabled={busy || dirty || !prompt.trim()}
          onClick={handlePreview}
        >
          {busy ? "Trabajando…" : "Previsualizar payload"}
        </button>
        <button
          className="ghost"
          disabled={busy || dirty || !preview?.allowed}
          onClick={handleSend}
        >
          {preview?.requiresConfirmation ? "Confirmar y enviar" : "Enviar"}
        </button>
      </div>

      {preview && <PreviewCard preview={preview} />}

      {result && (
        <div className="ai-result">
          <div className="ai-result-head">
            <strong>SQL generado</strong>
            <button
              className="ghost"
              onClick={() => {
                onUseSql(result.sql);
                setNotice("SQL copiado al editor.");
              }}
            >
              Usar en el editor
            </button>
          </div>
          <pre className="ai-payload">{result.sql}</pre>
          <span className="hint">
            Destino: {result.destination}
            {result.redactions.length > 0
              ? ` · ${redactionSummary(result.redactions)}`
              : " · sin PII detectada"}
          </span>
        </div>
      )}

      {notice && <div className="notice">{notice}</div>}
      {error && <div className="error-banner">{error}</div>}

      <div className="ai-audit">
        <div className="ai-result-head">
          <strong>Registro</strong>
          <div className="ai-audit-actions">
            <button className="ghost" disabled={busy} onClick={handleVerify}>
              Verificar
            </button>
            <button className="ghost" disabled={busy} onClick={handleCreateCheckpoint}>
              Anclar
            </button>
            <button className="ghost" disabled={busy} onClick={handleExport}>
              Exportar JSONL
            </button>
          </div>
        </div>
        {exportPath && (
          <p className="hint export-path" title={exportPath}>
            {exportPath}
          </p>
        )}
        {verifyReport && (
          <p className={`hint ${verifyReport.valid ? "ai-key-ok" : "ai-dirty"}`}>
            {verifyReport.valid
              ? `Cadena íntegra: ${verifyReport.chained} evento(s) encadenado(s)${
                  verifyReport.legacy > 0
                    ? ` y ${verifyReport.legacy} anterior(es) sin encadenar`
                    : ""
                }.`
              : `Registro alterado en la línea ${verifyReport.brokenAt ?? "?"}: ${
                  verifyReport.reason ?? "la cadena no coincide"
                }.`}
          </p>
        )}
        {checkpoint && (
          <div className="ai-checkpoint">
            <p className="ai-checkpoint-head">
              Ancla firmada · {checkpoint.entries} entrada(s) · {time(checkpoint.createdAt)}
            </p>
            <p className="hint export-path" title={checkpoint.path}>
              {checkpoint.path}
            </p>
            <p className="hint">
              Clave pública: <code>{shortHash(checkpoint.publicKey)}</code>
            </p>
            <details>
              <summary>Ver JSON del checkpoint</summary>
              <pre className="ai-payload">{checkpoint.json}</pre>
              <button
                className="ghost"
                onClick={() => {
                  void copyText(checkpoint.json).then((ok) =>
                    setNotice(
                      ok
                        ? "Checkpoint copiado al portapapeles."
                        : "No se pudo copiar; selecciona el JSON a mano.",
                    ),
                  );
                }}
              >
                Copiar JSON
              </button>
            </details>
          </div>
        )}
        {audit.length === 0 ? (
          <p className="hint">Aún no hay eventos de IA en esta instalación.</p>
        ) : (
          <ul className="audit-list">
            {audit.map((entry, index) => (
              <li key={`${entry.timestamp}-${index}`}>
                <span className={`audit-event event-${entry.event}`}>
                  {EVENT_LABEL[entry.event] ?? entry.event}
                </span>
                <span className="audit-meta">
                  {time(entry.timestamp)} · {entry.destination}
                  {entry.redactions.length > 0
                    ? ` · ${redactionSummary(entry.redactions)}`
                    : ""}
                </span>
                <span className="audit-hash" title={entry.payloadHash}>
                  {entry.payloadHash.slice(0, 12)}…
                </span>
              </li>
            ))}
          </ul>
        )}

        <details className="ai-anchor">
          <summary>Anclaje y clave de firma (TI)</summary>
          <p className="hint">
            La clave privada Ed25519 firma checkpoints del registro. Genérala
            con <code>sqlide-audit keygen</code>; aquí solo se muestra la
            pública. En una organización, firma desde una máquina controlada y
            archiva el checkpoint fuera de ella.
          </p>

          <label className="ai-field">
            Clave privada (hex)
            <input
              type="password"
              value={signingKey}
              autoComplete="off"
              spellCheck={false}
              placeholder={
                checkpointKey?.stored ? "•••••••• (guardada)" : "64 caracteres hex"
              }
              onChange={(event) => setSigningKey(event.target.value)}
            />
          </label>
          <div className="ai-key-actions">
            <button
              className="ghost"
              disabled={busy || !signingKey.trim()}
              onClick={handleSaveSigningKey}
            >
              Guardar clave
            </button>
            <button
              className="ghost"
              disabled={busy || !checkpointKey?.stored}
              onClick={handleDeleteSigningKey}
            >
              Borrar clave
            </button>
          </div>
          <p className={`hint ${checkpointKey?.stored ? "ai-key-ok" : ""}`}>
            {checkpointKey?.stored ? (
              <>
                Guardada. Clave pública:{" "}
                <code>{checkpointKey.publicKey ?? ""}</code>
              </>
            ) : (
              checkpointKey?.warning ?? "No hay clave de firma guardada."
            )}
          </p>

          <label className="ai-field">
            Verificar un checkpoint (JSON)
            <textarea
              value={checkpointInput}
              placeholder='{"version":1,"createdAt":"…","entries":12,…}'
              onChange={(event) => {
                setCheckpointInput(event.target.value);
                setCheckpointVerify(null);
              }}
            />
          </label>
          <label className="ai-field">
            Clave pública esperada (opcional)
            <input
              type="text"
              value={expectedPublicKey}
              spellCheck={false}
              placeholder="hex de 64 caracteres"
              onChange={(event) => setExpectedPublicKey(event.target.value)}
            />
          </label>
          <button
            className="ghost"
            disabled={busy || !checkpointInput.trim()}
            onClick={handleVerifyCheckpoint}
          >
            Verificar ancla
          </button>
          {checkpointVerify && (
            <p className="hint ai-key-ok">
              Válido: {checkpointVerify.entries} de{" "}
              {checkpointVerify.currentEntries} entrada(s) · emitido{" "}
              {time(checkpointVerify.createdAt)}
            </p>
          )}
        </details>
      </div>

      <p className="hint">
        Cloud y gateway usan la clave guardada en el llavero del sistema; si no
        existe, caen a <code>SQLIDE_AI_API_KEY</code> (o{" "}
        <code>OPENAI_API_KEY</code>). Para una demo sin red:{" "}
        <code>SQLIDE_AI_PROVIDER=echo</code>. «Anclar» firma el estado del
        registro con Ed25519; el archivo debe guardarse fuera de esta máquina.
      </p>
    </section>
  );
}

function PreviewCard({ preview }: { preview: AiPreview }) {
  return (
    <div className={`ai-preview ${preview.allowed ? "allowed" : "blocked"}`}>
      <div className="ai-preview-head">
        <strong>{preview.allowed ? "Payload listo" : "Bloqueado por la política"}</strong>
        <span className={`ai-pill ${preview.allowed ? "ok" : "no"}`}>
          {preview.allowed ? preview.mode : "off"}
        </span>
      </div>
      <p className="ai-destination">Destino: {preview.destination}</p>
      {preview.reason && <p className="ai-reason">{preview.reason}</p>}
      <p className="ai-redactions">
        {preview.payload.redactions.length > 0
          ? `Redactado antes de enviar: ${redactionSummary(preview.payload.redactions)}`
          : "Sin datos personales detectados en la petición."}
      </p>
      <p className="hint">
        {preview.requiresConfirmation
          ? "Primera vez con este payload: revísalo y confirma el envío."
          : "Este payload ya fue confirmado para esta conexión."}
      </p>

      <details>
        <summary>Ver el payload exacto</summary>
        <pre className="ai-payload">{`Petición:\n${preview.payload.prompt}\n\nEsquema:\n${preview.payload.schemaContext}${
          preview.payload.sampleRows
            ? `\n\nMuestras:\n${preview.payload.sampleRows}`
            : ""
        }`}</pre>
      </details>

      <p className="ai-hash" title={preview.payloadHash}>
        Huella: {preview.payloadHash.slice(0, 16)}…
      </p>
    </div>
  );
}

function redactionSummary(redactions: Redaction[]) {
  return redactions
    .map((item) => `${item.count} ${KIND_LABEL[item.kind] ?? item.kind}`)
    .join(" · ");
}

function shortHash(value: string) {
  return value.length > 16 ? `${value.slice(0, 16)}…` : value;
}

async function copyText(value: string) {
  try {
    await navigator.clipboard.writeText(value);
    return true;
  } catch {
    return false;
  }
}

function time(iso: string) {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString("es", {
    day: "2-digit",
    month: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}
