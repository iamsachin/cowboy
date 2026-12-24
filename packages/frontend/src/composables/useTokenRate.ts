import { ref, computed, watch } from 'vue';
import type { TokenRatePoint } from '../types';
import { accountId, withAccount } from './useAccounts';
import { useWebSocket } from './useWebSocket';
import { API_BASE } from '../utils/api-base';

// Module-level singleton state
const tokenRate = ref<TokenRatePoint[]>([]);
let started = false;
let wsDebounceTimer: ReturnType<typeof setTimeout> | null = null;

async function fetchTokenRate(): Promise<void> {
  const url = withAccount('/api/analytics/token-rate');
  try {
    const res = await fetch(`${API_BASE}${url}`);
    if (!res.ok) throw new Error(`Token rate fetch failed: ${res.status}`);
    const points = await res.json();
    if (url === withAccount('/api/analytics/token-rate')) tokenRate.value = points; // still the shown account
  } catch (e) {
    console.warn('[useTokenRate] fetch error:', e);
  }
}

function debouncedWsRefetch(): void {
  if (wsDebounceTimer) clearTimeout(wsDebounceTimer);
  wsDebounceTimer = setTimeout(() => {
    wsDebounceTimer = null;
    fetchTokenRate();
  }, 500);
}

// Fill missing minutes: generate all 60 minute slots with zeros for gaps
const filledTokenRate = computed<TokenRatePoint[]>(() => {
  const now = new Date();
  // Truncate to current minute
  now.setSeconds(0, 0);
  const slots: TokenRatePoint[] = [];
  const lookup = new Map<string, TokenRatePoint>();

  for (const point of tokenRate.value) {
    lookup.set(point.minute, point);
  }

  for (let i = 59; i >= 0; i--) {
    const d = new Date(now.getTime() - i * 60_000);
    // Use UTC to match backend strftime which returns UTC timestamps
    const minute = `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, '0')}-${String(d.getUTCDate()).padStart(2, '0')}T${String(d.getUTCHours()).padStart(2, '0')}:${String(d.getUTCMinutes()).padStart(2, '0')}`;
    const existing = lookup.get(minute);
    slots.push(existing ?? { minute, inputTokens: 0, outputTokens: 0 });
  }

  return slots;
});

/** Written tokens: the average of the last 5 minutes, and one bar for every 2 minutes. */
export function summarizeRate(minutes: TokenRatePoint[]) {
  const recent = minutes.slice(-5);
  const bars: { minute: string; tokens: number }[] = [];
  for (let i = 0; i < minutes.length; i += 2) {
    bars.push({ minute: minutes[i].minute, tokens: minutes[i].outputTokens + (minutes[i + 1]?.outputTokens ?? 0) });
  }
  return { perMinute: Math.round(recent.reduce((sum, m) => sum + m.outputTokens, 0) / 5), bars };
}

const summary = computed(() => summarizeRate(filledTokenRate.value));
const perMinute = computed(() => summary.value.perMinute);
const bars = computed(() => summary.value.bars);

export function useTokenRate() {
  if (!started) {
    started = true;

    // Register WS listeners once
    const { on } = useWebSocket();
    on('conversation:changed', debouncedWsRefetch);
    on('conversation:created', debouncedWsRefetch);
    on('system:full-refresh', debouncedWsRefetch);

    watch(accountId, fetchTokenRate, { immediate: true });

    // Poll every 20s for a more "live" speed feel
    setInterval(fetchTokenRate, 20_000);
  }

  return { perMinute, bars };
}
