import { useState } from "react";
import type { ConnectInput } from "../lib/api";

interface Props {
  onConnect: (input: ConnectInput, savePassword: boolean) => void;
  busy: boolean;
}

const initial: ConnectInput = {
  id: "local-pg",
  name: "Postgres local",
  host: "localhost",
  port: 5432,
  database: "postgres",
  username: "postgres",
  password: "",
  sslMode: "prefer",
  readOnly: true,
};

export function ConnectionForm({ onConnect, busy }: Props) {
  const [form, setForm] = useState<ConnectInput>(initial);
  const [savePassword, setSavePassword] = useState(true);

  function update<K extends keyof ConnectInput>(key: K, value: ConnectInput[K]) {
    setForm((prev) => ({ ...prev, [key]: value }));
  }

  return (
    <section className="panel">
      <h2>Conectar</h2>
      <label>
        Nombre
        <input value={form.name} onChange={(e) => update("name", e.target.value)} />
      </label>
      <div className="row">
        <label>
          Host
          <input value={form.host} onChange={(e) => update("host", e.target.value)} />
        </label>
        <label>
          Puerto
          <input
            type="number"
            value={form.port}
            onChange={(e) => update("port", Number(e.target.value))}
          />
        </label>
      </div>
      <label>
        Base
        <input value={form.database} onChange={(e) => update("database", e.target.value)} />
      </label>
      <label>
        Usuario
        <input value={form.username} onChange={(e) => update("username", e.target.value)} />
      </label>
      <label>
        Contraseña
        <input
          type="password"
          value={form.password}
          onChange={(e) => update("password", e.target.value)}
        />
      </label>
      <label className="check">
        <input
          type="checkbox"
          checked={form.readOnly ?? true}
          onChange={(e) => update("readOnly", e.target.checked)}
        />
        Solo lectura
      </label>
      <label className="check">
        <input
          type="checkbox"
          checked={savePassword}
          onChange={(e) => setSavePassword(e.target.checked)}
        />
        Guardar credenciales
      </label>
      <button disabled={busy} onClick={() => onConnect(form, savePassword)}>
        {busy ? "Conectando…" : "Conectar"}
      </button>
      <p className="hint">
        Con «Guardar credenciales» el perfil queda en la base local y la
        contraseña en el llavero del sistema (Keychain, Credential Manager o
        Secret Service).
      </p>
    </section>
  );
}
