<template>
  <div v-if="hasNews && collapsed" class="flex justify-center pb-2">
    <router-link :to="target" class="btn btn-sm btn-square btn-primary" :aria-label="`${title}: see what's new`" :title="`${title}: see what's new`">
      <Sparkles class="w-4 h-4" aria-hidden="true" />
    </router-link>
  </div>
  <section v-else-if="hasNews" class="mx-2.5 mb-2.5 shrink-0 px-3 py-2.5 rounded-box bg-primary/18 text-xs" :aria-label="title">
    <div class="flex items-center justify-between gap-2">
      <h2 class="font-bold">{{ title }}</h2>
      <button class="btn btn-ghost btn-xs btn-square -mr-1" aria-label="Close" title="Close" @click="markSeen">
        <X class="w-3.5 h-3.5" aria-hidden="true" />
      </button>
    </div>
    <p class="mt-0.5 mb-2 text-base-content/70">{{ summary }}</p>
    <router-link :to="target" class="btn btn-xs btn-primary">See what's new</router-link>
  </section>
</template>

<script setup lang="ts">
import { Sparkles, X } from '@lucide/vue';
import { useWhatsNew, WHATS_NEW } from '../composables/useWhatsNew';

defineProps<{ collapsed: boolean }>();

const { latest, hasNews, markSeen } = useWhatsNew();

const target = { path: '/settings', query: { section: WHATS_NEW } };
const title = latest.version === 'Unreleased' ? 'Cowboy was updated' : `Updated to ${latest.version}`;
const [first, second, ...others] = latest.features.map((f) => f.name);
const summary = [first, second && second[0].toLowerCase() + second.slice(1)].filter(Boolean).join(others.length ? ', ' : ' and ') + (others.length ? ' and more' : '');
</script>
