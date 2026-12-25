<template>
  <div v-if="collapsed" class="flex justify-center py-4">
    <Activity class="w-6 h-6 text-base-content/70" aria-hidden="true" />
  </div>
  <div v-else class="px-4 py-3">
    <div class="flex items-baseline justify-between gap-2 text-xs text-base-content/70">
      <span>
        <span class="text-xl leading-tight font-bold text-base-content">{{ perMinute > 0 ? formatTokenCount(perMinute) : 'Idle' }}</span>
        <template v-if="perMinute > 0"> tokens/min</template>
      </span>
      <span>Last hour</span>
    </div>
    <div class="flex items-end gap-0.5 h-10 mt-2" role="img" :aria-label="`${formatTokenCount(total)} tokens written in the last hour`">
      <!-- The full height is hoverable, not only the bar -->
      <div v-for="(bar, i) in bars" :key="i" class="flex-1 h-full flex items-end" :title="`${shortTime(`${bar.minute}:00Z`)}: ${formatTokenCount(bar.tokens)} tokens`">
        <div
          class="w-full min-h-0.5 rounded-t-xs bg-(--chart-output-border)"
          :class="{ 'opacity-50': i < bars.length - RECENT_BARS }"
          :style="{ height: `${(bar.tokens / highest) * 100}%` }"
        ></div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Activity } from '@lucide/vue';
import { useTokenRate } from '../composables/useTokenRate';
import { shortTime } from '../utils/dates';
import { formatTokenCount } from '../utils/format-tokens';

defineProps<{ collapsed: boolean }>();

/** About the minutes the number is an average of */
const RECENT_BARS = 3;

const { perMinute, bars } = useTokenRate();
const total = computed(() => bars.value.reduce((sum, b) => sum + b.tokens, 0));
const highest = computed(() => Math.max(1, ...bars.value.map((b) => b.tokens)));
</script>
