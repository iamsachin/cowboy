import type { ProjectMemory } from './memory';

/** What Claude reads in a project, as /api/context gives it. */
export interface Context {
  /** Last used first */
  projects: ContextProject[];
  /** The path of the project that the rest is about */
  project: string | null;
  /** The user told macOS that Cowboy may not read the project's folder */
  blocked: boolean;
  docs: ContextDoc[];
  memoryTokens: number;
  skills: Skill[];
  hooks: { event: string; source: string; count: number }[];
  servers: { name: string; source: string }[];
}

export interface ContextProject {
  /** The path of its memory folder */
  path: string;
  /** The name of its folder with logs */
  project: string;
  name: string;
  /** Null when no log says where it is */
  folder: string | null;
}

export interface ContextDoc {
  path: string;
  kind: 'instructions' | 'rule' | 'import';
  scope: 'all' | 'project';
  content: string;
  tokens: number;
  /** False for a rule that is only read with the files it is for */
  atStart: boolean;
  editable: boolean;
}

export interface Skill {
  name: string;
  source: string;
  path: string;
  description: string;
  content: string;
  tokens: number;
  /** Only the user can start it */
  manual: boolean;
  uses: number;
  lastUsed: string | null;
}

export type StepGroup = 'all' | 'project' | 'memory' | 'skills';

export interface Step {
  /** A file's path, or 'skills' */
  id: string;
  group: StepGroup;
  title: string;
  note: string;
  tokens: number;
}

const baseName = (path: string) => path.split('/').pop()!;

/** The folder a CLAUDE.md is for: "/code/shop/.claude/CLAUDE.md" → "shop" */
const folderOf = (path: string) => baseName(path.replace(/\/[^/]+$/, '').replace(/\/\.claude$/, ''));

function docTitle(doc: ContextDoc): string {
  const name = baseName(doc.path);
  if (doc.kind === 'rule') return `Rule ${name}`;
  if (doc.kind === 'import') return `Imported ${name}`;
  return doc.scope === 'all' ? `${name} for all projects` : `${name} of ${folderOf(doc.path)}`;
}

/** What Claude reads at the start of a conversation, in order. */
export function contextSteps(context: Context, memory: ProjectMemory | undefined): Step[] {
  const steps: Step[] = context.docs.map((doc) => ({
    id: doc.path,
    group: doc.scope,
    title: docTitle(doc),
    note: doc.atStart ? 'Read in full' : 'Only with the files it is for',
    tokens: doc.atStart ? doc.tokens : 0,
  }));
  if (memory) {
    const index = memory.files.find((f) => f.name === 'MEMORY.md');
    steps.push({
      id: `${memory.path}/${(index ?? memory.files[0]).name}`,
      group: 'memory',
      title: index ? 'Memory index' : 'Memory',
      note: index ? 'Other memory files only when needed' : 'Only when needed',
      tokens: context.memoryTokens,
    });
  }
  if (context.skills.length) {
    steps.push({
      id: 'skills',
      group: 'skills',
      title: context.skills.length === 1 ? '1 skill' : `${context.skills.length} skills`,
      note: 'Only name and description. The rest when a skill is used',
      tokens: context.skills.reduce((sum, s) => sum + s.tokens, 0),
    });
  }
  return steps;
}
