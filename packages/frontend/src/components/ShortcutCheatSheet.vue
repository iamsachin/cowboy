<template>
  <dialog
    ref="dialogRef"
    class="modal"
    @click.self="close"
  >
    <div class="modal-box max-w-lg">
      <h3 class="font-bold text-lg mb-4">Keyboard shortcuts</h3>

      <template v-for="group in GROUPS" :key="group.name">
        <h4 class="text-sm font-semibold text-base-content/70 mt-4 mb-2">{{ group.name }}</h4>
        <div class="space-y-1">
          <div
            v-for="s in group.items"
            :key="s.description"
            class="flex items-center justify-between py-1.5 px-2 rounded hover:bg-base-200"
          >
            <span class="text-sm">{{ s.description }}</span>
            <span class="flex gap-1">
              <kbd v-for="key in s.keys" :key="key" class="kbd kbd-sm">{{ key }}</kbd>
            </span>
          </div>
        </div>
      </template>

      <div class="modal-action">
        <button class="btn btn-sm btn-ghost" @click="close">Close</button>
      </div>
    </div>
    <form method="dialog" class="modal-backdrop">
      <button>close</button>
    </form>
  </dialog>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue';
import { showCheatSheet } from '../composables/useKeyboardShortcuts';

const dialogRef = ref<HTMLDialogElement | null>(null);

// Every shortcut, also those that only work on another page
const GROUPS = [
  {
    name: 'Anywhere',
    items: [
      { keys: ['⌘ K'], description: 'Search conversations, pages and actions' },
      { keys: ['⌘ 1', '⌘ 2', '⌘ 3', '⌘ 4'], description: 'Overview, Conversations, Analytics, Memory' },
      { keys: ['⌘ ,'], description: 'Settings' },
      { keys: ['⇧ ⌘ A'], description: 'Next account, if you have several' },
      { keys: ['⌘ ['], description: 'Back' },
      { keys: ['⌘ B'], description: 'Show or hide the sidebar' },
      { keys: ['?'], description: 'This list' },
    ],
  },
  {
    name: 'In a conversation',
    items: [
      { keys: ['⌘ F'], description: 'Search in the conversation' },
      { keys: ['J', 'K'], description: 'Next or previous turn' },
      { keys: ['E'], description: 'Open or close the selected turn' },
    ],
  },
  {
    name: 'In Memory',
    items: [{ keys: ['⌘ S'], description: 'Save the file you are editing' }],
  },
];

function close() {
  showCheatSheet.value = false;
}

watch(showCheatSheet, (val) => {
  if (val) {
    dialogRef.value?.showModal();
  } else {
    dialogRef.value?.close();
  }
});

// Also close when dialog is closed natively (Escape key)
watch(dialogRef, (el) => {
  if (el) {
    el.addEventListener('close', () => {
      showCheatSheet.value = false;
    });
  }
});
</script>
