<template>
  <div class="mb-3">
    <div class="flex items-center gap-3 text-xs">
      <span class="flex-1 border-t border-base-content/20" aria-hidden="true"></span>
      <button class="flex items-center gap-1 min-h-6 px-3 rounded-full bg-warning/15 cursor-pointer hover:bg-warning/25" :aria-expanded="open" @click="open = !open">
        Break of {{ breakLength(line.gapMinutes) }}{{ line.during ? ' during this answer' : '' }} ·
        {{ extra === null ? `${formatTokenCount(line.tokens)} tokens read again` : `about ${formatCost(extra)} extra` }}
        <ChevronDown class="w-3.5 h-3.5 shrink-0 transition-transform duration-200" :class="{ 'rotate-180': open }" aria-hidden="true" />
      </button>
      <span class="flex-1 border-t border-base-content/20" aria-hidden="true"></span>
    </div>

    <div v-if="open" class="mt-2 bg-base-200 rounded-lg p-4 text-sm">
      <p>Claude Code keeps a conversation ready for {{ line.cacheMinutes === 60 ? '1 hour' : `${line.cacheMinutes} minutes` }}. The break was longer, so Claude had to read it again.</p>
      <dl class="my-2 grid grid-cols-[auto_auto] justify-start gap-x-5 gap-y-1 tabular-nums">
        <dt class="text-base-content/70">Read again</dt><dd>{{ formatTokenCount(line.tokens) }} tokens</dd>
        <template v-if="line.cost !== null && line.cachedCost !== null">
          <dt class="text-base-content/70">Price now</dt><dd>{{ formatCost(line.cost) }}</dd>
          <dt class="text-base-content/70">Without the break</dt><dd>{{ formatCost(line.cachedCost) }}</dd>
        </template>
      </dl>
      <p class="text-base-content/70">For a new topic after a long break, a new conversation is cheaper. /compact before the break helps too.</p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { ChevronDown } from '@lucide/vue';
import { useOpenItem } from '../composables/useOpenItem';
import { formatCost, formatTokenCount } from '../utils/format-tokens';
import { breakLength, extraCost, type BreakLine } from '../utils/turn-helpers';

const props = defineProps<{ line: BreakLine }>();

const open = useOpenItem(() => `break:${props.line.at}`);
const extra = computed(() => extraCost(props.line));
</script>
