import { stripXmlTags } from './content-sanitizer';
import { computeLineDiff } from './lcs-diff';
import { formatCost, formatTokenCount } from './format-tokens';
import { turnKey, type AssistantTurn, type AssistantGroup, type GroupedTurn, type Turn } from '../composables/useGroupedTurns';
import type { MessageRow, MessageTokenUsage, Reread, ToolCallRow } from '../types';

/**
 * Extract a short preview snippet from an assistant turn for collapsed header display.
 *
 * Priority: first line of stripped text content -> tool call summary -> "Empty response"
 */
export function getPreviewSnippet(turn: AssistantTurn): string {
  const raw = turn.message.content;

  if (raw) {
    const cleaned = stripXmlTags(raw);
    if (cleaned) {
      const firstLine = cleaned.split('\n')[0];
      if (firstLine.length > 80) {
        return firstLine.slice(0, 80) + '...';
      }
      return firstLine;
    }
  }

  // Fallback to tool call summary
  if (turn.toolCalls.length > 0) {
    const names = [...new Set(turn.toolCalls.map(tc => tc.name))];
    const count = turn.toolCalls.length;
    return `Used ${names.join(', ')} (${count} tool call${count === 1 ? '' : 's'})`;
  }

  return 'Empty response';
}

/**
 * Calculate the duration of an assistant turn.
 *
 * If tool calls exist: (last TC createdAt + TC duration) - assistant createdAt
 * If no tool calls but next turn exists: nextTurn createdAt - assistant createdAt
 * Otherwise: null
 */
export function calculateDuration(turn: AssistantTurn, nextTurn?: Turn): string | null {
  const startMs = new Date(turn.message.createdAt).getTime();

  if (turn.toolCalls.length > 0) {
    // Find last tool call by createdAt
    let lastTc = turn.toolCalls[0];
    for (let i = 1; i < turn.toolCalls.length; i++) {
      if (new Date(turn.toolCalls[i].createdAt).getTime() > new Date(lastTc.createdAt).getTime()) {
        lastTc = turn.toolCalls[i];
      }
    }
    const endMs = new Date(lastTc.createdAt).getTime() + (lastTc.duration ?? 0);
    const ms = endMs - startMs;
    if (ms < 0) return '--';
    return formatMs(ms);
  }

  if (nextTurn) {
    const endMs = new Date(nextTurn.message.createdAt).getTime();
    const ms = endMs - startMs;
    if (ms < 0) return '--';
    return formatMs(ms);
  }

  return null;
}

/**
 * Format milliseconds to a human-readable duration string.
 *
 * <1000 -> "Xms", 1000-59999 -> "Xs", 60000+ -> "Xm Ys", an hour or more -> "Xh Ym"
 */
export function formatMs(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)}ms`;
  if (ms < 60000) return `${Math.floor(ms / 1000)}s`;
  if (ms >= 3_600_000) return `${Math.floor(ms / 3_600_000)}h ${Math.floor((ms % 3_600_000) / 60000)}m`;
  const minutes = Math.floor(ms / 60000);
  const seconds = Math.floor((ms % 60000) / 1000);
  return `${minutes}m ${seconds}s`;
}

const PREVIEW_CHARS = 4000;

/** The first lines of a long text, or its last ones: the end of a failed command says what went wrong. */
export function previewText(text: string, fromEnd = false, maxLines = 20): { text: string; lines: number; cut: boolean } {
  const all = text.split('\n');
  let shown = (fromEnd ? all.slice(-maxLines) : all.slice(0, maxLines)).join('\n');
  if (shown.length > PREVIEW_CHARS) shown = fromEnd ? shown.slice(-PREVIEW_CHARS) : shown.slice(0, PREVIEW_CHARS);
  return { text: shown, lines: all.length, cut: shown.length < text.length };
}

export function showAllLabel(all: boolean, lines: number): string {
  if (all) return 'Show less';
  return lines > 20 ? `Show all ${lines.toLocaleString('en-US')} lines` : 'Show all';
}

/** A tool result as text; empty when there is none. */
export function outputText(output: unknown): string {
  if (output == null) return '';
  return typeof output === 'string' ? output : JSON.stringify(output, null, 2);
}

/**
 * Get the last text content from an assistant group, walking turns in reverse.
 * Returns stripped content or null if no turn has text.
 */
export function getLastTextContent(group: AssistantGroup): string | null {
  for (let i = group.turns.length - 1; i >= 0; i--) {
    const turn = group.turns[i];
    if (turn.message.content) {
      const cleaned = stripXmlTags(turn.message.content);
      if (cleaned) return cleaned;
    }
  }
  return null;
}

const TOOL_VERBS: Record<string, string> = {
  Read: 'Read',
  Edit: 'Edited',
  Write: 'Wrote',
  Bash: 'Ran',
  Grep: 'Searched',
  Glob: 'Scanned',
  Agent: 'Spawned',
  WebSearch: 'Searched web',
};

/**
 * Generate a human-readable tool summary for a group.
 * e.g. "Read 3 files, Edited 2 files"
 */
export function getToolSummary(group: AssistantGroup): string {
  const allToolCalls = group.turns.flatMap(t => t.toolCalls);
  if (allToolCalls.length === 0) return 'Assistant response';

  const counts = new Map<string, number>();
  for (const tc of allToolCalls) {
    counts.set(tc.name, (counts.get(tc.name) || 0) + 1);
  }

  const parts: string[] = [];
  for (const [name, count] of counts) {
    const verb = TOOL_VERBS[name] || name;
    if (['Read', 'Edit', 'Write'].includes(name)) {
      parts.push(`${verb} ${count} file${count > 1 ? 's' : ''}`);
    } else if (name === 'Bash') {
      parts.push(`${verb} ${count} command${count > 1 ? 's' : ''}`);
    } else {
      parts.push(`${verb} (${count})`);
    }
  }
  return parts.join(', ');
}

/**
 * Extract unique file basenames from tool call inputs in a group.
 * Only processes Read, Edit, Write, Glob, Grep tools.
 */
export function extractFilenames(group: AssistantGroup): string[] {
  const files = new Set<string>();
  for (const turn of group.turns) {
    for (const tc of turn.toolCalls) {
      if (!['Read', 'Edit', 'Write', 'Glob', 'Grep'].includes(tc.name)) continue;
      const input = tc.input as Record<string, unknown> | null;
      if (!input) continue;
      const filePath = (input.file_path || input.path) as string | undefined;
      if (filePath) {
        const basename = filePath.split('/').pop() || filePath;
        files.add(basename);
      }
    }
  }
  return [...files];
}

/**
 * Truncate text at a word boundary near the given limit.
 * Searches backwards up to 50 chars for whitespace; hard cuts if none found.
 */
export function truncateAtWordBoundary(text: string, limit: number): string {
  if (text.length <= limit) return text;
  let cutoff = limit;
  while (cutoff > limit - 50 && cutoff > 0 && !/\s/.test(text[cutoff])) {
    cutoff--;
  }
  if (cutoff <= limit - 50) cutoff = limit;
  return text.slice(0, cutoff);
}

/**
 * Extracts answers from an AskUserQuestion result:
 * `... "Question?"="Answer". You can now continue ...` → { 'Question?': 'Answer' }.
 */
export function parseAskAnswers(output: unknown, questions: string[]): Record<string, string> {
  if (typeof output !== 'string') return {};
  const answers: Record<string, string> = {};
  for (const q of questions) {
    const start = output.indexOf(`"${q}"="`);
    if (start < 0) continue;
    const rest = output.slice(start + q.length + 4);
    // Answer ends at the closing quote before the next pair (`", "`) or the trailing sentence (`". `)
    const end = rest.search(/"(?:, "|\. |$)/);
    answers[q] = end < 0 ? rest : rest.slice(0, end);
  }
  return answers;
}

/** First line with any words in it, without Markdown marks. */
export function plainStart(text: string | null): string {
  return (text ?? '')
    .split('\n')
    .map((l) => l.replace(/^[\s#>*\-]+/, '').replace(/[*_`]+/g, '').trim())
    .find((l) => l !== '') ?? '';
}

/** First line of the turn's answer as plain text, or what it did when it said nothing. */
export function answerStart(group: AssistantGroup): string {
  return plainStart(getLastTextContent(group)) || getToolSummary(group);
}

/** What a tool call works on: a file, command, pattern or address. A command is described in words when it can be. Empty when its input names none. */
export function toolTarget(tc: ToolCallRow): string {
  const input = tc.input as Record<string, unknown> | null;
  if (!input || typeof input !== 'object') return '';
  if (tc.name === 'Bash') {
    // The agent's own description says more than the start of the command, which is often a long "cd"
    if (typeof input.description === 'string' && input.description.trim()) return input.description.trim();
    if (typeof input.command === 'string') return input.command.trim().replace(/^cd\s+("[^"]*"|'[^']*'|\S+)\s*(&&|;|\n)\s*/, '').split('\n')[0];
  }
  for (const key of ['file_path', 'notebook_path', 'command', 'pattern', 'path', 'url', 'query', 'description']) {
    const value = input[key];
    if (typeof value === 'string' && value.trim()) return value.trim().split('\n')[0];
  }
  return '';
}

export function isFailedCall(tc: ToolCallRow): boolean {
  return tc.status === 'error' || tc.subagentSummary?.status === 'error';
}

export interface EditStats {
  added: number;
  removed: number;
}

function diffStats(before: string, after: string): EditStats {
  const a = before === '' ? [] : before.split('\n');
  const b = after === '' ? [] : after.split('\n');
  // The unchanged start and end need no line-by-line comparison
  while (a.length && b.length && a[0] === b[0]) { a.shift(); b.shift(); }
  while (a.length && b.length && a[a.length - 1] === b[b.length - 1]) { a.pop(); b.pop(); }
  if (a.length === 0 || b.length === 0) return { added: b.length, removed: a.length };
  const diff = computeLineDiff(a.join('\n'), b.join('\n'));
  // computeLineDiff stops at 500 lines; count the lines after that as changed
  return {
    added: diff.additions + Math.max(0, b.length - 500),
    removed: diff.deletions + Math.max(0, a.length - 500),
  };
}

/** Lines added and removed by a file edit; null for every other tool. */
export function editStats(tc: ToolCallRow): EditStats | null {
  const input = tc.input as Record<string, unknown> | null;
  if (!input) return null;
  if (tc.name === 'Write') {
    return typeof input.content === 'string' ? diffStats('', input.content.replace(/\n$/, '')) : null;
  }
  const edits = tc.name === 'Edit' ? [input] : tc.name === 'MultiEdit' && Array.isArray(input.edits) ? input.edits : null;
  if (!edits) return null;
  return edits.reduce<EditStats>((sum, e) => {
    const d = diffStats(String(e.old_string ?? ''), String(e.new_string ?? ''));
    return { added: sum.added + d.added, removed: sum.removed + d.removed };
  }, { added: 0, removed: 0 });
}

export interface ChangedFile {
  path: string;
  edits: { turnKey: string; toolCall: ToolCallRow }[];
}

/** Files the agent wrote to, in the order it first touched them. Failed and refused calls changed nothing. */
export function changedFiles(turns: GroupedTurn[]): ChangedFile[] {
  const files = new Map<string, ChangedFile>();
  for (const { key, toolCall } of allToolCalls(turns)) {
    if (!['Edit', 'MultiEdit', 'Write', 'NotebookEdit'].includes(toolCall.name)) continue;
    if (toolCall.status === 'error' || toolCall.status === 'rejected') continue;
    const path = toolTarget(toolCall);
    if (!path) continue;
    if (!files.has(path)) files.set(path, { path, edits: [] });
    files.get(path)!.edits.push({ turnKey: key, toolCall });
  }
  return [...files.values()];
}

export function allToolCalls(turns: GroupedTurn[]): { key: string; toolCall: ToolCallRow }[] {
  return turns.flatMap((turn) =>
    turn.type === 'assistant-group'
      ? turn.turns.flatMap((t) => t.toolCalls.map((toolCall) => ({ key: turnKey(turn), toolCall })))
      : [],
  );
}

/** "40 min", "2 h 10 min" or "3 days" */
export function breakLength(minutes: number): string {
  if (minutes < 60) return `${minutes} min`;
  if (minutes >= 48 * 60) return `${Math.floor(minutes / (24 * 60))} days`;
  const rest = minutes % 60;
  return `${Math.floor(minutes / 60)} h${rest ? ` ${rest} min` : ''}`;
}

/** What reading again cost on top; null for a model without a known price. */
export const extraCost = (r: Reread): number | null => (r.cost === null || r.cachedCost === null ? null : r.cost - r.cachedCost);

export interface BreakLine extends Reread {
  /** The break was in the middle of an answer, for example while a question waited */
  during: boolean;
}

/** Breaks that made Claude read everything again, by the key of the turn that follows the break. */
export function breakLines(turns: GroupedTurn[], rereads: Reread[]): Map<string, BreakLine[]> {
  const groupOf = new Map(turns.flatMap((t, i) => (t.type === 'assistant-group' ? t.turns.map((m) => [m.message.id, i] as const) : [])));
  const lines = new Map<string, BreakLine[]>();
  for (const r of rereads) {
    let at = r.reason === 'break' && r.messageId ? groupOf.get(r.messageId) : undefined;
    if (at === undefined) continue;
    const before = Date.parse(r.previousAt);
    const during = startOf(turns[at]) <= before;
    // The message that ended the break belongs below the line
    while (!during && at > 0 && turns[at - 1].type !== 'assistant-group' && startOf(turns[at - 1]) > before) at--;
    const key = turnKey(turns[at]);
    lines.set(key, [...(lines.get(key) ?? []), { ...r, during }]);
  }
  return lines;
}

function startOf(turn: GroupedTurn): number {
  switch (turn.type) {
    case 'assistant-group': return Date.parse(turn.firstTimestamp);
    case 'system-group': return Date.parse(turn.messages[0].createdAt);
    case 'compaction': return Date.parse(turn.timestamp);
    default: return Date.parse(turn.message.createdAt);
  }
}

/** Why a turn cost what it did, in one line. */
function turnReason(group: AssistantGroup, usage: Record<string, MessageTokenUsage>, rereads: Reread[]): string {
  const steps = group.turns.map((t) => usage[t.message.id]).filter((u) => u !== undefined);
  const sum = (of: (u: MessageTokenUsage) => number) => steps.reduce((n, u) => n + of(u), 0);
  const cost = sum((u) => u.cost ?? 0);

  const extra = rereads.reduce((n, r) => n + (extraCost(r) ?? 0), 0);
  if (rereads.length > 0 && extra >= cost / 4) {
    const again = `${formatTokenCount(rereads.reduce((n, r) => n + r.tokens, 0))} tokens again`;
    const breaks = rereads.filter((r) => r.reason === 'break');
    if (breaks.length > 0) {
      const longest = breakLength(Math.max(...breaks.map((r) => r.gapMinutes)));
      return `After ${breaks.length === 1 ? `a break of ${longest}` : `${breaks.length} breaks of up to ${longest}`}. ${formatCost(extra)} of it for reading ${again}`;
    }
    if (rereads.some((r) => r.reason === 'model')) return `Another model. ${formatCost(extra)} of it for reading ${again}`;
    return `${formatCost(extra)} of it for reading ${again}. No visible reason; a change of settings or tools can do this`;
  }
  if (sum((u) => u.outputCost ?? 0) >= cost / 2) return `Long output: ${formatTokenCount(sum((u) => u.outputTokens))} tokens`;
  if (steps.length >= 10) return `Long work: ${steps.length} steps`;
  const context = sum((u) => u.inputTokens + u.cacheReadTokens + u.cacheCreationTokens) / steps.length;
  return `Long conversation: about ${formatTokenCount(context)} tokens read in ${steps.length === 1 ? 'one step' : `each of ${steps.length} steps`}`;
}

/** The most expensive turns, highest first, with the reason. */
export function costliestTurns(
  turns: GroupedTurn[],
  usage: Record<string, MessageTokenUsage>,
  rereads: Reread[] = [],
  count = 5,
): { key: string; label: string; cost: number; reason: string }[] {
  const reasonOf = (group: AssistantGroup) => {
    const ids = new Set(group.turns.map((t) => t.message.id));
    return turnReason(group, usage, rereads.filter((r) => r.messageId && ids.has(r.messageId)));
  };
  return turns
    .filter((t): t is AssistantGroup => t.type === 'assistant-group')
    .map((t) => ({
      group: t,
      key: turnKey(t),
      label: answerStart(t),
      cost: t.turns.reduce((sum, turn) => sum + (usage[turn.message.id]?.cost ?? 0), 0),
    }))
    .filter((t) => t.cost > 0)
    .sort((a, b) => b.cost - a.cost)
    .slice(0, count)
    .map(({ group, ...turn }) => ({ ...turn, reason: reasonOf(group) }));
}

const LONGEST_STEP_MS = 15 * 60_000;

/**
 * Estimate of how long the agent was busy, in ms: the time between events, without the waits
 * for the user's next message.
 * shortcut: a single step over 15 minutes counts as a break, raise it if long builds matter
 */
export function workingTime(messages: MessageRow[], toolCalls: ToolCallRow[]): number {
  const events = [
    ...messages.map((m) => ({ at: Date.parse(m.createdAt), byUser: m.role === 'user' && !!m.content?.trim() })),
    ...toolCalls.map((tc) => ({ at: Date.parse(tc.createdAt) + (tc.duration ?? 0), byUser: false })),
  ].sort((a, b) => a.at - b.at);
  let total = 0;
  for (let i = 1; i < events.length; i++) {
    const gap = events[i].at - events[i - 1].at;
    if (!events[i].byUser && gap <= LONGEST_STEP_MS) total += gap;
  }
  return total;
}

/** True when the turn includes a long break, usually waiting for the user to allow or answer something. */
export function hasLongWait(group: AssistantGroup): boolean {
  const times = group.turns.flatMap((t) => [t.message.createdAt, ...t.toolCalls.map((tc) => tc.createdAt)]).map(Date.parse).sort((a, b) => a - b);
  return times.some((t, i) => i > 0 && t - times[i - 1] > LONGEST_STEP_MS);
}

/** Steps that cost at least this much stand out: $1, and ten times the usual step of the conversation. */
export function expensiveStep(usage: Record<string, MessageTokenUsage>): number {
  const costs = Object.values(usage).map((u) => u.cost ?? 0).filter((c) => c > 0).sort((a, b) => a - b);
  return Math.max(1, 10 * (costs[Math.floor(costs.length / 2)] ?? 0));
}

/** Why a step was expensive, when the numbers say so. */
export function costReason(usage: MessageTokenUsage): string | null {
  if (usage.cacheCreationTokens >= 100_000) return `saved ${formatTokenCount(usage.cacheCreationTokens)} tokens of context again`;
  if (usage.outputTokens >= 20_000) return 'very long answer';
  return null;
}

const TEMPORARY = /^(\/private)?\/(tmp|var\/folders)\/|\/scratchpad\//;
export const isTemporaryFile = (path: string): boolean => TEMPORARY.test(path);

/** Folder of a file, from the project's own folder on when the path contains it. */
export function shortFolder(path: string, project: string | null): string {
  const folder = path.slice(0, path.lastIndexOf('/'));
  const inProject = project ? folder.indexOf(`/${project}/`) : -1;
  if (inProject >= 0) return folder.slice(inProject + project!.length + 2);
  if (project && folder.endsWith(`/${project}`)) return '';
  return folder.replace(/^\/(Users|home)\/[^/]+/, '~');
}
