import { computed, onScopeDispose, ref, watch, type Ref } from 'vue';
import { turnKey, type GroupedTurn } from './useGroupedTurns';
import { stripXmlTags } from '../utils/content-sanitizer';
import type { ToolCallRow } from '../types';

export interface SearchMatch {
  turnKey: string;
  /** Message or tool call to open and scroll to. */
  itemId?: string;
  /** It is on screen even while its turn is closed. */
  alwaysVisible: boolean;
}

const asText = (value: unknown) => (typeof value === 'string' ? value : value == null ? '' : JSON.stringify(value));
const toolText = (tc: ToolCallRow) => `${tc.name}\n${asText(tc.input)}\n${asText(tc.output)}`;

/** Every message and tool call of the conversation that contains the text, on screen or not. */
export function searchTurns(turns: GroupedTurn[], query: string): SearchMatch[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const has = (text: string | null | undefined) => !!text && text.toLowerCase().includes(q);
  const matches: SearchMatch[] = [];

  for (const turn of turns) {
    const key = turnKey(turn);
    if (turn.type === 'assistant-group') {
      const withText = turn.turns.filter((t) => t.message.content && stripXmlTags(t.message.content));
      const last = withText[withText.length - 1]; // shown under a closed turn
      for (const t of turn.turns) {
        const inText = has(t.message.content && stripXmlTags(t.message.content));
        if (inText || has(t.message.thinking)) {
          matches.push({ turnKey: key, itemId: t.message.id, alwaysVisible: inText && t === last });
        }
        for (const tc of t.toolCalls) {
          if (has(toolText(tc))) matches.push({ turnKey: key, itemId: tc.id, alwaysVisible: false });
        }
      }
    } else if (turn.type === 'system-group') {
      if (turn.messages.some((m) => has(m.content))) matches.push({ turnKey: key, itemId: key, alwaysVisible: false });
    } else if (turn.type === 'compaction') {
      if (has(turn.summary)) matches.push({ turnKey: key, itemId: key, alwaysVisible: false });
    } else if (turn.type === 'agent-report') {
      if (has(`${turn.title}\n${turn.text}`)) matches.push({ turnKey: key, itemId: key, alwaysVisible: false });
    } else if (turn.type === 'agent-prompt') {
      if (has(turn.message.content)) matches.push({ turnKey: key, itemId: key, alwaysVisible: false });
    } else if (has(turn.type === 'slash-command' ? turn.commandText : turn.message.content)) {
      matches.push({ turnKey: key, itemId: key, alwaysVisible: true });
    }
  }
  return matches;
}

const HIGHLIGHT = 'conversation-search';

/** Returns the first place in the current match. Marks the text on screen without touching the page's elements (CSS Custom Highlight API). */
function highlight(root: HTMLElement | null, query: string, current: Element | null): Range | null {
  if (typeof CSS === 'undefined' || !CSS.highlights) return null; // older macOS: matches are still found and scrolled to
  CSS.highlights.delete(HIGHLIGHT);
  CSS.highlights.delete(`${HIGHLIGHT}-current`);
  const q = query.trim().toLowerCase();
  if (!root || !q) return null;

  const ranges: Range[] = [];
  const currentRanges: Range[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.textContent!.toLowerCase();
    for (let at = text.indexOf(q); at !== -1; at = text.indexOf(q, at + q.length)) {
      if (at + q.length > node.textContent!.length) break; // lower-casing changed the length
      const range = new Range();
      range.setStart(node, at);
      range.setEnd(node, at + q.length);
      (current?.contains(node) ? currentRanges : ranges).push(range);
    }
  }
  CSS.highlights.set(HIGHLIGHT, new Highlight(...ranges));
  CSS.highlights.set(`${HIGHLIGHT}-current`, new Highlight(...currentRanges));
  return currentRanges[0] ?? null;
}

export function useConversationSearch(options: {
  turns: Ref<GroupedTurn[]>;
  root: Ref<HTMLElement | null>;
  isExpanded: (key: string) => boolean;
  /** Opens and scrolls to a match, and returns its element. */
  reveal: (match: SearchMatch) => Promise<Element | null>;
  /** Brings the word itself into view: its message can be longer than the window. */
  scrollToMatch?: (range: Range) => void;
}) {
  const query = ref('');
  const applied = ref('');
  const isOpen = ref(false);
  const currentIndex = ref(-1); // -1: nothing visited yet
  let currentElement: Element | null = null;

  const matches = computed(() => (isOpen.value ? searchTurns(options.turns.value, applied.value) : []));
  const totalMatches = computed(() => matches.value.length);
  const currentMatchDisplay = computed(() => Math.min(currentIndex.value, totalMatches.value - 1) + 1);
  const closedMatches = computed(
    () => matches.value.filter((m) => !m.alwaysVisible && !options.isExpanded(m.turnKey)).length,
  );

  const paint = () => highlight(options.root.value, isOpen.value ? applied.value : '', currentElement);

  let timer: ReturnType<typeof setTimeout> | undefined;
  function apply() {
    clearTimeout(timer);
    if (applied.value === query.value) return;
    applied.value = query.value;
    currentIndex.value = -1;
    currentElement = null;
  }
  watch(query, () => {
    clearTimeout(timer);
    timer = setTimeout(apply, 200);
  });
  watch([matches, closedMatches], () => { paint(); }, { flush: 'post' });

  async function move(step: 1 | -1) {
    apply(); // Enter right after typing searches for what was typed
    const total = totalMatches.value;
    if (total === 0) return;
    const from = currentIndex.value < 0 && step < 0 ? 0 : currentIndex.value;
    currentIndex.value = (from + step + total) % total;
    currentElement = await options.reveal(matches.value[currentIndex.value]);
    const range = paint();
    if (range) options.scrollToMatch?.(range);
  }

  function close() {
    isOpen.value = false;
    query.value = '';
    apply();
    paint();
  }

  onScopeDispose(() => {
    clearTimeout(timer);
    highlight(null, '', null);
  });

  return {
    query,
    /** False while typing: the counts still belong to the text before. */
    upToDate: computed(() => query.value === applied.value),
    isOpen,
    totalMatches,
    currentMatchDisplay,
    closedMatches,
    open: () => { isOpen.value = true; },
    close,
    goNext: () => move(1),
    goPrev: () => move(-1),
  };
}
