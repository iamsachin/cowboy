<template>
  <dialog ref="dialogRef" class="modal" aria-labelledby="delete-data-title" @close="typed = ''">
    <div class="modal-box">
      <h2 id="delete-data-title" class="font-bold text-lg">{{ agent ? `Delete all ${agentLabel} data?` : 'Delete all data?' }}</h2>
      <p class="py-4 text-sm">
        Cowboy will delete {{ count.toLocaleString('en-US') }} conversation{{ count === 1 ? '' : 's' }}.
        Any whose logs Claude Code has already removed can't be brought back.
      </p>
      <form @submit.prevent="confirm">
        <label class="flex items-center gap-2 text-sm">
          <span>Type <strong>delete</strong> to continue</span>
          <input v-model="typed" class="input input-sm w-32" autocomplete="off" autocapitalize="off" spellcheck="false" />
        </label>
        <div class="modal-action">
          <button type="button" class="btn" @click="dialogRef?.close()">Keep my data</button>
          <button class="btn btn-error" :disabled="!confirmed">Delete all data</button>
        </div>
      </form>
    </div>
    <form method="dialog" class="modal-backdrop"><button>Close</button></form>
  </dialog>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { AGENT_LABELS } from '../utils/agent-constants';

const emit = defineEmits<{ confirm: [agent?: string] }>();

const dialogRef = ref<HTMLDialogElement | null>(null);
const typed = ref('');
const count = ref(0);
const agent = ref<string | undefined>();
const agentLabel = computed(() => AGENT_LABELS[agent.value ?? ''] ?? agent.value);
const confirmed = computed(() => typed.value.trim().toLowerCase() === 'delete');

function confirm() {
  if (!confirmed.value) return;
  dialogRef.value?.close();
  emit('confirm', agent.value);
}

defineExpose({
  open(conversations: number, forAgent?: string) {
    count.value = conversations;
    agent.value = forAgent;
    typed.value = '';
    dialogRef.value?.showModal();
  },
});
</script>
