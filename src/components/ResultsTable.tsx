import { useRef } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";

const HEADER_HEIGHT = 30;
const ROW_HEIGHT = 30;

interface Props {
  columns: string[];
  rows: unknown[][];
}

export function ResultsTable({ columns, rows }: Props) {
  const parentRef = useRef<HTMLDivElement | null>(null);

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 20,
    scrollMargin: HEADER_HEIGHT,
  });

  if (columns.length === 0) {
    return <div className="results-empty">Sin resultados todavía.</div>;
  }

  const virtualItems = virtualizer.getVirtualItems();
  const paddingTop =
    virtualItems.length > 0 ? virtualItems[0].start - HEADER_HEIGHT : 0;
  const paddingBottom =
    virtualItems.length > 0
      ? Math.max(
          0,
          virtualizer.getTotalSize() - virtualItems[virtualItems.length - 1].end,
        )
      : 0;

  return (
    <div className="results" ref={parentRef}>
      <table>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column}>{column}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {paddingTop > 0 && (
            <tr style={{ height: paddingTop }}>
              <td colSpan={columns.length} />
            </tr>
          )}
          {virtualItems.map((virtualRow) => {
            const row = rows[virtualRow.index];
            if (!row) return null;
            return (
              <tr key={virtualRow.key} style={{ height: ROW_HEIGHT }}>
                {row.map((value, cellIndex) => (
                  <td key={cellIndex}>{renderValue(value)}</td>
                ))}
              </tr>
            );
          })}
          {paddingBottom > 0 && (
            <tr style={{ height: paddingBottom }}>
              <td colSpan={columns.length} />
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}

function renderValue(value: unknown) {
  if (value === null || value === undefined) {
    return <span className="null">NULL</span>;
  }
  if (typeof value === "object") {
    return JSON.stringify(value);
  }
  return String(value);
}
