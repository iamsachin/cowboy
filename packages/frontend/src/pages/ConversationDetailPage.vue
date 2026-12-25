<template>
  <div class="transition-[padding] duration-200" :style="{ paddingRight: (timelineShown && !narrow) ? (timelineWidth + 16) + 'px' : '0' }">
    <div ref="pageRef" class="flex-1 min-w-0 p-4 max-w-5xl mx-auto">
      <!-- Loading state -->
      <div v-if="loading" class="flex justify-center items-center min-h-[60vh]">
        <span class="loading loading-spinner loading-lg"></span>
      </div>

      <!-- Not found state -->
      <div v-else-if="notFound" class="flex flex-col items-center justify-center min-h-[40vh] gap-4">
        <div role="alert" class="alert alert-warning max-w-md">
          <AlertTriangle class="w-5 h-5" />
          <span>Conversation not found</span>
        </div>
        <BackButton />
      </div>

      <!-- Error state -->
      <div v-else-if="error" class="flex flex-col items-center justify-center min-h-[40vh] gap-4">
        <LoadError what="this conversation" @retry="fetchDetail" />
        <BackButton />
      </div>

      <!-- Success state -->
      <template v-else-if="data">
        <!-- Back link -->
        <div class="flex items-center gap-1 mb-4" data-tauri-drag-region="deep">
          <BackButton />
          <router-link
            v-if="data.conversation.parentConversationId"
            :to="'/conversations/' + data.conversation.parentConversationId"
            class="btn btn-ghost btn-sm gap-1"
          >
            <ArrowUpLeft class="w-4 h-4" />
            Parent: {{ data.conversation.parentTitle || 'Unknown' }}
          </router-link>
        </div>

        <!-- Metadata header bar -->
        <div class="bg-base-200 rounded-lg p-4 mb-6">
          <h1 class="text-xl font-bold mb-3 flex items-center gap-2">
            <span class="break-words min-w-0">{{ displayTitle }}</span>
            <span v-if="data.conversation.isActive" class="pulse-dot inline-block shrink-0" role="img" aria-label="Running" title="Running"></span>
            <StarButton v-if="!data.conversation.parentConversationId" :id="id" :starred="data.conversation.starred ?? false" />
          </h1>
          <div class="flex flex-wrap items-center gap-1 mb-3">
            <ResumeButton v-if="data.conversation.agent === 'claude-code' && !data.conversation.parentConversationId" :id="id" />
            <div class="dropdown">
              <!-- WebKit gives a clicked button the focus, which opens the menu, only with a tabindex -->
              <button tabindex="0" class="btn btn-sm btn-ghost" aria-haspopup="menu">
                <Download class="w-4 h-4" aria-hidden="true" />
                Export
              </button>
              <ul class="dropdown-content menu bg-base-300 rounded-box z-30 w-40 p-2 shadow">
                <li><button @click="exportAs('md')">Markdown</button></li>
                <li><button @click="exportAs('json')">JSON</button></li>
                <li><button @click="exportAs('txt')">Plain text</button></li>
              </ul>
            </div>
            <button class="btn btn-sm btn-ghost" :aria-pressed="timelineShown" @click="handleToggle">
              <PanelRight class="w-4 h-4" :class="{ 'text-primary': timelineShown }" aria-hidden="true" />
              Timeline
            </button>
          </div>
          <dl class="flex flex-wrap gap-x-6 gap-y-2 text-sm">
            <div v-for="fact in facts" :key="fact.label" class="flex items-baseline gap-1">
              <dt class="text-base-content/70">{{ fact.label }}:</dt>
              <dd :title="fact.title">
                <ProjectLink v-if="fact.label === 'Project'" :name="data.conversation.project" />
                <template v-else>{{ fact.value }}</template>
                <span v-for="note in fact.notes" :key="note.text" class="ml-1 text-xs" :class="note.class">{{ note.text }}</span>
              </dd>
            </div>
          </dl>
        </div>

        <!-- Sub-agent overview chip strip (IMPR-2) -->
        <SubagentOverviewStrip
          :subagents="subagentList"
          :aggregate="subagentAggregate"
          :costs="data.subagentCosts"
          @jump-to="handleSubagentJump"
        />

        <ConversationInsights
          :turns="detailRef?.turns ?? []"
          :detail="data"
          @go-to="(key, toolCallId) => detailRef?.goTo(key, toolCallId, true)"
        />

        <!-- Conversation timeline -->
        <ConversationDetail
          ref="detailRef"
          :messages="data.messages"
          :toolCalls="data.toolCalls"
          :tokenUsageByMessage="data.tokenUsageByMessage"
          :compactionEvents="data.compactionEvents ?? []"
          :subagentCosts="data.subagentCosts"
          :rereads="data.rereads"
          :conversationId="id"
          :newGroupKeys="newGroupKeys"
          :scrollContainerRef="scrollContainer"
          :isActive="data.conversation.isActive ?? false"
          :title="displayTitle"
        >
          <template #bar-actions>
            <ResumeButton v-if="data.conversation.agent === 'claude-code' && !data.conversation.parentConversationId" :id="id" small class="hidden @2xl:inline-flex" />
            <button class="btn btn-ghost btn-xs btn-square" :aria-pressed="timelineShown" title="Timeline" aria-label="Timeline" @click="handleToggle">
              <PanelRight class="w-4 h-4" :class="{ 'text-primary': timelineShown }" aria-hidden="true" />
            </button>
          </template>
        </ConversationDetail>
      </template>
    </div>

    <!-- Timeline panel. In a narrow window it covers the page and its own button, so it closes from here -->
    <div v-if="timelineShown && narrow" class="fixed inset-0 z-20" @click="openHere = false"></div>
    <div
      v-if="timelineShown"
      ref="timelinePanelRef"
      :style="{ left: timelineLeft + 'px', width: timelineWidth + 'px' }"
      class="fixed top-[calc(var(--card-top)+62px)] h-[calc(100vh-var(--card-top)-86px)] overflow-y-auto thin-scrollbar border border-base-300 bg-base-100 z-20 rounded-xl shadow-lg transition-[left,opacity] duration-200 ease-out"
      :class="timelineReady ? 'opacity-100' : 'opacity-0'">
        <div v-if="narrow" class="sticky top-0 z-20 flex items-center justify-between bg-base-100 px-4 py-1 text-xs text-base-content/70">
          Timeline
          <button class="btn btn-ghost btn-xs" @click="openHere = false">Close</button>
        </div>
        <ConversationTimeline
          :events="timelineEvents"
          :active-key="activeKey"
          :is-active="data?.conversation.isActive ?? false"
          @navigate="handleTimelineNavigate"
        />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch, watchEffect, nextTick, onMounted, onUnmounted, onScopeDispose } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { ArrowUpLeft, AlertTriangle, PanelRight, Download } from '@lucide/vue';
import { useConversationDetail } from '../composables/useConversationDetail';
import { useTimeline, extractTimelineEvents } from '../composables/useTimeline';
import ConversationDetail from '../components/ConversationDetail.vue';
import ConversationTimeline from '../components/ConversationTimeline.vue';
import SubagentOverviewStrip from '../components/SubagentOverviewStrip.vue';
import { useSubagentList } from '../composables/useSubagentList';
import { useCommandPalette, type CurrentSubagentItem } from '../composables/useCommandPalette';
import { cleanTitle} from '../utils/content-sanitizer';
import { workingTime } from '../utils/turn-helpers';
import { AGENT_LABELS } from '../utils/agent-constants';
import { formatDay, formatDayRange, formatSpan, localDay } from '../utils/dates';
import { formatCost, formatTokenCount } from '../utils/format-tokens';
import { useToast } from '../composables/useToast';
import BackButton from '../components/BackButton.vue';
import ConversationInsights from '../components/ConversationInsights.vue';
import LoadError from '../components/LoadError.vue';
import ProjectLink from '../components/ProjectLink.vue';
import ResumeButton from '../components/ResumeButton.vue';
import StarButton from '../components/StarButton.vue';
import { exportAsMarkdown, exportAsJson, exportAsPlainText, downloadFile, sanitizeFilename } from '../utils/conversation-exporter';

const route = useRoute();
const router = useRouter();
const toast = useToast();
const id = route.params.id as string;

const { data, loading, error, notFound, newGroupKeys, fetchDetail } = useConversationDetail(id);

// Sub-agent overview strip: derived from data.toolCalls via reactive refs so
// IMPR-1's tool_call:changed refetch flips chip state without component re-mount.
const toolCallsRef = computed(() => data.value?.toolCalls);
const isActiveRef = computed(() => data.value?.conversation.isActive ?? false);
const { subagents: subagentList, aggregate: subagentAggregate } = useSubagentList(
  toolCallsRef,
  isActiveRef,
);

// IMPR-10: push current sub-agents to the command palette so `sub N` and
// in-conversation keyword search work. Cleared on unmount.
const { setCurrentConversationSubagents } = useCommandPalette(router);
watch(
  [subagentList, () => data.value?.conversation.id ?? null],
  ([list, convId]) => {
    const items: CurrentSubagentItem[] = list.map((s) => ({
      toolCallId: s.toolCallId,
      description: s.description,
      status: s.ghostState === 'summary' ? (s.summaryStatus ?? 'success') : s.ghostState,
    }));
    setCurrentConversationSubagents(items, convId);
  },
  { immediate: true },
);
onScopeDispose(() => setCurrentConversationSubagents([], null));

// IMPR-10: consume ?jump=<toolCallId> after data loads, then clear the param
// so the watcher does not re-trigger on subsequent navigations.
watch(
  [data, () => route.query.jump],
  async ([dataVal, jumpVal]) => {
    if (!dataVal) return;
    const toolCallId = typeof jumpVal === 'string' ? jumpVal : null;
    if (!toolCallId) return;
    // Defer to next tick so timeline events are populated.
    await nextTick();
    handleSubagentJump(toolCallId);
    router.replace({ query: { ...route.query, jump: undefined } });
  },
  { immediate: false },
);

// Timeline state
const { isOpen, toggle } = useTimeline();

// Beside the text there is no room for it in a narrow window, and next to no use for it in a tiny
// conversation. There it starts closed, whatever was chosen elsewhere.
const NARROW = 1000;
const FEW_TURNS = 3;
const narrow = ref(window.innerWidth < NARROW);
const openHere = ref(false);
const closedAtFirst = computed(() => narrow.value || timelineEvents.value.filter((e) => e.type === 'assistant-group').length <= FEW_TURNS);
const timelineShown = computed(() => !!data.value && (closedAtFirst.value ? openHere.value : isOpen.value));

// Scroll container: the <main> element from DashboardLayout
const pageRef = ref<HTMLElement | null>(null);
const scrollContainer = ref<HTMLElement | null>(null);

// ConversationDetail ref for accessing exposed methods
const detailRef = ref<InstanceType<typeof ConversationDetail> | null>(null);

// Timeline panel ref for auto-scroll tracking
const timelinePanelRef = ref<HTMLElement | null>(null);

// Dynamically center timeline in the space right of the content
const timelineLeft = ref(0);
const timelineWidth = ref(260);
const timelineReady = ref(false);

function updateTimelineLeft() {
  narrow.value = window.innerWidth < NARROW;
  if (!pageRef.value) return;
  const cardRight = scrollContainer.value?.getBoundingClientRect().right ?? window.innerWidth;
  if (narrow.value) {
    // Over the page, at its right edge
    timelineWidth.value = 280;
    timelineLeft.value = cardRight - 280 - 16;
    return;
  }
  const rect = pageRef.value.getBoundingClientRect();
  const contentRight = rect.right;
  const spaceRight = cardRight - contentRight;

  const MIN_TIMELINE = 220;
  // Compute ideal timeline width from available right-side space
  const idealWidth = Math.min(260, Math.max(MIN_TIMELINE, spaceRight - 32));

  // If natural space is insufficient for even a minimum-width timeline,
  // force the timeline to a minimum width and position it at the card's edge
  const GAP = 16; // breathing space between content and timeline

  if (spaceRight < MIN_TIMELINE + GAP) {
    // Not enough natural space — timeline will be placed at the card's right edge
    // The paddingRight on the outer div will push content left to make room
    timelineWidth.value = MIN_TIMELINE;
    timelineLeft.value = cardRight - MIN_TIMELINE - 8;
  } else {
    timelineWidth.value = idealWidth;
    timelineLeft.value = contentRight + (spaceRight - timelineWidth.value) / 2 - 8;
  }
}

onMounted(() => {
  if (pageRef.value) {
    const main = pageRef.value.closest('main');
    scrollContainer.value = main as HTMLElement | null;
  }
  // Start off-screen right, then slide + fade in after layout settles
  timelineLeft.value = window.innerWidth;
  setTimeout(() => {
    updateTimelineLeft();
    nextTick(() => { timelineReady.value = true; });
  }, 250);
  window.addEventListener('resize', updateTimelineLeft);
});

// Recalculate when timeline visibility changes (padding transition)
watch(timelineShown, (open) => {
  if (open) {
    timelineReady.value = false;
    // Start off-screen to the right
    timelineLeft.value = window.innerWidth;
    setTimeout(() => {
      updateTimelineLeft();
      nextTick(() => { timelineReady.value = true; });
    }, 50);
  } else {
    timelineReady.value = false;
  }
});

onUnmounted(() => {
  window.removeEventListener('resize', updateTimelineLeft);
});

// Timeline events derived from ConversationDetail exposed turns
const timelineEvents = computed(() => {
  const turns = detailRef.value?.turns;
  if (!turns) return [];
  return extractTimelineEvents(turns);
});

// --- Toggle handler ---
async function handleToggle() {
  if (closedAtFirst.value) openHere.value = !openHere.value;
  else toggle();
  await nextTick();
  updateTimelineLeft();
  // Update again after padding transition completes
  setTimeout(updateTimelineLeft, 220);
}

// --- Click-to-scroll navigation handler ---
/** The item just clicked stays marked until the jump is over: near the end it can't scroll to the top. */
const clickedKey = ref<string | null>(null);
let clickedTimeout: ReturnType<typeof setTimeout> | undefined;

async function handleTimelineNavigate(key: string, _turnIndex: number, parentKey?: string) {
  clearTimeout(clickedTimeout);
  clickedKey.value = key;
  if (narrow.value) openHere.value = false; // it covers the page there

  // A sub-agent's event carries its turn as parentKey
  await detailRef.value?.goTo(parentKey ?? key, parentKey ? key : undefined);
  clickedTimeout = setTimeout(() => { clickedKey.value = null; }, 1500);
}
onUnmounted(() => clearTimeout(clickedTimeout));

// --- Chip-strip jump handler (IMPR-2) ---
// Reuses handleTimelineNavigate so pagination, group expansion, and scroll are
// identical to the timeline sidebar's behavior. Falls back to a direct
// querySelector if the timeline event for this id is not yet materialized.
async function handleSubagentJump(toolCallId: string): Promise<void> {
  const evt = timelineEvents.value.find(
    (e) => e.type === 'subagent' && e.key === toolCallId,
  );
  if (!evt) {
    const el = scrollContainer.value?.querySelector(
      `[data-tool-call-id="${toolCallId}"]`,
    );
    el?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    return;
  }
  await handleTimelineNavigate(evt.key, evt.turnIndex, evt.parentKey);
}

// The turn being read, or the closest one before it that the timeline lists; the first one above all of them
const activeKey = computed(() => {
  if (clickedKey.value) return clickedKey.value;
  const index = detailRef.value?.currentIndex ?? -1;
  let key: string | null = timelineEvents.value[0]?.key ?? null;
  for (const event of timelineEvents.value) {
    if (event.turnIndex > index) break;
    if (!event.parentKey) key = event.key;
  }
  return key;
});

// Keeps that line in the middle, so what comes before and after it shows; the list's own ends stop it there
watch([activeKey, timelineReady], ([key], [, wasReady]) => nextTick(() => {
  const panel = timelinePanelRef.value;
  const line = key && panel?.querySelector(`[data-timeline-key="${CSS.escape(key)}"]`);
  if (!panel || !line) return;
  const box = line.getBoundingClientRect();
  const offset = box.top + box.height / 2 - panel.getBoundingClientRect().top - panel.clientHeight / 2;
  const calm = !wasReady || matchMedia('(prefers-reduced-motion: reduce)').matches;
  panel.scrollTo({ top: panel.scrollTop + offset, behavior: calm ? 'instant' : 'smooth' });
}));

// Someone reading the end of a running conversation sees the timeline's end too
watch(() => timelineEvents.value.length, () => {
  if (!detailRef.value?.atEnd) return;
  nextTick(() => timelinePanelRef.value?.scrollTo({ top: timelinePanelRef.value.scrollHeight }));
});

// Dev-mode assertion: warn on duplicate message IDs
if (import.meta.env.DEV) {
  watchEffect(() => {
    if (!data.value) return;
    const ids = data.value.messages.map(m => m.id);
    const seen = new Set<string>();
    const duplicates: string[] = [];
    for (const id of ids) {
      if (seen.has(id)) duplicates.push(id);
      seen.add(id);
    }
    if (duplicates.length > 0) {
      console.warn('Duplicate message IDs detected:', duplicates);
    }
  });
}

const facts = computed(() => {
  if (!data.value) return [];
  const { conversation: c, tokenSummary: t, messages, toolCalls } = data.value;
  const from = c.firstMessageAt || c.createdAt;
  const to = c.lastMessageAt || c.updatedAt;
  const working = workingTime(messages, toolCalls);
  const list: { label: string; value?: string; title?: string; notes?: { text: string; class: string }[] }[] = [
    { label: 'Project' },
    { label: 'Agent', value: AGENT_LABELS[c.agent] ?? c.agent },
    { label: 'Model', value: c.model ?? 'Unknown' },
    {
      label: formatDay(from) === formatDay(to) ? 'Date' : 'Dates',
      value: formatDayRange(from, to),
      title: `${new Date(from).toLocaleString()} to ${new Date(to).toLocaleString()}`,
    },
  ];
  if (working > 0) {
    list.push({ label: 'Agent working', value: `about ${formatSpan(working)}`, title: 'Estimate from the log, without the time it waited for you' });
  }
  const tokens = t.inputTokens + t.outputTokens;
  list.push({
    label: 'Tokens',
    value: formatTokenCount(tokens),
    title: `${tokens.toLocaleString('en-US')} tokens`,
    notes: t.cacheReadTokens > 0 ? [{ text: `+ ${formatTokenCount(t.cacheReadTokens)} cached`, class: 'text-base-content/70' }] : [],
  });
  const agentCosts = Object.values(data.value.subagentCosts ?? {});
  const agents = agentCosts.reduce((sum, cost) => sum + cost, 0);
  list.push({
    label: 'Cost',
    value: t.cost != null || agents > 0 ? formatCost((t.cost ?? 0) + agents) : 'N/A',
    notes: [
      ...(agents > 0 ? [{ text: `with ${formatCost(agents)} for ${agentCosts.length} sub-agent${agentCosts.length === 1 ? '' : 's'}`, class: 'text-base-content/70' }] : []),
      ...(t.savings ? [{ text: `(caching saved ${formatCost(t.savings)})`, class: 'text-success' }] : []),
    ],
  });
  return list;
});

const displayTitle = computed(() => cleanTitle(data.value?.conversation.title || ''));

// Set document title
watchEffect(() => {
  document.title = `${displayTitle.value} - Cowboy`;
});

async function exportAs(ext: 'md' | 'json' | 'txt'): Promise<void> {
  (document.activeElement as HTMLElement | null)?.blur(); // closes the menu
  if (!data.value) return;
  const write = { md: exportAsMarkdown, json: exportAsJson, txt: exportAsPlainText }[ext];
  const name = sanitizeFilename(data.value.conversation.title || 'conversation');
  try {
    await downloadFile(write(data.value), `${name}-${localDay(new Date())}.${ext}`);
  } catch {
    toast.error("Couldn't save the export", 'Choose another folder or try again.', { label: 'Try again', run: () => exportAs(ext) });
  }
}
</script>

<style scoped>
.thin-scrollbar {
  scrollbar-color: auto; /* the theme's own value would switch off the rules below */
}
.thin-scrollbar::-webkit-scrollbar {
  width: 8px;
}
.thin-scrollbar::-webkit-scrollbar-thumb {
  border: 2px solid transparent;
  border-radius: 9px;
  background: color-mix(in oklab, var(--color-base-content) 35%, transparent) content-box;
}

.pulse-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background-color: oklch(0.72 0.19 142);
  animation: pulse-fade 1.5s ease-in-out infinite;
}

@keyframes pulse-fade {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.3; }
}
</style>
