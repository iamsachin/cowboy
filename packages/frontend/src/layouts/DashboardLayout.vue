<template>
  <!-- The page is a card on the window. --card-top: where it starts, for what is fixed on top of it -->
  <div class="flex h-screen bg-base-200" :style="{ '--card-top': sidebarHidden ? '40px' : '8px' }" data-tauri-drag-region>
    <AppSidebar v-show="!sidebarHidden" />
    <!-- Without the sidebar, the window buttons sit in this line; pl-20 leaves room for them -->
    <div v-if="sidebarHidden" class="fixed top-0 inset-x-0 h-10 pl-20 flex items-center" data-tauri-drag-region>
      <button class="btn btn-ghost btn-sm" @click="sidebarHidden = false">
        <PanelLeftOpen class="w-4 h-4" aria-hidden="true" />
        Show sidebar
        <kbd class="kbd kbd-xs">⌘ B</kbd>
      </button>
    </div>
    <main
      ref="mainRef"
      class="flex-1 min-w-0 overflow-y-auto relative mt-(--card-top) mr-2 mb-2 rounded-xl border border-base-content/10 bg-base-300"
      :class="{ 'ml-2': sidebarHidden }"
    >
      <slot />
    </main>
    <ShortcutCheatSheet />
    <CommandPalette />
  </div>
</template>

<script setup lang="ts">
import { nextTick, onUnmounted, ref, watch } from 'vue';
import { useRouter } from 'vue-router';
import { PanelLeftOpen } from '@lucide/vue';
import AppSidebar from '../components/AppSidebar.vue';
import ShortcutCheatSheet from '../components/ShortcutCheatSheet.vue';
import CommandPalette from '../components/CommandPalette.vue';
import { useKeyboardShortcuts, showCheatSheet } from '../composables/useKeyboardShortcuts';
import { useAccounts } from '../composables/useAccounts';
import { useCommandPalette } from '../composables/useCommandPalette';

const { register } = useKeyboardShortcuts();
const router = useRouter();

// <main> outlives the pages inside it: a new page starts at the top, going back returns to the old place
const mainRef = ref<HTMLElement | null>(null);
const positions = new Map<string, number>();
let wentBack = false;
let stopRestoring = () => {};

const offs = [
  router.options.history.listen(() => { wentBack = true; }),
  router.beforeEach((_to, from) => { positions.set(from.path, mainRef.value?.scrollTop ?? 0); }),
  router.afterEach((to, from) => {
    const target = wentBack ? positions.get(to.path) ?? 0 : 0;
    wentBack = false;
    if (to.path !== from.path) restoreScroll(target);
  }),
];
onUnmounted(() => {
  offs.forEach((off) => off());
  stopRestoring();
});

/** The page may still be loading, so keep trying until it is tall enough or the user scrolls. */
async function restoreScroll(target: number) {
  stopRestoring();
  await nextTick();
  const main = mainRef.value;
  if (!main) return;
  main.scrollTop = target;
  if (main.scrollTop >= target - 1) return;

  const timer = setInterval(() => {
    main.scrollTop = target;
    if (main.scrollTop >= target - 1) stopRestoring();
  }, 50);
  const timeout = setTimeout(() => stopRestoring(), 2000);
  const cancel = () => stopRestoring();
  const events = ['wheel', 'keydown', 'pointerdown'];
  events.forEach((e) => window.addEventListener(e, cancel, { passive: true }));
  stopRestoring = () => {
    clearInterval(timer);
    clearTimeout(timeout);
    events.forEach((e) => window.removeEventListener(e, cancel));
  };
}
const { open: openPalette } = useCommandPalette(router);

// Sidebar fully-hidden state (separate from the sidebar's own collapse toggle)
const sidebarHidden = ref(localStorage.getItem('sidebar-hidden') === 'true');

watch(sidebarHidden, (val) => {
  localStorage.setItem('sidebar-hidden', String(val));
});

// Cmd+B: toggle sidebar visibility
register({
  key: 'b',
  meta: true,
  handler: () => {
    sidebarHidden.value = !sidebarHidden.value;
  },
});

// Cmd+K: open command palette
register({
  key: 'k',
  meta: true,
  handler: () => {
    openPalette();
  },
});

// Cmd+1 to Cmd+4: pages, Cmd+comma: settings
const PAGE_KEYS = { 1: '/overview', 2: '/conversations', 3: '/analytics', 4: '/memory', ',': '/settings' };
for (const [key, path] of Object.entries(PAGE_KEYS)) {
  register({ key, meta: true, handler: () => { router.push(path); } });
}

// Shift+Cmd+A: the next account view
register({ key: 'a', meta: true, shift: true, handler: useAccounts().showNext });

// Cmd+[: back
register({ key: '[', meta: true, handler: () => { router.back(); } });

// ?: open cheat sheet
register({
  key: '?',
  handler: () => {
    showCheatSheet.value = true;
  },
});
</script>
