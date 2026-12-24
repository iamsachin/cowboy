import { computed, onScopeDispose } from 'vue';
import type { LimitsResponse } from '../types/api';
import { useLiveFetch } from './useLiveFetch';
import { useNow } from './useNow';

/** Claude's own limits, of the shown account unless one is given. Empty when no status line script saves them. */
export function useLimits(account?: string) {
  const now = useNow();
  const { data, error, refresh } = useLiveFetch<LimitsResponse>(() => `/api/limits${account ? `?account=${encodeURIComponent(account)}` : ''}`);
  const timer = setInterval(refresh, 60_000); // the file changes without a live update
  onScopeDispose(() => clearInterval(timer));
  return {
    /** After its reset, the last known percentage says nothing any more. */
    limits: computed(() => (data.value?.limits ?? []).filter((l) => Date.parse(l.resetsAt) > now.value)),
    updatedAt: computed(() => data.value?.updatedAt ?? ''),
    checked: computed(() => data.value !== null || error.value !== null),
  };
}
