<template>
  <div ref="panel" class="w-screen pt-0 p-2" style="background: transparent;">
    <!-- Arrow pointing up toward tray icon -->
    <div class="flex justify-center">
      <div class="w-4 h-4 bg-base-100 rotate-45 translate-y-2 z-10"></div>
    </div>
    <div
      class="flex flex-col bg-base-100 text-base-content rounded-2xl overflow-hidden shadow-2xl"
      :style="{ [selectedId ? 'height' : 'maxHeight']: `${MAX_HEIGHT}px` }"
    >

      <!-- View: Today -->
      <template v-if="!selectedId">
        <div class="shrink-0 px-4 py-3.5 border-b border-base-300 text-[13px] text-base-content/70">
          <span class="text-lg leading-tight font-bold text-base-content">{{ overview ? formatCost(overview.estimatedCost) : '--' }}</span> today
        </div>
        <div class="min-h-0 overflow-y-auto divide-y divide-base-300">
          <LoadError v-if="todayError || error" class="px-3" what="today" @retry="retry" />
          <template v-else>
            <!-- Without Claude's own numbers, Cowboy's estimate of the 5-hour window -->
            <TrayLimits v-if="currentLimits.length" :limits="currentLimits" :updatedAt="limits!.updatedAt!" :now="now" />
            <TrayWindow v-else-if="usage && limitsChecked" :usage="usage" :now="now" :running="running.length > 0" />
            <TrayDay v-if="today" :projects="today.projects" :now="now">
              <dl class="flex justify-between gap-2 mt-4">
                <div v-for="n in numbers" :key="n.label" class="flex flex-col-reverse gap-0.5" :title="n.title">
                  <dt class="text-[11.5px] text-base-content/70">{{ n.label }}</dt>
                  <dd class="text-[15px] font-bold tabular-nums">{{ n.value }}</dd>
                </div>
              </dl>
            </TrayDay>
            <section v-if="data">
              <div class="flex items-baseline justify-between px-4 pt-4 pb-1">
                <h2 class="text-[13px] font-semibold">Running now</h2>
                <span v-if="running.length" class="text-xs text-base-content/70">{{ running.length }}</span>
              </div>
              <p v-if="!running.length" class="px-4 pt-1 pb-4 text-xs text-base-content/70">Nothing is running</p>
              <div v-else class="divide-y divide-base-300">
                <TrayChat
                  v-for="conv in running"
                  :key="conv.id"
                  :chat="conv"
                  :title="displayTitle(conv.title)"
                  :activity="today?.running.find((r) => r.id === conv.id)"
                  :now="now"
                  @open="selectedId = conv.id"
                />
              </div>
            </section>
          </template>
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
      <div class="shrink-0 px-4 py-3 flex items-center gap-1 border-t border-base-300">
        <button class="btn btn-sm btn-primary mr-auto" @click="openCowboy">Open Cowboy</button>
        <button
          class="btn btn-sm btn-ghost btn-circle"
          :class="pinned ? 'text-primary' : 'text-base-content/70'"
          :title="pinned ? 'Unpin panel' : 'Pin panel open'"
          :aria-label="pinned ? 'Unpin panel' : 'Pin panel open'"
          :aria-pressed="pinned"
          @click="togglePin"
        >
          <PinOff v-if="pinned" class="w-4 h-4" />
          <Pin v-else class="w-4 h-4" />
        </button>
        <button class="btn btn-sm btn-ghost btn-circle text-base-content/70" title="Quit Cowboy" aria-label="Quit Cowboy" @click="quitApp">
          <Power class="w-4 h-4" />
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { ArrowLeft, Pin, PinOff, Power } from 'lucide-vue-next';
import LoadError from '../components/LoadError.vue';
import TrayChat from '../components/TrayChat.vue';
import TrayConversationView from '../components/TrayConversationView.vue';
import TrayDay from '../components/TrayDay.vue';
import TrayLimits from '../components/TrayLimits.vue';
import TrayWindow from '../components/TrayWindow.vue';
import { useLiveFetch } from '../composables/useLiveFetch';
import { useUsageWindow } from '../composables/useUsageWindow';
import type { ConversationListResponse, OverviewStats } from '../types';
import type { LimitsResponse, TodayResponse } from '../types/api';
import { cleanTitle } from '../utils/content-sanitizer';
import { formatSpan, localDay } from '../utils/dates';
import { formatCost } from '../utils/format-tokens';

const selectedId = ref<string | null>(null);
const pinned = ref(false);

/** Leaves room for the menu bar on small screens; longer content scrolls. */
const MAX_HEIGHT = Math.min(950, window.screen.availHeight - 40);

const { data, error, reload } = useLiveFetch<ConversationListResponse>(
  () => '/api/analytics/conversations?from=2020-01-01&limit=10&sort=updated&order=desc',
);
const conversations = computed(() => data.value?.rows ?? []);
const running = computed(() => conversations.value.filter((c) => c.isActive));

const { usage, now } = useUsageWindow();
const day = computed(() => localDay(new Date(now.value)));
const { data: overview } = useLiveFetch<OverviewStats>(() => `/api/analytics/overview?from=${day.value}&to=${day.value}`);

const { data: today, error: todayError, reload: reloadToday } = useLiveFetch<TodayResponse>(
  () => `/api/analytics/today?dayStart=${new Date(`${day.value}T00:00:00`).toISOString()}`,
);

const { data: limits, error: limitsError, refresh: refreshLimits } = useLiveFetch<LimitsResponse>(() => '/api/limits');
const limitsTimer = setInterval(refreshLimits, 60_000); // the file changes without a live update
onUnmounted(() => clearInterval(limitsTimer));
const limitsChecked = computed(() => limits.value !== null || limitsError.value !== null);
/** After its reset, the last known percentage says nothing any more. */
const currentLimits = computed(() => (limits.value?.limits ?? []).filter((l) => Date.parse(l.resetsAt) > now.value));

function retry() {
  reload();
  reloadToday();
}

const numbers = computed(() => {
  const t = today.value;
  if (!t) return [];
  const usual = t.usualCost && overview.value ? Math.round((overview.value.estimatedCost / t.usualCost - 1) * 100) : null;
  return [
    { value: t.filesChanged, label: t.filesChanged === 1 ? 'file' : 'files', title: 'Files changed with the edit tools' },
    { value: t.commands, label: t.commands === 1 ? 'command' : 'commands', title: `${t.commandsFailed} failed` },
    { value: formatSpan(t.longestRunMs), label: 'longest solo', title: 'Longest stretch an agent worked without you' },
    {
      value: usual === null ? '–' : `${usual > 0 ? '+' : ''}${usual}%`,
      label: 'vs usual cost',
      title: t.usualCost ? `Usually ${formatCost(t.usualCost)} by this time, on days with use in the last 30 days` : 'No use in the last 30 days to compare with',
    },
  ];
});

// The window is as high as the panel
const panel = ref<HTMLElement | null>(null);
const observer = new ResizeObserver(() => {
  if (isTauri() && panel.value) invoke('fit_tray_panel', { height: panel.value.offsetHeight });
});
onMounted(() => observer.observe(panel.value!));
onUnmounted(() => observer.disconnect());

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
