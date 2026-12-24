import { computed, ref } from 'vue';
import changelog from '../../../../CHANGELOG.md?raw';
import { parseChangelog, pictureName } from '../utils/changelog';

/** The name of the section in Settings */
export const WHATS_NEW = "What's new";

const STORAGE_KEY = 'whats-new-seen';

const pictures = import.meta.glob<string>('../whats-new/*.webp', { eager: true, query: '?url', import: 'default' });
export const pictureOf = (feature: string, dark: boolean): string | undefined =>
  pictures[`../whats-new/${pictureName(feature)}-${dark ? 'dark' : 'light'}.webp`];

const releases = parseChangelog(changelog);
/** The version this build is */
const latest = releases[0];
/** The newest version with pictures; not the latest one after a release with fixes only */
const featured = releases.find((r) => r.features.length > 0);

const seen = ref(localStorage.getItem(STORAGE_KEY));

function markSeen(): void {
  seen.value = latest.version;
  localStorage.setItem(STORAGE_KEY, latest.version);
}

// Nothing stored yet: a fresh install, for which nothing is "new". Every version before this
// feature stored the theme when it started, so an update always finds something.
if (seen.value === null && localStorage.length === 0) markSeen();

/** After an update to a version with pictures, until it is opened or closed */
const hasNews = computed(() => latest === featured && seen.value !== latest.version);

export function useWhatsNew() {
  return { releases, latest, featured, hasNews, markSeen };
}
