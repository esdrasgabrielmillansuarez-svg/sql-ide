import { useCallback, useEffect, useMemo, useState } from "react";
import {
  cancelQuery,
  connect,
  connectSaved,
  deleteConnection,
  disconnect,
  listConnections,
  listHistory,
  listSchema,
  runQuery,
  saveConnection,
} from "./lib/api";
import type { ConnectInput } from "./lib/api";
import type {
  ConnectionInfo,
  HistoryEntry,
  ResultBatch,
  SavedConnection,
  Schema,
} from "./types";
import { ConnectionForm } from "./components/ConnectionForm";
import { SavedConnections } from "./components/SavedConnections";
import { SchemaTree } from "./components/SchemaTree";
import { QueryPanel } from "./components/QueryPanel";
import { ResultsTable } from "./components/ResultsTable";
import { HistoryList } from "./components/HistoryList";
import { AiPanel } from "./components/AiPanel";

const SAMPLE_SQL = "select now() as server_time, current_database() as database;";

export default function App() {
  const [connection, setConnection] = useState<ConnectionInfo | null>(null);
  const [schema, setSchema] = useState<Schema | null>(null);
  const [sql, setSql] = useState(SAMPLE_SQL);
  const [batches, setBatches] = useState<ResultBatch[]>([]);
  const [summary, setSummary] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [connecting, setConnecting] = useState(false);
  const [running, setRunning] = useState(false);
  const [canceling, setCanceling] = useState(false);
  const [saved, setSaved] = useState<SavedConnection[]>([]);
  const [history, setHistory] = useState<HistoryEntry[]>([]);

  const refreshSaved = useCallback(async () => {
    try {
      setSaved(await listConnections());
    } catch {
      // Sin backend (vista previa en navegador) o base no disponible.
    }
  }, []);

  const refreshHistory = useCallback(async () => {
    try {
      setHistory(await listHistory(20));
    } catch {
      // El historial es opcional: no interrumpe el trabajo.
    }
  }, []);

  useEffect(() => {
    void refreshSaved();
    void refreshHistory();
  }, [refreshSaved, refreshHistory]);

  async function handleConnect(input: ConnectInput, savePassword: boolean) {
    setConnecting(true);
    setError("");
    setNotice("");
    try {
      const info = await connect(input);
      setConnection(info);
      setSchema(await listSchema(info.id));

      if (savePassword) {
        try {
          const result = await saveConnection(input);
          if (result.warning) setNotice(result.warning);
          await refreshSaved();
        } catch (e) {
          setNotice(`No se pudo guardar la conexión: ${String(e)}`);
        }
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setConnecting(false);
    }
  }

  async function handleConnectSaved(id: string) {
    setConnecting(true);
    setError("");
    setNotice("");
    try {
      const info = await connectSaved(id);
      setConnection(info);
      setSchema(await listSchema(info.id));
    } catch (e) {
      setError(String(e));
    } finally {
      setConnecting(false);
    }
  }

  async function handleDeleteSaved(id: string) {
    setError("");
    try {
      await deleteConnection(id);
      await refreshSaved();
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleDisconnect() {
    if (!connection) return;
    const id = connection.id;
    setConnection(null);
    setSchema(null);
    setBatches([]);
    setSummary("");
    try {
      await disconnect(id);
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleRun(statement: string) {
    if (!connection || running) return;
    setRunning(true);
    setError("");
    setNotice("");
    setBatches([]);
    setSummary("");
    try {
      const result = await runQuery(connection.id, statement, 10_000, (batch) => {
        setBatches((prev) => [...prev, batch]);
      });

      if (result.cancelled) {
        setNotice(
          result.rowsReturned > 0
            ? `Consulta cancelada · ${result.rowsReturned} filas recibidas antes de cancelar.`
            : "Consulta cancelada.",
        );
      } else {
        setSummary(
          `${result.rowsReturned} filas · ${result.elapsedMs} ms${
            result.truncated ? " · truncado" : ""
          }`,
        );
      }
      void refreshHistory();
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  }

  async function handleCancel() {
    if (!connection || !running) return;
    setCanceling(true);
    try {
      await cancelQuery(connection.id);
    } catch (e) {
      setError(String(e));
    } finally {
      setCanceling(false);
    }
  }

  const columns = batches[0]?.columns ?? [];
  const rows = useMemo(() => batches.flatMap((b) => b.rows), [batches]);

  return (
    <div className="app">
      <header className="topbar">
        <strong>SQL IDE</strong>
        <span className="badge">Rust + Tauri</span>
        {connection && (
          <>
            <span className="conn">
              {connection.name} · PostgreSQL {connection.serverVersion}
            </span>
            <button className="ghost" onClick={handleDisconnect}>
              Desconectar
            </button>
          </>
        )}
      </header>

      <div className="layout">
        <aside className="sidebar">
          <ConnectionForm onConnect={handleConnect} busy={connecting} />
          <SavedConnections
            items={saved}
            activeId={connection?.id ?? null}
            busy={connecting}
            onConnect={handleConnectSaved}
            onDelete={handleDeleteSaved}
          />
          {schema && <SchemaTree schema={schema} />}
          <HistoryList
            items={history}
            activeId={connection?.id ?? null}
            onSelect={setSql}
          />
        </aside>

        <main className="workspace">
          {notice && <div className="notice">{notice}</div>}
          {error && <div className="error-banner">{error}</div>}
          <QueryPanel
            sql={sql}
            onSqlChange={setSql}
            onRun={handleRun}
            onCancel={handleCancel}
            busy={running}
            canceling={canceling}
            disabled={!connection}
            schema={schema}
          />
          <div className="summary">{summary}</div>
          <ResultsTable columns={columns} rows={rows} />
        </main>

        <aside className="ai-sidebar">
          {connection ? (
            <AiPanel connectionId={connection.id} onUseSql={setSql} />
          ) : (
            <p className="hint">
              Conecta una base de datos para configurar la política de IA y ver el
              registro de gobernanza.
            </p>
          )}
        </aside>
      </div>
    </div>
  );
}
