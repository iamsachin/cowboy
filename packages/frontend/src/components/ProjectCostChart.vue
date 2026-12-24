<template>
  <ChartCard :title="title" what="costs" :loading="loading" :error="error" :empty="costs.series.length === 0" @retry="$emit('retry')">
    <ul class="flex flex-wrap gap-x-4 gap-y-1 text-xs text-base-content/70">
      <li v-for="(s, i) in costs.series" :key="s.name" class="flex items-center gap-1.5 min-w-0">
        <span class="w-2.5 h-2.5 rounded-xs shrink-0" :style="{ backgroundColor: colorVar(s.other, i) }" aria-hidden="true"></span>
        <span class="truncate">{{ s.name }}</span>
      </li>
    </ul>
    <div class="h-52">
      <Bar :data="chartData" :options="options" :aria-label="`${title}. The projects table has the totals.`" />
    </div>
  </ChartCard>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Bar } from 'vue-chartjs';
import { Chart as ChartJS, CategoryScale, LinearScale, BarElement, Tooltip } from 'chart.js';
import type { Granularity } from '../types';
import { getChartThemeColors } from '../utils/chart-theme';
import { formatPeriod } from '../utils/dates';
import { formatCost } from '../utils/format-tokens';
import type { ProjectCosts } from '../utils/project-costs';
import ChartCard from './ChartCard.vue';

ChartJS.register(CategoryScale, LinearScale, BarElement, Tooltip);

const props = defineProps<{
  title: string;
  costs: ProjectCosts;
  granularity: Granularity;
  loading: boolean;
  error: string | null;
}>();
defineEmits<{ retry: [] }>();

const colorVar = (other: boolean, i: number) => `var(--chart-project-${other ? 'other' : i + 1})`;

const chartData = computed(() => {
  const { projects, projectOther } = getChartThemeColors();
  return {
    labels: props.costs.periods.map((p) => formatPeriod(p, props.granularity)),
    datasets: props.costs.series.map((s, i) => ({
      label: s.name,
      data: s.costs,
      backgroundColor: s.other ? projectOther : projects[i],
      maxBarThickness: 24,
      // A gap between the parts, without a line at the bottom of the bar
      borderColor: 'transparent',
      borderWidth: { top: i < props.costs.series.length - 1 ? 2 : 0 },
      borderSkipped: false as const,
    })),
  };
});

const options = computed(() => {
  const c = getChartThemeColors();
  return {
    responsive: true,
    animation: false as const,
    maintainAspectRatio: false,
    interaction: { mode: 'index' as const, intersect: false },
    scales: {
      x: { stacked: true, grid: { display: false }, ticks: { color: c.text, maxRotation: 0, font: { size: 10 } } },
      y: {
        stacked: true,
        beginAtZero: true,
        grid: { color: c.grid },
        ticks: { color: c.text, maxTicksLimit: 5, callback: (v: number | string) => formatCost(Number(v)) },
      },
    },
    plugins: {
      legend: { display: false },
      tooltip: {
        filter: (item: { parsed: { y: number | null } }) => !!item.parsed.y,
        callbacks: { label: (ctx: { dataset: { label?: string }; parsed: { y: number | null } }) => ` ${formatCost(ctx.parsed.y ?? 0)} ${ctx.dataset.label}` },
      },
    },
  };
});
</script>
