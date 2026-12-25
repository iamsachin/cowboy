import { ref, onBeforeUnmount } from 'vue';
import { API_BASE } from '../utils/api-base';
import { useLiveFetch } from './useLiveFetch';

/** How the menu bar shows the 5-hour limit */
export type LimitStyle = 'percent' | 'bar' | 'none';

export interface SettingsResponse {
  id: number;
  claudeCodePath: string;
  claudeCodeEnabled: boolean;
  /** Read besides claudeCodePath */
  moreLogFolders: string[];
  menuBarLimit: LimitStyle;
}

export interface PathValidationResult {
  valid: boolean;
  fileCount: number;
}

export interface DbStats {
  total: { conversations: number; messages: number; toolCalls: number };
  byAgent: Record<string, number>;
}

export interface IngestionStatus {
  running: boolean;
  progress: { files_processed: number; total_files: number } | null;
  last_run: { completed_at: string } | null;
  error: string | null;
}

async function send(method: string, path: string, body?: unknown): Promise<any> {
  const res = await fetch(`${API_BASE}${path}`, {
    method,
    headers: body ? { 'Content-Type': 'application/json' } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  });
  if (!res.ok) throw new Error(`${method} ${path}: ${res.status}`);
  return res.json();
}

/** Every action throws when it fails. */
export function useSettings() {
  const { data: settings, error, reload } = useLiveFetch<SettingsResponse>(() => '/api/settings');
  const { data: dbStats, reload: reloadStats } = useLiveFetch<DbStats>(() => '/api/settings/db-stats');

  const ingestion = ref<IngestionStatus | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let gone = false;

  /** Reads the status, and keeps following it while logs are being read. */
  async function followIngestion(): Promise<void> {
    clearTimeout(timer);
    try {
      const wasRunning = ingestion.value?.running;
      ingestion.value = await send('GET', '/api/ingest/status');
      if (wasRunning && !ingestion.value?.running) reloadStats();
    } catch { /* a missed update is made up for by the next one */ }
    if (ingestion.value?.running && !gone) timer = setTimeout(followIngestion, 500);
  }
  followIngestion();
  onBeforeUnmount(() => {
    gone = true;
    clearTimeout(timer);
  });

  return {
    settings,
    error,
    reload,
    dbStats,
    ingestion,
    async saveAgentSettings(data: Omit<SettingsResponse, 'id' | 'menuBarLimit'>) {
      settings.value = await send('PUT', '/api/settings/agent', data);
      followIngestion();
    },
    async saveMenuBarLimit(limit: LimitStyle) {
      await send('PUT', '/api/settings/menu-bar', { limit });
      if (settings.value) settings.value = { ...settings.value, menuBarLimit: limit };
    },
    validatePath: (path: string): Promise<PathValidationResult> =>
      send('POST', '/api/settings/validate-path', { path, agent: 'claude-code' }),
    async clearDatabase(agent?: string) {
      await send('DELETE', `/api/settings/clear-db${agent ? `?agent=${encodeURIComponent(agent)}` : ''}`);
      await reloadStats();
    },
    async readLogsAgain() {
      await send('POST', '/api/settings/refresh-db');
      ingestion.value = { running: true, progress: null, last_run: null, error: null };
      followIngestion();
    },
  };
}
