<template>
  <div class="h-screen w-screen pt-0 p-2" style="background: transparent;">
    <!-- Arrow pointing up toward tray icon -->
    <div class="flex justify-center">
      <div class="w-4 h-4 bg-base-100 rotate-45 translate-y-2 z-10"></div>
    </div>
    <div class="flex flex-col flex-1 min-h-0 bg-base-100 text-base-content rounded-2xl overflow-hidden shadow-2xl" style="height: calc(100% - 8px);">

      <!-- View: Conversation list -->
      <template v-if="!selectedId">
        <div class="shrink-0 px-3 pt-3 pb-3 border-b border-base-300 flex justify-between gap-3">
          <div>
            <div class="text-xs text-base-content/70">Today</div>
            <div class="text-lg font-bold">{{ today ? formatCost(today.estimatedCost) : '--' }}</div>
          </div>
          <div class="text-right">
            <div class="text-xs text-base-content/70">5-hour window</div>
            <div class="text-lg font-bold">{{ windowLeft }}</div>
          </div>
        </div>
        <div class="flex-1 overflow-y-auto">
          <LoadError v-if="error" class="px-3" what="conversations" @retry="reload" />
          <div v-else-if="conversations.length === 0 && !loading" class="flex flex-col items-center justify-center h-full text-base-content/70">
            <p class="text-sm">No conversations</p>
          </div>
          <button
            v-for="conv in conversations"
            :key="conv.id"
            class="w-full text-left px-3 py-2.5 border-b border-base-300/50 hover:bg-base-200 transition-colors flex items-center gap-2"
            @click="selectedId = conv.id"
          >
            <span v-if="conv.isActive" class="inline-block w-2 h-2 rounded-full bg-success animate-pulse shrink-0" role="img" aria-label="Running"></span>
            <span v-else class="inline-block w-2 h-2 rounded-full bg-base-300 shrink-0" aria-hidden="true"></span>
            <div class="min-w-0 flex-1 overflow-hidden">
              <div class="text-sm truncate">{{ displayTitle(conv.title) }}</div>
              <div class="text-xs text-base-content/70 truncate">{{ conv.project }} · {{ relativeDate(conv.date, now) }}</div>
            </div>
          </button>
        </div>
      </template>

      <!-- View: Conversation detail -->
      <template v-else>
        <div class="shrink-0 px-3 pt-3 pb-2 border-b border-base-300 flex items-center gap-2">
          <button class="btn btn-ghost btn-xs btn-circle" aria-label="Back to the list" title="Back to the list" @click="selectedId = null">
            <ArrowLeft class="w-4 h-4" aria-hidden="true" />
          </button>
          <span class="text-sm font-semibold truncate">{{ selectedTitle }}</span>
          <span v-if="selectedIsActive" class="inline-block w-2 h-2 rounded-full bg-success animate-pulse shrink-0" role="img" aria-label="Running"></span>
        </div>
        <TrayConversationView :key="selectedId" :conversationId="selectedId!" />
      </template>

      <!-- Bottom bar -->
      <div class="shrink-0 px-3 py-2.5 flex items-center gap-2 border-t border-base-300">
        <button class="btn btn-sm btn-primary" @click="openCowboy">Open Cowboy</button>
        <button
          class="btn btn-sm btn-ghost btn-circle tooltip tooltip-top"
          :class="pinned ? 'text-primary' : 'text-base-content/70'"
          :data-tip="pinned ? 'Unpin panel' : 'Pin panel open'"
          :aria-label="pinned ? 'Unpin panel' : 'Pin panel open'"
          :aria-pressed="pinned"
          @click="togglePin"
        >
          <PinOff v-if="pinned" class="w-4 h-4" />
          <Pin v-else class="w-4 h-4" />
        </button>
        <div class="flex-1"></div>
        <button class="btn btn-sm btn-ghost text-base-content/70" @click="quitApp">
          Quit
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { ArrowLeft, Pin, PinOff } from 'lucide-vue-next';
import LoadError from '../components/LoadError.vue';
import TrayConversationView from '../components/TrayConversationView.vue';
import { useLiveFetch } from '../composables/useLiveFetch';
import { useUsageWindow, WINDOW_MS } from '../composables/useUsageWindow';
import type { ConversationListResponse, OverviewStats } from '../types';
import { cleanTitle } from '../utils/content-sanitizer';
import { formatSpan, localDay, relativeDate } from '../utils/dates';
import { formatCost } from '../utils/format-tokens';

const selectedId = ref<string | null>(null);
const pinned = ref(false);

const { data, error, loading, reload } = useLiveFetch<ConversationListResponse>(
  () => '/api/analytics/conversations?from=2020-01-01&limit=10&sort=updated&order=desc',
);
const conversations = computed(() => data.value?.rows ?? []);

const { usage, now } = useUsageWindow();
const day = computed(() => localDay(new Date(now.value)));
const { data: today } = useLiveFetch<OverviewStats>(() => `/api/analytics/overview?from=${day.value}&to=${day.value}`);

const windowLeft = computed(() => {
  if (!usage.value) return '--';
  if (!usage.value.current) return 'Not started';
  const left = Date.parse(usage.value.current.start) + WINDOW_MS - now.value;
  return left > 0 ? `${formatSpan(left)} left` : 'Ended';
});

// --- Make window background transparent ---
document.documentElement.style.background = 'transparent';
document.body.style.background = 'transparent';

const selected = computed(() => conversations.value.find((c) => c.id === selectedId.value));
const selectedTitle = computed(() => displayTitle(selected.value?.title ?? null));
const selectedIsActive = computed(() => selected.value?.isActive ?? false);

function displayTitle(title: string | null): string {
  return cleanTitle(title || '') || 'Untitled';
}

// Syncs to Rust, which hides the panel when it loses focus
function togglePin() {
  pinned.value = !pinned.value;
  invoke('set_tray_pinned', { pinned: pinned.value });
}

/** Opens the main window, on the conversation that is open here. */
function openCowboy() {
  invoke('show_main_window', { path: selectedId.value ? `/conversations/${selectedId.value}` : null });
}

function quitApp() {
  invoke('quit_app');
}
</script>
