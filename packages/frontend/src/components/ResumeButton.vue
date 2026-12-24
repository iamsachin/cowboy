<template>
  <button
    class="btn shrink-0"
    :class="small ? 'btn-xs' : 'btn-sm'"
    :disabled="!command"
    :title="state === 'gone' ? 'Claude Code has deleted this conversation\'s log, so it can\'t be continued' : 'Copy the command that continues this conversation in Claude Code'"
    @click="copy"
  >
    <Play class="w-4 h-4" aria-hidden="true" />
    {{ state === 'gone' ? 'Log deleted' : 'Continue' }}
  </button>
</template>

<script setup lang="ts">
import { ref } from 'vue';
import { Play } from 'lucide-vue-next';
import { useToast } from '../composables/useToast';
import { API_BASE } from '../utils/api-base';

const props = defineProps<{ id: string; small?: boolean }>();
const toast = useToast();

// Loaded up front: Safari's engine only allows copying directly inside the click
const command = ref<string | null>(null);
const state = ref<'loading' | 'ready' | 'gone'>('loading');

async function load() {
  try {
    const res = await fetch(`${API_BASE}/api/conversations/${props.id}/resume`);
    if (res.ok) {
      command.value = (await res.json()).command;
      state.value = 'ready';
    } else if (res.status === 404) {
      state.value = 'gone';
    }
  } catch {
    // The button stays off; the page itself reports that Cowboy can't be reached
  }
}
load();

async function copy() {
  try {
    await navigator.clipboard.writeText(command.value!);
    toast.success('Command copied', 'Paste it in a terminal to continue.');
  } catch {
    toast.error("Couldn't copy the command", `Run this in a terminal: ${command.value}`);
  }
}
</script>
