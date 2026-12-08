import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  AiAuditEntry,
  AiCheckpointKeyState,
  AiCheckpointVerify,
  AiCheckpointView,
  AiKeyState,
  AiPolicy,
  AiPreview,
  AiRunResult,
  AiVerifyReport,
  ConnectionInfo,
  HistoryEntry,
  QuerySummary,
  ResultBatch,
  SavedConnection,
  Schema,
} from "../types";

export interface ConnectInput {
  id: string;
  name: string;
  host: string;
  port: number;
  database: string;
  username: string;
  password: string;
  sslMode?: string;
  readOnly?: boolean;
}

export function connect(input: ConnectInput): Promise<ConnectionInfo> {
  return invoke<ConnectionInfo>("connect", { input });
}

export function disconnect(connectionId: string): Promise<void> {
  return invoke("disconnect", { connectionId });
}

export function listSchema(connectionId: string): Promise<Schema> {
  return invoke<Schema>("list_schema", { connectionId });
}

export function runQuery(
  connectionId: string,
  sql: string,
  maxRows: number,
  onBatch: (batch: ResultBatch) => void,
): Promise<QuerySummary> {
  const channel = new Channel<ResultBatch>();
  channel.onmessage = onBatch;
  return invoke<QuerySummary>("run_query", {
    connectionId,
    sql,
    maxRows,
    onBatch: channel,
  });
}

export function cancelQuery(connectionId: string): Promise<void> {
  return invoke("cancel_query", { connectionId });
}

export interface SaveConnectionResult {
  passwordStored: boolean;
  warning: string | null;
}

export function saveConnection(input: ConnectInput): Promise<SaveConnectionResult> {
  return invoke<SaveConnectionResult>("save_connection", { input });
}

export function listConnections(): Promise<SavedConnection[]> {
  return invoke<SavedConnection[]>("list_connections");
}

export function connectSaved(connectionId: string): Promise<ConnectionInfo> {
  return invoke<ConnectionInfo>("connect_saved", { connectionId });
}

export function deleteConnection(connectionId: string): Promise<void> {
  return invoke("delete_connection", { connectionId });
}

export function listHistory(limit = 20): Promise<HistoryEntry[]> {
  return invoke<HistoryEntry[]>("list_history", { limit });
}

// ---------------------------------------------------------------------------
// Gobernanza de IA
// ---------------------------------------------------------------------------

export function getAiPolicy(connectionId: string): Promise<AiPolicy> {
  return invoke<AiPolicy>("get_ai_policy", { connectionId });
}

export function setAiPolicy(connectionId: string, policy: AiPolicy): Promise<AiPolicy> {
  return invoke<AiPolicy>("set_ai_policy", { connectionId, policy });
}

export function previewAi(connectionId: string, prompt: string): Promise<AiPreview> {
  return invoke<AiPreview>("preview_ai_request", { connectionId, prompt });
}

export function confirmAi(connectionId: string, payloadHash: string): Promise<void> {
  return invoke("confirm_ai_request", { connectionId, payloadHash });
}

export function runAi(connectionId: string, prompt: string): Promise<AiRunResult> {
  return invoke<AiRunResult>("run_ai_request", { connectionId, prompt });
}

export function listAiAudit(limit = 30): Promise<AiAuditEntry[]> {
  return invoke<AiAuditEntry[]>("list_ai_audit", { limit });
}

export function exportAiAudit(): Promise<string> {
  return invoke<string>("export_ai_audit");
}

export function verifyAiAudit(): Promise<AiVerifyReport> {
  return invoke<AiVerifyReport>("verify_ai_audit");
}

export function getAiKeyState(connectionId: string): Promise<AiKeyState> {
  return invoke<AiKeyState>("get_ai_key_state", { connectionId });
}

export function setAiKey(connectionId: string, apiKey: string): Promise<AiKeyState> {
  return invoke<AiKeyState>("set_ai_key", { connectionId, apiKey });
}

export function deleteAiKey(connectionId: string): Promise<AiKeyState> {
  return invoke<AiKeyState>("delete_ai_key", { connectionId });
}

export function getCheckpointKeyState(): Promise<AiCheckpointKeyState> {
  return invoke<AiCheckpointKeyState>("get_ai_checkpoint_key_state");
}

export function setCheckpointKey(privateKey: string): Promise<AiCheckpointKeyState> {
  return invoke<AiCheckpointKeyState>("set_ai_checkpoint_key", { privateKey });
}

export function deleteCheckpointKey(): Promise<AiCheckpointKeyState> {
  return invoke<AiCheckpointKeyState>("delete_ai_checkpoint_key");
}

export function createCheckpoint(): Promise<AiCheckpointView> {
  return invoke<AiCheckpointView>("create_ai_checkpoint");
}

export function verifyCheckpoint(
  checkpoint: string,
  publicKey: string | null,
): Promise<AiCheckpointVerify> {
  return invoke<AiCheckpointVerify>("verify_ai_checkpoint", { checkpoint, publicKey });
}
