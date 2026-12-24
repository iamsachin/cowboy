<template>
  <section class="px-4 py-4">
    <div class="flex items-baseline justify-between gap-2 text-xs text-base-content/70">
      <h2 class="text-[13px] font-semibold text-base-content">Your day</h2>
      <span v-if="chart">{{ formatSpan(chart.worked) }} of agent work</span>
    </div>
    <p v-if="!chart" class="text-xs text-base-content/70 mt-2">No agent has worked today yet</p>
    <template v-else>
      <div class="flex gap-2 mt-3">
        <div class="w-20 shrink-0">
          <div v-for="row in chart.rows" :key="row.project" class="h-6 leading-6 text-[11.5px] truncate" :title="row.project">{{ row.project }}</div>
        </div>
        <div class="relative flex-1 border-r-[1.5px] border-base-content" role="img" :aria-label="summary">
          <div v-for="tick in chart.ticks" :key="tick.left" class="absolute inset-y-0 w-px bg-base-300" :style="{ left: `${tick.left}%` }"></div>
          <div v-for="row in chart.rows" :key="row.project" class="relative h-6">
            <div
              v-for="(bar, i) in row.bars"
              :key="i"
              class="absolute inset-y-1 min-w-0.5 rounded-xs bg-(--chart-output-border)"
              :class="{ 'opacity-50': !bar.live }"
              :style="{ left: `${bar.left}%`, width: `${bar.width}%` }"
              :title="bar.title"
            ></div>
          </div>
        </div>
      </div>
      <div class="relative h-5 ml-22 text-[10.5px] text-base-content/70" aria-hidden="true">
        <span v-for="tick in chart.ticks" :key="tick.left" class="absolute top-1 -translate-x-1/2" :style="{ left: `${tick.left}%` }">{{ tick.label }}</span>
      </div>
    </template>
    <slot />
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { TodayResponse } from '../types/api';
import { formatSpan, shortTime } from '../utils/dates';
import { dayChart } from '../utils/today';

const props = defineProps<{ projects: TodayResponse['projects']; now: number }>();

const chart = computed(() => dayChart(props.projects, props.now, shortTime));
const summary = computed(() =>
  `When agents worked today. ${chart.value?.rows.map((r) => (r.worked ? `${r.project}: ${formatSpan(r.worked)}` : r.project)).join(', ')}`);
</script>
