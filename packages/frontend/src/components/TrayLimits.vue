<template>
  <section class="px-4 py-4">
    <div class="flex items-baseline justify-between gap-2">
      <h2 class="text-[13px] font-semibold">Limits</h2>
      <span v-if="now - readAt > 5 * 60_000" class="text-xs text-base-content/70">Updated {{ relativeDate(updatedAt, now) }}</span>
    </div>
    <div v-for="row in rows" :key="row.title + row.detail" class="mt-3.5 first-of-type:mt-3">
      <div class="flex items-baseline justify-between gap-2 text-[13px]">
        <span class="truncate">{{ row.title }} <span class="text-xs text-base-content/70">{{ row.detail }}</span></span>
        <span class="font-semibold tabular-nums">{{ row.percent }}%</span>
      </div>
      <div
        class="relative h-2 rounded-full bg-base-300 mt-1.5 mb-1.5"
        role="meter"
        :aria-label="`${row.title}, ${row.detail}`"
        :aria-valuenow="row.percent"
        aria-valuemin="0"
        aria-valuemax="100"
      >
        <div class="h-full rounded-full" :class="row.color" :style="{ width: `${Math.min(row.percent, 100)}%` }"></div>
        <div class="absolute -inset-y-0.5 w-0.5 rounded-full bg-base-content" :style="{ left: `${row.passed}%` }" :title="`${Math.round(row.passed)}% of the time has passed`"></div>
      </div>
      <div class="flex justify-between gap-2 text-xs text-base-content/70">
        <span :class="{ 'font-semibold text-error': row.percent >= 100 }">{{ row.note }}</span>
        <span class="shrink-0">Resets {{ row.resets }}</span>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { UsageLimit } from '../types/api';
import { formatSpan, relativeDate } from '../utils/dates';
import { limitPace } from '../utils/today';

const props = defineProps<{ limits: UsageLimit[]; updatedAt: string; now: number }>();

const readAt = computed(() => Date.parse(props.updatedAt));

/** "in 2h 48m", or "Tue 8:30 AM" when it is more than a day away */
function when(at: number, minutes = true): string {
  if (at - props.now < 24 * 60 * 60_000) return `in ${formatSpan(at - props.now)}`;
  return new Date(at).toLocaleString('en-US', { weekday: 'short', hour: 'numeric', minute: minutes ? '2-digit' : undefined }).replace(',', '');
}

function note(percent: number, pace: ReturnType<typeof limitPace>): string {
  if (percent >= 100) return 'Used up';
  if (pace.early) return 'Just started';
  if (pace.runsOut === null) return 'Lasts until the reset at this pace';
  if (pace.runsOut <= props.now) return 'May have run out by now';
  const at = when(pace.runsOut, false);
  return `Runs out ${at.startsWith('in') ? at : `around ${at}`} at this pace`;
}

const rows = computed(() => props.limits.map((limit) => {
  const pace = limitPace(limit, readAt.value);
  const percent = Math.round(limit.percent);
  return {
    title: limit.name ?? (limit.group === 'session' ? 'Current' : 'Weekly'),
    detail: limit.group === 'session' ? '5 hours' : limit.name ? 'weekly' : 'all models',
    percent,
    passed: pace.passed,
    color: percent >= 90 ? 'bg-error' : percent >= 75 ? 'bg-warning' : 'bg-(--chart-output-border)',
    note: note(percent, pace),
    resets: when(Date.parse(limit.resetsAt)),
  };
}));
</script>
