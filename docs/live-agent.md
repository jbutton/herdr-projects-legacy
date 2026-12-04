# A task whose agent is still open

**A delegate applies the settings as they are now, also to an agent that is still open in the task's pane.** A task
that waits for you (stopped, waiting for approval, failed) often still has its agent open, at rest. Delegating it again
used to only tell that agent "Continue this task.", whatever `worker.agent` said by then: the old program and model
kept working while `show` named the new one. Now the delegate compares the two first.

## What a delegate does

It holds the agent herdr sees in the task's pane against `worker.agent` as it reads with the delegate's own settings
(`--worker.agent`, `set … --task`, or a default that changed):

- **The same program and model:** it continues the agent, as before (`Continue this task.`).
- **The same program, another model:** it ends the program, as a hand-over ends one, and starts it again on the new
  model in its own conversation (`--resume`). The task's log (`runner.log` in its folder) and the delegate's answer say
  so: `worker.agent changed: claude/claude-opus-5-5 → claude/sonnet: restarted with its conversation`.
- **Another program:** it ends the agent, and the program the setting names takes the task over in the same pane with
  the hand-over prompt: the task, the commits so far, what is not committed yet and the last message of the one before
  it ([handing over](fallback.md)). The row and the task panel name it: `codex took over from claude: worker.agent now
  names codex`.

The model is told apart by the program's own names: `opus` is the `claude-opus-…` the agent says it runs, and a full
name with its date after it is that name. A setting that names no model asks for none, and an agent whose model is not
known yet (no turn of it has ended) is taken to run it.

Nothing changes, and the delegate is refused with why, when:

- the agent is in the middle of a turn: `proj/12: its agent is working on claude claude-opus-5-5; stop it, then
  delegate again`;
- its program does not end within a few seconds: `proj/12: its agent (claude claude-opus-5-5) did not end; nothing
  changed`.

## What `show` and `details` say

While the live agent runs another program or model than the settings give now, `show <id>` has a line under
`worker.agent`, and `details <id>` the same words as `liveAgent`:

```
* worker.agent   claude/sonnet   this task
                 its live agent runs claude claude-opus-5-5; the setting applies when it next starts (a delegate restarts it)
```

That holds for an agent the board did not start as well, such as a pane herdr restored with a bare `--resume`, which
runs without the board's settings (its program's own default model).

## A new description

A description changed while the agent was open (`describe`) reaches that agent with the next message the board sends
it: the continue text of a delegate, the first prompt of its program started again in its conversation, or a `tell`.
That message starts with the new description, once:

```
Your task's description changed at 2026-12-04 14:05. It replaces the one you started with:

<the whole description>
```

`describe` says so while the agent is open: `proj/12: updated (description) Its agent still has the old description:
the next delegate or tell sends it the new one.` A fresh start's first prompt holds the description as it always did.

## For contributors

- `crates/flow/src/flow/live_agent.rs`: the agent in the pane, against `worker.agent`; the line for `show` and
  `details`; ending it for a delegate, or refusing the delegate, before anything is changed (`actions/start.rs`);
- `crates/core/src/agents/models/same.rs`: is the model the program runs the one the setting names;
- `crates/flow/src/delegate/switch.rs`: the hand-over to another program (`liveChange` on the task);
- `crates/flow/src/delegate/described.rs`: the new description before the next message (`describedAt`,
  `descriptionSentAt`);
- tests: `tests/lifecycle/live_agent.rs`, `tests/lifecycle/described.rs`.
