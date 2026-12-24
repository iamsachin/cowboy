<template>
  <div class="bg-base-200 rounded-lg p-4">
    <!-- Filter bar -->
    <div class="flex items-center gap-2 flex-wrap mb-3">
      <select
        class="select select-bordered select-sm"
        :value="kind"
        @change="setKind(($event.target as HTMLSelectElement).value as 'primary' | 'all' | 'subagent')"
        title="Filter by conversation kind"
      >
        <option value="primary">Primary</option>
        <option value="all">All</option>
        <option value="subagent">Sub-agents</option>
      </select>

      <select
        class="select select-bordered select-sm"
        :value="agent"
        @change="setAgent(($event.target as HTMLSelectElement).value)"
      >
        <option value="">All Agents</option>
        <option v-for="a in agentOptions" :key="a" :value="a">{{ AGENT_LABELS[a] || a }}</option>
      </select>

      <select
        class="select select-bordered select-sm"
        :value="project"
        @change="setProject(($event.target as HTMLSelectElement).value)"
      >
        <option value="">All Projects</option>
        <option
          v-for="p in projectOptions"
          :key="p"
          :value="p"
        >
          {{ p }}
        </option>
      </select>

      <div class="relative">
        <input
          v-model="searchQuery"
          type="search"
          class="input input-bordered input-sm pr-14"
          placeholder="Search conversations..."
          @keydown.enter="submitSearch"
        />
        <span
          v-if="loading && searchQuery"
          class="absolute right-7 top-1/2 -translate-y-1/2 loading loading-spinner loading-xs"
        ></span>
        <button
          v-if="searchQuery"
          class="absolute right-1 top-1/2 -translate-y-1/2 btn btn-ghost btn-xs btn-circle"
          @click="clearSearch"
          title="Clear search"
        >
          &times;
        </button>
      </div>
    </div>

    <ConversationTable
      :data="data"
      :loading="loading"
      :page="page"
      :sort-field="sortField"
      :sort-order="sortOrder"
      :new-ids="newIds"
      :search-query="searchQuery"
      @sort="setSort"
      @page="setPage"
    />
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useConversationBrowser } from '../composables/useConversationBrowser';
import ConversationTable from './ConversationTable.vue';
import { AGENTS, AGENT_LABELS } from '../utils/agent-constants';

const {
  data,
  loading,
  page,
  sortField,
  sortOrder,
  agent,
  project,
  searchQuery,
  kind,
  setSort,
  setPage,
  setAgent,
  setProject,
  setKind,
  submitSearch,
  clearSearch,
  filterOptions,
  newIds,
} = useConversationBrowser();

// Use API-provided filter options, with fallback to hardcoded/page-derived values
const agentOptions = computed(() => {
  return filterOptions.value?.agents ?? AGENTS;
});

const projectOptions = computed(() => {
  if (filterOptions.value?.projects) return filterOptions.value.projects;
  // Fallback: collect from current page
  if (!data.value) return [];
  const projects = new Set<string>();
  for (const row of data.value.rows) {
    if (row.project) projects.add(row.project);
  }
  return Array.from(projects).sort();
});
</script>
