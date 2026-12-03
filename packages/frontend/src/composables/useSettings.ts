import { ref, onMounted, onBeforeUnmount } from 'vue';
import { API_BASE } from '../utils/api-base';

export interface SettingsResponse {
  id: number;
  claudeCodePath: string;
  claudeCodeEnabled: boolean;
}

export interface PathValidationResult {
  valid: boolean;
  fileCount: number;
  message: string;
}

export interface DbStats {
  total: {
    conversations: number;
    messages: number;
    toolCalls: number;
    tokenUsage: number;
    plans: number;
  };
  byAgent: Record<string, number>;
}

export interface DataActionResult {
  success: boolean;
  message: string;
}

export interface IngestionStatus {
  running: boolean;
  progress: { files_processed: number; total_files: number } | null;
  last_run: { completed_at: string; stats: Record<string, number> } | null;
  error: string | null;
}

export function useSettings() {
  const settings = ref<SettingsResponse | null>(null);
  const loading = ref(false);
  const saving = ref(false);
  const pathValidation = ref<Record<string, PathValidationResult>>({});

  // Data management state
  const dbStats = ref<DbStats | null>(null);
  const clearing = ref(false);
  const dataActionResult = ref<DataActionResult | null>(null);

  // Ingestion status polling
  const ingestionStatus = ref<IngestionStatus | null>(null);
  let pollTimer: ReturnType<typeof setInterval> | null = null;

  function startPollingIngestionStatus() {
    stopPollingIngestionStatus();
    fetchIngestionStatus();
    pollTimer = setInterval(fetchIngestionStatus, 500);
  }

  function stopPollingIngestionStatus() {
    if (pollTimer) { clearInterval(pollTimer); pollTimer = null; }
  }

  async function fetchIngestionStatus() {
    try {
      const res = await fetch(`${API_BASE}/api/ingest/status`);
      if (res.ok) {
        ingestionStatus.value = await res.json();
        if (ingestionStatus.value && !ingestionStatus.value.running) {
          stopPollingIngestionStatus();
          await fetchDbStats();
        }
      }
    } catch { /* ignore fetch errors during polling */ }
  }

  onBeforeUnmount(() => {
    stopPollingIngestionStatus();
  });

  async function fetchDbStats(): Promise<void> {
    try {
      const res = await fetch(`${API_BASE}/api/settings/db-stats`);
      if (!res.ok) throw new Error(`DB stats fetch failed: ${res.status}`);
      dbStats.value = await res.json();
    } catch (e) {
      console.error('Failed to fetch db stats:', e);
    }
  }

  async function fetchSettings(): Promise<void> {
    loading.value = true;
    try {
      const res = await fetch(`${API_BASE}/api/settings`);
      if (!res.ok) throw new Error(`Settings fetch failed: ${res.status}`);
      settings.value = await res.json();
      // Load db stats after settings
      await fetchDbStats();
    } catch (e) {
      console.error('Failed to fetch settings:', e);
    } finally {
      loading.value = false;
    }
  }

  async function clearDatabase(agent?: string): Promise<boolean> {
    clearing.value = true;
    dataActionResult.value = null;
    try {
      const url = agent ? `${API_BASE}/api/settings/clear-db?agent=${encodeURIComponent(agent)}` : `${API_BASE}/api/settings/clear-db`;
      const res = await fetch(url, { method: 'DELETE' });
      if (!res.ok) throw new Error(`Clear database failed: ${res.status}`);
      dataActionResult.value = {
        success: true,
        message: agent ? `Cleared all ${agent} data` : 'Cleared all data',
      };
      await fetchDbStats();
      return true;
    } catch (e) {
      console.error('Failed to clear database:', e);
      dataActionResult.value = {
        success: false,
        message: `Failed to clear database: ${(e as Error).message}`,
      };
      return false;
    } finally {
      clearing.value = false;
    }
  }

  async function refreshDatabase(agent?: string): Promise<boolean> {
    clearing.value = true;
    dataActionResult.value = null;
    try {
      const url = agent ? `${API_BASE}/api/settings/refresh-db?agent=${encodeURIComponent(agent)}` : `${API_BASE}/api/settings/refresh-db`;
      const res = await fetch(url, { method: 'POST' });
      if (!res.ok) throw new Error(`Refresh database failed: ${res.status}`);
      // Start polling for progress
      startPollingIngestionStatus();
      return true;
    } catch (e) {
      console.error('Failed to refresh database:', e);
      dataActionResult.value = {
        success: false,
        message: `Failed to refresh database: ${(e as Error).message}`,
      };
      return false;
    } finally {
      clearing.value = false;
    }
  }

  async function saveAgentSettings(data: {
    claudeCodePath: string;
    claudeCodeEnabled: boolean;
  }): Promise<boolean> {
    saving.value = true;
    try {
      const res = await fetch(`${API_BASE}/api/settings/agent`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(data),
      });
      if (!res.ok) throw new Error(`Save agent settings failed: ${res.status}`);
      settings.value = await res.json();
      return true;
    } catch (e) {
      console.error('Failed to save agent settings:', e);
      return false;
    } finally {
      saving.value = false;
    }
  }

  async function validatePath(path: string, agent: string): Promise<void> {
    try {
      const res = await fetch(`${API_BASE}/api/settings/validate-path`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ path, agent }),
      });
      if (!res.ok) throw new Error(`Path validation failed: ${res.status}`);
      pathValidation.value[agent] = await res.json();
    } catch (e) {
      console.error('Failed to validate path:', e);
      pathValidation.value[agent] = { valid: false, fileCount: 0, message: 'Validation request failed' };
    }
  }

  onMounted(() => {
    fetchSettings();
  });

  return {
    settings,
    loading,
    saving,
    pathValidation,
    dbStats,
    clearing,
    dataActionResult,
    ingestionStatus,
    fetchSettings,
    saveAgentSettings,
    validatePath,
    fetchDbStats,
    clearDatabase,
    refreshDatabase,
    stopPollingIngestionStatus,
  };
}
