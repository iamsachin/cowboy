import { computed, onScopeDispose } from 'vue';
import type { LimitsResponse } from '../types/api';
import { useLiveFetch } from './useLiveFetch';
import { useNow } from './useNow';

/** Claude's own limits. Empty when no status line script saves them. */
export function useLimits() {
  const now = useNow();
  const { data, error, refresh } = useLiveFetch<LimitsResponse>(() => '/api/limits');
  const timer = setInterval(refresh, 60_000); // the file changes without a live update
  onScopeDispose(() => clearInterval(timer));
  return {
    /** After its reset, the last known percentage says nothing any more. */
    limits: computed(() => (data.value?.limits ?? []).filter((l) => Date.parse(l.resetsAt) > now.value)),
    updatedAt: computed(() => data.value?.updatedAt ?? ''),
    checked: computed(() => data.value !== null || error.value !== null),
  };
}
