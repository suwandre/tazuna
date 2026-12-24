# PC footprint: 0.4.9 baseline

[Generated comparison and charts](../docs/PC-BENCHMARKS.md). This notebook preserves the methods, pilots and exclusions. The public report uses the validated AC panels instead of pooling them with earlier screening runs.

The first round is on the M5 Pro Mac (18 logical CPUs, 48 GiB, macOS 26.6). Keep the Windows PC and the smaller Linux VM in **separate** tables when measured. A shared VM is not a direct proxy for a physical PC; record its CPU and memory limits and CPU steal time.

## Offline preflight (not a benchmark)

On this Mac, from the project root:

```sh
root="$HOME/bench-homes/pc-049-m5"
taskpolicy -b python3 bench/pc_preflight.py "$root" > "$root/logs/preflight-$(date +%s).jsonl"
python3 -m unittest discover -s bench -p 'test_pc*.py'
python3 -m unittest discover -s bench -p 'test_idle_footprint.py'
```

Use a dedicated staging directory with `bin/` entries for `CLIS` in `pc_preflight.py`. It can link to existing installations; recheck versions before measuring because symlinks can change. The pinned tazuna executable has SHA-256 `987e165bf8853458ed698c9d5d8f76de0d94aceaf81b4fa1e191af73fa2494e8`. Hermes needs its own persistent install home in `tools/hermes/`, not a link to a personal home. Other homes and all test repositories are temporary. External IP connections are blocked and the script does not send any prompts. Keep raw screen previews local.

Preflight samples machine-wide CPU over five one-second windows. Load is metadata, not a veto. A nonzero exit signals a missing tool, failed check or incomplete launch. `complete` only means the process stayed up and emitted text, not that it accepted input.

## M5 Pro screening, 2026-12-14

**Normal use, not a controlled ranking.** 22 installations, 19 eligible terminals, 95 launches and 57 idle samples. The Mac changed from AC to battery during the round. Memory pressure was normal at both ends of each trial. Other apps' CPU isn't added to a harness's CPU, but scheduling, hardware caches, network retries in offline mode and power management can affect the numbers. Host load includes the test itself. No model calls.

[Storage rows](realwork/pc-storage-049-mac.jsonl) and [screening rows](realwork/pc-screen-049-mac.jsonl) include versions. Medians, memory and storage in MiB, times in ms. **Input** is launch to seeing a marker typed into the composer, not time to a model response. Peak is sampled RSS only up to that marker; memory can keep rising afterwards. Wakes are interrupt wakeups per second; B/s is bytes sent to the terminal while idle. CPU is percent of one logical core.

| CLI | Install | Shared runtime | First text | Input | Peak | Idle RSS | Idle CPU % | Wakes/s | B/s | Exit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| tazuna | 7.49 | — | 77.6 | 97.3 | 137.3 | 14.4 | 0.1762 | 56.8 | 26.7 | 21.6 |
| Freehand | 45.96 | 68.3 | 145.3 | 147.6 | 55.3 | 55.8 | 2.4348 | 40.4 | 181.8 | 299.2 |
| Kimi | 59.39 | 139.8 | — | — | — | — | — | — | — | — |
| Dirge | 65.94 | — | 45.4 | 67.6 | 35.0 | 33.5 | 1.7162 | 2314.1 | 40.0 | 116.0 |
| Gemini | 97.86 | 139.8 | 578.6 | 732.3 | 511.3 | 516.9 | 0.0056 | 0.5 | 0.0 | 456.3 |
| Crush | 103.57 | — | 98.8 | 116.8 | 113.4 | 105.1 | 0.1677 | 18.6 | 0.0 | 370.9 |
| pi | 120.43 | 139.8 | 187.3 | 202.2 | 148.9 | 151.4 | 0.0081 | 0.3 | 0.0 | 329.6 |
| Maki | 121.19 | — | 53.3 | 53.7 | 47.0 | 64.3 | 2.9677 | 87.7 | 21751.2 | 22.3 |
| Goose | 174.33 | — | 45.1 | 59.3 | 67.5 | 67.5 | 0.0014 | 0.1 | 0.0 | 265.4 |
| Copilot | 217.37 | 139.8 | 2236.3 | 2329.1 | 402.0 | 377.3 | 1.2849 | 8.6 | 23.5 | 372.9 |
| OpenCode | 226.77 | — | 715.9 | 731.8 | 456.4 | 577.6 | 2.2004 | 46.9 | 0.0 | 80.6 |
| Qwen | 251.63 | 139.8 | 445.8 | 865.4* | 284.9 | 292.3 | 0.3262 | 11.6 | 230.1 | 451.4 |
| Vibe | 271.89 | 65.8 | 28.5 | 446.9* | 111.8 | 352.6 | 0.5951 | 103.2 | 145.3 | 496.5 |
| Cline | 288.32 | 139.8 | 1058.0 | 1466.1* | 294.5 | 306.4 | 1.6415 | 89.7 | 0.0 | 261.2 |
| OMP | 288.59 | — | 1040.5 | 1077.3 | 631.5 | 763.8 | 1.7787 | 126.6 | 0.0 | 369.2 |
| Claude Code | 304.73 | — | 85.2 | 110.6 | 193.5 | 172.9 | 0.3749 | 15.5 | 4.2 | 271.1 |
| Kilo | 360.51 | 139.8 | 3026.7 | 3043.3 | 1428.6 | 1536.1 | 4.2024 | 21.6 | 0.0 | 330.3 |
| Codex | 419.61 | — | 276.9 | 292.0 | 49.2 | 137.3 | 0.7636 | 2.9 | 8.1 | 40.1† |
| Cursor CLI | 547.70 | — | — | — | — | — | — | — | — | — |
| Aider | 616.30 | 65.8 | 305.3 | 1001.0 | 193.0 | 193.2 | 0.0380 | 3.9 | 0.0 | 436.6 |
| DeepSeek Harness | 1053.99 | — | — | — | — | — | — | — | — | — |
| Hermes ‡ | 1854.26 | — | 804.9 | 1814.9* | — | — | — | — | 0.0 | 259.5 |

- Tazuna has one UI before a message. Standalone install 7.49 MiB, **312.22 MiB including Claude Code** for the subscription path. Its sampled launch peak varied from 116.9 to 150.6 MiB. Tazuna recorded no idle disk reads or writes, 605 bytes of home growth and no scratch files by size. Low idle CPU still came with ~57 interrupt wakeups/s, not a power measurement.
- \* Multiple marker attempts. **Do not rank these startup times**: changing only the retry interval from 400 to 50 ms in [five further launches each](realwork/pc-retry-049-mac.jsonl) gave Qwen 683.5, Vibe 148.2, Cline 1101.3 and Hermes 1699.9 ms. The repeated input itself can affect readiness. No idle measurements in that follow-up.
- † Exit is time from first Ctrl+C until the launcher exited, with another Ctrl+C after 250 ms if needed. Codex exceeded the two-second limit on the two short trials (forced cleanup); 40.1 ms is the median of the other three. No previously observed process identities remained 300 ms after exit or cleanup. Not proof that no detached process escaped sampling.
- ‡ A separate post-round check found an idle-exit Hermes gateway running from the staged runtime since the pilot. It had reparented and was not part of the measured process tree. Its staged instance was stopped and the directory rechecked. **Exclude Hermes from resource comparisons**: the raw rows cover only its foreground tree, with a warm gateway. The runner now stops on a live executable under the staging root between trials. This cannot catch every shared interpreter or service launched outside that directory.
- Kimi required project trust, Cursor required login, and the installed DeepSeek bundle only passed the headless help check, not a stock interactive profile. No comparable input results for those three.

## Single-input validation and local workloads, 2026-12-14

### Readiness

The new protocol sends **one** four-character marker after first text with terminal echo off. It records a missed input rather than typing again. In [24 diagnostic launches](realwork/pc-single-049-mac.jsonl) the immediate marker appeared 3/3 times each on tazuna and Claude Code but 0/3 each on Vibe, Cline and Qwen. In separate runs delaying input by 300 ms worked for Vibe and Qwen, not Cline. An absent marker does not tell us when a composer was ready. The diagnostics changed power sources; don't use them for timing comparisons.

[120 fresh launches](realwork/pc-startup-049-mac.jsonl), rotating order, AC power and normal memory pressure at both ends of every trial. All six displayed the first marker 20/20 times. Time to display input is measured from launch, not from the keypress. P95 uses the 19th sorted observation of 20. Tazuna and Claude Code were close: the difference between their medians is smaller than the runner's 10 ms polling bound.

| CLI | Median first text, ms | Median input, ms | P95 input, ms | Median sampled peak through input, MiB |
|---|---:|---:|---:|---:|
| Goose | 46.8 | 48.75 | 55.8 | 63.6 |
| Maki | 56.0 | 56.3 | 63.1 | 47.2 |
| Dirge | 46.15 | 67.65 | 75.9 | 39.3 |
| tazuna | 88.05 | 106.8 | 117.9 | 120.4 |
| Claude Code | 90.8 | 109.7 | 116.4 | 196.7 |
| pi | 191.2 | 207.45 | 222.1 | 148.8 |

### Headless screening

[48 runs](realwork/pc-work-049-mac.jsonl), all returned exactly the 807-byte answer. The server waits two seconds per call and sends 101 synthetic **chunks**, not tokens, spaced 20 ms apart over two seconds. The read variant requests one advertised file read first and checks the matching tool result for the fixture contents. It never substitutes a shell command. No read variant for Codex or Freehand in this pilot. Three runs per cell, AC, process-tree RSS sampled about every 25 ms. CPU ms is sampled cumulative tree CPU for the text run, not wall time. Peak is over the whole run. These small workloads do not measure model quality, throughput or cost.

| Setup | Text peak, MiB | Text CPU, ms | Read + text peak, MiB |
|---|---:|---:|---:|
| tazuna own loop, Chat Completions | 21.4 | 77 | 21.5 |
| tazuna own loop, Responses | 20.3 | 76 | 21.3 |
| tazuna own loop, Messages | 21.0 | 90 | 21.4 |
| tazuna via official Claude CLI | 184.7 | 230 | 189.3 |
| Claude Code | 168.4 | 127 | 176.7 |
| Freehand | 53.8 | 134 | — |
| Codex | 110.6 | 122 | — |
| pi | 150.7 | 312 | 152.7 |
| OMP | 675.2 | 895 | 680.4 |

The Claude path's median sampled peak was 16.3 MiB above stock for text and 12.6 MiB above stock with a read. The native Messages client does not run the Claude CLI. An earlier pilot hit the preflight's one-second API deadline and a process exit race. Both were fixed and the entire matrix rerun with absolute stream pacing; no earlier timings are pooled here.

### Interactive screening

[21 PTY runs](realwork/pc-ui-049-mac.jsonl), AC, three per setup. Each uses the same main reply as above. The simulator answers recognized routing and title side calls immediately and records them separately. The runner types four characters 500 ms into each phase, without submitting them. Echo is time to the marker in the captured PTY output as reconstructed by pyte, **not** physical display latency. It includes sampler overhead. Only three observations per phase: no tail latency claims. RSS and CPU are for the live UI and its subprocesses, excluding the simulator and terminal emulator. Bytes cover the full two-second stream, not bytes per second.

| CLI | Wait CPU % | Stream CPU % | Stream RSS, MiB | Stream bytes | Echo waiting / streaming, ms |
|---|---:|---:|---:|---:|---:|
| tazuna own loop | 2.72 | 5.06 | 23.7 | 17,039 | 2.30 / 2.30 |
| tazuna via official Claude CLI | 3.35 | 7.09 | 185.4 | 17,035 | 1.72 / 1.58 |
| Claude Code | 3.78 | 4.23 | 195.8 | 2,387 | 5.90 / 3.14 |
| pi | 3.01 | 11.31 | 157.2 | 27,573 | 2.11 / 1.20 |
| Codex | 2.42 | 8.78 | 145.0 | 7,885 | 13.67 / 18.65 |
| Freehand* | 11.78 | 12.75 | 59.4 | 10,667 | 3.91 / 4.01 |

\* Freehand showed the full answer, but no partial answer was confirmed at the midpoint in any trial. Don't assume identical streaming behavior. OMP made an extra agent request in all three interactive runs, so its rows are errors rather than comparable timings. Tazuna's UI sent roughly seven times as many terminal bytes as Claude Code for this stream. The two-second waiting phase also cost noticeably more CPU than waiting headlessly; measure longer sessions before optimizing.

### 100-turn interactive sessions, 2026-12-14

[All 18 sessions](realwork/pc-session-049-mac.jsonl) completed 100 verified turns each. Three repetitions per setup in rotating order, M5 Pro on battery, normal memory pressure at each start and end. One persistent terminal and isolated home per session, with history saving enabled. The simulator uses 807-byte text replies in 101 chunks (50 ms delay, 1 ms target spacing). This is an accelerated text test, not an hours-long coding session. Each numbered prompt must be visible before submission, the previous reply's unique ending must be present in assistant history on the next request, and the full new answer must render. The simulator handled 27 additional routing/title calls separately.

Median process-tree RSS in MiB after a short settling period, not peak RAM. Turn 1 is the working baseline: tazuna starts the Claude process on demand. Storage is median logical file growth in the isolated home from turn 0 until after exit, including recordings, logs and caches, not total disk writes. PTY output excludes launch and shutdown. Both are in MiB.

| Setup | Turn 1 | 10 | 25 | 50 | 100 | Home growth | PTY output |
|---|---:|---:|---:|---:|---:|---:|---:|
| tazuna own loop | 24.1 | 25.1 | 26.1 | 27.4 | 29.5 | 1.73 | 2.73 |
| Freehand | 60.0 | 71.1 | 72.3 | 73.6 | 75.5 | 0.81 | 0.97 |
| Codex | 145.5 | 152.0 | 155.7 | 160.1 | 168.9 | 13.46 | 3.40 |
| pi | 160.2 | 178.9 | 182.7 | 186.8 | 176.7 | 0.16 | 3.53 |
| tazuna via Claude CLI | 187.8 | 189.7 | 191.1 | 196.7 | 200.7 | 4.45 | 2.97 |
| Claude Code | 198.4 | 205.8 | 210.8 | 215.6 | 224.3 | 0.84 | 0.67 |

The own loop ended between 29.3 and 29.7 MiB. Tazuna via Claude ended at 200.4, 200.7 and 237.1 MiB versus stock Claude Code's 221.9–225.1 MiB. Its lower median did not hold in every run. RSS growth is not proof of a leak. A separate 10-turn file breakdown found `stream_event` lines in tazuna recordings alone accounted for 132,380 of 180,993 bytes in the own-loop home and 305,550 of 490,222 bytes via Claude. The replay and storage trade-off depends on chunk count.

### Concurrent interactive sessions, 2026-12-14

[84 group trials](realwork/pc-concurrent-049-mac.jsonl), M5 Pro on battery, normal use, three repetitions per measured cell. Each session has its own 120×40 PTY, temporary home, empty Git repository and simulator. Launches are staggered. After the last launch, settle for three seconds and sample five seconds of idle before the first prompt. The simulator waits for all the main requests before the two-second delay and 101-chunk reply. Sample the sum of the CLI trees about every 40 ms **during the common stream**, then take the median. All 366 sessions rendered the full reply and showed the four-character input probe before the common stream ended. Overlap was at least 1.992 s. No tracked process remained after shutdown.

Aggregate RSS during streaming, MiB. **These are measurements, not multiples of the single-session result.** Summing RSS can double-count shared pages. The sampler and the model simulator are outside the process trees.

| Setup | 1 | 3 | 5 | 10 |
|---|---:|---:|---:|---:|
| tazuna own loop | 23.8 | 71.2 | 118.6 | 238.5 |
| Freehand* | 59.5 | 178.1 | 298.2 | 596.5 |
| Codex | 145.0 | 436.5 | 729.8 | 1455.3 |
| pi | 157.3 | 473.7 | 768.7 | 1571.5 |
| tazuna via Claude CLI | 185.7 | 558.9 | 932.8 | 1862.9 |
| Claude Code | 195.4 | 587.1 | 977.3 | 1958.8 |
| OpenCode | 639.0 | 1893.2 | — | — |
| OMP | 737.3 | 2208.1 | — | — |

Ten-session detail. CPU is aggregate percent of **one** core; footprint is the sum of macOS `ri_phys_footprint`, not a direct measurement of unique physical RAM. Echo is the median over 30 input probes per setup, measured at the PTY, not the display. Each group received its markers about half a second into the stream. The own loop added about 23.9 MiB of streaming RSS per additional session between one and ten. Its low idle CPU still came with approximately 59 interrupt wakeups per session per second.

| Setup | Idle RSS MiB | Idle CPU % | Idle wakes/s | Stream footprint MiB | Stream CPU % | Stream wakes/s | Echo ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| tazuna own loop | 186.1 | 1.41 | 592.5 | 101.5 | 33.83 | 667.9 | 1.82 |
| Freehand* | 565.9 | 19.24 | 404.1 | 465.3 | 63.70 | 879.4 | 2.51 |
| Codex | 1227.5 | 0.56 | 25.0 | 408.4 | 57.89 | 1104.1 | 13.18 |
| pi | 1518.3 | 0.05 | 3.0 | 1035.9 | 73.93 | 1736.9 | 1.63 |
| tazuna via Claude CLI | 141.1 | 1.39 | 593.1 | 459.1 | 47.19 | 736.6 | 2.03 |
| Claude Code | 1731.3 | 5.27 | 163.7 | 489.4 | 31.47 | 946.2 | 5.87 |

- The Claude path starts the underlying CLI on demand. Ten sessions used about 96 MiB less streaming RSS than stock in this pilot, but more CPU during the stream. The own loop is explicitly configured at launch here; its idle figure is not the default UI-only baseline.
- \* Freehand did not show partial answer text at the midpoint; all 309 non-Freehand sessions did. OMP ran with `--no-title` to avoid its extra agent request. OpenCode used `--standalone` and required loopback access to its private server as well as the fixture. External IP access remained blocked.
- The runner stops on elevated memory pressure, sampled group RSS at 3 GiB, host load at 60% of logical cores, or a guard pause. It skips larger sizes if the previous group failed or its sampled peak extrapolates to 90% of the cap. The dashes for OMP and OpenCode are safety skips, not failed launches. This is a short response screen, not a sustained load or energy test.

### Large input and output, 2026-12-14

M5 Pro, battery, three repetitions per setup, one isolated CLI at a time. These are screening results, not quality or energy measurements. Only complete workloads contribute timings. The local server sent 100 blocks over 1.98 seconds. Each CLI had to display the last row, then return the entire previous assistant message in the next request, not just its last line. All 42 qualifying runs also showed an earlier row on Page Up, the tail again on Page Down and the tail after resizing to 96×30 and back to 120×40. Those are functional checks, not scroll or resize latency measurements.

[1,000 lines of text](realwork/pc-large-lines-049-mac.jsonl), 56,999 bytes, and [a fenced unified diff](realwork/pc-large-diff-049-mac.jsonl), 500 removals and 500 additions, 21,953 bytes. This is a diff in a response, **not** an applied edit or a dedicated diff viewer. Values are medians. CPU is percent of one core during the stream; RSS is the median during the stream, not peak. PTY bytes are from submitting the first prompt through 600 ms after the last chunk. They include status updates. A CLI need not paint every intermediate line as the viewport moves.

| Setup | Text CPU % | Diff CPU % | Text / diff RSS MiB | Text / diff PTY bytes |
|---|---:|---:|---:|---:|
| tazuna own loop | 11.47 | 18.26 | 24.9 / 27.2 | 54,964 / 87,436 |
| tazuna via Claude CLI | 13.49 | 18.93 | 189.2 / 191.1 | 59,806 / 89,764 |
| Claude Code | 4.32 | 4.83 | 195.7 / 196.9 | 10,279 / 13,641 |
| pi | 22.65 | 26.46 | 163.0 / 172.5 | 487,684 / 524,766 |
| Codex | 19.83 | 8.39 | 148.3 / 148.8 | 37,395 / 71,790 |
| Freehand* | 10.01 | 11.11 | 59.2 / 58.9 | 20,356 / 18,216 |
| OpenCode | 16.19 | 17.69 | 621.2 / 630.6 | 57,346 / 74,225 |

\* Only Freehand lacked visible intermediate rows at the midpoint. OMP issued additional requests outside these fixtures, so its large-response and paste runs are not comparable. OpenCode required access to its private loopback server as in the concurrency screen.

**Tool output.** [One explicit 10,000-line read](realwork/pc-large-read-049-mac.jsonl) vs [ten 1,000-line reads](realwork/pc-large-pages-049-mac.jsonl) of the same 120,000-byte file. Count unique numbered records returned to the simulator; require every ID exactly once in order, attributed to the correct call, to score. The simulator approximates the Claude CLI's token-count preflight at four request bytes per token. In the one-call diagnostic the CLI reported a token limit, not an empty file. These are limits of these configurations, not a failure to solve a coding task.

| Setup | Lines in one call | Lines in ten calls | Ten calls, ms | Sampled work peak, MiB |
|---|---:|---:|---:|---:|
| tazuna own loop | 2,491 | 10,000 | 29.0 | 34.0 |
| tazuna via Claude CLI | 2,491 | 10,000 | 90.7 | 207.9 |
| Claude Code | 0 | 10,000 | 200.6 | 214.8 |
| pi | 2,000 | 10,000 | 104.0 | 170.0 |
| OpenCode | 2,000 | 10,000 | 244.2 | 657.2 |

The time column sums the gaps from sending each tool request until receipt of the next model request, including client bookkeeping and local HTTP, excluding simulated model delays. No times for the clipped one-call variant. Only readers exposing a compatible path and limit were compared; no fallback shell command.

**Paste.** [64 KiB](realwork/pc-large-paste64-049-mac.jsonl) and [1 MiB](realwork/pc-large-paste1024-049-mac.jsonl) of single-line ASCII via bracketed paste, followed by a typed marker. Times include writing to the PTY until the marker appears, not submitting the request. The entire original payload and subsequent marker must arrive in the same user message, even when the UI displays a placeholder. Peak is sampled across the whole exercise, including submission and the short acknowledgement. No clipboard access by the runner.

| Setup | 64 KiB, ms | 1 MiB, ms | 1 MiB work peak, MiB |
|---|---:|---:|---:|
| tazuna own loop | 9.32 | 117.42 | 144.9 |
| tazuna via Claude CLI | 9.32 | 119.35 | 324.5 |
| Claude Code | 26.19 | 81.72 | 232.5 |
| pi | 12.26 | 100.95 | 278.0 |
| Codex | 30.04 | — | — |
| Freehand | 11.52 | 334.50 | 71.6 |
| OpenCode | 13.83 | — | — |

At 1 MiB no verified reply arrived from Codex within the time budget; OpenCode sent a different request. Neither result establishes a hard input limit.

**Paste memory in 0.4.12 (2026-12-15).** The own loop's 1 MiB work peak was mostly tazuna's own screen. The message box
laid the whole draft out as a cell per character, more than once a frame, and a folded message still drew one long line
whole (about 14,000 rows, cached). `bench/pc_paste_mem.py` runs the same paste trial and samples each tazuna process's
RSS. It ran five rounds of each build, alternating, on AC ([1 MiB](realwork/pc-paste-mem-paste1024-mac.jsonl),
[64 KiB](realwork/pc-paste-mem-paste64-mac.jsonl)):

| Median of 5 | 0.4.11 | 0.4.12 |
|---|---:|---:|
| 1 MiB, screen process with the paste in the box, MiB | 124.3 | 29.5 |
| 1 MiB, screen process peak, MiB | 126.3 | 39.9 |
| 1 MiB, work peak (as above), MiB | 131.9 | 52.2 |
| 1 MiB, paste shown, ms | 116.9 | 101.3 |
| 64 KiB, screen process peak, MiB | 24.5 | 19.7 |
| 64 KiB, paste shown, ms | 7.3 | 8.0 |

The 64 KiB times are within noise (0.4.12's five: 6.7-8.5 ms). 0.4.12's work peak would be below every setup in the table
above; that table is from 0.4.9's round on another day, so the two are not set in one table.

**Launch in 0.4.17 (2026-12-16).** Timers along the start showed nothing before the first frame but git processes started one after another (four `rev-parse`, one `ls-files`, about 5 ms each). 0.4.17 finds the repository without git and counts tracked files from the index's header. [`pc_start_ab.py`](pc_start_ab.py) launches builds alternately in a 120x40 pseudo-terminal that answers tazuna's queries, with one key typed at launch ([data](realwork/pc-start-ab-batt-mac.jsonl), **on battery**, so apart from the AC rows above): first frame 21.0 → **4.9 ms** in an empty repository and 35.3 → 5.0 ms at 100,000 files; the key shown 35.7 → 15.5 and 57.6 → 23.2 ms (medians). On AC, the launch round again with 0.4.17 ([data](realwork/pc-startup-0417-mac.jsonl), the other CLIs at the same versions): tazuna's first text 88.1 → **9.8 ms** and input 106.8 → **27.9 ms** (P95 28.5), the quickest of the six (Goose 45.5, Maki 54.2, Dirge 60.5, Claude Code 102.9, Pi 194.3 ms input). Its sampled peak through input rose 120.4 → 133.5 MiB, probably `claude`'s own start (tazuna starts it) now falling inside the window.

**Terminal traffic and git in 0.4.16 (2026-12-16).** In 0.4.15's captured bytes, 97 of 1,962 frames carried 59% of ten turns' traffic: each was the transcript moved up a row and drawn again. 0.4.16 has the terminal move such rows (a scroll region and VT100's line feed or reverse index) and draws what still differs. Three alternating runs of the ten-turn capture on AC with the Mac quiet ([data](realwork/pc-scroll-bytes-mac.jsonl)): 436-442 → **224-228 KB** (Claude Code 222 KB), tazuna's CPU 0.77-0.82 → 0.77-0.79 s. The git shim on the 100,000-file repository ([data](realwork/pc-git-turns-files-0416-mac.jsonl)): the leftovers check's whole-tree `git -C` status and diff, which the 0.4.11 count had put down to the agent, are gone where no code changed, and the files panel no longer reads the tree again: git per turn 603 and 596 → 289 and 270 ms. A session's first message there: 48.1 → **4.1 ms** ([data](realwork/pc-send-held-first-mac.jsonl)). The cost: 0.3-0.4 MB more UI memory in Tier 0.

**A message at once in 0.4.14 (2026-12-16).** In the 100,000-file repository git status ran on the screen's thread
before each message went out. `pc_send_held.py` runs pc_ac's scripted session there and times Enter until the message
leaves the box; five sessions per build, alternating, on AC with the Mac in use ([data](realwork/pc-send-held-files-mac.jsonl)):
a session's first message 144.9 → 48.9 ms, later ones 118.0 → **3.0 ms** (medians). The first still waits for the own
loop's repository map.

### Single-key latency and session restore, 2026-12-14

[5,400 qualifying keystrokes](realwork/pc-typing-049-mac.jsonl). Three runs per setup, each with 100 separate keys per phase, one approximately every 80 ms. Measure PTY write to the first capture with the updated draft suffix, echo disabled. The reply waits 12 s and streams 201 chunks over 12 s. This is not a measurement of the physical display. Nearest-rank percentiles, 300 observations per cell. Freehand did not show partial text at the stream check. OpenCode missed the echo check and OMP made unexpected requests; both retained as errors.

[18 fresh-process restores](realwork/pc-resume-049-mac.jsonl) after 100 verified turns. Resume time is launch to displayed input, not time to a model response. All 18 displayed the previous reply's ending, and the next request included the full previous answer in assistant history. This verifies the last answer, not reconstruction of every earlier turn.

| Setup | Idle P95 ms | Waiting P95 ms | Streaming P50 / P95 / P99 ms | Median reopen ms |
|---|---:|---:|---:|---:|
| tazuna own loop | 0.93 | 1.38 | 0.53 / 1.18 / 1.62 | 147.6 |
| tazuna via Claude CLI | 0.95 | 1.43 | 0.56 / 1.36 / 1.60 | 154.1 |
| Claude Code | 2.85 | 2.73 | 1.85 / 3.24 / 4.70 | 112.2 |
| pi | 1.49 | 1.27 | 0.73 / 1.76 / 2.15 | 186.2 |
| Codex | 3.39 | 10.48 | 2.98 / 9.25 / 10.49 | 285.4 |
| Freehand | 4.02 | 4.13 | 2.55 / 4.13 / 5.18 | 145.6 |

### Repository size, 2026-12-14

[81 warm launches](realwork/pc-repo-049-mac.jsonl) on battery, three per cell. One empty tracked file and one commit vs 100,000 empty tracked files in 200 directories vs 10,000 commits changing a single file. This isolates file count and history depth, not source indexing. The generated repositories are temporary; Git status is checked between trials. The first small-repo pilot was discarded because Dirge created a project cache; the rerun isolated that cache. Goose did not display the first input probe in the pilot and was excluded.

| CLI | Small input ms | 100k files input ms | 10k commits input ms | Small / 100k settled RSS MiB |
|---|---:|---:|---:|---:|
| tazuna | 96.0 | 223.9 | 97.7 | 14.4 / 20.2 |
| Claude Code | 104.1 | 106.7 | 100.8 | 174.1 / 198.0 |
| Codex | 292.3 | 291.4 | 289.6 | 101.0 / 101.3 |
| pi | 201.9 | 199.3 | 197.9 | 151.4 / 151.8 |
| Freehand | 144.9 | 147.5 | 145.3 | 55.8 / 55.8 |
| Maki | 53.5 | 53.0 | 52.9 | 64.2 / 64.1 |
| Dirge | 67.0 | 84.2 | 68.2 | 33.1 / 33.0 |
| OMP | 1086.1 | 1108.2 | 1094.4 | 735.5 / 757.9 |
| OpenCode | 809.7 | 846.7 | 845.3 | 589.3 / 596.8 |

In three separate `GIT_TRACE2_EVENT` launches per size, tazuna invoked `git status` twice (2–3 ms each on the control vs 104–106 ms each on 100k files) and `git ls-files` twice (~1 vs 9–11 ms each). These may overlap or finish after the first input. Do not add the durations or infer causality without an A/B.

**A/B in 0.4.11.** The UI's starting `git status` and `git ls-files` held the first frame. Moved to threads (a run waits for the snapshot before it starts), with [`pc_ab_repo.py`](pc_ab_repo.py) alternating builds on one generated repository, five launches each on AC: a key typed at the first frame showed after 187 → **91 ms** on 100,000 files (first frame 169 → 46 ms) and 65 → 56 ms on one file ([files](realwork/pc-ab-repo-files-git-mac.jsonl), [small](realwork/pc-ab-repo-small-git-mac.jsonl); the first try, which still waited for the snapshot while the session started, in [this file](realwork/pc-ab-repo-files-git-first-mac.jsonl)). [`pc_git_turns.py`](pc_git_turns.py) logs every git call through a shim during pc_ac's scripted session on the 100,000-file repository: the end of each turn ran `git status` three times on the UI thread (380 ms); 0.4.11 reads the tree once and builds the files panel's list on a thread (195 ms left: one status and the log's `diff --shortstat`) ([before](realwork/pc-git-turns-files-before-mac.jsonl), [after](realwork/pc-git-turns-files-after-mac.jsonl)). The snapshot when a message is sent (about 125 ms there) stays: it has to come before the agent can change a file. The session before the change failed the answer check twice with its screen caught in that pause; after it, it passed twice.

### Quiet-window energy pilot, 2026-12-14

[All 51 records](realwork/pc-energy-049-mac.jsonl), M5 Pro on battery, apps left open. **The per-process energy comparison is usable as a pilot. Whole-Mac battery impact was not resolved.** No administrator privileges, real model requests, forced memory pressure or changes to system settings.

**Whole Mac.** Three alternating pairs: control then tazuna, tazuna then control, control then tazuna. The control is a sleeping process in the same sampled PTY. After startup and a fresh meter boundary, take the change in `AccumulatedSystemLoad` divided by the change in `SystemLoadAccumulatorCount` from `AppleSmartBattery` (estimated mW on this Mac). Require 55–65 samples, matching elapsed time and no additional telemetry errors. This measures the entire machine, including the display, open applications and the benchmark driver.

| Pair | Control W | tazuna idle W | Difference mW |
|---|---:|---:|---:|
| 1 | 8.1818 | 7.9478 | −234.0 |
| 2 | 7.6482 | 7.7254 | +77.2 |
| 3 | 7.5705 | 7.6629 | +92.4 |

The difference changes sign and is small compared with the variation between control windows. Do not read a negative difference as a battery saving or extrapolate any of these measurements to hours of battery life.

**Process trees.** Separately, macOS `proc_pid_rusage` V6 `ri_energy_nj` deltas summed over observed harness processes, not the battery meter. These are OS estimates. They do not capture all system costs of keeping the processor awake, the terminal emulator, networking, screen, simulator or inference. Check that the counter advances on a short CPU task. Divide the energy delta by actual sample duration to estimate power. Never add the performance-core subset again.

Three accepted repetitions per cell. Idle uses the opening UI, five seconds to settle and ~30 seconds sampled every half second. Active uses the local 807-byte response with a five-second wait, then 101 chunks at 50 ms intervals. It includes the typing probes from the interactive screen. Median combined mJ is the median of each run's sum of the two measured phases; not total session energy. Startup, routing before the main request and shutdown are outside those phases.

| CLI | Idle mW | Waiting mW | Streaming mW | Wait + stream mJ |
|---|---:|---:|---:|---:|
| tazuna own loop | — | 13.82 | 19.20 | 163.94 |
| tazuna via Claude CLI | — | 16.45 | 24.09 | 200.97 |
| tazuna default opening UI | 0.479 | — | — | — |
| Claude Code | 0.825 | 20.94 | 11.62 | 162.41 |
| pi | 0.015 | 14.56 | 27.12 | 207.79 |
| Codex | 12.747 | 10.17 | 16.93 | 134.98 |
| Freehand* | 11.934 | 76.37 | 72.16 | 747.68 |
| OpenCode | 7.333 | 48.37 | 44.36 | 461.62 |
| OMP | — | 21.15 | 45.74 | 333.73 |

\* Freehand returned the answer but did not show partial text at the midpoint. OMP used `--no-title`. OpenCode used its private loopback server. The default tazuna UI measured 0.169% of one core and 56.8 interrupt wakeups/s; the wakeups alone do not establish battery cost. Three trials are not sufficient to distinguish small differences such as 163.94 vs 162.41 mJ.

The quiet filter excludes windows with input during or within five seconds before the observation, a sampling gap over two seconds, or mean/max host load above 2/3 logical cores respectively, including the harness. Only elapsed time since the last input is checked, not which keys were pressed. One Codex idle sample had input activity; one active tazuna Claude-path and one OMP sample exceeded the host load threshold. The three replacements are labeled `recheck`; excluded rows retain `quiet_exclusion`. The Mac reported normal memory pressure. No control for unrelated display or background power changes beyond these checks.

### AC validation, 2026-12-14

M5 Pro on AC, standard resource guards, offline PTYs. These results are separate from the battery pilot. CPU is harness-tree CPU, not total host usage. No paid calls or changes to the application.

**Extended idle.** [90 launches](realwork/pc-ac-idle-049-mac.jsonl), 10 per CLI in rotating order. Verify the input marker was displayed and cleared, settle five seconds, then sample the tree for 30 seconds every 250 ms. Median per CLI; CPU is percent of one logical core. The tazuna row is the opening UI before sending a message. All ten readings were between 0.1652% and 0.1825% CPU. This is not a quiet-window or battery test.

| CLI | RSS MiB | Physical footprint MiB | CPU % | Interrupt wakeups/s |
|---|---:|---:|---:|---:|
| tazuna | 14.43 | 3.85 | 0.171 | 57.12 |
| Dirge | 34.00 | 16.75 | 1.706 | 2150.93 |
| Freehand | 55.94 | 42.28 | 2.230 | 40.10 |
| Maki | 64.16 | 37.70 | 2.885 | 85.60 |
| Codex | 136.62 | 38.42 | 0.354 | 1.90 |
| pi | 151.55 | 98.96 | 0.003 | 0.13 |
| Claude Code | 172.95 | 43.47 | 0.324 | 13.83 |
| OpenCode | 594.19 | 285.43 | 2.012 | 40.56 |
| OMP | 745.01 | 157.74 | 1.485 | 113.12 |

**Cancellation.** [24 trials](realwork/pc-ac-cancel-049-mac.jsonl), three per setup. Send one Escape one second into a six-second stream. Wait 500 ms, type the follow-up, verify it for 350 ms and submit in the same PTY. Leave the CLI open past the original stream deadline. Check for the new answer and the old tail separately. A server-side disconnect is the first failed write, sampled at 40 ms chunk intervals, **not** UI latency or proof of when a remote provider stops billing. The follow-up timings include the scripted wait. This tests one gesture, not every CLI's preferred stop command.

| Setup | Early disconnect | Median disconnect observed, ms | Follow-up finished at server before original deadline |
|---|---:|---:|---:|
| tazuna own loop | 3/3 | 159.1 | 3/3 |
| tazuna via Claude CLI | 3/3 | 40.7 | 3/3 |
| Claude Code | 3/3 | 121.1 | 3/3 |
| pi | 3/3 | 75.4 | 3/3 |
| Codex | 3/3 | 80.4 | 3/3 |
| Freehand | 3/3 | 319.2 | 3/3 |
| OpenCode | 0/3 | — | 0/3 |

OpenCode displayed both answers: the original completed and the follow-up arrived later. Freehand did not show partial output at the interrupt. OMP did not display the follow-up prompt in time; its three rows are excluded, not counted as transport failures. The two tazuna paths had no visible old tail and no tracked survivors after shutdown.

**Standardized interactive session.** [15 sessions](realwork/pc-ac-session-049-mac.jsonl), three per setup. Five seconds idle, three prompts, one real file read from the disposable project, a streamed fenced diff, Page Up and Page Down, a follow-up carrying the full diff, and post-work idle. Each of the four main requests waits two seconds. The three text replies stream at 30 ms per chunk. Verified file contents, viewport movement, history and final answer. All 15 completed. Median measurements cover the scripted session, excluding startup and shutdown. `peak_mib` in this panel is the sampled working peak, not the startup peak. No actual user code or edits.

| Setup | Seconds | CPU seconds | Peak RSS MiB | Final RSS MiB | Terminal bytes | Interrupt wakeups |
|---|---:|---:|---:|---:|---:|---:|
| tazuna own loop | 40.66 | 1.130 | 33.08 | 25.78 | 205109 | 2387 |
| tazuna via Claude CLI | 40.71 | 1.509 | 200.14 | 191.89 | 233755 | 2748 |
| Claude Code | 40.49 | 0.907 | 204.95 | 202.91 | 39500 | 1779 |
| pi | 40.73 | 1.134 | 173.67 | 144.50 | 684317 | 1782 |
| OpenCode | 40.65 | 3.246 | 656.45 | 656.27 | 354281 | 3495 |

The own loop had the smallest working RSS, but sent 5.2× the bytes of stock Claude Code and used about 25% more CPU time. The Claude path's peak was close to stock while using more CPU. This workload deliberately fixes most elapsed time; it does not compare real-world task speed or quality.

### External command and reset checks, 2026-12-15

**Protocol.** Each disposable project contains a single fixed test script. The local fixture requests `sh pc_wait.sh` using the advertised shell tool. Only that command is preapproved for stock Claude Code via `--allowedTools`. The script starts a bounded 12-second sleep, records both PIDs and writes a completion marker only if the sleep returns successfully. The runner verifies both live PIDs and start times in its own sampled tree, waits 250 ms, sends one Escape, samples every 50 ms for four seconds, then checks a follow-up prompt and exits the CLI. It never signals those PIDs itself, and waits for every tracked process to exit before the next trial. `remaining` includes all tracked descendants at the post-exit check; `command_survivors` counts only the shell and sleep. Keep this separate from stream cancellation.

[Timed AC results](realwork/pc-edge-external-ac-049-mac.jsonl): three trials per setup, rotating order, host 0.8-1.5 busy cores. The [battery smoke run](realwork/pc-edge-external-smoke-049-mac.jsonl) 20 minutes earlier gave the same outcome in all nine trials.

| Setup | Command stopped | Stop time (ms) | Follow-up | Ran to completion | Left after CLI exit |
|---|---:|---:|---:|---:|---|
| tazuna own loop | 0/3 | — | 3/3 | 3/3 | 3 tracked processes, including `sh` and `sleep` |
| tazuna via Claude CLI | 0/3 | — | 3/3 | 3/3 | 4 tracked processes, including `sh` and `sleep` |
| Claude Code 2.1.346 | 3/3 | 104, 106, 105 | 3/3 | 0/3 | nothing |

**Treat this as a correctness bug, not a speed comparison.** Escape ends the turn and the follow-up works, but on both tazuna paths the command keeps running, outlives tazuna and finishes normally. Read from the 0.4.9 source (not yet tested by a fix):

- Both paths run the command through the lean tool server's `bash` (`src/mcp.rs`, `Server::bash`): the own loop calls it in-process, the Claude path through `claude` as `mcp__lean__bash`. The child already runs in its own process group, and the group is killed only on the tool's timeout.
- Own loop: the engine checks for a stop between tool calls and during model calls, not while the synchronous tool call runs (`src/engine.rs`, `self.server.call`).
- Claude path: the interrupt goes to `claude`, but `tazuna mcp` serves one request at a time and drops notifications, so a `notifications/cancelled` would be ignored (inferred: `claude` sends one).
- On exit, tazuna kills the `claude` or engine PID only. The in-flight group is recorded for cleanup only after a command finishes.
- Likely fix: a cancel flag checked in the `bash` poll loop that kills the group like the timeout branch, set by the engine's stop and by `notifications/cancelled`, plus recording the in-flight group so an exit or crash reaps it. Re-run `pc_edges.py ... external` into a new file to verify.

**Fixed in 0.4.10** (branch `fix/escape-stops-command`, not yet released). The `bash` poll loop checks a stop hook: the engine's pending stop on the own loop, and on the Claude path `claude`'s `notifications/cancelled` (it does send one) or a closed stdin, heard by a reader thread in `tazuna mcp`. A busy own-loop engine is stopped before tazuna kills it on quit. [Re-run on 0.4.10](realwork/pc-edge-external-ac-0410-mac.jsonl), same protocol, `PC_TAZUNA=0.4.10` on a separate stage: the shell and sleep were gone at the first 50 ms sample in all six tazuna trials (own loop 53-54 ms, Claude path 51-52 ms; Claude Code 106-108 ms), every follow-up worked, and nothing was left after exit. Quitting with ctrl-d while the command ran (one trial per path) ended it in 44 and 80 ms, where 0.4.9 left it running.

[Short reset smoke results](realwork/pc-edge-sustained-smoke-049-mac.jsonl): all three setups completed five numbered turns, one verified read and a fresh prompt after `/new` (tazuna) or `/clear` (Claude Code). The next simulator request had no earlier assistant reply markers. This checks the protocol only, not ten-minute resource retention.

### Ten minutes of steady work, 2026-12-15

[Sustained AC results](realwork/pc-edge-sustained-ac-049-mac.jsonl): three sessions per setup on AC, one at a time, rotating order, host 0.4-0.7 busy cores, memory pressure normal throughout. Sixty turns on a fixed ten-second schedule (a missed slot fails the session): each reply waits one second and streams 101 chunks at 30 ms; every fifth turn first reads a new numbered file. The simulator checks that every request carries the previous answer and the right file. Settled checkpoints (0.75 s of 250 ms samples) at turns 0, 5, 15, 30, 45 and 60, then `/new` (`/clear` in Claude Code), a checkpoint four seconds later and one more turn, verified to carry none of the earlier replies. All 9 sessions completed with no tracked process left after exit. Each session ran 600.0 s. Medians, with the three runs in brackets where they differ:

| Setup | RSS turn 5 → 60 (MiB) | After reset (MiB) | CPU (s) | Wakeups/s | Threads 5 → 60 | Descriptors | Storage (MiB) |
|---|---|---:|---:|---:|---|---:|---:|
| tazuna own loop | 25.4 → 28.7 | 21.3 | 33.10 (32.23-33.15) | 56.9 | 5 → 5 | 17 → 17 | 1.05 |
| tazuna via Claude CLI | 191.9 → 241.4 (201.5-241.5) | 20.5 | 38.88 (38.05-38.90) | 67.0 | 15-17 | 29 → 29 | 4.74 |
| Claude Code | 209.6 → 233.8 (228.1-234.2) | 234.8 | 11.51 (11.44-11.58) | 43.3 | 14-15 → 18-19 | 14 → 14 | 2.72 |

- **Retention.** No setup grew descriptors or processes over the ten minutes. The own loop's threads stayed at five; Claude Code's rose from 14-15 to 18-19. The own loop's RSS rose 3.3-3.4 MiB from turn 5 to 60 (about 60 KiB per turn) while its physical footprint stayed between 10.3 and 12.0 MiB. That is consistent with a growing conversation, not evidence of a leak. The Claude path's `claude` process stepped up about 40 MiB at turn 30 or 45 in two of three runs (201.5 MiB in the third), so its median at turn 60 is not a trend.
- **Reset.** `/new` ends tazuna's engine or `claude` process, so both paths fall back to the opening UI (20-21 MiB, one process, ten descriptors) and start a fresh one on the next turn. Claude Code's `/clear` kept its memory (233.8 → 234.8 MiB).
- **CPU.** The own loop used **2.9×** Claude Code's CPU time (5.5% of one core over ten minutes, against 1.9%), and the Claude path 3.4×. That matches the earlier streaming, diff and terminal-traffic screens, so the rendering path is the likely cost (not yet profiled). First optimization candidate for Phase 6.
- **Storage.** Growth of the isolated home during the work: the own loop 1.05 MiB, Claude Code 2.72 MiB, the Claude path 4.74 MiB (tazuna's recording plus Claude's own project files). It was the same in every run. The recording size is already a Phase 6 item.
- This is a ten-minute screen, not an endurance test. Hours-long sessions would only be worth running if a later change moves these numbers.

**Tuned in 0.4.11** (branch `perf/kept-rows` on top of 0.4.10, not yet released). A profile of the own loop while replies streamed put the CPU in the UI, not the engine (0.09 s against 2.37 s over nine turns): every frame re-rendered the whole conversation's markdown, painted twice per streamed piece at 60 frames a second, opened `/dev/tty` for the terminal size, wrote the session log one JSON piece per syscall, and, without true colour, fitted every cell's colour again. 0.4.11 keeps finished blocks' rows between frames, paces streamed paints to 30 a second (input still paints at once) and removes the other three costs. [A/B](realwork/pc-ab-sustained-0411-mac.jsonl) with [`pc_ab_sustained.py`](pc_ab_sustained.py), 0.4.10 / 0.4.11 / 0.4.11 / 0.4.10, same protocol, own loop, on AC with the Mac otherwise idle (load 1.3-1.8 once the first run had started):

| Build | CPU (s) | RSS turn 60 (MiB) | After reset (MiB) | Wakeups/s | Terminal bytes (MB) |
|---|---:|---:|---:|---:|---:|
| 0.4.10 | 31.86, 33.57 | 28.9, 28.9 | 21.3, 21.2 | 57.1, 57.0 | 4.11, 4.10 |
| 0.4.11 | **11.40, 11.20** | 28.8, 28.8 | 21.6, 21.7 | 59.1, 59.1 | 3.84, 3.85 |

The own loop's CPU over ten minutes is now level with Claude Code's 11.51 s from the night before, at an eighth of its memory. Wakeups rose 3.5%: the loop's 16 ms poll comes round sooner when a pass paints nothing. The cache alone, run earlier with the Mac in use ([data](realwork/pc-ab-sustained-cache-mac.jsonl)): 30.6 and 28.9 s for 0.4.10, 19.8 and 16.2 s with the cache. The first try of the idle run stopped on the headroom check when another project's tests started; the script now waits for a quiet host and retries such a run (the stopped attempt is kept in the data). The Claude path was measured in the round below.

**Idle wakeups in 0.4.11.** At rest the UI woke about 57 times a second (Claude Code 13.8, Codex 1.9 in [0.4.9's idle round](realwork/pc-ac-idle-049-mac.jsonl)): its loop polled input every 16 ms whether or not anything moved. 0.4.11 waits up to 100 ms when nothing moves or is owed to the screen; input still wakes it at once. Same `pc_ac.py ... idle` protocol, five rounds per build alternating, on AC, host 0.4-0.8 busy cores ([without](realwork/pc-ac-idle-0411-mac.jsonl), [with](realwork/pc-ac-idle-rest-mac.jsonl)): wakeups 56.4 → **9.8** a second (every round within 0.1), package wakeups 38.6 → 6.4, CPU 0.120 → 0.086%, RSS 14.4 MiB and ready time 55-56 ms unchanged.

**Released 0.4.12 against 0.4.10, both paths, and Claude Code** (2026-12-15 evening). Same protocol on AC, the Mac idle
but for open apps, 0.4.10 / 0.4.12 / 0.4.12 / 0.4.10 per path, then Claude Code 2.1.346 twice
([own loop](realwork/pc-ab-sustained-0412-ac-mac.jsonl), [Claude path and Claude Code](realwork/pc-ab-sustained-claude-0412-ac-mac.jsonl)).
Host load 1.9-4.7 at the runs' ends. The data keeps two attempts that did not run: the charger was pulled once, and a
review run in the desktop app tripped the headroom check once; both were run again.

| Setup | CPU (s) | RSS turn 60 (MiB) | Wakeups/s | Terminal bytes (MB) |
|---|---:|---:|---:|---:|
| Own loop 0.4.10 | 32.0, 32.4 | 28.7, 28.7 | 58.4, 58.4 | 4.11 |
| Own loop 0.4.12 | **10.5, 11.7** | 28.6, 29.1 | **33.3, 33.6** | 3.87, 3.86 |
| Claude path 0.4.10 | 38.6, 40.9 | 203.0, 241.8 | 68.6, 67.1 | 4.43 |
| Claude path 0.4.12 | **15.7, 16.4** | 204.8, 246.8 | **43.6, 44.2** | 4.20, 4.24 |
| Claude Code | 11.4, 11.7 | 236.0, 233.2 | 43.5, 44.2 | 1.63 |

The Claude path's CPU fell as much as the own loop's (about 60%): most of it was tazuna's screen, not `claude`. It still
spends about 4.5 s more than Claude Code, about what its `claude` process adds. Wakeups during the work fell by 40%,
from the rest wait between turns; the 0.4.11 A/B above ran before it. Its RSS at turn 60 stepped to 242-247 MiB in one
run of each build, the `claude` process as before. Terminal bytes are still 2.4-2.6× Claude Code's: the next item.

**Terminal traffic in 0.4.13** (2026-12-16, committed). A capture of ten turns (own loop, 0.4.12: 664 KB) was 37% text,
33% SGR and 28% cursor moves in frames of about 100 bytes: the streamed line was rewritten in each step of its fade with
the spaces after it, whose text colour does not show. 0.4.13 draws frames in tazuna's backend: such spaces are not sent
(a record of the terminal's cells, dropped with each clear), short gaps go as spaces, moves along a row are relative,
only the changed colour is sent and a frame ends in one reset (440 KB for the same ten turns). Sustained A/B overnight,
0.4.12 / 0.4.13 / 0.4.13 / 0.4.12, on AC ([data](realwork/pc-ab-sustained-bytes-mac.jsonl)): terminal bytes 3.85 and
3.84 → **2.70 and 2.70 MB**; CPU 10.5 and 11.9 → 11.8 and 11.9 s, following the host's load (1.3-1.8 in the first run,
3.1-3.9 after); wakeups 33.1-33.2 a second and RSS 28.7-28.9 MiB both. Claude Code: 1.63 MB.

### Cold launches, 2026-12-16

`purge` needs root, so [`pc_cold.py`](pc_cold.py) drops each CLI's own files from the file cache instead: it maps every file of the CLI (the binary; for pi its package and the node runtime) read-only and calls `msync` with `MS_INVALIDATE`, then checks with `mincore` that none of it is left (at most 0.9% was). The installed files are launched, so macOS's first-run check of a new binary is not included: a fresh copy of tazuna took 233 ms where the installed binary takes 30, a cost paid once after each install or update, measured separately from this. Each round launches every CLI cold and warm, alternating which goes first, in rotating order, after 10 s with the Mac quiet; ten rounds on AC, the launch round's protocol otherwise (input ready = a typed key shows). System libraries stay in memory, so this is a first launch after the CLI's files left memory, not after a reboot. Medians of ten, ms ([data](realwork/pc-cold-0417-mac.jsonl)):

| CLI | Cold: input | Cold: first text | Warm: input | Cold slower by | Read from disk, cold |
|---|---:|---:|---:|---:|---:|
| **tazuna 0.4.17** | **44.5** | **25.9** | **31.8** | **+12.7** | **4.8 MiB** |
| Dirge 0.27.1 | 103.8 | 81.1 | 67.9 | +35.9 | 16.2 MiB |
| Maki 0.7.4 | 117.1 | 116.5 | 62.2 | +54.9 | 28.8 MiB |
| Goose 1.63.0 | 130.8 | 113.2 | 66.9 | +63.9 | 32.4 MiB |
| pi 1.10.0 | 299.4 | 284.6 | 198.8 | +100.6 | 63.2 MiB |
| Claude Code 2.1.346 | 455.9 | 432.8 | 99.3 | +356.6 | 148.4 MiB |

The cold cost follows what has to come off the disk: tazuna reads 4.8 MiB of its 8 MiB binary, Claude Code 148 MiB of 305. The slowest cold launch of the ten per CLI: tazuna 46.2 ms, Claude Code 464.5. The Claude path starts `claude` only with the first message, so a cold `claude` delays that message, not the launch.

```sh
PC_TAZUNA=0.4.17 python3 bench/pc_cold.py --rounds 10 "$root" "$root/logs/cold.jsonl" tazuna claude goose maki dirge pi
```

### Network at launch, onboarding and exit, 2026-12-17

[`pc_network.py`](pc_network.py) launches each CLI in the screens' sandbox (outbound traffic only to localhost) with its
defaults: the telemetry and update switches the other screens set are removed. HTTP(S)_PROXY points at a local proxy
that records each host asked for and refuses it, so nothing leaves the Mac but DNS lookups. Sixty seconds from launch,
no input, three rounds on battery, rotating order ([data](realwork/pc-network-mac.jsonl)). A CLI that ignores the
proxy is refused by the sandbox without being seen here (macOS rate-limits its sandbox reports; a test with
`curl --noproxy` left none), so an empty row means "nothing through the proxy", not "nothing". With no credentials each
CLI is at its first run. Hosts asked for in each launch:

| CLI | Requests | Hosts |
|---|---:|---|
| tazuna 0.4.17 | 6 | openrouter.ai, kenari.id, subrouter.ai, api.tokenrouter.com, models.dev, api.github.com |
| Claude Code 2.1.346 | 2 | downloads.claude.ai, github.com |
| Goose 1.63.0 | 1 | models.dev |
| Maki 0.7.4 | 4 | api.github.com, api.anthropic.com, api.openai.com, models.dev |
| Dirge 0.27.1 | 0 | none through the proxy |
| pi 1.10.0 | 4 | pi.dev |
| Codex 0.177.4 | 16 | chatgpt.com (11), api.github.com (2), raw.githubusercontent.com, github.com, ab.chatgpt.com |
| OpenCode 2.5.1 | 4 | models.opencode.ai (3), opencode.ai |

Every request came in the first two seconds, except Codex's retries (the last at 60 s). With every request refused,
a CLI may ask again where a working network would have answered once; the counts are attempts. tazuna's six are its
model catalogs, the update check and models.dev, all at every launch in 0.4.17.

**Onboarding.** Seven of the eight reached their input box with defaults. Goose 1.63.0 first asks whether to share
anonymous usage data ("Yes" preselected) and shows its input only after an answer; the other screens set
`GOOSE_TELEMETRY_ENABLED=false`, so their Goose launch times are those of a user who has answered.

**Composer and exit.** Input ready means a typed key showed in the CLI's input box, so the box was drawn: that now holds
for eight CLIs (Codex and OpenCode at defaults here, the launch round's six). No process of any CLI was left 0.3 s after
it quit, in 199 launches across this round, the launch round and the cold round (launch and quit only, no message
sent; for runs with work see the checklist below). Slowest exit per CLI over those rounds: tazuna 24 ms, Maki 33, Codex 38, OpenCode 83, Dirge 123, Goose 272,
Claude Code 283, pi 335.


**Catalogs at launch in 0.4.19 (2026-12-17).** Those six hosts were the screen's start thread: OpenRouter's
model list, kenari's, SubRouter's and TokenRouter's prices, fetched at every launch whatever the age of the kept copy
(models.dev and the update check already wait a day). The desktop app already fetched them only when the kept copy was
over an hour old, and a keyed provider's list when stale or missing; the terminal now uses the same rule
(`models::lists_to_refresh`). [`pc_start_net.py`](pc_start_net.py) launches each build through a proxy that forwards
and counts bytes, in a home primed by one launch, 15 s per launch, six ABBA rounds on battery
([data](realwork/pc-start-net-mac.jsonl)). Medians: downloaded per launch 3.86 MB → **4.9 KB** (what is left is the
official `claude` CLI's own request to api.anthropic.com during tazuna's login check); the process tree's CPU in the
first 15 s 174 → **130 ms**, and its peak 44.1 → **37.3 MiB** (seven and five launches in which the `claude` login check
did not start within the window; in those where it did, 223 → 178 ms and 196 → 194 MiB). Input ready unchanged
(27.5 and 28.2 ms).

```sh
python3 bench/pc_network.py --rounds 3 "$root" "$root/logs/network.jsonl" tazuna claude goose maki dirge pi codex opencode
```

### Outliers, 2026-12-17

Every repeated group in every round on this Mac (`pc-*-mac.jsonl`), each timing, memory, CPU and byte count: 34 values
lay over 1.5× their group's median. Thirteen of the fourteen slow launches among them were **run 1**, the CLI's first
launch in its round, after its files had left memory since it last ran: a partly cold start. The fourteenth, Goose's run
11 in the 0.4.17 launch round (72.5 ms against a median of 45.5), came with the host busier than in its other launches
(2.25 busy cores against 0.49). First launch against the other nineteen, input ready, ms:

| CLI | 0.4.9 round: run 1 / median of the rest | 0.4.17 round: run 1 / median of the rest |
|---|---:|---:|
| tazuna | 103.3 / 106.9 | 29.1 / 27.8 |
| Claude Code | 101.7 / 110.8 | 135.7 / 102.6 |
| Dirge | 95.0 / 67.2 | 88.9 / 60.4 |
| Maki | 98.6 / 56.1 | 100.1 / 54.2 |
| Goose | 87.7 / 48.4 | 87.9 / 45.5 |
| pi | 197.2 / 208.1 | 211.9 / 194.2 |

No published median moves by more than 1.1 ms without run 1, and a nearest-rank P95 of twenty is the 19th value, so one
slow first launch never reaches it; Goose's 72.5 ms P95 in the 0.4.17 round is its busy run 11. The rest are single
values in groups of three to five with no shared cause (an exit, a peak of a 0.4.9 build since changed, a stop time).
The pattern matches the [cold launches](#cold-launches-2026-12-16): the CLIs that read more from disk lose more on a first
launch, tazuna nothing measurable. From 2026-12-17 the launch round (`pc_screen.py --startup`, protocol
`single-marker-v2-startup`) launches each CLI once, unrecorded, before its first recorded launch; cold launches are
`pc_cold.py`'s.

## 0.4.24 round, Mac and Linux, 2026-12-18 to 12-19

The full round again on tazuna 0.4.24, the other CLIs at the 0.4.9 round's versions (Claude Code 2.1.346, Dirge 0.27.1,
Goose 1.63.0, Maki 0.7.4, pi 1.10.0, ...). **Mac:** the M5 Pro on AC, unattended, the same sandbox. **Linux:** a boxd VM
(4 vCPU AMD EPYC, 16 GiB, Frankfurt) behind the loopback-only firewall ([Linux](#linux)). Never pooled: the tables are
separate, and Linux "wakes" are voluntary context switches. Rows without screen previews:
[Mac](realwork/pc-0424-mac/), [Linux](realwork/pc-0424-linux/). Medians; times in ms, memory in MiB, CPU in ms.

| CLI | Mac: input | Mac: cold input | Mac: idle footprint | Mac: idle CPU / 30 s | Linux: input | Linux: cold input | Linux: idle footprint | Linux: idle CPU / 30 s |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **tazuna 0.4.24** | **10.3** | **20.6** | **4.4** | **28.7** | **14.2** | **17.2** | **1.3** | **31.9** |
| Dirge | 38.7 | 62.8 | 16.8 | 472.0 | 122.8 | 122.8 | 12.1 | 655.7 |
| Goose | 45.8 | 101.1 | | | 138.2 | 189.4 | | |
| Maki | 54.3 | 88.7 | 37.5 | 1018.8 | 192.1 | 198.1 | 29.0 | 1235.7 |
| Claude Code | 76.4 | 256.3 | 42.8 | 102.8 | 188.4 | 229.5 | 27.1 | 136.3 |
| pi | 180.4 | 225.8 | 98.3 | 1.1 | 411.0 | 438.6 | 74.8 | 1.2 |
| Codex | | | 38.9 | 114.8 | | | 28.7 | 179.0 |
| Freehand | | | 42.1 | 836.1 | | | 33.7 | 955.0 |
| OMP | | | 164.3 | 520.5 | | | 201.9 | 573.1 |
| OpenCode | | | 281.8 | 665.4 | | | 248.7 | 703.4 |

Work and sessions (median per setup; `tazuna-claude` is tazuna on the Claude CLI path). Memory after 100 turns and after
ten minutes is the footprint at the end; until 2026-12-23 these columns showed the launch's peak under a wrong name:

| Setup | Mac: work CPU | Mac: work peak | Mac: after 100 turns | Mac: 10-min CPU | Mac: after 10 min | Linux: work CPU | Linux: after 100 turns | Linux: 10-min CPU | Linux: after 10 min |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **tazuna** | **38.7** | **14.5** | **13.5** | **11,885** | **11.9** | **50.2** | **6.9** | **15,384** | **5.3** |
| tazuna-claude | 186.6 | 182.1 | 54.4 | 17,937 | 53.0 | 294.8 | 38.3 | 21,930 | 35.1 |
| Claude Code | 143.5 | 168.7 | 53.6 | 13,113 | 55.1 | 260.3 | 46.8 | 14,518 | 46.5 |
| Codex | 125.4 | 117.9 | 61.9 | | | 349.2 | 57.0 | | |
| Freehand | 141.8 | 53.5 | 61.7 | | | 286.9 | 55.1 | | |
| pi | 324.3 | 151.7 | 101.6 | | | 709.3 | 153.7 | | |
| OMP | 939.4 | 674.2 | | | | 2,389.6 | | | |

- tazuna is first at launch on both systems (cold and warm) and has the smallest idle footprint; pi idles at the
  least CPU (it sleeps), tazuna next. The ten-minute session is the one place tazuna's own loop is not the lowest CPU on
  Linux (15.4 s against Claude Code's 14.5 s, three sessions each): within the VM's spread, to recheck on a quiet host.
- At launch tazuna still asks the same six hosts as in 0.4.17 (model catalogs and the update check); Codex 16 (Mac) and
  31 (Linux) requests, Dirge none.
- Cline and Qwen Code showed no input box within the timeout on either system: left out of later rounds (not
  used here; still in `pc_preflight.py`'s inventory).
- Mac caveats: the first idle round overlapped the user's input; the clean rerun (`ac-idle-2`, 90 windows) matches it
  within 2%, and only the rerun is reported. One sustained trial was cut by a stop and rerun; an orphaned tazuna from
  that stop spun a core for 10 hours (an ignored SIGHUP under `nohup`), fixed in 0.4.26.
- Linux: the leftover processes the round ended are in the rows' `left_running` (omp's worker daemon, Cline's hub).

## 0.9.0 round, Windows, 2026-12-23

The first Windows baseline: a laptop with a Ryzen 9 9955HX3D (32 threads) and 96 GB, Windows 11 26200 on AC, Defender on,
behind the loopback-only firewall ([Windows](#windows)). tazuna 0.9.0, Claude Code 2.1.355, the others as pinned in
[`windows/install.sh`](windows/install.sh), node 24.4.0. Not to be set beside the 0.4.24 tables: other versions, and Windows
counts differently. [Rows](realwork/pc-090-windows/), without screen previews. Medians; "input" is `ready_ms`, the typed
marker on the screen; times in ms, memory in MiB, CPU in ms unless marked.

| CLI | Input | Cold input | CPU to start | Idle footprint | Idle CPU |
|---|---:|---:|---:|---:|---:|
| **tazuna 0.9.0** | **209** | **243** | **127** | **2.1** | 0.18% |
| Maki | 410 | 607 | 161 | 39.1 | 1.44% |
| pi | 450 | (451) | 406 | 48.7 | 0.44% |
| Dirge | 529 | 668 | 247 | 11.2 | 3.87% |
| Goose | 535 | 814 | 170 | 23.0 | 0.00% |
| Codex | 728 | | 576 | 40.2 | 1.11% |
| Claude Code | 748 | 1,524 | 667 | 39.5 | 0.44% |
| OMP | 943 | | 590 | 314.1 | 2.44% |
| OpenCode | 1,059 | | 1,520 | 300.7 | 2.43% |
| Crush | 1,068 | | 260 | 40.4 | 0.13% |
| Vibe | 1,157 | | 495 | 281.9 | 14.26% |
| Gemini CLI | 2,553 | | 6,604 | 231.3 | 1.82% |
| Copilot | 2,898 | | 2,887 | 129.2 | 1.73% |
| Aider | 3,293 | | 2,438 | 157.2 | 0.04% |
| Kilo Code | 5,864 | | 7,370 | 793.9 | 6.33% |

Input and CPU: 20 launches for the six with a cold figure, 5 for the rest. pi's cold launch is not one: node.exe in Program
Files stays in memory.

| Setup | One reply, CPU | 100 turns, footprint at the end | 10 min, CPU | 10 min, footprint at the end | Ten at once, idle footprint | Key shown, at rest / streaming | Escape stops a command |
|---|---:|---:|---:|---:|---:|---:|---:|
| **tazuna** | 539 | **9.6** | 23,959 | **8.0** | 23.0 | 0.4 / 0.5 | **no** |
| tazuna-claude | 1,603 | 55.9 | 29,153 | 54.1 | 21.4 | 0.4 / 0.5 | **no** |
| Claude Code | 662 | 62.6 | **8,572** | 65.4 | 396.5 | 1.3 / 1.3 | 238 ms |
| pi | 423 | 95.5 | | | 540.7 | 1.9 / 2.3 | |
| Codex | 1,570 | 71.5 | | | 371.4 | 33.7 / 32.2 | |

- tazuna has the first input of the 15, cold too, and the smallest idle footprint.
- **It is behind in ten minutes of steady work: 2.8 times Claude Code's CPU on its own loop, 3.4 times through the Claude
  CLI** (level on the Mac since 0.4.12). It starts about ten processes a turn, git for the most part, each dear on Windows.
  `after_result` runs git on the thread that draws, so a reply's end waits for it; no answer came later than 0.6 s in the
  nine sessions. Fixed in 0.13.0, [below](#ten-minutes-of-steady-work-on-windows-2026-12-24).
- **Escape stops a running command on neither path** (0 of 6), and through the Claude CLI `sh` and `sleep` outlive tazuna.
  Fixed after 0.11.0: 6 of 6, both processes gone 55-62 ms after the key ([rows](realwork/pc-external-stop-windows.jsonl)).
- **Large pastes fail on both paths** at 64 KiB and 1 MiB (12 of 12): they arrive key by key. Claude Code: 65 and 961 ms.
  Fixed after 0.13.0, [below](#large-pastes-on-windows-2026-12-24).
- `peak_mib` in the `session` and `sustained` rows is the launch's peak: sampling for it stops at the first input. Rows from
  later runs call it `launch_peak_mib`. Memory during the work is in their checkpoints.
- The README's cards are drawn from these rows by [`docs/benchmarks/readme_cards.py`](../docs/benchmarks/readme_cards.py).
- tazuna's peak of about 100 MiB after a first message is a short start of Claude Code (92 MiB) for its model list.
- Failures as on the Mac: OMP's ui, typing, large input and cancel; OpenCode's typing and 1 MiB paste; Codex's 1 MiB paste;
  Goose's network row; `large-read`, cut by every CLI's cap. Here only: pi's 1 MiB paste, OpenCode's 64 KiB one, and single
  runs of Claude Code (first launch after a boot, input not cleared), pi (cancel) and Codex (two slow exits).
- The round paused after 100 of the 120 cold launches; the PC was forced off and Defender updated its definitions before the
  rest. Those 20 were slower for every CLI (Claude Code cold 1.80 s against 1.51); they are in the medians, which move by at
  most 7%.
- A first round on 2026-12-22 is not kept: ended processes counted as alive (their handles lacked SYNCHRONIZE), which
  added 33 KB and a slower sample each. The self-test now covers it.

### Ten minutes of steady work on Windows (2026-12-24)

Where 0.11.0's CPU went, over ten turns on the own loop (3.6-3.7 s in 100 s): git 55%, the screen's process 37%, the engine
4%, a shell that read today's date 4%. Stack samples of the screen's thread, once git was mended: 34% opening, waiting on and
closing the console (crossterm opens CONIN$ for each wait, up to 60 a second), 13% its size (CONOUT$, opened before every
frame), 7% the hidden cursor's own write.

- **git.** A turn ran `status` and `hash-object` as it was sent, and `status`, `hash-object` and `diff --shortstat` at its end.
  A file's hash is now kept while its size and times stand (as git's index does; never for one written in the last 3 s), the
  line count while the status with its blob ids and the hashes stand, and `diff` is left out where there are only new files.
  Two `status` are left. Git for Windows' `cmd\git.exe` starts the real one and waits: `hash-object` 22 ms of CPU through it,
  10 without, and 69 against 40 ms to the answer.
- **The console.** One handle stays open to wait on, the size is asked through the open output, the cursor goes out with the
  frame.

Then the sustained protocol (60 turns) with the builds side by side on the idle PC, started ten seconds apart
([rows](realwork/pc-sustained-git-windows.jsonl)). Before: 0.11.0 with the Escape fix; after: the same with this change alone.

| Setup | Round | CPU before (s) | CPU after (s) | git before | git after | Screen before | Screen after |
|---|---:|---:|---:|---:|---:|---:|---:|
| tazuna | 1 | 22.7 | **10.2** | 12.9 | 3.3 | 8.7 | 6.0 |
| tazuna | 2 | 21.2 | **8.8** | 12.1 | 3.1 | 8.0 | 4.9 |
| tazuna-claude | 2 | 25.3 | **14.0** | 12.7 | 3.4 | 8.1 | 6.2 |
| Claude Code 2.1.355 | 1 | 10.0 | | | | | |

- The own loop is level with Claude Code here: one run of Claude Code, two of each build. Through the Claude CLI tazuna is 1.4
  times it, `claude` itself 4.3 s of that.
- Not a replacement for the 0.9.0 round's cells: three and four sessions ran at once, and Claude Code took 10.0 s, not 8.6.
- The split by program and the stack samples came from a wrapper around `pc_edges.py` that is not in the repo.
- A first try during a game is not kept: four of five sessions missed their first turn, all started together.
- Not measured: macOS and Linux, where the hashes, the line count and the one write a frame apply too; memory.

### Large pastes on Windows (2026-12-24)

Windows gives a program no word that something is a paste: it comes as keys pressed and let go, and tazuna took one a frame.
Recorded in a real console, they come in portions of 4,096 characters, at most 5 ms apart (64 KiB in 57 ms, 1 MiB in 781).
tazuna now looks at what is waiting. More characters than hands type in that time are taken out at once as one paste, until
none come for 15 ms; fewer stay keys.

`pc_large.py`, three runs each, all exact at the simulator ([rows](realwork/pc-large-paste-windows.jsonl)); median ms until the
marker typed after the paste is on screen:

| Setup | 64 KiB, 0.9.0 | 64 KiB, now | 1 MiB, 0.9.0 | 1 MiB, now |
|---|---:|---:|---:|---:|
| tazuna | failed | **101** | failed | **1,053** |
| tazuna-claude | failed | **110** | failed | **1,055** |
| Claude Code (2.1.355 now) | 65 | 100 | 961 | 1,303 |

- Smaller ones, one run each: 4 KiB 2,232 → 22 ms, 8 KiB while a reply streams 4,879 → 31 ms. Before, here and for typing below:
  0.11.0 with the Escape and CPU fixes.
- `€` on a US layout and joined emoji lost characters before: Windows sends those with the Alt key let go, which crossterm
  reports as a key release. They arrive whole now.
- Still keys: typing by hand, a held key (33 of 33). A paste that ends in a line break is not sent, as before.
- Typing (`pc_typing.py`), median ms idle / waiting / streaming, three runs: 0.42-0.47 / 0.64-0.97 / 0.66-0.76, before
  0.38-0.47 / 0.88-2.69 / 0.95-2.2.
- The recorder and the one-run checks came from scripts that are not in the repo.

## Reproduce

Use Python 3.14 with `pyte==0.8.2` and the staged layout above. The inventory assumes the tested install channels in `pc_storage.py`. Use a fresh filename for a new experiment. Repeating the same screen command resumes recorded rows, including failures, and rejects a changed reported version. Do **not** use `taskpolicy -b` for timed launches.

For a repeat, leave Hermes out of the rotation until its gateway can be isolated and counted (the original run included it after Vibe). Never stop processes by executable name alone.

```sh
python3 bench/pc_storage.py "$root" > "$root/logs/storage.jsonl"
python3 bench/pc_screen.py "$root" "$root/logs/screen.jsonl" \
  tazuna claude codex opencode pi omp freehand vibe maki dirge kilo cline aider crush goose gemini copilot qwen
python3 bench/pc_screen.py --startup "$root" "$root/logs/startup.jsonl" tazuna claude dirge maki goose pi
python3 bench/pc_work.py "$root" "$root/logs/work.jsonl"
python3 bench/pc_work.py --ui "$root" "$root/logs/ui.jsonl"
python3 bench/pc_session.py "$root" "$root/logs/session.jsonl"
python3 bench/pc_concurrent.py --rounds 1 "$root" "$root/logs/concurrent.jsonl"
python3 bench/pc_concurrent.py "$root" "$root/logs/concurrent.jsonl"
for case in lines diff read pages paste64 paste1024; do
  python3 bench/pc_large.py "$root" "$root/logs/large-$case.jsonl" "$case"
done
python3 bench/pc_typing.py "$root" "$root/logs/typing.jsonl"
python3 bench/pc_resume.py "$root" "$root/logs/resume.jsonl"
for case in small files history; do
  python3 bench/pc_repo.py "$root" "$root/logs/repo-$case.jsonl" "$case"
done
```

On AC power only, use `pc_ac.py` with `cancel`, `session` or `idle`, optionally followed by the setup names from the corresponding table (`omp` is also accepted for `cancel`). The first two default to three repetitions, idle to ten. `--rounds N` (1–10) sets the total; a repeat with the same file resumes by setup and repetition, including excluded rows. A power change invalidates the trial and the next trial requires AC again.

```sh
python3 bench/pc_ac.py "$root" "$root/logs/ac-cancel.jsonl" cancel
python3 bench/pc_ac.py "$root" "$root/logs/ac-session.jsonl" session
python3 bench/pc_ac.py --rounds 4 "$root" "$root/logs/ac-idle.jsonl" idle
python3 bench/pc_ac.py "$root" "$root/logs/ac-idle.jsonl" idle
```

`pc_edges.py` runs the two tazuna paths and stock Claude Code. On AC, use `--rounds 1`, then `--rounds 2`, then `--rounds 3` with the same output to run the sustained comparison in three resumable batches of about 31 minutes. An interrupted session restarts from scratch. The default is three rounds. Use separate outputs for `--smoke`, which permits short functional checks on battery and omits performance metrics.

```sh
python3 bench/pc_edges.py --smoke "$root" "$root/logs/external-smoke.jsonl" external
python3 bench/pc_edges.py --smoke --rounds 1 "$root" "$root/logs/reset-smoke.jsonl" sustained
# AC only:
python3 bench/pc_edges.py "$root" "$root/logs/external-ac.jsonl" external
python3 bench/pc_edges.py --rounds 1 "$root" "$root/logs/sustained-ac.jsonl" sustained
```

Only in a quiet window on a discharging Mac with sufficient battery, run the following **separately**. Each uses a new file, keeps excluded rows, and resumes by CLI and round. `--rounds` is a total (1–10, default 3). The runner stops at a reported 45% reserve, on external power or charging, or if the resource or usage guard trips. The paired test takes one CLI. For a replacement window run the affected CLI alone in a fresh file with `--rounds 1`. Do not change the display or power settings during a round.

```sh
python3 bench/pc_energy.py --battery "$root" "$root/logs/paired.jsonl" tazuna
python3 bench/pc_energy.py "$root" "$root/logs/idle-energy.jsonl"
python3 bench/pc_energy.py --active "$root" "$root/logs/active-energy.jsonl"
```

For the large, typing, resume and repository runners, use separate files per workload. An optional list of CLI names goes last. Each records three repetitions. Failures are saved too; a fresh file is required for a retry. The repository screen needs at least 10 GiB free before fixture creation.

`pc_concurrent.py` takes optional setup names (`tazuna`, `tazuna-claude`, `claude`, `pi`, `omp`, `freehand`, `codex`, `opencode`). `--rounds` is a target of 1, 2 or 3 total rounds (default 3). Reuse the output path and setup order to resume. The simulator serves inference only; optional catalog and discovery GETs receive 501. No model account or login required.

`pc_session.py` takes optional setup names after the output path (`tazuna`, `tazuna-claude`, `claude`, `pi`, `freehand`, `codex`). It resumes between complete sessions, never mid-conversation. Use a new output to retry failure rows.

`--startup` runs 20 launches per CLI without idle windows. The original five-launch table predates single-marker validation; only compare timings within a protocol. The sampler follows previously observed helpers after reparenting while the PID **and** start timestamp match. Processes detaching before the first observation can still be missed.

`pc_work.py` accepts a subset of setup names after the output path. It resumes by setup, workload and repetition, including errors. Use a new output to retry failures. All IP requests from each client are restricted to an ephemeral loopback simulator port. Only placeholder keys are provided. No upstream model, account or subscription meter is needed. The runner respects benchmark pause/abort files. `pc_sim.py` implements the subset of Chat Completions, Responses and Messages used by these fixtures, with JSON and SSE responses; it is not a general model server.

- Storage counts logical regular-file bytes once per inode per install, not allocated blocks or download size. Excludes package-manager caches outside the selected directories. Includes packaged dependencies, the whole DeepSeek desktop app and Hermes's source checkout, plugins and managed tools. The runtime column estimates the external Node executable or Python prefix only, not a complete dependency closure. Don't add it again if shared. Only five original archives were available.
- Rotate the starting CLI across five rounds. Answer terminal capability queries in a 120×40 PTY. Fresh empty Git repo and isolated settings, warm executable caches, Hermes's dedicated install home reused. Codex `--no-daemon`, OpenCode `--standalone`. Offline placeholders, not a signed-in account. With echo and canonical input off, send `zqv8` after first visible text, **without Enter**. Verify it remains on the rendered screen 400 ms later and review local previews for false positives before publishing. Delete the marker. Only share rows with `preview` removed.
- On the first three rounds sample 15 s of idle starting at least 5 s after launch and at least 1 s after clearing input. Sample descendants via `libproc` every 25 ms during startup and 250 ms while idle. Calibrate Mach ticks against process CPU time. Keep cumulative counters for observed children even after they exit; sum RSS only for live processes. Short-lived children can be missed and RSS may double-count shared pages. The raw rows also include CPU ms, physical footprint, I/O, threads, descriptors, context switches and post-exit storage deltas. `home_delta` excludes preloaded config; `scratch_bytes` is what's still in the private temporary directory, not all files written on the machine.

### Linux

The screens run on Linux too ([`pc_linux.py`](pc_linux.py), the twin of `pc_mac.py`). [`linux/setup.sh`](linux/setup.sh)
makes a `bench` user, installs Node and every CLI at the Mac round's versions into `/home/bench/stage`, warms the Python
environment, then `close` lets the bench user reach loopback only (nftables, `meta skuid`): the stand-in for the Mac's
`sandbox-exec` profile, and the screens refuse to start while a public address answers. [`linux/round.sh`](linux/round.sh)
runs the whole round as that user. What differs from the Mac:

- CPU per thread from `schedstat` (nanoseconds), never below the process's `utime + stime`; memory is `VmRSS`, the
  footprint `RssAnon + RssShmem`; disk I/O from `/proc/PID/io`.
- "Wakeups" are voluntary context switches (macOS counts interrupt wakeups): never compared across systems.
- Memory pressure from PSI, or from `MemAvailable` on a kernel without it; the power source is AC unless a battery
  discharges. Cold starts drop a CLI's files with `posix_fadvise(DONTNEED)`; `mincore` checks as on the Mac.
- The network screen's `blocked` is empty: the firewall's rejects carry no process, so only the proxy's record counts.
- A staged process still running after a launch is ended and listed in the row's `left_running`; the Mac stops the
  round instead. On Linux omp leaves `__omp_worker_daemon` and Cline its hub (`--cline-hub-daemon`) after quitting.
- No energy screens. A VM shares its host: record the size, region and the host's load, and never pool with the Mac.

### Windows

The screens run on Windows 11 too ([`pc_windows.py`](pc_windows.py), the twin of `pc_mac.py`), since 2026-12-22;
results in the [0.9.0 round](#090-round-windows-2026-12-23). In Git Bash, then PowerShell:

```sh
bash bench/windows/install.sh                          # the CLIs at the pinned versions, in C:\tz-bench; no admin
# in a PowerShell window opened as administrator: the `bench` user and its loopback-only firewall rule, tested
powershell -ExecutionPolicy Bypass -File bench\windows\setup.ps1 close      # `remove` undoes it
# as yourself again: every screen once, then the round (overnight, plugged in, PC left alone)
powershell -ExecutionPolicy Bypass -File bench\windows\as_bench.ps1 windows\check.py C:\tz-bench\stage   # `--only KIND,KIND` before the stage for some
powershell -ExecutionPolicy Bypass -File bench\windows\as_bench.ps1 -Background windows\round.py
```

Windows applies the firewall rule to the `bench` user alone: tested 2026-12-22, loopback answers and 1.1.1.1 and 8.8.8.8 do
not. The screens refuse to start while a public address answers. `PC_OPEN_NETWORK=1` tries the scripts without the block; the
rows then say `"network": "open"` and are not results. What differs from the Mac:

- The CLIs run on a pseudoconsole (ConPTY). It keeps a screen of its own and sends its changes at most every 15 ms or so: the
  first after a pause goes at once (a key at rest shows in under 1 ms), one during a stream can wait that long, for every
  CLI. Terminal bytes are the console's, not the CLI's. Its process (conhost) is not counted. The input marker is
  looked for on the rendered screen, as it can arrive in two redraws.
- CPU time is the cycle counter over its rate (GetProcessTimes moves in 15.6 ms steps); the footprint is the private
  working set; "wakeups" are context switches, up to 0.2 s late; read and written count pipes and the console too.
- Each CLI runs in a job object. `left_running` lists what outlived it by 0.3 s (OMP's worker, every time); the job then
  ends it.
- A CLI has 25 s to show its input, as Aider's first start took 8.6 s.
- Codex and Dirge ignore USERPROFILE: `CODEX_HOME`, `DIRGE_CONFIG_DIR` and `DIRGE_DATA_DIR` keep them in the trial's home.
- Cold starts purge a CLI's files by opening them unbuffered; `hard_faults` (pages read from the disk) shows it worked:
  about 9,900 for Claude Code cold, 2 warm. node.exe in Program Files cannot be purged: `kept_bytes`.
- **Defender stays on**, as it is for users, and is part of every launch. Creating the same signed node.exe took 7 ms in
  Program Files and 110 ms as a copy elsewhere, 371 ms with its signature broken; tazuna 0.9.0 (unsigned) 115-130 ms,
  Claude Code (signed, 313 MB) 371 ms (2026-12-22, median of nine).
- node is the PC's own, not staged: record its version with a round.
- Freehand 0.1.6 has no Windows version: left out.
- No energy screens.

### Regression check (2026-12-16)

Each change since 0.4.9 that moved a metric is listed in [`docs/pc_history.py`](../docs/pc_history.py) with its A/B files
here; the report's [Changes since 0.4.9](../docs/PC-BENCHMARKS.md#changes-since-049) section is generated from it. A
change's limit is the shipped median plus the larger of 10% and twice the spread of the shipped samples. To check a later
build, run the change's bench again on this Mac and power source, then compare:

```sh
python3 bench/pc_regress.py --list          # keys, shipped medians, limits and the command for each
python3 bench/pc_regress.py launch-input "$root/logs/startup.jsonl"
python3 bench/pc_regress.py turns-bytes OUT.jsonl NEW   # rows labelled NEW by pc_ab_sustained
```

Exit 0 is within the limit, 1 a regression, 2 nothing comparable. Two samples per build (the ten-minute A/Bs) give a
thin spread, which is why the floor is 10%; the git-per-turn limit rests on one session per build. Limits from this Mac
do not apply to Windows or Linux: those get their own once their baselines exist.

## Remaining

[Phase tracker in ROADMAP.md](../ROADMAP.md#pc-benchmark-phases-2026-12-14-v049). Mac edge cases done 2026-12-15. Linux VM round done (0.4.24, 2026-12-19). Windows round done on 0.9.0 ([results](#090-round-windows-2026-12-23), 2026-12-23). Next: the Mac and Linux again on the versions pinned in [`windows/install.sh`](windows/install.sh), a frozen baseline per machine before any tuning.

Mac edge cases, run on AC with the local simulator only: tazuna own loop, tazuna via the official Claude CLI, and stock Claude Code.

- [x] **External-command cancellation** ([results](#external-command-and-reset-checks-2026-12-15): tazuna does not stop the command, a bug). Interrupt a harmless, bounded command in a disposable repo. Confirm it actually started, check the command and its child stop, verify a follow-up works, and check for survivors after exit. Keep separate from cancelling a model stream.
- [x] **Sustained workload** ([results](#ten-minutes-of-steady-work-2026-12-15)). Three 10-minute sessions per setup, rotating order, one at a time. Repeat a fixed mix of local replies and file reads; verify progress, record CPU, memory, wakeups and storage over time. This is a screen, not an hours-long endurance test.
- [x] **Resource retention** (same section: no descriptor, thread or process growth in tazuna). In those sessions compare settled memory, threads, descriptors and child processes after warm-up, after work and after clearing the conversation where supported. Check leftovers after exit. Do not infer a leak from RSS growth alone.
- [x] **Handoff.** Record exclusions and results, update the report and run `python3 docs/pc_report.py --check`. Next: port to Windows and the Linux VM. No deliberate memory pressure on the workstation.

Completed work and broader follow-ups:

- [x] Single-input startup validation on six CLIs and a first local headless and interactive comparison of both tazuna paths.
- [x] AC validation: 90 idle windows, a one-Escape cancellation and recovery screen, and a short standardized developer session.
- [x] Cold starts ([cold launches](#cold-launches-2026-12-16)): six CLIs, ten rounds on AC, files evicted without root.
- [x] Network at launch, onboarding, composer visibility and processes left after exit ([network](#network-at-launch-onboarding-and-exit-2026-12-17)): eight CLIs, 2026-12-17.
- [x] Helpers left after real work: in the 0.4.9 round's 1,121 recorded runs of 20 setups (sessions, streams, pastes, concurrency) only tazuna left processes, the six command-stop trials of each path, the Escape bug fixed in 0.4.10.
- [x] Outliers ([outliers](#outliers-2026-12-17)): the slow launches were first launches; the launch round now warms up.
- [x] Initial 100-turn interactive memory and storage comparison across six setups.
- [x] Concurrent sessions, up to ten per setup within the workstation budget. OMP qualified with title generation disabled.
- [x] Initial large response, fenced diff, paging/resize, read coverage, paste, single-key distribution, resume and Git workspace screens.
- [x] Quiet-window pilot: process energy while idle, waiting and streaming. Whole-machine idle differences were below background variation.
- [x] Generated Mac report, light and dark charts and a CI check for stale output.
- [x] Version history since 0.4.9 in the report, and regression limits with a check (`pc_regress.py`).
- [ ] Validate large workloads across additional configurations. A rendered fenced diff is not a review of a tool's actual edits. Reserve memory-pressure tests for the disposable, resource-limited VM.
