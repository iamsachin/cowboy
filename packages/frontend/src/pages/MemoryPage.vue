<template>
  <!-- As high as the window: the list and the content scroll on their own -->
  <div class="h-full flex flex-col gap-4 px-4 pt-2 pb-4">
    <div class="flex items-center gap-3" data-tauri-drag-region="deep">
      <h1 class="text-2xl font-bold">Memory</h1>
      <button class="btn btn-ghost btn-sm btn-square" aria-label="Reload memory" title="Reload memory" @click="reload">
        <RefreshCw class="w-4 h-4" :class="loading ? 'animate-spin' : ''" aria-hidden="true" />
      </button>
    </div>

    <LoadError v-if="error" what="memory files" @retry="reload" />
    <div v-else-if="data && data.length === 0" class="text-sm text-base-content/70">
      No project memory found. Claude Code writes it to <code>~/.claude/projects/&lt;project&gt;/memory/</code>.
    </div>

    <div v-else-if="data" class="flex-1 min-h-0 flex gap-4">
      <!-- Search, projects and their files -->
      <nav class="w-64 shrink-0 self-start max-h-full overflow-y-auto bg-base-200 rounded-box p-2" aria-label="Memory files">
        <label class="input input-sm w-full mb-2">
          <Search class="w-4 h-4 text-base-content/70 shrink-0" aria-hidden="true" />
          <input v-model="search" type="search" placeholder="Search memory" aria-label="Search memory" />
        </label>
        <p v-if="shown.length === 0" class="px-2 py-1 text-sm text-base-content/70">No file contains '{{ search }}'</p>
        <!-- While searching, every project with a match is open -->
        <details
          v-for="p in shown"
          :key="p.path"
          :open="!!search || openProjects.has(p.path)"
          @toggle="onToggle(p.path, ($event.target as HTMLDetailsElement).open)"
        >
          <summary class="px-2 py-1 text-sm font-medium cursor-pointer truncate" :title="p.path">
            {{ label(p) }} <span class="font-normal text-base-content/70">{{ p.files.length }}</span>
          </summary>
          <ul class="menu menu-sm w-full p-0 pb-2">
            <li v-for="f in p.files" :key="f.name">
              <button
                class="grid-cols-[auto_minmax(0,1fr)]"
                :class="{ 'menu-active': isSelected(p.path, f.name) }"
                :aria-current="isSelected(p.path, f.name) ? 'true' : undefined"
                @click="select(p.path, f.name)"
              >
                <FileText class="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                <span class="truncate min-w-0" :title="f.name">{{ f.name }}</span>
              </button>
            </li>
          </ul>
        </details>
      </nav>

      <!-- Selected file -->
      <div v-if="current" :key="`${currentProject?.path}/${current.name}`" tabindex="0" role="region" :aria-label="current.name" class="flex-1 min-w-0 self-start max-h-full overflow-y-auto card bg-base-200">
        <div class="card-body shrink-0 p-4 gap-3">
          <div class="text-xs text-base-content/70 font-mono break-all">{{ currentProject?.path }}/{{ current.name }}</div>
          <div v-if="parsed.meta.length" class="flex flex-wrap gap-2">
            <span v-for="([k, v], i) in parsed.meta" :key="i" class="badge badge-ghost badge-sm gap-1 h-auto">
              <span class="text-base-content/70">{{ k }}</span>{{ v }}
            </span>
          </div>
          <div class="thinking-content memory-content" v-html="html" @click="onLinkClick"></div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, reactive, watch } from 'vue';
import { useRoute } from 'vue-router';
import { FileText, RefreshCw, Search } from '@lucide/vue';
import LoadError from '../components/LoadError.vue';
import { useLiveFetch } from '../composables/useLiveFetch';
import { renderMarkdown } from '../utils/render-markdown';
import {
  type ProjectMemory, filterMemory, parseFrontmatter, linkWikilinks, resolveMemoryLink, projectLabel,
} from '../utils/memory';

const { data, loading, error, reload } = useLiveFetch<ProjectMemory[]>(() => '/api/memory');

const search = ref('');
const shown = computed(() => filterMemory(data.value ?? [], search.value));

// The short name, unless two folders share it
function label(p: ProjectMemory): string {
  const unique = (data.value ?? []).filter((o) => o.name === p.name).length === 1;
  if (unique) return p.name;
  const twice = (data.value ?? []).filter((o) => o.project === p.project).length > 1;
  return twice ? `${p.name} (${p.path.split('/projects/')[0].split('/').pop()})` : projectLabel(p.project);
}

const openProjects = reactive(new Set<string>());
function onToggle(project: string, open: boolean) {
  if (search.value) return; // opened by the search, not by hand
  if (open) openProjects.add(project);
  else openProjects.delete(project);
}

// A project page links here with ?project=…&file=…
const { project: linkedProject, file: linkedFile } = useRoute().query;
/** A project is known by the path of its memory: two accounts can have the same one. */
const selected = ref<{ project: string; file: string } | null>(
  typeof linkedProject === 'string' && typeof linkedFile === 'string' ? { project: linkedProject, file: linkedFile } : null,
);

const currentProject = computed(() => data.value?.find((p) => p.path === selected.value?.project));
const current = computed(() => currentProject.value?.files.find((f) => f.name === selected.value?.file));
const parsed = computed(() => parseFrontmatter(current.value?.content ?? ''));
const html = computed(() => renderMarkdown(linkWikilinks(parsed.value.body), true));

const isSelected = (project: string, file: string) => selected.value?.project === project && selected.value.file === file;

function select(project: string, file: string) {
  selected.value = { project, file };
  openProjects.add(project);
}

watch(data, (projects) => {
  if (current.value) openProjects.add(currentProject.value!.path);
  else if (projects?.[0]) select(projects[0].path, projects[0].files[0].name);
});

function onLinkClick(e: MouseEvent) {
  const a = (e.target as HTMLElement).closest('a');
  if (!a) return;
  e.preventDefault(); // never let a link navigate the app webview
  const href = a.getAttribute('href') ?? '';
  const target = currentProject.value && resolveMemoryLink(href, currentProject.value.files);
  if (target) select(currentProject.value!.path, target.name);
}
</script>

<style>
@import '../styles/markdown-content.css';
.memory-content { font-size: 0.875rem; }
.memory-content a { color: var(--color-info); text-decoration: underline; cursor: pointer; }
</style>
