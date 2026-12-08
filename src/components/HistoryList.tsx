import type { HistoryEntry } from "../types";

interface Props {
  items: HistoryEntry[];
  activeId: string | null;
  onSelect: (sql: string) => void;
}

export function HistoryList({ items, activeId, onSelect }: Props) {
  if (items.length === 0) {
    return null;
  }

  return (
    <section className="panel">
      <h2>
        Historial <span className="muted">últimas {items.length}</span>
      </h2>
      <ul className="history-list">
        {items.map((item) => (
          <li key={item.id}>
            <button
              className="history-item"
              onClick={() => onSelect(item.sql)}
              title={item.sql}
            >
              <span className="history-sql">{oneLine(item.sql)}</span>
              <span className="history-meta">
                {item.connectionId === activeId ? "" : `${item.connectionId} · `}
                {time(item.executedAt)} · {item.rows} filas · {item.elapsedMs} ms
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

function oneLine(sql: string) {
  const compact = sql.replace(/\s+/g, " ").trim();
  return compact.length > 90 ? `${compact.slice(0, 90)}…` : compact;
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
