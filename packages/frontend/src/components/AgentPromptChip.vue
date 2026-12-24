<template>
  <div class="flex flex-col items-start my-1 w-full">
    <button
      class="cursor-pointer select-none flex text-left items-center gap-2 px-3 py-1 rounded-full bg-success/10 text-success text-xs hover:bg-success/20 transition-colors"
      @click="expanded = !expanded"
      :aria-expanded="expanded"
    >
      <ChevronRight
        class="w-3 h-3 shrink-0 transition-transform"
        :class="{ 'rotate-90': expanded }"
      />
      <BotIcon class="w-3 h-3 shrink-0" />
      <span>{{ summaryLabel }}</span>
    </button>

    <Transition name="fade">
      <div
        v-if="expanded"
        class="mt-2 w-full max-w-xl bg-base-200 border border-base-300 rounded-lg overflow-hidden"
      >
        <div class="px-3 py-2">
          <div class="max-h-60 overflow-y-auto text-xs text-base-content/70 whitespace-pre-wrap break-words">
            {{ turn.message.content }}
          </div>
        </div>
      </div>
    </Transition>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { ChevronRight, BotIcon } from 'lucide-vue-next';
import type { AgentPromptTurn } from '../composables/useGroupedTurns';
import { useOpenItem } from '../composables/useOpenItem';

const props = defineProps<{
  turn: AgentPromptTurn;
}>();

const expanded = useOpenItem(() => props.turn.message.id);

const summaryLabel = computed(() => {
  if (props.turn.description) {
    return `Agent prompt: ${props.turn.description}`;
  }
  // Derive a short label from the first line of content
  const firstLine = (props.turn.message.content || '').split('\n')[0].slice(0, 60);
  return `Agent prompt: ${firstLine}${firstLine.length >= 60 ? '...' : ''}`;
});
</script>

<style scoped>
.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.15s ease;
}
.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}
</style>
