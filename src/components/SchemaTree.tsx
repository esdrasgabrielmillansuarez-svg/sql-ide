import type { Schema } from "../types";

export function SchemaTree({ schema }: { schema: Schema }) {
  return (
    <section className="panel schema">
      <h2>
        Esquema <span className="muted">{schema.tables.length} tablas</span>
      </h2>
      <ul className="schema-tree">
        {schema.tables.map((table) => (
          <li key={`${table.schema}.${table.name}`}>
            <details>
              <summary>
                {table.schema}.{table.name}
              </summary>
              <ul>
                {table.columns.map((column) => (
                  <li key={column.name} className="col">
                    <span>{column.name}</span>
                    <span className="column-type">
                      {column.dataType}
                      {column.primaryKey ? " · PK" : ""}
                    </span>
                  </li>
                ))}
              </ul>
            </details>
          </li>
        ))}
      </ul>
    </section>
  );
}
