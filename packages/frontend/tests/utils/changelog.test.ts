import { afterEach, describe, expect, it, vi } from 'vitest';
import { parseChangelog, pictureName } from '../../src/utils/changelog';

describe('parseChangelog', () => {
  it('splits a release into features with pictures, other news and fixes', () => {
    const [now, old] = parseChangelog(`# Changelog

## v2.0.0

Read this first.

### New

- **Costs by project**: Costs, by project. See which one costs the most. Each week.
- Star things

### Fixed

- A bug

## v1.0.0

- The first **bold**: version. Yes.
`);
    expect(now).toMatchObject({
      version: '2.0.0',
      features: [{ name: 'Costs by project', title: 'Costs, by project.', text: 'See which one costs the most. Each week.' }],
      added: ['Star things'],
      fixed: ['A bug'],
    });
    expect(old).toMatchObject({ version: '1.0.0', features: [], added: [], fixed: [], body: '- The first **bold**: version. Yes.' });
    expect(pictureName('Costs by project')).toBe('costs-by-project');
  });
});

describe('useWhatsNew', () => {
  const load = async (stored: Record<string, string>) => {
    vi.resetModules();
    localStorage.clear();
    for (const [k, v] of Object.entries(stored)) localStorage.setItem(k, v);
    return import('../../src/composables/useWhatsNew');
  };
  afterEach(() => localStorage.clear());

  it('has a dark and a light picture for every shown feature, four at most', async () => {
    const { useWhatsNew, pictureOf } = await load({});
    const { featured } = useWhatsNew();
    expect(featured!.features.length).toBeLessThanOrEqual(4);
    for (const { name } of featured!.features) {
      expect(pictureOf(name, true), `${name}, dark`).toBeTruthy();
      expect(pictureOf(name, false), `${name}, light`).toBeTruthy();
    }
  });

  it('tells about news after an update, once, and never on a fresh install', async () => {
    expect((await load({})).useWhatsNew().hasNews.value).toBe(false);

    const { hasNews, latest, featured, markSeen } = (await load({ 'theme-preference': 'dark' })).useWhatsNew();
    expect(hasNews.value).toBe(latest === featured);
    markSeen();
    expect(hasNews.value).toBe(false);
    expect((await load({ 'whats-new-seen': latest.version })).useWhatsNew().hasNews.value).toBe(false);
  });
});
