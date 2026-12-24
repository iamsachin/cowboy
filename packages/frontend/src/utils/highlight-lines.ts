/**
 * Splits highlight.js output into lines, closing and reopening the spans that run over a line end,
 * so every line can sit next to its own number.
 */
export function splitHighlighted(html: string): string[] {
  let open: string[] = [];
  return html.split('\n').map((line) => {
    const start = open.join('');
    for (const [tag] of line.matchAll(/<span[^>]*>|<\/span>/g)) {
      if (tag === '</span>') open = open.slice(0, -1);
      else open = [...open, tag];
    }
    return start + line + '</span>'.repeat(open.length);
  });
}
