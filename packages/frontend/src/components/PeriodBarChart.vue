<template>
  <ChartCard :title="title" :what="what" :loading="loading" :error="error" :empty="!data?.length" @retry="$emit('retry')">
    <div class="h-64">
      <Bar :data="chartData" :options="options" :aria-label="title" />
    </div>
  </ChartCard>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Bar } from 'vue-chartjs';
import { Chart as ChartJS, CategoryScale, LinearScale, BarElement, Tooltip } from 'chart.js';
import type { Granularity, TimeSeriesPoint } from '../types';
import { getChartThemeColors } from '../utils/chart-theme';
import { formatPeriod } from '../utils/dates';
import ChartCard from './ChartCard.vue';

ChartJS.register(CategoryScale, LinearScale, BarElement, Tooltip);

const props = defineProps<{
  title: string;
  what: string;
  data: TimeSeriesPoint[] | null;
  field: 'cost' | 'conversationCount';
  color: string;
  format: (n: number) => string;
  granularity: Granularity;
  loading: boolean;
  error: string | null;
}>();
defineEmits<{ retry: [] }>();

const chartData = computed(() => ({
  labels: (props.data ?? []).map((p) => formatPeriod(p.period, props.granularity)),
  datasets: [{ data: (props.data ?? []).map((p) => p[props.field]), backgroundColor: props.color, borderRadius: 4, maxBarThickness: 48 }],
}));

const options = computed(() => {
  const c = getChartThemeColors();
  return {
    responsive: true,
    animation: false as const,
    maintainAspectRatio: false,
    scales: {
      x: { grid: { display: false }, ticks: { color: c.text, maxRotation: 0, font: { size: 10 } } },
      y: {
        beginAtZero: true,
        grid: { color: c.grid },
        ticks: { color: c.text, maxTicksLimit: 6, callback: (v: number | string) => (props.field === 'cost' || Number.isInteger(Number(v)) ? props.format(Number(v)) : '') },
      },
    },
    plugins: {
      legend: { display: false },
      tooltip: { displayColors: false, callbacks: { label: (ctx: { parsed: { y: number | null } }) => props.format(ctx.parsed.y ?? 0) } },
    },
  };
});
</script>
