<template>
  <button
    class="btn btn-ghost btn-xs btn-square"
    :aria-pressed="on"
    :aria-label="on ? 'Remove star' : 'Star this conversation'"
    :title="on ? 'Remove star' : 'Star this conversation'"
    @click.stop="toggle"
  >
    <Star class="w-4 h-4" :class="on ? 'fill-current text-warning' : 'text-base-content/70'" aria-hidden="true" />
  </button>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue';
import { Star } from 'lucide-vue-next';
import { useToast } from '../composables/useToast';
import { API_BASE } from '../utils/api-base';

const props = defineProps<{ id: string; starred: boolean }>();

const on = ref(props.starred);
watch(() => props.starred, (v) => { on.value = v; });

const toast = useToast();

async function toggle() {
  on.value = !on.value; // shown at once, taken back if saving fails
  try {
    const res = await fetch(`${API_BASE}/api/conversations/${props.id}/star`, { method: on.value ? 'PUT' : 'DELETE' });
    if (!res.ok) throw new Error();
  } catch {
    on.value = !on.value;
    toast.error("Couldn't save the star", 'The conversation is as it was.', { label: 'Try again', run: toggle });
  }
}
</script>
