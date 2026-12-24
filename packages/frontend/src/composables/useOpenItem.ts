import { computed, inject, provide, reactive, ref, type InjectionKey } from 'vue';

const OPEN_ITEMS: InjectionKey<Map<string, boolean>> = Symbol('open-items');

/**
 * Which tool calls, thinking blocks and notes of a conversation are open. Kept above the
 * cards, so search and "Next failure" can open them and live updates don't close them.
 */
export function provideOpenItems(): Map<string, boolean> {
  const items = reactive(new Map<string, boolean>());
  provide(OPEN_ITEMS, items);
  return items;
}

/** Open state of one item; `fallback` applies until something opens or closes it. */
export function useOpenItem(id: () => string, fallback: () => boolean = () => false) {
  const items = useOpenItems();
  return computed({
    get: () => items.get(id()) ?? fallback(),
    set: (open: boolean) => { items.set(id(), open); },
  });
}

export function useOpenItems(): Map<string, boolean> {
  return inject(OPEN_ITEMS, () => reactive(new Map<string, boolean>()), true);
}

const TOOL_CALL_ID: InjectionKey<() => string> = Symbol('tool-call-id');

export const provideToolCallId = (id: () => string): void => provide(TOOL_CALL_ID, id);

/** Whether the long texts of a tool call are shown in full; search sets it to reach a hidden match. */
export function useShowAll() {
  const id = inject(TOOL_CALL_ID, null);
  return id ? useOpenItem(() => showAllKey(id())) : ref(false);
}
export const showAllKey = (toolCallId: string): string => `${toolCallId}:all`;
