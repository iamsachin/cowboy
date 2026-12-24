<template>
  <Teleport to="body">
    <Transition name="palette-fade">
      <div
        v-if="isOpen"
        class="fixed inset-0 z-50 flex items-start justify-center pt-[15vh]"
      >
        <!-- Backdrop -->
        <div class="fixed inset-0 bg-black/40" @click="close" />

        <!-- Palette -->
        <div
          class="relative z-10 w-full max-w-lg rounded-box bg-base-100 shadow-2xl border border-base-300 overflow-hidden"
          role="dialog"
          aria-modal="true"
          aria-label="Search and commands"
        >
          <!-- Focus stays in the input; the arrow keys move through the list -->
          <div class="flex items-center gap-2 px-4 py-3 border-b border-base-300">
            <Search class="w-5 h-5 text-base-content/70 shrink-0" aria-hidden="true" />
            <input
              ref="inputRef"
              v-model="query"
              type="text"
              class="w-full bg-transparent outline-none"
              placeholder="Search conversations, pages and actions"
              aria-label="Search conversations, pages and actions"
              role="combobox"
              aria-expanded="true"
              aria-controls="palette-results"
              :aria-activedescendant="allResults.length > 0 ? `palette-${highlightedIndex}` : undefined"
              @keydown.arrow-up.prevent="navigateUp"
              @keydown.arrow-down.prevent="navigateDown"
              @keydown.enter.prevent="select"
              @keydown.escape.prevent="close"
              @keydown.tab.prevent
            />
            <span v-if="loading" class="loading loading-spinner loading-sm text-base-content/70" role="status" aria-label="Searching" />
          </div>

          <!-- Results -->
          <div id="palette-results" ref="listRef" class="max-h-80 overflow-y-auto py-1" role="listbox" aria-label="Results">
            <template v-for="(result, idx) in allResults" :key="idx">
              <div
                v-if="result.type !== allResults[idx - 1]?.type"
                class="px-3 py-1 text-xs font-semibold uppercase text-base-content/70"
                :class="{ 'mt-1': idx > 0 }"
                role="presentation"
              >
                {{ HEADINGS[result.type] }}
              </div>
              <div
                :id="`palette-${idx}`"
                class="flex items-center gap-3 px-3 py-2 cursor-pointer"
                :class="idx === highlightedIndex ? 'bg-base-300' : ''"
                role="option"
                :aria-selected="idx === highlightedIndex"
                @mousemove="highlightedIndex = idx"
                @click="selectAt(idx)"
              >
                <component :is="icon(result)" class="w-4 h-4 text-base-content/70 shrink-0" aria-hidden="true" />
                <div class="flex-1 min-w-0">
                  <div class="text-sm truncate">{{ title(result) }}</div>
                  <div v-if="detail(result)" class="text-xs text-base-content/70 truncate">{{ detail(result) }}</div>
                </div>
              </div>
            </template>

            <div v-if="searchFailed" class="px-3 py-3 text-sm text-error" role="alert">
              Couldn't search conversations.
              <button class="link" @click="retrySearch">Try again</button>
            </div>
            <p v-else-if="allResults.length === 0" class="px-3 py-6 text-center text-sm text-base-content/70">
              {{ loading || query.trim() !== searchedFor ? 'Searching…' : 'No results found' }}
            </p>
          </div>

          <!-- Footer hint -->
          <div class="flex items-center gap-3 px-3 py-2 border-t border-base-300 text-xs text-base-content/70">
            <span><kbd class="kbd kbd-xs">↑↓</kbd> Navigate</span>
            <span><kbd class="kbd kbd-xs">↵</kbd> Open</span>
            <span><kbd class="kbd kbd-xs">esc</kbd> Close</span>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, watch, nextTick, type Component } from 'vue';
import {
  Search,
  LayoutDashboard,
  MessageSquare,
  Bot,
  BarChart3,
  Brain,
  Settings,
  Zap,
} from 'lucide-vue-next';
import { useRouter } from 'vue-router';
import { useCommandPalette, type PaletteResult } from '../composables/useCommandPalette';
import { cleanTitle } from '../utils/content-sanitizer';
import { relativeDate } from '../utils/dates';

const {
  isOpen,
  query,
  loading,
  searchFailed,
  searchedFor,
  retrySearch,
  allResults,
  highlightedIndex,
  close,
  navigateUp,
  navigateDown,
  select,
} = useCommandPalette(useRouter());

const inputRef = ref<HTMLInputElement | null>(null);
const listRef = ref<HTMLElement | null>(null);

// Focus goes to the input, and back to where it was after closing
let focusedBefore: HTMLElement | null = null;
watch(isOpen, async (open) => {
  if (open) focusedBefore = document.activeElement as HTMLElement | null;
  await nextTick();
  if (open) inputRef.value?.focus();
  else focusedBefore?.focus({ preventScroll: true });
});

watch(highlightedIndex, async (idx) => {
  await nextTick();
  listRef.value?.querySelector(`#palette-${idx}`)?.scrollIntoView({ block: 'nearest' });
});

const HEADINGS: Record<PaletteResult['type'], string> = {
  'current-subagent': 'In this conversation',
  page: 'Pages',
  conversation: 'Conversations',
  'recent-subagent': 'Recent sub-agents',
  action: 'Actions',
};

const PAGE_ICONS: Record<string, Component> = { LayoutDashboard, MessageSquare, BarChart3, Brain, Settings };

function icon(result: PaletteResult): Component {
  if (result.type === 'page') return PAGE_ICONS[result.item.icon];
  if (result.type === 'conversation') return MessageSquare;
  return result.type === 'action' ? Zap : Bot;
}

function title(result: PaletteResult): string {
  switch (result.type) {
    case 'conversation': return cleanTitle(result.item.title) || 'Untitled';
    case 'current-subagent': return `${result.index + 1}. ${result.item.description}`;
    case 'recent-subagent': return result.item.description;
    default: return result.item.name;
  }
}

function detail(result: PaletteResult): string {
  switch (result.type) {
    case 'conversation': return [result.item.project, relativeDate(result.item.date)].filter(Boolean).join(' · ');
    case 'current-subagent': return result.item.status;
    case 'recent-subagent': return [result.item.status, relativeDate(result.item.timestamp)].filter(Boolean).join(' · ');
    default: return '';
  }
}

function selectAt(idx: number) {
  highlightedIndex.value = idx;
  select();
}
</script>

<style scoped>
.palette-fade-enter-active,
.palette-fade-leave-active {
  transition: opacity 0.15s ease;
}
.palette-fade-enter-from,
.palette-fade-leave-to {
  opacity: 0;
}
</style>
