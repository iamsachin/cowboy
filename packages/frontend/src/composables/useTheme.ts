import { computed, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { emit, listen } from '@tauri-apps/api/event';

export type ThemePreference = 'system' | 'light' | 'dark';

const STORAGE_KEY = 'theme-preference';

function readStored(): ThemePreference {
  const stored = localStorage.getItem(STORAGE_KEY);
  return stored === 'light' || stored === 'dark' ? stored : 'system';
}

const systemDark = window.matchMedia('(prefers-color-scheme: dark)');
const systemIsDark = ref(systemDark.matches);
systemDark.addEventListener('change', (e) => { systemIsDark.value = e.matches; });

const preference = ref<ThemePreference>(readStored());
const isDark = computed(() => (preference.value === 'system' ? systemIsDark.value : preference.value === 'dark'));

// sync: charts read the CSS variables as soon as isDark changes
watch(isDark, (dark) => {
  document.documentElement.setAttribute('data-theme', dark ? 'forest' : 'emerald');
}, { immediate: true, flush: 'sync' });

// The main window and the menu bar panel follow each other
if (isTauri()) {
  listen<ThemePreference>('theme-changed', (e) => { preference.value = e.payload; }).catch(() => {});
}

function setTheme(next: ThemePreference): void {
  preference.value = next;
  localStorage.setItem(STORAGE_KEY, next);
  if (isTauri()) emit('theme-changed', next).catch(() => {});
}

export function useTheme() {
  return { isDark, preference, setTheme };
}
