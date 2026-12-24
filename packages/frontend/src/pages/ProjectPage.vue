<template>
  <div class="px-4 pt-2 pb-4 space-y-4">
    <BackButton />
    <div class="flex items-center justify-between flex-wrap gap-2" data-tauri-drag-region="deep">
      <h1 class="text-2xl font-bold break-all">{{ name }}</h1>
      <div class="flex items-center flex-wrap gap-2">
        <DateRangeFilter />
        <button class="btn btn-sm" :title="isHidden ? '' : 'Leaves it out of lists. Totals still count it.'" @click="setHidden(name, !isHidden)">
          <component :is="isHidden ? Eye : EyeOff" class="w-4 h-4" aria-hidden="true" />
          {{ isHidden ? 'Show in lists again' : 'Hide from lists' }}
        </button>
      </div>
    </div>

    <div v-if="stats.error.value" class="card bg-base-200 px-4">
      <LoadError what="this project's totals" @retry="stats.reload" />
    </div>
    <div v-else class="grid grid-cols-1 sm:grid-cols-3 gap-4">
      <KpiCard title="Estimated Cost" :value="stats.data.value ? formatCost(project?.totalCost ?? 0) : '--'" description="In the chosen dates" :icon="DollarSign" />
      <KpiCard
        title="Conversations"
        :value="stats.data.value ? (project?.conversationCount ?? 0).toLocaleString('en-US') : '--'"
        description="In the chosen dates"
        :icon="MessageSquare"
      />
      <KpiCard
        title="Total Tokens"
        :value="stats.data.value ? formatTokenCount(project?.totalTokens ?? 0) : '--'"
        :full-value="`${(project?.totalTokens ?? 0).toLocaleString('en-US')} tokens`"
        description="In the chosen dates"
        :icon="Coins"
      />
    </div>

    <RecentConversations :project="name" :limit="10" />

    <section class="bg-base-200 rounded-lg p-4">
      <h2 class="text-lg font-semibold mb-3">Memory files</h2>
      <LoadError v-if="memory.error.value" what="memory files" @retry="memory.reload" />
      <p v-else-if="memoryFiles.length === 0" class="text-sm text-base-content/70">
        {{ memory.data.value ? 'Claude Code has saved no memory for this project.' : 'Loading…' }}
      </p>
      <ul v-else class="space-y-1">
        <li v-for="f in memoryFiles" :key="`${f.project}/${f.file}`">
          <router-link :to="{ name: 'memory', query: f }" class="inline-flex items-center gap-2 min-h-6 text-sm hover:underline">
            <FileText class="w-3.5 h-3.5 shrink-0" aria-hidden="true" />{{ f.file }}
          </router-link>
        </li>
      </ul>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useRoute } from 'vue-router';
import { Coins, DollarSign, Eye, EyeOff, FileText, MessageSquare } from '@lucide/vue';
import BackButton from '../components/BackButton.vue';
import DateRangeFilter from '../components/DateRangeFilter.vue';
import KpiCard from '../components/KpiCard.vue';
import LoadError from '../components/LoadError.vue';
import RecentConversations from '../components/RecentConversations.vue';
import { useDateRange } from '../composables/useDateRange';
import { useHiddenProjects } from '../composables/useHiddenProjects';
import { useLiveFetch } from '../composables/useLiveFetch';
import type { ProjectStatsRow } from '../types';
import { formatCost, formatTokenCount } from '../utils/format-tokens';
import type { ProjectMemory } from '../utils/memory';

const name = useRoute().params.name as string;

const { dateRange } = useDateRange();
const stats = useLiveFetch<ProjectStatsRow[]>(() => `/api/analytics/project-stats?from=${dateRange.value.from}&to=${dateRange.value.to}`);
const project = computed(() => stats.data.value?.find((p) => p.project === name));

const memory = useLiveFetch<ProjectMemory[]>(() => '/api/memory');
const memoryFiles = computed(() =>
  (memory.data.value ?? [])
    .filter((p) => p.name === name)
    .flatMap((p) => p.files.map((f) => ({ project: p.project, file: f.name }))),
);

const { hidden, setHidden } = useHiddenProjects();
const isHidden = computed(() => hidden.value.includes(name));
</script>
