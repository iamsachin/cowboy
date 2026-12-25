import { computed, onScopeDispose, reactive, ref, watch } from 'vue';
import type { ConversationListResponse, SearchConversationListResponse } from '../types';
import { accountId, withAccount } from './useAccounts';
import { useDateRange } from './useDateRange';
import { useLiveFetch } from './useLiveFetch';

export type BrowserResponse = ConversationListResponse | SearchConversationListResponse;
export type ConversationKind = 'primary' | 'all' | 'subagent';

const PAGE_SIZE = 20;

// Module-level, so filters, sort, page and rows are still there after visiting a conversation
const data = ref<BrowserResponse | null>(null);
const page = ref(1);
const sortField = ref('date');
const sortOrder = ref<'asc' | 'desc'>('desc');
const agent = ref('');
const project = ref('');
const kind = ref<ConversationKind>('primary');
const starredOnly = ref(false);
/** Path of a file: only conversations that changed it. */
const file = ref('');
/** What is typed; `search` is what has been searched for. */
const searchQuery = ref('');
const search = ref('');
const expandedRows = reactive(new Set<string>());

// The project may not exist in another account
watch(accountId, () => {
  project.value = '';
  page.value = 1;
}, { flush: 'sync' });

function clearFilters(): void {
  agent.value = '';
  project.value = '';
  kind.value = 'primary';
  starredOnly.value = false;
  file.value = '';
  searchQuery.value = '';
  search.value = '';
}

/** Opens the Conversations page on one project; the caller navigates. */
export function filterByProject(name: string): void {
  clearFilters();
  project.value = name;
}

/** Opens the Conversations page on those that changed one file; the caller navigates. */
export function filterByFile(path: string): void {
  clearFilters();
  file.value = path;
}

export function useConversationBrowser() {
  const { dateRange } = useDateRange();
  const range = computed(() => `from=${dateRange.value.from}&to=${dateRange.value.to}`);

  const url = computed(() => {
    const params = new URLSearchParams({
      page: String(page.value),
      limit: String(PAGE_SIZE),
      sort: sortField.value,
      order: sortOrder.value,
    });
    if (agent.value) params.set('agent', agent.value);
    if (project.value) params.set('project', project.value);
    if (search.value) params.set('search', search.value);
    if (kind.value !== 'primary') params.set('kind', kind.value);
    if (starredOnly.value) params.set('starred', 'true');
    if (file.value) params.set('file', file.value);
    // Starred conversations and the history of a file are for finding old ones, whatever their date
    return withAccount(`/api/analytics/conversations?${starredOnly.value || file.value ? 'from=2020-01-01' : range.value}&${params}`);
  });

  // Any change of what is listed starts at page 1. sync: the URL changes once, not twice.
  watch([range, sortField, sortOrder, agent, project, kind, starredOnly, file, search], () => { page.value = 1; }, { flush: 'sync' });

  const { loading, error, reload } = useLiveFetch<BrowserResponse>(() => url.value, data);
  const { data: filterOptions } = useLiveFetch<{ projects: string[]; agents: string[] }>(() => `/api/analytics/filters?${range.value}`);

  // Rows that a live update added are highlighted for 2 seconds
  const newIds = ref<Set<string>>(new Set());
  let newIdsTimer: ReturnType<typeof setTimeout> | undefined;
  let shownUrl = data.value ? url.value : '';
  watch(data, (now, before) => {
    if (now && before && shownUrl === url.value) {
      const known = new Set(before.rows.map((r) => r.id));
      newIds.value = new Set(now.rows.map((r) => r.id).filter((id) => !known.has(id)));
      clearTimeout(newIdsTimer);
      newIdsTimer = setTimeout(() => { newIds.value = new Set(); }, 2000);
    }
    shownUrl = url.value;
  });

  function setSort(field: string): void {
    if (sortField.value === field) {
      sortOrder.value = sortOrder.value === 'asc' ? 'desc' : 'asc';
    } else {
      sortField.value = field;
      sortOrder.value = 'desc';
    }
  }

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function submitSearch(): void {
    clearTimeout(searchTimer);
    search.value = searchQuery.value.trim();
  }
  watch(searchQuery, (typed) => {
    clearTimeout(searchTimer);
    if (typed) searchTimer = setTimeout(submitSearch, 400);
    else submitSearch();
  });

  onScopeDispose(() => {
    clearTimeout(searchTimer);
    clearTimeout(newIdsTimer);
  });

  return {
    data,
    loading,
    error,
    reload,
    page,
    sortField,
    sortOrder,
    agent,
    project,
    kind,
    starredOnly,
    file,
    searchQuery,
    search,
    expandedRows,
    newIds,
    filterOptions,
    setSort,
    submitSearch,
    clearFilters,
  };
}
