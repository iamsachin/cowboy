import { describe, it, expect } from 'vitest';
import { splitHighlighted } from '../../src/utils/highlight-lines';

describe('splitHighlighted', () => {
  it('closes and reopens a colour that runs over a line end', () => {
    expect(splitHighlighted('a <span class="hljs-comment">/* one\ntwo */</span> b')).toEqual([
      'a <span class="hljs-comment">/* one</span>',
      '<span class="hljs-comment">two */</span> b',
    ]);
  });
});
