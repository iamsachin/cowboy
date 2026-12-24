<template>
  <div>
    <!-- Compaction is routine, so it is a quiet line and not a warning -->
    <component
      :is="turn.summary ? 'button' : 'div'"
      class="w-full flex items-center gap-3 min-h-6 text-xs text-base-content/70"
      :class="{ 'cursor-pointer': turn.summary }"
      :aria-expanded="turn.summary ? expanded : undefined"
      @click="expanded = !expanded"
    >
      <span class="flex-1 border-t border-base-content/20" aria-hidden="true"></span>
      <span class="flex items-center gap-1">
        Context compacted<template v-if="turn.tokensBefore != null && turn.tokensAfter != null">
          · {{ formatTokenCount(turn.tokensBefore) }} → {{ formatTokenCount(turn.tokensAfter) }}</template>
        <ChevronDown
          v-if="turn.summary"
          class="w-3.5 h-3.5 shrink-0 transition-transform duration-200"
          :class="{ 'rotate-180': expanded }"
          aria-hidden="true"
        />
      </span>
      <span class="flex-1 border-t border-base-content/20" aria-hidden="true"></span>
    </component>

    <div v-if="expanded && turn.summary" class="mt-2 bg-base-200 rounded-lg p-4 max-h-[300px] overflow-y-auto">
      <div class="thinking-content text-sm text-base-content/70" v-html="renderedSummary"></div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { ChevronDown } from 'lucide-vue-next';
import type { CompactionTurn } from '../composables/useGroupedTurns';
import { useOpenItem } from '../composables/useOpenItem';
import { formatTokenCount } from '../utils/format-tokens';
import { renderMarkdown } from '../utils/render-markdown';

const props = defineProps<{
  turn: CompactionTurn;
}>();

const expanded = useOpenItem(() => props.turn.id);
const renderedSummary = computed(() => renderMarkdown(props.turn.summary ?? ''));
</script>

<style>
@import '../styles/markdown-content.css';
</style>
