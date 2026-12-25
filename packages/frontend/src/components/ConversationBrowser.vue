<template>
  <div class="bg-base-200 rounded-lg p-4">
    <!-- Filters -->
    <div class="flex items-center gap-2 mb-3">
      <label class="input input-sm flex-1 min-w-40">
        <Search class="w-4 h-4 text-base-content/70 shrink-0" aria-hidden="true" />
        <input
          v-model="searchQuery"
          type="search"
          placeholder="Search titles, messages and changed files"
          aria-label="Search titles, messages and changed files"
          @keydown.enter="submitSearch"
        />
        <span v-if="loading && searchQuery" class="loading loading-spinner loading-xs" aria-hidden="true"></span>
      </label>

      <select v-model="project" class="select select-sm w-40" aria-label="Project">
        <option value="">All projects</option>
        <option v-for="p in projectOptions" :key="p" :value="p">{{ p }}</option>
      </select>

      <select v-model="kind" class="select select-sm w-44" aria-label="Show">
        <option v-for="(label, value) in KINDS" :key="value" :value="value">{{ label }}</option>
      </select>

      <select v-if="showAgent" v-model="agent" class="select select-sm w-36" aria-label="Agent">
        <option value="">All agents</option>
        <option v-for="a in filterOptions?.agents" :key="a" :value="a">{{ AGENT_LABELS[a] || a }}</option>
      </select>

      <button class="btn btn-sm" :class="{ 'btn-active': starredOnly }" :aria-pressed="starredOnly" @click="starredOnly = !starredOnly">
        <Star class="w-4 h-4" :class="{ 'fill-current text-warning': starredOnly }" aria-hidden="true" />
        Starred
      </button>
    </div>

    <!-- What is filtered, and how many are left -->
    <div class="flex items-center gap-2 flex-wrap mb-3 text-sm min-h-6">
      <span v-if="data" role="status">{{ data.total.toLocaleString('en-US') }} {{ kind === 'subagent' ? 'sub-agent' : 'conversation' }}{{ data.total === 1 ? '' : 's' }}</span>
      <button v-for="chip in chips" :key="chip.label" class="btn btn-xs" :aria-label="`Remove filter: ${chip.label}`" @click="chip.clear">
        {{ chip.label }}
        <X class="w-3 h-3" aria-hidden="true" />
      </button>
      <button v-if="chips.length > 0" class="btn btn-xs btn-ghost" @click="clearFilters">Clear filters</button>

      <span v-if="hidden.length > 0" class="ml-auto flex items-center gap-1 text-base-content/70">
        {{ hidden.length }} project{{ hidden.length === 1 ? '' : 's' }} hidden ·
        <button class="link min-h-6" :aria-expanded="showHidden" @click="showHidden = !showHidden">{{ showHidden ? 'Close' : 'Show' }}</button>
      </span>
    </div>
    <div v-if="showHidden && hidden.length > 0" class="mb-3 rounded-lg bg-base-300 p-3">
      <HiddenProjects :hidden="hidden" @show="setHidden($event, false)" />
    </div>

    <ConversationTable
      :data="data"
      :loading="loading"
      :error="error"
      :page="page"
      :sort-field="sortField"
      :sort-order="sortOrder"
      :new-ids="newIds"
      :search-query="search"
      :show-agent="showAgent"
      :expanded-rows="expandedRows"
      @sort="setSort"
      @page="page = $event"
      @retry="reload"
    />
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { Search, Star, X } from '@lucide/vue';
import { useConversationBrowser } from '../composables/useConversationBrowser';
import { useHiddenProjects } from '../composables/useHiddenProjects';
import ConversationTable from './ConversationTable.vue';
import HiddenProjects from './HiddenProjects.vue';
import { AGENT_LABELS } from '../utils/agent-constants';

const {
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
} = useConversationBrowser();

const { hidden, setHidden } = useHiddenProjects();
const showHidden = ref(false);

const KINDS = { primary: 'Conversations', all: 'With sub-agents', subagent: 'Only sub-agents' };

const showAgent = computed(() => (filterOptions.value?.agents.length ?? 0) > 1 || agent.value !== '');

// The chosen project stays in the list when the new dates have nothing from it
const projectOptions = computed(() => {
  const names = new Set(filterOptions.value?.projects);
  if (project.value) names.add(project.value);
  return [...names].sort();
});

const chips = computed(() => [
  ...(file.value ? [{ label: `Changed ${file.value.split('/').pop()}, any date`, clear: () => { file.value = ''; } }] : []),
  ...(search.value ? [{ label: `“${search.value}”`, clear: () => { searchQuery.value = ''; } }] : []),
  ...(project.value ? [{ label: project.value, clear: () => { project.value = ''; } }] : []),
  ...(kind.value !== 'primary' ? [{ label: KINDS[kind.value], clear: () => { kind.value = 'primary'; } }] : []),
  ...(agent.value ? [{ label: AGENT_LABELS[agent.value] || agent.value, clear: () => { agent.value = ''; } }] : []),
  ...(starredOnly.value ? [{ label: 'Starred, any date', clear: () => { starredOnly.value = false; } }] : []),
]);
</script>
