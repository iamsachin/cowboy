<template>
  <div ref="turnListRef">
    <!-- Sticky toolbar -->
    <div
      v-if="totalGroups > 0"
      class="sticky top-0 z-10 bg-base-200/95 backdrop-blur-sm border-b border-base-300 px-4 py-2 flex items-center justify-between rounded-t-lg mb-2"
    >
      <span class="text-xs text-base-content/70">
        {{ expandedCount > 0 ? `${expandedCount} of ${totalGroups} turns open` : `${totalGroups} turn${totalGroups === 1 ? '' : 's'}` }}
      </span>
      <div class="flex items-center gap-2">
        <template v-if="failures.length > 0">
          <span class="text-xs text-error">{{ failures.length }} failure{{ failures.length === 1 ? '' : 's' }}</span>
          <button class="btn btn-xs" @click="nextFailure">
            Next failure
            <ArrowDown class="w-3 h-3" aria-hidden="true" />
          </button>
        </template>
        <button class="btn btn-ghost btn-xs" @click="toggleAll">{{ allExpanded ? 'Close all' : 'Expand all' }}</button>
      </div>
    </div>

    <!-- Search bar (Cmd+F) - sticky below toolbar -->
    <div class="sticky top-[41px] z-10">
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
    <TransitionGroup name="slide-up" tag="div" class="space-y-3">
      <div
        v-for="turn in visibleTurns"
        :key="turnKey(turn)"
        :data-turn-key="turnKey(turn)"
        style="scroll-margin-top: 2.5rem"
      >
        <ChatMessage
          v-if="turn.type === 'user'"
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
            @toggle="toggle(turnKey(turn))"
          />
        </div>
        <SystemMessageIndicator
          v-else-if="turn.type === 'system-group'"
          :group="turn"
        />
        <SlashCommandChip
          v-else-if="turn.type === 'slash-command'"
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
    </TransitionGroup>

    <!-- Load more button for large conversations -->
    <button
      v-if="hasMore"
      class="btn btn-ghost btn-sm w-full mt-2"
      @click="loadMore"
    >
      Load more ({{ remainingCount }} remaining)
    </button>

    <!-- New messages pill -->
    <NewMessagesPill
      :count="newMessageCount"
      @scrollToBottom="handleScrollToBottom"
    />
  </div>
</template>

<script setup lang="ts">
import { computed, provide, ref, watch, nextTick, onUnmounted, toRef } from 'vue';
import { ArrowDown } from 'lucide-vue-next';
import type { MessageRow, ToolCallRow, MessageTokenUsage, CompactionEvent } from '../types';
import { groupTurns, turnKey } from '../composables/useGroupedTurns';
import { useCollapseState } from '../composables/useCollapseState';
import { useConversationSearch } from '../composables/useConversationSearch';
import { provideOpenItems } from '../composables/useOpenItem';
import { SUBAGENT_COSTS } from '../composables/subagentCosts';
import { allToolCalls, isFailedCall } from '../utils/turn-helpers';
import { useKeyboardShortcuts } from '../composables/useKeyboardShortcuts';
import { useScrollTracker } from '../composables/useScrollTracker';
import ChatMessage from './ChatMessage.vue';
import AssistantGroupCard from './AssistantGroupCard.vue';
import SystemMessageIndicator from './SystemMessageIndicator.vue';
import SlashCommandChip from './SlashCommandChip.vue';
import ClearDivider from './ClearDivider.vue';
import CompactionDivider from './CompactionDivider.vue';
import AgentPromptChip from './AgentPromptChip.vue';
import ConversationSearchBar from './ConversationSearchBar.vue';
import NewMessagesPill from './NewMessagesPill.vue';

const props = defineProps<{
  messages: MessageRow[];
  toolCalls: ToolCallRow[];
  tokenUsageByMessage?: Record<string, MessageTokenUsage>;
  compactionEvents?: CompactionEvent[];
  subagentCosts?: Record<string, number>;
  conversationId: string;
  newGroupKeys: Set<string>;
  scrollContainerRef: HTMLElement | null;
  isActive: boolean;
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

// Scroll tracking
const scrollContainerRefLocal = toRef(props, 'scrollContainerRef');
const { isAtBottom, userScrolledAway, scrollToBottom, captureScrollPosition } = useScrollTracker(scrollContainerRefLocal);

// Pagination: show first PAGE_SIZE groups, then load more on demand
const PAGE_SIZE = 50;
const visibleCount = ref(PAGE_SIZE);

const visibleTurns = computed(() => turns.value.slice(0, visibleCount.value));
const hasMore = computed(() => visibleCount.value < turns.value.length);
const remainingCount = computed(() => turns.value.length - visibleCount.value);

function loadMore() {
  visibleCount.value = Math.min(visibleCount.value + PAGE_SIZE, turns.value.length);
}

// Reset pagination only on conversation change, NOT on live updates
watch(() => props.conversationId, () => {
  visibleCount.value = PAGE_SIZE;
});

// Auto-expand visible count when following bottom and new messages arrive
watch(() => props.messages.length, () => {
  if (!userScrolledAway.value) {
    visibleCount.value = turns.value.length;
  }
});

// Scroll position management: auto-scroll if user is following bottom
watch(() => props.messages.length, async (newLen, oldLen) => {
  if (newLen === oldLen) return;
  if (userScrolledAway.value) return; // User scrolled up, don't touch scroll
  await nextTick();
  scrollToBottom(false); // instant scroll to bottom
});

// New messages pill: only show when user has scrolled away
const newMessageCount = computed(() => {
  if (!userScrolledAway.value) return 0;
  return props.newGroupKeys.size;
});

function handleScrollToBottom() {
  scrollToBottom(true);
}

const { isExpanded, toggle, expandAll, collapseAll, expandedCount } = useCollapseState();
const openItems = provideOpenItems();
provide(SUBAGENT_COSTS, computed(() => props.subagentCosts ?? {}));

const groupIds = computed(() =>
  visibleTurns.value.filter(t => t.type === 'assistant-group').map(t => turnKey(t))
);
const totalGroups = computed(() => groupIds.value.length);
const allExpanded = computed(() =>
  expandedCount.value === totalGroups.value && totalGroups.value > 0
);

function toggleAll() {
  if (allExpanded.value) {
    collapseAll();
  } else {
    expandAll(groupIds.value);
  }
}

// --- In-conversation search (Cmd+F) ---
const turnListRef = ref<HTMLElement | null>(null);

/**
 * Scrolls to a turn, or to a message or tool call in it. Loads and opens the turn when needed;
 * `open` also opens the item itself. Returns the element.
 */
async function goTo(key: string, itemId?: string, open = false): Promise<Element | null> {
  const index = turns.value.findIndex((t) => turnKey(t) === key);
  if (index < 0) return null;
  if (index >= visibleCount.value) visibleCount.value = index + 1;
  if (turns.value[index].type === 'assistant-group' && !isExpanded(key)) toggle(key);
  if (itemId && open) openItems.set(itemId, true);
  await nextTick();
  const id = itemId && CSS.escape(itemId);
  const el = (id && turnListRef.value?.querySelector(`[data-tool-call-id="${id}"], [data-message-id="${id}"]`))
    || turnListRef.value?.querySelector(`[data-turn-key="${CSS.escape(key)}"]`)
    || null;
  el?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  return el;
}

const searchState = useConversationSearch({
  turns,
  root: turnListRef,
  isExpanded,
  reveal: (match) => goTo(match.turnKey, match.itemId, true),
});

// --- Failures ---
const failures = computed(() => allToolCalls(turns.value).filter(({ toolCall }) => isFailedCall(toolCall)));
let failureIndex = -1;

function nextFailure() {
  failureIndex = (failureIndex + 1) % failures.value.length;
  const { key, toolCall } = failures.value[failureIndex];
  goTo(key, toolCall.id);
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

// Auto-expand last assistant group when new groups arrive (including single-group case)
const prevGroupCount = ref(0);

watch(groupIds, (ids) => {
  const lastId = ids[ids.length - 1];
  if (ids.length === 1 && !isExpanded(lastId)) {
    toggle(lastId);
  } else if (ids.length > prevGroupCount.value && lastId && !isExpanded(lastId)) {
    toggle(lastId);
  }
  prevGroupCount.value = ids.length;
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

defineExpose({ goTo, turns });
</script>

<style scoped>
/* TransitionGroup slide-up animation */
.slide-up-enter-active {
  transition: all 0.35s cubic-bezier(0.16, 1, 0.3, 1);
}

.slide-up-enter-from {
  opacity: 0;
  transform: translateY(20px);
}

/* Prevent leave animation from causing layout shifts */
.slide-up-leave-active {
  display: none;
}

/* Smooth reflow when items are added */
.slide-up-move {
  transition: transform 0.3s ease;
}
</style>
