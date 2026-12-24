import { ref } from 'vue';

const now = ref(Date.now());
setInterval(() => { now.value = Date.now(); }, 30_000);

/** The current time, refreshed every 30 seconds, for labels such as "12m". */
export function useNow() {
  return now;
}
