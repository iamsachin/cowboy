<template>
  <!-- As high as the window: the list and the content scroll on their own -->
  <div class="h-full flex flex-col gap-4 px-4 pt-2 pb-4">
    <h1 class="text-2xl font-bold" data-tauri-drag-region>Settings</h1>

    <LoadError v-if="error" what="settings" @retry="reload" />
    <div v-else-if="!settings" class="flex justify-center py-12">
      <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
    </div>

    <div v-else class="flex-1 min-h-0 flex gap-4">
      <nav class="w-52 shrink-0 self-start max-h-full overflow-y-auto bg-base-200 rounded-box p-2" aria-label="Settings sections">
        <ul class="menu menu-sm w-full p-0">
          <li v-for="s in sections" :key="s">
            <button :class="{ 'menu-active': s === section }" :aria-current="s === section ? 'true' : undefined" @click="chosen = s">{{ s }}</button>
          </li>
        </ul>
      </nav>

      <section :key="section" tabindex="0" class="flex-1 min-w-0 self-start max-h-full overflow-y-auto *:shrink-0 card bg-base-200 px-5 py-2 divide-y divide-base-content/10" :aria-label="section">
        <template v-if="section === 'General'">
          <SettingRow title="Appearance"><ThemeToggle /></SettingRow>
          <SettingRow title="5-hour limit in the menu bar" :description="limitMissing ? 'Shows once a Claude Code status line script saves your limits.' : 'How much of it is used, next to the star'">
            <div class="join" role="group" aria-label="5-hour limit in the menu bar">
              <button
                v-for="[value, label] in LIMIT_STYLES"
                :key="value"
                class="join-item btn btn-xs"
                :class="settings.menuBarLimit === value ? 'btn-primary' : 'btn-ghost'"
                :aria-pressed="settings.menuBarLimit === value"
                @click="setLimitStyle(value)"
              >{{ label }}</button>
            </div>
          </SettingRow>
          <SettingRow title="Version" :description="`Cowboy ${currentVersion ?? '…'}`">
            <button class="btn btn-sm btn-ghost" @click="chosen = WHATS_NEW">What's new</button>
            <button class="btn btn-sm" :disabled="checking" @click="checkForUpdates()">
              <span v-if="checking" class="loading loading-spinner loading-xs"></span>
              <RefreshCw v-else class="w-4 h-4" aria-hidden="true" />
              Check for updates
            </button>
          </SettingRow>
        </template>

        <AccountSettings v-else-if="section === 'Accounts'" />

        <template v-else-if="section === 'Claude Code logs'">
          <form class="divide-y divide-base-content/10" @submit.prevent="save">
            <SettingRow title="Read Claude Code's logs">
              <input v-model="form.claudeCodeEnabled" type="checkbox" class="toggle toggle-primary" aria-label="Read Claude Code's logs" />
            </SettingRow>
            <SettingRow title="Log folder">
              <template #description>
                <p id="path-status" class="min-h-4" role="status">
                  <template v-if="!form.claudeCodeEnabled"></template>
                  <span v-else-if="pathProblem" class="text-error">
                    {{ form.claudeCodePath.trim() ? "This folder doesn't exist." : 'Choose the folder with the logs.' }}
                    <template v-if="suggestDefault">
                      Did you mean <button type="button" class="link" @click="useDefault">{{ DEFAULT_PATH }}</button>?
                    </template>
                  </span>
                  <template v-else-if="pathCheck">
                    {{ pathCheck.fileCount === 0 ? 'No logs found in this folder' : `${n(pathCheck.fileCount)} log file${pathCheck.fileCount === 1 ? '' : 's'} found` }}
                  </template>
                </p>
              </template>
              <div class="flex items-center gap-2 grow-[2] basis-72">
                <input
                  v-model="form.claudeCodePath"
                  type="text"
                  class="input input-sm flex-1 min-w-0"
                  :class="{ 'input-error': pathProblem }"
                  aria-label="Log folder"
                  aria-describedby="path-status"
                  :aria-invalid="pathProblem"
                  spellcheck="false"
                  :disabled="!form.claudeCodeEnabled"
                  @input="pathCheck = null"
                  @blur="checkPath"
                />
                <button v-if="isTauri()" type="button" class="btn btn-sm" :disabled="!form.claudeCodeEnabled" @click="chooseFolder">Choose folder…</button>
              </div>
            </SettingRow>
            <SettingRow title="More log folders">
              <template #description>
                <p id="add-status" role="status">
                  <span v-if="addProblem" class="text-error">{{ addProblem }}</span>
                  <template v-else>For a Claude account with a folder of its own (CLAUDE_CONFIG_DIR)</template>
                </p>
              </template>
              <div class="grow-[2] basis-72 space-y-2">
                <div v-for="folder in form.moreLogFolders" :key="folder" class="flex items-center gap-2 text-sm">
                  <span class="flex-1 min-w-0 break-all">{{ folder }}</span>
                  <button type="button" class="btn btn-xs" :aria-label="`Stop reading ${folder}`" @click="form.moreLogFolders = form.moreLogFolders.filter((f) => f !== folder)">Remove</button>
                </div>
                <div class="flex items-center gap-2">
                  <input
                    v-model="newFolder"
                    type="text"
                    class="input input-sm flex-1 min-w-0"
                    placeholder="~/.claude-work"
                    aria-label="Folder to add"
                    aria-describedby="add-status"
                    :aria-invalid="!!addProblem"
                    spellcheck="false"
                    :disabled="!form.claudeCodeEnabled"
                    @input="addProblem = ''"
                    @keydown.enter.prevent="addFolder"
                  />
                  <button type="button" class="btn btn-sm" :disabled="!form.claudeCodeEnabled || !newFolder.trim()" @click="addFolder">Add</button>
                </div>
              </div>
            </SettingRow>
            <div v-if="changed" class="flex justify-end py-3">
              <button class="btn btn-sm btn-primary" :disabled="saving || pathProblem">
                <span v-if="saving" class="loading loading-spinner loading-xs"></span>
                Save
              </button>
            </div>
          </form>
          <SettingRow title="Last read">
            <template #description>
              <span v-if="ingestion?.running" role="status">
                Reading logs<template v-if="ingestion.progress">: {{ n(ingestion.progress.files_processed) }} of {{ n(ingestion.progress.total_files) }} files</template>
              </span>
              <span v-else-if="ingestion?.error" class="text-error" role="alert">Couldn't read the logs: {{ ingestion.error }}</span>
              <template v-else>{{ lastRead ?? 'Not yet' }}</template>
            </template>
            <button class="btn btn-sm" :disabled="ingestion?.running" @click="readAgain">
              <RotateCcw class="w-4 h-4" aria-hidden="true" />
              Read logs again
            </button>
            <progress
              v-if="ingestion?.running"
              class="progress progress-primary w-full"
              aria-label="Logs read"
              :value="ingestion.progress?.files_processed"
              :max="ingestion.progress?.total_files || 1"
            ></progress>
          </SettingRow>
        </template>

        <template v-else-if="section === 'Your data'">
          <SettingRow
            title="Stored on this Mac"
            :description="dbStats ? `${n(dbStats.total.conversations)} conversations, ${n(dbStats.total.messages)} messages and ${n(dbStats.total.toolCalls)} tool calls` : ''"
          />
          <!-- Only with more than one agent; otherwise it repeats the line above -->
          <template v-if="agents.length > 1">
            <SettingRow v-for="[agent, count] in agents" :key="agent" :title="AGENT_LABELS[agent] ?? agent" :description="`${n(count)} conversations`">
              <button class="btn btn-sm btn-ghost text-error" :aria-label="`Delete ${AGENT_LABELS[agent] ?? agent} data…`" @click="deleteDialog?.open(count, agent)">Delete…</button>
            </SettingRow>
          </template>
          <SettingRow title="Delete all data" description="Conversations whose logs Claude Code has already removed can't be brought back.">
            <button class="btn btn-sm btn-error btn-outline" :disabled="!dbStats || deleting" @click="deleteDialog?.open(dbStats!.total.conversations)">
              <Trash2 class="w-4 h-4" aria-hidden="true" />
              Delete all data…
            </button>
          </SettingRow>
        </template>

        <WhatsNew v-else-if="section === WHATS_NEW" />

        <div v-else class="py-3 space-y-3">
          <p class="text-xs text-base-content/70">Left out of lists. Totals still count them.</p>
          <HiddenProjects :hidden="hidden" @show="setHidden($event, false)" />
        </div>
      </section>
      <DeleteDataDialog ref="deleteDialog" @confirm="deleteData" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import { isTauri } from '@tauri-apps/api/core';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { RefreshCw, RotateCcw, Trash2 } from '@lucide/vue';
import AccountSettings from '../components/AccountSettings.vue';
import DeleteDataDialog from '../components/DeleteDataDialog.vue';
import HiddenProjects from '../components/HiddenProjects.vue';
import LoadError from '../components/LoadError.vue';
import SettingRow from '../components/SettingRow.vue';
import ThemeToggle from '../components/ThemeToggle.vue';
import WhatsNew from '../components/WhatsNew.vue';
import { useAccounts } from '../composables/useAccounts';
import { useHiddenProjects } from '../composables/useHiddenProjects';
import { useLimits } from '../composables/useLimits';
import { useSettings, type LimitStyle, type PathValidationResult, type SettingsResponse } from '../composables/useSettings';
import { useToast } from '../composables/useToast';
import { useUpdateCheck } from '../composables/useUpdateCheck';
import { WHATS_NEW } from '../composables/useWhatsNew';
import { AGENT_LABELS } from '../utils/agent-constants';
import { formatDay, localDay } from '../utils/dates';

const {
  settings, error, reload, dbStats, ingestion,
  saveAgentSettings, saveMenuBarLimit, validatePath, clearDatabase, readLogsAgain,
} = useSettings();
const { hidden, setHidden } = useHiddenProjects();
const { currentVersion, checking, checkForUpdates } = useUpdateCheck();
const { accounts } = useAccounts();
const toast = useToast();

const route = useRoute();
const chosen = ref('General');
// The note in the sidebar links to a section
watch(() => route.query.section, (s) => { if (typeof s === 'string') chosen.value = s; }, { immediate: true });
const sections = computed(() => ['General', 'Claude Code logs', ...(accounts.value.length > 1 ? ['Accounts'] : []), 'Your data', ...(hidden.value.length > 0 ? ['Hidden projects'] : []), WHATS_NEW]);
// Showing the last hidden project again takes its section away
const section = computed(() => (sections.value.includes(chosen.value) ? chosen.value : 'General'));

const n = (value: number) => value.toLocaleString('en-US');
const agents = computed(() => Object.entries(dbStats.value?.byAgent ?? {}));

const lastRead = computed(() => {
  const at = ingestion.value?.last_run?.completed_at;
  if (!at) return null;
  const date = new Date(at);
  const day = localDay(date) === localDay(new Date()) ? 'Today' : formatDay(at);
  return `${day} at ${date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`;
});

// ── Menu bar ───────────────────────────────────────────────────────

const LIMIT_STYLES: [LimitStyle, string][] = [['percent', 'Percentage'], ['bar', 'Bar'], ['none', 'Nothing']];
const { limits, checked } = useLimits();
const limitMissing = computed(() => checked.value && limits.value.length === 0);

async function setLimitStyle(style: LimitStyle) {
  try {
    await saveMenuBarLimit(style);
  } catch {
    toast.error("Couldn't save the setting", 'The menu bar is as it was.', { label: 'Try again', run: () => setLimitStyle(style) });
  }
}

// ── Log folder ─────────────────────────────────────────────────────

const DEFAULT_PATH = '~/.claude/projects';
const form = ref({ claudeCodePath: '', claudeCodeEnabled: true, moreLogFolders: [] as string[] });
const pathCheck = ref<PathValidationResult | null>(null);
const suggestDefault = ref(false);
const saving = ref(false);

const pathProblem = computed(() => form.value.claudeCodeEnabled && pathCheck.value?.valid === false);
const isSame = (saved: SettingsResponse | null) => saved !== null
  && form.value.claudeCodePath === saved.claudeCodePath
  && form.value.claudeCodeEnabled === saved.claudeCodeEnabled
  && form.value.moreLogFolders.join('\n') === saved.moreLogFolders.join('\n');
const changed = computed(() => !isSame(settings.value));

function fillForm({ claudeCodePath, claudeCodeEnabled, moreLogFolders }: SettingsResponse) {
  form.value = { claudeCodePath, claudeCodeEnabled, moreLogFolders: [...moreLogFolders] };
}

// Live updates reload the settings too; they must not undo what is being typed
watch(settings, (now, before) => {
  if (!now) return;
  if (before && !isSame(before)) return;
  fillForm(now);
  checkPath();
});

async function checkPath() {
  const path = form.value.claudeCodePath.trim();
  suggestDefault.value = false;
  if (!path) {
    pathCheck.value = { valid: false, fileCount: 0 };
  } else {
    try {
      const result = await validatePath(path);
      if (path !== form.value.claudeCodePath.trim()) return; // changed while checking
      pathCheck.value = result;
    } catch {
      pathCheck.value = null; // the backend checks again on saving
      return;
    }
  }
  if (!pathCheck.value.valid && path !== DEFAULT_PATH) {
    suggestDefault.value = await validatePath(DEFAULT_PATH).then((r) => r.valid, () => false);
  }
}

function useDefault() {
  form.value.claudeCodePath = DEFAULT_PATH;
  checkPath();
}

async function chooseFolder() {
  const folder = await openDialog({ directory: true, defaultPath: pathCheck.value?.valid ? form.value.claudeCodePath : undefined });
  if (!folder) return;
  form.value.claudeCodePath = folder;
  checkPath();
}

const newFolder = ref('');
const addProblem = ref('');

async function addFolder() {
  const folder = newFolder.value.trim();
  if (!folder) return;
  try {
    if (!(await validatePath(folder)).valid) {
      addProblem.value = "This folder doesn't exist.";
      return;
    }
  } catch { /* the backend checks again on saving */ }
  if (!form.value.moreLogFolders.includes(folder)) form.value.moreLogFolders.push(folder);
  newFolder.value = '';
}

async function save() {
  if (form.value.claudeCodeEnabled) await checkPath(); // Enter saves without leaving the field first
  if (pathProblem.value) return;
  saving.value = true;
  try {
    const next = { ...form.value, claudeCodePath: form.value.claudeCodePath.trim() };
    await saveAgentSettings(next);
    fillForm(settings.value!); // the backend completes the paths
    toast.success('Settings saved', next.claudeCodeEnabled ? `Logs are read from ${[next.claudeCodePath, ...next.moreLogFolders].join(' and ')}` : "Claude Code's logs are no longer read.");
  } catch {
    toast.error("Couldn't save the settings", 'Your changes are still on the page.', { label: 'Try again', run: save });
  } finally {
    saving.value = false;
  }
}

// ── Data ───────────────────────────────────────────────────────────

async function readAgain() {
  try {
    await readLogsAgain();
  } catch {
    toast.error("Couldn't start reading the logs", 'Your data is as it was.', { label: 'Try again', run: readAgain });
  }
}

const deleteDialog = ref<InstanceType<typeof DeleteDataDialog> | null>(null);
const deleting = ref(false);

async function deleteData(agent?: string) {
  deleting.value = true;
  try {
    await clearDatabase(agent);
    toast.success(agent ? `${AGENT_LABELS[agent] ?? agent} data deleted` : 'All data deleted', "Claude Code's own log files were left alone.");
  } catch {
    toast.error("Couldn't delete the data", 'Nothing was deleted.'); // no "Try again": deleting needs the dialog
  } finally {
    deleting.value = false;
  }
}
</script>
