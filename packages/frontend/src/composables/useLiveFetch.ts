import { ref, watch, onScopeDispose, type Ref } from 'vue';
import { withAccount } from './useAccounts';
import { useWebSocket } from './useWebSocket';
import { API_BASE } from '../utils/api-base';

const LIVE_EVENTS = ['conversation:created', 'conversation:changed', 'tool_call:changed', 'system:full-refresh'] as const;

/**
 * Loads a URL, again when it or the shown account changes, and quietly on live updates.
 * A failed quiet update keeps what is on screen; only a failed load sets `error`.
 * Pass `data` to keep the result after the component is gone, so coming back shows it at once.
 */
export function useLiveFetch<T>(url: () => string, data = ref(null) as Ref<T | null>) {
  const loading = ref(false);
  const error = ref<string | null>(null);
  const updatedAt = ref<string | null>(null);
  let latest = 0;

  async function load(quiet = false): Promise<void> {
    const request = ++latest;
    const silent = quiet && !loading.value; // a quiet update that replaces a running load reports like one
    if (!silent) loading.value = true;
    try {
      const res = await fetch(`${API_BASE}${withAccount(url())}`);
      if (!res.ok) throw new Error(`Request failed: ${res.status}`);
      const body = await res.json();
      if (request !== latest) return; // a newer request has taken over
      data.value = body;
      updatedAt.value = new Date().toISOString();
      error.value = null;
    } catch (e) {
      if (request !== latest || silent) return;
      data.value = null; // the old data belongs to another date range or filter
      error.value = e instanceof Error ? e.message : String(e);
    } finally {
      if (request === latest) loading.value = false;
    }
  }

  watch(() => withAccount(url()), () => load(), { immediate: true });

  let debounce: ReturnType<typeof setTimeout> | undefined;
  const { on } = useWebSocket();
  for (const event of LIVE_EVENTS) {
    on(event, () => {
      clearTimeout(debounce);
      debounce = setTimeout(() => load(true), 500);
    });
  }
  onScopeDispose(() => clearTimeout(debounce));

  return { data, loading, error, updatedAt, reload: () => load(), refresh: () => load(true) };
}
