<template>
  <div ref="turnListRef">
    <!-- Stays at the top while reading. Everything that scrolls passes behind it. -->
    <div v-if="totalGroups > 0" ref="barRef" class="sticky top-0 z-20 mb-2 @container">
      <div class="bg-base-200 border-b border-base-300 rounded-t-lg px-3 py-1.5 flex items-center gap-2 text-xs">
        <span v-if="headerGone && title" class="font-semibold truncate min-w-0 hidden @lg:block" :title="title">{{ title }}</span>
        <span class="text-base-content/70 whitespace-nowrap tabular-nums">Turn {{ currentGroup }} of {{ totalGroups }}</span>
        <span class="flex-1"></span>

        <select v-model="filter" class="select select-xs select-bordered w-auto shrink-0" aria-label="Show in this conversation">
          <option value="all">Everything</option>
          <option value="mine">My messages</option>
          <option value="answers">Answers</option>
          <option value="failures">Failures</option>
        </select>
        <button class="btn btn-ghost btn-xs btn-square" title="Search this conversation (⌘F)" aria-label="Search this conversation" @click="searchState.open()">
          <Search class="w-4 h-4" aria-hidden="true" />
        </button>
        <div v-if="failures.length > 0" class="flex items-center shrink-0">
          <span class="text-error whitespace-nowrap tabular-nums mr-1" role="status">
            <template v-if="failureIndex >= 0"><span class="hidden @xl:inline">Failure </span>{{ failureIndex + 1 }} of {{ failures.length }}</template>
            <template v-else>{{ failures.length }} failure{{ failures.length === 1 ? '' : 's' }}</template>
          </span>
          <button class="btn btn-ghost btn-xs btn-square" title="Previous failure" aria-label="Previous failure" @click="stepFailure(-1)">
            <ChevronUp class="w-4 h-4" aria-hidden="true" />
          </button>
          <button class="btn btn-ghost btn-xs btn-square" title="Next failure" aria-label="Next failure" @click="stepFailure(1)">
            <ChevronDown class="w-4 h-4" aria-hidden="true" />
          </button>
        </div>
        <slot v-if="headerGone" name="bar-actions" />
        <div class="dropdown dropdown-end">
          <!-- WebKit gives a clicked button the focus, which opens the menu, only with a tabindex -->
          <button tabindex="0" class="btn btn-ghost btn-xs btn-square" aria-haspopup="menu" aria-label="More" title="More">
            <Ellipsis class="w-4 h-4" aria-hidden="true" />
          </button>
          <ul tabindex="-1" class="dropdown-content menu bg-base-300 rounded-box z-30 w-56 p-2 shadow">
            <li><button @click="closeMenu(); expandAll(groupIds)">{{ hasMore ? `Expand ${groupIds.length} loaded turns` : `Expand all ${groupIds.length} turns` }}</button></li>
            <li v-if="expandedCount > 0"><button @click="closeMenu(); collapseAll()">Close all turns</button></li>
          </ul>
        </div>
      </div>

      <ConversationSearchBar
        :query="searchState.query.value"
        :current-match="searchState.currentMatchDisplay.value"
        :total-matches="searchState.totalMatches.value"
        :closed-matches="searchState.closedMatches.value"
        :up-to-date="searchState.upToDate.value"
        :visible="searchState.isOpen.value"
        @update:query="searchState.query.value = $event"
        @next="searchState.goNext()"
        @prev="searchState.goPrev()"
        @close="searchState.close()"
      />
    </div>

    <!-- Turn list -->
    <div class="space-y-3">
      <div
        v-for="turn in visibleTurns"
        :key="turnKey(turn)"
        :data-turn-key="turnKey(turn)"
        class="turn"
        :class="{ 'turn-new': newGroupKeys.has(turnKey(turn)) }"
      >
        <BreakDivider v-for="line in breaks.get(turnKey(turn))" :key="line.at" :line="line" />
        <ChatMessage
          v-if="turn.type === 'user' || turn.type === 'slash-command'"
          :message="turn.message"
        />
        <div
          v-else-if="turn.type === 'assistant-group'"
          :data-group-id="turnKey(turn)"
          :class="{ 'ring-2 ring-primary rounded-lg': turnKey(turn) === focusedGroupId }"
        >
          <AssistantGroupCard
            :group="turn"
            :expanded="isExpanded(turnKey(turn))"
            :tokenUsageByMessage="tokenUsageByMessage"
            :isActive="isActive"
            :expensiveFrom="expensiveFrom"
            @toggle="toggleTurn(turnKey(turn))"
          />
        </div>
        <SystemMessageIndicator
          v-else-if="turn.type === 'system-group'"
          :group="turn"
        />
        <AgentReportCard
          v-else-if="turn.type === 'agent-report'"
          :turn="turn"
        />
        <AgentPromptChip
          v-else-if="turn.type === 'agent-prompt'"
          :turn="turn"
        />
        <ClearDivider
          v-else-if="turn.type === 'clear-divider'"
          :turn="turn"
          :isFirst="visibleTurns[0] === turn"
        />
        <CompactionDivider
          v-else-if="turn.type === 'compaction'"
          :turn="turn"
        />
      </div>
    </div>

    <p v-if="shownTurns.length === 0 && turns.length > 0" class="py-8 text-center text-sm text-base-content/70">
      Nothing to show here. <button class="link" @click="filter = 'all'">Show everything</button>
    </p>
    <!-- The next turns load on their own; the button is for when they don't -->
    <button v-if="hasMore" ref="moreRef" class="btn btn-ghost btn-sm w-full mt-2" @click="loadMore">
      Load more ({{ remainingCount }} remaining)
    </button>

    <div v-if="returnTo || farFromStart || !atEnd" class="sticky bottom-4 z-10 mt-2 flex justify-end pointer-events-none">
      <div class="flex gap-1 pointer-events-auto rounded-full bg-base-300 border border-base-content/15 shadow-lg p-1">
        <button v-if="returnTo" class="btn btn-ghost btn-xs" @click="goBack">
          <Undo2 class="w-3 h-3" aria-hidden="true" /> Back to where I was
        </button>
        <button v-if="farFromStart" class="btn btn-ghost btn-xs" @click="goToStart">
          <ArrowUp class="w-3 h-3" aria-hidden="true" /> Start
        </button>
        <button v-if="!atEnd" class="btn btn-xs" :class="newMessageCount > 0 ? 'btn-primary' : 'btn-ghost'" @click="goToLatest">
          <ArrowDown class="w-3 h-3" aria-hidden="true" /> Latest<span v-if="newMessageCount > 0" role="status"> · {{ newMessageCount }} new</span>
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, provide, ref, watch, nextTick, onUnmounted } from 'vue';
import { ArrowDown, ArrowUp, ChevronDown, ChevronUp, Ellipsis, Search, Undo2 } from '@lucide/vue';
import type { MessageRow, ToolCallRow, MessageTokenUsage, CompactionEvent, Reread } from '../types';
import { groupTurns, turnKey, type GroupedTurn } from '../composables/useGroupedTurns';
import { useCollapseState } from '../composables/useCollapseState';
import { useConversationSearch } from '../composables/useConversationSearch';
import { provideOpenItems, showAllKey } from '../composables/useOpenItem';
import { SUBAGENT_COSTS } from '../composables/subagentCosts';
import { allToolCalls, breakLines, expensiveStep, getLastTextContent, isFailedCall } from '../utils/turn-helpers';
import { useKeyboardShortcuts } from '../composables/useKeyboardShortcuts';
import BreakDivider from './BreakDivider.vue';
import ChatMessage from './ChatMessage.vue';
import AssistantGroupCard from './AssistantGroupCard.vue';
import SystemMessageIndicator from './SystemMessageIndicator.vue';
import ClearDivider from './ClearDivider.vue';
import CompactionDivider from './CompactionDivider.vue';
import AgentPromptChip from './AgentPromptChip.vue';
import AgentReportCard from './AgentReportCard.vue';
import ConversationSearchBar from './ConversationSearchBar.vue';

const props = defineProps<{
  messages: MessageRow[];
  toolCalls: ToolCallRow[];
  tokenUsageByMessage?: Record<string, MessageTokenUsage>;
  compactionEvents?: CompactionEvent[];
  subagentCosts?: Record<string, number>;
  rereads?: Reread[];
  conversationId: string;
  newGroupKeys: Set<string>;
  scrollContainerRef: HTMLElement | null;
  isActive: boolean;
  /** Shown in the bar once the page's own header has scrolled away. */
  title?: string;
}>();

// Sort all messages — groupTurns handles all classification internally
const sortedMessages = computed(() =>
  [...props.messages].sort(
    (a, b) => new Date(a.createdAt).getTime() - new Date(b.createdAt).getTime()
  )
);

// Filter tool calls to only those belonging to the message set
const activeToolCalls = computed(() => {
  const messageIds = new Set(props.messages.map(m => m.id));
  return props.toolCalls.filter(tc => messageIds.has(tc.messageId));
});

const turns = computed(() => groupTurns(sortedMessages.value, activeToolCalls.value, props.compactionEvents));

const breaks = computed(() => breakLines(turns.value, props.rereads ?? []));

// --- Filter ---
type Filter = 'all' | 'mine' | 'answers' | 'failures';
const filter = ref<Filter>('all');

function passesFilter(turn: GroupedTurn): boolean {
  switch (filter.value) {
    case 'all': return true;
    case 'mine': return turn.type === 'user' || turn.type === 'slash-command';
    case 'answers': return turn.type === 'assistant-group' && getLastTextContent(turn) !== null;
    case 'failures': return turn.type === 'assistant-group' && turn.turns.some((t) => t.toolCalls.some(isFailedCall));
  }
}
const shownTurns = computed(() => (filter.value === 'all' ? turns.value : turns.value.filter(passesFilter)));

// Pagination: show first PAGE_SIZE groups, then load more while scrolling
const PAGE_SIZE = 50;
const visibleCount = ref(PAGE_SIZE);

const visibleTurns = computed(() => shownTurns.value.slice(0, visibleCount.value));
const hasMore = computed(() => visibleCount.value < shownTurns.value.length);
const remainingCount = computed(() => shownTurns.value.length - visibleCount.value);

function loadMore() {
  visibleCount.value = Math.min(visibleCount.value + PAGE_SIZE, shownTurns.value.length);
}

// Reset pagination only on conversation change, NOT on live updates
watch(() => props.conversationId, () => {
  visibleCount.value = PAGE_SIZE;
  filter.value = 'all';
  returnTo.value = null;
  failureIndex.value = -1;
});

// Follows a running conversation only for someone who is at its end
watch(() => props.messages.length, async () => {
  if (atEnd.value) await goToLatest();
});

const newMessageCount = computed(() => (atEnd.value ? 0 : props.newGroupKeys.size));

const { isExpanded, toggle, expandAll, collapseAll, expandedCount } = useCollapseState();
const openItems = provideOpenItems();
const expensiveFrom = computed(() => expensiveStep(props.tokenUsageByMessage ?? {}));
provide(SUBAGENT_COSTS, computed(() => props.subagentCosts ?? {}));

const groupIds = computed(() =>
  visibleTurns.value.filter(t => t.type === 'assistant-group').map(t => turnKey(t))
);
const allGroupIds = computed(() => turns.value.filter((t) => t.type === 'assistant-group').map(turnKey));
const totalGroups = computed(() => allGroupIds.value.length);

function closeMenu() {
  (document.activeElement as HTMLElement | null)?.blur();
}

// --- In-conversation search (Cmd+F) ---
const turnListRef = ref<HTMLElement | null>(null);

/**
 * Scrolls to a turn, or to a message or tool call in it. Loads and opens the turn when needed;
 * `open` also opens the item itself. Returns the element.
 */
async function goTo(key: string, itemId?: string, open = false): Promise<Element | null> {
  const turn = turns.value.find((t) => turnKey(t) === key);
  if (!turn) return null;
  if (!passesFilter(turn)) filter.value = 'all';
  const index = shownTurns.value.indexOf(turn);
  if (index >= visibleCount.value) visibleCount.value = index + 1;
  if (turn.type === 'assistant-group' && !isExpanded(key)) toggle(key);
  if (itemId && open) openItems.set(itemId, true);
  await nextTick();
  const id = itemId && CSS.escape(itemId);
  const el = (id && turnListRef.value?.querySelector(`[data-tool-call-id="${id}"], [data-message-id="${id}"]`))
    || turnElement(key);
  el?.scrollIntoView({ behavior: howToScroll(el.getBoundingClientRect().top), block: 'start' });
  return el;
}

function turnElement(key: string): HTMLElement | null {
  return turnListRef.value?.querySelector(`[data-turn-key="${CSS.escape(key)}"]`) ?? null;
}

/** Gliding past hundreds of turns takes long and shows nothing readable, so far jumps are instant. */
function howToScroll(top: number): ScrollBehavior {
  return Math.abs(top) > 2 * (props.scrollContainerRef?.clientHeight ?? 0) ? 'instant' : 'smooth';
}

const searchState = useConversationSearch({
  turns,
  root: turnListRef,
  isExpanded,
  reveal: (match) => {
    if (match.itemId) openItems.set(showAllKey(match.itemId), true); // the match may be past the first 20 lines
    return goTo(match.turnKey, match.itemId, true);
  },
  scrollToMatch: (range) => {
    const container = props.scrollContainerRef;
    if (!container) return;
    const top = range.getBoundingClientRect().top - container.getBoundingClientRect().top;
    const space = barHeight() + 80; // room for the open turn's header
    if (top >= space && top < container.clientHeight - 60) return container.scrollTo({ top: container.scrollTop });
    container.scrollTo({ top: container.scrollTop + top - space, behavior: 'instant' });
  },
});

// --- Reading position ---
const barRef = ref<HTMLElement | null>(null);
const moreRef = ref<HTMLElement | null>(null);
const currentKey = ref<string | null>(null);
const headerGone = ref(false);
const farFromStart = ref(false);
const atEnd = ref(false); // until measured
const barHeight = () => barRef.value?.offsetHeight ?? 0;

const currentIndex = computed(() => turns.value.findIndex((t) => turnKey(t) === currentKey.value));
const currentGroup = computed(() =>
  Math.max(1, turns.value.slice(0, currentIndex.value + 1).filter((t) => t.type === 'assistant-group').length),
);

function measure() {
  const container = props.scrollContainerRef;
  const list = turnListRef.value;
  if (!container || !list) return;
  const top = container.getBoundingClientRect().top;
  headerGone.value = list.getBoundingClientRect().top < top;
  farFromStart.value = container.scrollTop > container.clientHeight;
  atEnd.value = !hasMore.value && container.scrollHeight - container.scrollTop - container.clientHeight <= 100;

  // The first turn that is not completely behind the bar; the turns are in order, so halve the range
  const items = list.querySelectorAll<HTMLElement>('[data-turn-key]');
  const line = top + barHeight() + 8;
  let high = items.length - 1;
  // At the very end the last turns can't reach the top any more
  const bottom = container.scrollTop > 0 && !hasMore.value && container.scrollHeight - container.scrollTop - container.clientHeight < 2;
  let low = bottom ? high : 0;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (items[middle].getBoundingClientRect().bottom > line) high = middle;
    else low = middle + 1;
  }
  currentKey.value = items[low]?.dataset.turnKey ?? null;

  if (moreRef.value && moreRef.value.getBoundingClientRect().top < top + container.clientHeight + 1200) loadMore();
}

let frame = 0;
function scheduleMeasure() {
  cancelAnimationFrame(frame);
  frame = requestAnimationFrame(measure);
}
let movedSinceJump = false;
const onWheel = () => { movedSinceJump = true; };

watch(() => props.scrollContainerRef, (el, old) => {
  old?.removeEventListener('scroll', scheduleMeasure);
  old?.removeEventListener('wheel', onWheel);
  el?.addEventListener('scroll', scheduleMeasure, { passive: true });
  el?.addEventListener('wheel', onWheel, { passive: true });
  scheduleMeasure();
}, { immediate: true });
watch(visibleTurns, scheduleMeasure, { flush: 'post' });

// Content that sticks or lands below the bar needs its height, which changes with the search field
const resizeObserver = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => {
  turnListRef.value?.style.setProperty('--bar-h', `${barHeight()}px`);
  scheduleMeasure();
});
watch([barRef, turnListRef], (elements) => {
  resizeObserver?.disconnect();
  for (const el of elements) if (el) resizeObserver?.observe(el);
}, { flush: 'post', immediate: true });

onUnmounted(() => {
  cancelAnimationFrame(frame);
  resizeObserver?.disconnect();
  props.scrollContainerRef?.removeEventListener('scroll', scheduleMeasure);
  props.scrollContainerRef?.removeEventListener('wheel', onWheel);
});

/** Closing a long turn from its middle would leave the reader somewhere further down. */
async function toggleTurn(key: string) {
  toggle(key);
  if (isExpanded(key)) return;
  await nextTick();
  const el = turnElement(key);
  const top = (props.scrollContainerRef?.getBoundingClientRect().top ?? 0) + barHeight();
  if (el && el.getBoundingClientRect().top < top) el.scrollIntoView({ block: 'start' });
}

// Another filter keeps the place: the same turn, or the next one that is shown
watch(filter, async () => {
  if (!headerGone.value) return;
  const from = currentIndex.value;
  await nextTick();
  const next = shownTurns.value.find((t) => turns.value.indexOf(t) >= from) ?? shownTurns.value[shownTurns.value.length - 1];
  if (!next) return;
  visibleCount.value = Math.max(visibleCount.value, shownTurns.value.indexOf(next) + 1);
  await nextTick();
  turnElement(turnKey(next))?.scrollIntoView({ block: 'start' });
}, { flush: 'sync' });

// --- Jumps, and the way back ---
/** The turn that was being read and where it was on screen; no key means the top of the page. */
const returnTo = ref<{ key: string | null; top: number } | null>(null);

function jumpTo(key: string, itemId?: string, open = false): Promise<Element | null> {
  // Several jumps in a row go back to where the first one started
  if (!returnTo.value || movedSinceJump) {
    const el = headerGone.value && currentKey.value ? turnElement(currentKey.value) : null;
    returnTo.value = { key: el ? currentKey.value : null, top: el?.getBoundingClientRect().top ?? 0 };
  }
  movedSinceJump = false;
  return goTo(key, itemId, open);
}

function goBack() {
  const place = returnTo.value;
  const container = props.scrollContainerRef;
  returnTo.value = null;
  if (!place || !container) return;
  const el = place.key ? turnElement(place.key) : null;
  container.scrollTo({ top: el ? container.scrollTop + el.getBoundingClientRect().top - place.top : 0, behavior: 'instant' });
}

function goToStart() {
  props.scrollContainerRef?.scrollTo({ top: 0, behavior: 'instant' });
}

async function goToLatest() {
  visibleCount.value = Math.max(visibleCount.value, shownTurns.value.length);
  await nextTick();
  props.scrollContainerRef?.scrollTo({ top: props.scrollContainerRef.scrollHeight, behavior: 'instant' });
}

// --- Failures ---
const failures = computed(() => allToolCalls(turns.value).filter(({ toolCall }) => isFailedCall(toolCall)));
const failureIndex = ref(-1);

function stepFailure(step: 1 | -1) {
  const total = failures.value.length;
  if (failureIndex.value < 0) {
    // The first step starts from the turn being read
    const order = new Map(turns.value.map((t, i) => [turnKey(t), i]));
    const next = failures.value.findIndex(({ key }) => order.get(key)! >= currentIndex.value);
    const from = next < 0 ? total : next;
    failureIndex.value = (step > 0 ? from : from - 1 + total) % total;
  } else {
    failureIndex.value = (failureIndex.value + step + total) % total;
  }
  const { key, toolCall } = failures.value[failureIndex.value];
  jumpTo(key, toolCall.id);
}

// --- Keyboard navigation (J/K/E) ---
const focusedGroupIndex = ref(-1);

const focusedGroupId = computed(() => {
  const ids = groupIds.value;
  const idx = focusedGroupIndex.value;
  if (idx >= 0 && idx < ids.length) return ids[idx];
  return null;
});

function scrollFocusedIntoView() {
  nextTick(() => {
    if (!turnListRef.value || !focusedGroupId.value) return;
    const el = turnListRef.value.querySelector(
      `[data-group-id="${focusedGroupId.value}"]`
    );
    el?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
  });
}

const { register, unregister } = useKeyboardShortcuts();

register({
  key: 'f',
  meta: true,
  handler: () => {
    searchState.open();
  },
});

register({
  key: 'j',
  handler: () => {
    if (groupIds.value.length === 0) return;
    focusedGroupIndex.value = Math.min(
      focusedGroupIndex.value + 1,
      groupIds.value.length - 1
    );
    scrollFocusedIntoView();
  },
});

register({
  key: 'k',
  handler: () => {
    if (groupIds.value.length === 0) return;
    focusedGroupIndex.value = Math.max(
      focusedGroupIndex.value - 1,
      0
    );
    scrollFocusedIntoView();
  },
});

register({
  key: 'e',
  handler: () => {
    if (focusedGroupIndex.value >= 0 && focusedGroupId.value) {
      toggle(focusedGroupId.value);
    }
  },
});

// Opens the conversation's last turn, and every new one that arrives; not the ones loaded while scrolling
watch(() => allGroupIds.value[allGroupIds.value.length - 1], (lastId) => {
  if (lastId && !isExpanded(lastId)) toggle(lastId);
}, { immediate: true });

// Reset focus when conversation changes
watch(() => props.conversationId, () => {
  focusedGroupIndex.value = -1;
});

onUnmounted(() => {
  unregister('f', true);
  unregister('j');
  unregister('k');
  unregister('e');
  searchState.close();
});

defineExpose({ goTo: jumpTo, goToLatest, turns, currentIndex, atEnd });
</script>

<style scoped>
.turn {
  scroll-margin-top: calc(var(--bar-h, 0px) + 0.5rem);
}

/* Only turns that arrive while the page is open slide in */
.turn-new {
  animation: turn-in 0.35s cubic-bezier(0.16, 1, 0.3, 1);
}
@keyframes turn-in {
  from { opacity: 0; transform: translateY(20px); }
}
@media (prefers-reduced-motion: reduce) {
  .turn-new { animation: none; }
}
</style>
