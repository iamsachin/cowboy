<template>
  <!-- As high as the window: the list and the content scroll on their own -->
  <div class="h-full flex flex-col gap-4 px-4 pt-2 pb-4">
    <div class="flex items-center gap-3" data-tauri-drag-region="deep">
      <h1 class="text-2xl font-bold">Memory</h1>
      <select v-if="context && context.projects.length" :value="projectPath" class="select select-sm w-auto max-w-64" aria-label="Project" @change="chooseProject(($event.target as HTMLSelectElement).value)">
        <option v-for="p in context.projects" :key="p.path" :value="p.path">{{ label(p) }}{{ hasUnsaved(p) ? ' (not saved)' : '' }}</option>
      </select>
      <button class="btn btn-ghost btn-sm btn-square" aria-label="Reload memory" title="Reload memory" @click="reload">
        <RefreshCw class="w-4 h-4" :class="loading ? 'animate-spin' : ''" aria-hidden="true" />
      </button>
    </div>

    <LoadError v-if="error" what="memory files" @retry="reload" />
    <div v-else-if="context && !context.projects.length" class="text-sm text-base-content/70">
      No projects found. They appear here once Claude Code has written a log.
    </div>
    <div v-else-if="!ready" class="flex justify-center py-12">
      <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
    </div>

    <div v-else class="flex-1 min-h-0 flex gap-4">
      <!-- Search, and what Claude reads in this project -->
      <nav class="w-72 shrink-0 self-start max-h-full overflow-y-auto bg-base-200 rounded-box p-2" aria-label="What Claude reads">
        <label class="input input-sm w-full mb-3">
          <Search class="w-4 h-4 text-base-content/70 shrink-0" aria-hidden="true" />
          <input v-model="search" type="search" placeholder="Search" aria-label="Search files and skills" />
        </label>

        <template v-if="query">
          <p v-if="results.length === 0" class="px-2 py-1 text-sm text-base-content/70">Nothing contains '{{ search }}'</p>
          <section v-for="group in results" :key="group.name" class="mb-2">
            <h2 class="px-2 py-1 text-sm font-medium truncate">{{ group.name }} <span class="font-normal text-base-content/70">{{ group.items.length }}</span></h2>
            <ul class="menu menu-sm w-full p-0">
              <li v-for="item in group.items" :key="item.id">
                <button class="block truncate" :class="{ 'menu-active': item.id === openId && (item.skill ?? null) === openSkill }" :title="item.name" @click="open(item.id, item.skill, item.project)">{{ item.name }}</button>
              </li>
            </ul>
          </section>
        </template>

        <template v-else>
          <ContextSteps :steps="steps" :project="projectName" :selected="openId" :is-unsaved="isUnsaved" @select="open">
            <template #memory>
              <details v-if="moreFiles.length" class="pl-5" :open="moreOpen" @toggle="moreOpen = ($event.target as HTMLDetailsElement).open">
                <summary class="px-2 py-1 text-xs cursor-pointer text-base-content/70">{{ moreFiles.length === 1 ? '1 more file' : `${moreFiles.length} more files` }}</summary>
                <ul class="menu menu-sm w-full p-0">
                  <li v-for="f in moreFiles" :key="f.path">
                    <button
                      class="grid-cols-[minmax(0,1fr)_auto]"
                      :class="{ 'menu-active': f.path === openId }"
                      :aria-current="f.path === openId ? 'true' : undefined"
                      @click="open(f.path)"
                    >
                      <span class="truncate min-w-0" :title="f.name">{{ f.name }}</span>
                      <span v-if="isUnsaved(f.path)" class="status status-warning" role="img" aria-label="Not saved yet" title="Not saved yet"></span>
                    </button>
                  </li>
                </ul>
              </details>
            </template>
          </ContextSteps>
          <p v-if="context!.blocked" class="flex gap-2 rounded-lg bg-warning/15 m-1 p-2 text-xs">
            <TriangleAlert class="w-4 h-4 shrink-0 text-warning" aria-hidden="true" />
            <span>macOS doesn't let Cowboy read this project's folder, so its CLAUDE.md files and skills are missing. You can allow it in System Settings, Privacy &amp; Security, Files &amp; Folders.</span>
          </p>
          <p v-else-if="!project?.folder" class="p-2 text-xs text-base-content/70">
            No log says where this project is, so its own CLAUDE.md files and skills are missing here.
          </p>

          <template v-if="actives.length">
            <h2 class="px-2 pt-3 pb-1 mt-2 border-t border-base-content/10 text-xs font-medium text-base-content/70">Also active here</h2>
            <ul class="menu menu-sm w-full p-0">
              <li v-for="a in actives" :key="a.id">
                <button :class="{ 'menu-active': a.id === openId }" :aria-current="a.id === openId ? 'true' : undefined" @click="open(a.id)">
                  <component :is="a.icon" class="w-3.5 h-3.5" aria-hidden="true" />{{ a.name }}<span class="justify-self-end text-xs opacity-70">{{ a.rows.reduce((sum, r) => sum + r.count, 0) }}</span>
                </button>
              </li>
            </ul>
          </template>
        </template>
      </nav>

      <!-- What is open -->
      <div
        v-if="openId"
        :key="`${openId} ${openSkill}`"
        ref="box"
        tabindex="0"
        role="region"
        :aria-label="active?.name ?? (openId === 'skills' ? openSkill ?? 'Skills' : fileName)"
        class="@container flex-1 min-w-0 max-h-full overflow-y-auto card bg-base-200"
        :class="{ 'self-start': !draft }"
        @keydown.meta.s.prevent="onSave"
      >
        <SkillsCard v-if="openId === 'skills'" class="p-4" :skills="context!.skills" :project="projectName" :selected="openSkill" @open="open('skills', $event ?? undefined)" />

        <div v-else-if="active" class="p-4">
          <h2 class="text-base font-bold">{{ active.name }} in {{ projectName }}</h2>
          <p class="mb-2 text-xs text-base-content/70">{{ active.note }}</p>
          <table class="table table-sm">
            <thead><tr><th>{{ active.column }}</th><th>From</th></tr></thead>
            <tbody>
              <tr v-for="row in active.rows" :key="row.name + row.source">
                <td class="font-medium wrap-anywhere">{{ row.name }} <span v-if="row.count > 1" class="font-normal text-base-content/70">{{ row.count }}×</span></td>
                <td>{{ row.source }}</td>
              </tr>
            </tbody>
          </table>
        </div>

        <div v-else class="card-body p-4 gap-3" :class="draft ? 'min-h-60' : 'shrink-0'">
          <div class="flex items-center gap-2">
            <div class="flex-1 min-w-0 text-xs text-base-content/70 font-mono break-all">{{ openId }}</div>
            <template v-if="draft">
              <button class="btn btn-ghost btn-sm" :disabled="saving" @click="onCancel">Cancel</button>
              <button class="btn btn-primary btn-sm" :disabled="!canSave" title="Save (⌘S)" @click="onSave">Save</button>
            </template>
            <button v-else-if="!doc || doc.editable" class="btn btn-ghost btn-sm" @click="onEdit"><Pencil class="w-4 h-4" aria-hidden="true" />Edit</button>
          </div>

          <template v-if="draft">
            <div v-if="conflict" class="flex items-center gap-3 rounded-box bg-warning/15 px-3 py-2 text-sm" role="alert">
              <TriangleAlert class="w-4 h-4 shrink-0 text-warning" aria-hidden="true" />
              <template v-if="conflict === 'changed'">
                <span class="flex-1"><strong class="font-semibold">This file was changed</strong> while you were editing.</span>
                <span class="flex flex-wrap justify-end gap-1 shrink-0">
                  <button class="btn btn-ghost btn-sm" @click="onCancel">Use new version</button>
                  <button class="btn btn-sm" @click="keepMine">Keep mine</button>
                </span>
              </template>
              <span v-else class="flex-1"><strong class="font-semibold">This file was deleted</strong> while you were editing. Copy your text if you still need it.</span>
            </div>
            <textarea
              ref="field"
              v-model="draft.text"
              class="textarea rounded-box flex-1 w-full min-h-32 resize-none font-mono text-sm leading-relaxed"
              :readonly="saving"
              spellcheck="false"
              :aria-label="`Text of ${fileName}`"
            ></textarea>
          </template>
          <template v-else>
            <div v-if="parsed.meta.length" class="flex flex-wrap gap-2">
              <span v-for="([k, v], i) in parsed.meta" :key="i" class="badge badge-ghost badge-sm gap-1 h-auto">
                <span class="text-base-content/70">{{ k }}</span>{{ v }}
              </span>
            </div>
            <div class="thinking-content memory-content" v-html="html" @click="onLinkClick"></div>
          </template>
        </div>
      </div>
    </div>
  </div>
</template>

<script lang="ts">
import { ref } from 'vue';

/** The project to show, kept while the app runs. */
const chosen = ref<string | null>(null);
</script>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, useTemplateRef, watch } from 'vue';
import { useRoute } from 'vue-router';
import { Pencil, Plug, RefreshCw, Search, TriangleAlert, Webhook } from '@lucide/vue';
import ContextSteps from '../components/ContextSteps.vue';
import LoadError from '../components/LoadError.vue';
import SkillsCard from '../components/SkillsCard.vue';
import { useLiveFetch } from '../composables/useLiveFetch';
import { useMemoryEditor } from '../composables/useMemoryEditor';
import { renderMarkdown } from '../utils/render-markdown';
import { contextSteps, type Context, type ContextProject } from '../utils/context';
import { type ProjectMemory, filterMemory, parseFrontmatter, linkWikilinks, resolveMemoryLink, projectLabel } from '../utils/memory';

/** What is open on the right: a file's path, 'skills', 'hooks' or 'servers' */
const openId = ref<string | null>(null);
const openSkill = ref<string | null>(null);

// A project page links here with ?project=…&file=…
const { project: linkedProject, file: linkedFile } = useRoute().query;
if (typeof linkedProject === 'string' && typeof linkedFile === 'string') {
  chosen.value = linkedProject;
  openId.value = `${linkedProject}/${linkedFile}`;
}

const memoryFetch = useLiveFetch<ProjectMemory[]>(() => '/api/memory');
const contextFetch = useLiveFetch<Context>(() => (chosen.value ? `/api/context?project=${encodeURIComponent(chosen.value)}` : '/api/context'));
const memory = memoryFetch.data;
const context = contextFetch.data;
const loading = computed(() => memoryFetch.loading.value || contextFetch.loading.value);
const error = computed(() => memoryFetch.error.value ?? contextFetch.error.value);
const reload = () => Promise.all([memoryFetch.reload(), contextFetch.reload()]);
const refresh = async () => void (await Promise.all([memoryFetch.refresh(), contextFetch.refresh()]));

// Stay with the first project shown, or with another one if the chosen one is gone
watch(context, (c) => {
  if (c && !c.projects.some((p) => p.path === chosen.value)) chosen.value = c.project;
});

const projectPath = computed(() => chosen.value ?? context.value?.project ?? null);
/** False while another project's files load */
const ready = computed(() => !!memory.value && !!context.value && context.value.project === projectPath.value);
const project = computed(() => context.value?.projects.find((p) => p.path === projectPath.value));
const projectName = computed(() => (project.value ? label(project.value) : ''));
const projectMemory = computed(() => memory.value?.find((p) => p.path === projectPath.value));

// The short name, unless two folders share it
function label(p: { name: string; project: string; path: string }): string {
  const all: { name: string; project: string }[] = context.value?.projects ?? [];
  if (all.filter((o) => o.name === p.name).length <= 1) return p.name;
  const twice = all.filter((o) => o.project === p.project).length > 1;
  return twice ? `${p.name} (${p.path.split('/projects/')[0].split('/').pop()})` : projectLabel(p.project);
}

const steps = computed(() => (context.value ? contextSteps(context.value, projectMemory.value) : []));
const moreFiles = computed(() => {
  const all = (projectMemory.value?.files ?? []).map((f) => ({ name: f.name, path: `${projectPath.value}/${f.name}` }));
  return all.filter((f) => !steps.value.some((s) => s.id === f.path));
});
const moreOpen = ref(false);

const actives = computed(() => [
  {
    id: 'hooks', name: 'Hooks', icon: Webhook, column: 'Runs at',
    note: 'Commands that Claude Code runs by itself. Only their names are shown, because their settings can contain passwords.',
    rows: (context.value?.hooks ?? []).map((h) => ({ name: h.event, source: h.source, count: h.count })),
  },
  {
    id: 'servers', name: 'MCP servers', icon: Plug, column: 'Server',
    note: 'Only names are shown, because their settings can contain passwords. Connectors from claude.ai are not in these files.',
    rows: (context.value?.servers ?? []).map((s) => ({ name: s.name, source: s.source, count: 1 })),
  },
].filter((a) => a.rows.length > 0));
const active = computed(() => actives.value.find((a) => a.id === openId.value));

const search = ref('');
const query = computed(() => search.value.trim().toLowerCase());
const results = computed(() => {
  const has = (...texts: string[]) => texts.some((text) => text.toLowerCase().includes(query.value));
  const groups: { name: string; items: { id: string; name: string; skill?: string; project?: string }[] }[] = [
    {
      name: `CLAUDE.md files of ${projectName.value}`,
      items: (context.value?.docs ?? []).filter((d) => has(d.path, d.content)).map((d) => ({ id: d.path, name: steps.value.find((s) => s.id === d.path)!.title })),
    },
    ...filterMemory(memory.value ?? [], search.value)
      .sort((a, b) => Number(b.path === projectPath.value) - Number(a.path === projectPath.value))
      .map((p) => ({ name: `Memory of ${label(p)}`, items: p.files.map((f) => ({ id: `${p.path}/${f.name}`, name: f.name, project: p.path })) })),
    {
      name: `Skills in ${projectName.value}`,
      items: (context.value?.skills ?? []).filter((s) => has(s.name, s.description)).map((s) => ({ id: 'skills', skill: s.name, name: s.name })),
    },
  ];
  return groups.filter((g) => g.items.length > 0);
});

/** Every file that can be opened, by its path. Null while they load. */
const files = computed(() => {
  if (!ready.value) return null;
  const all = new Map<string, { content: string }>();
  for (const p of memory.value!) for (const f of p.files) all.set(`${p.path}/${f.name}`, f);
  for (const d of context.value!.docs) all.set(d.path, d);
  return all;
});
const path = computed(() => openId.value ?? '');
const fileName = computed(() => path.value.split('/').pop()!);
const doc = computed(() => context.value?.docs.find((d) => d.path === openId.value));

const { draft, conflict, canSave, saving, isUnsaved, isUnsavedIn, edit, discard, keepMine, dropUntouched, save } = useMemoryEditor(files, path, refresh);
const hasUnsaved = (p: ContextProject) => isUnsavedIn(p.path) || (!!p.folder && isUnsavedIn(p.folder));

const parsed = computed(() => parseFrontmatter(files.value?.get(path.value)?.content ?? ''));
const html = computed(() => renderMarkdown(linkWikilinks(parsed.value.body), true));

function chooseProject(next: string) {
  dropUntouched();
  chosen.value = next;
  openId.value = openSkill.value = null;
}
function open(id: string, skill?: string, inProject = projectPath.value) {
  dropUntouched();
  if (inProject !== projectPath.value) chosen.value = inProject;
  openId.value = id;
  openSkill.value = skill ?? null;
}

// Something is always open: at first the project's own CLAUDE.md
watch([files, openId], () => {
  if (!files.value) return;
  const gone = !['skills', 'hooks', 'servers'].includes(path.value) && !files.value.has(path.value) && !draft.value;
  if (gone) {
    const first = steps.value.find((s) => s.group === 'project') ?? steps.value.find((s) => s.group === 'memory') ?? steps.value[0];
    openId.value = first?.id ?? null;
  }
  if (moreFiles.value.some((f) => f.path === openId.value)) moreOpen.value = true;
}, { immediate: true });

const box = useTemplateRef<HTMLElement>('box');
const field = useTemplateRef<HTMLTextAreaElement>('field');

async function onEdit() {
  edit();
  await nextTick();
  field.value?.setSelectionRange(0, 0); // begin at the top of the file
  field.value?.focus();
  field.value?.scrollTo(0, 0);
}
async function onCancel() {
  discard();
  await nextTick();
  box.value?.focus(); // the button is gone
}
async function onSave() {
  if (!(await save())) return;
  await nextTick();
  box.value?.focus();
}
onBeforeUnmount(dropUntouched);

function onLinkClick(e: MouseEvent) {
  const a = (e.target as HTMLElement).closest('a');
  if (!a) return;
  e.preventDefault(); // never let a link navigate the app webview
  const target = projectMemory.value && resolveMemoryLink(a.getAttribute('href') ?? '', projectMemory.value.files);
  if (target) open(`${projectPath.value}/${target.name}`);
}
</script>

<style>
@import '../styles/markdown-content.css';
.memory-content { font-size: 0.875rem; }
.memory-content a { color: var(--color-info); text-decoration: underline; cursor: pointer; }
</style>
