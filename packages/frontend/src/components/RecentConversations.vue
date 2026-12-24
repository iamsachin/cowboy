<template>
  <section class="bg-base-200 rounded-lg p-4">
    <div class="flex items-center justify-between mb-3">
      <h2 class="text-lg font-semibold">Recent conversations</h2>
      <router-link v-if="data && data.total > 0" to="/conversations" class="btn btn-sm btn-ghost" @click="project && filterByProject(project)">
        View all {{ data.total.toLocaleString('en-US') }}
        <ArrowRight class="w-4 h-4" aria-hidden="true" />
      </router-link>
    </div>

    <LoadError v-if="error" what="conversations" @retry="reload" />
    <div v-else-if="!data" class="flex justify-center py-6">
      <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
    </div>
    <p v-else-if="data.rows.length === 0" class="text-center py-6 text-base-content/70">No conversations in this period</p>
    <div v-else class="overflow-x-auto">
      <table class="table table-zebra table-sm">
        <thead>
          <tr>
            <th>Title</th>
            <th v-if="!project">Project</th>
            <th>Date</th>
            <th class="text-right">Cost</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in data.rows" :key="row.id" class="cursor-pointer hover" @click="router.push(`/conversations/${row.id}`)">
            <td class="w-full max-w-0">
              <span class="flex items-center gap-2">
                <AccountMark v-if="isCombined" :id="row.account" class="shrink-0" />
                <router-link :to="`/conversations/${row.id}`" class="block truncate hover:underline" @click.stop>
                  {{ cleanTitle(row.title ?? '') || 'Untitled' }}
                </router-link>
              </span>
            </td>
            <td v-if="!project" class="whitespace-nowrap"><ProjectLink :name="row.project" /></td>
            <td class="whitespace-nowrap">{{ formatDay(row.date) }}</td>
            <td class="text-right tabular-nums">{{ row.cost === null ? 'N/A' : formatCost(row.cost) }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>

<script setup lang="ts">
import { useRouter } from 'vue-router';
import { ArrowRight } from '@lucide/vue';
import type { ConversationListResponse } from '../types';
import { filterByProject } from '../composables/useConversationBrowser';
import { useAccounts } from '../composables/useAccounts';
import { useDateRange } from '../composables/useDateRange';
import { useLiveFetch } from '../composables/useLiveFetch';
import { cleanTitle } from '../utils/content-sanitizer';
import { formatDay } from '../utils/dates';
import { formatCost } from '../utils/format-tokens';
import AccountMark from './AccountMark.vue';
import LoadError from './LoadError.vue';
import ProjectLink from './ProjectLink.vue';

const props = withDefaults(defineProps<{
  /** Only this project's conversations. */
  project?: string;
  limit?: number;
}>(), { limit: 5 });

const router = useRouter();
const { isCombined } = useAccounts();
const { dateRange } = useDateRange();
const { data, error, reload } = useLiveFetch<ConversationListResponse>(
  () => `/api/analytics/conversations?sort=date&order=desc&limit=${props.limit}&from=${dateRange.value.from}&to=${dateRange.value.to}`
    + (props.project ? `&project=${encodeURIComponent(props.project)}` : ''),
);
</script>
