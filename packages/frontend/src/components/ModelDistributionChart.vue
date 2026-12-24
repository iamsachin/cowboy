<template>
  <ChartCard title="Model Distribution" what="models" :loading="loading" :error="error" :empty="total === 0" @retry="$emit('retry')">
    <ul class="space-y-3">
      <li v-for="m in rows" :key="m.model">
        <div class="flex items-baseline justify-between gap-3 text-sm">
          <span class="truncate" :title="m.model">{{ m.model }}</span>
          <span class="shrink-0 tabular-nums">
            {{ share(m.totalTokens) }}
            <span class="text-base-content/70 text-xs">{{ formatTokenCount(m.totalTokens) }}</span>
          </span>
        </div>
        <div class="mt-1 h-2 rounded-full bg-base-300" aria-hidden="true">
          <div class="h-2 rounded-full bg-primary" :style="{ width: `max(2px, ${(m.totalTokens / total) * 100}%)` }"></div>
        </div>
      </li>
    </ul>
  </ChartCard>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { ModelDistributionEntry } from '../types';
import { formatTokenCount } from '../utils/format-tokens';
import ChartCard from './ChartCard.vue';

const props = defineProps<{
  data: ModelDistributionEntry[] | null;
  loading: boolean;
  error: string | null;
}>();
defineEmits<{ retry: [] }>();

const MAX_ROWS = 7;

const total = computed(() => (props.data ?? []).reduce((sum, m) => sum + m.totalTokens, 0));

const rows = computed(() => {
  const sorted = [...(props.data ?? [])].sort((a, b) => b.totalTokens - a.totalTokens);
  if (sorted.length <= MAX_ROWS) return sorted;
  const rest = sorted.slice(MAX_ROWS - 1);
  return [
    ...sorted.slice(0, MAX_ROWS - 1),
    { model: `${rest.length} more models`, totalTokens: rest.reduce((sum, m) => sum + m.totalTokens, 0) },
  ];
});

function share(tokens: number): string {
  const pct = (tokens / total.value) * 100;
  return pct > 0 && pct < 1 ? '<1%' : `${Math.round(pct)}%`;
}
</script>
