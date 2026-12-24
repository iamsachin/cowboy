import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { API_BASE } from '../utils/api-base';
import { useToast } from './useToast';

// Module-level singleton state: the app menu and the Settings page share it
const currentVersion = ref<string | null>(null);
const updateVersion = ref<string | null>(null);
const checking = ref(false);
const installing = ref(false);

async function loadCurrentVersion(): Promise<string> {
  if (!currentVersion.value) {
    const res = await fetch(`${API_BASE}/api/health`);
    if (!res.ok) throw new Error(`Health check failed: ${res.status}`);
    currentVersion.value = (await res.json()).version as string;
  }
  return currentVersion.value;
}

async function checkForUpdates(): Promise<void> {
  if (checking.value) return;
  const { success, error } = useToast();
  checking.value = true;
  try {
    const current = await loadCurrentVersion();
    updateVersion.value = await invoke<string | null>('check_update');
    if (!updateVersion.value) success(`Cowboy ${current} is up to date`);
  } catch (e) {
    console.error('Update check failed:', e);
    error('Could not check for updates. Try again later.');
  } finally {
    checking.value = false;
  }
}

/** On success the app restarts, so this only returns after a failure. */
async function installUpdate(): Promise<void> {
  if (installing.value) return;
  installing.value = true;
  try {
    await invoke('install_update');
  } catch (e) {
    console.error('Update failed:', e);
    useToast().error('Could not install the update. Try again, or use the download page.');
  } finally {
    installing.value = false;
  }
}

async function openReleasePage(): Promise<void> {
  try {
    await invoke('open_release_page');
  } catch (e) {
    console.error('Could not open the download page:', e);
    useToast().error('Could not open the browser');
  }
}

export function useUpdateCheck() {
  loadCurrentVersion().catch(() => { /* shown as … until the backend answers a check */ });
  return { currentVersion, updateVersion, checking, installing, checkForUpdates, installUpdate, openReleasePage };
}
