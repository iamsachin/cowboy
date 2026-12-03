<template>
  <div v-if="usage" class="card bg-base-200">
    <div class="card-body p-4 grid grid-cols-1 lg:grid-cols-2 gap-6">
      <!-- Current 5-hour window -->
      <section class="space-y-2">
        <h2 class="font-semibold text-sm">Current 5-hour window</h2>
        <template v-if="usage.current">
          <div class="flex items-baseline justify-between gap-2">
            <span class="text-2xl font-bold">{{ formatCost(usage.current.cost) }}</span>
            <span class="text-sm text-base-content/60">{{ timeLeft }} left</span>
          </div>
          <progress
            class="progress progress-info w-full"
            aria-label="Time used in this window"
            :value="elapsed"
            max="1"
          ></progress>
          <p class="text-xs text-base-content/60">
            {{ formatTokenCount(usage.current.tokens) }} tokens, on pace for {{ formatCost(projected) }}.
            <template v-if="usage.peakCost">Highest in the last 30 days: {{ formatCost(usage.peakCost) }}.</template>
          </p>
        </template>
        <p v-else class="text-sm text-base-content/60">No usage in the last 5 hours.</p>
        <p class="text-xs text-base-content/40">Estimated from your logs at API prices. Claude's own limit may reset at a different time.</p>
      </section>

      <!-- Monthly budget -->
      <section class="space-y-2">
        <div class="flex items-center justify-between gap-2">
          <h2 class="font-semibold text-sm">This month</h2>
          <label class="flex items-center gap-2 text-xs text-base-content/60">
            Budget $
            <input
              v-model.number="budget"
              type="number"
              min="0"
              step="10"
              placeholder="none"
              class="input input-bordered input-xs w-24"
            />
          </label>
        </div>
        <div class="flex items-baseline justify-between gap-2">
          <span class="text-2xl font-bold">{{ formatCost(usage.monthCost) }}</span>
          <span v-if="hasBudget" class="text-sm" :class="over ? 'text-error' : 'text-base-content/60'">
            {{ over ? `${formatCost(usage.monthCost - budget)} over` : `${formatCost(budget - usage.monthCost)} left` }}
          </span>
        </div>
        <progress
          v-if="hasBudget"
          class="progress w-full"
          :class="over ? 'progress-error' : usage.monthCost > budget * 0.8 ? 'progress-warning' : 'progress-success'"
          aria-label="Monthly budget used"
          :value="usage.monthCost"
          :max="budget"
        ></progress>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onScopeDispose } from 'vue';
import type { UsageWindowResponse } from '../types/api';
import { useWebSocket } from '../composables/useWebSocket';
import { API_BASE } from '../utils/api-base';
import { formatCost, formatTokenCount } from '../utils/format-tokens';

const WINDOW_MS = 5 * 60 * 60 * 1000;

const usage = ref<UsageWindowResponse | null>(null);
const now = ref(Date.now());

// An emptied number input gives '', which counts as no budget
const budget = ref<number>(Number(localStorage.getItem('monthly-budget')) || 0);
const hasBudget = computed(() => budget.value > 0);
const over = computed(() => hasBudget.value && (usage.value?.monthCost ?? 0) > budget.value);
watch(budget, (v) => localStorage.setItem('monthly-budget', String(v || 0)));

const elapsed = computed(() => {
  const start = usage.value?.current?.start;
  return start ? Math.min(1, Math.max(0, (now.value - Date.parse(start)) / WINDOW_MS)) : 0;
});
const projected = computed(() => {
  const cost = usage.value?.current?.cost ?? 0;
  return elapsed.value > 0 ? cost / elapsed.value : cost;
});
const timeLeft = computed(() => {
  const min = Math.ceil(((1 - elapsed.value) * WINDOW_MS) / 60_000);
  return min >= 60 ? `${Math.floor(min / 60)}h ${min % 60}m` : `${min}m`;
});

async function load(): Promise<void> {
  const d = new Date();
  const monthStart = new Date(d.getFullYear(), d.getMonth(), 1).toISOString();
  try {
    const res = await fetch(`${API_BASE}/api/analytics/usage-window?monthStart=${monthStart}`);
    if (!res.ok) throw new Error(`Usage window fetch failed: ${res.status}`);
    usage.value = await res.json();
    now.value = Date.now();
  } catch (e) {
    console.warn('[UsageWindowCard] fetch error:', e);
  }
}

let debounce: ReturnType<typeof setTimeout> | undefined;
function scheduleLoad(): void {
  clearTimeout(debounce);
  debounce = setTimeout(load, 500);
}
const { on } = useWebSocket();
on('conversation:changed', scheduleLoad);
on('conversation:created', scheduleLoad);
on('system:full-refresh', scheduleLoad);

load();
const timer = setInterval(load, 60_000); // the window also moves while nothing happens
onScopeDispose(() => {
  clearInterval(timer);
  clearTimeout(debounce);
});
</script>
