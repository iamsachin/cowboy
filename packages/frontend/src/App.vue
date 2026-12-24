<template>
  <!-- Tray panel: skip splash and dashboard layout -->
  <template v-if="isTrayPanel">
    <RouterView />
  </template>

  <!-- Splash screen while backend is starting -->
  <div v-else-if="!backendReady" class="flex items-center justify-center h-screen bg-base-100 text-base-content">
    <div class="text-center">
      <img src="/cowboy-icon.png" alt="Cowboy" class="w-24 h-24 mx-auto mb-6 rounded-2xl" />
      <p v-if="!startupError" class="text-base text-base-content/60 animate-pulse">{{ loadingQuip }}</p>
      <p v-else class="text-lg text-error">Backend failed to start</p>
    </div>
  </div>

  <!-- Main app once backend is ready -->
  <template v-else>
    <DashboardLayout>
      <RouterView :key="$route.fullPath" />
    </DashboardLayout>
    <ToastContainer />
    <UpdateDialog />
  </template>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { RouterView, useRoute } from 'vue-router';
import { isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import DashboardLayout from './layouts/DashboardLayout.vue';
import ToastContainer from './components/ToastContainer.vue';
import UpdateDialog from './components/UpdateDialog.vue';
import { API_BASE } from './utils/api-base';
import { useUpdateCheck } from './composables/useUpdateCheck';

const route = useRoute();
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
    .then((data) => {
      if (data && data.status === 'ok') {
        backendReady.value = true;
        cleanup();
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

let updateTimer: ReturnType<typeof setInterval> | undefined;
let unlistenUpdates: Promise<() => void> | null = null;

onMounted(() => {
  // "Check for Updates…" in the app menu, sent to the main window only
  if (isTauri() && !isTrayPanel.value) {
    unlistenUpdates = listen('check-for-updates', () => {
      checkForUpdates();
    });
    if (import.meta.env.PROD) {
      updateTimer = setInterval(() => checkForUpdates({ background: true }), 24 * 60 * 60 * 1000);
    }
  }

  // Poll /api/health every 500ms
  checkHealth();
  pollTimer = setInterval(checkHealth, 500);

  // Timeout after 30 seconds
  timeoutTimer = setTimeout(() => {
    if (!backendReady.value) {
      startupError.value = true;
      if (pollTimer) {
        clearInterval(pollTimer);
        pollTimer = null;
      }
    }
  }, 30_000);
});

onUnmounted(() => {
  cleanup();
  clearInterval(updateTimer);
  unlistenUpdates?.then((off) => off());
});
</script>
