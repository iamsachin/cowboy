<template>
  <dialog
    ref="dialogRef"
    class="modal modal-bottom sm:modal-middle"
    aria-labelledby="update-title"
    @cancel="installing && $event.preventDefault()"
    @close="dialogOpen = false"
  >
    <div v-if="update" class="modal-box space-y-4 text-sm">
      <div class="flex items-center gap-4">
        <img src="/cowboy-icon.png" alt="" class="w-14 h-14 rounded-xl" />
        <div>
          <h3 id="update-title" class="font-bold text-lg">Cowboy {{ update.version }} is available</h3>
          <p class="text-base-content/70">You have {{ currentVersion }}.</p>
        </div>
      </div>

      <div
        v-if="update.notes"
        class="thinking-content bg-base-200 rounded-lg p-4 max-h-48 overflow-y-auto"
        v-html="renderMarkdown(update.notes)"
      ></div>

      <div v-if="installing" role="status" class="space-y-1">
        <p>{{ progress < 100 ? `Downloading… ${progress}%` : 'Installing. Cowboy will restart.' }}</p>
        <progress class="progress progress-primary w-full" :value="progress" max="100" aria-label="Download progress"></progress>
      </div>
      <template v-else>
        <div class="space-y-1">
          <p>Or update with Homebrew, then reopen Cowboy:</p>
          <div class="flex items-center gap-2">
            <code class="bg-base-200 rounded px-2 py-1 select-all break-all">{{ BREW_COMMAND }}</code>
            <button class="btn btn-ghost btn-xs btn-square" :aria-label="copied ? 'Copied' : 'Copy command'" @click="copyBrewCommand">
              <Check v-if="copied" class="w-3.5 h-3.5" />
              <Copy v-else class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
        <p v-if="dialogError" role="alert" class="text-error">{{ dialogError }}</p>
      </template>

      <div class="modal-action">
        <button class="btn btn-sm btn-ghost mr-auto" :disabled="installing" @click="openReleasePage">Download page</button>
        <button class="btn btn-sm" :disabled="installing" @click="dialogOpen = false">Later</button>
        <button class="btn btn-sm btn-primary" :disabled="installing" autofocus @click="installUpdate">Install and restart</button>
      </div>
    </div>
  </dialog>
</template>

<script setup lang="ts">
import { ref, watchEffect } from 'vue';
import { Check, Copy } from 'lucide-vue-next';
import { useUpdateCheck } from '../composables/useUpdateCheck';
import { renderMarkdown } from '../utils/render-markdown';

const BREW_COMMAND = 'brew update && brew upgrade --cask cowboy';

const {
  currentVersion, update, installing, progress, dialogOpen, dialogError, installUpdate, openReleasePage,
} = useUpdateCheck();

const dialogRef = ref<HTMLDialogElement | null>(null);
const copied = ref(false);

watchEffect(() => {
  if (dialogOpen.value) {
    copied.value = false;
    dialogRef.value?.showModal();
  } else {
    dialogRef.value?.close();
  }
}, { flush: 'post' });

async function copyBrewCommand() {
  try {
    await navigator.clipboard.writeText(BREW_COMMAND);
    copied.value = true;
  } catch {
    dialogError.value = 'Could not copy. Select the command instead.';
  }
}
</script>
