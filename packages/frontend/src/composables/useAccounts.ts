import { computed, ref } from 'vue';
import { API_BASE } from '../utils/api-base';
import { useWebSocket } from './useWebSocket';

/** A Claude account from the logs, or "all": the view that combines them. */
export interface AccountView {
  id: string;
  name: string;
  folder: string | null;
  opensFirst: boolean;
  hidden: boolean;
}

const COMBINED = 'all';
/** Dark enough for the white letter on them. After these, accounts are grey. */
const COLORS = ['#2a6fbd', '#b84a14', '#00755f', '#6f50c4'];

const list = ref<AccountView[]>([]);
/** Not kept: the app opens with the view chosen in Settings. */
const chosen = ref<string | null>(null);

const accounts = computed(() => list.value.filter((v) => v.id !== COMBINED));
/** What can be switched between: accounts that aren't hidden, and all of them combined. */
const views = computed(() => {
  const shown = accounts.value.filter((a) => !a.hidden);
  const combined = list.value.filter((v) => v.id === COMBINED && !v.hidden && shown.length > 1);
  return [...combined, ...shown];
});
const current = computed<AccountView | undefined>(() =>
  views.value.find((v) => v.id === chosen.value) ?? views.value.find((v) => v.opensFirst) ?? views.value[0]);
const isCombined = computed(() => current.value?.id === COMBINED);
/** The account the pages are about; null for all of them, also when there is just one. */
export const accountId = computed(() => (accounts.value.length > 1 && current.value && !isCombined.value ? current.value.id : null));

/** Limits a request to the account that is shown, unless it names one itself. */
export function withAccount(url: string): string {
  if (!accountId.value || !/^\/api\/(analytics|limits)/.test(url) || /[?&]account=/.test(url)) return url;
  return `${url}${url.includes('?') ? '&' : '?'}account=${encodeURIComponent(accountId.value)}`;
}

export function accountColor(id: string): string {
  return COLORS[accounts.value.findIndex((a) => a.id === id)] ?? '#6b7280';
}

async function load(): Promise<void> {
  try {
    const res = await fetch(`${API_BASE}/api/accounts`);
    if (res.ok) list.value = await res.json();
  } catch { /* the next live update tries again */ }
}

/** Reads the accounts, and again when they change. Once per window, before the first page. */
export function startAccounts(): Promise<void> {
  useWebSocket().on('system:full-refresh', load);
  return load();
}

/** Throws when it can't be saved. */
async function change(id: string, body: Partial<Pick<AccountView, 'name' | 'opensFirst' | 'hidden'>>): Promise<void> {
  const res = await fetch(`${API_BASE}/api/accounts/${encodeURIComponent(id)}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!res.ok) throw new Error(`Request failed: ${res.status}`);
  list.value = await res.json();
}

export function useAccounts() {
  return {
    list,
    accounts,
    views,
    current,
    isCombined,
    change,
    show(id: string) {
      chosen.value = id;
    },
    showNext() {
      const i = views.value.findIndex((v) => v.id === current.value?.id);
      if (views.value.length > 1) chosen.value = views.value[(i + 1) % views.value.length].id;
    },
  };
}
