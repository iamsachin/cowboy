# Changelog

## Unreleased

### Fixed

- Messages you type while Claude is working are no longer missing from conversations, search and counts. Those in logs that still exist are added
- The activity by hour and "Your day" count only what you typed, not notices, summaries or messages from other agents
- Projects with a hyphen in their name show the whole name, so `my-app` and `your-app` are no longer both `app`
- Sub-agents are no longer linked to a call in another conversation, and those started by another sub-agent are linked to the call that started them
- Plans keep all their steps when the numbering starts again in each section, and a long plan without steps can't stop the app from reading data
- Replies you interrupted are included in the cost
- Claude's answers are stored as written, including tags such as `<system-reminder>`
- Less work while Claude is running: sub-agent logs are read again only when they change

## v4.2.0

### New

- **Sheriff star**: A sheriff star in the menu bar. A dot shows while Claude is working, and the number next to it is how much of the 5-hour limit is used. In Settings, under General, you can choose a percentage, a bar or nothing.
- The menu bar panel starts with your limits; the cost of today is no longer at the top
- "Your day" in the panel counts the messages you sent instead of changed files, which missed every change made by a command

### Fixed

- Selected options in Settings, the current page number and the "Starred" filter are easier to see in dark mode
- "Files changed" in a conversation says that files changed by commands aren't listed

## v4.1.0

### New

- **What Claude reads**: What Claude reads in each project. Memory lists the CLAUDE.md files, rules, memory and skills in order, with their size, and how often each skill is used.
- **Expensive turns**: See why a turn was expensive. A line marks each long break after which Claude had to read everything again, with its extra cost. Analytics adds them up.
- **Find by file**: Find the conversations that changed a file. Type its name in the search, or follow the link under "Files changed".
- **Edit memory**: Edit memory and CLAUDE.md files in Cowboy. It asks before replacing a change that Claude made in the meantime.
- Memory also shows which hooks and MCP servers are active in a project

### Fixed

- A click on the Dock icon shows the window again after you closed it
- Checking for updates no longer hangs for over a minute when one of GitHub's servers doesn't answer
- File paths in your messages are no longer coloured like commands
- The sidebar has more room: the switch for the light and dark theme is in Settings, under General, and the connection only shows when it is lost
- The icons in the collapsed sidebar are larger and further apart

## v4.0.0

Cowboy reads the logs still on your Mac again once after this update.

### New

- **Conversation timeline**: A timeline of the whole conversation. Your questions stand out, failed steps are marked, and one click takes you there.
- **Costs by project**: Costs by project, and when you work. Analytics shows which projects cost the most each week, and your busiest hours.
- **Limits in the menu bar**: Your limits in the menu bar. See how much of the 5-hour and weekly limits is used, and whether it lasts until the reset. Without a status line script that saves the limits, Cowboy shows its own estimate.
- **Several accounts**: Every Claude account in one place. Switch between them under the logo, or see them combined with the cost of each. The tabs appear once your logs hold a second account.
- A new look for the window, the menu bar panel, conversations, analytics, memory and settings
- A page for every project, with its cost, conversations and memory files
- Hide the projects you don't need
- Star conversations to find them again
- Get an alert when you near your monthly budget
- Search across whole conversations
- Export lists as CSV
- Continue a conversation with one command

### Fixed

- Tokens and costs count on the day they were used. Expect the totals of single days to change
- Sub-agent costs are no longer counted twice in lists
- Compactions show the right time and sizes

## v3.9.0

- Add an update window with the release notes, download progress and the Homebrew command
- Check for updates when Cowboy opens and once a day while it runs

## v3.8.1

- Add prices for Claude Opus 5.6, Sonnet 5.6, and Mythos 5, 5.1 and 5.2. Usage already recorded for these models is now included in your totals

## v3.8.0

- Install updates from inside the app: "Check for updates" now offers "Install and restart"

## v3.7.0

Cowboy re-reads the logs still on your Mac once after this update.

- Fix costs: models newer than Claude 4.6 were counted as $0, 1-hour cache writes were priced too low, and messages copied into resumed sessions were counted twice. Expect your totals to change
- Fix missing content: text and tool calls were dropped from messages that Claude Code logs in several parts
- Warn on Overview when usage has no known price
- Add "Check for updates" to Settings and the Cowboy menu
- Add a usage card with the current 5-hour window, its pace, and an optional monthly budget
- Show the session titles set by you or Claude Code
- Fix the log folder and on/off switch in Settings being ignored
- Explain the problem and quit when port 8123 is already in use
- Remove the port setting, which broke the app when changed, and Remote Sync, which never worked

## v3.6.0

- Add Memory page: browse each project's Claude Code memory notes, with rendered Markdown and clickable links between notes
- Add AskUserQuestion viewer showing each question, its options, and the chosen answer
- Add WebFetch viewer showing the URL, prompt, and rendered result
- Add Grep and Glob viewer showing the pattern, search settings, and matches

## v3.5.4

- Fix UTF-8 boundary panic in conversation search — searches matching text near box-drawing characters (or other multi-byte codepoints) no longer crash the backend, which was cascading into empty search results and `Overview fetch failed: 500`
- Refresh sub-agent overview chips to DaisyUI `badge-soft` variants for a calmer, theme-tuned palette

## v3.5.3

- Fix release signing: `.app` bundle is now notarized and stapled before DMG creation, eliminating the `xattr -d com.apple.quarantine` workaround Homebrew users previously needed on first launch
- Fix release signing: DMG is now codesigned (previously unsigned, which caused Gatekeeper `spctl` rejection on download)

## v3.5.2

- Add sub-agent overview chip strip to conversation detail page
- Show parallel sub-agents as visually grouped in the timeline
- Status-aware timeline icons with pulse for running sub-agents
- Inline cost and confidence dot on sub-agent cards
- Three-state (pending / active / ghost) sub-agent summary card
- Primary / All / Sub-agents facet on the conversation browser
- Extend conversation search to query sub-agent summaries (FTS5)
- Top sub-agent conversations widget on the overview page
- Cmd+K command palette jump to sub-agents
- Stream sub-agent summary updates via new tool_call:changed websocket event
- Soften chip colors on the sub-agent overview strip

## v3.5.1

- Sort tray panel conversations by last updated time instead of creation time
- Fix text overflow for long unbroken strings (long URLs, repeated characters) in tray conversation list

## v3.5.0

- Add system tray panel: left-click cowboy icon to see current conversation with tabbed multi-conversation support
- Fix auto-scroll losing bottom during rapid streaming — intent-based tracking only scrolls when user is at bottom
- Fix timeline panel overlapping conversation content on narrow viewports with dynamic width adjustment

## v3.4.2

- Move orphaned skill definition system messages inline next to the skill tool call that used them
- Fix scroll tracker late-binding ref — auto-scroll, scroll position preservation, and new messages pill now work correctly

## v3.4.1

- Make timeline sidebar panel width responsive to container (clamps 180-260px based on available space)

## v3.4.0

- Remove Agents nav item, page, route, command palette entry, and composable (redundant with Overview)
- Show subagent entries in conversation timeline with clickable expand-and-scroll
- Use command args as conversation title (pass 0 in title derivation)
- Move title to first column in overview and browser tables
- Hide agent and project columns for subagent rows
- Add active conversations widget to overview, remove tips, make chart taller
- Hide image-only entries from conversation timeline
- Move tool call cost/token info to right side of each row
- Fix conversation detail badges: remove skill pill, reorder project first, align icons, fix export
- Fix scroll-margin-top for tool call elements under sticky header
- Fix title persistence on re-ingestion (only set when existing title is NULL)
- Native save dialog for exports, fix icon alignment, fix UTF-8 truncation panic
- Animated token decimals, thinner chart lines, 20s polling, timeline polish
- Fix theme toggle hover background
- Center timeline panel and align top with title card
- Improve usage chart visibility with theme-aware colors in dark/light modes

## v3.3.0

- Convert token rate chart into always-visible card pinned at bottom of nav sidebar
- Include token usage speed (input/output per min) in the nav card
- Remove "Show live usage" toggle from navigation
- Show skill name in tool call title (e.g., "Skill: clara-knowledge") and display only args
- Fix "unknown" status badges on tool calls — properly detect success/pending/error
- Center timeline connector line and align timeline panel top with title card

## v3.2.2

- Add rounded corners and right margin to timeline panel for floating card appearance
- Fix white connector line in timeline on light theme

## v3.2.1

- Animate new messages with smooth slide-up TransitionGroup instead of abrupt shift
- Fix timeline to be full-height with scroll position indicator
- Fix light theme markdown legibility by removing no-op :deep() selectors from global CSS
- Fix timeline connector line artifact in light mode

## v3.2.0

- Remove Plans feature from navigation, router, command palette, and all frontend code
- Auto-expand last tool call in assistant group when no text follows it
- Colorize markdown content: headings, bold, inline code, links, and list markers get distinct colors
- Reduce markdown font size and tighten spacing for better density

## v3.1.14

- Fix markdown rendering in conversation view (lists, tables, headings, blockquotes, HR all broken)
- Remove invalid `:deep()` pseudo-class from unscoped CSS — Tailwind v4 preflight resets were winning
- Improve table styling with full width, header backgrounds, and alternating row colors
- Add nested list style variants (circle, square)
- Auto-expand last assistant group when new groups arrive during streaming

## v3.1.13

- Emit WebSocket events per-file instead of batching until ingestion completes
- Selective analytics fetch: conversation:changed only refetches overview stats (~67% fewer API calls)
- Reduce conversation detail debounce from 500ms to 150ms for faster live updates
- Incremental JSONL parsing via byte offset tracking (O(new) vs O(all))
- Decouple stale conversation marking to 60s periodic timer
- Net best-case latency improvement from ~1.5s to ~1.15s

## v3.1.12

- Add macOS code signing with hardened runtime to release process
- Add Apple notarization and ticket stapling for DMG releases
- Add signing environment variable validation to release script
- Document required signing/notarization environment variables in release skill
- Add security rules to prevent committing sensitive credentials

## v3.1.11

- Derive conversation titles from slash command arguments instead of raw skill text
- Highlight slash command names in chat messages
- Make title derivation /clear-aware (use first user message after last /clear)
- Strip image file paths and `[Image #N]` references from conversation titles
- Add animated number transitions to KPI cards on overview page
- Hide model badge for synthetic and unknown marker strings
- Hide last message preview when assistant group card is expanded
- Fix content centering when timeline sidebar is open
- Add dynamic right margin to prevent timeline sidebar overlap
- Use round legend indicators in chart tooltips

## v3.1.10

- Fix token rate speed display to show current minute value instead of stale data
- Make chart legend indicators rounded (circles) instead of squares across all charts

## v3.1.9

- Move skill indicator pill into metadata row (alongside Agent, Model, Project)
- Fix timeline sidebar compressing main content width — now overlays instead
- Fix activity heatmap tooltip clipped by card overflow

## v3.1.8

- Fix activity heatmap colors invisible/broken on both dark (forest) and light (emerald) themes
- Replace broken DaisyUI v4 CSS variable references with explicit theme-aware color definitions

## v3.1.7

- Fix conversation titles showing raw skill definition text when conversation starts with a skill invocation
- Add skill invocation badge (with skill name) to conversation detail header

## v3.1.6

- Switch to native macOS title bar for reliable window dragging
- Remove custom overlay drag region and reduce top padding on all pages

## v3.1.5

- Fix window dragging: add missing `core:window:allow-start-dragging` Tauri capability permission

## v3.1.4

- Fix "Refresh All Data" not re-ingesting files (ingestion cache wasn't cleared)
- Fix "Clear All Data" not clearing ingestion cache, causing subsequent refreshes to skip all files

## v3.1.3

- Add progress bar and error display for "Refresh All Data" on Settings page
- Show file ingestion progress with real-time count updates
- Display error alerts when data refresh fails
- Fix window drag z-index conflict

## v3.1.2

- Extract plans only from Claude Code plan mode (EnterPlanMode/ExitPlanMode) instead of heuristic pattern matching
- Remove hover tooltip on live connection status indicator
- Fix token rate chart showing negative Y axis values

## v3.1.1

- Fix production bundle: app now works when launched from /Applications
- Add CORS headers for Tauri webview origin (tauri://localhost)
- Route all frontend API calls through API_BASE for production builds
- Fix TypeScript build errors (Chart.js animation types, prop types)
- Fix release script to produce .app and .dmg bundles

## v3.1.0

- Add light/dark theme toggle in sidebar
- Add top conversations widget to Overview page
- Move live token rate indicator to bottom of left nav
- Fix subagent card "Open full conversation" link navigation
- Add token breakdown popover and expandable item components
- Enhance subagent summary cards with two-level expansion
- Add release script and release skill for local builds
- Add install instructions to README (Homebrew + manual with xattr)
