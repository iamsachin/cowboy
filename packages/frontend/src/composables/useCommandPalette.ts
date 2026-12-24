import { ref, computed, watch } from 'vue';
import Fuse from 'fuse.js';
import type { Router } from 'vue-router';
import { API_BASE } from '../utils/api-base';
import { showCheatSheet } from './useKeyboardShortcuts';
import { useTheme } from './useTheme';

export interface ConversationItem {
  id: string;
  title: string;
  agent: string;
  project: string;
  date: string;
}

export interface ActionItem {
  name: string;
  run: () => void;
}

export interface PageItem {
  name: string;
  path: string;
  icon: string;
}

/** Sub-agent in the currently-open conversation. Source: useSubagentList. */
export interface CurrentSubagentItem {
  toolCallId: string;
  description: string;
  status: 'success' | 'error' | 'interrupted' | 'running' | 'unmatched' | 'missing' | 'summary';
}

/** Sub-agent across all conversations. Source: GET /api/analytics/subagents/recent. */
export interface RecentSubagentItem {
  conversationId: string;
  toolCallId: string;
  description: string;
  status: string | null;
  timestamp: string;
}

export type PaletteResult =
  | { type: 'page'; item: PageItem }
  | { type: 'conversation'; item: ConversationItem }
  | { type: 'current-subagent'; item: CurrentSubagentItem; index: number }
  | { type: 'recent-subagent'; item: RecentSubagentItem }
  | { type: 'action'; item: ActionItem };

const PAGES: PageItem[] = [
  { name: 'Overview', path: '/overview', icon: 'LayoutDashboard' },
  { name: 'Conversations', path: '/conversations', icon: 'MessageSquare' },
  { name: 'Analytics', path: '/analytics', icon: 'BarChart3' },
  { name: 'Memory', path: '/memory', icon: 'Brain' },
  { name: 'Settings', path: '/settings', icon: 'Settings' },
];

// Module-level singleton state
const isOpen = ref(false);
const query = ref('');
const highlightedIndex = ref(0);
const conversations = ref<ConversationItem[]>([]);
const loading = ref(false);
const searchFailed = ref(false);
/** What `conversations` are the results of. */
const searchedFor = ref<string | null>(null);

// IMPR-10: sub-agent state
const currentConversationSubagents = ref<CurrentSubagentItem[]>([]);
const currentConversationId = ref<string | null>(null);
const recentSubagents = ref<RecentSubagentItem[]>([]);
let recentSubagentsLoaded = false;
let recentSubagentsFuse: Fuse<RecentSubagentItem> | null = null;

const filteredPages = computed(() => {
  if (!query.value) return PAGES;
  const q = query.value.toLowerCase();
  return PAGES.filter((p) => p.name.toLowerCase().includes(q));
});

// Results of an earlier search are not shown: Enter would open the wrong conversation
const filteredConversations = computed(() => (searchedFor.value === query.value.trim() ? conversations.value : []));

const { isDark, preference, setTheme } = useTheme();

const ACTIONS = computed<ActionItem[]>(() => [
  { name: isDark.value ? 'Switch to light theme' : 'Switch to dark theme', run: () => setTheme(isDark.value ? 'light' : 'dark') },
  ...(preference.value === 'system' ? [] : [{ name: "Follow the Mac's theme", run: () => setTheme('system') }]),
  { name: 'Show keyboard shortcuts', run: () => { showCheatSheet.value = true; } },
]);

const filteredActions = computed(() => {
  const q = query.value.trim().toLowerCase();
  return ACTIONS.value.filter((a) => a.name.toLowerCase().includes(q));
});

/** Match `sub N` (1-indexed) to jump to a sub-agent in the current conversation. */
const subIndexMatch = computed<{ index: number; item: CurrentSubagentItem } | null>(() => {
  const m = query.value.trim().match(/^sub\s+(\d+)$/i);
  if (!m) return null;
  const idx = parseInt(m[1], 10) - 1;
  const item = currentConversationSubagents.value[idx];
  if (!item) return null;
  return { index: idx, item };
});

const filteredCurrentSubagents = computed<PaletteResult[]>(() => {
  // `sub N` exact-jump takes priority over keyword filtering.
  if (subIndexMatch.value) {
    return [{
      type: 'current-subagent',
      item: subIndexMatch.value.item,
      index: subIndexMatch.value.index,
    }];
  }
  if (!query.value || currentConversationSubagents.value.length === 0) return [];
  const q = query.value.toLowerCase();
  return currentConversationSubagents.value
    .map((item, index) => ({ type: 'current-subagent' as const, item, index }))
    .filter((r) => r.item.description.toLowerCase().includes(q))
    .slice(0, 5);
});

const filteredRecentSubagents = computed<PaletteResult[]>(() => {
  if (subIndexMatch.value) return []; // exact `sub N` mode suppresses fuzzy results
  if (!query.value) return [];
  if (!recentSubagentsFuse) return [];
  // Filter out sub-agents that already appear in current-conversation results.
  const currentIds = new Set(currentConversationSubagents.value.map((s) => s.toolCallId));
  const results = recentSubagentsFuse.search(query.value);
  return results
    .map((r) => r.item)
    .filter((item) => !currentIds.has(item.toolCallId))
    .slice(0, 5)
    .map((item) => ({ type: 'recent-subagent' as const, item }));
});

const allResults = computed<PaletteResult[]>(() => {
  const pages: PaletteResult[] = filteredPages.value.map((item) => ({ type: 'page', item }));
  const convos: PaletteResult[] = filteredConversations.value.map((item) => ({ type: 'conversation', item }));
  return [
    ...filteredCurrentSubagents.value,
    ...pages,
    ...convos,
    ...filteredActions.value.map((item) => ({ type: 'action' as const, item })),
    ...filteredRecentSubagents.value, // last: these match loosely
  ];
});

let searchTimer: ReturnType<typeof setTimeout> | undefined;
watch(query, () => {
  highlightedIndex.value = 0;
  clearTimeout(searchTimer);
  if (isOpen.value) searchTimer = setTimeout(searchConversations, 200);
});

let latestSearch = 0;

/** Asks the server each time, so every conversation is found, also the newest and the oldest. */
async function searchConversations(): Promise<void> {
  const search = ++latestSearch;
  const text = query.value.trim();
  loading.value = true;
  searchFailed.value = false;
  try {
    const filter = text ? `&kind=all&search=${encodeURIComponent(text)}` : '';
    const res = await fetch(`${API_BASE}/api/analytics/conversations?from=2020-01-01&limit=10&sort=date&order=desc${filter}`);
    if (!res.ok) throw new Error();
    const { rows } = await res.json();
    if (search !== latestSearch) return;
    conversations.value = rows.map((r: ConversationItem) => ({
      id: r.id, title: r.title || 'Untitled', agent: r.agent, project: r.project, date: r.date,
    }));
    searchedFor.value = text;
  } catch {
    if (search === latestSearch) searchFailed.value = true;
  } finally {
    if (search === latestSearch) loading.value = false;
  }
}

/**
 * Command palette composable (singleton).
 *
 * Provides Cmd+K palette state, search, and keyboard navigation.
 * Pass a router instance for navigation (required in App.vue context).
 */
export function useCommandPalette(router?: Router) {
  async function open() {
    isOpen.value = true;
    query.value = '';
    highlightedIndex.value = 0;

    searchConversations();

    // IMPR-10: lazy-load recent sub-agents (parallel to conversations).
    if (!recentSubagentsLoaded) {
      try {
        const res = await fetch(`${API_BASE}/api/analytics/subagents/recent?limit=100`);
        if (res.ok) {
          recentSubagents.value = await res.json();
          recentSubagentsFuse = new Fuse(recentSubagents.value, {
            keys: [{ name: 'description', weight: 1 }],
            threshold: 0.4,
            includeMatches: false,
            minMatchCharLength: 2,
            ignoreLocation: true,
          });
          recentSubagentsLoaded = true;
        }
      } catch {
        // Silently fail -- palette still works without recent sub-agents.
      }
    }
  }

  /** Push the currently-open conversation's sub-agent list. Called by ConversationDetailPage. */
  function setCurrentConversationSubagents(list: CurrentSubagentItem[], conversationId: string | null) {
    currentConversationSubagents.value = list;
    currentConversationId.value = conversationId;
  }

  function close() {
    isOpen.value = false;
    query.value = '';
    highlightedIndex.value = 0;
  }

  function navigateUp() {
    highlightedIndex.value = Math.max(0, highlightedIndex.value - 1);
  }

  function navigateDown() {
    highlightedIndex.value = Math.min(allResults.value.length - 1, highlightedIndex.value + 1);
  }

  function select() {
    const result = allResults.value[highlightedIndex.value];
    if (!result) return;

    if (result.type === 'action') {
      result.item.run();
    } else if (router) {
      if (result.type === 'page') {
        router.push(result.item.path);
      } else if (result.type === 'conversation') {
        router.push(`/conversations/${result.item.id}`);
      } else if (result.type === 'current-subagent') {
        // In-page jump: push ?jump= to current route; ConversationDetailPage consumes it.
        // replace: it stays on this page, so Back must not stop here again
        if (currentConversationId.value) {
          router.replace({
            path: `/conversations/${currentConversationId.value}`,
            query: { jump: result.item.toolCallId },
          });
        }
      } else if (result.type === 'recent-subagent') {
        router.push({
          path: `/conversations/${result.item.conversationId}`,
          query: { jump: result.item.toolCallId },
        });
      }
    }
    close();
  }

  return {
    isOpen,
    query,
    loading,
    searchFailed,
    searchedFor,
    retrySearch: searchConversations,
    filteredPages,
    filteredConversations,
    filteredCurrentSubagents,
    filteredRecentSubagents,
    filteredActions,
    allResults,
    highlightedIndex,
    open,
    close,
    navigateUp,
    navigateDown,
    select,
    setCurrentConversationSubagents,
  };
}
