<template>
  <div class="px-4 pt-2 pb-4 max-w-3xl mx-auto space-y-8">
    <h1 class="text-2xl font-bold">Settings</h1>

    <!-- Loading state -->
    <div v-if="loading" class="flex items-center justify-center py-12">
      <Loader2 class="w-6 h-6 animate-spin opacity-60" />
    </div>

    <template v-else-if="settings">
      <!-- Agent Configuration Section -->
      <div class="card bg-base-200">
        <div class="card-body">
          <h2 class="card-title">
            <Bot class="w-5 h-5" />
            Agent Configuration
          </h2>
          <div class="divider mt-0"></div>

          <!-- Claude Code -->
          <div class="space-y-2">
            <div class="flex items-center gap-3">
              <input
                type="checkbox"
                class="toggle toggle-primary"
                v-model="form.claudeCodeEnabled"
              />
              <span class="font-medium">Claude Code</span>
            </div>
            <div class="form-control">
              <input
                type="text"
                class="input input-bordered w-full"
                placeholder="Log directory path"
                v-model="form.claudeCodePath"
                :disabled="!form.claudeCodeEnabled"
              />
              <label class="label" v-if="pathValidation['claude-code']">
                <span
                  class="label-text-alt"
                  :class="pathValidation['claude-code'].valid ? 'text-success' : 'text-error'"
                >
                  {{ pathValidation['claude-code'].message }}
                </span>
              </label>
            </div>
          </div>

          <div class="card-actions justify-end mt-4">
            <button
              class="btn btn-primary"
              :disabled="saving"
              @click="handleSaveAgent"
            >
              <Loader2 v-if="saving" class="w-4 h-4 animate-spin" />
              Save Agent Settings
            </button>
          </div>
        </div>
      </div>

      <!-- Data Management Section -->
      <div class="card bg-base-200">
        <div class="card-body">
          <h2 class="card-title">
            <Database class="w-5 h-5" />
            Data Management
          </h2>
          <div class="divider mt-0"></div>

          <!-- Stats summary -->
          <div v-if="dbStats" class="grid grid-cols-2 md:grid-cols-5 gap-3 text-sm">
            <div class="stat bg-base-300 rounded-lg p-3">
              <div class="stat-title text-xs">Conversations</div>
              <div class="stat-value text-lg">{{ dbStats.total.conversations }}</div>
            </div>
            <div class="stat bg-base-300 rounded-lg p-3">
              <div class="stat-title text-xs">Messages</div>
              <div class="stat-value text-lg">{{ dbStats.total.messages }}</div>
            </div>
            <div class="stat bg-base-300 rounded-lg p-3">
              <div class="stat-title text-xs">Tool Calls</div>
              <div class="stat-value text-lg">{{ dbStats.total.toolCalls }}</div>
            </div>
            <div class="stat bg-base-300 rounded-lg p-3">
              <div class="stat-title text-xs">Token Usage Records</div>
              <div class="stat-value text-lg">{{ dbStats.total.tokenUsage }}</div>
            </div>
          </div>

          <div v-if="dbStats && Object.keys(dbStats.byAgent).length > 0" class="flex flex-wrap gap-3 text-sm opacity-70 mt-1">
            <span v-for="(count, agent) in dbStats.byAgent" :key="agent">
              {{ agent === 'claude-code' ? 'Claude Code' : agent }}: {{ count }} conversations
            </span>
          </div>

          <!-- Danger Zone -->
          <div class="border border-error rounded-lg p-4 mt-4 space-y-3">
            <h3 class="text-sm font-semibold text-error">Danger Zone</h3>
            <p class="text-xs text-base-content/60">
              Claude Code deletes its own logs after a while. Clearing also removes conversations whose logs are gone, and they can't be read again.
            </p>

            <div class="flex flex-wrap gap-2">
              <!-- Clear All Data with countdown -->
              <button
                class="btn btn-sm"
                :class="countdownAction === 'clear-all'
                  ? (countdownReady ? 'btn-error' : 'btn-error')
                  : 'btn-error btn-outline'"
                :disabled="clearing || (countdownAction === 'clear-all' && !countdownReady)"
                @click="handleCountdownAction('clear-all', () => handleClearAll())"
              >
                <span v-if="clearing && countdownAction === 'clear-all'" class="loading loading-spinner loading-xs"></span>
                <Trash2 v-else class="w-4 h-4" />
                <template v-if="countdownAction === 'clear-all' && !countdownReady">
                  Confirm ({{ countdownRemaining }}...)
                </template>
                <template v-else-if="countdownAction === 'clear-all' && countdownReady">
                  Confirm Clear
                </template>
                <template v-else>
                  Clear All Data
                </template>
              </button>

              <!-- Refresh All Data with modal -->
              <button
                class="btn btn-sm btn-warning btn-outline"
                :disabled="clearing || ingestionStatus?.running"
                @click="openRefreshModal()"
              >
                <span v-if="clearing && refreshingAll" class="loading loading-spinner loading-xs"></span>
                <RotateCcw v-else class="w-4 h-4" />
                Refresh All Data
              </button>
            </div>
          </div>

          <!-- Per-Agent Actions -->
          <div v-if="dbStats && Object.keys(dbStats.byAgent).length > 0" class="mt-4 space-y-2">
            <h3 class="text-sm font-semibold">Per-Agent Actions</h3>
            <div
              v-for="(count, agent) in dbStats.byAgent"
              :key="agent"
              class="flex items-center justify-between bg-base-300 rounded-lg px-4 py-2"
            >
              <span class="text-sm">
                {{ agent === 'claude-code' ? 'Claude Code' : agent }}
                <span class="opacity-60">-- {{ count }} conversations</span>
              </span>
              <div class="flex gap-1">
                <button
                  class="btn btn-ghost btn-xs"
                  :disabled="clearing || ingestionStatus?.running"
                  @click="handleRefreshAgent(agent as string)"
                >
                  <RotateCcw class="w-3 h-3" />
                  Refresh
                </button>
                <!-- Per-agent clear with countdown -->
                <button
                  class="btn btn-ghost btn-xs text-error"
                  :class="countdownAction === `clear-${agent}` ? 'btn-active' : ''"
                  :disabled="clearing || (countdownAction === `clear-${agent}` && !countdownReady)"
                  @click="handleCountdownAction(`clear-${agent}`, () => handleClearAgent(agent as string))"
                >
                  <Trash2 class="w-3 h-3" />
                  <template v-if="countdownAction === `clear-${agent}` && !countdownReady">
                    Confirm ({{ countdownRemaining }}...)
                  </template>
                  <template v-else-if="countdownAction === `clear-${agent}` && countdownReady">
                    Confirm Clear
                  </template>
                  <template v-else>
                    Clear
                  </template>
                </button>
              </div>
            </div>
          </div>

          <!-- Ingestion Progress -->
          <div v-if="ingestionStatus?.running" class="mt-4 space-y-2">
            <div class="flex items-center justify-between text-sm">
              <span class="flex items-center gap-2">
                <span class="loading loading-spinner loading-xs"></span>
                Refreshing data...
              </span>
              <span v-if="ingestionStatus.progress" class="opacity-60">
                {{ ingestionStatus.progress.files_processed }} / {{ ingestionStatus.progress.total_files }} files
              </span>
            </div>
            <progress
              class="progress progress-warning w-full"
              :value="ingestionStatus.progress?.files_processed ?? 0"
              :max="ingestionStatus.progress?.total_files || 100"
            ></progress>
          </div>

          <!-- Ingestion Error -->
          <div v-if="ingestionStatus?.error && !ingestionStatus?.running" class="alert alert-error mt-4 text-sm">
            <svg xmlns="http://www.w3.org/2000/svg" class="stroke-current shrink-0 h-5 w-5" fill="none" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10 14l2-2m0 0l2-2m-2 2l-2-2m2 2l2 2m7-2a9 9 0 11-18 0 9 9 0 0118 0z" /></svg>
            <span>Ingestion failed: {{ ingestionStatus.error }}</span>
          </div>

          <!-- Ingestion Complete -->
          <div v-if="ingestionStatus?.last_run && !ingestionStatus?.running && !ingestionStatus?.error" class="alert alert-success mt-4 text-sm">
            <svg xmlns="http://www.w3.org/2000/svg" class="stroke-current shrink-0 h-5 w-5" fill="none" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z" /></svg>
            <span>Data refreshed successfully ({{ ingestionStatus.last_run.stats.conversations_found }} conversations, {{ ingestionStatus.last_run.stats.files_scanned }} files in {{ Math.round(ingestionStatus.last_run.stats.duration) }}ms)</span>
          </div>
        </div>
      </div>

      <!-- Refresh All Confirmation Modal -->
      <dialog ref="refreshModal" class="modal modal-bottom sm:modal-middle">
        <div class="modal-box">
          <h3 class="font-bold text-lg">Refresh All Data</h3>
          <p class="py-4">Are you sure you want to refresh all data? This will re-ingest all log files.</p>
          <div class="modal-action">
            <button class="btn" @click="closeRefreshModal">Cancel</button>
            <button class="btn btn-warning" @click="confirmRefreshAll">Confirm</button>
          </div>
        </div>
        <form method="dialog" class="modal-backdrop">
          <button>close</button>
        </form>
      </dialog>

      <!-- About Section -->
      <div class="card bg-base-200">
        <div class="card-body">
          <h2 class="card-title">
            <Info class="w-5 h-5" />
            About
          </h2>
          <div class="divider mt-0"></div>

          <div class="flex items-center justify-between gap-4 text-sm">
            <span>Cowboy {{ currentVersion ?? '…' }}</span>
            <button class="btn btn-sm" :disabled="checking" @click="checkForUpdates">
              <Loader2 v-if="checking" class="w-4 h-4 animate-spin" />
              <RefreshCw v-else class="w-4 h-4" />
              Check for updates
            </button>
          </div>

          <div v-if="updateVersion" role="status" class="bg-base-300 rounded-lg p-4 space-y-3 text-sm">
            <p class="font-medium">Cowboy {{ updateVersion }} is available.</p>
            <p>If you installed with Homebrew, run this in a terminal, then reopen Cowboy:</p>
            <div class="flex items-center gap-2">
              <code class="bg-base-100 rounded px-2 py-1 select-all break-all">{{ BREW_COMMAND }}</code>
              <button class="btn btn-ghost btn-xs btn-square" aria-label="Copy command" @click="copyBrewCommand">
                <Copy class="w-3.5 h-3.5" />
              </button>
            </div>
            <button class="btn btn-sm btn-primary" @click="openReleasePage">Open download page</button>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { ref, watch, onBeforeUnmount } from 'vue';
import { useSettings } from '../composables/useSettings';
import { useToast } from '../composables/useToast';
import { useUpdateCheck, BREW_COMMAND } from '../composables/useUpdateCheck';
import {
  Bot,
  RefreshCw,
  Loader2,
  Database,
  Trash2,
  RotateCcw,
  Copy,
  Info,
} from 'lucide-vue-next';

const {
  settings,
  loading,
  saving,
  pathValidation,
  dbStats,
  clearing,
  ingestionStatus,
  saveAgentSettings,
  validatePath,
  clearDatabase,
  refreshDatabase,
  stopPollingIngestionStatus,
} = useSettings();

const { success: toastSuccess, error: toastError } = useToast();
const { currentVersion, updateVersion, checking, checkForUpdates, openReleasePage } = useUpdateCheck();

async function copyBrewCommand() {
  try {
    await navigator.clipboard.writeText(BREW_COMMAND);
    toastSuccess('Copied');
  } catch {
    toastError('Could not copy. Select the command instead.');
  }
}

// Countdown confirmation state
const countdownAction = ref<string | null>(null);
const countdownRemaining = ref(0);
const countdownReady = ref(false);
let countdownInterval: ReturnType<typeof setInterval> | null = null;
let countdownResetTimeout: ReturnType<typeof setTimeout> | null = null;

function clearCountdownTimers() {
  if (countdownInterval) { clearInterval(countdownInterval); countdownInterval = null; }
  if (countdownResetTimeout) { clearTimeout(countdownResetTimeout); countdownResetTimeout = null; }
}

function resetCountdown() {
  clearCountdownTimers();
  countdownAction.value = null;
  countdownRemaining.value = 0;
  countdownReady.value = false;
}

function handleCountdownAction(actionKey: string, action: () => void) {
  // If countdown is ready and this is the same action, execute
  if (countdownAction.value === actionKey && countdownReady.value) {
    resetCountdown();
    action();
    return;
  }

  // If a different action or no action yet, start countdown
  resetCountdown();
  countdownAction.value = actionKey;
  countdownRemaining.value = 3;
  countdownReady.value = false;

  countdownInterval = setInterval(() => {
    countdownRemaining.value--;
    if (countdownRemaining.value <= 0) {
      if (countdownInterval) { clearInterval(countdownInterval); countdownInterval = null; }
      countdownReady.value = true;
      // Auto-reset after 3 seconds if user doesn't confirm
      countdownResetTimeout = setTimeout(() => {
        resetCountdown();
      }, 3000);
    }
  }, 1000);
}

onBeforeUnmount(() => {
  clearCountdownTimers();
  stopPollingIngestionStatus();
});

// Refresh modal state
const refreshModal = ref<HTMLDialogElement | null>(null);
const refreshingAll = ref(false);

function openRefreshModal() {
  refreshModal.value?.showModal();
}

function closeRefreshModal() {
  refreshModal.value?.close();
}

async function confirmRefreshAll() {
  closeRefreshModal();
  refreshingAll.value = true;
  const ok = await refreshDatabase();
  refreshingAll.value = false;
  if (!ok) {
    toastError('Failed to refresh database');
  }
}

async function handleRefreshAgent(agent: string) {
  const ok = await refreshDatabase(agent);
  if (ok) {
    toastSuccess(`Refreshing ${agent} data...`);
  } else {
    toastError(`Failed to refresh ${agent} data`);
  }
}

async function handleClearAll() {
  const ok = await clearDatabase();
  if (ok) {
    toastSuccess('Cleared all data');
  } else {
    toastError('Failed to clear database');
  }
}

async function handleClearAgent(agent: string) {
  const ok = await clearDatabase(agent);
  if (ok) {
    toastSuccess(`Cleared all ${agent} data`);
  } else {
    toastError(`Failed to clear ${agent} data`);
  }
}

// Local form state
const form = ref({
  claudeCodePath: '',
  claudeCodeEnabled: true,
});

// Populate form when settings are loaded
watch(settings, (val) => {
  if (val) {
    form.value = {
      claudeCodePath: val.claudeCodePath,
      claudeCodeEnabled: val.claudeCodeEnabled,
    };
  }
});

// Debounced path validation
let claudeCodeDebounce: ReturnType<typeof setTimeout> | null = null;

watch(() => form.value.claudeCodePath, (val) => {
  if (claudeCodeDebounce) clearTimeout(claudeCodeDebounce);
  if (!val || !form.value.claudeCodeEnabled) return;
  claudeCodeDebounce = setTimeout(() => {
    validatePath(val, 'claude-code');
  }, 500);
});

// Handlers
async function handleSaveAgent() {
  const ok = await saveAgentSettings({
    claudeCodePath: form.value.claudeCodePath,
    claudeCodeEnabled: form.value.claudeCodeEnabled,
  });
  if (ok) {
    toastSuccess('Agent settings saved');
  } else {
    toastError('Failed to save agent settings');
  }
}
</script>
