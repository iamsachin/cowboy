import type { ConversationRow } from '../types';
import { localDay } from './dates';

/** Quotes a cell when needed, and stops spreadsheets from running text as a formula. */
function cell(value: string | number | null | undefined): string {
  if (value == null) return '';
  if (typeof value === 'number') return String(value);
  const text = /^[=+\-@\t\r]/.test(value) ? `'${value}` : value;
  return /[",\n\r]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text;
}

const COLUMNS: [string, (r: ConversationRow) => string | number | null | undefined][] = [
  ['Date', (r) => localDay(new Date(r.date))],
  ['Title', (r) => r.title],
  ['Sub-agent of', (r) => (r.parentConversationId ? r.parentTitle || r.parentConversationId : '')],
  ['Project', (r) => r.project],
  ['Agent', (r) => r.agent],
  ['Model', (r) => r.model],
  ['Input tokens', (r) => r.inputTokens],
  ['Output tokens', (r) => r.outputTokens],
  ['Cache read tokens', (r) => r.cacheReadTokens],
  ['Cache write tokens', (r) => r.cacheCreationTokens],
  ['Estimated cost (USD)', (r) => r.cost],
];

export function conversationsCsv(rows: ConversationRow[]): string {
  return [COLUMNS.map(([name]) => cell(name)), ...rows.map((r) => COLUMNS.map(([, value]) => cell(value(r))))]
    .map((line) => line.join(','))
    .join('\r\n');
}
