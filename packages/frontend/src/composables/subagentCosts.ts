import type { InjectionKey, Ref } from 'vue';

/** Cost of each sub-agent of the open conversation, by the sub-agent's conversation id. */
export const SUBAGENT_COSTS: InjectionKey<Ref<Record<string, number>>> = Symbol('subagent-costs');
