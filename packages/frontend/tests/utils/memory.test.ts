import { describe, it, expect } from 'vitest';
import { parseFrontmatter, linkWikilinks, resolveMemoryLink, projectLabel } from '../../src/utils/memory';
import { renderMarkdown } from '../../src/utils/render-markdown';

const files = [
  { name: 'MEMORY.md', content: '- [Ask](feedback_ask.md)' },
  { name: 'feedback_ask.md', content: '---\nname: ask-interactively\nmetadata:\n  type: feedback\n---\nBody [[MEMORY]]' },
];

describe('memory utils', () => {
  it('parses and flattens frontmatter', () => {
    const { meta, body } = parseFrontmatter(files[1].content);
    expect(meta).toEqual([['name', 'ask-interactively'], ['type', 'feedback']]);
    expect(body).toBe('Body [[MEMORY]]');
  });

  it('leaves content without frontmatter alone', () => {
    expect(parseFrontmatter('hi')).toEqual({ meta: [], body: 'hi' });
  });

  it('converts wikilinks to markdown links', () => {
    expect(linkWikilinks('see [[my note]]')).toBe('see [my note](my%20note)');
  });

  it('resolves by filename, stem, and frontmatter name', () => {
    expect(resolveMemoryLink('feedback_ask.md', files)?.name).toBe('feedback_ask.md');
    expect(resolveMemoryLink('MEMORY', files)?.name).toBe('MEMORY.md');
    expect(resolveMemoryLink('ask-interactively', files)?.name).toBe('feedback_ask.md');
    expect(resolveMemoryLink('nope', files)).toBeUndefined();
  });

  it('opens wikilinks with special characters after markdown rendering', () => {
    for (const name of ['Foo (draft)', '100% done', 'café']) {
      const el = document.createElement('div');
      el.innerHTML = renderMarkdown(linkWikilinks(`[[${name}]]`), true);
      expect(el.textContent?.trim()).toBe(name);
      const href = el.querySelector('a')!.getAttribute('href')!;
      expect(resolveMemoryLink(href, [{ name: `${name}.md`, content: '' }])?.name).toBe(`${name}.md`);
    }
    expect(resolveMemoryLink('50%', files)).toBeUndefined();
    expect(resolveMemoryLink('%ff', files)).toBeUndefined();
  });

  it('strips the home prefix from project dirs', () => {
    expect(projectLabel('-Users-me-Desktop-learn-cowboy')).toBe('Desktop-learn-cowboy');
    expect(projectLabel('-tmp-x')).toBe('-tmp-x');
  });
});
