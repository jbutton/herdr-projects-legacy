# Extra usage: an agent past its usage window

**An agent on a subscription works within a 5-hour window and a weekly one. Past them, it either stops ("out of
allowance") or, where extra usage is on, goes on and is paid for by it**: Claude Code's usage credits, Codex's credits on
a ChatGPT plan. Nothing fails then, so nothing used to show it. The board now reads where each agent stands in its
windows, says when one works on extra usage, and does what `usage.extra` says, for each program its own where you set
one.

```
herdr-projects set usage.extra defer                 for every task of yours: wait for the window instead
herdr-projects set usage.extra ask --repo my-app     for one repo: stop and ask me
herdr-projects set usage.extra allow --task 12       this one may run on it
herdr-projects set usage.extra.codex allow           Codex may run on it; Claude Code goes by usage.extra
```

## What the board can see

It reads what each program saves anyway. It costs no model call.

| Program | What it says | Where the board reads it |
|---|---|---|
| Claude Code | its 5-hour and weekly windows, how much of each is used and when each resets | the input Claude Code gives its status line, after every answer |
| Claude Code | a request refused because the window is used up, with the exact reset | its saved conversation (`quotaLimits`) |
| Codex | both windows, when each resets, and whether credits are there | its saved conversation, after every answer (`token_count`, `rate_limits`) |
| Codex | a request refused | its saved conversation |
| pi and the others | nothing about windows | — |

**On extra usage** means: a window is at 100% or more, and answers are still being served. For Codex that is with credits
there; for Claude Code, the status line's input only comes after an answer was served.

- **Claude Code's status line.** The board already gives each Claude agent it starts a settings file of the task's own
  (for its turn-end hook). That file now names the board's own status line: it keeps the windows beside the task
  (`window-agent.json` in the task's folder) and then runs **your own status line command** with the same input, so the
  agent's pane shows yours as before. Yours is found where Claude Code looks: the project's local settings, the
  project's, then yours, with your `padding`. With no status line of yours, the agent's is empty.
- **Codex's own sessions.** The newest Codex conversation of the machine, yours or a task's, is read once a minute, so
  Codex's window is known before a task runs it, and before a start or a review under `defer`.
- **While a task waits for a window**, that program is read again every few seconds by the keeper's pass: Codex's
  newest conversation, and for Claude Code the status line input kept beside the waiting task. Every other Claude agent
  of the board at work is read anyway.
- **What is not seen:**
  - Claude Code's saved conversation says nothing of extra usage while answers are served.
  - Claude Code's notice "You're now using usage credits" is a short-lived note on its screen, not something the board
    can rely on.
  - Claude's per-model weekly bucket (the "Fable limit") is not in the status line's input.
  - With an API key, or where your organisation's managed settings set the status line, there are no windows to read.
  - For pi and Herdr's other programs, `usage.extra` does nothing, and `show` says so (`does nothing for pi: its usage
    window cannot be seen`).

Each program's window is kept for the machine in `usage.json` in the board's data folder: the newest reading of any of
its agents. A window whose reset has passed is a fresh one, and so is one a newer reading shows with room: a reset you
bought early is seen as soon as something reads it, by a task of the board or by you using that program.

### When it happened: `herdr-projects usage`

`usage.json` holds only the newest reading. Every reading that changes something (a window's percent or reset, extra
usage starting or ending, a refusal) is also kept as one line in `usage-log.jsonl` beside it; a reading that only came
later is not. Past 2 MB the oldest half goes.

```
herdr-projects usage                  the last 7 days, every program
herdr-projects usage claude --days 30
```

```
Wed 11-18 09:12  claude 5h 96% (resets Wed 12:20) · week 25% (resets Mon 18:00)
Wed 11-18 09:29  claude 5h 100% (resets Wed 12:20) · week 25% (resets Mon 18:00)  << ON EXTRA USAGE from here
Wed 11-18 12:21  claude 5h 1% (resets Wed 17:20) · week 27% (resets Mon 18:00)  >> off extra usage
```

It holds what the board read from its own agents only: your own sessions, the Claude app, and Claude's per-model
weekly bucket are not in it (above). `--json` gives the lines as kept.

## What you see

For every task, whatever `usage.extra` says:

- **The row**, while its agent works on extra usage, before what the agent is doing: `On extra usage since 14:10 ·
  Running the tests`. Herdr's sidebar follows the row.
- **`herdr-projects details <id>`**: a `usage` entry: the program, the setting, its windows, whether it is on extra
  usage, since when (`extraSince`, `extraSinceAt`) and when the window resets (`resets`, `resetsAt`), and a stop or a
  wait for it.
- **`board.notify`**: once per task and episode of extra usage, not on every turn: the bell rings, or your command runs
  with `HERDR_PROJECTS_EVENT=extra usage`. Once the window resets, a new episode is told again. A stop under `ask` tells
  you as "needs you" instead.
- **The header**, for each program whose window is known: `Claude: extra usage since 14:10, resets 17:00`,
  `Claude: out of allowance until 17:00`, or `Codex: 5h 72%, week 78%`.

## The setting

`usage.extra` is a work setting: the task → your entry for the repo → you → the repo's own file → built in. It is one
of the facts the repo's own file may hold: your own places come before it, so it can never loosen what you set, and
`allow` is the built-in value anyway.

### One program's own: `usage.extra.claude`, `usage.extra.codex`

```
herdr-projects set usage.extra.codex allow     Codex may run on extra usage
herdr-projects set usage.extra.claude defer    Claude Code never does: it waits for its window
```

- **Each program goes by its own, where one is said, else by `usage.extra`**: the same three values, below. Your places
  are the ones of every work setting: the task → your entry for the repo → you. A program's own, said in any of them,
  comes before every `usage.extra` of yours: `set usage.extra allow --repo my-app` does not let Claude Code run on extra
  usage there when you said `usage.extra.claude defer`; for one task, say it for that program:
  `set usage.extra.claude allow --task 12`. Where you said nothing for the program, the nearest `usage.extra` counts.
- **The repo's own file comes after all of yours**, the same way: its word for the program, then its `usage.extra`. So
  what it says for one program never loosens what you set, `usage.extra` included.
- **The board decides by the program that is about to run, or is running**: the working agent's at its start and at
  work, the reviewer's for a review (the worker's program, where the reviewer's is not installed here), and a
  fallback's own before it takes over. A Claude Code agent under `defer` waits for its window while a Codex review of
  the same task runs on extra usage under `allow`. A fallback whose program allows extra usage is not passed over for
  it.
- **A stop for extra usage follows its own program's setting** while it waits: set to `allow`, it carries on.
- **Where it shows**: `show` and `show <id>` have a row for each, with where its value came from: `you`, or
  `you (usage.extra)` where it is your `usage.extra` that counts for that program (not marked `*` then: nothing was set
  for that program there). `details <id>`: the `usage` entry has what its program goes by (`setting`, the setting that
  said it in `settingName`, where in `settingFrom`) and what each program goes by (`settings`). A start that waits for
  you names the setting that held it: `(usage.extra.claude ask)`.
- In your `config.json` it is kept beside `usage.extra`: `"usage": { "extra": "defer", "extra.codex": "allow" }`. Written
  by hand below it (`"usage.extra": { "codex": "allow" }`) it is read too, and setting or unsetting `usage.extra` keeps
  it.

Below, `ask`, `defer` and `allow` are each program's as it reads them.

### `allow` (built in)

Today's behaviour: the agent works on, and the board only says so (above).

### `ask`

- **The moment the board sees the agent on extra usage, the agent is stopped**: interrupted as the stop key does, and
  held as every stop is (its helpers still at work a minute on end its program: [a stop holds the whole
  agent](stopping.md)), its work kept as it is, nothing committed, pushed or merged. The task waits for you under "needs you":
  `stopped: claude moved onto extra usage at 14:10 (resets 17:00)`.
- **Carrying on** (`Ctrl+R`, `herdr-projects retry <id>`, or a reply) continues on extra usage, and is leave for the
  rest of that episode: it is not stopped again until the window resets. The next time it moves onto extra usage, it
  asks again.
- **Take it as it is** (`Ctrl+L`, `herdr-projects finish <id>`) sends its work through the check and the review.
- Setting it to `allow` carries it on by itself; to `defer`, it waits for the window instead, and its line says so
  (and back to `ask`, it waits for you again).
- **A task does not start** while its program is known to be on extra usage. It waits for you in the queue:
  `waits for you: claude is on extra usage until 17:00 (usage.extra ask); Ctrl+R starts it anyway`.
- **A review does not start** while its reviewer's program is on extra usage: the task stops before it, under "needs
  you", `Reviewing: stopped: codex moved onto extra usage at 14:10 (resets 17:00)`. Nothing is handed to
  `reviewer.fallback` for it: you decide. Carrying on reviews it on extra usage, with leave for that episode. A review
  under way is stopped the moment its program is seen on extra usage, and reviewed again from the start when you carry
  on.

### `defer`

- **`worker.fallback` first**: the next agent on the list that is not on extra usage takes the task over, in the same
  worktree, as any hand-over does ([the fallback agent](fallback.md)): `codex took over from claude: claude is on extra
  usage until 17:00`. One whose program is on extra usage too is passed over (`codex is on extra usage too, until
  12:31`), unless its program allows it (`usage.extra.codex allow`). `board.notify` is still told, once, that its agent
  had moved onto extra usage.
- **Nobody to take it: the agent is stopped at once**, as under `ask`, its work kept. The task waits as `waiting for
  the usage window: resets 17:00`, with the queued tasks, not under "needs you". **At the reset it carries on by
  itself**, in its own conversation: the agent is told that the board stopped it for extra usage, not you, and that
  the window has reset.
- **A reset bought early** (such as Codex's "Full reset") is not waited out: a task waiting for the window carries on
  (or starts) as soon as a reading newer than its stop shows room in both the 5-hour and the weekly window, not only at
  the reset it was told. A reading with one of them still full, or that leaves one of them out, changes nothing. The
  board sees such a reading when an agent of that program answers: one of the board's, or you in Codex (see "What the
  board can see").
- **A task does not start** while its program is on extra usage, or its window is used up with nothing to pay on:
  started with an agent on the list that is not, else it stays in the queue as `waiting for the usage window: resets
  17:00`, holding no slot, and starts by itself once the window has reset. Codex's window is read afresh before a start.
- **A start its window ends** (the program comes up, finds its window used up and ends, before the board knew): it waits
  for that window as a task stopped at work does, `waiting for the usage window: resets 17:00`, and carries on by
  itself at the reset with its own text. Nothing is typed into the pane ([never into a shell](handing-over.md#never-into-a-shell)).
- **A turn that ends out of allowance** (extra usage off or used up), with nobody on the list to take it: it waits for
  that window too, instead of "Agent stopped: out of allowance until 17:00", and carries on by itself at the reset.
- **A review does not start** while its reviewer's program is on extra usage, or its window is used up with nothing to
  pay on. The first on `reviewer.fallback` whose program has room, or allows extra usage, reviews instead (Codex's window read afresh first,
  whether it is the reviewer or the fallback), a hand-over like any other
  ([the fallback agent](fallback.md)): `claude took over the review from codex: codex is on extra usage until 17:00`.
  With nobody on the list who has room, the task waits as an agent does, its row `Reviewing: waiting for the usage
  window: resets 17:00`, not under "needs you", and is reviewed by itself at the reset (or a reset bought early), or as
  soon as one on the list has room. A review under way is stopped the moment its program is seen on extra usage, and
  starts again from the beginning then. The check runs again before it, as for any review after a stop.
- **When the reset is not known**, it waits for you instead, under "needs you", with the reason.

`Ctrl+R` (or `retry`) carries on or starts it now, on extra usage, as under `ask`.

A chat-only task gets the warnings only: you are in that conversation.

## Beside the other settings

- **`worker.fallback`**: under `defer`, the list is used before any wait, at the start and at work. Under `ask`, nothing
  is handed over for extra usage: you decide. A hand-over for any reason passes over an agent whose program is on extra
  usage under that program's own `ask` or `defer`.
- **`limit.tokens`**: a cap per task, in tokens, whoever pays; `usage.extra` is about who pays, per window. Tokens spent
  on extra usage count as any others. A task stopped at its token limit stays stopped at it, and is not stopped for
  extra usage as well. Carrying on from either stop meets the other again where it applies.
- **`limit.time`**: a run that waits for the window is not running: its time does not count. An agent or a review
  stopped at its time limit stays stopped at it, and is not stopped for extra usage as well, even in the same pass.
- **`--after`**: a task waiting for others is not started anyway. Once they are done it is queued, and the start's rule
  above applies to it. A task that waits for the window is not done, so the tasks after it go on waiting.
- **Attempts and the plan step**: each attempt's agent and a plan's writer are agents at work like any other.
- **The reviewer**: its readings count for its program's window (the header, the next start). Under its program's
  `ask` and `defer` a review is held back or stopped for its own program's window, as above; under `allow` it runs on
  extra usage, as before. A hand-over of the review for any reason passes over one whose program is on extra usage
  under that program's own `ask` or `defer`. A plan's review (`plan.approve reviewer`) is a review too, and so is the
  reviewer's look at a question's options (`ask.review reviewer`: [a question's options](question-options.md)). The
  reviewer's comparison of several attempts is not held back.
- **A turn the board starts by itself** (findings sent back, a failed check, pull-request feedback, a retry after a
  provider error) is not held back before it starts: the same reading stops it once it runs.

## For contributors

- `crates/core/src/agents/read_window.rs`: a reading, from Codex's conversation, Claude Code's refused requests and its
  kept status-line input;
- `crates/core/src/agents/statusline.rs`: the board's status line for Claude Code, and your own run after it;
- `crates/core/src/store/usage.rs`: each program's window on this machine;
- `crates/flow/src/usage/`: the keeper's pass (`tick.rs`), the start held back (`gate.rs`), the review held back
  (`review.rs`), the stops and their carrying on (`stop.rs`), the words and the setting each program goes by
  (`words.rs`: `setting_for`); the stops are the limits' own (`limitStop` with `what: usage`; `role: reviewer` for a
  review);
- `crates/core/src/store/settings/lookup.rs`: a setting that falls to another (`fall_back`; `falls` in
  settings_list.rs: `usage.extra.codex` to `usage.extra`); `places.rs`: how your file keeps both;
- tests: `tests/usage.rs` and `tests/usage/` (`review.rs`: the review; `early.rs`: a reset bought early; `program.rs`:
  each program by its own setting).
