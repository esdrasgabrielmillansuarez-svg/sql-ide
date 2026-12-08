import type { Schema } from "../types";
import { SqlEditor } from "./SqlEditor";

interface Props {
  sql: string;
  onSqlChange: (sql: string) => void;
  onRun: (sql: string) => void;
  onCancel: () => void;
  busy: boolean;
  canceling: boolean;
  disabled: boolean;
  schema: Schema | null;
}

export function QueryPanel({
  sql,
  onSqlChange,
  onRun,
  onCancel,
  busy,
  canceling,
  disabled,
  schema,
}: Props) {
  return (
    <section className="panel query">
      <div className="query-head">
        <h2>Consulta</h2>
        <div className="query-actions">
          <button disabled={busy || disabled} onClick={() => onRun(sql)}>
            {busy ? "Ejecutando…" : "Ejecutar (Ctrl+Enter)"}
          </button>
          {busy && (
            <button className="ghost" disabled={canceling} onClick={onCancel}>
              {canceling ? "Cancelando…" : "Cancelar"}
            </button>
          )}
        </div>
      </div>
      <SqlEditor
        value={sql}
        onChange={onSqlChange}
        onRun={() => {
          if (!busy && !disabled) onRun(sql);
        }}
        schema={schema}
      />
      <p className="hint">
        Ctrl/Cmd + Enter para ejecutar. El autocompletado usa las tablas y columnas
        de la conexión.
      </p>
    </section>
  );
}
