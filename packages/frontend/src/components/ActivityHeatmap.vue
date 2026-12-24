<template>
  <LoadError v-if="error" what="activity" @retry="$emit('retry')" />
  <div v-else-if="loading || !data" class="flex justify-center items-center h-44">
    <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
  </div>
  <div v-else>
    <div class="flex gap-1 overflow-x-auto p-1">
      <!-- Day-of-week labels -->
      <div class="grid shrink-0 gap-0.5 pt-[1.375rem] pr-1" style="grid-template-rows: repeat(7, minmax(0, 1fr))">
        <span v-for="(label, i) in ['', 'Mon', '', 'Wed', '', 'Fri', '']" :key="i" class="self-center h-0 flex items-center justify-end text-xs leading-none text-base-content/70">{{ label }}</span>
      </div>
      <div class="flex-1 min-w-80">
        <!-- Month above the week it starts in -->
        <div class="grid gap-0.5 h-[1.375rem] text-xs text-base-content/70" :style="{ gridTemplateColumns: `repeat(${weeks}, minmax(0, 1fr))` }" aria-hidden="true">
          <span v-for="m in months" :key="m.column" class="whitespace-nowrap" :style="{ gridColumnStart: m.column }">{{ m.label }}</span>
        </div>
        <!-- One tab stop; the arrow keys move between days -->
        <div
          ref="gridRef"
          class="grid gap-0.5"
          style="grid-template-rows: repeat(7, auto); grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr)"
          role="group"
          aria-label="Conversations per day. Use the arrow keys to move between days."
          @keydown="onKeydown"
        >
          <button
            v-for="(cell, i) in cells"
            :key="cell.date"
            class="aspect-square rounded-xs cursor-pointer hover:ring-1 hover:ring-base-content/50"
            :class="{ 'ring-2 ring-base-content': cell.date === selected }"
            :style="{ backgroundColor: intensityColor(cell.count) }"
            :tabindex="i === focusIndex ? 0 : -1"
            :aria-label="label(cell)"
            :aria-pressed="cell.date === selected"
            :title="label(cell)"
            @click="focusIndex = i; $emit('drillDown', cell.date)"
          ></button>
        </div>
      </div>
    </div>
    <!-- Colour scale -->
    <div class="flex items-center gap-1 mt-2 text-xs text-base-content/70" aria-hidden="true">
      <span>Less</span>
      <span v-for="level in 5" :key="level" class="rounded-xs w-3 h-3" :style="{ backgroundColor: `var(--heatmap-${level - 1})` }"></span>
      <span>More</span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { HeatmapDay } from '../types';
import { HEATMAP_WEEKS } from '../composables/useAdvancedAnalytics';
import { addDays, formatDay, localDay } from '../utils/dates';
import LoadError from './LoadError.vue';

const props = defineProps<{
  data: HeatmapDay[] | null;
  loading: boolean;
  error: string | null;
  /** The day the page is showing, if it is a single one. */
  selected: string | null;
}>();

defineEmits<{
  drillDown: [date: string];
  retry: [];
}>();

const cells = computed<HeatmapDay[]>(() => {
  const counts = new Map((props.data ?? []).map((d) => [d.date, d.count]));
  const today = new Date();
  const start = addDays(today, -today.getDay() - (HEATMAP_WEEKS - 1) * 7); // a Sunday
  return Array.from({ length: (HEATMAP_WEEKS - 1) * 7 + today.getDay() + 1 }, (_, i) => {
    const date = localDay(addDays(start, i));
    return { date, count: counts.get(date) ?? 0 };
  });
});
const weeks = computed(() => Math.ceil(cells.value.length / 7));
const maxCount = computed(() => Math.max(1, ...cells.value.map((c) => c.count)));

const months = computed(() =>
  cells.value.flatMap((cell, i) =>
    cell.date.endsWith('-01') && Math.floor(i / 7) < weeks.value - 1
      ? [{ column: Math.floor(i / 7) + 1, label: formatDay(cell.date).split(' ')[1] }]
      : [],
  ),
);

const label = (cell: HeatmapDay) => `${formatDay(cell.date)}: ${cell.count} conversation${cell.count === 1 ? '' : 's'}`;

function intensityColor(count: number): string {
  return `var(--heatmap-${count === 0 ? 0 : Math.ceil((count / maxCount.value) * 4)})`;
}

const gridRef = ref<HTMLElement | null>(null);
const focusIndex = ref(0);
watch(cells, (c) => { focusIndex.value = c.length - 1; }, { immediate: true });

const STEPS: Record<string, number> = { ArrowUp: -1, ArrowDown: 1, ArrowLeft: -7, ArrowRight: 7 };

function onKeydown(e: KeyboardEvent) {
  const next = focusIndex.value + (STEPS[e.key] ?? NaN);
  if (!(next >= 0 && next < cells.value.length)) return;
  e.preventDefault();
  focusIndex.value = next;
  (gridRef.value?.children[next] as HTMLElement).focus();
}
</script>
