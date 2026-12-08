export interface Column {
  name: string;
  dataType: string;
  nullable: boolean;
  primaryKey: boolean;
}

export interface Table {
  schema: string;
  name: string;
  columns: Column[];
}

export interface Schema {
  tables: Table[];
}

export interface ResultBatch {
  columns: string[];
  rows: unknown[][];
}

export interface QuerySummary {
  rowsReturned: number;
  elapsedMs: number;
  truncated: boolean;
  cancelled: boolean;
}

export interface ConnectionInfo {
  id: string;
  name: string;
  serverVersion: string;
}

export interface SavedConnection {
  id: string;
  name: string;
  dialect: string;
  host: string;
  port: number;
  database: string;
  username: string;
  sslMode: string | null;
  readOnly: boolean;
}

export interface HistoryEntry {
  id: number;
  connectionId: string;
  sql: string;
  executedAt: string;
  elapsedMs: number;
  rows: number;
}

export type AiMode = "off" | "local" | "gateway" | "cloud";

export interface AiPolicy {
  mode: AiMode;
  endpoint: string | null;
  model: string | null;
  allowSamples: boolean;
}

export interface Redaction {
  kind: string;
  count: number;
}

export interface AiPreview {
  connectionId: string;
  allowed: boolean;
  reason: string | null;
  mode: AiMode;
  destination: string;
  payload: {
    prompt: string;
    schemaContext: string;
    sampleRows: string | null;
    redactions: Redaction[];
  };
  payloadHash: string;
  requiresConfirmation: boolean;
}

export interface AiRunResult {
  sql: string;
  payloadHash: string;
  destination: string;
  redactions: Redaction[];
}

export interface AiAuditEntry {
  timestamp: string;
  connectionId: string;
  event: string;
  mode: string;
  destination: string;
  payloadHash: string;
  redactions: Redaction[];
  prompt: string | null;
  sql: string | null;
  detail: string | null;
  elapsedMs: number | null;
  prevHash?: string;
  entryHash?: string;
}

export interface AiKeyState {
  stored: boolean;
  warning: string | null;
}

export interface AiVerifyReport {
  total: number;
  chained: number;
  legacy: number;
  valid: boolean;
  brokenAt: number | null;
  reason: string | null;
}

export interface AiCheckpointKeyState {
  stored: boolean;
  publicKey: string | null;
  warning: string | null;
}

export interface AiCheckpointView {
  path: string;
  version: number;
  createdAt: string;
  entries: number;
  lastHash: string;
  publicKey: string;
  json: string;
}

export interface AiCheckpointVerify {
  entries: number;
  currentEntries: number;
  publicKey: string;
  createdAt: string;
}
