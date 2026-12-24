<template>
  <button class="btn btn-ghost btn-sm gap-1" @click="goBack">
    <ArrowLeft class="w-4 h-4" aria-hidden="true" />
    {{ label }}
  </button>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { ArrowLeft } from 'lucide-vue-next';

const route = useRoute();
const router = useRouter();

const NAMES: Record<string, string> = {
  overview: 'Overview',
  conversations: 'Conversations',
  'conversation-detail': 'Previous conversation',
  analytics: 'Analytics',
  memory: 'Memory',
  settings: 'Settings',
};

/** The page Back goes to, as vue-router keeps it; none when this page was opened directly. */
function backPath(): string | null {
  return window.history.state?.back ?? null;
}

const label = computed(() => {
  void route.fullPath; // history.state is not reactive, the route is
  const back = backPath();
  if (!back) return NAMES.conversations;
  const target = router.resolve(back);
  return target.name === 'project' ? String(target.params.name) : NAMES[String(target.name)] ?? 'Back';
});

function goBack() {
  if (backPath()) router.back();
  else router.push('/conversations');
}
</script>
