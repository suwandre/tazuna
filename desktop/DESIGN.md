---
name: tazuna desktop
version: 0.1
direction: warm-paper
colors:
  light:
    canvas: "#f6f4ef"
    main: "#fbfaf7"
    sidebar: "#f3f0e9"
    card: "#fffefb"
    field: "#efebe3"
    hover: "#e7e3db"
    selected: "#e0e7e9"
    ink: "#23221e"
    ink-2: "#3f3c35"
    muted: "#5b574f"
    faint: "#69655d"
    line: "#e3ded3"
    line-soft: "#ece8df"
    line-strong: "#d8d2c5"
    accent: "#1d5f86"
    accent-ink: "#174b6b"
    accent-soft: "#e7eced"
    on-accent: "#ffffff"
    live: "#1d5f86"
    live-ink: "#174b6b"
    live-soft: "#e7eced"
    ok: "#347045"
    bad: "#aa4236"
    warn: "#8c5811"
    diff-add: "ok at 9% (on card #edf1eb)"
    diff-del: "bad at 9% (on card #f7ede9)"
    diff-add-word: "ok at 20%"
    diff-del-word: "bad at 20%"
    press: "#dfdacf"
    control: "#857f73"
    key: "card"
    typing: "control at 40% over line-strong (#b7b1a4)"
    term: "card"
    scrim: "#ece7dcb8"
    desk: "#efebe3"
  dark:
    canvas: "#0f0e0c"
    main: "#171613"
    sidebar: "#0c0b0a"
    card: "#1f1e1a"
    field: "#26241f"
    hover: "#2d2b26"
    selected: "#222b30"
    ink: "#f5f1e9"
    ink-2: "#d8d3c9"
    muted: "#aaa499"
    faint: "#9a9489"
    line: "#2c2a25"
    line-soft: "#22211d"
    line-strong: "#3c3933"
    accent: "#86b9db"
    accent-ink: "#a3c8e0"
    accent-soft: "#222627"
    on-accent: "#0e1820"
    live: "#86b9db"
    live-ink: "#a3c8e0"
    live-soft: "#222627"
    ok: "#7cc08f"
    bad: "#e08b7f"
    warn: "#e0b46a"
    diff-add: "ok at 10% (on card #282e26)"
    diff-del: "bad at 10% (on card #322924)"
    diff-add-word: "ok at 18%"
    diff-del-word: "bad at 18%"
    press: "#121110"
    control: "#827d73"
    key: "#38352f"
    typing: "control at 40% over line-strong (#58544d)"
    term: "#11100e"
    scrim: "#060504a6"
    desk: "#090807"
typography:
  ui: { family: "-apple-system, BlinkMacSystemFont, \"Segoe UI\"", fallback: "system-ui, sans-serif", size: 13.5px, line-height: 1.5 }
  ui-windows: { family: "Geist", fallback: "\"Segoe UI\", system-ui, sans-serif" }
  mono: { family: "Geist Mono", fallback: "ui-monospace, monospace", size: 12.5px }
  prose: { family: "Source Serif 4", fallback: "Georgia, serif", size: 15.5px, line-height: 1.62 }
  label: { family: ui, size: 11.5px, weight: 500 }
  number: { family: ui, size: 22px, weight: 600, tracking: -0.02em }
spacing: { unit: 4px, scale: [2, 4, 6, 8, 10, 12, 14, 16, 20, 24, 28, 32] }
radius: { xs: 4px, key: 5px, sm: 6px, md: 7px, lg: 10px, xl: 14px, pill: 999px }
elevation:
  none: none
  composer: { light: "0 1px 2px #2321190d, 0 4px 14px #23211908", dark: "inset 0 1px 0 #ffffff08, 0 10px 30px #00000040" }
  sheet: { light: "0 0 0 1px #2321190a, 0 1px 2px #2321190f, 0 8px 28px #2321190d", dark: "0 0 0 1px #ffffff14, inset 0 1px 0 #ffffff0a, 0 18px 50px #000000b0" }
  pop: { light: "0 2px 6px #2321190f, 0 14px 36px #23211924", dark: "0 0 0 1px #ffffff0f, 0 12px 36px #000000a0", dark-fill: "#23211d" }
layout: { sidebar: 248px (208 to 400), rail: 300px (from 260), terminal: 280px (from 120), reading: 700px, gutter: 28px }
motion: { fast: 120ms, base: 160ms, slow: 200ms, easing: "cubic-bezier(0.2, 0, 0, 1)" }
icons: { set: "Lucide", stroke: 1.5, size: 16px, small: 14px }
---

# tazuna desktop design

Warm paper: a calm, legible workspace for both coding and everyday questions. Chosen 2026-11-15 from five mockups
(`mockups/a.html`). Every UI change follows this file; agents writing UI code read it first.

## Character
- Paper and ink: a warm cream canvas, warm near-black text, one accent: Ai, true ai-iro (藍色; tazuna means "reins"),
  unless the user picks another (design review 13; ai-iro, not indigo, since design review 14, S5 of `mockups/v12.html`).
- One ground for the whole window (2027-01-01, components/Quiet.tsx; Settings › Appearance › Background, `tazuna.ground`): the
  sidebar, the conversation, the work panel, a side chat and the status bar lie on one colour (`[data-quiet]`: #fbfaf7, #100f0d),
  with no sheet, no fill and no rule between them; only what is pressed or read as a piece (the message box, a card, a row under
  the pointer) has a shape. Behind all of it runs one still picture in dots, the reins as folds of cloth. It is clear behind the
  conversation (a mask, 375 px each side of its middle) and a fifth of itself behind the two sides, so every word keeps 4.5:1
  over its strongest dot. Automations stands on it as the conversation does; Review goes from edge to edge, so there it is a
  quarter of itself all over (until 2027-01-01 both had none: they looked like the old window). It is drawn once per size and
  look, never moves, and is data in the page (the content policy takes no `blob:`).
  - What one types or clicks into (the message box, a side chat, a subagent's own conversation, a web page, the terminal) has a
    box; what is only looked at (the sidebar, the card, Work, Subagents) has none, and stands in a haze of the ground's colour.
    The haze ends 12 px beside the conversation (`--haze-l`): with the panel open in a narrow window it lay on the last letters.
  - The sidebar is slim (`Sidebar.tsx` `slim`, the same component and the same parts as the full one, so neither can lack
    something): 42 px of icons, its words while it is pointed at or has the keyboard, what runs and waits as a dot each, a dot
    on Automations for what is new. Where its words lie over the conversation's it is a card, as a menu is (its haze faded their
    first letters). Settings › Appearance › Sidebar: Full is the column of before.
  - "All conversations" (⌘B) is a window in the middle, as Settings is (`ChatsWindow.tsx`; until 2027-01-02 the whole list
    opened in the slim sidebar, and only the same button shut it again: the user). At the top a field that takes what is typed at
    once, the computers and ×; at the left the places (all, the chats, each folder, their projects, what was removed); at the
    right the conversations of the chosen one, a line each: what it does now, its whole title, where it is, when it ran. Enter
    opens the first one found. It shuts on Esc, a press beside it, ×, ⌘B and as a conversation is chosen, and stays for what is
    done to one (a name, a pin, a move, a removal). Its rows, menus and drags are the full sidebar's (`Sidebar.tsx` `win`).
  - The conversation's figures stand under the message box and nowhere else (the user, 2027-01-01: alone in a card at the top
    right they looked empty, and a side chat sent them back to the box anyway). Only while Work stands beside the conversation
    with its Stats do they fold away, for the Stats say all of them, the cache's warmth and Compact too. They fold in 0.18 s and
    the row of the subagents' pill over the box with them, so the conversation glides one way and never jumps.
  - At the right a small card says what the latest message's subagents do, with the files changed over them (from 1300 px beside
    the sidebar); without subagents there is no card. It grows in its place into Work or Subagents, as tall as what is in it.
    Only the tab shown says its name. A side chat is a card
    that grows with the talk; a page and a subagent's conversation take the height. None of them is a column: the conversation
    gives way by what its text is missing and no more (`dockState` in lib/types.ts: not at all from about 1440 px for Work).
    Under a whole page, Review or Automations, they are out of sight, for the ground hides nothing, and come back as they were.
  - A side chat never takes the panel's button away (in every look). The button puts the side chat aside and opens the panel in
    its place; the side chat goes on, its button in the header has a dot and brings it back with what was typed. Only its ×
    ends it, and asks first. Whatever else opens the panel (Changes, a number, All subagents, a terminal) does the same; a page
    the agent opens by itself does not, the side chat stays in front.
  - Stats have no boxes and lose nothing (the user: "i definitely still want to keep the full stats data"): Context first, its
    share, warmth and Compact under it; In, Out, Cost and Calls in two columns, the number largest; then the time to the first
    token, the speed and the share cached per call, drawn in the ground's own dots: a column of dots is a span of calls, its lit
    dots go from the span's least to its most, so no spike is lost, and the field under them fades. Pointing at a column or the
    arrows say its calls and values. Thin lines were tried and looked like the old tiles without their boxes. In "Sheet" they
    are the tiles of before, and "Rows" (Settings › Appearance › Stats) is the same in both.
  - The terminal is a card as wide as the message box, under it; a button makes it as wide as the window. A notice stands over
    the message box then too, not on the terminal's lines.
  - Everything keeps one distance from the window's edge (`rim` in App.tsx, `--rim`): what has a shape starts 20 px in, on the
    line of the Mac's traffic lights, words 30 px, the same at the right; the status bar stands 10 px over the window's foot. At
    28 px the traffic lights stood out to the left of it all. Under 1000 px there is no room for it, nor for the slim sidebar.
  - "Your picture" (lib/ground.ts) puts one's own behind the window: drawn in the same dots (light parts on dark, dark parts on
    light), or as it is, in three strengths (16, 26 and 42% of itself), under the same mask. As it is, it rises from the foot of the
    window and is faint at the top: at 50% all over, the haze round the sidebar and the card stood in it as dark holes. Words keep
    4.5:1 at the strongest, over a white photo on dark and a black one on light. It stays on this computer, 2560 px at most.
  "Plain" is the same without the picture; "Sheet" is the look the next point describes, as it was until 0.40.
- Paper on the desk (design review 10, prototype `mockups/v7.html`): the window is the desk (`desk`); the conversation is one
  sheet on it (`main`, 12 px corners, the `sheet` shadow, 8 px from the window's edges), and so is a side chat or a subagent
  beside it. The sidebar, the work panel and the status bar lie on the desk with no border of their own; the work panel's
  parts are sections apart by a rule, not cards.
- Dark is sumi, ink (design review 55, idea A, beside seven other harnesses): grounds near black with a trace of warmth, in
  the order desk, sidebar, canvas, sheet, card, menu, field, hover, each a step lighter than the last, and an ink that
  stands 16:1 on the sheet. The grounds before it (review 11's lifted sheet, #211f1b) read as brown-grey beside the dark of
  every other window. The steps are small (sheet on desk 1.11:1, card on sheet 1.08:1), so an edge is drawn, never left to
  the fill: a hairline round the sheet with a lit line along its top, a hairline round a card. `faint` reads 4.7:1 on a
  hovered row. The terminal's own dark (src/ui/mod.rs `DARK`) is the same ink.
- One mark: 手 (ta, the hand of 手綱). Stroke Order separates it into a crown, two bars and a hook, paper on warm ink, centred on its tile
  (`mockups/logo-directions.html`, `app-icon.svg` and `components/Mark.tsx`). A running reply writes and holds the mark on its
  Working row and work fold (16 px, a CSS pixel per cell of its 16-cell grid, centred on the line: at 10 px it read as a grey
  smudge, design review 14); the sidebar pulses the complete mark (20 px) while any open thread is working.
  New chats, receipts and reduced motion use the still mark (`mockups/logo-animations.html`). The terminal draws the same
  mark in its welcome, 11 by 5 half-block cells on the column's edge (review 38), and the name as a badge where that has no
  room.
- Quiet structure: hairline borders, not shadows, for everything that sits on the page. What floats over it (a menu, a
  popover, a dialog, a tooltip; a toast or a card that opens by itself: `tz-float`) has the `pop` shadow, and in dark a fill one step lighter than a card: a menu over a card
  of the same fill read as part of it (design review 8, desktop 0.1.87). The composer keeps its own soft shadow.
- Reading first: the assistant's prose is set in a serif; code, paths, tool calls, costs and numbers in mono.
- Real numbers only: cost, tokens, cache and plan usage come from the session, never placeholders.
- Numbers said short where room is short (the receipt line, the status bar, the composer's numbers, Stats, the start
  page's ledger, a slip's sums): $0 for nothing, "<$0.001" under a tenth of a cent, four decimals under a cent, three under a
  dollar, then cents, zeros past the cents dropped (`usd`, lib/types.ts; "$0.000019" read as noise, design review 14). A
  slip's own cells and tooltips say an amount under a tenth of a cent with two digits ("$0.000019", `usdExact`) and every
  other one the same way: the same sum is never rounded more coarsely in one place than in another (design review 55: a
  total of "$0.17" under a row of "$0.175"). Times under a tenth of a second are "<0.1 s", never
  "0.0 s" (`tenths`).

## Colour use
- `accent` (the user's choice, below) marks the one thing to act on and what is chosen: the send button, a switch that is
  on, the focus ring, the selected row (the bar at its left, so never taken for a hovered one), selected text. `live`, a fixed
  ai-iro (Ai's own pair), marks the live state: the running thread and its dots and spinners, progress fills and meters,
  the plan pill (design review 13). Never decoration, never more than one accented control per area.
- The accent is the user's (Settings › Appearance, design review 13, D2): Ai (the default), Indigo, Jade, Amber, Rose or
  Graphite, each drawn for both themes in styles.css (`[data-accent=…]` on the root, set by lib/chrome.ts and kept like the
  theme; never the root's inline style, which is a plugin's `theme.set` and wins). `selected` and `accent-soft` follow it,
  the accent on the sheet at 12% and 9% (10% in dark; Ai's `selected` a bluer one in dark, which read grey at 12%), where every
  text level still reads 4.5:1 (faint on Ai's dark `selected` 4.8:1; on-accent text 5.2:1 at the least, Jade's light).
  Ai keeps the tokens above; nothing kept, or a name no longer offered, is Ai, and an accent picked by hand stays. What means a state keeps `live` whatever the accent (an amber accent read
  as a warning): also the usage charts, the Working shimmer, an info icon, code keywords. The mark stays paper on ink.
- `ok` and `bad` only for results (diff counts, passed or failed checks). `warn` only for limits and risk.
- Tables in answers: rules between rows, a quiet header (11.5 px, faint), numbers in tabular figures; no grid. A short
  cell ("+2 −1") stays on one line; code in a cell may break anywhere, so a long path does not crush the other columns.
  A heading sorts by its column (numbers largest first, words from A; again turns it round, a third click gives the answer's
  own order back; a cell without a number is last either way). The row under a table always stands there, never on hover:
  Table or Chart, Copy (cells with tabs), Copy as CSV, all in the order shown. A chart is bars of the table's own numbers,
  one column at a time, in one colour, each with its number; what falls below zero goes the other way, and an empty cell has
  no bar. A table without a column of numbers offers none (components/AnswerTable.tsx, lib/cells.ts).
- A picture stands where the answer names it, its words under it: as wide as the column, at most 400 px high, never
  enlarged; those that follow each other side by side. A click opens the viewer (`Viewer`, components/Pictures.tsx, which
  attachments open in too): the arrows go through the answer's pictures, on a stage that keeps its size. One that is gone
  says so in a row, with its path. Nothing loads from the web by itself: such a picture is a row with its words, its whole
  address and Load picture, since loading it tells its server that the answer was read; one on another computer's share (`//server/…`) is refused, as Windows
  would sign in there. Only the agent's words bring pictures: a step's output keeps their words. Pictures are read as they come near.
- A ```mermaid block is drawn in the code block's frame, with Diagram or Source and Copy source (components/Diagram.tsx,
  lib/mermaid.ts): flowchart, sequence, state, class, ER and Gantt. Every colour is a token of the window, set by name:
  Mermaid's own fall back to yellow and white. The drawing is a picture, so nothing in it can run or load. While it is written it is its
  source; one with a mistake stays source and names the line. Mermaid is read with the first diagram, not at start. It is shown
  at three quarters of its size or more, and scrolls sideways past that: a sequence too wide for the column is drawn closer
  first, its messages in lines, and a schema's rows keep the distance that leaves its line ends clear of the words on them.
- TeX in answers is drawn as MathML by the system (`lib/math.tsx`): `$…$` by pandoc's rule (the opening $ has no space
  after it, the closing one none before it and no digit after it: `$O(k)$` and `$k$` are math, "$5 per month, or $12"
  stays money), `\(…\)`, `$$…$$` (in a line too, read before `$…$`) and `\[…\]` (design review 12). A formula is drawn
  whole or shows its TeX, never a command's name among the symbols. The math font is named (STIX Two Math, Cambria Math,
  …), and one wider than the column scrolls by itself (design review 31).
- Answers read as chat apps have them: a single newline in a paragraph or a quote is a line break (a paragraph is read
  whole, so **bold** or a link may run over it); `---` alone is a rule, and under a paragraph's line a heading (`===`
  too); code spans are read before math; an unclosed `$$` stays text;
  `- [x]` and `- [ ]` are task items with a drawn box (not a form's checkbox); `~~struck~~` is struck and muted. What is
  in a quote is read as an answer is; a list item keeps its paragraphs apart. Of HTML only `<br>`, `<kbd>`, `<sub>` and
  `<sup>` are read.
- An answer being written reads as it will once done (`live` in lib/markdown.tsx, design review 31): a mark still open
  is drawn closed, one that is only begun is held back, a formula waits until it is whole. Only the block that changes is
  drawn again. A new kind of mark needs its half-written form in `demo()`.
- The page follows an answer at its end and otherwise holds what is being read where it stands on screen, whatever is
  added, folded or dropped around it (`lib/follow.ts`). Any scroll up stops the following; the end, the arrow or sending
  a message starts it. A control you click stays under the pointer. While words are selected, nothing moves them.
  The way up begins with the turn of the wheel, the key or the find bar's match, not with the scroll's own event (`rise`):
  WebKit tells of a scroll a frame or more later, and the next words of a reply had the page back at its end by then
  (design review 55). What scrolls to a place in the page sends `GOES` from it first.
- A copy from an answer is what the page shows (`lib/copy.ts`): numbers, bullets, `[x]`, TeX, cells with tabs between
  them; as HTML in plain tags without the window's look. The window's own words (a code block's header, a table's buttons)
  are never in it, nor found by the find bar. A diagram copies as its source, a chart as its table, a picture as its words.
- Code in answers has its own four tokens (`code-keyword` = live-ink, `code-string` ochre, `code-number` plum,
  `code-comment` = faint, italic), so syntax never borrows the result colours. A step's code and the review's are
  coloured by the file's language, from its extension (`langOf`, lib/markdown.tsx: its comment marks, `#`, `//` and
  `/* */`, `--`, `<!-- -->`; markdown and unknown files plain); an answer's block keeps the guess that suits most.
- Diffs (a step's, an approval's, the review's) tint a whole row: `diff-add` and `diff-del`, the result colours at 9%
  (10% in dark, where 9% hardly showed). They sit on `card`, under a hairline, where every coloured text on a row keeps
  4.5:1 (the lowest: a line's number and a comment, 5.0:1 light, 4.6:1 dark; on `field` faint fell to 4.3:1). The changed words are marked on
  top of the row (`diff-add-word`, `diff-del-word`, 20%, 18% in dark) and set in `ink`, without syntax colours: over the
  row a mark is 27% of the colour (26% in dark), where strings and comments fell to 3.0-4.3:1 and ink reads 10.4:1
  (8.6:1 dark). The tints are the result colours', whatever the accent. The +/− has a narrow column of its own in the
  row's colour; line numbers are faint tabular figures in a gutter where they are known, never made up. Gutters are drawn
  by CSS (`tz-gut`), so a copy takes the code alone; a blank line is a `<br>`, a blank line in a copy. The sweep measures
  every coloured text on a tinted row against what is under it (`ONLY=steps`).
- Every place that changed within a line has its own mark, never one from the first to the last: two words apart read as
  a whole new line. Past 20,000 comparisons a piece's lines go without marks (`wordMarks`, lib/unidiff.ts).
- The review (design review 34; `review/review.cjs` checks what follows). What a file's lines do not say is a sentence
  under its name, in `muted`: renamed, made executable, a binary file's two sizes, an empty file, a link, a repository of
  its own, a merge's conflict. No card is blank. A rename is one file, its old name in `muted` before the new one.
- What the next commit holds is said where it is decided: "Staged" with a tick in `ok`, "Partly staged" in `muted`, beside
  Stage or Unstage, for the file and for each piece; the list says it under the name. A file of one piece has the file's
  buttons alone. In a narrow pane a file's buttons go to a second line together, at the right.
- Revert takes a second click, then the message has Undo (Ctrl/Cmd+Z too). It checks the file is what the pane shows, and
  otherwise writes nothing, says so, and shows the file as it is now. Any refusal is a message in words. Messages stand
  44 px higher while the review is open, clear of its buttons.
- The files under the review may change at any time: it reads them when the window comes to the front and after the
  agent's steps, never while a comment is being written, and the file at the top stays where it was. Viewed belongs to a
  file's content ("Changed since you viewed it", `warn`), one file at a time. A comment stays on its line's words; if they
  are gone it moves to a card on top, is still sent, and says that its line changed.
- tazuna's question while the review is open stands under the diff, with buttons and no keys: j, k and v are the diff's.
- "Your comments" under the list has every comment that will be sent, from any view, one click from its place.
- The review ends where the work does (design review 55; components/CommitBox.tsx, lib/commit.ts, the core's
  changes/commit.rs): `c` or "Commit…" opens one box at its foot, built as the message box is. It has a field for what
  changed and why, and one sentence that says what its button does: "Commit all 6 files to fix/retry-backoff, and push it
  to GitHub." Its words are the choices (`tz-word`), each with a menu that says what a choice means: what goes in (all, or
  what is staged), the branch (this one, or a new one named after your words), what follows (kept here, pushed, a pull
  request, a draft). Nothing is chosen twice: the last choice of what follows is the next one's, per folder. "Write it for
  me" has a model write the words from the changes; they are yours to change, and yours alone are sent. A turn's review,
  where a change card leads, has the same way: it goes to the folder's changes with the box open, at the same file.
- What the box shows is what goes in. A commit names the changes it was asked for; where they moved since, nothing is
  written and the box says so. It goes to the branch the sentence names, whatever the folder is on by then, and a pull
  request from a fork to that fork, by its name. A hook that refuses, a Stop, or the window closing leaves the files, the
  index and the branch as they were: a hook that put unstaged edits aside gets the time to bring them back, and where it
  does not, the core does. A key in the changes is named with its file and line, with Show it, Ask tazuna to take it out
  and Commit it anyway (Push it anyway for one in a commit that would go along). Undo takes back its own commit, while
  nothing came after it, and leaves what was staged since.
- A step that does not go through says why in one sentence, and offers the one thing that helps there: Try again (no
  network), Sign in, Ask tazuna to fix it (a hook), to bring them in (the remote has more), to settle it (a merge). What git
  printed is under it, in mono, only where it tells more. A long step can be left: its end is told where you are.
- A lock file past 60 changed lines and any file past 1,500 start folded and say why. Lines far from the window are not
  drawn (parts of 120 rows, past 2,000 rows in all); Find still counts and reaches them, in folded and generated files too.
- Text levels: `ink` for content, `ink-2` for secondary content, `muted` for supporting text, `faint` for labels and
  metadata. No grey text on coloured backgrounds. Every text level reads at 4.5:1 or more on every background in both
  themes (WCAG AA; faint was 2.3-2.9:1 until desktop 0.1.34). Check with axe-core or review/audit.cjs (the sweep's in-page WCAG check) before changing a colour.
- Light and dark are designed together from the same tokens; neither is derived by inverting the other.

## Typography
- UI: the system's own face (`-apple-system, BlinkMacSystemFont, "Segoe UI", system-ui`: San Francisco on a Mac; design
  review 14, S6 of `mockups/v12.html`) 13.5 px. On Windows it is Geist (`[data-os=windows]`, 2026-12-21): Segoe UI has no
  medium weight, and the medium is what sets a label, a heading or a total apart. Labels: 11.5 px medium,
  sentence case (no tracked capitals): a button, a menu item, a pill and a heading start with a capital ("Auto", "Show
  all"); a line that runs on after a rule or a dot does not ("answered as a chat | send to agent"), nor the status bar's
  quiet words for its figures ("this chat $0.051").
- Assistant prose: Source Serif 4, 15.5 px, line height 1.62, reading width 700 px.
- User messages: the UI face on a `field` block, the turn's start you scan for, with no edge of its own (until design review
  55 a 2 px accent stripe ran down its left; every message had one, and so had the chosen row beside them, so a full window
  read as ruled paper); code inline in Geist Mono.
- Mono for code: commands, file paths, diffs, branch names, tool targets. Numbers in the UI (costs, timings, counts, ages,
  percentages) are the UI face with tabular figures (`tabular-nums`), not mono: mono everywhere read as noise (review,
  2026-11-18).
- Fonts are bundled with the app (Source Serif 4, Geist Mono, Geist for Windows; no network fonts); elsewhere the UI face is
  the system's.

## Layout
- Three columns: sidebar 248 px, main (header, transcript, composer), the work panel (300 px at first). The sidebar hides
  (⌘B, its button beside the name; a button at the same place in the header brings it back) and is as wide as its edge is
  dragged, 208 to 400 px and a third of the window at most (design review 55); the choice is the window's, and kept. The work panel never opens
  or closes by itself: opening at a turn's end moved the reading column under the reader, and Undo moved it back (design
  review 12). In a project it stays folded; the header's panel button counts the files changed so far beside its icon,
  live while a reply edits (the icon alone at none, never "0"). That button and ⌘\ open it, for the conversation they are
  pressed in (one choice for the whole window put the panel into plain chats). One control: a "Changes" tab on the sheet's
  right edge did the same until desktop 0.1.139 (the user: it opened the panel whose button sat just above it). Open, it lies on the desk beside the sheet and the reading column is centred in what is left,
  gliding there with the panel's slide (its place and the sheet's width move together, the grid's 180 ms; under reduced
  motion it snaps), and back when it shuts: kept at its left edge (design review 12, B3 of `mockups/v9.html`) the text sat
  skewed right, about 340 px of sheet on its left and 40 on its right (design review 14). At 1440 the text keeps its 700 px, 92 px
  of sheet each side of it at 300. Where the sheet beside a 300 px panel would be under 816 px (a window under 1372 px, on one ground 1395, with
  the sidebar, any without it) the panel opens over the conversation instead, on a sheet of its own (the `pop`
  elevation; Esc, a click outside, its button or ⌘\ shut it; focus goes into it and back to what opened it) and
  nothing under it moves (design review 12, B2 of `mockups/v9.html`). Beside or over is the window's choice, never the
  width's: a width that decided it would throw the panel onto the conversation in the middle of a drag. A reply being
  followed is still followed while the column moves. Esc shuts the innermost thing first: a menu or dialog, then the panel
  over the conversation, then it is Stop (`escFor`). Where scrollbars always show, the text and the box keep the same
  edges. The rules are one function with its check (`panelState`, `demoPanel`, lib/types.ts; the column's CSS is
  `.tz-col`). (Design reviews of 2026-11-18, prototype `mockups/v2.html`, 11, 12 and 14.)
- The terminal stands along the foot of the conversation, as wide as it is (design review 55, ⌘J or ⌃`): in the work panel's
  300 px every line of a test run or of `ls -la` broke. It is a ground of its own on the desk (`term`), 280 px high at first,
  its upper edge dragged from 120 px to what leaves the conversation 300. "Move it to the work panel" puts it there as a tab,
  and back; the choice is kept. Put away, what runs in it goes on, with a dot on the header's button. It has the keyboard
  each time it comes up. Its scrollbar is the app's, 7 px and round, not xterm.js's grey block.
- The window's frames never scroll (`tz-frame`, styles.css: `overflow: clip`): the window itself, its three columns, the
  sheet and the terminal's. `overflow: hidden` has no scrollbar but still scrolls by the browser's own hand, where something
  in it takes the keyboard or is brought into view, and nothing brings it back: a command that ended in the terminal put
  away took the whole window 42 px up. `review/sweep.cjs` looks for a box that slid in every step (design review 55).
- The work panel has tabs on the window's top row (design review 14, S2-a of `mockups/v14.html`; App.tsx `WorkPanel`, a
  Segmented as a tablist over its panels): Work (its sections) and, where it was moved there, Terminal, a `live` dot on Terminal while a command runs
  there out of sight; the tab is kept while the window runs, across conversations, but the panel's switch (⌘\, the
  header's button with the files changed) opens it on Work, and a launch starts on Work (a Terminal kept from before
  started a shell at every launch); one width for every tab. The terminal (components/Terminal.tsx, loaded the first time
  its tab shows; xterm.js on a real PTY, src-tauri/src/pty.rs) runs the user's login shell (PowerShell 7 or Windows
  PowerShell on Windows where installed, else ComSpec) in the conversation's folder (the home folder in a plain chat), its
  sessions the folder's (lib/terms.ts): a chat in the same folder shows the same ones. A session starts only when asked
  for: the Terminal tab or Open terminal here pressed (the keyboard goes to the terminal then, and only then; not when the
  arrows reach the tab), or +; another folder's conversation shows its own sessions or "No terminal open" with New
  terminal, never a new shell; one that cannot start says why there, beside an open one too (a folder that is gone in those
  words), and the terminals open in other folders are counted
  there, quietly ("2 open in other folders"). Sessions are not tied to the conversations open: one ends when closed (× or
  Delete on its tab, ⌘⌫ there on a Mac, ⌘W in it or on its tabs; one running a command asks first, its tab saying "Stop and
  close?" until a second press, Esc or a few seconds; on Windows, whose console does not say what runs, every close asks
  "Close this terminal?"), on a reload of the page and on quit. A folder that vanished ends nothing (a remount, a rename, a
  `git switch` may bring it back): its sessions live on until closed. A shell that a signal ended, or that was over before
  anything was typed, stays with its output, a line by its tab saying why, New terminal and Close (design review 35;
  `review/work.cjs` checks what follows of it); `exit` and Ctrl+D close the tab whatever the code, as after a failed command
  it is that one's. The keyboard goes on to what takes a closed one's place, never to the page. Session
  tabs: an icon, the folder's name (numbered from the second session, the number kept for good) or what runs in front of
  the shell (a spinner while it does, Unix only), × on the chosen one, + for another; the arrows, Home and End move between
  them. From three on the ones not chosen are their number alone, and the row fades where it goes on. Stop does what a typed Ctrl-C does: where the terminal turns Ctrl-C into an interrupt (a shell's commands), what was
  typed or pasted ahead is dropped and the job in front is interrupted, by signal, past any input still queued; a program in
  raw mode (ssh, docker exec, an editor) gets Ctrl-C as input, as a signal would end ssh itself; on Windows Ctrl-C as input,
  offered always (its console does not say what runs). What still runs three seconds after Stop turns it into Force stop, in
  `bad`, for a quarter of a minute: a kill of the job in front, never of the shell, its title saying what is lost. Output comes in batches (a frame's worth, at most 64 KB) that the
  window acknowledges once drawn; past a megabyte not drawn the shell's side stops reading, so a flood waits on the PTY and
  Stop still gets through. Input goes through a queue of its own (256 KB, written in 1 KB pieces), so a program that reads
  nothing blocks nobody: a typed Ctrl-C is Stop (never behind a paste), and input past the queue is refused and said ("Input
  dropped: the program in this terminal isn't reading it"). Keys are the shell's, as in a terminal (Tab, Esc, and on Windows
  and Linux Ctrl+K, N, O and \ too); on a Mac the window's ⌘ shortcuts pass it, and ⌘W there or on its tabs closes the
  session (elsewhere the focused window: a console reader's closes itself). Copy and paste are the system's own: ⌘C and ⌘V on a Mac,
  Ctrl+Shift+C and V elsewhere, and on Windows Ctrl+V, and Ctrl+C where text is selected. A paste is a paste (bracketed), from
  the menu too. F6 leaves it for its session tab, and then the window's Ctrl
  shortcuts work. A link a program marks (OSC 8) opens in the browser, and so does any address in the text, whole where the panel broke it
  over rows; Find goes over those ends too. A shell starts at the panel's size. Closing a session hangs up its process groups. Drawn
  in the app's tokens: on paper (`term` = card) in light, a step under the sheet in dark; the app's mono at 12 px; its ANSI
  colours the palette's, each 4.5:1 on its ground (black in dark aside); any other colour a program picks is taken to 4.5:1
  on what is under it as it is drawn, but for text it dims itself. No exit code or Run again under a command: the
  shell does not say it without hooks in the user's startup files.
- Claude's subagents (design review 15, S1 a, S2 a, S3 b, S4 a of `mockups/v15.html`; components/Subagents.tsx, loaded
  the first time a conversation has one; the core's `subagents`, src/subagents.rs). Each has an avatar: the mark's negative
  (ink strokes on a paper tile with a hairline) writing its strokes in `live` while it works, drawn whole under reduced
  motion, a badge once it ended (a check on `ok`, a cross on `bad`, a square on `faint`: stopped). A pill centred over the box
  counts the subagents started since your last message (it stays until the next one goes): their stacked avatars, "2
  running", the newest live step, "3 done", "1 failed" in `bad`, "1 stopped"; a click opens its popover (each one with its
  time, live step or result's first line, Stop while it runs; "All subagents" opens the tab). The work panel's third tab,
  Subagents (a `live` dot on it while one works out of sight; under 300 px the tabs drop their icons), holds the whole
  conversation's: running first, then ended, the newest first, each row its title, Stop or its age, its live step or
  result's first line, its type, time, tokens and tools; a click opens its detail in the tab (Back): title, type and model,
  the prompt (two lines, a click shows it whole), its trail grouped by tool (a run of one tool's steps is one row, "Read 4
  files" with the names under it, each with its time from the start) live with Stop while it runs, folded under "Worked …"
  once ended (Back puts the list where it was, the keyboard on that row), then its result as markdown, its receipt line (its transcript at list prices: "about", in `muted`; a narrow
  panel drops the cache's share, then the time, then the output) unfolding to a slip, and Open full transcript (its sheet
  beside the conversation, from its transcript on disk). In the transcript a subagent in front is a row of its reply's
  steps (avatar, title, live step or result, time, Watch or Open); one in the background is "Started … in the background"
  there and a row in a hairline card under the answer, which outlives the fold; when ended ones bring claude back by
  itself, a quiet divider says so ("2 subagents ended"). Ended subagents never disappear.
- The Browser tab (preview of 2026-12-27, ⌘⇧B, `components/Browser.tsx`): one page for a conversation, the user's and the agent's. A bar of 28 px (back, forward, the address with its host in ink and the rest grey, pick, More), the
  page in a frame of 8 px corners, and under it always one line that says whose the page is: nothing moves when the agent starts. The frame's edge says it too: `live` with a soft ring while tazuna works, `warn` while it
  asks or the user signs in, else a hairline. Take over is a quiet button, Give it back the accent one; a click into the page takes over as well. On the page tazuna has a pointer of its own (`live`, white edge) that glides to what it
  presses in 90 to 280 ms (still under reduced motion), with a ring round it; a place it asks about is ringed in `warn`. The page is the system's own view and lies above the window: under a menu, a dialog or a question that
  reaches over it a picture of it takes its place, so nothing of the window is ever covered. Phone, Tablet and Desktop lay it out that wide on the desk's ground, drawn smaller where there is less room, its width and
  scale in a line over it. Empty, it offers what to ask, the servers running on this computer and the pages of late; a page that does not open says why in words, with Try again. In the transcript a step says what was done to what
  by its name ("Clicked Add to cart"), several what they were for ("On the page: put it in the cart, 3 actions"), one that did not work "Could not click" and why; opened, the pictures it took. Its questions are the
  message box's cards (`pageAsks`, lib/onpage.ts, the same on the phone): the title is the press ("Press “Delete” on …?"), the note why it is asked, a picture of the place only where the page is not in sight.
- Several sites (2026-12-28, `Opened` in `components/Browser.tsx`): one page stays one page, each more would hold its own memory. The sites opened in a conversation stand in a row of 24 px between the bar and the page, from the second one
  on (one alone the address names), in the order they came, each once: 12 px, `muted`, the open one in ink on `hover`. As many as fit, the open one always among them, the rest behind "+N", whose menu lists all with their titles. A site
  that did not open has the unplugged sign, and a click tries again. A click leads to the page last seen there. The question about several sites opened together is one: "Let tazuna work on these 5 sites?", their names under it in ink.
- Pages and a terminal of another computer (preview of 2026-12-29, "looks great as a first draft"; `lib/farpages.tsx`): the two tabs are the ones there are, nothing new to learn, and the computer's sign, the small screen with its name,
  stands where the eye asks whose it is: at the start of the address and of the terminal's tabs, as over the conversation. A page is called by its name there (`report.html`, `localhost:5173`), never by the address it has here. It is opened from
  where it is named: the answer's own words, Open beside the file. The line under the page says "Live from PC 1. It changes here as it changes there."; out of reach the page stays as it was, its sign dashed, and the line says so. The
  terminal is drawn paler then, and "Offline. What runs there goes on." stands in its row of tabs, not over it: a line more would draw it anew. Before the first one a card in its place says what it is and has one button, Ask PC 1. There the
  question is a dialog with the caution first ("Commands typed on … would run on this PC, as you"), no key says yes to it, and it is one switch in Settings, Sync afterwards. One taken back says who took it, and that what ran has ended.
- Links of another computer's chat (the user, 2026-12-31: "it shouldnt open in my browser"): all of them open in the Browser tab, in the answer, in that computer's terminal and on its pages, since a `localhost`
  there leads nowhere here. The pointer's words say so and name the computer ("Opens in the Browser tab, live from PC 1. Ctrl+click: in your own browser"). Links of a chat on this computer still open in the user's own browser.
- The work panel is as wide as the user drags it (the user, 2026-11-26: the Checks command and long paths were cut): its
  inner edge is a 12 px handle over the desk between it and the sheet (a near miss there moved the window), the resize
  cursor, a hairline in `line-strong` on hover, `faint` while dragged, the focus ring's `accent` (2 px) from the keyboard;
  no tooltip (it came up mid-drag). From 260 px to the smaller of 45% of the window and, beside the sheet, what leaves the
  reading column 580 px of text (a 636 px sheet, and the scrollbar where scrollbars always show; at 1440 that is 548 px, at 1600 708, at 1920 45% is the smaller, 864);
  over the conversation 45% alone, the same width otherwise. A drag ends where its release went missing (the window left,
  a move with the button up), and a second pointer starts nothing. A double click, or Enter, puts back 300. It is a separator
  (`PanelEdge`, Rail.tsx): a Tab stop that a press does not focus (typing goes on in the box), the arrows 16 px (Shift 64; left is wider), Home and End the least and the most.
  One width for the window, kept like the theme (`tazuna.panel-width`); a smaller window holds it narrower, and a wider
  one gives the kept width back. The text stays centred in what is left at every width (700 px down to a 756 px sheet,
  then narrower, its two gaps equal), and so do the box, what stands over it and the way back down; what the panel holds
  wraps (the Checks command) or is cut with the whole on hover (a branch, a path; Stats' switch goes under its heading at
  260), and nothing in it runs past its edge at 260. The width's rules are `panelState`'s too (`w`, `max`; the sweep's
  `ONLY=resize` measures the gaps at each width).
- The status bar names an account this conversation does not run on, when it needs you, quietly: a dot in its colour and faint
  words ("OpenRouter $0.17 below zero and 2 more"), the advice on hover. A balance its API does not tell is no news: the
  account's name alone.
- Each number shows once. The model and effort: the composer's one pill. The plan (5 hours and week, what is left), the
  SubRouter balance and the app's version: the status bar along the window's bottom (prototype `mockups/v4.html`, variant
  B, 2026-11-19), a click on the plan opening the usage page. This conversation's numbers: the composer's own strip along
  its lower edge, inside its border (design review 14, M-A of `mockups/v13.html`): 32 px, the box's full width, a ground of
  `field` at 40% on the card, 12.5 px, 14 px Lucide icons; its context (the last call's input and output) against the
  model's window ("20.3k of 128k", a bar and "16%" where the window is known), its cost (the compact rule: "$0.0053 this chat"; on a plan "$0.521 at API prices,
  not billed", the plan named on hover; "not billed (Z.ai Coding Plan)" where the plan has no reference price; "free on
  this machine" on a local model, "free" on another free one; while a reply runs the Stats' "$0.54 so far" (on a plan,
  with every finished turn on it, "at API prices, not billed" as after it), the finished
  turns' sum where its calls bring no price yet, so the part never goes and comes back), the cache's share ("95.2% cached", to a tenth of a percent everywhere
  it is said — the receipt, this strip, the status bar, Stats, the usage page and the start page's ledger; the user, 2026-11-26; none where the provider reports
  none), on Claude how long its cache stays warm (the core's `cache`: "warm 4m"; "warm <1m" and "cold" in `warn`, the
  tooltip one sentence on what the next message re-reads once cold, ≈ dollars where known, "of plan usage" on the plan;
  the user, 2026-11-27); on the own loop, whose providers give a cache no life, nothing until an hour after the last step,
  then "probably cold" (the core's `own_cache`; the user, 2026-12-30), and a speed, last, so nothing moves: nothing while a model call waits for its first token (the
  reply's Working row counts that wait; two clocks side by side read as two different ones, review 16), then, while it
  streams (Live stats), its time to first token ("0.8 s") and its own speed ("188 t/s") once the core's rule can time it; between calls the reply's, eased; once a reply
  has ended the last reply's average writing speed ("210 t/s", "Average writing speed of the last reply"; `writing`; where
  that reply wrote too little to time, the last one before it that could be timed, and its tooltip says so), and
  none before any reply (the reply's "↓ tokens" stay on its Working row). From 85% of the window (`CONTEXT_WARN`) the
  context's bar and percent are `warn`, here, in Stats and in the status bar, no glow; between replies a quiet Compact
  button follows them (here and in the status bar) where the session takes /compact (the view's `compact`: the own loop
  always, since 2026-11-27; Claude where its claude lists it), sending `/compact` to the core as it is, never through the
  box's edit or its draft ("Compacting…" until the turn runs, then gone); none while an earlier message is being edited,
  nor where claude takes no commands (a plain chat, the Lean profile), nor where the model's window is not known. A
  compaction (Claude's or the own loop's) is a quiet divider in the conversation, "Context compacted", where it happened;
  while it runs, whatever started it (/compact, Compact, Claude or the own loop by itself mid-reply), the working row or
  the reply's fold says "compacting the conversation" with the compaction's own time (the core's `compacting_since`), and
  Compact's place in the strip (and the status bar) says "Compacting…" with its spinner, in sight wherever the transcript is
  scrolled; the part of a turn above a divider is done, never the running reply's fold (counting it hid the working row
  of every later reply: a /compact showed nothing but Stop for a minute, the user, 2026-12-01). The turn's receipt says
  what it paid for (the core's `compaction` on its end): a turn that only compacted leads its line with "Compacting the
  conversation" and its slip is titled so; one that compacted beside its work ends its line "includes compacting" and its
  slip says "Compacting the conversation is in the total, not in the rows" where the summary call has no row (Claude
  streams none of it; the own loop's is a row of its own, "Compaction"). One that failed is said under the turn in words
  ("Compaction failed: ...", Claude's `compact_error` too); a turn that goes on after the divider does so below it. Where a request may fill only part of the model's window (the own loop on
  Anthropic's API asks 64k out of 200k) the share is of that part: "of 136k", the hovers and Stats "136k usable of the
  model's 200k window".
  They start at the box's text edge; a short row drops the cache's share, then the cost's words, then "of 128k", then
  the cache's warmth (last: with Compact and a plan's cost words a 700 px row had no room for it at 85%), and never
  wraps. Each is a button (a Tab stop; with the strip above the box, Shift+Tab from the box reaches it): the cost opens the
  conversation's slip from it, the speed the work panel at Stats over this turn, the rest Stats over the conversation
  (a side chat or a subagent's conversation at the right gives it the place). The Stats' and the status bar's own
  sums, none of its own; none on the start page. Settings › Appearance › Conversation numbers: under the box (the
  default), above it (the same strip along its top), in the status bar (context, cache and "this chat" there, as before
  design review 14), or off; with the strip the status bar has none of them. The work panel's Stats are the one exception
  the user asked for (2026-11-25): their sums and each call's numbers, live. An answer's own numbers: under it, on hover.
  The line under the composer only says what needs you: the plan running low (with the model to switch to), that Claude
  is signed out while the conversation runs on it ("Claude isn't signed in | Settings → Providers"), a model not restored.
  The route line that said where a message goes and what it costs ("→ DeepSeek V4.1 Flash on DeepSeek, paid, about $0.005
  a message") is hidden for now (design review 14: the user is unsure; `localStorage["tazuna.route-line"] = "on"` shows
  it).
- A new conversation starts on the model and effort last picked by hand for its kind (a chat, a project), Claude's too; the
  router chooses only while nothing was picked (design review 12: new chats went back to Opus 5.5; until 2026-12-22 a Claude
  pick was not kept, so they still did). An effort picked alone goes with whatever model the router starts on. An earlier
  conversation opens on the model and effort it last ran on, and a switch between Claude's models keeps the effort
  (lib/startPick.ts, core `resume_choice` and `picker_effort`). It opens in the permission mode it was left in too (core
  `take_mode`, design review 55: Plan was Auto again); full, and auto outside git, only while the window still shows them,
  since they are chosen where they are used and not found on another day.
- Narrow windows: below 1280 px the work panel starts closed; below 1000 px the sidebar opens over the conversation from
  the header's button. The composer's pills never wrap.
- One live status per reply: its fold says "Working 12 s" (counted from when the reply began, less the time a question
  waited for you: the count stands while one asks; a finished turn says the core's own time), or "Waiting for you" during
  an approval, or "Waiting to retry" while a call is tried again (with "next try in 12 s" where the core says when); the
  line under the transcript shows only before the first step, directly under its reply and above any message queued behind
  it (under them it read as theirs, design review 14). Both have the mark at work before them,
  their words under a slow shimmer, and the reply's output so far once there is some ("↓ 1.2k tokens": the output of its
  model calls since the last finished turn, as each ends, and with Live stats the call in flight's estimate counting with
  it (`Tokens`, Stats.tsx); a subagent's tokens are its whole context, not output, and stay
  on its own row; design review 13, D1).
- A message of yours sent while a reply runs (from the box, review comments, the work panel, the pull request) waits in
  the window, shown queued under it (as is one the core holds, sent in the moment between a reply and its checks: its
  `queued` prompt is no turn and no title until it starts), kept on disk until it goes, and goes when the reply ends, one at a time (the next
  when the reply before it has ended); Stop puts all that wait back in the box (sent on at once, they went to
  the agent the moment the reply was stopped). One sent from the terminal goes straight to Claude, which may take it in
  at the reply's next step: it then stands where it was taken in, the reply's part before it above it and the answer to
  both below, with no Edit (the reply's files go back to before both messages).
- A call tried again says so while the reply runs, in its place, by its provider's name ("OpenRouter is rate limiting this
  model | try 2 of 13 failed"), with two quiet text actions, Stop and Change model (it stops the reply, then the model
  picker opens); it goes once the reply's text comes, or becomes the error card
  if the reply fails ("Stopped while retrying" when you stopped it then; design review 14). The time to the next try stands
  once, in the reply's live status (design review 55: the same countdown stood in both).
- A free model that keeps being refused has another free one beside it from its second try on: "Use Nemotron 4 Super,
  free" (design review 55: one tried 13 times in 75 seconds). One press stops the try and goes on with it, the steps done
  and the messages that wait kept; the model you start new conversations with stays as you picked it. Never a paid one, and
  never by itself.
- An error says who and what in its title ("OpenRouter is rate limiting this model"), what to do under it, and the raw
  reply on request. One you stopped, with the conversation gone on since, is a line of its history, not a red card.
- What you send is in sight at once: a message the core has not answered within 150 ms stands in its conversation meanwhile,
  once, in the place it keeps; sent before the conversation was read, at the foot of its outline.
- A send the core refuses is back in the box, never lost, under a notice in words, never its raw text: "Claude Code isn't installed." with
  Install page and Choose another model (the box's model picker); any other refusal in its own words, readable, with
  Choose another model where the model is the cause. It goes as soon as a message goes or the model changes, and stays
  gone back on that model.
- A change of model and a Retry go on in a new session of the core: the window keeps it one conversation (one row, still
  selected, a click on its row shows it rather than a second copy; its draft, queue and panel choice stay).
- The message box completes: `/` at its start lists the conversation's commands with what each does, `@` anywhere lists
  the project's files, in one menu over the box (arrows, Enter or Tab to take, Esc to shut); its placeholder says only that
  ("/ for commands, @ for files and earlier conversations"; while a reply runs, how a message waits; once Claude's cache is cold, "Cache cold: the next
  message re-reads 514k tokens", as the terminal says it; an hour after the own loop's last step "Cache probably expired:
  the next message re-reads 243k tokens, about $0.073", whole in a narrow box too). The menu is there only while the box has the focus, not for a
  draft that comes back, and never lies on the line being typed.
- The message box answers for all that is in it (design review 30; `review/composer.cjs` checks what follows). Undo is
  its own (`lib/undo.ts`): a step is a run of typing or of deleting, or any one other change, a file put in or taken
  off too; a sent message ends it. Files go to the box they were chosen, dropped or pasted for, in their order, and one
  that can't come is named. What it can't take is not offered: dragged text, or a drop while a dialog covers it. After
  a file, the keyboard is back in the box; after any change made for you, the caret is in view. Attachments are chips
  over the text, an image with its thumbnail. An answer that only names an image file, in code marks, shows it under the
  answer (a click opens the viewer).
- Settings is one part at a time, chosen in a list on its left (General, Appearance, Providers, Privacy & spend, Tools &
  plugins, About; the last one open comes back, Appearance the first time: theme, accent, text size, the type answers
  are set in, the Stats as tiles or rows, where the conversation's numbers stand, Live stats on or off; its rows have no line under them, the
  labels and controls say it: design review 14); a provider's key field shows when asked for. Escape steps out of a question
  or a field in sight there and closes the page otherwise. The quick-chat shortcut is pressed, not typed
  (`ShortcutKeys.tsx`, design review 55): while the field listens the one in use is off, so the same keys can be pressed
  again, and keys that would be taken out of every app's text are refused in words. Claude is the first of your providers. Auto-compact
  is under General (Default, 50, 70, 80 or 90%: on Claude of its auto-compact window, CLAUDE_AUTOCOMPACT_PCT_OVERRIDE as each claude
  starts, with its default window of 400K tokens (CLAUDE_CODE_AUTO_COMPACT_WINDOW) unless you set one in claude itself; on
  the own loop of the model's window, 90% by default, as each engine starts; a percent written by hand is a key
  of its own among them), then the switch "Send earlier reasoning back as text" with
  "Faster and cheaper; slightly less thorough." under it (on: auto, the core finds the providers that strip the reasoning
  field; off: never; 2026-12-02). What the core keeps (routing, auto-compact, reasoning, the data policy, the cap) shows at
  once with a spinner, and is kept when the settings come back with it; "Not saved: " and the reason under it where they do
  not, or after 6 s (`keep`, SettingsView.tsx; design review 36). What was typed stays until it is kept; closed before that,
  a toast names it with Back to Settings, and it is there again, a key never. A key: "Checking the key…", then its field
  closes, or stays with the refusal; Remove… only inside Change key, with a question. A server, a plugin and the looks come
  back with Undo instead. Without the conversation's core, what is the window's own stands (looks, shortcut, plugins, safe
  mode, updates) and the rest says why after 4 s. `review/settings.cjs` checks it. Claude itself: signed in, or how to sign
  in (`claude auth login` with Copy, and Check again), or its install page; the first-run dialog ticks it only when it is
  signed in. A provider's row has a Usage line under it (review 14, usage sources, and its fix after the user's review): the
  Track switch and, while it is on, how the usage is read (a Segmented where there are several: API, CLI, Console, Count
  here, None), one short state (the method's steps on hover; it narrows and wraps beside its button, never sends the button
  to a line of its own) and at most the action for it: "Reads automatically"; "Needs account:read" and Check again (the
  row's own link opens the key's page); the CLI's "Not installed" or "Not signed in" with its commands (Copy each) and
  Check again, "Signed in", or "CLI doesn't show this plan" and Use Console (CLI 1.7.0 shows no Individual plan: nothing
  claimed about the account); the console by what its visits left (main.rs console_learned), never "not signed in" after
  one: "Not set up" and Sign in…, "No usage data found yet" and Open again, "Found /usage" (its reader comes later) or
  "Reads /usage" and Open again, then under it its one line on the terms ("Uses your sign-in; may break the provider's
  terms.") with Forget sign-in; "Counts use through tazuna" over the allowance on one line (an amount, the system's own
  menus for the unit, the period and the day it starts, Save; three Segmented ran it onto two), "Not set up" before one;
  "No usage API". No middle dots, no sentence that says what a control says. An admin key is not shown (it tells a
  month's spend, not the plan's use, and offered nothing to do). Every request waits on its own reply: its button says so
  ("Checking…", "Saving…", "Opening…", "Forgetting…", a small spinner by the switch or the choice) and a second click
  does nothing; the choice is the user's at once and stays until the reply to that request (the core says the window's
  `req` back), so a reply to an earlier click never flips it back. Untracked, the switch alone. On your providers' rows,
  on a console's without a key (it reads with a sign-in), and on any row while tracked.
- Scrolled up from the end of a conversation, a round button over the message box goes back down.
- A new conversation before its first message is the start screen (prototype `mockups/v3.html`): the mark (40 px, so its pixels land on whole screen pixels), a serif
  question, the day's ledger from the run log ("Today 14 runs | $0.41 paid | 94.2% from the cache"; a click opens the usage
  page; a part with nothing to say is left out, and a day without a run shows the line that says what the box is for), the
  composer in the middle, "Recent conversations" (the last three) and, in a chat, "Start in a project"; in a project three
  chips under the box put a first message in it ("Run the tests", "Explain this project", "Review my changes"). Then the keys
  worth knowing. No $0.000 anywhere on it. A short window (720 px or less) takes less room around it and leaves the keys out;
  what does not fit scrolls under the transcript's fades. A bar under it (the trust bar) is in the flow, never over its content.
  A snackbar keeps off a menu open under the box: it stands over the box until the menu is shut.
- What goes with a first message is one sentence along the box's foot, its words the choices, as on an automation ("A chat
  with Opus 5.5, high. It asks before risky commands."; `tz-word`: design review 55. Four pills in a row left it to the
  reader how they belong together). In a conversation, where the choices are made, they are the box's pills again. What the
  window does not know yet has its place from the start (`NumbersSoon`, the ledger's line), so nothing on the page moves as
  it comes.
- The branch in that sentence opens every branch of the repository (`Branches.tsx`, the same list on a page of the folder's
  menu, "Branches"; `review/branch-preview/`, `bench/browser/window/branches.mjs`): a search that has the keyboard, this
  folder's branch first, the default one next, then by last commit, those only the remote has at the end under "Only on
  origin". A row says at its right what matters for a pick: "this folder", "open in shop-two", its age. The most that are drawn at
  once is 400, and how many are left out is said. At its foot a switch, "Work in: This folder | A folder of its own", and one
  line on what a pick does then. This folder: git switches it at once. Where files not committed are in the way nothing
  changes, the files are named, and the next step is offered (from that branch in its own folder, or the review). A folder of
  its own: the sentence says "a new branch from main", and the folder is made by the first message, not by the pick; what
  was written comes back into the box if it is not made.
- The receipt (design review 11, variant A of `mockups/v8.html`): under every answer one faint line, always there
  ("$0.031 | 12.4k in (85.4% cached) | 640 out | 38 s", "<1 s" under a second; in a plain chat only under the last answer,
  older ones show theirs on hover or focus, as their actions do: design review 13, D3; a hidden one takes no room, it lies
  in the gap under its answer, so the space over the next message is the same with or without one: design review 14; an agent's run, and a chat's
  answer by the agent, keep every line; Copy beside it on hover or focus; a turn
  that gave no answer and cost nothing has none); a click unfolds the slip: a row
  per model call (its model and role, or what it called; in, cached with its share beside it, out, time to first token,
  speed while writing ("219 t/s", never "/s" or "tok/s"), time, and its price where the core fixed it when the call
  ended; "–" where the core sends none), the tools' own time, a totals row (the cache's share overall, the median time to
  first token, the speed over all the writing time), then the sums (on a plan, Claude's or a provider's, "Total at
  Mistral Vibe's API prices" and "On your Mistral Vibe plan: not billed", the plan alone where it has no reference price,
  never $0; or who was paid; and "The same without the cache"; a bare "Total" that only repeats the totals row is left
  out). An answer's slip is as wide as the reading column, its right edge under the change card's. A narrow slip drops the speed first, then the time to
  first token, and keeps the share (the user, 2026-11-25, `mockups/v11.html`). A slip is paper with a torn lower edge (`.tz-slip`), not a card. How a
  turn was paid comes from that turn alone (the core's `model`, `plan`, `provider`, `price_m` on its end): never from the
  model the conversation runs on now, which said "not billed" under answers a provider had billed. A turn that does not
  say has its total alone; a number the core does not send is a row or a column left out; rows that do not add up to
  the total say why in one line. The composer's cost, or the status bar's "this chat $0.051" where the numbers are put there, opens the conversation's own slip: its turns, a row
  for what is not a finished turn yet, a total that is the sum of its rows, the plan's part and each provider's on a line
  each, and the way on to the usage page. A call of the
  own loop that read next to nothing of what the step before had sent says why under its row, faint ("Nothing cached: 4 h
  22 min since the last step, too long for the provider's cache"; another model, another provider, or gone all the same,
  from the third on one line under the table; the user, 2026-12-30).
- A receipt can be shared (design review 55: none of the seven harnesses beside it had one): "Copy" on a slip copies it as
  text, "Picture…" opens it as a picture (`ReceiptPicture.tsx`, `lib/picture.ts`), in the dark or the light look, to copy or
  save. It is drawn on a canvas at three times its size with the window's own faces, so it is one picture on every system,
  and the preview is that picture, not a likeness. Your own words (the message, the project) stay off it until you pick them.
- The transcript fades under the header and over the message box (`.tz-doc-edges`: two gradients in the sheet's colour
  over the scroller, clear of its scrollbar, never a mask on the scroller); its padding is as tall as the fades, so
  nothing is faded at its top or end, and a message jumped to starts under the fade. The way back down stands over the lower fade, which is deeper while it shows.
- The status bar and the usage page show tracked providers only (Settings › Providers, Usage; the accounts reading's
  `untracked`, and a switch turned since: `trackedOnly`, lib/health.ts); an untracked one is not there at all.
- The usage page speaks Settings' language: sections (Right now, Spending), each a card of rows; every account's windows
  as meters (amber from 75%); accounts with nothing used fold into one line ("4 windows at 0%"), and so do providers
  whose API tells no balance (their pages inside); a zero is a quiet line, not a big number; the bars stack the plan
  and paid parts; each plan is named by its provider ("Mistral Vibe plan"; "Claude plan" where the run names none), one with no reference
  price counted by its runs and "not billed", never $0. How the runs went (signals for tuning tazuna) is not on it: nobody but
  us could do anything with them (design review 55; `bench/realuse.py` prints them).
  Spending's range is one button by its heading, naming the range, with the window's menu (PopMenu; nine keys in a
  Segmented were wider than the row): the last 15 minutes, hour, 3 hours, 24 hours, 7, 30 or 90 days (30 at first), All
  time (since the first run) and Custom range…, whose two date and time fields (the system's own) stand under the heading,
  start never after end (moving one past the other takes the other along); the choice is kept. Everything in the section
  follows it, the line under the heading saying which ("The last hour from the run log.", "Everything in the
  run log, since Oct 6 (the first run).", "Nov 20, 2pm to Nov 26, 1pm from the run log."). A bar is a minute, 5 minutes,
  15 minutes or an hour for the four short ranges (the minutes and hours a rolling window, its first bar a part), a day
  for 7 to 90 days (from a midnight: 7 days are seven bars), and for All and a custom range the finest of those that draws
  at most 60 bars, days up to 90 (as the 90 days), then a week (from a Monday), a month or a year; its axis and tip in that
  unit, times on the app's one clock ("Nov 25, 2pm" where not today), "max $0.60 per 5 minutes", "an hour", "a day". A
  range with nothing in it is one quiet line ("Nothing ran in the last 15 minutes."), no empty figures or chart
  (lib/usage.ts `spanOf`, its check in `demo`). Custom range… brings back the last one picked; no start before 1970. The
  page stays current while open: a rolling range moves on each minute, and the run log is read again after each turn.
- The sidebar lifts out what needs you or works (Needs you, Working); every saved conversation sits under the day it last
  ran (Today, Yesterday, This week, Earlier), two lines each: its title; its project and when (today its age, yesterday its
  time, this week its day, then its date). One open with nothing to do stays under its day with an accent dot (× closes
  it); "Open" is only for one the lists do not hold. A list where every row has the same place drops it (one line, the
  time on the right). No model on the row. Projects last, folded. The list fades at both ends.
- One that ended while another was on screen says New (`live-ink`) or Failed (`bad`) in the place of its time, until it is
  opened; one you stopped says nothing. The system's notification says the same, a failed one with its reason, never "done".
  In a narrow window, whose list is out of sight, the Conversations button has a dot in `warn` while another needs you.
- A question is answered only where it can be seen: no key reaches one that something covers (`inSight`, Approval.tsx).
  Over Settings, the palette or a dialog a message says that tazuna is waiting, with Show; it goes with the question.
- A pull request's checks: failed first (Fix, Fix all), then cancelled, running, and the rest folded past four. Cancelled is
  its own word, never failed, and never a tick. Asked for again each half minute while some run, only where they can be
  seen, and when the window comes back; an ask that failed keeps the last answer and says so.
- Pinned (design review 32) comes after what needs you or works and before the days, in the order they were pinned. A
  pinned one is listed there only, and keeps its place while it works; only one that needs you leaves it.
- Folders are in order of name and never move by themselves. A name is said once: where two are the same each has as many
  parents as tell them apart ("client-a/app"), and one inside another folder comes right after it, with the way from it
  ("api-gateway/packages/ui"); the parents are `faint`, the name in the row's own colour (lib/folders.ts, its check in `demo`). The same
  words wherever a folder is named: rows, header, palette, Move to, start page.
- A row's menu (right click, the menu key, Shift+F10; PopMenu) is the same wherever the row stands, in four groups with a
  hairline between (`menuGroups`): what opens it (Continue in a new conversation, Open in CLI); what changes it (Pin,
  Rename, Move to…); where it is (the file manager, Copy path); what takes it away, last (Close, Remove from the list). A
  folder's and a project's keep that order, New chat here first. A group with nothing in it leaves no line. The web page's
  own menu opens only on text, boxes, links and images, or with Shift.
- A name being typed in the list (Rename, New project here) is kept when you leave it; Esc drops it. A name that is
  taken is refused, in a toast.
- The list is one Tab stop: the arrows, Home and End move, ← and → fold, and it comes back to the row you left. What a
  row shows on hover is reached from it with Tab.
- A drag: held within 36 px of an end the list scrolls, held 600 ms on a folded folder it opens; only the places that
  can take it answer the pointer (`tz-drop`).
- A project conversation's header starts with where it works (design review 14, S1-a of `mockups/v14.html`): one button,
  a folder icon, the folder's name and its branch in a chip (main.rs `git_branch` reads the nearest .git's HEAD: read again on
  another folder, after each reply and when the window comes back; none outside a repository or on a detached HEAD), and a
  chevron (App.tsx `FolderPlace`). In a conversation its menu has "Branches" (the start page's list, above). A short header drops the branch first: when the name would be cut, or the title cut under
  120 px. Its menu: the path from ~ (mono, faint), Open terminal here (the work panel on its Terminal tab), the file
  manager, Copy path, under a rule the folders added to the conversation ("Added folders", each from ~ in mono with its ×)
  and Add folder… (the native picker; the core refuses the home folder, / and system folders; 2026-12-01), then under a
  rule the other apps it opens in, the editors installed (VS Code, Cursor, Zed, Windsurf)
  and the system's terminal (the header's own "Open in" until then: one place; the shell's `open_in` command: an existing
  folder, never a macOS package, and an app of its list only, each by its absolute path with a PATH of absolute entries,
  never a shell; only the terminal starts in the folder); with a side chat at the right, Open terminal here puts it
  aside where the terminal stands in the panel. The branch is read again when a command in this folder's terminal ends (a `git switch`
  there; on Windows, whose console does not say, a moment after one is entered). Where Claude keeps the session in a
  worktree (the core's `worktree_isolated`) a chip follows the folder, "Worktree only" with a lock, the branch chip's look;
  its menu says what it means in one line, the worktree's path, and Leave isolation (a message to the agent, "Asks Claude.
  The worktree stays." under it; `WorktreeOnly`, App.tsx). A plain chat's header says "Chat" and nothing more. The title comes
  after them once the message it is made of has scrolled out of sight (design review 55: until then it stood three times on
  one screen, in the header, the sidebar and the message; a screen reader always has it). A project's row in the sidebar has its path from ~ as its
  tooltip (the real home only: /Users/Shared stays whole). Its model
  picker ends with "Try on several models…" and the where-it-runs menu has "New conversation in a worktree" under the
  project: the palette's own actions where they are looked for (design review 14).
- The model picker shows the conversation's model first ("Current"), even when it cannot run, with its reason; a row that
  cannot run says why under its name (a key to add, a sign-in), and where its price would be "on your plan" the right says
  the reason in a few words instead ("not installed"); a priced row keeps its price there. Above the box it opens as tall
  as the room there and keeps that height, so its search field never moves (it grew from its bottom and the field jumped);
  the list scrolls inside, the fade and the room under the last row only while it scrolls; its last row, "Try on several
  models…", is one of the rows the arrows reach.
- A row of the picker is one line: the name, then in faint what tells it from its neighbours (a pin: provider and effort
  levels; in a search, the levels under the model's name), the price on the right in one column. What is needed least is
  last, where a narrow row cuts it; the hover has all of it. Two lines a pin showed two and a half on the start page. In a
  search, one ID on several providers is a group under the model's name ("GLM-5.4 | 4 providers"), the current one first;
  a provider named in the search keeps its own group. No row is marked best, cheapest or fastest (design review 33).
  300 rows are drawn at most, the current model's providers always among them. If the picker fails, its button stays and a
  small menu in its place says so, with "Open it again" (0.15.2: it went without a word, and its button with it).
- Prices in words: "from" where a gateway picks among several providers and this is the lowest, "varies" for a router,
  "free" only where nothing is charged. "was …" (input and output; the hover has all three) beside a
  price that moved by a tenth or more since you last looked, in `warn` when it rose, once. "none" is an effort level, "no effort levels" the lack of them.
- Rows hold still under the hand: once the pointer moves over the list or the keys walk it, lists that arrive change
  prices in place, mark what has gone ("not in the provider's list now", no longer to be picked, still in its place)
  and leave what is new to "Show 3 new" in the search bar (a line under the rows covered the one under the pointer). A
  pin that cannot run stays in its place and says why.
- A list that could not be renewed says so under the rows: whose, how old, why, and Try again; several in one line. The
  button beside the search reads all of them again, its tooltip with the age of the oldest.
- Two items with a hairline between them (`Sep`) have a space for a screen reader and for a copy: the line is drawn on
  one. Spans side by side in a row get a real space too, never a margin alone.
- The command palette ranks a label's matches above those found only in a hint or keyword: a label that starts with the
  word, then one with a word that does, then one that holds it; each group where its best row falls ("set" listed Auto,
  whose hint says "reset", above Settings: design review 14).
- A conversation's title is its first message made short by rules (no polite opening, its first sentence, about 60
  characters at most, cut at a word, a capital; where what the cut leaves is short, 24 characters, or 4 words in 32, the
  whole first sentence, 84 characters at most, with no "…" and no "— rest": design review 14); a name the user gave stays as given. The header shows the title, then in faint what the
  title left out of the first message after its words ("— just an image."), nothing where that cannot be said (never
  the whole message again).
- The review is a pane over the conversation, header and box included (Esc or "Conversation" goes back): the scopes and
  Unified or Split at its top, the changed files on its left (A, M, D), every file's diff one under another; the words
  that changed inside a line are marked; Stage and Revert per piece and per file (a file's revert takes a second
  click); a click on a line writes a comment, and the comments go to the agent as one message. Its rows are a step's
  (CodeRow): one look for a diff wherever it shows.
- The transcript is a document, not two-sided bubbles: no speaker labels (your message is the field block), a reply's
  steps folded into one line ("Worked 41 s | read 2 files, ran 3 commands"; open while it runs, a click unfolds it), prose,
  then a change card (a row for each file with its +/−, the row itself opening its diff; the checks; Review and Undo; once
  undone it says "Undone", with Redo, and its rows open nothing) and its metadata line (cost, tokens, cached, time). With another
  conversation at work in the same folder, its files are not on the card; one that either of them may have written says "by this or
  another conversation", and Undo leaves it as it is (review 56: Undo in one conversation had deleted the other's file). A step says what came
  of it without being opened (design review 55): the lines an edit changed, how many tests passed, its time from one second
  up. How it went is decided once, in the core (`Tool::failed`, `unclear`, session/ran.rs), and the terminal shows the same:
  the red sign where it failed, also behind a pipe that hides the exit code, by the build's own last lines; a grey tick ("⌁"
  in the terminal) where nothing tells, its title saying why; "refused", "declined" and "stopped" are no failures. Tests are
  counted over every run of a command, without the skipped ones, and stand at a reply's end only while nothing changed after them.
  A command and what it printed are one box, in the colours it printed (`Printed.tsx`, `lib/ansi.ts`). A short
  word the model wrote before a later step ("I'll look at the folder first.": one paragraph of about 280 characters or
  less, no code block, table or list) is a quiet line in the fold, in its place; longer prose stays in the answer (and in
  Copy), so an answer followed by a to-do step is not folded away. A declined step says its plain verb ("Edit main.rs | declined"). A change of
  model that goes on in a new session is a quiet divider ("continued on Mock Coder 7B"); the conversation above it stays.
- Earlier conversations the agent looked up (components/Earlier.tsx, lib/earlier.ts; `review/earlier.cjs` checks what follows)
  are steps in words: "Searched earlier conversations | refund rounding | 3 conversations", "Searched an earlier
  conversation | refund | 2 messages" where it looked in one, "Read an earlier conversation", its title and the message's number, with Open beside it; the fold says "looked up earlier conversations". Never the tool's
  name, a conversation's short name or the instructions the model gets with a result. Unfolded, a search shows each
  conversation once with its messages under it (time in one column, what you asked, the reply, the words found on
  `accent-soft`), all six in view without a scroll; a message read in full is drawn as it went: yours beside a rule, the
  answer as prose, a command over its output, an edit as lines out and in. Every row opens that conversation at that
  message; one that is in no list any more says so. A hit in ⌘K's Messages opens at its message the same way.
- A chat named by its ID (lib/chats.tsx, lib/chatbox.ts; `review/chats.cjs` checks what follows) is its title in the ID's place, on a quiet ground with the chat's mark (in the terminal in the accent): in the box, in a sent message, in an answer, in another chat's name. Never the ID and the title both: two marks
  for one thing read as two things, and taking one out takes the other. In the box a title is one piece for the caret, the selection and the delete key; copied, it is the ID again. An ID that is no chat's stays as written, with a quiet line under the box before
  it is sent. What went along stands under the message in one line ("With a summary of that chat, about 900 tokens") and opens to the words the model got. "Copy chat ID" is in every chat's menu, greyed with its reason where there is none, never missing.
- A recording a model listened to for one that cannot hear (components/Heard.tsx, lib/hearing.ts; `review/listening.cjs` checks what follows) is a step in words: "Listened to sounds/jump.wav | 0.4 s", "the page's recording" for what the browser
  kept, never its short name. Unfolded: the player first (Sound.tsx, small), since the user can judge best; the question; what was heard, a line for each moment with its time, the answer to the question on top; then small what was measured, who heard it and for how much, and that it can mishear.
  A line plays from its place and is lit while that is heard; with nothing to play (the recording is gone) lines are no buttons. The recording is the one that was heard, kept apart, not what the file has become. One that failed is a failed step with its reason and no words in place of an answer.
- Who does a single job is chosen in Settings, Models by job (components/Jobs.tsx), the one page for every model that is not the one you talk to: the subagents first, then "Sees and hears", "Makes things", "Finds and decides", "Cost and files", each a name on the left. A part this core has nothing in is not named. Every job is one row: what it does, a button with the model ("Off" until one is picked), and under it who gets what you hand over and what one costs. The button opens the same list everywhere (components/JobPicker.tsx), which also turns it off.
- A model that looks or listens for another is tried before it is taken: the button waits with a turning mark and the words under it say what is happening ("Showing it a test picture", "Playing it a test sound"). One that fails is not picked; the one before stays, and the row says who failed and why, with its provider, since the same model may come from several. In the list each has its result beside its name.
- A picture one model looked at for another (components/Sight.tsx, lib/seeing.ts; `review/sees.mjs`) is a step in words with the picture, what was asked and what came back. At the message box the line about it stands under the attached picture, and only where the chat's model takes none: who looks and what that costs, or a way to pick somebody. It is never there for a model that sees. Its money, like a listener's, is a provider's on a plan too: a price in the receipt's Tools row, a line "Paid to SubRouter for listening" ("for looking at pictures"), never within "not billed".
- When a role of a build runs is a control, not a sentence with an underline (the user missed it there): a button with its choice and an arrow under the role, "when it helps", "at the end of every build", "only when you ask". The reader and the worker have none, since they run where the work needs them.
- A build before its plan has one line where the plan will stand, "Reading the project first, then the plan" (`PlanComing` in components/Plan.tsx): minutes of nothing looked like a build that had not begun.
- Automations (components/Automations.tsx, lib/automations.ts; `review/automations.cjs` checks what follows) have no form. One
  is a message box as everywhere, and under it one sentence that says when, where and how it runs; its words are its controls
  (`tz-word`: ink over a dashed line, `accent` under the pointer and while open), each opening a menu with a line on what a
  choice means. A day and a time are words too ("Fri, Dec 25 at 5:30 PM") and the system's field only while they are edited: its
  width differs by engine and clock. The same sentence reads back what is set. The page lies over the conversation as the review does: Esc goes
  one step back, from a menu, from one automation to the list, from the list to the conversation. The list has the next one
  first, each with its last result in one line and one switch that turns it on or off where it stands (design review 55: a row
  turned off jumped away under the pointer); one's own page has its runs, a result in two lines at most. Marks: a dot for
  a new result, a tick for one read, the red sign for a failed one, a dash for a run that was skipped or had nothing to
  report. What a run left out stands under it in `warn` ("Left for you: git push --force"), a copy's branch in `faint`. "Try
  it" on a new one keeps it off and runs it once. The word for a risk ("may do anything") is `warn` in the sentence too.
- Send later is the clock beside Attach. A message that waits stands over its conversation's box in one line: when, the
  words, Send now, Take back.
- A step unfolded draws its code as code (review 14, steps; components/Step.tsx, lib/steps.ts): an edit as a diff (the
  lines the old and new text share as context, the rest removed then added; a multi-edit's pieces under a thin rule),
  numbered as the review numbers the same lines: old numbers on removed and unchanged lines, new on added and unchanged
  ones, the review's two columns (`placeEdit`, lib/unidiff.ts). They come from the turn's real diff of that file (the
  review's op with its path, which also says the project's folder in the repository, so a project opened at a subfolder
  is numbered too; asked when the step unfolds, never while folded, kept per conversation, turn and file, the newest 64,
  asked anew after Undo, a rewind, Retry or another conversation), where the edit's lines are one run of the diff's,
  each of its kind and text (an edit that begins or ends inside a line: the rest of that line the same before and after
  it; an unchanged line past git's three of context counted, not compared), in exactly one place; in a file the turn
  made, its new text found once in the file's text, new numbers alone. Anything less certain has no numbers, never wrong
  ones and no error, and none while the diff comes: the same change in two places, replace_all, a piece a later step of
  the turn may have rewritten (a later edit of the file whose old text shares a worded line with its new text, a later
  piece of the same multi-edit, any later write of it: lib/steps.ts `rewritten`), an edit that failed, was declined or
  stopped, an undone turn, a snapshot gone (a conversation opened again), a file outside git or the project; a
  multi-edit's pieces each on their own, in one gutter's width (one without numbers keeps an empty gutter). Claude's
  older Edit that numbered a snippet in its result is numbered from it only where its turn has no change card; a
  write as its text with its line numbers under a faint "whole file, 10 lines" ("new file" only where its result says it
  made one: before it, or after the own loop's "ok", it may write over a file); replace_all under a faint "all
  occurrences"; a read's lines with claude's numbers moved into the gutter (the own loop's numbered from its offset as the
  core reads it, "100,140" too, its notes unnumbered, never a "12→" read into its text: a TSV's first column is its own); a command that prints one file (cat, head, tail, nl,
  `sed -n …p`, bat, on one path) coloured by that file's language; `grep -n` and `rg -n` with the numbers in the gutter
  (a search over several files: each file's name over its lines). A long line wraps under its own indent, two columns in,
  in the code's column, never under the gutter. Anything else stays plain mono. An edit's or a write's result that only
  says it worked, all of it ("…updated successfully.", "File created successfully at…", "ok") is not shown under its
  diff; an error or any other words are (a hook's, replace_all's). Long code keeps the box's height and scrolls; a box
  draws 1,000 rows at most ("… 5,000 more lines"), colours its first 60,000 characters, and a line over 2,000 characters
  is plain and unmarked (one minified line of 476 KB froze an approval for 32 s; it is drawn in 0.15 s). What a step
  draws is drawn once per content, not once per view of the reply.
- Paths in a step's title, a read's line and an approval are from the conversation's folder (outside it, ~ for home): the
  folder faint, cut from its left when long, the file's name in ink and never cut, the whole path on hover (`PathLabel`);
  the approval's wraps instead, never cut ("~/other-app/…" cut from the left read as inside the project). A command's
  leading `cd "<the project or a folder in it>" &&` is not shown, in the step's title too; a folder in it is a faint "in
  src/routes" before the `$`; a cd elsewhere stays ("cd /tmp && rm -rf build"); the whole command is on hover and in the
  box's Copy.
- An approval asks in its title ("Allow a shell command?", "Allow this edit?", else "Allow <tool>?"). One of an edit or a
  write shows what would change (the step's own diff rendering, an edit's without numbers: the window does not know the
  file's text before the turn ends; in a scroll of its own under the file's name, which is
  the core's own made-safe path); a command shows as itself, each line on its own and all of them: a script taller than its box
  says how many lines there are to scroll through, and the box takes the focus (review 39; cut at 400 characters, its last lines
  were allowed unseen).
- A message answered by the router as a chat carries an "answered as a chat | send to agent" tag. One the agent answered in
  a chat's place (the chat said it had to look something up, or you sent it there)
  carries "answered by the agent" and why the same way; a plain chat's answers have Send to agent beside Copy.
- The work panel: Changes and Checks first (what the panel is opened for; design review 16), then Stats (this turn or the conversation: In, Out, Cost and Calls as tiles, a sparkline for time to first
  token, speed and the share cached per call (the In tile's share is "from cache overall"), the context against the model's window; data marks in `live`; the user, 2026-11-25,
  `mockups/v11.html`; a sparkline of fewer than 3 points is left out, never an empty box with "–", and a zero is quiet text,
  not a big number; the call in flight counted in every frame while it streams: Live stats in Motion. Or, by Settings › Appearance › Stats, rows on the desk with no boxes (design review 14, S4 of
  `mockups/v12.html`): the label left, the value right in tabular figures, rules between; a row with nothing to say left
  out, a zero quiet, a 2 px line at a row's right only from 8 calls, no live dot). Changes: the files this conversation changed, the branch, Review; Checks: tazuna's runs after a
  turn. Then Pull request (state, CI, Checks and reviews), your messages, then the user's own panels.

## Components we own
Segmented (a raised key, `key`, on a `field` track, lighter than it in both themes; the `selected` fill is only a list's
selected row; a radio group: one Tab stop, the arrows, Home and End choose), `quietButton` (every bordered button that is
not the accent one: Cancel, Later, Diff, Review, Retry), `accentButton` and `dialogShell` (420, 600, 780, 860 or, for the sellers' table alone, 1200 px wide, never past the window less 5 rem, the
`pop` shadow; its body is `main`, its groups are `card` with a hairline; the command palette alone keeps its own
geometry: 560 px near the window's top, at most 60% of its height), Swatches (the accent's: round, a radio group with
Segmented's keys, the chosen one ringed in ink), CheckRow (several that can be on together: a drawn 14 px box, the accent
when on, the model picker's row hover, Space toggles; never the browser's checkbox), PopMenu and `menuItem` (a menu at a
point: a row's right click, a header button's menu; `tz-pop`, arrows, Esc; under its button, else over it, as tall as
the room there, never on it), all in `components/Controls.tsx`; the receipt (`components/Receipt.tsx`: Slip, AnswerSlip, ChatSlip) and its picture
(`ReceiptPicture`), the review's commit box (`CommitBox`), the question before the window closes (`Leave`), the recorder of a
shortcut (`ShortcutKeys`), what a command printed (`Printed`), the start page's ledger
line, the work panel's tab; Mark (`components/Mark.tsx`); sidebar item (two lines, or one when its place repeats), open row, group heading, project group, thread dot (idle, running), badge; header crumb, cost and
panel button; message (user, agent, chat), work fold, tool step, change card, metadata line, routed tag; the conversation's
numbers (components/Stats.tsx `ConvNumbers`: the composer's strip, each part a button to Stats; `Num`, a live number's
growing box; `Tokens`, the Working row's count); composer with
its sentence on the start page (`tz-word`) and, in a conversation, pills (mode, model with its effort; one style: no fill, an icon, sentence-case words, a chevron where a menu opens,
a hairline in `line-strong` on hover and focus, the first one's icon where the box's text starts: design review 14, S2;
the mode pill tinted by the freedom it gives: full warn, with a 55% warn border, a 12% warn ground, a filled shield and
"Full, never asks" where the row has 520 px, plan `live`, the others plain, design review 13, D4) and send, their menus placed by
one rule (usePlace: above the whole box where it fits, else below it, else from its button over the box; its left edge
on its button's; where that leaves a strip of under 260 px, over the button too, as tall as the window lets it; its room is the scroller around the box or the frame, `.tz-frame`, never the window; one menu
at a time, and a second click on its button shuts it); completion menu and attachment chip (Composer), a picture in an answer and the viewer (`Figure`, `Viewer`, components/Pictures.tsx), a diagram (`Diagram`), a table with its row and its chart (`AnswerTable`), jump to latest, tooltip (`.tz-tip`: every `title` shows
in it, lib/chrome.ts, only after the pointer really moves onto its element: a row that slides under a still pointer gets
none); answer copy; error card (the provider's message in words, with a capital, its error codes left to the raw reply, said once even when the answer repeats it; Retry runs
the last failed turn again without a second message, on the last reply only; its raw reply on request); code
block with its language and copy, which stay in view while a long one goes by; code row (components/DiffView.tsx `CodeRow`: a diff's or a file's line, its gutter, sign,
colours, marks and hanging indent; the review's and every step's) and path label (`PathLabel`, Step.tsx); work panel section (Stats, Changes, Checks, Pull request), the panel's tabs (`WorkPanel`, App.tsx), a subagent's avatar,
the subagents' pill and popover, the Subagents tab and its detail, a subagent's transcript row (components/Subagents.tsx), the terminal and its session tabs (components/Terminal.tsx), the header's folder (`FolderPlace`, App.tsx), the edge that sizes the panel, the sidebar and the terminal (`PanelEdge`, Rail.tsx), a provider's usage line
(`UsageLine`, SettingsView.tsx; its states `usageState`, lib/health.ts), sparkline, stat tile and
stat row (components/Stats.tsx: a sparkline is one 2 px line, its last point marked, a tip "call N: value" on hover or the
arrows; a row's line is 56 × 14 px with no mark), usage bar, status bar. Reuse these before adding new ones; add new ones here when they are made.

## States
Design review 29 went through every screen in grayscale, every control's states and every accent on every ground
(`review/looks.cjs` checks what follows; run it before a colour or a control changes).
- Colour is never the only sign: a state has a word, a shape or a place too (+ and −, a check or a cross, "stopped", the
  chosen row's edge). A window in grayscale must say the same.
- One chosen row in every list (the sidebar, Settings, the review's files, the palette, the picker, the / and @ menu):
  the `selected` fill and a short round bar in the accent at its left (2.5 px wide, 20 px high at most, a little in from the
  row's edge; an edge the row's full height bent round its corners: design review 55), kept under the pointer. Its fill has
  a hovered row's lightness under every accent (1.00-1.09:1), so the bar is what tells them apart. A chip has its accent
  border instead, no second ring.
- One row shape in all that floats (`menuRow`, Controls.tsx): 5 px in from the menu's sides, 7 px corners, its words 12
  px in, under a heading's. A footer under a rule runs edge to edge.
- Pressed: the fill goes from `hover` to `press` at once and eases back, on all that lights up under the pointer; it
  goes in, so it is darker in both themes. Buttons with a border or a fill of their own also shrink 1.5%. What answers
  by itself (a Segmented, a switch, a swatch) has nothing more. Faint words go up to `muted` on it; a result's colour
  reads 4.2:1 there, for that moment.
- Cannot be used: flat (no fill, a `line` border, or `field` for the accent button, as Send), its words `faint` and
  never see-through, no hover, the arrow for a cursor. Busy ("Saving…", aria-disabled) or not yet ready keeps its look
  at 60%. An icon alone goes to 40%.
- On and off differ in shape: a switch on is a filled track with a full knob in `on-accent` (white on a dark theme's
  pale accent was 1.7-2.6:1), off an outline with a smaller one. The outline of what is off, and of an empty box to
  tick, is `control`, 3:1 or more; every other hairline stays quiet.
- Corners: 4 px on what sits inside a line (an icon's button, inline code), 6 and 7 px on controls and rows, 10 px on
  cards, 14 px on what floats and the composer. A corner in a corner is the outer one less the gap (a key 5 px in a
  track of 7). Shadows are the three in `elevation` and nothing else; a key has a hair of one.

## Motion
- A toast stands over the message box and over what stands on it (the trust notice, a question, the goal: all in `data-foot`), over its middle where the box is not the window's; at the window's foot on the start page, whose box is in the middle, and in Review;
  over a page that reaches down there, under the page's foot, never on its rows.
- CSS transitions of 120-200 ms with the easing above; panels slide, toasts fade. One time for every hover and press,
  .12 s (`--default-transition-duration`): buttons took .12 and rows .15, side by side.
- Every dialog comes up over its backdrop (`tz-dialog`, the backdrop `tz-fade`); a menu or popover opens from its button
  (`tz-pop`). The backdrop is `scrim`, frosted: paper over the window in light, a shade darker in dark (review 16), never
  the ink colour (in dark mode that lightened the window). It covers the whole window, the status bar too (review 55).
- From the start page to a conversation and back the message box glides to its place (260 ms, `boxGlide`, lib/glide.ts: it was
  in the middle in one frame and at the foot in the next), its sentence or its pills fading in; what stood around it leaves as
  a fading copy (`leaves`) and the conversation comes up under it (`tz-come`). From one conversation to another a short fade
  (`tz-swap`, .14 s). One that takes longer than a moment to open shows the outline of one (`tz-late`, after .2 s), never an
  empty page and never a spinner at once.
- A receipt's picture comes out of its slot as a till prints it (`tz-prints`, .56 s), once.
- No animated backgrounds, particles or glow; streaming text is not animated per token. Two shimmers: the light sweep over
  a running step's words (`tz-live`), and the reply's live status, slower and to `live-ink` (`tz-shimmer`, 1.8 s; design
  review 13). Both go in steps of 50 ms: 20 frames a second look the same and cost a quarter less of a core (review 37). The
  working mark writes its four strokes in order, 2.8 s a round. Under a dialog all of it stands still (`data-covered`,
  lib/dialog.ts); what is in the dialog goes on. A step that waits for the user has not started: a still `warn` dot.
- What changes its height in place (a table to its chart, a diagram to its source, a picture loaded) glides there, and sorted
  rows slide to their places (`lib/glide.ts`: 180 ms, none under reduced motion).
- At rest the window draws no frame, sets no timer and changes nothing on the page. A clock runs only while its number
  can change, no faster than it needs (Claude's cache: as its minute ends and every 15 s, never once it is cold).
- The Stats' numbers move to a call's new values (450 ms, easing out) while a reply runs, the newest point growing in
  from the one before; otherwise, and under reduced motion, they jump.
- Live stats (Settings › Appearance, on by default; the user, 2026-11-26): while a model call streams, the composer's
  numbers, the Stats and the Working row's "↓ tokens" (a side chat's too) follow it every animation frame (at most 60 a
  second), from the core's `live` estimate of the call: its output at ~4 characters a token (Claude's thinking by its own
  count once that comes, not its summary text on top), its input, the input's cost and the output's price at the call's
  prices. None while a call waits to be tried again; its time to first token counts from the try that answers. A router
  chat answer beside the agent keeps its own call (the agent's count does not reset or end with it). Its output counts
  from where it stands to the core's newest figure over the time the last step took (`Count`, lib/live.ts, with its
  check): never past that figure, never back. The context grows by it; the cost is the finished calls' plus the input's
  and the counted output at its price (the price rules above: a reply on a plan says "at API prices, not billed" while
  it runs too, when it and the finished turns are all on the plan; a paid call among them, "so far"; free stays free); the
  speed is its output since the first token over the time since then, by the core's rule for timing one (20 tokens, 5
  pieces, half a second, no burst over 1,000 t/s), and its time to first token counts until the token comes. A call's
  start moves the context and the cost by its input: they ease there (450 ms), never jump. The Stats' sparklines carry the
  call as their newest point, moving with it, but a tile comes for 3 finished calls only (one for the call in flight went
  at its end). The running figures are estimates, drawn in `muted` in place of `ink`, in the strip and in Stats alike (a
  "≈" would come and go and move the row), and ease to the exact ones (450 ms) when the call ends; a count (tokens, money,
  time) whose estimate ran over settles there at once, never counting back down (the estimate ran over in 285 of 1,011
  recorded Claude calls). The context is the last call's input and output, what the next call carries, between calls as
  while one runs (the input alone dropped at each call's end and jumped back at the next start). Digits in tabular
  figures, and each moving number's box only grows while the reply runs, so nothing beside it shifts. Only the numbers'
  own small components draw, never the transcript, and only in the frames where a digit they show moves (`useLive`,
  `useFrame`: one shared frame loop), while a call streams and they are on screen (a hidden window has no frames). Under
  reduced motion they take the core's figures a few times a second with no easing (none while the window is hidden).
  Off: they move as each call ends, as before.
- Rows move, they do not jump: a sidebar row that changes group slides there (200 ms, kept by the conversation's id)
  from where it is on screen, also in the middle of another slide or in a scrolled list; headings slide with them
  (`data-slide`), new rows and headings fade in, and the row that passes most of the others, the one that changed, goes
  over them. What comes under an answer as its reply ends opens in 180 ms while the steps above fold (`After`,
  Transcript.tsx). An error fades in (.15 s); a question comes up as a message does (`tz-enter`). A reply's steps unfold
  and fold in height (180 ms and 150 ms). The fold's close keeps its last frame until the body is taken out (`fill:
  "forwards"`, `useFold`, Transcript.tsx): without it the finished animation let go for the frame before that removal
  and the whole slip flashed back at full height on its way out (the user's recording, 2026-11-26); a second press while
  it shuts reverses it from the current frame. An interrupt during opening closes from the height already drawn. A large
  source preview closes without copying its entire DOM for a fade.
- What closes fades out where it was (`tz-out`, 110 ms; lib/chrome.ts does it for every menu and dialog, and for what
  carries `data-fades`: toasts and the arrow back to the end; the columns beside the page `data-fades="under"`, so the page
  glides over what is leaving), and the work
  panel's column slides open and shut, the reading column gliding to the centre of what is left with it (design review
  14); over the conversation it opens as a popover does (`tz-pop`). While its edge is dragged nothing transitions
  (`tz-sizing`, styles.css): the width moves once a frame and the column follows the pointer; the keyboard's steps and a
  double click glide (the grid's 180 ms).
- A copy button says "Copied" for a second and a half from the last press, in the room both words need (`CopyWords`,
  Copied.tsx), to a screen reader too; one that could not copy says what to do instead. Every copy goes through `useCopy`.
- Selected text is the accent at 30%, not the system's blue.
- Honour `prefers-reduced-motion`: the working mark stands drawn whole, shimmers are plain words and spinners stay still.
  Elapsed time and status text still update. The active conversation, Settings section and review file share one bar in the
  accent. Review drafts are kept per conversation, scope and line in the window, separate from comments ready to send,
  and follow their line.

## Desktop habits
- UI chrome is not selectable; the default cursor everywhere but text fields and links.
- Keyboard first: Cmd-K palette, Cmd-N new chat, Cmd-/ shortcut sheet, focus states always visible: the accent ring on
  buttons and links; a text field whose box is the visible container shows its focus on that box's border instead
  (`outline-none` and `focus:border-typing` or `focus-within:border-typing`: `typing` is quieter than the accent, since a
  field you write in for minutes is not an alarm; design review 55). The message box has a soft ring in `accent-soft` besides.
- Tab reaches every button. WebKit on a Mac passes them by unless the system says otherwise; the shell turns that on for the
  window (`tab_to_buttons`, src-tauri/src/main.rs; design review 55), and what the message box needs has its own `tabIndex`.
  A dialog that closes gives the focus back to what opened it, or to the message box where that is gone: what is typed next
  never goes nowhere. A pick in one of the message box's menus gives it back to the box too (Enter after it opened the same
  menu again), and ⌘/Ctrl+Enter commits from anywhere in the commit's box.
- A part that throws stops alone (`Part`, Stopped.tsx; design review 55): it took the whole window along, black, with
  nothing to press. What can be shut shuts, and a toast says so; the conversation and the panels say it in their place, with
  "Try again"; and where all of the window is gone, a page says what is safe, with "Load it again" (and "Without plugins"
  where one runs). A new page, panel or sheet in App.tsx goes into a `Part`; a plugin's own places have theirs (`Slot`).
- The Mac's menu bar (File, Edit, View, Window, Help) has the window's own actions with their keys, each doing what its key
  does. ⌘W closes what is on top: the terminal's session that has the keyboard, a menu or a dialog, a review or the automations
  over the conversation, what stands beside it, the conversation (one at work goes on), and from the start page the window.
- Closing the window, ⌘Q and the Dock's Quit ask first while something would stop with it (`Leave.tsx`, design review 55): each
  reply, question, commit or push and running command by name, with "Close when they are done", which closes the window as the
  last of them ends, "Close now" and, chosen, "Keep it open". With nothing running they close at once. An update asks the same
  way before it ends a command; for the rest it waits by itself.
- One row at the window's top (design review 12, A2 of `mockups/v9.html`; it was three heights, ~40 px): on macOS the
  overlay title bar's traffic lights sit on it (tauri.conf.json `trafficLightPosition` {x: 20, y: 30}: centred on y 28,
  x 20 to 80 on macOS 26), then the brand (the sidebar's top row, 48 px: 8 px over the 40 px row) 12 px after them; the
  sheet keeps its 8 px inset and rounded top and its 40 px header is centred on the same line, as are a side chat's, a
  subagent's and the review's, and the work panel's first heading. In a narrow window the lights sit on the sheet's header,
  which starts after them with the sidebar's button (a dialog opening shuts that sidebar). The row is measured in the
  screen's points, not CSS px (`--tz-pt`, styles.css): the text sizes zoom the page and the lights do not. Windows and Linux have no lights (the Mac is told by the user agent
  inside Tauri, `macOverlay` in Sidebar.tsx): the brand sits 18 px in, on the same line. The sidebar's top row, the sheets'
  headers (their titles too: `data-tauri-drag-region="deep"`, which leaves the controls in them clickable) and the desk
  between the parts move the window. Native menus.
- A shortcut is written the Mac's way in the code and shown through `keysOf` (lib/types.ts): "Ctrl+K" on Windows and Linux.
- The console reader's window (review 14; main.rs `console_window`): a normal window on the provider's usage page (Qwen
  Cloud's Token Plan usage, Mistral's Subscription, Caffeine Inference's usage; signed out, the site's own sign-in first)
  with its sign-in in a store of its own. The page is the provider's and tazuna draws nothing on it (a bar over it hid
  Mistral's sign-in, the user): a visit says what it does in the window's own title, "Mistral Vibe usage: learning — open
  your usage page", then "Mistral Vibe usage: found usage data (3 fields and 5 lines), close when done" (`learn_title`:
  JSON fields and short lines of its start page's text, digits masked); closing it is
  done. Reading in the background is a hidden window, one at a time, none at all while
  no provider is tracked by its console. The window and its sign-in popups stay on the provider's sites, its own sign-in
  hosts and a short list of common sign-ins (Google, Apple, Microsoft, GitHub's sign-in pages; main.rs `nav_ok`), over
  https; a link anywhere else opens in the browser (one tab every few seconds at most, an OAuth code or token never) and
  the window goes back to its last page; a page that keeps sending it away closes it (a hidden reading opens nothing). It
  reaches one command, `report`; every app command answers only the main window on the app's own page, called from that
  page (`main_only`, by the request's Origin: the CSP's `connect-src ipc:` keeps Tauri's IPC on its own protocol, which
  carries one).
- One clock (`clock`, lib/clock.ts), as this computer writes the time: "9:39pm", or "21:39" where its day has 24 hours (the
  web view goes by the language alone; the shell asks the system; design review 55). A tooltip repeats nothing the control already shows whole; a cut title's
  tooltip is the whole title (the first message), never the cut one.

## The phone (`phone/`)
The same paper and ink on a small screen (chosen 2026-12-24 from the clickable mock-up): one column, the reply in the serif, one accent, hairlines. It is built from the window's own reading
of a conversation (`src/lib`), so both say the same words; what a finger needs is its own.
- One thing a screen: the list, a conversation, its changes. The next one comes from the right and the last one goes back there; a sheet comes from below for a choice, and is pulled down to close.
- What waits for the user is first in the list, with its buttons where it is safe to answer from there (a command shown whole); an edit or a question opens the conversation.
- What is at work has the turning ring of the window's list: before its title, and on the line that says what it does now. Nothing beside it moves.
- A question stands over the message box, where the thumb is. Its yes counts from a moment after it is seen, so that a tap meant for something else allows nothing.
- A short note ("Copied …") comes up over what stands at the foot of the screen, the box or a question, however tall that is, and goes once one writes.
- What a finger hits is 44 px, never under 36. Text 15 px, a reply's 17, nothing under 12.5; 4.5:1 in both themes.
- Motion says where something came from: 120 to 200 ms, a sheet 240; numbers and bars go from the old value to the new one (now, 7 days, 30 days). With reduced motion nothing moves.
- Numbers are few there: what is left of each plan and balance, and a day's, week's and month's spend. The rest is at the computer.
- Away is a state, not an error: what was open stays readable, what is written waits and says so.

## Do not
Inter or purple-blue gradients; glass, glow, neon; cards inside cards; an icon tile above every heading; stock shadcn
zinc with default radius; sparkle icons or emoji for "AI"; colour as decoration; two-sided chat bubbles; invented
numbers; a dark mode added at the end.
