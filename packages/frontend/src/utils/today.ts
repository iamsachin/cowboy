import type { AgentStep, RunningChat, TodayResponse, UsageLimit } from '../types/api';

const HOUR = 60 * 60 * 1000;

const last = (text: string, separator: RegExp) => text.split(separator).filter(Boolean).pop() ?? text;

function host(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/** One step in plain words: "Editing dates.ts" while it runs, "Edited dates.ts" after. */
export function stepLabel({ name, detail, status }: AgentStep): string {
  const running = status === null;
  const verb = (now: string, past: string, object: string | null) => `${running ? now : past} ${object ?? 'something'}`;
  const file = detail && last(detail, /\//);
  switch (name) {
    case 'Bash':
      return detail ?? verb('Running', 'Ran', 'a command');
    case 'Read':
      return verb('Reading', 'Read', file);
    case 'Edit':
    case 'MultiEdit':
    case 'NotebookEdit':
      return verb('Editing', 'Edited', file);
    case 'Write':
      return verb('Writing', 'Wrote', file);
    case 'Grep':
    case 'Glob':
      return verb('Searching for', 'Searched for', detail);
    case 'WebSearch':
      return verb('Searching the web for', 'Searched the web for', detail);
    case 'WebFetch':
      return verb('Reading', 'Read', detail && host(detail));
    case 'Task':
    case 'Agent':
      return `Sub-agent: ${detail ?? 'no description'}`;
    case 'Skill':
      return verb('Using', 'Used', detail && `the ${detail} skill`);
    case 'AskUserQuestion':
      return running ? 'Waiting for your answer' : 'Asked you a question';
    case 'ExitPlanMode':
      return running ? 'Waiting for your OK on the plan' : 'Showed you a plan';
    default:
      return verb('Using', 'Used', last(name, /__/).replace(/_/g, ' '));
  }
}

export interface ChatLine {
  text: string;
  at: string | null;
  failed?: boolean;
  /** The user has to do something */
  waiting?: boolean;
}

/** What a chat is doing now, then the steps before that. */
export function chatLines(chat: RunningChat, now: number, count = 3): ChatLine[] {
  const steps = [...chat.steps];
  let current: ChatLine;
  if (chat.answeredAt) {
    // Text can be logged moments before the step that follows it
    const waiting = now - Date.parse(chat.answeredAt) > 10_000;
    current = { text: waiting ? 'Waiting for you' : 'Writing a reply', at: chat.answeredAt, waiting };
  } else if (steps[0]?.status === null) {
    const step = steps.shift()!;
    current = { text: stepLabel(step), at: step.at, waiting: ['AskUserQuestion', 'ExitPlanMode'].includes(step.name) };
  } else {
    current = { text: 'Thinking', at: chat.lastAt };
  }
  const lines = [current];
  for (const step of steps) {
    const line = { text: stepLabel(step), at: step.at, failed: step.status === 'error' };
    const before = lines[lines.length - 1];
    if (line.text !== before.text || line.failed !== !!before.failed) lines.push(line);
  }
  return lines.slice(0, count);
}

export interface DayLane {
  project: string;
  worked: number;
  /** Position and width in percent */
  bars: { left: number; width: number; title: string; live: boolean }[];
}

/** The day as one lane per project, busiest first, from the hour of the first run until now. */
export function dayChart(projects: TodayResponse['projects'], now: number, time: (iso: string) => string, lanes = 4) {
  const all = projects.map((p) => ({ ...p, runs: p.runs.map((r) => ({ ...r, from: Date.parse(r.start), to: Date.parse(r.end) })) }));
  const runs = all.flatMap((p) => p.runs);
  if (!runs.length) return null;

  const first = new Date(Math.min(...runs.map((r) => r.from)));
  first.setMinutes(0, 0, 0);
  const start = first.getTime();
  const span = Math.max(now - start, 1);
  const position = (at: number) => Math.min(100, ((at - start) / span) * 100);

  const rows: DayLane[] = all
    .map((p) => ({
      project: p.project,
      worked: p.runs.reduce((sum, r) => sum + r.to - r.from, 0),
      bars: p.runs.map((r) => ({
        left: position(r.from),
        width: position(r.to) - position(r.from),
        title: `${p.project}: ${time(r.start)} – ${time(r.end)}`,
        live: now - r.to < 2 * 60_000,
      })),
    }))
    .sort((a, b) => b.worked - a.worked);
  const worked = rows.reduce((sum, r) => sum + r.worked, 0);
  if (rows.length > lanes) {
    const rest = rows.splice(lanes - 1);
    rows.push({ project: `${rest.length} others`, worked: 0, bars: rest.flatMap((r) => r.bars) });
  }

  const step = [1, 2, 3, 4, 6].find((h) => span / HOUR / h <= 4.5) ?? 6;
  const ticks: { left: number; label: string }[] = [];
  for (const d = new Date(start); d.getTime() <= now; d.setHours(d.getHours() + 1)) {
    if (d.getHours() % step === 0) ticks.push({ left: position(d.getTime()), label: time(d.toISOString()) });
  }
  return { rows, ticks, worked };
}

/** What the window will have cost at its end if it goes on like this. Null in the first 15 minutes. */
export function windowPace(cost: number, start: number, end: number, now: number): number | null {
  const passed = Math.min(now, end) - start;
  return passed < HOUR / 4 ? null : (cost * (end - start)) / passed;
}

/** How much of a limit's time had passed when it was read, and when it runs out if it goes on like that. */
export function limitPace(limit: UsageLimit, readAt: number) {
  const reset = Date.parse(limit.resetsAt);
  const length = limit.group === 'session' ? 5 * HOUR : 7 * 24 * HOUR;
  const start = reset - length;
  const passed = Math.min(1, Math.max(0, (readAt - start) / length));
  const runsOut = limit.percent > 0 ? start + ((readAt - start) * 100) / limit.percent : Infinity;
  return {
    passed: passed * 100,
    /** Null when it lasts until the reset, or when it is too early to tell */
    runsOut: passed >= 0.05 && runsOut < reset ? runsOut : null,
    early: passed < 0.05,
  };
}
