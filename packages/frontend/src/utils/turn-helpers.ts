import { stripXmlTags } from './content-sanitizer';
import { computeLineDiff } from './lcs-diff';
import { turnKey, type AssistantTurn, type AssistantGroup, type GroupedTurn, type Turn } from '../composables/useGroupedTurns';
import type { MessageRow, MessageTokenUsage, ToolCallRow } from '../types';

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
 * <1000 -> "Xms", 1000-59999 -> "Xs", 60000+ -> "Xm Ys"
 */
export function formatMs(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)}ms`;
  if (ms < 60000) return `${Math.floor(ms / 1000)}s`;
  const minutes = Math.floor(ms / 60000);
  const seconds = Math.floor((ms % 60000) / 1000);
  return `${minutes}m ${seconds}s`;
}

/**
 * Truncate output text beyond a maximum number of lines.
 *
 * Non-string values are JSON.stringified with 2-space indentation.
 * Null/undefined returns empty string with truncated=false.
 */
export function truncateOutput(
  value: unknown,
  maxLines: number = 20,
): { text: string; truncated: boolean } {
  if (value === null || value === undefined) {
    return { text: '', truncated: false };
  }

  const text = typeof value === 'string' ? value : JSON.stringify(value, null, 2);
  const lines = text.split('\n');

  if (lines.length <= maxLines) {
    return { text, truncated: false };
  }

  return { text: lines.slice(0, maxLines).join('\n'), truncated: true };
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

/** First line of the turn's answer as plain text, or what it did when it said nothing. */
export function answerStart(group: AssistantGroup): string {
  const lines = (getLastTextContent(group) ?? '').split('\n');
  const line = lines
    .map((l) => l.replace(/^[\s#>*\-]+/, '').replace(/[*_`]+/g, '').trim())
    .find((l) => l !== '');
  return line ?? getToolSummary(group);
}

/** What a tool call works on: a file, command, pattern or address. Empty when its input names none. */
export function toolTarget(tc: ToolCallRow): string {
  const input = tc.input as Record<string, unknown> | null;
  if (!input || typeof input !== 'object') return '';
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

/** The most expensive turns, highest first. */
export function costliestTurns(
  turns: GroupedTurn[],
  usage: Record<string, MessageTokenUsage>,
  count = 5,
): { key: string; label: string; cost: number }[] {
  return turns
    .filter((t): t is AssistantGroup => t.type === 'assistant-group')
    .map((t) => ({
      key: turnKey(t),
      label: answerStart(t),
      cost: t.turns.reduce((sum, turn) => sum + (usage[turn.message.id]?.cost ?? 0), 0),
    }))
    .filter((t) => t.cost > 0)
    .sort((a, b) => b.cost - a.cost)
    .slice(0, count);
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
