# How work gets done

**You delegate a task. An agent works on it in its own worktree. When it says it is done, the board checks it, opens a
pull request, has a second agent review it, and waits for your yes. Then it merges and cleans up.**

```
delegate ─► agent works ─► finish line: commit, catch up with main, check ─► pull request ─► review ─► your yes ─► merge ─► clean-up
                 ▲                                    │                                         │
                 └──────── a failed check, a failed review or a conflict goes back ◄────────────┘
```

All of this runs with the board open or closed.

## Delegating

- **In a git repo**, the plugin asks Herdr for a worktree space (`herdr worktree create`), on its own branch
  (`work/<n>-<title>`), started from the remote's default branch (or from your commit, with `--workspace.from here`, or
  from another branch at the remote, with `--workspace.from develop`). A task in a repo never works in your checkout.
- **The remote's branch is fetched on every start**, the default branch (`origin/main`) as much as a named one, never
  asking for a password. A start waits for origin 10 seconds at most, all told: asking origin which branch is its main
  one (once, for a remote added by hand), waiting for another fetch of the same repo (one runs at a time) and the fetch
  itself. So a task starts from what was merged on GitHub since the last start, not from an older copy, and the finish
  does not have to merge it in later. Your checkout is never moved. If origin cannot be fetched in that time, the task
  starts from the copy this repo fetched last, and its log (`runner.log` in the task's folder) says so, with what git
  said.
- **Tasks of one repo can start at the same moment.** Herdr is handed the commit the task starts from, not
  `origin/main`, so git writes no upstream into the repo's shared `.git/config` at the start (the push at the finish
  sets it). Another git command holding that file anyway (`could not lock config file`) is waited out, five tries in
  under four seconds, and a start that fails still removes the empty branch it made, so the next start takes the name.
- **The branch's name is `workspace.branch`**, `work/{n}-{slug}` unless you set it: for you, for one repo, or for one
  task, never in the repo's own file. `{n}` is the task's number (`7`, or `7b` for an attempt), `{slug}` its title
  (`fix-the-login`), `{key}` its repo's key and number (`KIC-7`). So `feat/{key}-{slug}` makes `feat/KIC-7-fix-the-login`.
  A name git would not take is refused, with the nearest one it does. A name already taken gets `-2` after it.
- **Started from a named branch** (`workspace.from develop`, for a long branch with small tasks on top), the task lands
  there too. The branch is fetched from origin on every start (10 seconds at most, never asking for a password); one
  origin does not have is refused with the reason, and the task waits as failed. If origin cannot be reached, the copy it
  last gave is used, and the task's log says so. The task keeps up with that branch, its pull request merges into it (`gh pr create --base develop`),
  a pull request the agent opened itself is taken on only while it merges into it, and `merge.checks` reads the checks of
  a pull request into it.
- **A named branch with `merge.pr` off** (a host with no GitHub, so no `gh`) lands there with no pull request, also when
  it is origin's main branch, so one repo can take tasks on several feature branches at once. The commit is built from
  the one that was reviewed, as `merge.method` says (squash: one commit on top of the branch; merge: a merge commit of
  the two; rebase: the reviewed commit itself), and pushed to that branch at origin
  (`git push origin <commit>:refs/heads/develop`, within `merge.pushTimeout`). No checkout is touched, yours included, and nothing is forced: when the branch moved at origin,
  git refuses the push, and the task catches up with it, is checked again and pushed under the same approval. A push
  origin refuses for another reason (a protected branch, a hook) waits for you with git's own words.
- `workspace.setup` runs. Then the agent starts in that space's root pane, with the task and its rules.
- **Outside git**, the agent works in place, in a plain Herdr space.
- **At most `board.agents` (4) agents work at once.** More wait their turn. Tasks that wait for you hold no slot, nor
  does one waiting in line to merge behind another.

## Agents run with full access by default

```
claude --dangerously-skip-permissions
codex --dangerously-bypass-approvals-and-sandbox --no-daemon
```

(`--no-daemon` only from Codex 0.156.0, the first that has it: an older one quits on it.) This is as pi-work's agents
did. They can run anything as you, without asking: the rules and the review brief are guidance, not a sandbox.

- `worker.access ask` (and `reviewer.access`, `coordinator.access`) starts a program without those flags, so it asks
  before it acts. pi cannot ask, and the value is refused for it.
- `worker.access auto` starts it in its program's own auto mode, which does the safe actions without asking and stops
  the risky ones: `claude --permission-mode auto`, `codex --approve-for-me` (and Cursor's, Qwen Code's, Qoder's).
  Refused for every other program ([auto mode](auto-mode.md)).
- So a new task does not wait behind a "trust this folder?" dialog, the plugin marks the task's repo as trusted in the
  agent's own settings (`~/.claude.json`, `~/.codex/config.toml`; for pi, the task's worktree in
  `~/.pi/agent/trust.json`) before starting it. Only for a role with full or auto
  access.

### The reviewer's own start-up screens

Herdr reads two of Codex's own screens as `idle`, and the board types its brief into an idle agent: its enter then only
picks the screen's first choice, and the review waits until `review.timeout` (20 minutes unless set) and fails as timed
out. Seen on Codex 0.167.2 with Herdr 0.9.3 ([checked on Herdr](checked-on-herdr.md)). So for the reviewer, and for the
attempts' picker ([attempts](attempts.md)), which are the same program:

- **"Hooks need review"**: Codex shows it before its first prompt whenever a hook is new or changed: one of yours, or a
  repo's (`.codex/hooks.json`; Codex keeps a hook's trust by its file's path, so a new worktree asks again). The
  reviewer starts with Codex's hooks off (`-c features.hooks=false`): it only reads, so it needs none. Its turn-end
  report is Codex's `notify`, not a hook, and still runs. The working agent keeps your hooks.
- **Its sign-in page**: a signed-out Codex comes up at "Sign in with ChatGPT". Before the reviewer starts, the board
  asks its program whether it is signed in here (`codex login status`, `claude auth status`: the program's own command,
  as `herdr-projects doctor` does). Signed out, it is not started: the next one on `reviewer.fallback` reviews
  (`claude took over the review from codex: logged out`, [fallback](fallback.md#the-reviewer)), or the task fails as
  **Needs a login**, with what to run: `codex is not signed in here (codex login status says so): run codex login in a
  terminal here, then retry the review`. "Not logged in" counts only where the provider it is set to needs that
  sign-in: Codex on a `model_provider` of yours with `requires_openai_auth = false` says "Not logged in" too, yet shows
  no sign-in page and works, so its app-server is asked (`account/read`, `requiresOpenaiAuth`); where that gives no
  answer, a provider of your own needs none (Codex's `model_provider`, Claude Code's `ANTHROPIC_BASE_URL` or a cloud,
  as for [model names](models.md)). An answer it can start on is kept a minute (`signins.json` in the data folder); a
  signed-out one is asked again every time, so signing in counts at the very next try. A program that cannot say, or
  does not answer in 5 seconds, is started, and a login error in its turn is handled as before.

## How the board knows a turn ended

The plugin starts every agent itself, and passes at launch:

- **a turn-end hook** on the command line: Claude Code `--settings <a file in the task's own folder>`, Codex
  `-c notify=[…]`, pi `-e <a one-file extension>`;
- **a session id** of its own choosing, where the program takes one;
- **the task's rules** as a standing system prompt: a file, or for Codex inline when short
  ([long rules and long messages](could-not-start.md#long-rules-and-long-messages)).

Nothing is written to your own agent settings, and your own hooks keep running, except in a reviewer on Codex
([above](#the-reviewers-own-start-up-screens)). Claude Code's launch settings also turn
its idle compaction off (`"idleCompaction": false`): it would shrink the session of a finished task left waiting about
an hour, which Herdr counts as a turn. A compaction in the saved conversation is never read as a new prompt either.

### The guard on an agent's shell commands

A Claude agent's launch settings (a task's agent and reviewer, and the coordinator, which gets a settings file with only
this) ask `herdr-projects guard` before each Bash command (Claude Code's `PreToolUse` hook). It refuses what would take
down every agent at once, this one too: `herdr server stop`, `herdr session stop` or `delete`, `herdr update`,
`herdr-projects update`, `pkill` or `killall` of herdr, Claude Code or Codex, and `launchctl` or `systemctl` stopping
herdr. The agent reads why, and is told to ask you to run it yourself. Words are read as the shell reads them: through
`;`, `&&`, pipes, `$(…)`, `sh -c` and `eval`, past variables set before the command and `sudo`, `env` or `timeout` in
front of it, while a command that only names one (`grep "herdr server stop"`, a commit message) runs. It is a guard
against a mistake, not a sandbox: an agent that means to can still find a way round it. Codex agents have no guard: a
hook Codex has not seen stops it at its "Hooks need review" screen, and the board does not answer that screen for you.
(Upstream Shepherdr #1302, where a task's agent stopped the live server and every agent with it.)

At each turn's end, the hook runs `herdr-projects turn-ended` (silent, at most two seconds, protected by a per-launch
secret). The finish line then reads the end of that agent's saved conversation: its last message, an API or login error,
its token use. That file is looked for only where the program keeps it, never by reading through a long history: pi's
in the folder it keeps for the agent's working folder; Codex's in the folder of the day its conversation began, which
the conversation's id tells (Codex's ids carry the moment they were made), then the day after and the day before.

**An agent that stopped to wait for you** (a question, a permission, a sign-in) has not finished, however often it asks:
none of the finish line runs. How an agent says so, and what the board does:
[an agent that waits for you is not finished](waiting-for-you.md).

### Without a hook

A crash, a program older than its adapter's minimum version, another kind of agent, Codex when you have your own `notify`
set, or a hook that failed three turns in a row: then Herdr's status is only a guess from the screen, so "idle" alone
never finishes a task. The turn counts as ended when:

- the saved conversation ends in a finished message or an error; or
- a closing note was written to the task's own folder (`closing-note.md`,
  [where it is](home-folder.md#nothing-of-the-boards-goes-into-the-folder-an-agent-works-in)). The rules still ask for
  one, as the fallback.

Otherwise the task is held as "Stopped without a summary": `Ctrl+R` tells the agent to continue, `Ctrl+L` takes the work
as it is. Its message is the agent's last words on its screen: what stands above the program's input box, however many
lines are typed into it, never the status line or mode line drawn under it. Claude Code's own lines over the box are
left out too: the one after each turn (`✻ Worked for 8m 46s · done 8:30 PM`) and its notice pushed to the right
(`new task? /clear to save 599.8k tokens`, `✔ Update installed · Restart to update`): only a row that is nothing but
those notices, where Claude Code puts them, so that a line of the agent's own there is kept, even one that holds their
words; a notice worded otherwise stays in. With no words of the agent's there, it says only "Stopped without a
summary".

A task whose finish the board missed (its agent at rest, the row still "Finishing") is finished with `Ctrl+L` or
`herdr-projects finish <id>`. What the agent said last is the summary.

## The finish line

When the agent's turn ends, the board:

1. **Commits** anything left over, **brings the branch up to date with main** in the task's own worktree
   ([below](#staying-current-with-main)), and **runs the repo's `check`**. A failure goes straight back to the agent,
   three tries.
   - Another Git process holding the worktree's index (`index.lock`: a repo gate's `git status`, an editor) is waited
     out: a few tries over about four seconds, and nothing left to commit by then is no failure. A lock that stays
     fails the commit, naming the lock file.
   - A new round starts clean: the failure of the round before (a failed commit, a reviewer out of credits) is cleared
     as soon as the check starts, so the row and the details never show it while the work is checked and reviewed.
   - A commit the board writes says the task's title and nothing else: the leftovers, and the merge or landing commit
     ([approving and merging](#approving-and-merging)). What a passing check wrote into files in git is committed as
     `Written by the check`. The repo's history is for its own people, so no commit names the board, the task or its
     id (`HSW-134`).
2. **Pushes the branch and opens a draft pull request**, when there is an `origin` remote and `gh`.
   - Its title is the task's title, and its body the agent's closing note (the title, when it wrote none) with the
     `Closes #N` lines of `merge.closes` ([below](#closing-github-issues)). Nothing in it names the board or the task:
     the repo's reviewers read it. The agent's rules say so where they ask for its closing note, when the board opens
     a pull request for the work: write it as a pull request's description, for the repo's reviewers, and never
     mention the work board, the task, its id, its rules, the board's folders or its review.
   - The pull request is on origin's repo, and every `gh` call names its repo: the task's pull request by its link,
     everything else with origin's (`--repo`, or in the API's path). In a fork's checkout, with an `upstream` remote,
     gh's own default is upstream: a bare `gh pr view 7` there reads upstream's pull request 7. Origin's repo is read
     from the URL git uses (`insteadOf` applied), else from the one written, with an ssh alias read as ssh reads it
     (`ssh -G`). With an origin that names no repo on a host (a folder), or none, gh is not asked about a repo while the
     checkout has another remote it would take instead: that call fails, saying so. With origin the only remote, gh has
     no other to take.
   - A pull request the agent already opened for the task's branch is taken on instead, and goes through the review and
     the merge as usual.
   - The push may run for `merge.pushTimeout` (2 minutes unless set), the repo's pre-push hook included. A repo whose
     hook runs its tests needs more: `herdr-projects set merge.pushTimeout 10m --repo <name>`, or `none`. A push that
     runs out of time is stopped and the finish fails, saying so (`git push did not end within 2m
     (merge.pushTimeout)`); finish again once it is raised.
   - The board pushes the exact commit it read (`git push origin <commit>:refs/heads/<branch>`) and keeps that commit
     as the one it pushed. What origin holds on the branch is pushed over only where it is exactly the commit the board
     pushed there last (its agent may have rebased or amended it since), leased on that commit
     (`--force-with-lease=refs/heads/<branch>:<commit>`, no branch at all the first time); or, not forced, where the
     new commit holds it. Anything else (a suggestion accepted on GitHub, a commit from another machine, one the agent
     pushed by hand and rewrote since) is never lost: nothing is pushed, and the finish fails with `The branch at origin
     has commits this task does not have`, telling the agent to bring them in (`git pull origin <branch>`). It is asked
     of origin itself (where the push goes) right before the push, so a fetch that moved `origin/<branch>`, before or
     right after the push, changes nothing; a commit pulled into the branch and dropped again is not the task's either;
     and a push that lands in between is refused by git. The push sets the branch's upstream when it has none.
   - A branch origin already has at its head is not pushed again, so the repo's pre-push hook does not run for nothing
     (git runs it even when there is nothing to push): a later round that ends on the same commit, or work the agent
     pushed itself.
   - A repo that names its tools for mise (`.tool-versions`, `mise.toml`, `.mise.toml`, `.config/mise.toml`, …) is
     pushed with them: the board runs `mise env --json` in the worktree and gives `git push` what it says, as the repo's
     agents run `mise exec -- git push`. A pre-push hook in Ruby (overcommit) then runs with the repo's own Ruby, not
     with the first `ruby` on the board's PATH: the keeper's PATH comes from a login shell in your home folder, where
     that is often macOS's own, without the hook's gems (`the overcommit gem is not installed`). With no such file,
     no mise, or a mise that cannot say (an untrusted `mise.toml`), the push runs as before.
   - A branch that brings main nothing gets no pull request: no change was needed, or the work is on main already (the
     agent merged its own pull request, or pushed to main itself). The task is done, and its row says why: "No change
     needed", "Already on main" or "Already merged in #133". Nothing is pushed then, so a repo the task archived on
     GitHub is never pushed to. Work that is not on main is never done, and with the repo archived the task stops,
     saying so.
3. **Has a second agent review it**, adversarially, in a tab of its own in the same Herdr space
   ([a task's tabs](tabs.md)). It says what it found, with evidence. Whatever it changed is put back.
   - When the repo has a `check`, the reviewer is told the command and that it passed on this commit, and to run tests
     only through it.
   - The reviewer reads the task's title and description (its first 3000 characters), and after them what you or a
     coordinator told the agent since, with `herdr-projects tell` or in the board's chat: under "Later instructions",
     newest last, each with who said it and when, and where they differ from the description, they win. A task told to
     keep only part A of a change is reviewed for part A. At most the last 10 and 3000 characters in all are read, the
     newest kept. The board's own messages (the review sent back, a retry, carry on) are not among them, nor what was
     told before the description last changed (`herdr-projects describe`): the new description already says what
     holds. A task nobody told anything since has no such section.
   - A reviewer that ends its turn with no verdict is started once more by itself, as the same review. If it again gives
     none, the review fails, with its last message.
   - Only the reviewer's own turn ending counts. A helper it hands part of the review to (Codex's sub-agents, Claude
     Code's background agents) finishing is not the review ending, and while a helper is still at work the review is
     still going. (The same holds for a working agent and its task.) A helper is back when its answer is in the
     conversation (a message of its own, or a queued one taken into a turn still going), or its own saved conversation
     ends in its finished reply.
   - A command Claude Code runs in the background (a Bash with `run_in_background`, or one moved there when its
     timeout ran out) counts the same way: a turn that ends while one runs is not the end. It has ended when its
     notification is in the conversation (completed, failed or killed) or the agent stopped it (TaskStop). Its end
     starts the agent again, and that turn's end is the one that counts. So the check, the review and the "ready"
     alert start once, after the command, not while it runs. Meanwhile the row says `Finishing`. A command that never
     ends (a server left running) holds it there: the agents are told to stop theirs before they finish, and `Ctrl+L`
     takes the work as it is.
   - A Monitor (Claude Code's watch on a command, whose output lines come back to the agent as events) counts the same
     way, from its start until its command ends, it expires, the agent stops it, or its own timeout passes. Its events
     end nothing. Claude Code does not always write an expiry, so when the timeout passes the board looks at the
     turn again by itself. A persistent Monitor has no timeout: it holds the task until it is stopped.
   - A reviewer whose turn its provider cut off is retried by the board ([a turn cut off by the provider](provider-errors.md)).
   - It starts with your own hooks off, and is not started at all when its program says it is signed out here
     ([the reviewer's own start-up screens](#the-reviewers-own-start-up-screens)).
   - A Claude reviewer starts without your own MCP servers (`--strict-mcp-config`): it only reads, and their tool
     lists could fill its context before it read a file. The working agent keeps them.
   - The board decides from the findings ([the gate](gate.md)). A review that fails goes straight back to the agent.
   - The row says the result and a tally (`Pass · 2 minor`). Its `R#2` tag says which review it was and, by its colour,
     how it went. The task panel has its summary, and every earlier review of the task.
4. **Waits for your approval** (`Ctrl+L`).

## Approving and merging

Your yes makes one last sync with main. If that changed anything, it checks (and reviews, by the same rules) again. Then
it merges:

- **through the pull request**, only at the commit that was reviewed. A commit pushed to the pull request meanwhile
  withdraws the approval. On a repo with a merge queue, the task waits until GitHub says the pull request is merged;
- **by a push to the branch it started from by name**, with no pull request (`workspace.from develop`, `merge.pr` off):
  the reviewed commit, built by `merge.method`, never forced and never through your checkout;
- **or locally**, squashed by default: the commit is built from the reviewed one beside your checkout, as for a push
  to a named branch, and your checkout is fast-forwarded to it.

A conflict found here goes back to the agent the same way, and the merge you approved is retried after its repair.

**Your own work in your checkout stays yours.** Git alone judges what a local merge would touch. A stray, changed,
staged or ignored file the work does not touch is left as it is and kept out of the merge commit (staged stays
staged), so it no longer blocks the merge. A file the merge would overwrite stops it, named on the task (`Merge would
overwrite your copy of local.env`): changed, untracked or ignored there, your copy is kept, nothing is merged, nothing
in your checkout changes (under `merge.syncRemote` it is not brought up to origin either) and nothing is stashed for
you. Commit, stash, move or remove it, then approve again. A checkout that moved on since the work was brought up to
date with it is caught up with and checked again first, under the same approval. The merge commit is made by git
directly, not by `git commit` in your checkout, so your checkout's commit hooks do not run on it (its `post-merge` hook
does). A repo that signs its commits (`commit.gpgSign`) gets it signed, here or pushed to a named branch; a signer that
fails makes no commit and merges nothing. Merging without your yes: [merging by itself](gate.md#merging-by-itself).

### Closing GitHub issues

A task added for GitHub issues says which ones its work closes: `herdr-projects add "Fix the login" --merge.closes 2203,2204`
(or later, `set merge.closes 2203 --task <id>`). Only issues of the task's own repo, by number, and only on the task
itself: never for you or a repo. `show <id>` lists it with the rest.

- **Through a pull request**, its body gets a `Closes #2203` line for each, so GitHub closes them when it merges into
  the default branch. A pull request the agent opened itself gets the lines it lacks added (`gh pr edit`); so does one
  opened before the setting was said, right before it merges. Changed or cleared since, the board takes its own lines of
  the issues no longer named off again before it merges; while it cannot, nothing merges (the task says why).
- **With no pull request** (a local merge, or a push to a named branch), and through one that merges into another branch than the default, the
  board closes each with `gh issue close` once the merge has landed, with a comment naming the task and the merge commit.
  So it does for work the agent put on main itself (`Already merged in #133`); work that needed no change closes none.

Nothing is closed on a merge that failed. A close that fails never fails the merge, and an issue closed already is
fine: the task's line says what was closed (`Merged into main. Closed #2203, #2204.`), or which could not be and why.

### GitHub's checks must pass first

With `merge.checks: github`, a pull request merges only once its checks on GitHub pass, by itself or on your yes, in
every repo the board merges in. `merge.checks: none` does not look at GitHub's checks.

| GitHub's checks are | The board |
|---|---|
| still running | waits. The row says how far: `Waiting for GitHub checks · 2 of 3 passed`, with the board's own `◇` (nobody works on it meanwhile). It merges by itself once they pass |
| failed | merges nothing. The failure goes back to the agent like a failed check of the board's own, with the failing check's name and the end of its log, within `review.rounds` (a merge you approved goes on once GitHub's checks pass on the repair). After that it waits for you, and `approve <id>` refuses and says why, as for a failed review, until `approve <id> --anyway` |
| not reporting, still running after `check.timeout` | waits for you, with that reason |
| passed, or there are none | merges |

A failure is of one commit: once a repair is pushed, the old commit's failed checks block nothing (also when main is
merged in before it merges). Only the checks of the commit that would merge count.

Each check is judged by its newest run, here and in the pull requests' watch, which wakes the agent when checks fail:

- A job re-run in its workflow run counts by its latest attempt.
- A workflow run more than once on the same commit counts by its newest run: the same job of that run decides, whatever
  an older run said (cancelled, failed or still going). This happens with a workflow that has `concurrency` with
  `cancel-in-progress` and starts again on the same commit, for example when a label is added or the pull request is
  edited: the older run ends up cancelled. It also happens with a workflow that runs for both the push and the pull
  request: the newer run decides.
- Newest means the job GitHub made last. GitHub numbers jobs as it makes them, re-runs included, so the number decides,
  not the times:
  - a job cancelled before it began is older than the job that replaced it, however late its cancel ended;
  - a job not begun yet in a newer run is the newest, and is waited for;
  - an older run's job run again after a newer run's job is the newest.

  With a fine-grained token, a workflow run read as a whole goes by when its latest attempt began, then by its number.
- A newest run that failed or was cancelled still fails, and so does a cancelled check with no newer run of its own.
  Two jobs of the same name in one run are two checks.
- Another CI's check counts as run again only when it has the very same link: two CIs that each call a check `build`
  are two checks.

Each check is counted once, a workflow for its jobs until GitHub lists them. `details` names what it waits for
(`checksWaitingFor`).

**The board decides from what the repo expects**, not only from what GitHub lists so far:

- Each GitHub workflow of the branch that runs for this pull request must have its run on the commit, and that run must
  be through and passed: every job of it, every member of a matrix, also one GitHub has not listed yet (counted as one
  check still to pass). The workflows are `.github/workflows`, their triggers read as GitHub reads them: `push` and
  `pull_request`, their `branches` against the branch, `paths` against the files the pull request changes, `types`.
- A workflow that cannot run for it (only for other paths, only into another branch, only on tags) is not waited for.
- Each check the target branch requires (its protection or rulesets) must be listed and pass. A check listed on the
  commit before and gone from the list now has not passed.
- With nothing listed at all, the task says `Waiting for GitHub checks to start` where an outside CI reports in the repo
  (on the newest commit of the target branch, or on its other pull requests). A question GitHub cannot answer counts as
  yes.
- All of these wait at most `check.timeout`, then for you, with the reason. A repo with no checks at all merges with none
  listed.

### A fine-grained GitHub token is enough

Such a token cannot have the Checks permission (GitHub offers it to GitHub Apps only), so GitHub refuses it the list of a
pull request's checks. The board then reads them from what the token can read:

- **Actions**: the runs on the commit, each of their jobs and matrix members, and the log of a failed one;
- **Commit statuses**: an outside CI, Vercel.

Give the token read access to those two. Nothing asks for Checks, and a refused list is not a login problem. The same
rules hold: running waits, a failure goes back with its log, a workflow not started is waited for, all within
`check.timeout`.

- What such a token cannot read at all is the check runs of another app that posts no commit status. The task merges
  once everything it can read has passed, and says what it could not read
  (`Merged: … Not read: check runs of apps other than GitHub Actions …`).
- A check the branch requires that no job or status of the commit answers is waited for while anything readable still
  runs, then named there too. GitHub itself still refuses a merge that a required check blocks.
- A token that may not read Actions or Commit statuses either leaves the task waiting for you with
  `Could not read GitHub's checks`, naming the two permissions to give it.
- A check is named once, whichever way it was read (a workflow `Check` and its job `check`; its runs for the push and for
  the pull request). What was remembered for an earlier commit, or read the other way, is not looked for again.

### When gh cannot read GitHub at all

(Not logged in, no network.) A merge waiting for its checks says so on its row
(`Waiting for GitHub checks · could not read them (…)`), and goes on by itself once gh reads again. Past `check.timeout`
it waits for you with `Could not read GitHub's checks`.

Herdr may start the board's keeper (after a reboot) without your login shell's environment. So the board takes your PATH
and gh's login variables (`GH_TOKEN`, `GH_HOST`, `GH_ENTERPRISE_TOKEN`, …) from a login shell, never writing a token
down. It takes the SSH agent (`SSH_AUTH_SOCK`, `SSH_AGENT_PID`) the same way, so that its `git fetch` and `git push` over
SSH work: only when the keeper has no agent of its own and the login shell's socket is there.

## Staying current with main

Keeping branches up to date is the board's job, not the agent's: nothing in an agent's rules asks for it. Tasks run in
parallel and touch the same files, so the board itself fetches main and merges it into each task's branch, in that task's
own worktree:

- **before review**: when an agent finishes, before the check and the review, so the reviewer sees the work as it will
  really land;
- **whenever main moves** (another task merged, a merge on GitHub, your own push; the remote is asked every two minutes):
  every task waiting for your approval is updated, and a task under review the moment its review ends;
- **after you approve**, once more, as the last safety net. It should rarely find anything.

**Fewer merges while it waits: `merge.sync approve`.** In a busy repo, merging main on every move gives a waiting
pull request a merge commit, a CI run and a round of bot reviews each time, and only the last merge before landing
matters. With `herdr-projects set merge.sync approve` (for a task, a repo or all), main is merged in before review and
after your yes only. While the task waits, the board makes a test merge in memory (`git merge-tree`), which changes
nothing in its worktree, branch or pull request: a conflict is handled as a real one (below), so you know before you
approve; a clean one changes nothing. After your yes, main is merged, checked again and the work lands, as always.
`always` (built in) is the behaviour described above.

**A clean update is silent.** If it changed the commit, the check runs again on the result. The review is not repeated
when taking main in is all that happened to work that already passed ([below](#a-review-that-passed-is-not-repeated-for-a-merge-of-main)),
or when the update touched none of the files the task itself changed. The verdict you have stands, and the task does not
ask for your eyes again.

**A real conflict is rolled back at once** (your branch and the task's are as they were) and goes straight to the task's
agent as a plain message: the conflicting files, the target commit, and that it should resolve them in its own worktree
and finish again.

- Until it has, the task is not waiting for approval: its row says "resolving a conflict with main".
- After `review.rounds` repairs in a row that still conflict, you are asked, with the details kept. `review.rounds 0` on a
  task keeps its conflicts for you to send with `Ctrl+R`.
- Every conflict leaves one line in `data/conflicts.jsonl` in [the home folder](home-folder.md) once it is repaired: the
  task, the files, the minutes from found to up to date again, how often the agent was sent back, and whether a new
  review followed (`crates/flow/src/sync/conflict_log.rs`).

**Only a task at rest is ever updated**: its worktree clean, on exactly the commit that was reviewed.

- A fetch that fails is never taken for a sync, and never fails finished work: the turn is checked and reviewed, then
  held as "behind main" until a fetch works ([troubleshooting](troubleshooting.md#behind-main-main-could-not-be-fetched)).
  A finished turn whose worktree has left the task's own branch is saved as "Task is on the wrong branch".
- A waiting task whose main cannot be fetched, or that was not at rest when main moved, is held as "behind main": its row
  says so, `Ctrl+L` is refused with the reason, and the board tries again every minute until the branch really is up to
  date.

**"Main" is where the task will land**: the remote's main when it lands through a pull request, or the branch it was
started from by name (`workspace.from develop`), with or without one. Otherwise (no remote, or `pr` off and no branch
named), the branch your checkout was on when the task first finished, as your checkout has it (or as origin has it,
with `merge.syncRemote` on: [below](#main-from-the-remote-mergesyncremote)). For those, checking out another branch
merges nothing into waiting tasks, and they are held as "behind main" until your checkout is back on it.

### Main from the remote: `merge.syncRemote`

A task that lands in your checkout keeps up with your checkout's own commit. When the checkout is behind origin (not
pulled for a while), the task looks up to date with that old commit, `syncedTo` is saved as it, and nothing new from
origin is merged in. `herdr-projects set merge.syncRemote true --repo <name>` (or `--task <id>`, or for every repo)
makes such a task keep up with the same branch as origin has it:

- each sync fetches `origin/<branch>`, the branch your checkout is on, and merges it into the task's branch in the
  task's own worktree when it moved: before the review, while the task waits (origin is asked every two minutes; under
  `merge.sync approve` a test merge only) and after your yes. `syncedTo` is origin's commit. Your checkout is not
  touched by a sync.
- after your yes, your checkout is brought up to the commit of origin the task holds (as `git pull --ff-only` would)
  together with the work, in one fast-forward, so the landed commit adds the task's work alone. Your own files
  neither touches stay as they are; one that origin's commits or the work would overwrite stops it by name, with your
  checkout where it was, as for any merge here. A checkout with commits origin does not have is refused and nothing is
  merged: push them or move them to another branch, or turn the setting off for that task to land in your checkout as
  it is.
- origin that cannot be fetched is not a sync, and your checkout is not used instead: the finished turn is checked,
  then held as "behind main" with what git said, never approvable, until a fetch works. Nothing is merged and
  `syncedTo` stays as it was.

What it costs:

- **On**: an open task branch gets a merge commit from origin's branch before its review whenever origin moved, and
  again while it waits (each checked again; under `merge.sync approve`, only after your yes). An agent that pushes its
  branch itself carries those merge commits to its own pull request. Your checkout's branch moves to origin's commit
  when a task lands in it.
- **Off** (built in): exactly as before. Your checkout's commit is main, and a checkout that is behind keeps its tasks
  behind too: `git pull` in it brings them along at their next sync.

It changes nothing for a task that lands through origin anyway (a pull request, or a branch named at its start: those
always keep up with origin), in a repo with no origin, or while your checkout is on no branch. Your checkout's branch
must be at origin: one that is not is a fetch that fails, and holds its tasks as above. Read at each sync.

### A review that passed is not repeated for a merge of main

When the last review passed and the only change since the commit it looked at is main being merged in, the board runs
the repo's `check` on the result instead of a new review.

- **Tests pass**: the task goes on to approval or the merge, as a pass.
- **Tests fail**: the failure goes back to the agent, as a failed check always does, and its fix is reviewed.

The rule for "only the merge of main" is fixed, and checked in git from the commit the reviewer looked at to the branch
as it stands:

1. every commit since is a merge commit with two parents: the branch as it was, and a commit of main. An ordinary commit
   on top, a rebase, or another branch merged in is new work;
2. each of those merges is exactly what git makes of its two parents by itself. Only the files git could not merge (the
   conflicts) may differ, because resolving them is what the merge needed. Any other file touched in the merge commit is
   new work.

So a conflict the agent resolved in its merge commit, touching only the conflicting files, keeps the review. The agent is
told this with the conflict. Anything else is reviewed as before, and so is everything the board cannot read for sure: a
last review that failed or gave no verdict, work outside a worktree.

A repo with no `check` has no tests to prove a merge into the task's own files. There, a review stands only when a clean
update touched none of the files the task changed (the narrower rule above), and the task says `no check is set` instead
of `tests pass`.

The task says plainly what happened: its message reads `Re-merged with main, tests pass, review 2 still stands`; that
review's box carries the same line (with when, and how often); the row keeps showing the review that passed
(`Pass · 2nd review`); and `details` lists each time under that review as `kept`. This is fixed behaviour, not a setting.

## Stepping in

Typing in the agent's own terminal, or replying from the board, starts all of this over: an approval is withdrawn, a
pending auto-merge is cancelled (a cancellation that fails is saved as a visible failure), and the old review is marked
stale. A chat with reviewed work is the exception: what it starts over only counts once the code changed.

### Chatting with a finished task re-reviews only what changed

When you talk to the agent of a task that is under review, waits for your yes, or is done (your own words: from the
board, `tell`, or typed in its own pane; the keys that send a review or a failure back are not a chat), the board keeps
what the last review covered: the commit it looked at, with nothing uncommitted on top. When the agent's turn ends, it
compares:

- **No code changed** (a question answered, something explained, nothing committed or edited): the task goes back to the
  stage it was in, with the same review, and no check, review or merge starts. Its row says so after the review's result
  (`Pass · 1 minor · Chatting · no changes, review kept`), and the task panel lists it under that review
  (`a chat changed no code, review 2 still stands`, with when and how often).
- **A review was under way** when you wrote: it goes on (the box says `Send message to Agent: the review goes on unless the code changes`). What the reviewer changed is not put back while the agent may be at work in the same folder. If
  the agent's turn changed nothing, the review's result stands as it ends. If it changed the code, the review is stopped
  (or, if already through, its result no longer covers the work), and the change waits as below.
- **The code changed**: nothing is reviewed after each message. The row says `Changes made · review starts when you're done`, and the board waits until you are:
  - you left the chat (selected another task on the board, or, for a chat in its own pane, Herdr shows another space
    than the agent's); or
  - `review.afterChat` (60 seconds) passed with no new message from you and the agent at rest.

  Then one review runs on the final state, through the whole finish line (commit, main brought in, check, push, review).
  Another message before then restarts the quiet time. A turn that puts the code back as it was reviewed puts the task
  back too.

Everything else stays as it was. What you ask for in a chat is still reviewed before any merge. A task that merges by
itself never merges while a chat is open or with unreviewed changes. An approval you gave is withdrawn when the code
changes. A merge waiting for GitHub's checks is called off by any chat: its change waits for you to be done, like any
chat's, and the task waits for your new yes after the review.

## When a task is done

Merged here or on GitHub, finished with nothing to merge, or called done by you: its space leaves Herdr's sidebar by
itself, and its worktree and branch are removed. `workspace.cleanup false` keeps everything.

**Work is never lost for it:**

- A checkout with unsaved files, or with work that was never merged, stays on disk with its branch. The task says where,
  and a reply continues there.
- A checkout with a submodule checked out in it (a set-up step that runs `git submodule update --init`) is removed
  like any other. Git removes one only when forced, and then looks at nothing: the submodule's own repo goes with the
  worktree. So it stays when it or any of its submodules, nested ones too, holds a change (also one a repo's
  `ignore = all` leaves out of `git status`), or a submodule holds a commit that no remote branch of it has. That is
  looked at again right before the worktree goes, after what still ran from it was ended (it may save a file as it ends).
- A space you are using again is not closed: a turn in the agent's own terminal, a command running in any of its panes
  (including one a finished agent left running in the background).
- Nor is the space of work with nothing to merge (a research task's report) whose review ended while you were talking to
  its agent: you wrote to it after its review began, so the task is done and left as it is, its space and worktree open
  for you to go on. Archive it when you are through.
- What an agent program keeps running as part of itself is no such command: its MCP servers, or its own program under
  an npm wrapper (`codex` installed with npm). They are in the agent's own process group, and an MCP server's input and
  output are wired to the agent itself (a pipe or a socket the agent holds the other end of). What such a helper runs
  under it is its own too, whatever its streams: a language server's telemetry in a group of its own, or the MCP server
  that `uv tool run` (`uvx`) starts in the agent's group with its input on `/dev/null`. So a finished agent with MCP or
  language servers is closed like any other, and a stop keeps them. A command whose streams go elsewhere (the terminal, a
  file, `/dev/null`) keeps the space open, in the agent's group or not, and so does one in a group of its own. What
  cannot be told counts as a command.
- Nor is one Herdr could not answer for, or whose Herdr session is not running: then nothing of the task is touched.
- The clean-up is tried again by itself (about every half minute, board open or closed) and happens once the space is
  free. After a turn of the agent, only once that has been quiet for ten minutes. Work that appeared meanwhile is kept.
- An agent Herdr cannot place (status "unknown") counts as at work until its screen has stood still for two minutes, its
  saved conversation ends in a finished turn, and nothing runs under the agent program but its own helpers (above). So
  an agent of unknown status that keeps a command of its own running is never closed by itself: archive or remove its
  task.

A reply to work that was cleaned up starts a new round in a fresh worktree.

Herdr also opens the repo itself as a space when it makes a repo's first worktree. That one is closed with the repo's last
task space, unless it was open before or you use it (a second pane or tab, an agent, a running command, or you are
looking at it).

## With the board closed: the keeper

A small background process, the keeper (`herdr-projects keeper`), does what the open board's tick does: it polls pull
requests, starts queued tasks, runs the Watcher, and keeps Herdr's sidebar current.

- **The sidebar.** An agent's entry there is a small copy of its task's row on the board ([Herdr's sidebar](sidebar.md)):
  the task's number and title; who is on it and where it stands, in the board's own words (one list:
  `crates/core/src/status_words.rs`), with the review round and the pull request; and the row's percent and time to go
  (`8% 16m`). The pane's title names the task the same way, so the web UI's sidebar reads the same. A running review has
  two entries, the agent's and the reviewer's: they are two agents. The sidebar shows only tasks with a live agent pane;
  the others (queued, your own) are on the board only.
- **The agent's last words, tokens and model** while it works come from its saved conversation, looked at every five
  seconds: its last 768 KB. The file is read again only when its size or time changed, and then only the bytes written
  since, also when they go on a line still being written. What was read is kept in memory while the agent works and let
  go a minute after; a file replaced, cut shorter or changed in place is read from its end again, and more than 768 KB
  added at once is read as its last 768 KB (`crates/core/src/agents/read_kept.rs`).
- **Notifications.** It rings no bell (it has no terminal): what needs you is on the board and in Herdr's sidebar. A
  `board.notify` command is run by it too, so that command tells you with the board closed, for as long as Herdr's
  server runs: closing Herdr's window leaves the server, its agents and the keeper running.
- **Its life.** Herdr starts it with its server. Any Herdr event, or opening the board, starts it again if it died. It
  replaces itself when the plugin is updated, and exits when Herdr is gone. It looks after this machine's tasks only.
- An open board does the same. After an update it loads the new version by itself, in place, once nothing is half typed.
- **One pass at a time.** This round of looking after the tasks also runs after every hook and every background job.
  Only one runs per Herdr session at a time: one that comes while another is under way (a slow Herdr) does nothing
  itself, and the one under way goes round once more at its end if it was asked to (a pull request poll is never lost).
  A clean-up still running for a task is not started again.
