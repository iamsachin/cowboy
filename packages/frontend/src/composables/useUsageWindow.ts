import { computed, onScopeDispose, ref, watch } from 'vue';
import type { UsageWindowResponse } from '../types/api';
import { useLiveFetch } from './useLiveFetch';
import { useNow } from './useNow';

export const WINDOW_MS = 5 * 60 * 60 * 1000;

/** The current 5-hour window of the shown account, or of the given one, and this month's cost of all accounts. */
export function useUsageWindow(account?: string) {
  const now = useNow();
  const monthStart = computed(() => {
    const d = new Date(now.value);
    return new Date(d.getFullYear(), d.getMonth(), 1).toISOString();
  });
  const { data: usage, error, reload, refresh } = useLiveFetch<UsageWindowResponse>(
    () => `/api/analytics/usage-window?monthStart=${monthStart.value}${account ? `&account=${encodeURIComponent(account)}` : ''}`,
  );
  const timer = setInterval(refresh, 60_000); // the window also moves while nothing happens
  onScopeDispose(() => clearInterval(timer));
  return { usage, error, reload, now };
}

// ── Monthly budget ─────────────────────────────────────────────────

const budget = ref<number>(Number(localStorage.getItem('monthly-budget')) || 0);
watch(budget, (v) => localStorage.setItem('monthly-budget', String(v || 0)));

export function useBudget() {
  return budget;
}

/** Which alert is due, given the last one sent as "YYYY-MM:level". Each level is sent once a month. */
export function dueBudgetAlert(cost: number, limit: number, month: string, lastSent: string | null): 80 | 100 | null {
  if (!(limit > 0) || cost < limit * 0.8) return null;
  const level = cost >= limit ? 100 : 80;
  const [sentMonth, sentLevel] = (lastSent ?? '').split(':');
  return sentMonth === month && Number(sentLevel) >= level ? null : level;
}

/** Share of the month's cost so far, carried on to the end of the month. Null on the first day. */
export function monthPace(cost: number, now: Date): number | null {
  const start = new Date(now.getFullYear(), now.getMonth(), 1).getTime();
  const end = new Date(now.getFullYear(), now.getMonth() + 1, 1).getTime();
  const passed = now.getTime() - start;
  if (passed < 24 * 60 * 60 * 1000) return null;
  return (cost * (end - start)) / passed;
}
