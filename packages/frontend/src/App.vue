<template>
  <!-- Tray panel: skip splash and dashboard layout -->
  <template v-if="isTrayPanel">
    <RouterView />
  </template>

  <!-- Splash screen while backend is starting -->
  <div v-else-if="!backendReady" class="flex items-center justify-center h-screen bg-base-100 text-base-content" data-tauri-drag-region="deep">
    <div class="text-center">
      <img src="/cowboy-icon.png" alt="Cowboy" class="w-24 h-24 mx-auto mb-6 rounded-2xl" />
      <p v-if="!startupError" class="text-base text-base-content/70 animate-pulse">{{ loadingQuip }}</p>
      <div v-else role="alert">
        <p class="text-lg font-semibold">Cowboy couldn't start</p>
        <p class="mt-1 text-base-content/70">Another copy may be running. Quit it and try again.</p>
        <button class="btn btn-primary btn-sm mt-4" @click="startPolling">Try again</button>
      </div>
    </div>
  </div>

  <!-- Main app once backend is ready -->
  <template v-else>
    <DashboardLayout>
      <RouterView :key="$route.path" />
    </DashboardLayout>
    <ToastContainer />
    <UpdateDialog />
    <BudgetAlerts />
  </template>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { RouterView, useRoute, useRouter } from 'vue-router';
import { isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import DashboardLayout from './layouts/DashboardLayout.vue';
import ToastContainer from './components/ToastContainer.vue';
import UpdateDialog from './components/UpdateDialog.vue';
import BudgetAlerts from './components/BudgetAlerts.vue';
import { API_BASE } from './utils/api-base';
import { startAccounts } from './composables/useAccounts';
import { useUpdateCheck } from './composables/useUpdateCheck';
import './composables/useTheme';

const route = useRoute();
const router = useRouter();
const { checkForUpdates } = useUpdateCheck();
const isTrayPanel = computed(() => route.path === '/tray-panel');

const loadingQuips = [
  'Saddling up the AI agents...',
  'Wrangling tokens from the digital frontier...',
  'Teaching robots to line dance...',
  'Herding LLMs into the corral...',
  'Tipping hat to the token gods...',
  'Riding shotgun with your copilot...',
  'Lassoing context windows...',
  'Rolling tumbleweeds through the codebase...',
  'Brewing cowboy coffee for the bots...',
  'Dusting off the neural spurs...',
];

const loadingQuip = loadingQuips[Math.floor(Math.random() * loadingQuips.length)];
const backendReady = ref(false);
const startupError = ref(false);

let pollTimer: ReturnType<typeof setInterval> | null = null;
let timeoutTimer: ReturnType<typeof setTimeout> | null = null;

function checkHealth() {
  fetch(`${API_BASE}/api/health`)
    .then((res) => {
      if (res.ok) return res.json();
      throw new Error('not ready');
    })
    .then(async (data) => {
      if (data && data.status === 'ok' && !backendReady.value) {
        cleanup();
        await startAccounts(); // the first page already opens with the right account
        backendReady.value = true;
        if (import.meta.env.PROD && isTauri() && !isTrayPanel.value) checkForUpdates({ background: true });
      }
    })
    .catch(() => {
      // Backend not ready yet, keep polling
    });
}

function cleanup() {
  if (pollTimer) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
  if (timeoutTimer) {
    clearTimeout(timeoutTimer);
    timeoutTimer = null;
  }
}

/** Polls /api/health every 500ms and gives up after 30 seconds. */
function startPolling() {
  cleanup();
  startupError.value = false;
  checkHealth();
  pollTimer = setInterval(checkHealth, 500);
  timeoutTimer = setTimeout(() => {
    cleanup();
    startupError.value = true;
  }, 30_000);
}

let updateTimer: ReturnType<typeof setInterval> | undefined;
const unlisten: Promise<() => void>[] = [];

onMounted(() => {
  // "Check for Updates…" in the app menu, sent to the main window only
  if (isTauri() && !isTrayPanel.value) {
    unlisten.push(
      listen('check-for-updates', () => { checkForUpdates(); }),
      // "Settings…" in the app menu, and links opened from the menu bar panel
      listen<string>('navigate', (e) => { router.push(e.payload); }),
    );
    if (import.meta.env.PROD) {
      updateTimer = setInterval(() => checkForUpdates({ background: true }), 24 * 60 * 60 * 1000);
    }
  }

  startPolling();
});

onUnmounted(() => {
  cleanup();
  clearInterval(updateTimer);
  unlisten.forEach((u) => u.then((off) => off()));
});
</script>
