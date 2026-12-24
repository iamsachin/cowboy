<template>
  <div class="px-4 pt-2 pb-4 max-w-3xl mx-auto space-y-4">
    <h1 class="text-2xl font-bold">Settings</h1>

    <LoadError v-if="error" what="settings" @retry="reload" />
    <div v-else-if="!settings" class="flex justify-center py-12">
      <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
    </div>

    <template v-else>
      <section class="card bg-base-200">
        <div class="card-body flex-row items-center justify-between">
          <h2 class="card-title">Appearance</h2>
          <ThemeToggle labels />
        </div>
      </section>

      <!-- Where the logs are -->
      <section class="card bg-base-200">
        <form class="card-body" @submit.prevent="save">
          <h2 class="card-title">Claude Code logs</h2>
          <label class="flex items-center gap-3">
            <input v-model="form.claudeCodeEnabled" type="checkbox" class="toggle toggle-primary" />
            <span>Read Claude Code's logs</span>
          </label>
          <div class="flex flex-wrap items-center gap-2">
            <input
              v-model="form.claudeCodePath"
              type="text"
              class="input flex-1 min-w-60"
              :class="{ 'input-error': pathProblem }"
              aria-label="Log folder"
              aria-describedby="path-status"
              :aria-invalid="pathProblem"
              spellcheck="false"
              :disabled="!form.claudeCodeEnabled"
              @input="pathCheck = null"
              @blur="checkPath"
            />
            <button v-if="isTauri()" type="button" class="btn" :disabled="!form.claudeCodeEnabled" @click="chooseFolder">Choose folder…</button>
          </div>
          <p id="path-status" class="text-sm min-h-6" role="status">
            <template v-if="!form.claudeCodeEnabled"></template>
            <span v-else-if="pathProblem" class="text-error">
              {{ form.claudeCodePath.trim() ? "This folder doesn't exist." : 'Choose the folder with the logs.' }}
              <template v-if="suggestDefault">
                Did you mean <button type="button" class="link" @click="useDefault">{{ DEFAULT_PATH }}</button>?
              </template>
            </span>
            <span v-else-if="pathCheck" class="text-base-content/70">
              {{ pathCheck.fileCount === 0 ? 'No logs found in this folder' : `${pathCheck.fileCount.toLocaleString('en-US')} log file${pathCheck.fileCount === 1 ? '' : 's'} found` }}
            </span>
          </p>
          <div class="card-actions justify-end">
            <button class="btn btn-primary" :disabled="saving || !changed || pathProblem">
              <span v-if="saving" class="loading loading-spinner loading-xs"></span>
              Save
            </button>
          </div>
        </form>
      </section>

      <section class="card bg-base-200">
        <div class="card-body">
          <div class="flex items-center justify-between gap-4">
            <h2 class="card-title">Your data</h2>
            <button class="btn btn-sm" :disabled="ingestion?.running" @click="readAgain">
              <RotateCcw class="w-4 h-4" aria-hidden="true" />
              Read logs again
            </button>
          </div>
          <p v-if="dbStats">
            {{ n(dbStats.total.conversations) }} conversations, {{ n(dbStats.total.messages) }} messages and {{ n(dbStats.total.toolCalls) }} tool calls
          </p>
          <div v-if="ingestion?.running" class="space-y-1 text-sm" role="status">
            <p>
              Reading logs<template v-if="ingestion.progress">: {{ n(ingestion.progress.files_processed) }} of {{ n(ingestion.progress.total_files) }} files</template>
            </p>
            <progress
              class="progress progress-primary w-full"
              aria-label="Logs read"
              :value="ingestion.progress?.files_processed"
              :max="ingestion.progress?.total_files || 1"
            ></progress>
          </div>
          <p v-else-if="ingestion?.error" class="text-sm text-error" role="alert">Couldn't read the logs: {{ ingestion.error }}</p>
          <p v-else-if="lastRead" class="text-sm text-base-content/70">Last read {{ lastRead }}</p>

          <!-- Only with more than one agent; otherwise it repeats the line above -->
          <ul v-if="agents.length > 1" class="mt-2 space-y-1 text-sm">
            <li v-for="[agent, count] in agents" :key="agent" class="flex items-center justify-between gap-3">
              <span>{{ AGENT_LABELS[agent] ?? agent }}: {{ n(count) }} conversations</span>
              <button class="btn btn-ghost btn-xs text-error" @click="deleteDialog?.open(count, agent)">Delete…</button>
            </li>
          </ul>
        </div>
      </section>

      <section v-if="hidden.length > 0" class="card bg-base-200">
        <div class="card-body">
          <h2 class="card-title">Hidden projects</h2>
          <p class="text-sm text-base-content/70">Left out of lists. Totals still count them.</p>
          <HiddenProjects :hidden="hidden" @show="setHidden($event, false)" />
        </div>
      </section>

      <section class="card bg-base-200 border border-error">
        <div class="card-body flex-row flex-wrap items-center justify-between gap-4">
          <div class="flex-1 min-w-60">
            <h2 class="card-title">Delete all data</h2>
            <p class="text-sm text-base-content/70">Conversations whose logs Claude Code has already removed can't be brought back.</p>
          </div>
          <button class="btn btn-sm btn-error btn-outline" :disabled="!dbStats || deleting" @click="deleteDialog?.open(dbStats!.total.conversations)">
            <Trash2 class="w-4 h-4" aria-hidden="true" />
            Delete all data…
          </button>
        </div>
      </section>
      <DeleteDataDialog ref="deleteDialog" @confirm="deleteData" />

      <section class="card bg-base-200">
        <div class="card-body flex-row items-center justify-between">
          <h2 class="card-title">About</h2>
          <div class="flex items-center gap-4 text-sm">
            <span>Cowboy {{ currentVersion ?? '…' }}</span>
            <button class="btn btn-sm" :disabled="checking" @click="checkForUpdates()">
              <span v-if="checking" class="loading loading-spinner loading-xs"></span>
              <RefreshCw v-else class="w-4 h-4" aria-hidden="true" />
              Check for updates
            </button>
          </div>
        </div>
      </section>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { RefreshCw, RotateCcw, Trash2 } from 'lucide-vue-next';
import DeleteDataDialog from '../components/DeleteDataDialog.vue';
import HiddenProjects from '../components/HiddenProjects.vue';
import LoadError from '../components/LoadError.vue';
import ThemeToggle from '../components/ThemeToggle.vue';
import { useHiddenProjects } from '../composables/useHiddenProjects';
import { useSettings, type PathValidationResult } from '../composables/useSettings';
import { useToast } from '../composables/useToast';
import { useUpdateCheck } from '../composables/useUpdateCheck';
import { AGENT_LABELS } from '../utils/agent-constants';
import { formatDay, localDay } from '../utils/dates';

const {
  settings, error, reload, dbStats, ingestion,
  saveAgentSettings, validatePath, clearDatabase, readLogsAgain,
} = useSettings();
const { hidden, setHidden } = useHiddenProjects();
const { currentVersion, checking, checkForUpdates } = useUpdateCheck();
const toast = useToast();

const n = (value: number) => value.toLocaleString('en-US');
const agents = computed(() => Object.entries(dbStats.value?.byAgent ?? {}));

const lastRead = computed(() => {
  const at = ingestion.value?.last_run?.completed_at;
  if (!at) return null;
  const date = new Date(at);
  const day = localDay(date) === localDay(new Date()) ? 'today' : `on ${formatDay(at)}`;
  return `${day} at ${date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`;
});

// ── Log folder ─────────────────────────────────────────────────────

const DEFAULT_PATH = '~/.claude/projects';
const form = ref({ claudeCodePath: '', claudeCodeEnabled: true });
const pathCheck = ref<PathValidationResult | null>(null);
const suggestDefault = ref(false);
const saving = ref(false);

const pathProblem = computed(() => form.value.claudeCodeEnabled && pathCheck.value?.valid === false);
const changed = computed(() =>
  form.value.claudeCodePath !== settings.value?.claudeCodePath || form.value.claudeCodeEnabled !== settings.value?.claudeCodeEnabled);

// Live updates reload the settings too; they must not undo what is being typed
watch(settings, (now, before) => {
  if (!now) return;
  const untouched = !before
    || (form.value.claudeCodePath === before.claudeCodePath && form.value.claudeCodeEnabled === before.claudeCodeEnabled);
  if (!untouched) return;
  form.value = { claudeCodePath: now.claudeCodePath, claudeCodeEnabled: now.claudeCodeEnabled };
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

async function save() {
  if (form.value.claudeCodeEnabled) await checkPath(); // Enter saves without leaving the field first
  if (pathProblem.value) return;
  saving.value = true;
  try {
    const next = { claudeCodePath: form.value.claudeCodePath.trim(), claudeCodeEnabled: form.value.claudeCodeEnabled };
    await saveAgentSettings(next);
    form.value = next;
    toast.success('Settings saved');
  } catch {
    toast.error("Couldn't save the settings", { label: 'Try again', run: save });
  } finally {
    saving.value = false;
  }
}

// ── Data ───────────────────────────────────────────────────────────

async function readAgain() {
  try {
    await readLogsAgain();
  } catch {
    toast.error("Couldn't start reading the logs", { label: 'Try again', run: readAgain });
  }
}

const deleteDialog = ref<InstanceType<typeof DeleteDataDialog> | null>(null);
const deleting = ref(false);

async function deleteData(agent?: string) {
  deleting.value = true;
  try {
    await clearDatabase(agent);
    toast.success(agent ? `${AGENT_LABELS[agent] ?? agent} data deleted` : 'All data deleted');
  } catch {
    toast.error("Couldn't delete the data"); // no "Try again": deleting needs the dialog
  } finally {
    deleting.value = false;
  }
}
</script>
