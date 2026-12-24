import { computed } from 'vue';
import { useLiveFetch } from './useLiveFetch';
import { useToast } from './useToast';
import { API_BASE } from '../utils/api-base';

/** Projects left out of lists. Totals still count them. */
export function useHiddenProjects() {
  const { data, error, reload } = useLiveFetch<string[]>(() => '/api/hidden-projects');
  const toast = useToast();

  async function setHidden(project: string, hidden: boolean): Promise<void> {
    try {
      const res = await fetch(`${API_BASE}/api/hidden-projects/${encodeURIComponent(project)}`, { method: hidden ? 'PUT' : 'DELETE' });
      if (!res.ok) throw new Error();
      await reload();
    } catch {
      toast.error(`Couldn't ${hidden ? 'hide' : 'show'} ${project}`, 'Your lists are as they were.', { label: 'Try again', run: () => setHidden(project, hidden) });
    }
  }

  return { hidden: computed(() => data.value ?? []), error, reload, setHidden };
}
