# A question's options, checked before they reach you

**With `ask.review: reviewer`, a question that offers you options is first read by the reviewer, who says which of
your rules each option keeps or breaks.** The question then waits for you as it always does, with that verdict beside
it. You still decide: the look answers nothing, and changes nothing on the task.

```sh
herdr-projects set ask.review reviewer --repo my-app        # in this repo, every question's options are checked
herdr-projects delegate 12 --ask.review reviewer            # for this task only
herdr-projects set ask.review none --task 12                # not for this one
```

## The setting

| Setting | Values | What it does |
|---|---|---|
| `ask.review` | `none` (built in), `reviewer` | `none`: nobody looks, the question is yours at once. `reviewer`: the reviewer checks a question's options against the repo's `reviewer.instructions`, the task and what it was told since, before the question reaches you |

It is a work setting: set for you, a repo entry or one task (`set`, `delegate --ask.review …`, the task panel), and
read when the agent asks, so a change counts from the next question. A repo's own file cannot set it.

## Which questions

A question gets a look when all of these hold:

- the task's own working agent stopped with `herdr-projects report <id> --state blocked --kind question --msg "…"`
  ([an agent that waits for you](waiting-for-you.md)). A permission, a sign-in or a wait the board says for the agent
  gets none;
- its message offers at least two options, each with its mark, in one line: `(a) … (b) …`, `a) … b) …`,
  `1. … 2. …`, `(1) … (2) …` or `Option A: … Option B: …`, from the first mark on, in order. A question with no options
  ("Waiting for the Coordinator", "Should the old settings file be removed") is yours at once;
- the task is not [chat-only](chat.md).

With `ask.review: reviewer`, the working agent's rules tell it to write its options that way.

## The look

The reviewer (`reviewer.agent`, its fallbacks as for a review) runs in a tab named `Question review`, in a read-only
mount of the task's folder made as for [a plan's review](plan.md): it can read the code and run what writes nothing,
and change nothing. It is told:

- the repo's `reviewer.instructions`, the rules it checks against;
- the task's title and description, and what you or a coordinator told the task since;
- the question as the agent asked it, its options one by one, and the agent's last message before it stopped;
- the agent's report, when it saved one.

For each option it says which rules the option keeps and which it breaks, quoting each rule as it is written, with its
proof: what it read or ran that shows it.

While it looks, the task's row says `The reviewer checks the question's options`, and the question has not reached you
yet: no notice, and [autopilot](autopilot.md) does not take it up. That holds for at most ten minutes after the question:
a look that has not ended by then leaves the question to you all the same.

## Where you see it

When the look ends, the task asks again as it did, and the verdict is beside the question:

- the task panel, under **Options**: where the look stands (`1 option breaks a rule`, the reviewer's own words, its
  program), then each option with the rules it breaks (red, `✗`) and keeps (green, `✓`), the proof after each;
- `herdr-projects details <id>`: its `question` entry, with the question, each option and its rules, and `words`, the
  same line as the panel's.

A look that could not run (no reviewer starts, no read-only mount on this machine, no verdict) says why in the same
place, and the question is yours as it is.

Your answer ends it: a reply from the board, `tell`, or words typed into the agent's terminal answer the question as
always, also while the look still runs (its tab closes, nothing is kept). The next question gets a look of its own.

## Extra usage

The look is a review for [extra usage](extra-usage.md): under the reviewer's program's `usage.extra ask` or `defer` it is
held back as a review is. The task stops as `Reviewing: waiting for the usage window`, and when the window resets the
reviewer looks at the question and the task asks again. Its tokens count as the task's.

## It is no review of the work

The look is not one of the task's review rounds and leaves the work as it is: the first review of the finished work is
still `Reviewer #1`, and nothing goes to the agent.

## For contributors

- `crates/flow/src/ask.rs`: what a task keeps of the look (`ask`), and the worker's rule;
- `crates/flow/src/ask/options.rs`: the options read out of the question's line;
- `crates/flow/src/ask/brief.rs`: the reviewer's brief and its verdict;
- `crates/flow/src/ask/look.rs`: the look, from the finish line or its own job (`run ask`);
- `crates/flow/src/ask/shown.rs`: its words for the task panel and `details`;
- `crates/board/src/board/view/panel/question.rs`: its part of the task panel.
