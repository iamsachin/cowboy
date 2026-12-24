<template>
  <ChartCard title="When you work" what="your hours" :loading="loading" :error="error" :empty="!data?.length" @retry="$emit('retry')">
    <p class="grow-0 text-xs text-base-content/70">Messages you sent, by weekday and hour</p>
    <table class="w-full table-fixed border-separate border-spacing-[3px] text-xs text-base-content/70">
      <colgroup><col class="w-8" /><col span="24" /></colgroup>
      <thead class="sr-only">
        <tr><th scope="col">Day</th><th v-for="h in 24" :key="h" scope="col">{{ hourLabel(h - 1) }}</th></tr>
      </thead>
      <tbody>
        <tr v-for="day in WEEK" :key="day">
          <th scope="row" class="text-left font-normal">{{ dayName(day, 'short') }}</th>
          <td
            v-for="h in 24"
            :key="h"
            class="h-5 rounded-xs hover:ring-1 hover:ring-base-content/50"
            :style="{ backgroundColor: `var(--heatmap-${level(count(day, h - 1))})` }"
            :title="`${dayName(day, 'long')}, ${hourLabel(h - 1)}: ${count(day, h - 1).toLocaleString('en-US')} message${count(day, h - 1) === 1 ? '' : 's'}`"
          ><span class="sr-only">{{ count(day, h - 1) }}</span></td>
        </tr>
      </tbody>
      <tfoot aria-hidden="true">
        <tr><td></td><td v-for="h in 8" :key="h" colspan="3" class="whitespace-nowrap">{{ hourLabel((h - 1) * 3) }}</td></tr>
      </tfoot>
    </table>
  </ChartCard>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { HourCount } from '../types';
import ChartCard from './ChartCard.vue';

const props = defineProps<{ data: HourCount[] | null; loading: boolean; error: string | null }>();
defineEmits<{ retry: [] }>();

const WEEK = [1, 2, 3, 4, 5, 6, 0]; // Monday first; 0 is Sunday

const counts = computed(() => new Map((props.data ?? []).map((d) => [d.weekday * 24 + d.hour, d.count])));
const count = (day: number, hour: number) => counts.value.get(day * 24 + hour) ?? 0;
const most = computed(() => Math.max(1, ...counts.value.values()));
const level = (n: number) => Math.ceil((n / most.value) * 4);

// 1 February 2026 was a Sunday
const dayName = (day: number, weekday: 'short' | 'long') => new Date(2026, 1, 1 + day).toLocaleString('en-US', { weekday });
const hourLabel = (hour: number) => new Date(2026, 1, 1, hour).toLocaleTimeString([], { hour: 'numeric' });
</script>
