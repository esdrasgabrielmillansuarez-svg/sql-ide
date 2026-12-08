import type { SavedConnection } from "../types";

interface Props {
  items: SavedConnection[];
  activeId: string | null;
  busy: boolean;
  onConnect: (id: string) => void;
  onDelete: (id: string) => void;
}

export function SavedConnections({
  items,
  activeId,
  busy,
  onConnect,
  onDelete,
}: Props) {
  if (items.length === 0) {
    return (
      <section className="panel">
        <h2>Guardadas</h2>
        <p className="hint">
          Marca «Guardar credenciales» al conectar y aparecerán aquí. La
          contraseña se guarda en el llavero del sistema, nunca en la base local.
        </p>
      </section>
    );
  }

  return (
    <section className="panel">
      <h2>
        Guardadas <span className="muted">{items.length}</span>
      </h2>
      <ul className="saved-list">
        {items.map((item) => (
          <li key={item.id} className={item.id === activeId ? "active" : ""}>
            <button
              className="saved-main"
              disabled={busy}
              onClick={() => onConnect(item.id)}
              title={`${item.host}:${item.port}/${item.database}`}
            >
              <span className="saved-name">{item.name}</span>
              <span className="saved-meta">
                {item.username}@{item.host}:{item.port}/{item.database}
                {item.readOnly ? " · solo lectura" : ""}
              </span>
            </button>
            <button
              className="saved-delete"
              disabled={busy}
              onClick={() => onDelete(item.id)}
              aria-label={`Eliminar ${item.name}`}
              title="Eliminar conexión guardada"
            >
              ×
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
