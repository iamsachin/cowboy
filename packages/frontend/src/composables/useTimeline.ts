import { ref } from 'vue';
import type { ToolCallRow } from '../types';
import type { GroupedTurn } from './useGroupedTurns';
import { stripXmlTags } from '../utils/content-sanitizer';
import { answerStart, isFailedCall } from '../utils/turn-helpers';
import { formatTokenCount } from '../utils/format-tokens';
import { classifyGhostState } from '../utils/ghost-card-state';

export interface BatchAggregate {
  total: number;
  success: number;
  error: number;
  interrupted: number;
  running: number;
  unmatched: number;
  missing: number;
}

export interface TimelineEvent {
  key: string;
  type: 'user' | 'assistant-group' | 'compaction' | 'subagent' | 'subagent-batch';
  label: string;
  /** When it happened. */
  at: string;
  /** For subagent-batch events: what each sub-agent was asked to do. */
  detail?: string;
  /** For assistant-group events: the model, only when it differs from the turn before. The page header names the first one. */
  model?: string;
  turnIndex: number;
  /** For subagent / subagent-batch events: the key of the parent assistant-group */
  parentKey?: string;
  /** For assistant-group events: how many of its steps failed, when any did. */
  failed?: number;
  /** For subagent and subagent-batch events: how it went; for a batch, the state most worth noticing. */
  status?: 'success' | 'error' | 'interrupted' | 'running' | 'unmatched' | 'missing';
  /** For subagent events only: mirrors ToolCallRow.subagentConversationId for downstream consumers. */
  subagentConversationId?: string | null;
  /** For subagent events only: mirrors ToolCallRow.subagentLinkAttempted. */
  subagentLinkAttempted?: boolean;
  /** For subagent-batch events only: per-status counts within the batch. */
  batchAggregate?: BatchAggregate;
  /** For subagent-batch events only: tool_call ids of all siblings in source order. */
  batchToolCallIds?: string[];
}

/** What a batch's label names besides the successful ones, most important first. */
const BATCH_STATUSES = [
  ['error', 'failed'],
  ['running', 'running'],
  ['interrupted', 'interrupted'],
  ['missing', 'log missing'],
  ['unmatched', 'not found'],
] as const;

/** The timeline shows two lines, so more text than that is never seen. */
function shortLabel(text: string): string {
  const line = stripXmlTags(text).replace(/\[Image[^\]]*\]/g, '').replace(/\s+/g, ' ').trim() || 'Image';
  return line.length > 120 ? `${line.slice(0, 120)}...` : line;
}

function subagentName(tc: ToolCallRow): string {
  const input = tc.input as Record<string, unknown> | null;
  if (input?.description && typeof input.description === 'string') return input.description;
  if (input?.prompt && typeof input.prompt === 'string') return input.prompt.slice(0, 40) + (input.prompt.length > 40 ? '...' : '');
  return 'Subagent';
}

/**
 * Extract timeline-visible events from grouped turns.
 * Only the user's messages and commands, assistant groups, sub-agents and compaction events are shown.
 * Pure function -- no Vue reactivity dependency.
 */
export function extractTimelineEvents(turns: GroupedTurn[]): TimelineEvent[] {
  const events: TimelineEvent[] = [];
  let lastModel: string | null = null;

  for (let i = 0; i < turns.length; i++) {
    const turn = turns[i];

    if (turn.type === 'user') {
      const text = turn.message.content || '';
      // Skip entries that only contain image source paths (e.g. "[Image: source: /path/to/file.png]")
      if (/^\s*(\[Image: source: [^\]]+\]\s*)+$/.test(text)) continue;
      events.push({
        key: turn.message.id,
        type: 'user',
        label: shortLabel(text),
        at: turn.message.createdAt,
        turnIndex: i,
      });
    } else if (turn.type === 'slash-command') {
      events.push({
        key: turn.message.id,
        type: 'user',
        label: shortLabel(turn.commandText),
        at: turn.message.createdAt,
        turnIndex: i,
      });
    } else if (turn.type === 'assistant-group') {
      const groupKey = turn.turns[0].message.id;
      const failed = turn.turns.reduce((n, t) => n + t.toolCalls.filter(isFailedCall).length, 0);
      events.push({
        key: groupKey,
        type: 'assistant-group',
        label: answerStart(turn),
        at: turn.firstTimestamp,
        ...(turn.model && lastModel && turn.model !== lastModel ? { model: turn.model } : {}),
        ...(failed ? { failed } : {}),
        turnIndex: i,
      });
      lastModel = turn.model ?? lastModel;
      // Add subagent / subagent-batch entries for Agent/Task tool calls.
      // Contiguous runs of 2+ Task/Agent calls within a single inner turn collapse
      // into a `subagent-batch` event; solo Task/Agent calls remain as `subagent`.
      for (const t of turn.turns) {
        const calls = t.toolCalls;
        let runStart = -1;
        for (let j = 0; j <= calls.length; j++) {
          const tc = j < calls.length ? calls[j] : null;
          const isSub = tc !== null && (tc.name === 'Agent' || tc.name === 'Task');
          if (isSub) {
            if (runStart === -1) runStart = j;
            continue;
          }
          // Non-subagent (or end-of-array): close any open run.
          if (runStart !== -1) {
            const runLen = j - runStart;
            if (runLen >= 2) {
              const siblings = calls.slice(runStart, j);
              const aggregate: BatchAggregate = {
                total: siblings.length,
                success: 0, error: 0, interrupted: 0, running: 0, unmatched: 0, missing: 0,
              };
              for (const sib of siblings) {
                const sibSummary = sib.subagentSummary;
                if (sibSummary) {
                  aggregate[sibSummary.status] += 1;
                } else {
                  const ghost = classifyGhostState({
                    subagentSummary: null,
                    subagentLinkAttempted: sib.subagentLinkAttempted,
                    subagentConversationId: sib.subagentConversationId ?? null,
                    isActive: false,
                  });
                  if (ghost === 'unmatched') aggregate.unmatched += 1;
                  else if (ghost === 'missing') aggregate.missing += 1;
                  else aggregate.running += 1;
                }
              }
              const parts = BATCH_STATUSES.filter(([status]) => aggregate[status] > 0);
              const rest = parts.map(([status, word]) => `${aggregate[status]} ${word}`).join(', ');
              events.push({
                key: siblings[0].id,
                type: 'subagent-batch',
                label: `${siblings.length} sub-agents, ${rest || 'all done'}`,
                status: parts[0]?.[0] ?? 'success',
                at: siblings[0].createdAt,
                detail: siblings.map(subagentName).join(', '),
                turnIndex: i,
                parentKey: groupKey,
                batchAggregate: aggregate,
                batchToolCallIds: siblings.map(s => s.id),
              });
            } else {
              // runLen === 1 — emit solo subagent event (existing logic).
              const tcSolo = calls[runStart];
              const desc = subagentName(tcSolo);
              const summary = tcSolo.subagentSummary;
              const toolCount = summary?.totalToolCalls ?? 0;
              let status: TimelineEvent['status'];
              if (summary) {
                status = summary.status;
              } else {
                const ghost = classifyGhostState({
                  subagentSummary: null,
                  subagentLinkAttempted: tcSolo.subagentLinkAttempted,
                  subagentConversationId: tcSolo.subagentConversationId ?? null,
                  isActive: false,
                });
                status = ghost === 'summary' ? undefined : ghost;
              }
              events.push({
                key: tcSolo.id,
                type: 'subagent',
                at: tcSolo.createdAt,
                label: `${desc}${toolCount > 0 ? ` \u00b7 ${toolCount} tools` : ''}`,
                turnIndex: i,
                parentKey: groupKey,
                status,
                subagentConversationId: tcSolo.subagentConversationId ?? null,
                subagentLinkAttempted: tcSolo.subagentLinkAttempted,
              });
            }
            runStart = -1;
          }
        }
      }
    } else if (turn.type === 'compaction') {
      events.push({
        key: turn.id,
        type: 'compaction',
        at: turn.timestamp,
        label: turn.tokensBefore != null && turn.tokensAfter != null
          ? `Compacted ${formatTokenCount(turn.tokensBefore)} → ${formatTokenCount(turn.tokensAfter)}`
          : 'Context compacted',
        turnIndex: i,
      });
    }
    // Skip: system-group, clear-divider, agent-prompt, and agent-report (its sub-agent is listed)
  }

  return events;
}

// Module-level singleton state (follows useTokenRate pattern)
const STORAGE_KEY = 'timeline-panel-open';
const isOpen = ref(true); // default open, hydrated on first useTimeline() call
let hydrated = false;

export function useTimeline() {
  if (!hydrated) {
    hydrated = true;
    try {
      isOpen.value = localStorage.getItem(STORAGE_KEY) !== 'false';
    } catch {
      // localStorage unavailable (SSR, restricted context)
    }
  }

  function toggle() {
    isOpen.value = !isOpen.value;
    localStorage.setItem(STORAGE_KEY, String(isOpen.value));
  }

  return { isOpen, toggle };
}

/** Reset singleton state -- for testing only */
export function _resetTimelineState() {
  hydrated = false;
  isOpen.value = true;
}
