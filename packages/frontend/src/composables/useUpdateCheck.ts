import { ref } from 'vue';
import { Channel, invoke } from '@tauri-apps/api/core';
import { API_BASE } from '../utils/api-base';
import { useToast } from './useToast';

export interface UpdateInfo {
  version: string;
  notes: string | null;
}

// Module-level singleton state: the app menu, the Settings page and the update dialog share it
const currentVersion = ref<string | null>(null);
const update = ref<UpdateInfo | null>(null);
const checking = ref(false);
const installing = ref(false);
/** Download progress in percent. */
const progress = ref(0);
const dialogOpen = ref(false);
/** Shown inside the dialog: an open modal covers toasts. */
const dialogError = ref<string | null>(null);

async function loadCurrentVersion(): Promise<string> {
  if (!currentVersion.value) {
    const res = await fetch(`${API_BASE}/api/health`);
    if (!res.ok) throw new Error(`Health check failed: ${res.status}`);
    currentVersion.value = (await res.json()).version as string;
  }
  return currentVersion.value;
}

/** Opens the update dialog if there is a newer version. A background check reports nothing else. */
async function checkForUpdates({ background = false } = {}): Promise<void> {
  if (checking.value || installing.value) return;
  const { success, error } = useToast();
  checking.value = true;
  try {
    const current = await loadCurrentVersion();
    update.value = await invoke<UpdateInfo | null>('check_update');
    dialogError.value = null;
    dialogOpen.value = update.value !== null;
    if (!update.value && !background) success('Cowboy is up to date', `Version ${current}`);
  } catch (e) {
    console.error('Update check failed:', e);
    if (!background) error("Couldn't check for updates", 'Try again later.');
  } finally {
    checking.value = false;
  }
}

/** On success the app restarts, so this only returns after a failure. */
async function installUpdate(): Promise<void> {
  if (installing.value) return;
  installing.value = true;
  progress.value = 0;
  dialogError.value = null;
  try {
    const onProgress = new Channel<number>((percent) => { progress.value = percent; });
    await invoke('install_update', { onProgress });
  } catch (e) {
    console.error('Update failed:', e);
    dialogError.value = 'Could not install the update. Try again, or use Homebrew or the download page.';
    dialogOpen.value = true;
  } finally {
    installing.value = false;
  }
}

async function openReleasePage(): Promise<void> {
  try {
    await invoke('open_release_page');
  } catch (e) {
    console.error('Could not open the download page:', e);
    dialogError.value = 'Could not open the browser.';
  }
}

export function useUpdateCheck() {
  loadCurrentVersion().catch(() => { /* shown as … until the backend answers a check */ });
  return {
    currentVersion, update, checking, installing, progress, dialogOpen, dialogError,
    checkForUpdates, installUpdate, openReleasePage,
  };
}
