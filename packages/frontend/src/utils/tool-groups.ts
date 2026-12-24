import type { ToolStatsRow } from '../types';

export interface ToolGroup {
  name: string;
  total: number;
  failure: number;
  /** The server's tools; empty for a tool that is not part of an MCP server. */
  tools: ToolGroup[];
}

/** "claude_ai_Google_Calendar" → "Google Calendar" */
function serverLabel(server: string): string {
  return server.replace(/^(claude_ai|plugin)_/, '').replace(/_/g, ' ');
}

/** Puts the tools of each MCP server (`mcp__server__tool`) into one group. */
export function groupTools(rows: ToolStatsRow[]): ToolGroup[] {
  const groups = new Map<string, ToolGroup>();
  for (const { name, total, failure } of rows) {
    const mcp = name.match(/^mcp__(.+?)__(.+)$/);
    if (!mcp) {
      groups.set(name, { name, total, failure, tools: [] });
      continue;
    }
    const key = `mcp__${mcp[1]}`;
    if (!groups.has(key)) groups.set(key, { name: serverLabel(mcp[1]), total: 0, failure: 0, tools: [] });
    const group = groups.get(key)!;
    group.total += total;
    group.failure += failure;
    group.tools.push({ name: mcp[2], total, failure, tools: [] });
  }
  for (const group of groups.values()) group.tools.sort((a, b) => b.total - a.total);
  return [...groups.values()];
}
