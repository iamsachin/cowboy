// ── Subagent Types ──────────────────────────────────────────────────

export interface SubagentSummary {
  toolBreakdown: Record<string, number>;
  filesTouched: string[];
  totalToolCalls: number;
  status: 'success' | 'error' | 'interrupted';
  durationMs: number;
  inputTokens: number;
  outputTokens: number;
  lastError: string | null;
  matchConfidence: 'high' | 'medium' | 'low';
}

export interface HealthResponse {
  status: 'ok' | 'error';
  timestamp: string;
  database: 'connected' | 'disconnected' | 'error';
}

export interface OverviewStats {
  totalTokens: number;
  totalInput: number;
  totalOutput: number;
  totalCacheRead: number;
  totalCacheCreation: number;
  estimatedCost: number;
  totalSavings: number;
  unpricedModels: string[];
  conversationCount: number;
  activeDays: number;
  trends: {
    tokensTrend: number | null;
    costTrend: number | null;
    conversationsTrend: number | null;
    activeDaysTrend: number | null;
  };
}

export interface UsageWindowResponse {
  current: { start: string; end: string; tokens: number; cost: number } | null;
  /** Cost so far in the current window, every 5 minutes with use */
  points: { at: string; cost: number }[];
  peakCost: number;
  monthCost: number;
}

export interface AgentStep {
  name: string;
  /** What the step is about: a description, path, search or address */
  detail: string | null;
  at: string;
  /** Null while it is still going */
  status: string | null;
}

export interface RunningChat {
  id: string;
  /** Newest first */
  steps: AgentStep[];
  /** Set when the last message is an answer without further steps */
  answeredAt: string | null;
  lastAt: string | null;
}

export interface UsageLimit {
  group: 'session' | 'weekly';
  /** The model it is for; null for all models */
  name: string | null;
  percent: number;
  resetsAt: string;
}

export interface LimitsResponse {
  /** Empty when no status line script saves them */
  limits: UsageLimit[];
  updatedAt: string | null;
}

export interface TodayResponse {
  projects: { project: string; runs: { start: string; end: string }[] }[];
  /** Longest stretch an agent worked without the user writing or answering */
  longestRunMs: number;
  /** Messages the user wrote */
  messages: number;
  commands: number;
  commandsFailed: number;
  /** Average cost by this time of day, over the days with use in the last 30 days */
  usualCost: number | null;
  running: RunningChat[];
}

export interface TimeSeriesPoint {
  period: string;
  inputTokens: number;
  outputTokens: number;
  cacheReadTokens: number;
  cacheCreationTokens: number;
  cost: number;
  conversationCount: number;
}

export interface ConversationRow {
  id: string;
  date: string;
  agent: string;
  title: string | null;
  project: string | null;
  model: string | null;
  inputTokens: number;
  outputTokens: number;
  cacheReadTokens: number;
  cacheCreationTokens: number;
  cost: number | null;
  savings: number | null;
  isActive?: boolean;
  hasCompaction?: boolean;
  starred?: boolean;
  account?: string | null;
  parentConversationId?: string | null;
  parentTitle?: string | null;
  children?: ConversationRow[];
}

export interface ConversationListResponse {
  rows: ConversationRow[];
  total: number;
  page: number;
  limit: number;
}

export interface TopSubagentConversationRow {
  conversationId: string;
  title: string | null;
  subagentCount: number;
  successCount: number;
  errorCount: number;
  interruptedCount: number;
}

export interface MessageRow {
  id: string;
  role: string;
  content: string | null;
  thinking: string | null;
  createdAt: string;
  model: string | null;
}

export interface ToolCallRow {
  id: string;
  messageId: string;
  name: string;
  input: unknown;
  output: unknown;
  status: string | null;
  duration: number | null;
  createdAt: string;
  subagentConversationId?: string | null;
  subagentSummary?: SubagentSummary | null;
  subagentLinkAttempted: boolean;
}

export interface MessageTokenUsage {
  inputTokens: number;
  outputTokens: number;
  cacheReadTokens: number;
  cacheCreationTokens: number;
  cost: number | null;
  /** The part of `cost` for what Claude wrote. */
  outputCost: number | null;
}

/** A request for which Claude had to read a large part of the conversation again at the full price. */
export interface Reread {
  messageId: string | null;
  at: string;
  /** When the request before was made. */
  previousAt: string;
  reason: 'break' | 'model' | 'unknown';
  gapMinutes: number;
  /** How long the conversation stayed ready: 5 or 60 minutes. */
  cacheMinutes: number;
  tokens: number;
  cost: number | null;
  /** What the same tokens cost when they are still ready. */
  cachedCost: number | null;
}

export interface CompactionEvent {
  id: string;
  timestamp: string;
  summary: string | null;
  tokensBefore: number | null;
  tokensAfter: number | null;
}

export interface ConversationDetailResponse {
  conversation: {
    id: string;
    agent: string;
    project: string | null;
    title: string | null;
    createdAt: string;
    updatedAt: string;
    model: string | null;
    firstMessageAt?: string;
    lastMessageAt?: string;
    parentConversationId?: string | null;
    parentTitle?: string | null;
    isActive?: boolean;
    starred?: boolean;
  };
  messages: MessageRow[];
  toolCalls: ToolCallRow[];
  tokenSummary: {
    inputTokens: number;
    outputTokens: number;
    cacheReadTokens: number;
    cacheCreationTokens: number;
    cost: number | null;
    savings: number | null;
  };
  tokenUsageByMessage: Record<string, MessageTokenUsage>;
  compactionEvents?: CompactionEvent[];
  /** Cost of each sub-agent this conversation started, by its conversation id. */
  subagentCosts?: Record<string, number>;
  rereads?: Reread[];
}

export interface ModelDistributionEntry {
  model: string;
  count: number;
  totalTokens: number;
}

/** What a conversation, with its sub-agents, changed in one file. */
export interface FileChange {
  path: string;
  edits: number;
  added: number;
  removed: number;
}

export interface SearchConversationRow extends ConversationRow {
  snippet: string | null;
  files: FileChange[];
}

export interface SearchConversationListResponse {
  rows: SearchConversationRow[];
  total: number;
  page: number;
  limit: number;
  query: string;
}

export interface ToolStatsRow {
  name: string;
  total: number;
  success: number;
  failure: number;
  unknown: number;
  rejected: number;
  avgDuration: number | null;
  p95Duration: number | null;
}
export type ToolStatsResponse = ToolStatsRow[];

export interface HeatmapDay {
  date: string;
  count: number;
}

export interface HourCount {
  /** 0 is Sunday, as in `Date.getDay()` */
  weekday: number;
  hour: number;
  count: number;
}

export interface ProjectCostPoint {
  period: string;
  project: string;
  cost: number;
}

export interface ProjectModelEntry {
  model: string;
  count: number;
}

export interface ProjectStatsRow {
  project: string;
  conversationCount: number;
  lastActive: string;
  totalTokens: number;
  totalCost: number;
  totalInput: number;
  totalOutput: number;
  totalCacheRead: number;
  totalCacheCreation: number;
  topModels: ProjectModelEntry[];
}

// ── Token Rate Types ────────────────────────────────────────────────

export interface TokenRatePoint {
  minute: string;        // e.g. "2026-03-10T14:23"
  inputTokens: number;
  outputTokens: number;
}

