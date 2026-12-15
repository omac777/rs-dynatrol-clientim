# Browser instance hygiene for wasm WebGL measurements

Why this file exists: a whole line of investigation ("the Slint chrome stops rendering after roughly
20k animation draws") turned out to be an artefact of how the test harness launched and killed Falkon.
The measurement instrument was the bug. The rules below make that class of error structurally
impossible rather than merely discouraged.

## The failure

Test scripts launched Falkon through a scratch symlink:

```text
~/.jcode/scratch/falkon-sam -> /usr/bin/falkon
```

The intent was traceability: a distinct name marks a process as test-owned. On Linux this backfires,
because the task name (`comm`, what `ps` shows in `COMMAND`, what `pgrep -x` and `pkill -x` compare
against) is derived from **the basename of the path that was exec'd**, not from the resolved symlink
target. So:

| launched as | `comm` |
| --- | --- |
| `/usr/bin/falkon` | `falkon` |
| `~/.jcode/scratch/falkon-sam` | `falkon-sam` |
| a longer name | truncated at 15 chars, e.g. `falkon-sam-prob` |

Cleanup used exact matching:

```bash
pkill -x falkon        # misses falkon-sam and every QtWebEngineProcess
```

Result: the cleanup script printed "0 windows remain" while several windows were alive. Every WebGL
measurement taken after that line was contaminated, and the contamination was invisible to the harness.

It also made `killall` look broken when it was not. Verified with a symlinked `sleep` and `killall -0`
(signal 0 sends nothing):

```text
comm names present : falkon  falkon-sam  falkon-sam-prob
killall -r 'falkon'        -> matched all   (unanchored regex)
killall -r 'falkon.*'      -> matched all
killall -0 falkon          -> matched only the exact name
pgrep -x falkon            -> matched only the exact name      <-- the actual bug
```

`-r` takes an extended regex, unanchored, and matches `comm`. Exact matching was the only broken form.
Separately, one `killall -r 'falkon.*'` did fire correctly and destroyed a measurement, because it ran
while my own in-flight endurance test had a live window. Killing everything is not the same as leaving
the right thing running.

## Why extra windows invalidate the result

QtWebEngine is Chromium. Chromium caps live WebGL contexts per GPU process and discards the oldest
under pressure. A background window therefore starves the window under test, and the symptom is the
foreground page keeping a stale composited frame while the app inside it carries on drawing. That is
indistinguishable, from the outside, from a renderer bug in the application.

Two more counting traps found the same way:

* One `falkon` launch is a process **tree**, roughly one root plus four `QtWebEngineProcess` helpers.
  Counting matching processes says "2 windows" for one window. Count tree **roots** instead.
* `proc.terminate()` signals the parent only. The renderer children survive it, so a test that believes
  it cleaned up can leave a window behind. Kill the whole tree.

## Rules

1. **Never rename or symlink the binary under test.** Identify test instances by their debug port and
   recorded pid, not by process name.
2. **Exactly one browser window per measurement.** Enforce, do not remember. Use
   `browser_sam.py:OneBrowser`, which refuses to launch when any browser process is already alive and
   kills the full tree on exit, including on exception.
3. **Count instances as roots**, zombies excluded (`stat` contains `Z`; a zombie has no window and
   holds no GPU context).
4. **Assert the instance count at every step of a rendering test** and print it in each row of output,
   so a contaminated run is visible in the data rather than inferred later.
5. **Give each phase its own browser, sequentially**, never concurrently: an instrumented or
   heavy-patching run must not share a process with a run whose result matters.
6. **Verify cleanup against an independent source** (the port is closed, the process list is empty),
   not against the exit status of the command that was supposed to clean up.
7. One HTTP server is authoritative: `http://127.0.0.1:8142/index.html`. Do not start ad-hoc servers on
   other ports for the same build; they create pages that look identical but differ.

## Consequence for earlier results

Any rendering conclusion recorded while more than one Falkon window could have been alive is **void, not
proven**. That includes the chrome-decay timeline, and it includes any run that trusted
`pgrep -x falkon` as evidence of a clean slate.
