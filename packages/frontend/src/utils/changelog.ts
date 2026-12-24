export interface Feature {
  name: string;
  title: string;
  text: string;
}

export interface Release {
  /** "3.9.0", or "Unreleased" */
  version: string;
  /** Everything under the heading, as Markdown */
  body: string;
  /** Written as "- **Name**: Title. Text." and shown with a picture */
  features: Feature[];
  /** The other new things */
  added: string[];
  fixed: string[];
}

function bullets(body: string, heading: string): string[] {
  const part = body.split(/^### /m).find((p) => p.startsWith(`${heading}\n`)) ?? '';
  return part.split('\n').filter((line) => line.startsWith('- ')).map((line) => line.slice(2));
}

export function parseChangelog(text: string): Release[] {
  return text.split(/^## /m).slice(1).map((section) => {
    const end = section.indexOf('\n');
    const body = section.slice(end + 1).trim();
    const features: Feature[] = [];
    const added: string[] = [];
    for (const line of bullets(body, 'New')) {
      const [, name, title, rest] = line.match(/^\*\*(.+?)\*\*: (.+?\.)(?: (.*))?$/) ?? [];
      if (name) features.push({ name, title, text: rest ?? '' });
      else added.push(line);
    }
    return { version: section.slice(0, end).trim().replace(/^v/, ''), body, features, added, fixed: bullets(body, 'Fixed') };
  });
}

/** "Costs by project" → "costs-by-project", the name of its pictures */
export const pictureName = (feature: string) => feature.toLowerCase().replace(/[^a-z0-9]+/g, '-');
