import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { API_BASE } from '../utils/api-base';
import { useToast } from './useToast';

const LATEST_RELEASE = 'https://api.github.com/repos/iamsachin/cowboy/releases/latest';
export const BREW_COMMAND = 'brew update && brew upgrade --cask cowboy';

// Module-level singleton state: the app menu and the Settings page share it
const currentVersion = ref<string | null>(null);
const updateVersion = ref<string | null>(null);
const checking = ref(false);

/** Compares X.Y.Z versions (scripts/release.sh allows no other form). */
export function isNewer(candidate: string, current: string): boolean {
  const a = candidate.split('.').map(Number);
  const b = current.split('.').map(Number);
  const i = a.findIndex((n, k) => n !== b[k]);
  return i >= 0 && a[i] > b[i];
}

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
    const res = await fetch(LATEST_RELEASE);
    if (!res.ok) throw new Error(`GitHub returned ${res.status}`);
    const latest = ((await res.json()).tag_name as string).replace(/^v/, '');
    updateVersion.value = isNewer(latest, current) ? latest : null;
    if (!updateVersion.value) success(`Cowboy ${current} is up to date`);
  } catch (e) {
    console.error('Update check failed:', e);
    error('Could not check for updates. Try again later.');
  } finally {
    checking.value = false;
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
  return { currentVersion, updateVersion, checking, checkForUpdates, openReleasePage };
}
