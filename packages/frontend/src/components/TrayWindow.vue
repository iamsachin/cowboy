<template>
  <section class="px-4 py-4">
    <div class="flex items-baseline justify-between gap-2 text-xs text-base-content/70">
      <h2 class="text-[13px] font-semibold text-base-content">5-hour window</h2>
      <span v-if="current">{{ formatSpan(current.end - now) }} left</span>
    </div>
    <p v-if="!current" class="text-xs text-base-content/70 mt-2">Not started. It begins with your next message.</p>
    <template v-else>
      <p class="text-[13px] text-base-content/70 mt-2">
        <span class="text-base font-bold text-base-content">{{ formatCost(current.cost) }}</span> so far<template v-if="pace !== null">,
          about <span class="font-semibold text-base-content">{{ formatCost(pace) }}</span> by {{ endTime }} at this pace</template>
      </p>
      <svg :viewBox="`0 0 ${W} ${H + 8}`" class="block w-full overflow-visible mt-3" style="color: var(--chart-output-border)" aria-hidden="true">
        <path :d="`M0 ${H}H${W}`" class="stroke-base-300" />
        <path :d="`${line}V${H}H0Z`" fill="currentColor" opacity="0.16" />
        <path :d="line" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" />
        <path :d="`M${x(now)} ${y(current.cost)}L${W} ${y(pace ?? current.cost)}`" stroke="currentColor" stroke-width="2" stroke-dasharray="4 4" />
        <circle :cx="x(now)" :cy="y(current.cost)" r="4" fill="currentColor" />
      </svg>
      <div class="flex justify-between text-[10.5px] text-base-content/70" aria-hidden="true">
        <span>{{ shortTime(new Date(current.start).toISOString()) }}</span><span>{{ endTime }}</span>
      </div>
    </template>
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { UsageWindowResponse } from '../types/api';
import { formatSpan, shortTime } from '../utils/dates';
import { formatCost } from '../utils/format-tokens';
import { windowPace } from '../utils/today';

const props = defineProps<{ usage: UsageWindowResponse; now: number; running: boolean }>();

const W = 372;
const H = 60;

const current = computed(() => {
  const window = props.usage.current;
  if (!window) return null;
  const end = Date.parse(window.end);
  return end > props.now ? { start: Date.parse(window.start), end, cost: window.cost } : null;
});
const endTime = computed(() => (current.value ? shortTime(new Date(current.value.end).toISOString()) : ''));
/** Only while something runs; otherwise the cost stays where it is */
const pace = computed(() =>
  current.value && props.running ? windowPace(current.value.cost, current.value.start, current.value.end, props.now) : null);

function x(at: number): number {
  const { start, end } = current.value!;
  return Math.max(0, Math.min(W, ((at - start) / (end - start)) * W));
}
function y(cost: number): number {
  return H - (cost / Math.max(pace.value ?? 0, current.value!.cost, 0.01)) * (H - 6);
}
const line = computed(() => {
  const points = props.usage.points.map((p) => `L${x(Date.parse(p.at)).toFixed(1)} ${y(p.cost).toFixed(1)}`);
  return `M0 ${H}${points.join('')}L${x(props.now).toFixed(1)} ${y(current.value!.cost).toFixed(1)}`;
});
</script>
