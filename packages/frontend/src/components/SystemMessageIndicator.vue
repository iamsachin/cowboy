<template>
  <div class="flex flex-col items-start my-1 w-full">
    <!-- Collapsed indicator (default) -->
    <button
      class="cursor-pointer select-none flex text-left items-center gap-1.5 min-h-6 px-1 rounded text-base-content/70 text-xs hover:text-base-content"
      @click="expanded = !expanded"
      :aria-expanded="expanded"
    >
      <ChevronRight
        class="w-3 h-3 shrink-0 transition-transform"
        :class="{ 'rotate-90': expanded }"
      />
      <span>{{ summaryLabel }}</span>
    </button>

    <!-- Expanded content (shown below the indicator, in-flow) -->
    <Transition name="fade">
      <div
        v-if="expanded"
        class="mt-2 w-full max-w-xl bg-base-200 border border-base-300 rounded-lg overflow-hidden"
      >
        <div
          v-for="(msg, idx) in group.messages"
          :key="msg.id"
          class="px-3 py-2 border-b border-base-300 last:border-0"
        >
          <div class="flex items-center gap-1.5 mb-1">
            <span class="badge badge-ghost badge-xs">{{ categoryLabel(group.categories[idx]) }}</span>
          </div>
          <div class="relative">
            <div
              class="thinking-content text-xs text-base-content/70 break-words overflow-hidden transition-[max-height] duration-200"
              :class="fullyExpanded.has(msg.id) ? 'max-h-none' : 'max-h-40'"
              v-html="renderMarkdown(stripXmlTags(msg.content || ''))"
            ></div>
            <div
              v-if="!fullyExpanded.has(msg.id)"
              class="absolute bottom-0 left-0 right-0 h-8 bg-gradient-to-t from-base-200 to-transparent flex items-end justify-center"
            >
              <button
                class="flex items-center gap-1 text-xs text-base-content/70 hover:text-base-content/80 pb-0.5"
                @click="fullyExpanded.add(msg.id)"
              >
                <ChevronsDown class="w-3 h-3" />
                <span>Show full</span>
              </button>
            </div>
          </div>
        </div>
      </div>
    </Transition>
  </div>
</template>

<script setup lang="ts">
import { reactive, computed } from 'vue';
import { ChevronRight, ChevronsDown } from 'lucide-vue-next';
import type { SystemGroup, SystemMessageCategory } from '../composables/useGroupedTurns';
import { useOpenItem } from '../composables/useOpenItem';
import { stripXmlTags } from '../utils/content-sanitizer';
import { renderMarkdown } from '../utils/render-markdown';

const props = defineProps<{
  group: SystemGroup;
}>();

const expanded = useOpenItem(() => props.group.messages[0].id);
const fullyExpanded = reactive(new Set<string>());

/** What happened, in words: one, and more than one. */
const categoryLabels: Record<SystemMessageCategory, [string, string]> = {
  'system-reminder': ['reminder', 'reminders'],
  'skill-instruction': ['command instruction', 'command instructions'],
  'skill-definition': ['skill loaded', 'skills loaded'],
  'objective': ['command instruction', 'command instructions'],
  'system-caveat': ['note about a local command', 'notes about local commands'],
  'task-notification': ['background task update', 'background task updates'],
  'interrupt': ['you stopped the agent', 'you stopped the agent'],
  'image-note': ['image note', 'image notes'],
  'usage-limit': ['usage limit notice', 'usage limit notices'],
  'continued': ['summary of the earlier part', 'summaries of the earlier part'],
  'other': ['automatic note', 'automatic notes'],
};
const capitalise = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

const categoryLabel = (category: SystemMessageCategory): string => capitalise((categoryLabels[category] ?? categoryLabels.other)[0]);

const summaryLabel = computed(() => {
  const counts = new Map<string, { labels: [string, string]; count: number }>();
  for (const category of props.group.categories) {
    const labels = categoryLabels[category] ?? categoryLabels.other;
    counts.set(labels[0], { labels, count: (counts.get(labels[0])?.count ?? 0) + 1 });
  }
  const parts = [...counts.values()].map(({ labels: [one, many], count }) => (count === 1 || one === many ? one : `${count} ${many}`));
  return capitalise(parts.join(', '));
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

<style>
@import '../styles/markdown-content.css';
</style>
