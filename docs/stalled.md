# Stalled tasks

**A task stalls when its agent works but gets nowhere you can see, or when its finish sits in the board's check and
never reaches its review.** The board tells the automations that wait for it and a coordinator on autopilot that looks
after the task, once per stall. It is a hint that something may hang, never proof: nothing is stopped, and what to do
about it is theirs (or yours).

A working task counts as stalled when either holds:

- **Quiet:** its agent's screen has shown nothing new for `stall.after` (20 minutes unless you set it).
- **Late:** it ran past the Watcher's estimate by as much again, and by at least `stall.after`. The estimate is the
  minutes left the board worked out when the Watcher's guess last moved ([the Watcher](watcher.md)): ten minutes left
  at 50% means stalled thirty minutes later if the guess is still 50%. A screen that keeps moving while the guess does
  not (an agent trying the same thing again and again) stalls this way.

A task the board is finishing counts as stalled too:

- **In the check:** its stage has been "checking" for `stall.after` and no reviewer has started. That stage covers
  everything the board does between the agent's last turn and the review: committing what was left, bringing main in,
  the setup, the repo's check. A step that hangs there (a fetch, a setup or a call that never answers) would otherwise
  leave the task silent, since `review.timeout` counts only once the reviewer runs. Its row says
  `Checking since 14:05, no reviewer yet` for as long as it lasts. `check.timeout` (15 minutes) stops the check itself
  before that, but not the steps around it; a repo whose setup and check together take longer than `stall.after` should
  have a longer `stall.after` of its own.

```
herdr-projects set stall.after 45m                     # for every task of yours
herdr-projects set stall.after 1h --repo my-app        # a repo whose builds print nothing for a long while
herdr-projects set stall.after none --task my-app/12   # never for this one
```

`stall.after` is a setting like every other ([settings](settings.md)): the task, your entry for the repo, you, built
in. `none` turns stalls off.

## Who hears of it

- **Automations:** `--when stalled` fires once per stall ([automations](automations.md)). The new task is told
  `Event: stalled: its agent showed nothing new for a while or ran well past its estimate, or its finish stayed in the
  board's check with no reviewer started`.
- **A coordinator on autopilot:** `stalled` in `autopilot.when` (on unless you left it out) wakes it for a task it may
  look after: `Autopilot: HSW-84 has shown nothing new for 21m`, `HSW-84 ran well past its estimate`, or
  `HSW-84 has been checking since 14:05, no reviewer yet` ([autopilot](autopilot.md)). Its rules say to look at the
  task first (`details`), then nudge it with `tell`, or stop it. A stalled task needs looking after, so it wakes the
  coordinator also when its `autopilot.tasksAtOnce` are full, and `autopilot show` lists it (`HSW-84 (has stalled)`).

Each stall is heard of once, however long it lasts. It is remembered until something re-arms it: new output on the
screen, a new run of the agent, or a guess of the Watcher's that moved; for one in the check, a change of stage (the
reviewer starts, the check fails and goes back to the agent, the branch is pushed, you stop it). Only that makes the
next stall a new one; a dialog for a minute or a status that flapped does not, nor does a change of `stall.after`. A
task that stalls both ways at once is one event.

## What counts

- **Only an agent at work, or the board before its review**: the task's stage is working and herdr's last word on its
  pane is working, or its stage is checking. A task waiting for you (a question, a permission, a yes), one under review
  (its reviewer has `review.timeout`), one pushing or merging, and one waiting for the board to try again after a
  provider error never stall. Nor does a task done as several attempts at once ([attempts](attempts.md)), nor another
  machine's task here: that one is judged on its own machine.
- **New output is new words.** About once a minute the board reads the screen of every agent at work and compares its
  words as the Watcher does: a spinner, a timer, a token count or any other number that moved is not new. This look
  costs no model call and runs with the Watcher off too. With the Watcher off there is no estimate, so only quiet
  counts.
- **Only while the board looks.** What a task keeps (`output` in its file: when its words last changed, and the last
  look) is what everyone judges by, the keeper and an open board alike. A last look more than ten minutes old says
  nothing, and a gap in looking that long (the machine slept, herdr or the keeper was down) starts the count again: a
  sleeping laptop does not make every task stalled when it wakes. A task in the check is judged by when its stage
  became checking (when its stage last changed, as the task keeps it), by the clock on the wall.

Code: `crates/flow/src/stalled.rs` (the judgement), `crates/flow/src/stalled/checking.rs` (a task in the check),
`crates/flow/src/watcher/output.rs` (the look at the screen).
