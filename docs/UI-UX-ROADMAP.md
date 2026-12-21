# UI/UX roadmap · desktop and CLI

Resume here after review 27 (2026-12-21). **Start with P0**: exercise interrupted sends on a local fixture and check
what the user can recover. Then work through the remaining desktop (D), CLI (C) and shared (S) checks. Record each
result with the version, platform and evidence. A check is not a request to add a feature. Keep the comparison IDs
stable; the original captures are local, not a dependency of this roadmap.

Keep the small footprint and the paper-like desktop in [DESIGN.md](../desktop/DESIGN.md). Prioritize preserving
work, readable answers and honest cost receipts over decoration. Compare first-run guidance, keyboard navigation and
recovery against other harnesses on the same tasks, not screenshots alone. See [project goals](../ROADMAP.md).

## Accepted comparisons

Each row lists the comparisons in ID order. These are 73 decisions, not 73 individual test cases.

| Release | IDs | Changes |
|---|---|---|
| 0.6.0 | A01–A05 | Start page, many attachments, command menu, draft preservation, Shift+Enter |
| | A06–A10 | Missing file, queued message, queued text recovery, model selection, search reset |
| | A11–A16 | Reading and code, receipt, switching review lines, resuming drafts, split diff, progress |
| | A17–A22 | Whole-file search, nested Escape, work panel, terminal search, subagent hierarchy, reduced motion |
| | A23–A30 | Appearance, typography, spending details, General, Privacy & spend, Providers, Tools & plugins, About |
| | A31–A36 | Zen welcome, provider setup, empty login search, 80-column model list, empty model search, spaced paths |
| | A37–A40 | Local Markdown links, recovery after errors, working and editing states in Cockpit |
| 0.7.0 | N41–N45 | Start page, command selection, search scope handoff, stale hits, failed searches |
| | N46–N52 | Cap validation, cap removal, picker layout, Plan, Loopback, Servers, endpoint validation |
| | N53–N58 | Markdown tables in both clients, code wrapping, copy failure, sidebar actions, plan receipts, reversible folding |
| | N59–N64 | Side draft docking and close protection, narrow diff layout, next unreviewed, progress recall, diff retry |
| | N65–N69 | Approval scope, Zen paths, CLI Markdown, compact receipts, grapheme editing |
| | N70–N73 | Resume guidance, empty search hints, Cockpit status, short split panes |

## Remaining checks

Review 27 counted 118 outstanding items, grouped below. The starting point is 0.7.0, not the older review checkout.

- [ ] **P0 · Interruption.** Exit mid-send; check queue ordering across crashes, simultaneous provider failures and
  pasted images still in flight when switching threads.
- [ ] **D1 · Art direction.** Assess every screen in grayscale, disabled and pressed combinations, radii and shadows,
  and each accent against each background.
- [ ] **D2 · Composer.** Native drag overlay and picture selection, partial multi-file paste order, arbitrary undo,
  long drafts and overlapping menus at every size.
- [ ] **D3 · Reading.** Long answers, high-rate streaming stability, cross-platform MathML, selection across folded
  turns and opening code in a real editor.
- [ ] **D4 · Navigation.** Hundreds of chats, duplicate and nested folders, simultaneous group updates, native context
  menu order and persistent pinned chats.
- [ ] **D5 · Models.** Effort levels per route, offline refresh, changing prices, pinned-route comparison and identical
  IDs across resellers.
- [ ] **D6 · Review.** Large diffs, renames and binary transitions, generated-only diffs, external edits during
  confirmation, stage/revert outcomes, comments across revisions, collapsed-file search and word-level colours.
- [ ] **D7 · Work.** Stop a native terminal, exit or lose its folder, platform clipboard shortcuts, ANSI palettes,
  flooded output, agent details and back, agent failure and cancellation, concurrent attention, PR check failures
  and minimum width across tabs.
- [ ] **D8 · Settings.** Zoom and fonts, auto-compact thresholds, failed routing saves, data policy, key validation,
  usage configuration, MCP and hook edits, plugin import and enable, date ranges, extreme amounts and empty accounts.
- [ ] **D9 · Motion.** Hover and press timing, dialog and menu exits, rapid sidebar reorders, streaming frames,
  copy feedback, error reveal, completion transitions, competing motion and idle CPU/animation budget.
- [ ] **C1 · Welcome.** No configured provider, fresh onboarding and alternative mark alignments.
- [ ] **C2 · Transcript.** Long tables, nested lists, long commands, all tools expanded and screen-reader use.
- [ ] **C3 · Cockpit.** Switch designs mid-scroll, wide empty dashboard alternatives and long-run metric accuracy.
- [ ] **C4 · Pickers.** Mixed mouse and keyboard navigation, minimum-width forms, long provider filters and model
  disambiguation in very short panes.
- [ ] **C5 · Writing.** Image visibility, paste expansion, word-wise Vim movement across combined characters,
  cursor styles and keyboard protocols.
- [ ] **C6 · Working.** Prolonged waits, retry types, resuming stopped tools, queue permutations and parallel approvals.
- [ ] **S1 · Receipts.** Combined change and verification report; exact paid totals with mixed price sources.
- [ ] **S3 · Continuity.** Handoffs both ways with directory and effort intact, last task, concurrent edits and an
  explicit CLI-to-desktop shortcut.
- [ ] **S4 · Recovery.** Exit during provider wait, crash while editing, scroll position after closing a core and
  failed sends with partial attachments.
- [ ] **S5 · Empty and error states.** First launch; no projects, provider, terminal, conversations or usage;
  expired login, rate limit, offline, unavailable model, update failure, failed verification and interrupted work.
- [ ] **Sign-off.** Native packaging, cross-harness measurements, CPU and memory profiles, manual screen-reader pass,
  independent frame review and native desktop competitor sessions. Record release smoke tests separately.

## Blocked or deliberately excluded

The 14 environment-dependent checks need native accounts or downloads (login/expiry/logout, update and restart,
permissions and notifications), physical refresh rates, and **C7** coverage in macOS Terminal, iTerm2, Ghostty,
Warp, VS Code, Windows Terminal, tmux, SSH, different fonts and a physical Linux display.

The 19 ideas not advised in review 27:

- Keep the editorial layout: no floating command surface or auto-hiding cost figures while drafting.
- **D5 / S2:** don't infer quality, cheapest route or locality. No quality or value ranking, speed prediction or
  automatic route switching without fresh model-specific evidence. Loopback is an address, not a privacy guarantee.
- Protect readability, predictability and footprint: no extra CLI designs, decorative dashboards, new paid requests,
  automatic provider changes, ambient animation, decorative gradients, always-visible secondary actions, heavy
  dependencies, onboarding carousel or unverified scores.

## Evidence and next verification

Review 27 recorded 85 baseline, 105 newly implemented and 106 sampled checklist items. The Rust suite, 28 terminal
layout samples (Zen and Cockpit, light and dark, seven sizes from 40×12 to 220×60), and 36 automated accessibility
scans are not exhaustive native QA. Use `cargo test --locked`, build `desktop` with `npm ci` and `npm run build`,
then serve `desktop/dist` locally. Run [workflows](../desktop/review/workflows.cjs) and
[journeys](../desktop/review/journeys.cjs) in Chromium and WebKit with the fixture bridge. No model is needed.
Record build metrics in the [changelog](../CHANGELOG.md) and keep live provider testing separate.
