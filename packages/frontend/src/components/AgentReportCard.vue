<template>
  <div class="bg-base-200 border border-base-300 rounded-lg px-4 py-2 text-sm">
    <button class="w-full flex items-center gap-2 min-h-6 text-left cursor-pointer" :aria-expanded="open" @click="open = !open">
      <ChevronRight class="w-3.5 h-3.5 shrink-0 transition-transform" :class="{ 'rotate-90': open }" aria-hidden="true" />
      <Bot class="w-4 h-4 shrink-0 text-info" aria-hidden="true" />
      <span class="font-medium min-w-0 break-words">{{ turn.title }}</span>
      <time class="ml-auto shrink-0 text-xs text-base-content/70">{{ formatTime(turn.message.createdAt) }}</time>
    </button>
    <div v-if="open" class="thinking-content answer mt-1 pl-[22px]" v-html="renderMarkdown(turn.text)"></div>
    <p v-else class="pl-[22px] text-base-content/70 line-clamp-2">{{ preview }}</p>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Bot, ChevronRight } from 'lucide-vue-next';
import type { AgentReportTurn } from '../composables/useGroupedTurns';
import { useOpenItem } from '../composables/useOpenItem';
import { formatTime } from '../utils/content-parser';
import { renderMarkdown } from '../utils/render-markdown';
import { plainStart } from '../utils/turn-helpers';

const props = defineProps<{ turn: AgentReportTurn }>();

/** The start of the report without its headings, which say little on their own. */
const preview = computed(() => {
  const words = props.turn.text.split('\n').filter((line) => !/^\s*#/.test(line)).map(plainStart).filter(Boolean).join(' ');
  return (words || plainStart(props.turn.text)).slice(0, 400);
});

const open = useOpenItem(() => props.turn.message.id);
</script>

<style>
@import '../styles/markdown-content.css';
</style>
