/**
 * Content sanitizer utility for stripping raw XML tags from conversation display text.
 *
 * User messages from Claude Code often contain XML-structured system prompts,
 * planning contexts, and command metadata that render as unreadable walls of tagged text.
 * These functions strip those tags at render time to produce clean, readable content.
 */

/**
 * Remove XML/HTML-like tags from display text.
 *
 * Strips both opening tags (`<tag-name>`, `<tag-name attr="val">`) and closing tags (`</tag-name>`).
 * Self-closing tags (`<tag />`) are also removed.
 * After stripping, collapses runs of 3+ newlines down to 2 and trims whitespace.
 */
export function stripXmlTags(text: string): string {
  if (!text) return text;

  // Remove all XML-style tags: opening, closing, and self-closing
  const stripped = text.replace(/<\/?[a-zA-Z][a-zA-Z0-9_-]*(?:\s+[^>]*)?\s*\/?>/g, '');

  // Collapse runs of 3+ newlines down to 2
  const collapsed = stripped.replace(/\n{3,}/g, '\n\n');

  return collapsed.trim();
}

/**
 * Detect if a user message is a slash command (e.g. /clear, /gsd:execute-phase 11).
 *
 * These contain `<command-name>/something</command-name>` in raw content.
 */
export function isSlashCommand(content: string | null): boolean {
  // A summary of an earlier conversation may quote a command
  if (!content || automaticNote(content.trim())) return false;
  return /<command-name>/.test(content);
}

/**
 * Extract clean command text from a slash command message.
 *
 * Raw: `<command-name>/gsd:execute-phase</command-name><command-args>11</command-args>`
 * Returns: `/gsd:execute-phase 11`
 */
export function extractCommandText(content: string): string {
  const nameMatch = content.match(/<command-name>(.*?)<\/command-name>/);
  const argsMatch = content.match(/<command-args>(.*?)<\/command-args>/s);

  const name = nameMatch?.[1]?.trim() || '';
  const args = argsMatch?.[1]?.trim() || '';

  return args ? `${name} ${args}` : name;
}

/** Which note Claude Code wrote in the user's name, if any. Matches only the exact openings it uses. */
export function automaticNote(content: string): 'image-note' | 'usage-limit' | 'continued' | 'other' | null {
  if (/^(\[Image: original \d[^\]]*\]\s*)+$/.test(content)) return 'image-note';
  if (/^(\[Usage limit reached;|\[Earlier usage-limit notes|Your claude\.ai usage limit has reset\.)/.test(content)) return 'usage-limit';
  if (/^(<artifact-content-authored-by-others\/>[^\n]*\n[^\n]*\n)?This session is being continued from a previous conversation/.test(content)) return 'continued';
  if (/^(\[handback-send-enforce\]|\[SYSTEM NOTIFICATION|The user chose not to turn on |\(Re-invocation of \/|Your task is to create a detailed summary of the conversation so far)/.test(content)) return 'other';
  return null;
}

export interface AgentReport {
  /** The sender's id, which its tool call mentions too. */
  agentId: string | null;
  text: string;
  /** A sub-agent's final report, and not a message from another session. */
  isReport: boolean;
}

/** A message another agent sent into this conversation, without the wrapper around it. */
export function parseAgentReport(content: string | null): AgentReport | null {
  if (!content || !/^\s*Another Claude session sent a message:/.test(content)) return null;
  const body = content.replace(/^\s*Another Claude session sent a message:\s*/, '');
  const agentId = body.match(/^<agent-message[^>]*\bfrom="([^"]+)"/)?.[1] ?? null;
  const inner = body.replace(/^<agent-message[^>]*>\s*/, '').replace(/\s*<\/agent-message>[\s\S]*$/, '');
  const isReport = inner.startsWith('[Subagent hand-back]');
  const text = isReport ? inner.replace(/^[\s\S]*?The report follows:[ \t]*\n?/, '').replace(/^ {2}/gm, '') : inner;
  return { agentId, text: text.trim(), isReport };
}

/**
 * Detect if a "user" message is actually system-injected content.
 *
 * Claude Code injects messages with role='user' that contain system prompts,
 * command metadata, and reminders wrapped in XML tags. These should be hidden
 * from the conversation view since the user didn't type them.
 *
 * Slash commands (/clear, /gsd:*) are NOT system-injected — they are user actions.
 */
export function isSystemInjected(content: string | null): boolean {
  if (!content) return false;
  const trimmed = content.trim();
  if (!trimmed) return false;

  // Notes Claude Code adds in the user's name; first, because they may quote any of the below
  if (automaticNote(trimmed)) return true;

  // Slash commands are user actions, not system-injected
  if (isSlashCommand(trimmed)) return false;

  // Image attachments are user actions
  if (/\[Image: source:/.test(trimmed)) return false;

  // Messages that start with XML-tagged system content
  if (/^<(system-reminder|local-command|antml:|task-notification)/.test(trimmed)) return true;

  // Interrupt markers injected by Claude Code
  if (/^\[Request interrupted by user/.test(trimmed)) return true;

  // Skill/command expanded prompts — contain structured XML sections
  if (/<(objective|execution_context|context|process|success_criteria|files_to_read)>/.test(trimmed)) return true;

  // Skill prompt messages injected by Claude Code
  if (/^Base directory for this skill:/.test(trimmed)) return true;

  // After stripping tags, if nothing meaningful remains, it's system content
  const cleaned = stripXmlTags(trimmed);
  if (!cleaned || !cleaned.trim()) return true;

  return false;
}

/**
 * Detect if a user message represents a /clear command.
 */
export function isClearCommand(content: string | null): boolean {
  if (!content) return false;
  if (!isSlashCommand(content)) return false;
  return extractCommandText(content).startsWith('/clear');
}

/**
 * Extract command name and args from a slash command message.
 *
 * Raw: `<command-name>/gsd:quick</command-name><command-args>How are plans extracted?</command-args>`
 * Returns: `{ command: '/gsd:quick', args: 'How are plans extracted?' }`
 *
 * Returns null if content is not a slash command.
 */
export function extractCommandParts(content: string): { command: string; args: string } | null {
  if (!isSlashCommand(content)) return null;

  const text = extractCommandText(content);
  const spaceIdx = text.indexOf(' ');
  if (spaceIdx === -1) {
    return { command: text, args: '' };
  }
  return { command: text.slice(0, spaceIdx), args: text.slice(spaceIdx + 1) };
}

/**
 * Highlight inline /command patterns in plain text with styled spans.
 *
 * Detects `/command` patterns preceded by start-of-string or whitespace.
 * Does NOT match paths in URLs (e.g. https://example.com/path) or file paths (e.g. /private/tmp, /notes.md).
 * shortcut: a path of a single folder (/tmp) looks like a command, check the known commands if that bothers.
 * Returns HTML string with commands wrapped in styled spans.
 */
export function highlightSlashCommands(text: string): string {
  return text.replace(/(^|\s)(\/[a-zA-Z][\w:-]*)(?![\w:/-]|\.\w)/g, (_match, prefix, cmd) => {
    return `${prefix}<span class="text-info font-mono font-semibold">${cmd}</span>`;
  });
}

/**
 * Clean a conversation title for display.
 *
 * Applies XML tag stripping, handles empty results, and truncates long titles.
 */
export function cleanTitle(title: string): string {
  if (!title) return 'Untitled Conversation';

  // Strip image references before cleaning (both [Image: source: ...] and [Image #N])
  const withoutImages = title
    .replace(/\[Image: source: [^\]]+\]/g, '')
    .replace(/\[Image #\d+\]/g, '')
    .trim();
  const cleaned = stripXmlTags(withoutImages || title);

  if (!cleaned || !cleaned.trim()) {
    return 'Untitled Conversation';
  }

  // Titles derived from /clear commands (e.g. "/clear\nclear") should not display
  const normalized = cleaned.replace(/\s+/g, ' ').trim();
  if (/^\/clear\b/i.test(normalized)) {
    return 'Untitled Conversation';
  }

  // Skill definition text should not be used as title
  if (/^Base directory for this skill:/i.test(normalized)) {
    return 'Untitled Conversation';
  }

  // Titles are stored as at most 100 characters, so one of exactly that length was cut
  const wasCut = [...title].length === 100;
  const plain = normalized.replace(/\*\*|`/g, '').replace(/(^|\s)#{1,6}\s+/g, '$1').trim();
  if (plain.length > 200) return `${plain.slice(0, 200).replace(/\s+\S*$/, '')}…`;
  return wasCut ? `${plain.replace(/\s+\S*$/, '')}…` : plain;
}
