# todo — requirements

Version 1, 2026-11-15; v0.8 added 2026-11-20; v1.2 added 2026-11-27; v1.3 added 2026-11-30.
**Complete:** every decision is made (§3) and nothing waits on an answer.
Companion documents: [format.md](format.md) (the exact file format), [research.md](research.md)
(what was studied and why), and the work plan [`../TODO.md`](../TODO.md). Changing a requirement is
itself a task in `TODO.md`.

| Priority | Meaning | Release | `TODO.md` priority |
|---|---|---|---|
| **MUST** | needed for the first usable version | v0.1 | P0 |
| **SHOULD** | part of the complete tool | v0.2 | P1 |
| **COULD** | valuable extras | v0.3 | P2 |
| Idea (§12) | recorded, not planned | — | P3 |

---

## 1. What `todo` is

`todo` is a command-line program, `todo.exe`, that lets several AI agents and people share one
Markdown task list, `TODO.md`, without corrupting it or losing each other's changes. It finds the
file, takes a lock, changes only the lines it has to, and replaces the file in one step. Agents use
it instead of editing `TODO.md` themselves, and get plain text or JSON back.

- This repository stands alone. It doesn't depend on, change, or plan work in any other project.
- One `TODO.md` per repository or folder. Windows is the target platform.
- Entries are kept apart by kind (R-KIND-3): tasks; milestones, which are pieces of work with a goal,
  divided into tasks and nested to any depth (R-MILE-1); questions; and ideas.
- Every task has a level from 1 to 5 (R-LEVEL-1). A planner splits the work until every task is
  level 1; then any number of workers, even the weakest agents, finish those tasks at the same time,
  without touching each other's files (R-SCOPE-1) and without a false done (R-VERIFY-1).

## 2. Who uses it, and the situations it must handle

Agents work in one of two roles. Each role has its own rules text (R-AGENT-1), so no agent carries
rules it doesn't need.

- **Planner**: usually one strong agent session (called the coordinator before v0.8). It plans the
  work as milestones and tasks, gives every task a level, splits tasks (R-SPLIT-1) and writes the
  detail a level-1 task needs (R-DETAIL-1) until `todo plan` is empty (R-LEVEL-2), reads
  `todo waves` (R-WAVE-1) to decide how many workers to start, takes back tasks workers gave up on
  (R-STUCK-1), runs the checks of a finished wave (R-VERIFY-2), and closes milestones.
- **Workers**: any coding agent (Claude Code, Codex, opencode and others), many at once, usually all
  in one checkout, sometimes in linked git worktrees. Short-lived; may crash or be cancelled
  mid-task. A worker takes a level-1 task with its work order (`todo next --claim --brief`,
  R-DETAIL-3), changes only the task's files, commits them, and finishes with `todo done`, or gives
  the task back with `todo stuck`. It decides nothing about the plan.
- **People**: look at the HTML report, read `TODO.md` in an editor or on GitHub, sometimes edit it
  by hand, and answer questions agents raise.

Command output, plain text and JSON alike, is written for agents. The one view meant for people is
the HTML report (`todo report --html`, R-REPORT-1, R-REPORT-2): a read-only page, built only when
someone asks for it, that never changes anything; its buttons change only what it shows
(R-REPORT-6). A person who wants a change asks an agent, or edits
by hand under a lease (R-LOCK-6).

| # | Situation | Requirements |
|---|---|---|
| S1 | An agent starts a session and needs an overview without reading a large file | R-READ-5, R-ARCH-1 |
| S2 | Two agents claim the same task at the same moment: exactly one succeeds | R-CLAIM-2, TEST-5 |
| S3 | Two agents ask for the next task at the same moment: they get different tasks | R-READ-3 |
| S4 | An agent crashes while holding the write lock: the others continue within seconds | R-LOCK-2 |
| S5 | An agent abandons a claim: the task becomes available again | R-CLAIM-4 |
| S6 | A person edits `TODO.md` by hand while agents work | R-LOCK-6, R-IO-2, R-HIST-3 |
| S7 | An agent works in a linked git worktree | R-FIND-5 |
| S8 | The planner adds 30 tasks at once | R-WRITE-13 |
| S9 | Finished tasks pile up | R-ARCH-1 |
| S10 | Antivirus or an editor holds `TODO.md` open while it is being replaced | R-IO-3 |
| S11 | A task needs another task finished first | R-DEP-1 |
| S12 | A question only a person can answer | R-WRITE-11 |
| S13 | An agent passes text with quotes, backticks or `$` through PowerShell | R-WRITE-12 |
| S14 | An agent takes a task and needs to know what larger piece of work it serves, and why | R-MILE-4, R-WRITE-17 |
| S15 | The planner plans a piece of work ("Develop the renderer") as tasks and nested milestones | R-MILE-1, R-MILE-3, R-MILE-6 |
| S16 | A person wants to see the state of the work without reading `TODO.md` | R-REPORT-1 |
| S17 | A person wants one overview of all their projects | R-PROJ-1, R-PROJ-2, R-REPORT-2 |
| S18 | todo is updated: each `TODO.md` and the installed rules, skill and hooks must follow | R-VER-1, R-MIG-1, R-MIG-2 |
| S19 | An older todo meets a `TODO.md` written in a newer format | R-VER-2, R-OUT-11 |
| S20 | A weak agent should take only level-1 tasks | R-WRITE-18, R-LEVEL-1 |
| S21 | The planner needs to see which tasks still have to be rated, split or detailed | R-LEVEL-2 |
| S22 | A weak worker must start from one text, without exploring or guessing | R-DETAIL-1 to R-DETAIL-3 |
| S23 | The planner replaces one hard task with several smaller ones | R-SPLIT-1 |
| S24 | A worker says a task is finished, but its check fails | R-VERIFY-1 |
| S25 | In a compiled project one worker's half-finished edit breaks every other worker's check | R-VERIFY-2 |
| S26 | A worker cannot finish its task | R-STUCK-1 |
| S27 | Ten workers in one checkout must never edit the same file | R-SCOPE-1, R-SCOPE-2 |
| S28 | The planner wants to know how many workers are useful now, and which chain of tasks limits the speed | R-WAVE-1 |
| S29 | The owner and a colleague want to see within a minute what is done, what was cancelled and why, what is still to do and what needs them | R-REPORT-1, R-REPORT-4, R-REPORT-5, R-WRITE-19 |
| S30 | A worker commits, changes a file again (or forgets to add a new one), and its check passes on what was never committed | R-SCOPE-3 |
| S31 | A check has not run yet (wave mode), is switched off or was skipped, and `done ok` is read as a passed check | R-VERIFY-3 |

---

## 3. Decisions

| # | Decision | Why |
|---|---|---|
| D1 | One `TODO.md` per repository. Tasks are `### T-012 · Title` blocks with one `- key: value` line per field, under free-form `##` sections ([format.md](format.md)). | One file stays readable in any editor and on GitHub and can be protected by one lock. The block format gives stable IDs, room for fields and one-line diffs, and has handled hundreds of tasks in practice. One file per task was rejected ([research.md](research.md) §3). |
| D2 | Five statuses: `open`, `claimed`, `blocked`, `done`, `dropped`. | `dropped` keeps "won't do" out of the done count and out of the way. |
| D3 | IDs are a prefix and a number (`T-001`), chosen as the highest so far plus one, under the lock, and never reused. | Short, sortable and easy to say. Random IDs only help when tasks are added on separate branches, which D5 avoids. |
| D4 | A claim records owner and time; it goes stale after 24 hours; claiming again refreshes it. | Agent sessions last hours, so abandoned work frees up the next day without taking active work away. No separate heartbeat command is needed. |
| D5 | Linked git worktrees use the main checkout's `TODO.md` and lock. | Otherwise agents in worktrees work on stale copies and their locks protect nothing. |
| D6 | Each write command takes an operating-system file lock. People editing by hand take a 10-minute lease with `todo lock`. | The operating system frees the lock when a process dies, so crashes never block others. The lease gives people the 10-minute manual lock. |
| D7 | Lock, lease and snapshots live in the git common folder (`.git/todo/…`), or in `.todo/` outside git. | Shared by every worktree, never committed, and no `.gitignore` changes needed. |
| D8 | Finished tasks stay where they are; `todo archive` moves them to `TODO-archive.md` on request. | Context stays visible while work goes on; the file shrinks when someone decides it should. |
| D9 | Every write needs an agent name (`--agent` or `TODO_AGENT`); there's no default. | A shared default name would make claims meaningless. |
| D10 | `--json` on every command, one envelope; exit codes 0–5 with fixed meanings. | Agents parse one stream and branch on the exit code. |
| D11 | Settings are optional: one `todo.toml` next to `TODO.md`, no per-user settings. The one per-user file is the project register (R-PROJ-1), which lists the user's projects and holds no settings. *(Amended by the owner's decision of 2026-11-18.)* | New projects need no setup; projects that want rules can have them. The register is per user because it spans that user's projects in different folders, and it lets todo show all of them without searching the PC. |
| D12 | Windows 10/11 x64 is the target. Linux is built and tested in CI to keep the code portable. No macOS builds. | The tool is wanted as a Windows `.exe`; Linux CI is cheap; nothing is available to test macOS. |
| D13 | Distributed as a single unsigned `todo.exe`, from GitHub Releases or built from source, copied into a folder on `PATH`. No installer. | Needs no administrator rights. |
| D14 | Every agent learns the tool from one rules text (`todo help agents`, `AGENTS.md`). Claude Code hooks and a skill are extras. No MCP server. *(Amended by the owner's decision of 2026-11-19: the rules text is a short common part plus one part per role, `todo help worker` and `todo help planner`; R-AGENT-1.)* | Every agent reads `AGENTS.md`; hooks only exist in Claude Code; an MCP server is another protocol to maintain. |
| D15 | No network access, background process, database or index. git is optional. | Fewer ways to fail; works offline and in any folder. |
| D16 | Rust 1.89 or newer, edition 2024, a short list of approved crates (NFR-9). | `File::try_lock` is in the standard library from Rust 1.89. |
| D17 | MIT licence. | Simple and permissive, like most comparable tools. |
| D18 | UTF-8 only. Each line keeps its own line ending; bytes the tool doesn't change stay identical. | Files edited on Windows mix line endings, and preserving bytes is what makes the tool safe to use on hand-written files. |

---

## 4. The file in brief

The full grammar is in [format.md](format.md). In short:

```markdown
<!-- todo-format: 3 -->
<!-- todo-tool: 0.8.0 -->
# Example project — tasks

## Now

### T-001 · Develop the renderer
- status: open
- owner: —
- priority: P1 · type: milestone · area: renderer
- goal: the test scene renders with lighting at 60 frames per second
- note (2026-11-15, planner): added

### T-002 · Diffuse term in the C shader
- status: claimed
- owner: worker-3
- claimed: 2026-11-15T14:03+01:00
- priority: P1 · difficulty: 1 · type: feature · area: renderer
- milestone: T-001
- why: the renderer has no shading stage yet
- files: src/shader.c, tests/shader_test.c
- read: src/light.h
- steps:
  1. In src/shader.c, add the function diffuse() that returns max(dot(n, l), 0) times the light colour.
  2. Call diffuse() from shade() for every light.
  3. In tests/shader_test.c, add a test: a light straight above a flat surface gives full brightness.
- accept: the test scene shows lit surfaces
- verify: make test
- note (2026-11-15, planner): added
```

(Invented example.) Known fields: `status`, `owner`, `claimed`, `session`, `priority`,
`difficulty`, `type`, `area`, `milestone`, `about`, `goal`, `why`, `summary`, `final`, `depends`, `files`,
`read`, `problem`, `fix`, `steps`, `accept`, `verify`, `attempts`, `verified`, `commit`, `by`, and
dated `note` lines. Any other `- key: value` line is kept and
shown in JSON. Everything outside task blocks — the preamble, prose, tables, code — is never changed
by task commands; only the format and tool lines are kept up to date (R-VER-1, R-MIG-1).

---

## 5. Functional requirements

### 5.1 Finding the file — FIND

- **R-FIND-1 MUST** `--file <path>` uses that file and skips the search.
- **R-FIND-2 MUST** Otherwise the `TODO_FILE` environment variable is used.
- **R-FIND-3 MUST** Otherwise the tool walks up from the current folder and uses the first
  `TODO.md` it finds.
- **R-FIND-4 MUST** The walk stops at the root of the git repository it started in (the first folder
  with a `.git` file or folder), so a repository without a `TODO.md` never picks up one from a
  parent folder. Outside a repository it goes up to the drive root.
- **R-FIND-5 MUST** In a linked git worktree, the search runs in the main checkout instead: the
  current folder's path relative to the worktree root is mapped onto the main checkout and the walk
  continues from there. The tool says on standard error which file it uses. It finds the main
  checkout from the worktree's `.git` file and the `commondir` file it points to, without needing
  git. Setting `worktree = "local"` turns this off. When the main checkout can't be found (a bare
  repository, an unusual layout), the worktree's own file is used, with a warning.
- **R-FIND-6 MUST** When no file is found, the command exits 4 and suggests `todo init`. Only `init`
  ever creates `TODO.md`.
- **R-FIND-7 SHOULD** `todo where` prints the file in use and how it was found, the repository root,
  the state folder, the lock and lease status, the format version, the tool version stamped in the
  file and the running version (R-VER-1), and the number of tasks per status; milestones, questions
  and ideas that are not done or dropped are counted apart from the tasks (R-KIND-3).

### 5.2 Reading and changing the file — EDIT

- **R-EDIT-1 MUST** The file is read as bytes and handled as a list of lines, each keeping its own
  line ending. Commands change the file only by replacing, inserting or removing whole lines; every
  other byte stays the same.
- **R-EDIT-2 MUST** Reading a file and writing it back unchanged gives identical bytes.
- **R-EDIT-3 MUST** Text the tool doesn't use is kept exactly: the preamble, sections without tasks,
  prose and lists inside tasks, unknown fields, tables, code blocks and comments. Headings inside
  code fences and HTML comments are never taken as tasks or sections.
- **R-EDIT-4 MUST** Added lines use the file's usual line ending; a missing final newline stays
  missing; a byte-order mark stays (format.md §2).
- **R-EDIT-5 MUST** Values the tool writes are single lines: line breaks in input become spaces. The
  one exception is `steps` (R-DETAIL-1): each input line becomes one numbered step line.
- **R-EDIT-6 MUST** A command that changes nothing doesn't write the file.
- **R-EDIT-7 MUST** Before writing, the tool checks its own result: every byte outside the changed
  lines equals the original, and the new text parses to the same tasks apart from the intended
  change. If the check fails, nothing is written and the command exits 4.
- **R-EDIT-8 MUST** Writing is refused in the cases listed in format.md §13 (invalid UTF-8, conflict
  markers, an unclosed fence or comment; or, for the task being changed, a duplicate ID, a repeated
  field or an unknown status). Read commands still work and show the same messages as warnings. A
  format version the tool doesn't know is different: from v0.6 on it stops reads as well as writes
  (R-VER-2).
- **R-EDIT-9 MUST** Lenient reading, canonical writing (format.md §15): the alternative heading
  separators and the different ways of writing "nobody" are all understood; the tool writes the
  canonical form only on lines it changes.
- **R-EDIT-10 SHOULD** Every write command accepts `--dry-run`: it prints the diff it would apply
  and changes nothing.

### 5.3 Locking — LOCK

- **R-LOCK-1 MUST** A write command takes the write lock, reads the file, changes it, writes it, and
  releases the lock. It never works from a copy read before the lock was taken.
- **R-LOCK-2 MUST** The write lock is an operating-system lock (Rust's `File::try_lock`) on
  `write.lock` in the state folder. The operating system releases it when the process ends, so a
  crashed command never blocks the others.
- **R-LOCK-3 MUST** A command waits up to 30 seconds for the lock (`lock_wait_seconds`), trying
  again every 40–160 ms at random. It then exits 3 ("busy, try again") and names the holder — agent,
  command, process ID and start time — from the `holder.json` that every holder writes after
  locking.
- **R-LOCK-4 MUST** The lock is held only while reading, changing and writing the file. Slow work,
  such as asking git about a commit or waiting for an editor, happens outside it.
- **R-LOCK-5 MUST** Read commands never take the lock; replacing the file in one step makes that
  safe.
- **R-LOCK-6 MUST** `todo lock --agent X [--minutes N]` gives agent X a lease for editing by hand:
  10 minutes by default (`lease_minutes`), at most 60 (`lease_max_minutes`). While a lease is live,
  other agents' write commands wait as for the write lock and then exit 3, naming the holder and the
  expiry time; the holder's own commands work normally. `todo unlock --agent X` ends the lease; an
  expired lease counts as ended; `unlock --force` ends someone else's lease and says whose it was.
  `todo status` shows the write lock and the lease. Edits made during a lease are recorded as that
  agent's edit (R-HIST-3), without a warning.
- **R-LOCK-7 MUST** The lock and lease belong to the resolved file, so every worktree and every way
  of writing the path (relative, absolute, different letter case on Windows) uses the same lock.
- **R-LOCK-8 COULD** `todo edit --agent X` takes a lease, opens the file in `VISUAL`, `EDITOR` or
  Notepad, waits until the editor closes, runs `check`, records a snapshot and ends the lease.

### 5.4 Writing to disk — IO

- **R-IO-1 MUST** The new content goes into a temporary file in the same folder
  (`TODO.md.<process id>.<random>.tmp`), is flushed to disk, and replaces `TODO.md` by a rename.
- **R-IO-2 MUST** Just before the rename, the tool checks that `TODO.md` still has the size,
  modification time and hash it read. If not, another program changed it despite the lock: the tool
  deletes its temporary file, writes nothing, and exits 3.
- **R-IO-3 MUST** On Windows, the rename is retried for up to 2 seconds while another program
  (antivirus, an editor, the search indexer) holds the file; after that, the temporary file is
  deleted and the command exits 4. No temporary file is ever left behind.
- **R-IO-4 MUST** Invalid UTF-8 is reported with its byte position.
- **R-IO-5 MUST** A read-only `TODO.md` is refused with exit 4 and a clear message.
- **R-IO-6 MUST** Note dates are local dates (`2026-11-15`). The `claimed` time is local time with
  its UTC offset (`2026-11-15T14:03+01:00`), and ages are compared in UTC, so time zones and
  daylight saving don't break stale-claim checks.

### 5.5 Task identity — ID

- **R-ID-1 MUST** IDs are a prefix, a hyphen and a number (`T-001`). Prefix (`id_prefix`, default
  `T`) and padding (`id_width`, default 3) are configurable; numbers may outgrow the padding.
- **R-ID-2 MUST** `add` uses the number after the highest found in `TODO.md`, the archive file and
  the state folder's record of the highest number ever given out, all read under the lock. Numbers
  are never reused, even after a task was archived or deleted by hand on this machine.
- **R-ID-3 MUST** `12`, `t12`, `T-12` and `T-012` all name task 12.
- **R-ID-4 SHOULD** A task argument that isn't an ID is matched, ignoring case, as part of the title
  of tasks that aren't done or dropped. Exactly one task must match; otherwise the command exits 1
  and lists the candidates, or says there are none.

### 5.6 Reading tasks — READ

- **R-READ-1 MUST** `list` prints one line per task — ID, priority, status, owner if any, and title
  shortened to the terminal width unless `--wide` — and then a count. Done and dropped tasks are
  hidden by default. Filters: `--status` (a comma-separated list, or `all`), `--priority`,
  `--section`, `--type`, `--area`, `--owner`, `--where key=value` (any field, unknown fields
  included; repeatable; values compared ignoring case), `--ready` (tasks `next` could hand out),
  `--mine` (claimed by this agent), `--stale` (claims past the timeout), `--archive` (list the
  archive file instead). `--milestone`, `--kind` and `--difficulty` are added by R-MILE-3 and
  R-WRITE-18. From v1.4 `--fields <LIST>` (GitHub issue 3) adds the named fields of every listed
  task to its `--json` row as `values`, an object with one key per name (lower case) whose value
  is the field as written or `null`; any field of the file works, `commit`, `verify` and `files`
  included. Without `--fields` the key is absent, and the text output does not change. One call
  replaces one `show` per task. Read commands never take the write lock.
- **R-READ-2 MUST** `show <task>` (from v1.4, one or more IDs; GitHub issue 3) prints the task exactly as it appears in the file. With `--json` it
  returns every field, the notes, unknown fields, the section, the line numbers, the dependencies
  with their status, and the tasks that depend on it.
  With several IDs the blocks follow one another with a blank line between, and `--json` returns
  `data.tasks`, an array of the objects of the single form, in the order given; one ID keeps the
  single shape. One unknown ID fails the whole call (exit 1, `NOT_FOUND`) and prints nothing.
- **R-READ-3 MUST** `next` returns the task to take: status `open`, or `claimed` with a stale claim;
  every dependency finished (R-DEP-1); of kind task, so never a milestone, question or idea
  (R-KIND-3); highest priority first, then earliest in the file. Milestones add to readiness and
  order (R-MILE-6). Filters: `--section`, `--type`, `--area`, `--where key=value`, `--milestone`
  (R-MILE-6), `--difficulty` and `--max-difficulty` (R-WRITE-18). With an agent name, if
  that agent already has a claimed task, `next` returns it first, marked as already theirs (`--new`
  skips this). `next --claim --agent X` chooses and claims in one locked step, so agents asking at
  the same moment get different tasks. From v0.8: a task without a usable level is never handed out
  (R-LEVEL-1); a task at or below the target level is handed out only when its detail is complete
  (R-DETAIL-2); a task whose files overlap another agent's claimed task is held back (R-SCOPE-1);
  and `--brief` prints the work order after the claim (R-DETAIL-3).
- **R-READ-4 MUST** Every read command supports `--json` (R-OUT-1).
- **R-READ-5 SHOULD** `summary` prints a session-start overview of at most 40 lines: tasks per
  status; open tasks per priority; claimed tasks with owner and age, stale ones marked; blocked
  tasks with the reason of their latest `blocked — <reason>` note (the same reason the HTML report
  shows, R-REPORT-1; `docs/format.md` §9); the next five ready tasks; open questions; and a warning if the
  file was edited outside the tool. From v0.6 it also shows the top-level milestones that are open or blocked, with
  progress (R-MILE-3), milestones ready to close (R-MILE-6), the number of ideas apart from open
  tasks (R-KIND-1), and a line naming `todo migrate --yes` while project files are out of date
  (R-MIG-2), still within 40 lines. From v0.8 it also shows the planner's line (R-LEVEL-2) and the
  number of tasks given back (R-STUCK-1), still within 40 lines. A task given back shows the problem
  of its latest `stuck — <problem>` note as its reason.
- **R-READ-6 COULD** `search <text>` finds text in titles, fields and notes, printing each match
  with its task ID; `--archive` searches the archive file.
- **R-READ-7 COULD** `log <task>` shows the journal entries about one task (R-HIST-4).

### 5.7 Changing tasks — WRITE

Every write command needs an agent name (R-CLAIM-5). It prints one line such as `T-012: claim ok`,
or with `--json` the task as it is after the change.

- **R-WRITE-1 MUST** `add --title T [--section S] [--priority P] [--type X] [--area X]
  [--depends IDs] [--files T] [--problem T] [--fix T] [--accept T] [--field key=value]…` adds a task
  at the end of a section (format.md §10) and prints its ID. The section is found by its exact name,
  ignoring case and a leading number, or else by a unique part of the name. An unknown section is
  refused (exit 1, `UNKNOWN_SECTION`) and an ambiguous one (a name that matches several) is refused
  (exit 1, `AMBIGUOUS_SECTION`), both with the list of sections. Without `--section` the tool uses
  `default_section`, or the only section if there is just one; with several sections and no
  `default_section` it is refused (exit 1, `UNKNOWN_SECTION`) with the list of sections. Fields in
  `required_fields` (default `priority` and `difficulty` from v0.8, R-LEVEL-1) must be given;
  values must be in the configured lists. A title equal to that of a task that isn't done or dropped
  is refused. `add` also takes `--difficulty` (R-WRITE-18), `--why` (R-WRITE-17), the milestone
  options (R-MILE-1) and the detail options `--steps`, `--read` and `--verify` (R-DETAIL-1).
- **R-WRITE-2 MUST** `claim <task>` claims a task (R-CLAIM-1 to R-CLAIM-4).
- **R-WRITE-3 MUST** `release <task>` gives a task back: a claimed task becomes open; a blocked task
  stays blocked. The owner and claim time are removed. Only the owner may release, or another agent
  with `--force`.
- **R-WRITE-4 MUST** `done <task> [--note T] [--commit HASH|HEAD]` marks the task done, makes the
  agent its owner, and adds the note `done — T`. `--commit` goes into the `commit` field; when git is
  available, the commit must exist and `HEAD` is replaced by the current commit's hash (asked before
  the lock is taken). The output repeats the task's `accept` line as a reminder. From v0.8, before
  the lock is taken, `done` checks that the commit stayed inside the task's files (R-SCOPE-2) and
  runs the task's `verify` command (R-VERIFY-1). From v1.2 it also checks that the commit holds the
  task's files as they are on disk (R-SCOPE-3), and its output says what happened to the check
  (R-VERIFY-3). From v1.12 a task may name several commits (R-SCOPE-8), and several tasks may be
  finished with the commit they share (R-SCOPE-9).
- **R-WRITE-5 MUST** `block <task> --note T` marks the task blocked, with the reason as a note.
  `unblock <task> [--note T]` makes it claimed again if it has an owner (refreshing the claim time),
  open otherwise.
  From v1.8 (GitHub issues 11 and 12):
  - `block <task> --note T --release` also gives the claim back in the same write, as `release`
    does (R-WRITE-3): the owner, `claimed` and `session` go, and the note is `blocked — T` as
    before. A task postponed this way holds no files (R-SCOPE-1). Without `--release`, `block` keeps
    the owner and the claim as before, because a worker that blocks its own task may have unfinished
    edits in those files.
  - `unblock <task> --owner <NAME>` makes the task `claimed` by `NAME`, with a fresh claim time, in
    one write: an orchestrator hands a task that `stuck` or a failed check gave back (and so has no
    owner) straight back to the worker that is still running. `NAME` must be a valid agent name
    (`USAGE`, exit 2, otherwise, as for `--agent`).
  - `unblock <task> --open` makes the task `open` and removes the owner, `claimed` and `session`,
    whether or not it had an owner. `--owner` and `--open` together are refused (`USAGE`, exit 2).
  - `session` follows the owner: it is written only when the new owner is the calling agent (with the
    caller's session, R-CLAIM-7); it stays as it was when the owner does not change and is not the
    caller; and it is removed when the owner changes to someone else or goes.
  - The ownership rules do not change: unblocking a task another agent owns needs `--force` and
    leaves the forced note (R-CLAIM-3).
  - The text output says which status the task got and why, on the line after `<ID>: unblock ok`:
    `status: claimed by <owner>`, or `status: open (it had no owner: stuck or a failed check gave it
    back; claim it again, or unblock with --owner <name>)`, or `status: open (--open)`. The JSON
    output is the task, as before.
- **R-WRITE-6 MUST** `drop <task> --note T` marks a task that won't be done as dropped, with the
  reason as a note.
- **R-WRITE-7 MUST** `note <task> <text>` (or `--text T`) adds a dated note. Anyone may add notes,
  to any task in any status.
- **R-WRITE-8 MUST** `set <task>` changes `--title`, `--priority`, `--type`, `--area`, `--depends`,
  `--files`, `--problem`, `--fix` and `--accept`, any other field with `--field key=value`, and
  removes a field with `--unset key`. `status`, `owner` and `claimed` change only through the status
  commands. From v0.8 `set` also takes `--difficulty`, `--steps`, `--read`, `--verify` and
  `--final` (R-DETAIL-1, R-LEVEL-3); `attempts` and `verified` change only through `stuck`, `done`,
  `verify` and `reopen` (R-STUCK-1, R-VERIFY-1, R-VERIFY-2), and `set` refuses them (exit 1,
  `BAD_VALUE`), so no agent can write a passed check by hand. A `--priority` must be one of the
  configured priorities, as `add` requires, and is refused otherwise (`BAD_VALUE`, nothing written).
  From v1.9 `set --add-files <entries> --note <why>` adds to `files` with a note (R-SCOPE-6).
- **R-WRITE-9 MUST** Status changes follow this table. Anything else is refused (exit 1,
  `BAD_TRANSITION`) with the current status and the commands allowed from it.

  | Current | `claim` | `release` | `block` | `unblock` | `done` | `drop` | `reopen` | `stuck` |
  |---|---|---|---|---|---|---|---|---|
  | `open` | → claimed | refused | → blocked | refused | → done | → dropped | refused | refused |
  | `claimed` | owner: refreshes the claim; others: refused unless stale | → open | → blocked | refused | → done | → dropped | refused | → blocked, owner removed |
  | `blocked` | only with `--force` | stays blocked, owner removed | refused | → claimed or open | only with `--force` | → dropped | refused | refused |
  | `done` | refused | refused | refused | refused | refused | refused | → open | refused |
  | `dropped` | refused | refused | refused | refused | refused | refused | → open | refused |

  The `claimed` time is kept while a task is claimed or blocked, and removed when it is released,
  done, dropped, reopened or given back. Ownership rules (R-CLAIM-3) apply on top, and milestones
  have rules of their own (R-MILE-2). From v0.8, `done` on a task with a `verify` command first runs
  it (R-VERIFY-1); a failed check in wave mode moves a done task to blocked, as `stuck` does
  (R-VERIFY-2); and `split` turns a task into a milestone (R-SPLIT-1).
- **R-WRITE-10 SHOULD** `reopen <task> --note T` puts a done or dropped task back to open, and
  removes its `verified` line (R-VERIFY-1).
  `move <task> --section S` moves a task with all its lines to the end of another section.
- **R-WRITE-11 SHOULD** `ask <question>` adds a task of type `question` to the section named by
  `question_section` (default `Questions`, added at the end of the file if missing). `next` never
  hands out questions. `answer <task> <text>` adds the answer as a note and marks the question done.
- **R-WRITE-12 SHOULD** Every text option also accepts `-` (read standard input) or `@path` (read a
  file), so text with quotes, backticks or `$` arrives intact from PowerShell.
- **R-WRITE-13 SHOULD** `add --from <file|->` adds several tasks given as JSON lines in one locked
  step — all or none — and prints their IDs. An entry may name itself with `"ref"`, and other entries
  can depend on it with `"@ref"`.
- **R-WRITE-14 SHOULD** Commands that change a lot at once — `archive`, `restore`, `agents install`,
  `hooks install`, `skill install` — show what they would do and only do it with `--yes`.
- **R-WRITE-15 COULD** `apply <file|->` runs several operations given as JSON lines in one locked
  step: all apply or none do, with one snapshot.
  - A `done` operation's `commit` is resolved as `done --commit` resolves it (R-WRITE-4), before the
    lock is taken, and checked against the task's `files` as `done` checks it (R-SCOPE-2), and from
    v1.2 against the files on disk (R-SCOPE-3). The value written is the same one `done` writes for
    the same commit. From v1.12 `commit` may name several commits, separated by commas (R-SCOPE-8).
- **R-WRITE-16 COULD** `done` (and `apply`'s `done` operation) records the person behind the work
  in a `by` field, so a task shows which contributor finished it, not only which agent.
  - With `--commit`, the name is the author of that commit as git shows it with `.mailmap` applied
    (`git log -1 --format=%aN <commit>`). Without `--commit`, it is `git config user.name` with
    `user.email`, mapped through `.mailmap` (`git check-mailmap`).
  - A `.mailmap` file at the repository root (git's own format, committed and shared) is how a team
    gives every contributor one name, for example their GitHub username, however their computers
    are set up. No email address is ever written to `TODO.md`.
  - When git isn't on `PATH`, the folder isn't in a repository, or no name is set, `by` is left out
    and `done` works as before (NFR-5). An existing `by` line is replaced; `reopen` removes it.
  - `list --by <name>` lists tasks whose `by` equals the name (ignoring case); it implies
    `--status all`.
  - When `.mailmap` exists, `check` warns about every `by` value that isn't a name on the left side
    of `.mailmap` (written before the mapping was added, or a missing entry). The warning doesn't
    change the exit code.
- **R-WRITE-17 COULD** The `why` field says what a task is for, so the agent that takes it knows the
  point of it. `add --why T`, `set --why T` and `"why"` in `add --from` and `apply` write
  `- why: <text>`, which comes before `problem` in the field order (format.md §10); `-` and `@path`
  work (R-WRITE-12). `show --json` and `schema` list it. A `why` field written by hand before v0.6
  was an unknown field and is now read as this field, with nothing to change.
- **R-WRITE-18 COULD** The `difficulty` field says how hard a task is, for choosing who takes it: a
  weak agent takes the easiest tasks and leaves the hard ones to a stronger one. `priority` says how
  urgent a task is, not how hard. From v0.8 the values are the levels of R-LEVEL-1.
  - `add --difficulty D`, `set --difficulty D` and `"difficulty"` in `add --from` and `apply` write
    it into the combined priority line, like `type` and `area` (format.md §8).
  - Allowed values come from `difficulties` in `todo.toml` (default `1`, `2`, `3`, `4`, `5` from
    v0.8, easiest first; `easy`, `medium`, `hard` before); anything else is refused (exit 1,
    `BAD_VALUE`).
  - `list --difficulty <list>` filters. `next --difficulty <list>` hands out only tasks with one of
    those values, and `next --max-difficulty D` only tasks of difficulty D or easier, in the order
    of `difficulties`. A task without a difficulty is never handed out (R-LEVEL-1; before v0.8 it was
    handed out when no difficulty option was given).
  - `tree` and `list` show it; `show --json` and `schema` list it.
  - It doesn't change the order of `next`. What depends on it is said in R-LEVEL-2 (the planner's
    list), R-DETAIL-2 (the detail a task at the target level needs) and R-SCOPE-1; no score is
    computed from it, and todo never changes it by itself.

  ```powershell
  todo next --claim --max-difficulty 1 --brief --agent worker-1
  ```

- **R-WRITE-19 COULD** From v1.0 the `summary` field says in one or two plain sentences what an
  entry is about, written for people: no IDs, no file names. The HTML report shows it when an entry
  is opened (R-REPORT-1) and names entries by it in Last 7 days (R-REPORT-5); titles, `why` and
  `accept` stay written for agents.
  - `add --summary T`, `set --summary T`, `"summary"` in `add --from` and `apply`, and the children
    of `split` (R-SPLIT-1) write `- summary: <text>`, which comes after `why` in the field order
    (format.md §10); `-` and `@path` work (R-WRITE-12); line breaks become spaces. It is allowed on
    every kind of entry: tasks, milestones, questions and ideas. `set --unset summary` removes it.
  - `show` and `show --json` show it; `schema` lists it. `brief` (R-DETAIL-3) does not print it:
    a worker's order needs no text written for people.
  - `check` warns, without changing its exit code, about each task or milestone that is not done
    or dropped and has no summary (R-CHECK-1).
  - It is an ordinary field of format 3: a file without any `summary` line works unchanged, and an
    older todo keeps the line as an unknown field (format.md §8).
  - A test covers each case.

- **R-WRITE-20 COULD** From v1.4 `set <task> --commit <hash|HEAD>` corrects the `commit` of a `done`
  task (GitHub issue 3), for a commit lost when history was rewritten. It is checked like
  `done --commit` (R-WRITE-4, R-SCOPE-2): the commit must exist (`HEAD` and short hashes become the
  full hash), and when the task has `files` and git is there it must change nothing outside them
  unless `--force` is given (`OUT_OF_SCOPE`). A task that is not done is refused (`BAD_VALUE`, exit
  1). `set --field commit=...` stays possible and checks nothing.

- **R-WRITE-22 COULD** From v1.7 `done <task> --from-blocked` closes a blocked task in one step
  (GitHub issue 9). A task blocked on purpose (a live check that can only run after a build) took
  `unblock`, `claim` and `done`; `done` alone refused it without `--force`.
  - The task must be `blocked`; any other status is refused (`BAD_TRANSITION`, exit 1). It becomes
    `done` in one write under one lock, owned by the calling agent, without `claimed`. Another
    agent's ownership still needs `--force`, as for every status change.
  - Two notes are added in this order: `unblocked — closed from blocked: <the reason it was
    blocked>` (`no reason recorded` when no note gives one) and the usual `done — <note>`, so the
    history shows blocked, then done.
  - The check of the task's `verify` line, the commit rules and the scope rules (R-VERIFY-1,
    R-SCOPE-2, R-SCOPE-3) run as for any `done`. Without the flag a blocked task is refused as
    before.
  - A test covers the closing and the two notes in order, the refusal without the flag, and the
    refusal on a task that is not blocked.

- **R-WRITE-21 COULD** From v1.5 `done` reuses the commit a task already has (GitHub issue 4). A task
  that `verify --wave` gave back keeps its `commit`; closing it again needed `--commit` and `--force`
  once more, because the old commit was checked against the task's `files` a second time.
  - A `done` without `--commit` on a task that has a `commit` uses that commit (it must still exist,
    `BAD_VALUE` otherwise). A `--commit` that names the same commit (a short hash or the full one)
    counts as the same.
  - That commit is not checked against the task's `files` (R-SCOPE-2) or the files on disk
    (R-SCOPE-3) again: it was decided when the commit was recorded, and the files may have changed
    since. A different `--commit` is checked as before.
  - A test covers the second `done` of a given-back task without `--commit` and without `--force`.

### 5.8 Claims — CLAIM

- **R-CLAIM-1 MUST** `claim <task>` sets `status: claimed`, the owner, and the claim time.
- **R-CLAIM-2 MUST** A task claimed by another agent is refused (exit 1, `ALREADY_CLAIMED`) with the
  owner and the claim's age. Claiming a task one already holds succeeds and refreshes the claim
  time, which is how long-running work keeps its claim. A task whose files overlap another agent's
  claimed task is refused too (exit 1, `FILES_BUSY`, R-SCOPE-1).
- **R-CLAIM-3 MUST** On a task claimed by another agent, every command except `note` needs
  `--force`; a forced change adds a note saying who forced it (format.md §9).
- **R-CLAIM-4 MUST** A claim older than `claim_ttl_hours` (default 24) is stale. Another agent may
  then claim the task; the takeover adds a note naming the previous owner and the claim's age. A
  claimed task without a valid claim time counts as stale.
- **R-CLAIM-5 MUST** Every write command needs an agent name, from `--agent` or the `TODO_AGENT`
  environment variable; otherwise it exits 2 (`NO_AGENT`). Names follow format.md §11.
- **R-CLAIM-6 SHOULD** `release --stale` releases every stale claim; `release --all --agent X`
  releases all of agent X's claims (another agent needs `--force`).
- **R-CLAIM-7 COULD** Claims carry the agent session. `claim`, `next --claim` and `unblock` (back to
  claimed) write `- session: <id>`, taken from `--session`, else the `TODO_SESSION` environment
  variable, else `CLAUDE_CODE_SESSION_ID` (Claude Code exports this to every command an agent runs;
  it is the same ID Claude Code passes to hooks as `session_id`). Without any of them, no session
  field is written. `release --session <id>` releases every claim of that session, adding the note
  `released — session <id> ended`. `todo hooks install` also adds a Claude Code `SessionEnd` hook
  running a hidden command that reads the hook's JSON from standard input and releases that
  session's claims; `hooks uninstall` removes it. Hook commands must work from PowerShell.

### 5.9 Dependencies — DEP

- **R-DEP-1 MUST** `depends: T-003, T-007` names tasks that must be finished first. A task is ready
  only when each of them is done or dropped. A dependency on an ID that doesn't exist keeps the task
  waiting. Whether a task is waiting is worked out when reading and never written into the file.
  The milestones above a task add their own dependencies (R-MILE-6).
- **R-DEP-2 MUST** `show` lists the task's dependencies with their status, and the tasks waiting on
  it.
- **R-DEP-3 SHOULD** `check` reports dependencies on missing IDs, dependencies on dropped tasks (the
  waiting task may need rethinking), and cycles.
- **R-DEP-4 COULD** `done` and `drop` print the tasks that have just become ready.

### 5.10 Output — OUT

- **R-OUT-1 MUST** With `--json`, every command — read, write, or failed — prints exactly one JSON
  object on standard output:
  `{"schema":"todo.<command>.v1","ok":true,"data":…,"warnings":[…]}` or
  `{"schema":"todo.<command>.v1","ok":false,"error":{"code":"…","message":"…"},"warnings":[…]}`.
  Errors may carry extra details, such as `task`, `owner` or `candidates`.
- **R-OUT-2 MUST** Exit codes: `0` done; `1` refused by a rule (claimed by someone else, not allowed
  in this status, no or ambiguous match, problems found by `check`); `2` wrong usage; `3` busy, try
  again (lock or lease held, or the file changed during the write); `4` file problem (not found,
  unsafe to write, can't be written); `5` reserved for "a check couldn't run".
- **R-OUT-3 MUST** Error codes are stable names: `NO_FILE`, `NO_AGENT`, `USAGE`, `NOT_FOUND`,
  `AMBIGUOUS`, `ALREADY_CLAIMED`, `NOT_OWNER`, `BAD_TRANSITION`, `DUPLICATE_TITLE`,
  `UNKNOWN_SECTION`, `AMBIGUOUS_SECTION`, `MISSING_FIELD`, `BAD_VALUE`, `BUSY`, `LEASE_HELD`,
  `CHANGED_DURING_WRITE`, `UNSAFE_FILE`, `READ_ONLY`, `WRITE_FAILED`, `NO_GIT_HISTORY`,
  `TOOL_TOO_OLD` (R-VER-2), `DUPLICATE_PROJECT` (R-PROJ-1), and from v0.8 `VERIFY_FAILED` (exit 1)
  and `VERIFY_NOT_RUN` (exit 5, R-VERIFY-1), `OUT_OF_SCOPE` (exit 1, R-SCOPE-2) and `FILES_BUSY`
  (exit 1, R-SCOPE-1), and from v1.2 `UNCOMMITTED_CHANGES` (exit 1, R-SCOPE-3). New codes may be added; existing ones never change meaning. Each code always exits with the same code: the table in `docs/json.md`
  gives it, `todo schema` reports it, and a test checks both. `BAD_VALUE` exits 1, as R-WRITE-18 and
  R-MILE-1 say for an invalid value.
- **R-OUT-4 MUST** Problems in the file are reported as `TODO.md:123: message`.
- **R-OUT-5 MUST** Results go to standard output, warnings and errors to standard error (with
  `--json`, see R-OUT-1). Messages are plain English.
- **R-OUT-6 MUST** Non-ASCII text (`·`, `—`, Japanese) shows correctly in Windows PowerShell 5 and 7,
  cmd and Windows Terminal; piped output is UTF-8.
- **R-OUT-7 MUST** When the reader of the output goes away (`todo list | Select-Object -First 3`),
  the command ends quietly with exit 0 instead of crashing.
- **R-OUT-8 MUST** `todo` without arguments prints a short overview; `todo help <command>` explains
  one command with examples; `todo help agents` prints the common agent rules, and
  `todo help worker` and `todo help planner` the rules of each role (R-AGENT-1);
  `todo --version` prints the version.
- **R-OUT-9 COULD** Colour on a terminal only: never when piped, never with `NO_COLOR` set.
- **R-OUT-10 COULD** `todo completions <shell>` prints a tab-completion script for powershell, bash,
  zsh, fish or elvish, generated from the command definitions with `clap_complete`. The README
  explains how to add it to the PowerShell profile
  (`todo completions powershell | Out-String | Invoke-Expression`).
- **R-OUT-11 COULD** `todo help update` (and `help update --json`) tells an agent how to update todo.
  todo itself never connects to the network (NFR-4); the agent runs the commands. It prints:
  - the running version and the full path of the running executable;
  - the repository, https://github.com/reynanTandoyo/todo, and its latest-release page, both taken
    from `repository` in `Cargo.toml`;
  - the steps for Windows, in PowerShell: read the latest version (`gh release view`, or the
    latest-release page); download `todo.exe` and `todo.exe.sha256` from that release; compare the
    SHA-256 (`Get-FileHash`); replace the executable at the path shown, or, when todo isn't
    installed yet, copy it to `%LOCALAPPDATA%\Programs\todo` and add that folder to the user `PATH`
    (REL-2); run `todo --version`; then run `todo migrate --yes` in each project (R-MIG-2);
  - the same steps for Linux, with `todo-linux-x86_64` and `todo-linux-x86_64.sha256`.

  A test checks the printed asset names against the release workflow (REL-6). The `TOOL_TOO_OLD`
  message (R-VER-2), the warning that the tool is behind the file (R-VER-1) and the planner's rules
  (`todo help planner`, R-AGENT-1) all name `todo help update`.

### 5.11 History and recovery — HIST

- **R-HIST-1 MUST** A state folder per task file (layout in §7): inside git,
  `<git common folder>/todo/<path of TODO.md in the repository>/`, shared by all worktrees and never
  committed; outside git, `.todo/` next to `TODO.md`, containing a `.gitignore` with `*`.
- **R-HIST-2 SHOULD** Before each write, the old file is saved as a numbered snapshot, with an index
  line giving number, time, agent, command and hash. The newest 200 are kept (`snapshots_keep`).
  A write refused because `TODO.md` is read-only (R-IO-5) saves no snapshot.
  `history` lists them, `diff <n> [<m>]` shows what changed, and `restore <n> --yes` puts one back
  under the lock; the restore takes its own snapshot first, so it can be undone too.
- **R-HIST-3 SHOULD** After each write, the tool records the file's hash. If the next command finds
  a different hash, the file was edited outside the tool: that version is saved as a snapshot marked
  "outside edit", a warning is shown once, and the command continues.
- **R-HIST-4 COULD** A journal (JSON lines) records every write: time, agent, command, arguments,
  tasks, and the hash before and after.

### 5.12 Checking — CHECK

- **R-CHECK-1 SHOULD** `check` reports, as `file:line: message`: everything that blocks writing
  (format.md §13); duplicate IDs; unknown statuses; repeated fields; a claimed task without owner or
  claim time; an open task with an owner; headings that look like tasks but don't parse; the
  dependency problems of R-DEP-3; stale claims; blocked tasks without a `blocked — <reason>` note
  (the reason R-READ-5 and R-REPORT-1 show; T-142); values outside
  the configured lists; leftover temporary files; an outdated rules block (R-AGENT-3). Exit 0 if
  clean, 1 if anything was found.
  From v0.8: a `stuck — <problem>` note counts as the reason of a blocked task (R-STUCK-1); a
  difficulty outside `difficulties` is not reported on a done or dropped entry, which keeps the
  value it was finished with (format.md §18); `check` also reports a `final` that R-LEVEL-3 doesn't
  allow, and a `files` or `read` entry that is absolute or leaves the folder of `TODO.md`
  (R-SCOPE-1). From v1.12.1 it also reports a `type` or `difficulty` line that holds further fields
  (`- type: milestone · area: ui`, format.md §8), with the `todo set` command that writes them apart
  (GitHub issue 24). These are reported as warnings that don't change the exit code: an unfinished task at
  or below the target level that lacks detail, with what is missing (R-DETAIL-2), and a done task with a
  `verify` command and no `verified` line (R-VERIFY-2). From v1.0 it also warns, without changing
  the exit code, about a task or milestone that is not done or dropped and has no `summary`
  (R-WRITE-19). From v1.4 it also warns, without changing the exit code, about the `verify` line of
  an unfinished task that cannot work (GitHub issue 2), as `file:line: <ID>: verify: <reason>`: `flutter`
  or `dart` in a folder without `pubspec.yaml` (after a `cd <folder> &&` the folder counts); a `cd`
  into a folder that does not exist; a `--manifest-path` that names a missing file; a test file
  (`.py`, `.dart`, `.js`, `.ts`, `.rs`, with or without a `::test` selector) that does not exist.
  A file or folder in the task's `files` is allowed, since the task creates it. The line is only
  read, never run; a line the reader cannot follow is left alone. From v1.7 it also warns when the
  line is not a command a shell can start (GitHub issues 6 and 7): the line is split at `;`, `&&`,
  `||` and `|` outside quotes, and a segment that reads like a sentence (three or more words, none a
  flag, a path, a variable or other shell syntax) and whose first word is no shell builtin or keyword,
  no path, no variable or assignment, no PowerShell cmdlet (`Verb-Noun`) and no program in a folder of
  `PATH` (with `PATHEXT` on Windows) is reported: `<word> is not a command ...` for the first segment,
  `the line chains a command with plain text (...)` for a later one. A program that is not installed
  but has real arguments (`flutter test test/a_test.dart`) is not reported, so `check` does not depend
  on what is installed on this PC. A hand check (R-VERIFY-7) is not reported. `set --verify` prints the same warnings on standard error after it wrote the line; they
  never change an exit code.
  From v1.8 (GitHub issue 13):
  - An interpreter that is given a script which is not there is reported: when the program of a
    segment is `node`, `python`, `python3`, `py`, `ruby`, `perl` or `php`, its first argument that is
    not a flag is the script. Flags are skipped (`-X`, `-W`, `--import` and `--loader` with the value
    after them); a flag that runs code or a module instead of a script
    (`-e`, `-c`, `-m`, `-p`, `-r`, `--eval`, `--print`, `--require`) ends the search, and a script
    with shell syntax in it (`$`, `*`, `{`, `` ` ``, `%`) is left alone. It is reported as `<program>
    runs the script <path>, which does not exist` unless the path is a file or folder, or (for
    `node`) a file with `.js`, `.mjs`, `.cjs` or `.ts` added, or is named in the task's `files`. A
    test file already reported as a missing test file is not reported twice. This catches
    `node check from the last step`.
  - A line that runs in PowerShell (no `verify_shell` on Windows, or a `verify_shell` whose program
    is `pwsh` or `powershell`) and holds a backtick is reported: `the line runs in PowerShell, where
    the backtick escapes the next character; put code that needs backticks into a script file`.
  - `add --verify` (and the `verify` of each task of `add --from`) and `set --verify` print every
    warning `check` would give for the line (the folder and file problems, the not-a-command
    problems, the PowerShell backtick and the `verify_refuse` match), as `<ID>: verify: <reason>` on
    standard error, followed by one line `try it now: todo verify <ID>`. The write happens anyway and
    the exit code does not change.
  - The help of `add --verify` and `set --verify` and the planner rules (`todo help planner`) say
    which shell runs the line: PowerShell 7 (`pwsh`), else Windows PowerShell, on Windows, and
    `sh -c` elsewhere, unless `verify_shell` in `todo.toml` names another; and that `todo verify
    <ID>` tries a line at once.
  From v1.12.2 (GitHub issue 25) the folder option of a package runner counts as the folder of that
  one command, for the paths on disk and for the task's `files`: `pnpm --dir <folder>` and `-C`,
  `yarn --cwd`, `npm --prefix` (not for `npm exec`, which stays in the current folder) and
  `uv --directory`, with the value as the next word or after `=`. Options after the command of `pnpm`
  and `yarn`, and after `--`, belong to the program that is started. When an option picks packages by
  name or runs several (`pnpm --filter`, `-F`, `-r`, `-w`; `npm --workspace`, `-w`, `--workspaces`),
  the folder is not known and no missing test file is reported. A leading `cmd /c` is skipped.
- **R-CHECK-2 COULD** `check --fix` makes mechanical repairs only — canonical IDs and separators, a
  missing `status: open`, leftover temporary files, an outdated rules block — and reports the rest.
- **R-CHECK-3 COULD** From v1.12 `check` and `plan` stay short on a list with a long history (GitHub
  issue 18). On one real list 412 of 420 lines of `check` (40 KB) said the same about tasks finished
  long ago, and `plan` printed 99 KB for the same tasks; the few lines that matter were lost.
  - `check` groups three kinds of warning: a done task whose `verify` command has not passed
    (R-VERIFY-2), an unfinished task or milestone without a summary (R-WRITE-19), and a `by` that is not
    in `.mailmap` (R-WRITE-16, one group per name). A kind with more than 5 warnings becomes one line
    with the count, the first three IDs and what to do; 5 or fewer are printed one by one as before:
    - `TODO.md: 412 done tasks whose verify command has not passed: T-001, T-002, T-003, … (todo verify --wave runs them; todo check --all lists them)`
    - `TODO.md: 12 unfinished tasks or milestones without a summary: T-004, T-007, T-009, … (write each with todo set <ID> --summary; todo check --all lists them)`
    - `TODO.md: 9 tasks with by "bob", which is not a name in .mailmap: T-001, T-002, T-003, … (todo check --all lists them)`
  - All other warnings come first, in the order they had. The three kinds follow in the order above.
  - `check --all` prints every warning on its own line, as before v1.12. `warnings` of `--json` holds the
    same lines as the text output. Problems and the exit code don't change.
  - The text output of `plan` shows the first 5 tasks of its group "done, not verified" and then
    `… and 407 more (todo plan --all lists them)`; the heading keeps the full count, and `plan --all`
    lists all of them. The other groups are always complete, because the planner has to act on each
    entry. `plan --json` always has every entry.
  - Not done: `check --since`, and leaving out tasks of closed milestones. With the lines grouped there
    is nothing left to hide, and a hidden warning would look like a clean list.

### 5.13 Archive — ARCH

- **R-ARCH-1 SHOULD** `archive [--older-than DAYS] --yes` moves done and dropped tasks into
  `TODO-archive.md` (format.md §14), under the same lock. `show`, `list --archive`,
  `search --archive` and dependency checks still find archived tasks. A read-only `TODO.md` is
  refused with exit 4 before the archive is written. If `TODO.md` still cannot be replaced after
  the archive was written (another program changed it, or the rename fails), the archive is put
  back as it was (a new archive is removed), so a moved task is never in both files; the error says
  so if the archive itself cannot be put back.
- **R-ARCH-2 COULD** `archive` keeps milestone trees whole (R-MILE-1). An entry that has a milestone
  is moved only when its top-level milestone is done or dropped and nothing in that tree is still
  open, claimed or blocked; then the whole tree (the top-level milestone and every entry below it,
  at any depth) moves in the same step. Entries without a milestone and without entries below them
  are archived as before. An entry whose milestone chain does not reach a top-level milestone (its
  parent is missing or is not a milestone, or the chain loops) stays in `TODO.md`; so does a tree
  that an entry outside it still names, and a finished entry that other entries name as their
  milestone while it is not a milestone. `--older-than` is measured on the top-level milestone. The
  preview and the result say how many finished entries were kept back, and why. So every milestone still in
  `TODO.md` has all its entries there and its progress count is right. `show`, `tree --all` and
  `list --archive --milestone` find an archived tree.

### 5.14 Settings — CFG

- **R-CFG-1 MUST** Everything works without a settings file.
- **R-CFG-2 SHOULD** An optional `todo.toml` next to `TODO.md` can set:

  | Key | Default | Meaning |
  |---|---|---|
  | `id_prefix` | `"T"` | prefix of task IDs |
  | `id_width` | `3` | digits in new IDs |
  | `priorities` | `["P0", "P1", "P2", "P3"]` | allowed priorities, most urgent first |
  | `required_fields` | `["priority", "difficulty"]` | fields `add` requires of a task; milestones, questions and ideas need none of them (R-LEVEL-1); `["priority"]` before v0.8 |
  | `types` | `[]` | allowed types; empty allows any |
  | `areas` | `[]` | allowed areas; empty allows any |
  | `default_section` | `""` | section for `add` without `--section` |
  | `question_section` | `"Questions"` | section for `ask` |
  | `idea_section` | `"Ideas"` | section for `idea` (R-KIND-1) |
  | `difficulties` | `["1", "2", "3", "4", "5"]` | allowed difficulties, easiest first (R-WRITE-18, R-LEVEL-1); `["easy", "medium", "hard"]` before v0.8 |
  | `target_difficulty` | the first of `difficulties` | the level the planner splits down to; tasks at or below it need complete detail (R-LEVEL-2, R-DETAIL-2) |
  | `level1_max_files` | `3` | most `files` entries a task at or below the target level may have (R-DETAIL-2) |
  | `verify` | `true` | `false`: todo never runs a task's `verify` command (R-VERIFY-1) |
  | `verify_when` | `"done"` | `"done"`: `done` runs the command; `"wave"`: `todo verify --wave` runs it after the wave (R-VERIFY-2) |
  | `verify_timeout_seconds` | `300` | how long a `verify` command may run before it is stopped and counts as failed |
  | `verify_attempts` | `3` | failed checks after which `done` gives the task back (R-VERIFY-1) |
  | `verify_refuse` | `["pnpm build", "npm run build", "yarn build", "cargo build --release", "msbuild", "setup.exe", "npm install", "pnpm install", "yarn install"]` | texts that mark a `verify` line as a long build or install; `done` refuses a line that contains one (compared in lower case) unless `--allow-long-verify` is given (R-VERIFY-8); `[]` switches the refusal off |
  | `verify_jobs` | `1` | how many distinct `verify` commands `verify --wave` and `verify --retry-given-back` run at once, at least 1; `--jobs` wins (R-VERIFY-9, from v1.9) |
  | `shared_files` | `[]` | `files` entries every task may touch at the same time; they never make two tasks share files (R-SCOPE-5, from v1.9) |
  | `always_in_scope` | `["DOSSIER/"]` | `files` entries that every commit may change; the check of `done --commit` never counts them as outside a task's files (R-SCOPE-11, from v1.12) |
  | `verify_shell` | `[]` | the program and arguments that run a `verify` line, which is added as the last argument; empty: `pwsh -NoProfile -NonInteractive -Command` (else `powershell.exe` with the same arguments) on Windows, `sh -c` elsewhere |
  | `archive_file` | `"TODO-archive.md"` | archive file name |
  | `claim_ttl_hours` | `24` | when a claim becomes stale |
  | `lock_wait_seconds` | `30` | how long a write waits for the lock or a lease |
  | `lease_minutes` | `10` | default length of `todo lock` |
  | `lease_max_minutes` | `60` | longest allowed lease |
  | `snapshots_keep` | `200` | snapshots kept |
  | `worktree` | `"shared"` | `"local"` makes each worktree use its own file |
  | `description` | `""` | one sentence about the project, shown under the title of the HTML report (R-REPORT-1); line breaks become spaces; empty leaves the line out |

  An unknown key or a bad value is an error, reported as `todo.toml:<line>: message`.
- **R-CFG-3 MUST** Settings come from the command line first, then environment variables
  (`TODO_FILE`, `TODO_AGENT`, `NO_COLOR`), then `todo.toml`, then the defaults. `TODO_REGISTER`
  names the project register (R-PROJ-1), which isn't a setting of any one project.

### 5.15 Agents — AGENT

- **R-AGENT-1 MUST** One rules text, built into the program, tells agents how to work with it: never
  edit `TODO.md` directly; use one unique agent name per agent (`--agent` or `TODO_AGENT`); start
  with `summary` or `next`; claim before working (`next --claim` does both); exit 1 means someone
  else has it, so pick another task; exit 3 means try again; add notes as you learn things; finish
  with `done --note … --commit …`; `add` problems you find instead of fixing them silently; `ask`
  what only a person can decide; start commit messages with the task ID (`T-012: …`).
  From v0.6 it also says: put each new task under a milestone (`--milestone`) with a `--why`; read
  the goals of the milestones above a task before starting it; close a milestone with `done` when
  its last task is finished; record ideas with `idea`, and questions about an entry with
  `ask --about`; run `todo migrate --yes` after todo is updated; and when todo is too old for a
  file, follow `todo help update`. `todo help agents` prints it.
  From v0.8 the rules text is split by role (§2), so no agent carries rules it doesn't need:
  - The **common rules** are at most 15 lines. They are what `todo help agents` prints and what goes
    between the managed-block markers in `AGENTS.md`, `TODO.md` (R-AGENT-2) and the skill
    (R-AGENT-5). They say: never edit `TODO.md` or the archive file directly; use one unique agent
    name per agent; exit 1 means someone else has it or a rule refused it, so pick another task;
    exit 3 means try again; start commit messages with the task ID. They end with one line per
    role naming its text: workers run `todo help worker`, the planner runs `todo help planner`.
  - **`todo help worker`** is at most 10 lines: take work with
    `todo next --claim --max-difficulty 1 --brief`; change only the files the task lists; commit
    only those files; finish with `todo done <id> --commit HEAD`; when it cannot finish, give the
    task back with `todo stuck <id> --note "<problem>"`. The work order (R-DETAIL-3) repeats the
    last three with the task's ID and the agent name filled in, so a worker needs no other text.
  - **`todo help planner`** holds the planner's rules: start with `summary` and `plan`; put each
    new task under a milestone with a `--why`, and give every task a level; split with `todo split`
    until `todo plan` is empty; write `files`, `steps` and `verify` for every task at the target
    level; keep a higher level only with `--final` and a reason; read `todo waves` and break long
    chains; take back tasks given back (`unblock` or `split`); in wave mode run `todo verify --wave`
    when every worker of the wave has finished and before starting the next wave, otherwise run the
    full test suite; close a milestone with `done` when its last task is finished; add notes as you
    learn things; `add` problems you find instead of fixing them silently; record ideas with
    `idea`, and questions with `ask` and `ask --about`; run `todo migrate --yes` after todo is
    updated; when todo is too old for a file, follow `todo help update`.
  - The lines moved out of the common block in v0.8 (milestones, ideas, questions, migrate, update)
    live only in the planner's text, or in the refusal message that already names the command.
  - A test fails when the common rules grow past 15 lines or the worker's text past 10.
- **R-AGENT-2 SHOULD** `todo init` creates `TODO.md` with the format line, the tool line (R-VER-1),
  a title, the rules text between the managed-block markers (format.md §12) and a `## Tasks`
  section, and refuses if `TODO.md` already exists. It then prints the lines to add to `AGENTS.md`,
  and may suggest `todo project add`, but never registers the project itself (R-PROJ-1).
- **R-AGENT-3 SHOULD** `agents install [--into FILE] --yes` writes or updates the rules block in
  `AGENTS.md` (default), `CLAUDE.md` or another file, leaving the rest of the file byte for byte;
  `agents check` reports a missing or outdated block.
  - The project folder is the folder that holds `TODO.md`, found as `check` finds it, whatever the
    current folder is. `agents check`, `agents install`, `skill install` (R-AGENT-5) and
    `hooks install` (R-AGENT-4) all use it. `--into FILE` is relative to it; an absolute path is
    used as given. Without a `TODO.md` they stop with the not-found error (`todo init` creates one).
- **R-AGENT-4 COULD** `hooks install --yes` adds three Claude Code hooks to
  `.claude/settings.json` in the project folder (R-AGENT-3): at session start, `todo summary` (at most 40 lines, within 2 seconds);
  before Edit, Write or MultiEdit, `todo guard`, which stops direct edits of `TODO.md` and the
  archive file and names the command to use instead (direct edits are allowed while a lease is
  live); at session end, `todo session-end`, which releases the claims of the ending session
  (R-CLAIM-7). It keeps a backup; it changes only the managed entries and keeps every other byte of
  the file, key order and inline formatting included (as `migrate --yes` does, R-MIG-2). It marks
  its entries so `hooks uninstall` removes only those, and `hooks uninstall` keeps every other byte
  the same way; uninstall does not create the file when there is none. It works from PowerShell.
- **R-AGENT-5 COULD** `skill install --yes` writes `.claude/skills/todo/SKILL.md` in the project
  folder (R-AGENT-3), from the same rules text.

### 5.16 Import — IMP

- **R-IMP-1 COULD** `todo import --from checkbox <source> [--out <path>] [--yes]` converts a Markdown
  checkbox task list into the current format version (format.md §18). Without `--yes` it prints the converted text (or a diff
  when the target exists) and writes nothing.
  - Only top-level checkbox lines (`- [ ]`, `- [~]`, `- [!]`, `- [x]`) under `##` sections become
    tasks. Checkboxes in the preamble, in code fences, or indented stay as text.
  - Mark to status: space = open, `~` = claimed, `!` = blocked, `x` = done. A blocked task without a
    block-reason note (`blocked — <reason>`, `docs/format.md` §9) gets the note
    `blocked — imported from a checkbox list`, so `check` finds a reason (T-142).
  - Title: the bold part (`**…**`) if present, otherwise the text before ` — `. The rest of the line
    goes into a `description` field. Trailing `(added: agent, date)`, `(claimed: agent, date)` and
    `(done: agent, date[, commit])` become the added note; owner and claim time; and the done note
    plus the `commit` field.
  - Indented sub-bullets of the form `  - YYYY-MM-DD agent: text` become notes; other indented lines
    stay as text inside the task.
  - Tasks in a section whose name contains "decision" or "question" (any case) get `type: question`,
    so `next` skips them.
  - IDs are `T-001`, `T-002`, … in file order. Every other line (title, preamble, section headings,
    prose) is kept byte for byte, and a format line is added at the top.
  - The result must pass `todo check`, and the task count must equal the number of converted
    checkbox lines; the command reports both.
  - `--out` defaults to the source file itself (converting in place). When the target exists, the old
    file is first saved next to it as `<name>.pre-import`.

### 5.17 Git — GIT

- **R-GIT-1 COULD** `align` compares `TODO.md` with the git history of the current branch and only
  reports; it never changes the file (see §13). It reads every commit reachable from `HEAD`
  (`git log`) and links a commit to a task when the commit subject starts with the task's ID
  followed by `:` or a space (`T-012: …`; the prefix from `todo.toml`, any case). It reports three
  kinds of finding:
  - `COMMITTED_NOT_DONE`: an `open`, `claimed` or `blocked` task has at least one linked commit
    (lists the commits);
  - `DONE_WITHOUT_COMMIT`: a `done` task has no `commit` field and no linked commit;
  - `COMMIT_MISSING`: a `done` task's `commit` field names a commit that doesn't exist.
  `dropped` tasks, questions and milestones are ignored. Exit `0` when there are no findings, `1` when there
  are (like `check`), and `5` with error code `NO_GIT_HISTORY` when git isn't on `PATH`, the folder
  isn't in a git repository, or the repository is shallow or has no commits. Output is one line
  per finding, `TODO.md:<line>: T-012 <KIND> (<commits>)`; with `--json`, `data.findings` is a list of
  `{task, line, kind, commits}`. From v1.4 (GitHub issue 3) `COMMIT_MISSING` also lists, as
  `suggested` (a field left out when empty; text: ` suggested: <commits>`), the commits whose
  subject starts with the task's ID, as the likely replacement. `align --branch <ref>` adds a
  fourth finding, `COMMIT_NOT_ON_BRANCH`: a `done` task's `commit` exists but is not reachable from
  `<ref>`; a `<ref>` that is not a commit exits 5 with `NO_GIT_HISTORY`. Both use one `git` call
  each for all tasks, not one per task.
- **R-GIT-2 COULD** `merge-driver run <base> <ours> <theirs> [<path>]` is a git merge driver for
  `TODO.md` (git calls it with `%O %A %B %P`). It merges task by task and writes the result into
  `<ours>`; exit `0` means merged cleanly, any other exit means conflicts are left in `<ours>`. It
  never takes the lock and never touches the real `TODO.md`.
  - Tasks are matched by ID. A task changed on one side only takes that side's block. A task
    changed on both sides is merged line by line: notes added on either side are all kept (ours
    first, then theirs); any other field set differently on both sides is a conflict.
  - A task added on one side is kept at the position it was added (after the same preceding line).
    The same ID added on both sides with different content is a conflict; the driver never
    renumbers.
  - A task removed on one side (for example archived) is removed when the other side left it
    unchanged, and is a conflict otherwise.
  - A conflict is written as git-style markers (`<<<<<<< ours` / `=======` / `>>>>>>> theirs`)
    around the whole task block, and the driver exits `1`.
  - Lines outside tasks (format line, preamble, section headings, prose) are taken from the side
    that changed them. When both sides changed them differently, when any input fails to parse,
    or when the format versions differ, the driver falls back to a plain three-way line merge
    (`git merge-file`) of the whole file, which is what git would have done without it.
  - From format 3, the `steps` field with its numbered lines (R-DETAIL-1) counts as one field of
    the task block: changed on one side it takes that side's lines; changed differently on both
    sides it is a conflict.
  - Every output line is copied byte for byte from one of the inputs, line endings included
    (R-EDIT-1, D18). The one exception: a last line without a line ending that is no longer last
    gets one.
  - Task IDs are recognised with the default prefix `T`; with another prefix the file is merged as
    prose (`git merge-file`).
  - The tool line (R-VER-1) changed differently on both sides is not a conflict: the result takes
    the line with the higher version.
- **R-GIT-3 COULD** `merge-driver install [--path <pattern>]` registers the driver for the
  repository: `git config merge.todo.name` and
  `merge.todo.driver "todo merge-driver run %O %A %B %P"`, and a `<pattern> merge=todo` line
  (default `TODO.md`) in the `.gitattributes` at the repository root (added once, other lines kept
  byte for byte). `merge-driver uninstall` removes both. Both are safe to run twice.

### 5.18 Discovery — DISC

- **R-DISC-1 COULD** `scan [<path>…]` finds `TODO:` and `FIXME:` comments in source files and offers
  them as tasks.
  - Files: those listed by `git ls-files` (tracked and untracked but not ignored) when git is
    available, otherwise a walk of the folder that skips hidden folders, `target` and
    `node_modules`. `TODO.md`, `TODO-archive.md`, files over 1 MB and files that aren't valid UTF-8
    are skipped. Paths default to the folder that holds `TODO.md`.
  - A match is the marker (`TODO:` or `FIXME:`, case-sensitive, not part of a longer word, not
    directly wrapped in `` ` ``, `"` or `'`, which marks text about markers) and
    the rest of the line after it, trimmed and with a trailing `*/`, `-->` or `#}` removed; an empty
    rest is skipped.
  - A match is already known when it names a task ID (`TODO(T-012):`, `TODO: T-012 …`) or its text
    equals an existing task title (any case); known matches are not offered.
  - Without `--add` it only reports `path:line: text` per new match (exit `0`). With `--add` it adds
    every new match as an open task in one locked write, like `add --from` (R-WRITE-13): the text
    after the marker is the title (cut to 120 characters), `files: <path>:<line>`, plus `--section`,
    `--priority` and `--difficulty` when given (a task needs a priority and a level, R-LEVEL-1, so
    `add --from` refuses the batch without them). `--dry-run` works with `--add`.

### 5.19 Schema — SCHEMA

- **R-SCHEMA-1 COULD** `schema` prints a machine-readable description of the tool as JSON: the tool
  version; the JSON envelope (R-OUT-1); every exit code and error code with its meaning
  (R-OUT-2, R-OUT-3); every command with its arguments and options (name, value name, required,
  repeatable, help text) and its schema name `todo.<command>.v1`; and the fields of a task as
  `show --json` returns them. Commands and options are generated from the command definitions, so
  they can't fall out of date. `schema <command>` prints only that command. With `--json` the
  description is the `data` of a `todo.schema.v1` envelope.

### 5.20 Milestones — MILE

A milestone is a piece of work with a goal, divided into tasks: for example the milestone "Develop
the renderer", with the tasks "C shader" and "GPU compiler". A milestone is never a release or
version label such as "v0.6". Milestones nest to any depth, and todo manages the tree.

```powershell
todo add --type milestone --title "Develop the renderer" --goal "the test scene renders with lighting at 60 frames per second" --priority P1 --agent planner
todo add --title "C shader" --milestone T-010 --why "the renderer has no shading stage yet" --priority P1 --difficulty 4 --agent planner
todo add --title "GPU compiler" --milestone T-010 --priority P1 --difficulty 3 --agent planner
todo tree T-010
```

- **R-MILE-1 COULD** A milestone is an entry with `type: milestone` and a `goal` field
  (`add --type milestone --goal T`, `set --goal T`); `add` refuses a milestone without a goal
  (exit 1, `MISSING_FIELD`).
  - Tasks and milestones name their parent milestone with `milestone: <ID>`: `--milestone <task>`
    on `add`, `set`, `add --from` (`"milestone"`, which may also be an `"@ref"`) and `apply`. A
    milestone may have a parent milestone, so milestones nest to any depth. Questions and ideas
    refer to an entry with `about` instead (R-KIND-1, R-KIND-2).
  - The tree is logical: entries stay where they are in the file, in any section, and only the
    `milestone` field links them (format.md §17).
  - `<task>` may be an ID or a title, as elsewhere; the file stores the ID. An empty value is
    refused (`BAD_VALUE`); `set --unset milestone` makes an entry top-level.
  - Refused with exit 1, leaving the file byte-identical: a parent that doesn't exist
    (`NOT_FOUND`); a parent that isn't a milestone (`BAD_VALUE`); a change that would make a
    milestone its own ancestor (`BAD_VALUE`); `set --type` that turns a milestone with entries
    below it into another kind (`BAD_VALUE`); a question or idea that names a milestone
    (`BAD_VALUE`).
- **R-MILE-2 COULD** Milestones in the status rules (R-WRITE-9):
  - A milestone is open, blocked, done or dropped, never claimed. `next` and `list --ready` never
    return one, and `claim` of one is refused (exit 1, `BAD_TRANSITION`).
  - `done` on a milestone is refused (exit 1, `BAD_TRANSITION`, listing them) while any entry below
    it, at any depth, is open, claimed or blocked. `--force` overrides this and adds a forced note
    (format.md §9). `drop` without `--tree` is refused in the same case and names `drop --tree`.
  - `drop --tree <milestone> --note T` drops the milestone and every entry below it that isn't done
    or dropped, in one locked step; the claim rules (R-CLAIM-3) apply to each entry, so another
    agent's claim needs `--force`. `--tree` on a task is refused (`BAD_VALUE`).
  - `set --milestone <task>` moves an entry, with everything below it, to another parent; only the
    entry's own `milestone` line changes. `set --unset milestone` makes it top-level.
  - `show --json` returns `goal`, `milestone`, the chain of parents (`milestones`, R-MILE-4) and the
    direct children (`children`: ID, title, kind and status of each).
- **R-MILE-3 COULD** Seeing the tree:
  - `todo tree [<milestone>]` prints milestones and their tasks, indented by depth: each milestone
    with its goal and its progress, and the area next to every entry that has one. Top-level tasks
    without a milestone come last. Done and dropped entries are hidden unless `--all`.
    `tree --area <list>` shows only the tasks in those areas, with the milestones above them.
    `tree --json` is nested. `tree <milestone>` always shows that milestone, even when it is done,
    with what is below it. Without a milestone or `--area`, the open questions and ideas follow the
    tree, each in its own list (R-KIND-3).
  - Progress is `done/total`, counted over every task below the milestone at any depth: `done`
    counts done tasks, `total` every task that isn't dropped. Milestones, questions and ideas
    aren't counted. `summary`, `overview` and the HTML report use the same count.
  - `list --milestone <task>` lists every entry below that milestone, at any depth; a task that is
    not a milestone is refused (`BAD_VALUE`).
    `list --kind <list>` filters by kind (`milestone`, `task`, `question`, `idea`; R-KIND-3).
  - `summary` shows the top-level milestones that are open or blocked (not done or dropped) with their
    progress, and stays within 40 lines.
- **R-MILE-4 COULD** An entry that has a milestone shows where it belongs. `show`, `next`, `claim`
  and `next --claim` print, after the task, the chain of milestones from the top down, each with ID,
  title and goal; their JSON carries `milestones: [{id, title, goal, status}]` in the same order.
  In text, `show` prints the chain after the questions about the entry (R-KIND-2), and `next`,
  `claim` and `next --claim` print it under the task's line (`claim` after `<ID>: claim ok`). The
  chain starts with `Milestones above <ID>, from the top down:`; each milestone takes two lines,
  `- <ID> · <title>` and `  goal: <goal>` (`goal: -` when it has none). Entries without a milestone
  print exactly what they printed before.
- **R-MILE-5 COULD** `check` reports, each with its line: a `milestone` field naming a missing ID, or
  an entry that isn't a milestone; a cycle of milestones; a done or dropped milestone with an entry
  below it still open, claimed or blocked; a milestone without a goal; an `about` field naming a
  missing ID (R-KIND-2). An ID is missing only when neither `TODO.md` nor `TODO-archive.md` holds it
  (R-DEP-3). The line is the one that holds the problem: the `milestone` or `about` line for a bad
  reference; the `milestone` line of the entry that closes a cycle; the heading of a milestone without
  a goal; the heading of a done or dropped milestone with unfinished entries below it (the message
  lists them); and the heading of an unfinished entry whose milestone is archived as done or dropped
  (R-ARCH-2).
- **R-MILE-6 COULD** Work is handed out along the tree:
  - A task is ready only when its own dependencies and those of every milestone above it are
    finished (R-DEP-1), and no milestone above it is blocked, done or dropped.
  - `depends` may name a milestone, which counts as finished only when the milestone itself is done
    or dropped. `check` finds dependency cycles that run through milestones (R-DEP-3). The waiting
    edges are: a task waits for the `depends` of every milestone above it (a milestone is never
    handed out, so it does not), and a milestone waits for the entries directly below it, since it
    is finished only when they are. A cycle is reported only when it contains a `depends` edge; a
    loop made of milestone parents alone is a milestone problem (R-MILE-5).
  - `next --milestone <task>` returns only tasks below that milestone, at any depth.
  - Among ready tasks, `next` orders by priority; then tasks in a milestone where work has already
    started (something below it at any depth is claimed, a stale claim included, or done) before
    tasks in untouched milestones and tasks outside any milestone; then file order. Parallel
    `next --claim` still hands out different tasks (TEST-5).
  - A milestone is ready to close when it is open or blocked, has entries below it, and every one of
    them is done or dropped. When `done` or `drop` finishes the last unfinished entry below a
    milestone, the output names the milestone as ready to close, with the command to use
    (`todo done <milestone>`); the JSON carries it as `ready_to_close`. `summary` lists milestones
    that are ready to close. A milestone is never closed automatically.

### 5.21 Kinds of entry — KIND

- **R-KIND-1 COULD** Ideas are kept without being handed out as work.
  `todo idea <text> [--about <task>]` adds an entry with `type: idea` and the note `added` to the
  section named by `idea_section` (default `Ideas`, added at the end of the file if missing). It
  needs no priority, whatever `required_fields` says. A title equal to that of an active task is
  refused (`DUPLICATE_TITLE`, as `add` and `ask` do), and an `--about` ID that doesn't exist is
  refused (exit 1, `NOT_FOUND`, as `ask --about` is, R-KIND-2); the file is left unchanged.
  `next` never returns an idea, not even one already claimed by the asking agent. `summary` counts
  the ideas that are not done or dropped apart from the work: they are left out of `total` and
  the status and priority counts, shown as `ideas: N` in text and as `counts.ideas` in JSON.
  `promote <idea> --priority P [--difficulty D] [--milestone <task>] [--section S]` turns an idea
  into an ordinary task: `--priority` is required and must be a configured priority; the task needs
  a level as `add` requires one (R-LEVEL-1): `--difficulty` sets it, the idea's own level is kept,
  and without either the promotion is refused (exit 1, `MISSING_FIELD`) and the file is left
  unchanged. It removes `type: idea`, sets the priority and the milestone (which must name a
  milestone: `NOT_FOUND` when missing,
  `BAD_VALUE` when it names another kind of entry), keeps `about`, and adds the note
  `promoted from idea` (format.md §9). The status and owner don't change, and the ownership rule of
  `set` applies (R-CLAIM-3). `--section S` moves the entry to the end of section S in the same
  write, as `move` does; without it the entry stays where it is. `promote` of an entry that isn't
  an idea is refused (exit 1, `BAD_TRANSITION`) and the file is left unchanged.
- **R-KIND-2 COULD** Questions can refer to the entry they are about.
  `ask <question> --about <task>` writes `- about: <ID>`, and is refused (exit 1, `NOT_FOUND`) when
  that ID doesn't exist in `TODO.md` or `TODO-archive.md`. `--about` takes an ID (`T-002`, `t2`),
  written in canonical form; any other value is refused with `BAD_VALUE`, and the file is left
  alone. `show` of a milestone or task lists the questions about it, from both files, after the
  block in text (`Questions about <ID>:`, one line per question with its status, and `(archived)`
  for one in the archive) and in JSON as `questions`. `answer` prints the entry the question was
  about, after the result: in text the entry's block under `About <ID>:`; in JSON, under `about`,
  as its task JSON (only when the question has an `about` field). `list --where about=<ID>` works.
  A question without `--about` behaves as before.
- **R-KIND-3 COULD** Every entry has one kind, taken from its `type`: `milestone` is a milestone,
  `question` a question, `idea` an idea, and any other type, or none, a task (format.md §16).
  Milestones and tasks are work; questions and ideas are not. Commands keep the kinds apart: only
  tasks are handed out by `next` and counted as open work; `summary`, `tree`, `overview` and the HTML
  report show questions, ideas, done entries and dropped entries apart from open work; `summary`'s
  status counts and `total` count tasks only, and its `counts.questions` and `counts.ideas` count the
  open questions and ideas apart; and `list --kind <list>` filters by kind.

### 5.22 Versions and migration — VER, MIG

- **R-VER-1 COULD** `TODO.md` records the highest todo version that has written it, in the tool line
  `<!-- todo-tool: 0.6.0 -->` directly after the format line, or as the first line when the file has
  no format line (format.md §4).
  - `init` writes it. A write command adds it when it is missing, or raises it when its own version
    is higher, in the same write, and never lowers it; only a command that writes the file changes it
    (R-EDIT-6). Read commands never write it.
  - A value that is not `MAJOR.MINOR.PATCH` is kept as it is and reported as a warning.
  - Versions are compared number by number, so `0.10.0` is above `0.9.0`. A file without the line
    counts as written by todo 0.5.0 or older.
  - An older tool on a file stamped newer, in a format it knows, still works, and warns on standard
    error that it is behind, naming `todo help update` (R-OUT-11).
  - `where`, in text and JSON, shows the stamp and the running version (R-FIND-7).
  - The archive file gets the same line. The merge driver takes the higher stamp when both sides
    changed the line (R-GIT-2).
- **R-VER-2 COULD** A tool refuses a format it doesn't know. When the format line names a version
  the running tool doesn't know, every command that reads or writes tasks exits 4 with the error
  `TOOL_TOO_OLD`; the message names the todo version stamped in the file and the running version,
  and says to update the todo executable first (`todo help update`). Nothing is written. Commands
  that interpret or change task content refuse; the ones that never read it (`status`, `history`,
  `diff`, `lock`, `unlock`, `agents`, `skill`, `hooks`, `guard`, `session-end`, `merge-driver`) keep
  working, and so do `help`, `schema`, `completions` and `--version`. `where` keeps working: it
  shows the format version, the tool stamp and the running version, and counts no tasks. The
  per-user commands (`project`, `overview`, `report --html --all`) never open a project's tasks to
  write them; they show such a project with this problem and carry on with the others. A file in a
  known format with a higher stamp only warns (R-VER-1). (todo 0.5 and older read a newer format with a warning but
  refuse to write it; this rule starts with 0.6.)
- **R-MIG-1 COULD** After todo is updated, each `TODO.md` moves to the new format by itself, on the
  first write.
  - Migration steps are an ordered list in the code, each from one format version to the next, and
    each changes whole lines only (R-EDIT-1). The first step, format 1 to 2, raises the format line
    (adding it at the top of the file when it is missing) and adds the tool line; task lines stay as
    they are (format.md §18). The second step, format 2 to 3 (v0.8), raises the format line and,
    only when `todo.toml` sets no `difficulties` of its own, rewrites the difficulty `easy` to `2`,
    `medium` to `3` and `hard` to `4` on entries that are not done or dropped; entries without a
    difficulty are left for the planner's list (R-LEVEL-2); every other line stays as it is
    (format.md §18).
  - A write command on a file in an older format first applies every pending step, under the same
    lock (R-LOCK-1) and in the same write, after the usual snapshot (R-HIST-2), then makes its own
    change; the format line and the stamp are raised. The archive file is migrated in the same step,
    and if `TODO.md` then cannot be replaced, the migrated archive is put back as it was (R-ARCH-1).
  - The migrated text must parse without problems that block writing (format.md §13), the
    file-wide ones; a task problem keeps to the command that changes that task, as for any write.
    Otherwise nothing is written and the command exits 4. One line on standard error and one journal
    entry (R-HIST-4, with a `migrated` field such as `TODO.md: format 1 to 2`) say what was migrated.
  - A write that changes nothing writes nothing, so it migrates nothing (R-EDIT-6). New files (`init`,
    `import`, a new archive) are written in the current format.
  - `todo migrate` does the same without another change, prints one line (or, with `--dry-run`, the
    diff of `TODO.md` and of the archive), and a second run changes nothing.
  - Read commands read every older format and never write.
  - `restore` of a snapshot from before the migration works; the next write migrates it again.
  - Tests use LF, CRLF and byte-order-mark fixtures, with every byte outside the changed lines
    identical, and test a two-step chain with a test-only step behind the `test-hooks` feature.
- **R-MIG-2 COULD** `todo migrate` also brings the installed project files up to date.
  - It lists what is out of date in the project: the rules block in every file that has one
    (R-AGENT-3), the Claude Code skill (R-AGENT-5) and the Claude Code hooks (R-AGENT-4). Out of
    date means different from what the running tool would write, as `agents check` decides; it
    doesn't depend on the stamp, which the first write after an update has already raised.
  - The project files are those in the folder of `TODO.md`: `TODO.md` itself, `AGENTS.md` and
    `CLAUDE.md` (the files `todo check` reads), `.claude/skills/todo/SKILL.md` and
    `.claude/settings.json`. Another file named with `agents install --into` is not found.
  - A rules block counts as installed when its markers are there. The skill is compared with line
    endings ignored, as `agents check` does. A hook event counts as installed when its managed
    entry is there, and a missing event is not added (`hooks install` adds it).
  - `todo migrate --yes` updates exactly those that are already installed and never installs one
    that wasn't (R-WRITE-14). Each file changes only inside the parts todo owns: the lines between
    the markers, the whole skill file, and the managed hook entries, with every other byte kept.
    The settings file is copied to `.claude/settings.json.bak` first, as `hooks install` does.
  - A file that cannot be read or parsed is a warning on standard error, and is left alone.
  - `--dry-run` prints the diffs that `--yes` would write, and writes nothing.
  - `summary` shows one line naming `todo migrate --yes` while anything is out of date, within its
    40 lines. Afterwards `todo check` and `agents check` are clean, and a second run changes
    nothing.

```powershell
todo migrate --dry-run --agent maintainer
todo migrate --yes --agent maintainer
```

### 5.23 HTML report — REPORT

The report is the one view meant for people (§2). It is an overview only: no forms, no copy-ready
commands, and nothing on it can change `TODO.md`; a person who wants a change asks an agent. It is
built only when someone asks for it, never automatically. From v1.0 the page for one project
(R-REPORT-1) is the page shown in `docs/report-mockup.html`, approved by the owner on 2026-11-21: it
answers what a reader asks (what is done, what was cancelled and why, what is still to do, what
needs me) instead of listing what the tool knows. The mockup's invented data and its "Mockup" tag
are not part of the page; where the mockup and this section differ, this section counts.

Words for people. The page never shows a status keyword; it uses five states:

| Status in `TODO.md` | State on the page | Mark |
|---|---|---|
| `open` | to do | ○ |
| `claimed` | in progress | ● |
| `blocked` | waiting | ◐ |
| `done` | done | ✓ |
| `dropped` | cancelled | ✕ |

One exception: an open task whose `depends` names a question that is not answered (R-DEP-1,
R-KIND-3) is *waiting* too, for that answer. A state is never shown by colour alone: every entry has
its mark, a second line names the state in words where there is one, and the legend pairs each mark
with its word.

- **R-REPORT-1 COULD** `todo report --html [--out <path>] [--open]` writes one self-contained HTML
  file for the project.
  - CSS and the one small script of R-REPORT-6 are inline; nothing is loaded from the network; no
    new dependency is needed. The page is complete and readable without the script. The default
    path is `report.html` in the state folder (§7), so it is never committed. The command prints the
    path; `--open` then opens the page with the system's default program for HTML files.
  - It is a read command: it takes no lock (R-LOCK-5) and never changes `TODO.md`.
  - **Order.** The page shows, top to bottom: the header; the overall line; Needs you (R-REPORT-4);
    Last 7 days (R-REPORT-5); All work, with the view buttons of R-REPORT-6; and More, with the
    closed parts Ideas, Earlier work and For the planner.
  - **Header.** The project's title (the first heading of the preamble, else "Tasks"), the
    `description` of `todo.toml` (R-CFG-2) on the line below when it is set, and
    "Status as of <d Mon yyyy>, <hh:mm> · from TODO.md". The two colour buttons of R-REPORT-6 sit
    beside it.
  - **Overall line.** "N of M tasks done", counted over the tasks in `TODO.md` (not the archive, not
    milestones, questions or ideas, R-KIND-3), where M leaves out cancelled tasks. Below it one bar in
    five parts, in the order done, in progress, waiting, to do, cancelled, each part as wide as its
    share of all tasks, and a legend that gives each state's mark, count and word; the cancelled
    count adds "(not counted in the M)". The bar has a text alternative with the same numbers.
  - **All work** is one tree of the work in `TODO.md`. Every task and milestone appears in its place
    in the tree whatever its state: done and cancelled entries stay where they are, so finished
    work is never lost from view.
    - A milestone is one row: its title, its state, "N of M done" over every task below it at any
      depth (cancelled tasks left out of both numbers), and a small bar of that share. Opened, it
      shows "Goal: <goal>", then its nested milestones, then its tasks, each group in file order.
    - From v1.1 every milestone row, nested ones included, starts with the milestone marker: a small
      outlined badge with the letter "M" (text alternative "Milestone"), then the milestone's ID in
      small type ("M T-195 A status page made for people"), so milestones stand out from tasks
      without relying on colour. Other work has neither marker nor ID. In a window narrower than
      560 px the ID is hidden, as for tasks; the marker stays.
    - A milestone's state is *finished <date>* when it is done (the date of its latest `done` note),
      *cancelled <date>* when it is dropped, *in progress* when a task below it is done, in
      progress or waiting, and *not started* otherwise. Unfinished milestones are open when the
      page loads; finished and cancelled ones are closed.
    - Top-level milestones are ordered in progress first, then not started, then finished and
      cancelled, keeping file order inside each group. Nested milestones keep file order.
    - Tasks not below any milestone form the last group, *Other work*, shown like a milestone with
      the state "not part of a milestone" and no goal. It is left out when there are none.
  - **An entry** (a task) is one line: its mark, its title, the date for done and cancelled entries
    (the date of the latest `done` or `dropped` note), and its ID in small type. A second line, with
    the state in words first, appears only for:
    - in progress: "In progress · <owner> · <since>", where <since> is "since today",
      "since yesterday" or "for N days" from the claim time, followed by "· no activity" when the
      claim is stale (`claim_ttl_hours`, R-CLAIM-4);
    - waiting: "Waiting · <reason>": for a task given back (R-STUCK-1) "given back by a worker:
      <problem>"; for a task waiting for a question "for your answer: <question>"; otherwise the
      reason of its latest `blocked — …` note (`docs/format.md` §9);
    - cancelled: "Cancelled · <reason of its latest drop note>".
  - **Details.** Clicking an entry opens, below it: "Summary" with its `summary` (R-WRITE-19), or
    "Why" with its `why` when it has no summary; for a done entry "Result" with the text of its
    latest `done` note; and a closed part "Technical details" with, where present: level, priority,
    type, area, files, the check (`verify`) and whether it passed (`verified`), commit, done by
    (`by`, else the last owner), depends (each with its title), attempts, and the notes. Empty
    fields are left out. A milestone's details are its goal and summary. From v1.1 a task's
    details end with the closed part "Show chain" of R-REPORT-7, when it has a chain.
  - **More.** Three closed parts, each with a count in its heading:
    - *Ideas (n) — not planned yet*: the open ideas, one title per line (R-KIND-1). Left out when
      there are none.
    - *Earlier work (n finished milestones, m tasks) — from the archive*: the same tree as All work,
      built from `TODO-archive.md`, every milestone closed; archived tasks without a milestone form
      its own Other work group. Left out when there is no archive.
    - *For the planner — levels, parallel waves, tasks that still need detail*: the planning state
      of R-REPORT-3 and the number of unfinished tasks per area (every task that is to do, in
      progress or waiting, counted by its `area`). From v1.1 its headings are subheadings of this
      part (`h3`, and `h4` below them), smaller than the page's section headings, so they do not
      look like new sections of the page.
  - **Layout.** One column at most 820 px wide, system font; the bars and IDs are hidden in a window
    narrower than 560 px; readable when printed, with the buttons left out. Light and dark mode
    and the colours follow R-REPORT-6.
  - Questions are not entries of the tree: open ones appear in Needs you (R-REPORT-4), answered
    ones in the details of the tasks that name them in `depends`. Ideas appear only under More.
  - Problems of the files (parse warnings) are printed as warnings with the path of the file; the
    page is still written.
  - All text from the file is HTML-escaped (tested with a title containing `<script>`).
  - From v1.1 text between a pair of backticks in a title, goal, summary, why, result, reason,
    note, idea, the description or a row of Needs you or Last 7 days is shown as code (a `code`
    element, still HTML-escaped): `` `todo add` `` reads as `todo add` in a code font. A backtick
    without a partner on the same text is shown as typed. IDs, files and the check command are
    not changed.
  - With a fixed clock, the output for an invented fixture that has every state, a nested
    milestone, a question a task waits for, a task given back and a stale claim matches its
    snapshot.
- **R-REPORT-2 COULD** `todo report --html --all [--out <path>] [--open]` writes one page for every
  registered project, built from the project register only (R-PROJ-1); it never searches folders
  and works from any folder. From v1.11 the page is the one drawn in
  [`report-all-mockup.html`](report-all-mockup.html): it answers which project needs its owner and
  how far each one is, and leaves the rest to each project's own page.
  - Next to the page it writes the page of each project that can be shown, exactly as
    `todo report --html` writes it (R-REPORT-1), as `project-<n>.html`, `<n>` being the project's
    place in the register, in a folder named after the page: `report-all-pages` for
    `report-all.html`, `Alle Projekte-pages` for `--out "Alle Projekte.html"`. The folder is made
    only when a project can be shown, and nothing in it is deleted. The links are relative and
    percent-encoded, so the page and its folder can be moved together. The pages are written first
    and the page that links to them last. Nothing is written in the projects.
  - Header: "All projects", then "Status as of <date and time> · <n> projects" ("1 project"), and
    the two buttons of R-REPORT-6 for the mode and the colours.
  - *Needs you (n)*: the rows of R-REPORT-4 of every project, grouped under the project's name, in
    the order of the projects below; a project without rows is left out. Without any row it says
    "Nothing needs you."
  - *Projects*: one box per project, the one changed last first; projects without a dated note come
    after those with one, and projects that cannot be shown come last; ties keep register order. A
    box has the registered name, which links to the project's page; "Last change <date>", the date
    of the newest note in `TODO.md` and the archive; the `description` when it is set; the bar of
    the overall line (R-REPORT-1); "N of M tasks done" and, for each other state with tasks, its
    mark, count and word, counted over `TODO.md` as the overall line counts them; "N done in the
    last 7 days", or "Nothing done in the last 7 days", counted as R-REPORT-5 lists them; and
    "1 thing needs you" or "N things need you" when it has rows in Needs you.
  - The default path is `report-all.html` next to the register.
  - A project that is gone, can't be parsed or needs a newer todo has a box with its name and
    "This project cannot be shown: <problem>", decided as `overview` decides it (R-PROJ-2), and the
    path of its file. The other problems of its files are printed as warnings with the path of the
    file, as in R-REPORT-1.
  - An empty register gives a page that says in words how a project is registered (by asking an
    agent to register it), without a copy-ready command.
  - Style, script and escaping are those of the page for one project, so nothing is loaded from the
    network and the page is complete without its script. Tests check the parts and their order with
    invented projects.
- **R-REPORT-3 COULD** From v0.8 the report shows the planning state (R-LEVEL-2, R-WAVE-1), so the
  owner sees how far the planner is and where workers failed. From v1.0 it sits in the closed part
  *For the planner* (R-REPORT-1).
  - Each project page shows the open tasks per level (R-LEVEL-1), counted as the areas count open
    work (open, claimed or blocked tasks), with those without a level counted apart; how many tasks
    are not ready for lack of detail (R-DETAIL-2); the tasks given back (R-STUCK-1), each with its
    problem and its `attempts`; the tasks kept above the target level, each with the reason of its
    `final` line (R-LEVEL-3); and the number of waves and the size of wave 1 (R-WAVE-1).
  - A task, when opened, shows its level, its `files` and its `verify` command, and whether it was
    verified (under Technical details, R-REPORT-1).
  - The all-projects page (R-REPORT-2) does not show the planning state; each project's page does.
- **R-REPORT-4 COULD** From v1.0 the page has the part *Needs you (n)*, right after the overall
  line: everything that waits for a person, in this order.
  - Every open question: the tag "Question", its title, and "Asked <date>" (the date of its
    `added` note), then "· about “<title>”" when it has an `about` line, then "· the task “<title>”
    waits for this answer" (or "the tasks “…” and “…” wait for this answer") for the unfinished
    tasks whose `depends` names it.
  - Every task given back (R-STUCK-1): the tag "Given back", its title, and "A worker could not
    finish it (<date>): <problem>", with the date and text of its latest `stuck — …` note.
  - Every task whose claim is stale (`claim_ttl_hours`): the tag "No activity", its title, and
    "In progress for N days by <owner>. It may have been abandoned."
  - Each row names the entry by its title, never by its ID alone. The heading gives the count; an
    empty part reads "Nothing needs you." The tags are words, so the part does not rely on colour.
- **R-REPORT-5 COULD** From v1.0 the page has the part *Last 7 days*: what changed in the seven
  days that end on the day the page is built, newest day first, taken from note dates in
  `TODO.md` and `TODO-archive.md`.
  - The events are: a task done (✓ and its title); a task cancelled (✕, its title, and
    "— cancelled: <reason>"); a milestone finished (✓, its title in bold, "finished", and
    "— all N tasks done" or "— N of M tasks done"); and entries added, from the `added` notes of
    tasks and milestones. Entries added on one day below the same milestone are one row,
    "N tasks added to <milestone>" (top-level ones: "N tasks added to Other work"); a single one
    reads "Added: <title>". A task done, a task cancelled and a single entry added are named by
    their summary (R-WRITE-19) when they have one, else by their title; a milestone finished, and
    the milestone in N tasks added to <milestone>, are named by their title.
  - Within a day the order is milestones finished, tasks done, tasks cancelled, entries added, each
    in file order (`TODO.md` before the archive). Each row starts with its date ("21 Nov").
  - At most 15 rows are shown; the rest sit behind one closed part "Earlier this week (n)". With no
    event the part reads "Nothing changed in the last 7 days."
  - Tests use a fixed clock.
- **R-REPORT-6 COULD** From v1.0 the page has view controls. They change only what the page shows;
  nothing on the page writes a file, runs a command or can change `TODO.md`.
  - Above All work: the buttons Everything, Still to do, Done and Cancelled. Still to do shows to
    do, in progress and waiting entries; Done and Cancelled show those states. Entries that don't
    match are hidden, and so is every milestone left without a visible entry; milestones that have
    one are opened. The pressed button is marked (`aria-pressed`). Then Expand all and Collapse all.
  - From v1.1, when a view button leaves no visible entry, All work shows one line in words
    instead of a blank space: "Nothing still to do." (Still to do), "Nothing done yet." (Done) or
    "Nothing cancelled." (Cancelled). The line is in the page from the start, hidden, and the
    script sets its text and shows or hides it.
  - From v1.1, when the project has an archive, the controls of All work also have the toggle
    button "Include archive" (`aria-pressed`). Pressed, it adds the archive's tree (the tree of
    Earlier work) to All work, below the tree of `TODO.md`, under the line "From the archive";
    every archived milestone stays closed until opened. The overall line then counts the tasks of
    both files ("N of M tasks done, archive included", with the bar and legend of those numbers),
    and the closed part Earlier work under More is hidden, since its tree now shows in All work.
    The view buttons, Expand all and Collapse all work on the archived entries too. Pressed again,
    everything is as before. The choice is remembered in the browser like the others (key
    `todo-report-archive`). The page writes both overall lines, the second one hidden, so the
    script only switches between them. Without an archive there is no such button.
  - Beside the header: one button that switches between light and dark mode ("Dark mode" or "Light
    mode", naming the mode it switches to) and one button "Colour-blind colours" that switches the
    colour set for red-green colour blindness on and off (`aria-pressed`).
  - Four colour sets, one for each mode with and without the colour-blind setting. The state
    colours (marks, state words, milestone states) are:

    | State | Light | Dark | Light, colour-blind | Dark, colour-blind |
    |---|---|---|---|---|
    | done | `#2f9e5f` | `#4cc17f` | `#0072b2` | `#56b4e9` |
    | in progress | `#3b7fe0` | `#6aa5f5` | `#a86400` | `#f0a830` |
    | waiting | `#b07800` | `#e0a526` | `#a86400` | `#f0a830` |
    | to do | `#80868e` | `#8b9098` | `#8e949c` | `#7d838c` |
    | cancelled | `#cf4a4a` | `#ee6b6b` | `#33363b` | `#dcdfe3` |

    The page background is `#ffffff` in light mode and `#17181b` in dark mode. Each state colour has
    a contrast of at least 3 to 1 against its background (WCAG relative luminance); a test computes
    that for all four sets. In the colour-blind sets the bar parts differ from the marks: in
    progress `#e69f00` (dark: `#f0a830`), waiting the same orange with dark stripes, to do
    `#c9ccd1` (dark: `#4a4e55`); and the state words on the second line of waiting and cancelled
    entries are underlined, so the five states differ by more than hue.
  - The mode follows the system setting (`prefers-color-scheme`) until the button is used. Both
    choices are remembered in the browser (`localStorage`, keys `todo-report-theme` and
    `todo-report-cb`); a failure to read or store them is ignored.
  - It is one small inline script that names no address and loads nothing. From v1.3 it also draws
    a task's chain when the chain is opened (R-REPORT-7). Without scripts the page shows every
    entry in the system's mode with the normal colours of that mode, and the buttons are hidden.
    The buttons are left out when printing. Without scripts the archive stays under Earlier work,
    as in v1.0.
- **R-REPORT-7 COULD** From v1.1 a task's details show its chain on request: the tasks it waits for
  and the tasks that wait for it, through `depends`, so a person sees why a task is where it is.
  The main view does not change.
  - It is a closed part "Show chain" at the end of an opened task's details (R-REPORT-1), after
    Technical details. From v1.3 each step is written once for the whole page, in a list of steps
    that the page's inline script (R-REPORT-6) reads; a task's part holds only the positions of its
    steps in that list, and the script draws its lines the first time the part is opened, so a page
    with many dependencies stays small. The lines drawn are the ones described below. Without
    scripts the opened part says that the full chain needs scripts and names, by ID, the entries
    the task waits for and the entries that wait for it. A task that has no `depends` and that no
    entry's `depends` names has no such part. Milestones have none.
  - Opened, it shows two groups. *Before this task*: one line per path through `depends` from a
    task that waits for nothing (or whose dependencies are not found) to this task. *After this
    task*: one line per path from this task through the entries whose `depends` name it, to an
    entry that nothing waits for. A group with no path is left out.
  - A line is a row of steps joined by "→", read from first to last:
    "✓ T-001 Agree the lamp colour → ● T-005 Parse the map header → this task". Each step has its
    state mark, its ID, its title and, as text for screen readers and print, its state in words;
    a step from the archive adds "(archived)". The task itself is written as "this task". A
    `depends` entry that names a milestone is a step with the milestone marker and the
    milestone's state as the tree shows it (finished, cancelled, in progress or not started); a
    question or an idea named in `depends` is a step with its status in the five words; the
    dependencies of the milestones above a task
    (R-MILE-6) are not steps. An ID that names no entry is a step "T-999 (not found)", which ends
    the path. A path that comes back to a step already on it ends with "… back to T-005".
  - Each group shows at most 10 lines, and a path at most 12 steps (the steps nearest the task are
    kept; the cut end shows "…": a longer line before the task starts with "…", a longer line
    after it ends with "…"). More lines are counted, up to 100: "and 3 more paths",
    or "and more than 100 more paths".
  - Both files are searched: `TODO.md` and `TODO-archive.md`. The work done for one task is
    bounded by these limits, so the page stays within NFR-3 on the 5,000-entry file. A step is
    written once however many paths hold it, so the page grows with the number of different
    steps, not with the number of paths.
  - Unit tests cover a straight chain, a branch, a step in the archive, a milestone step, an ID
    that is not found, a loop, the limits, and a task without a chain; and a test checks that the
    positions of each part, looked up in the list of steps as the script does, give these lines.

```powershell
todo report --html --open
todo report --html --all --out "$env:USERPROFILE\Desktop\Alle Projekte.html"
```

### 5.24 Projects — PROJ

todo never searches the PC for task lists. A project is known only when someone registers it.

- **R-PROJ-1 COULD** The project register is one JSON file per user (D11):
  `%LOCALAPPDATA%\todo\projects.json` on Windows, `$XDG_DATA_HOME/todo/projects.json` (else
  `~/.local/share/todo/projects.json`) on Linux; the `TODO_REGISTER` environment variable names
  another file.
  - `todo project add [<path>] [--name N]` registers the `TODO.md` found from that folder (default:
    the current one) by the usual search (R-FIND-3 to R-FIND-5). The name defaults to the name of
    the folder that holds the file. The same file, or the same name, registered twice is refused
    (exit 1, `DUPLICATE_PROJECT`); paths are compared as in R-LOCK-7.
  - `project remove <name|path>` removes an entry (exit 1, `NOT_FOUND`, when there is none) and
    `project list` lists them. Each entry records the name, the absolute path of the `TODO.md` and
    the time it was added.
  - The file is JSON: `{"format": 1, "projects": [{"name": …, "path": …, "added": …}]}`, the projects
    in the order they were added. A file in a newer format is refused with `TOOL_TOO_OLD` (R-VER-2).
    A file that is not a register is refused with `UNSAFE_FILE`; nothing is written in either case.
  - Names are compared ignoring case and surrounding spaces. A `remove` argument is matched as a name
    first; when no name matches, it is taken as the path of a `TODO.md` or of its folder, compared as
    R-LOCK-7 compares paths.
  - The register is written under its own operating-system lock (`<register file>.lock`, waiting as
    in R-LOCK-3: 30 seconds, then exit 3 `BUSY`). Unlike the write lock, the register has no holder
    file, so the message names no holder. The file is replaced in one step (R-IO-1), so parallel
    `project add`s lose nothing. These commands change no `TODO.md` and need no agent name.
  - `project add` finds the `TODO.md` from the folder as the other commands search (R-FIND-3 to
    R-FIND-5, including `worktree = "local"`); `--file` and `TODO_FILE` do not apply. A path that is
    not a folder is refused with `NO_FILE`.
  - `init` may suggest `todo project add`, but never registers a project by itself.
  - Paths with spaces and non-ASCII characters work (NFR-7). Tests point the register at a
    temporary folder.
- **R-PROJ-2 COULD** `todo overview` reads only the register, never searches folders, and works from
  any folder. It prints one line per project: name, path, tasks per status, top-level milestones
  done/total, stale claims, open questions, and the todo version stamped in the file (R-VER-1), so
  projects that still need a migration stand out. A registered path that is gone, can't be parsed
  or needs a newer todo is listed with its problem and doesn't stop the others. `--json` is
  supported.
  - The figures come from each project's `TODO.md` only (not its archive): tasks per status (R-KIND-3),
    the top-level milestones that are done out of those not dropped, the stale claims (R-CLAIM-4) and
    the open questions. A project is marked as needing a migration when its format is older than this
    todo's, or its stamp is missing or older than the running version; `todo migrate --yes` clears it.
  - The JSON schema is `todo.projects.v1`: `todo.overview.v1` is the output of `todo --json` with no
    command. Exit code 0 whenever the register can be read, also when some projects show a problem.
  - A register that is missing or empty gives a line that says so, and no project.

```powershell
todo project add "C:\Users\Example\Projekte\Grafik Engine" --name renderer
todo project list
todo overview
```

### 5.25 Levels — LEVEL

From v0.8 the work is planned so that weak agents can do it. The planner (§2) splits each task
until it is level 1, writes down everything a level-1 task needs, and starts as many workers as
`todo waves` says are useful; each worker takes one level-1 task, follows its work order, and
either finishes it with a passing check or gives it back. todo never splits, details or rates a
task by itself, and never starts an agent (§13): it shows the planner what is left and refuses to
hand out what isn't ready.

```powershell
todo plan
todo split T-020 --from "C:\Users\Example\Grafik Engine\split-T-020.jsonl" --agent planner
todo set T-021 --files "src/shader.c, tests/shader_test.c" --steps "@steps-T-021.txt" --verify "cargo test shader" --agent planner
todo waves
todo next --claim --max-difficulty 1 --brief --agent worker-1
```

- **R-LEVEL-1 COULD** Every task has a level: its `difficulty`, from `1` to `5` with the default
  `difficulties`. The level says how much of the work is still open — what the agent has to find
  out, guess or decide — not how urgent the task is (`priority`) and not how long it takes.

  | Level | Meaning |
  |---|---|
  | `1` | Everything is written down: the files to change (`files`), the files to look at (`read`), numbered steps (`steps`), the check (`verify`) and the result (`accept`). Nothing is left to explore, guess or decide, so the weakest agent finishes it without a mistake. |
  | `2` | Small and clear and inside one part of the code, but the agent has to find the exact places and work out the steps itself. |
  | `3` | Needs an understanding of one part of the code and a few decisions that stay inside the task. |
  | `4` | Spans several parts of the code, or needs design decisions that affect other tasks. |
  | `5` | Open: needs research, a design, or decisions only a person can make; it is split before anyone works on it. |

  - `todo help add` and `todo help set` print this table. Levels are described only by what they
    mean; no agent, model or product is named.
  - `required_fields` defaults to `priority` and `difficulty` and applies to tasks only:
    milestones, questions and ideas need neither, whatever the setting says. `add` and `add --from`
    of a task without a difficulty are refused (exit 1, `MISSING_FIELD`), and the file stays
    byte-identical. So are an `add` operation of `apply` and a `promote` that would leave a task
    without one: `promote --difficulty D` sets the level, and an idea that already has one keeps it
    (R-KIND-1).
  - `next` never hands out a task without a usable level, with or without a difficulty option. A
    level is usable when it is one of the configured `difficulties`: a difficulty that is not
    configured counts as no level (`check` reports the value; `plan` lists the task with its reason).
  - The lowest level is the first value of `difficulties`; a project that sets its own
    `difficulties` keeps them, and the rules of this section use its first value.
  - Files written before v0.8 are moved to the levels by the format 2 to 3 migration (R-MIG-1,
    format.md §18); open tasks without a difficulty are left for the planner's list (R-LEVEL-2).
  - todo never changes a level by itself; only `add`, `apply`, `promote`, `set` and `split` write
    it, and `promote` and `apply` only for what they create or are told to set (`stuck` keeps it,
    R-STUCK-1).
- **R-LEVEL-2 COULD** `todo plan [<milestone>]` lists what the planner still has to do before
  every task can go to a worker. It lists, in this order:
  1. tasks a worker gave back (R-STUCK-1), each with its problem and its `attempts`;
  2. tasks above `target_difficulty` (default: the lowest level), hardest first, then in file order;
  3. tasks at or below the target level that are not ready for lack of detail, each with what is
     missing (R-DETAIL-2);
  4. tasks without a usable level (no difficulty, or one that is not configured), each with its
     reason;
  5. counted apart: tasks kept above the target level on purpose (R-LEVEL-3), each with its reason;
  6. counted apart: done tasks with a `verify` command and no `verified` line (R-VERIFY-2).

  - Done, dropped and claimed entries, milestones, ideas and questions are left out, apart from
    the done tasks of group 6. A task in groups 2 to 4 is listed whether or not its dependencies
    are finished.
  - Each task is listed in the first group it fits, in the order above, so no task is in two
    groups: a task given back is group 1 even when it is above the target. Group 6 is not listed
    while `verify = false`, as `check` does not list it (R-VERIFY-2).
  - With `<milestone>` only entries below that milestone, at any depth, are listed; a task that is
    not a milestone is refused (exit 1, `BAD_VALUE`), as for `list --milestone` (R-MILE-3).
  - `target_difficulty` must be one of `difficulties`; anything else is a `todo.toml` error (R-CFG-2).
  - Exit 0 when groups 1 to 4 are empty, 1 otherwise; groups 5 and 6 don't change the exit code.
  - It reads only and takes no lock (R-LOCK-5). `plan --json` (`todo.plan.v1`) carries each group
    as a list; it matches its snapshot.
  - `summary` shows one line with the three counts the planner works down — to split (group 2), to
    detail (group 3) and without a level (group 4) — and the number kept on purpose, within its 40
    lines; the tasks given back are counted on their own line (R-STUCK-1).
- **R-LEVEL-3 COULD** The `final` field keeps a task above the target level on purpose. Splitting is
  the intended way; `final` is the planner's last resort, and it needs a reason.
  - `set <task> --final <reason>` writes `- final: <reason>` (`-` and `@path` work, R-WRITE-12);
    `set --unset final` removes it.
  - Refused (exit 1, `BAD_VALUE`, file byte-identical): an empty reason; a task at or below the
    target level; a milestone, question or idea.
  - `plan` and `summary` count such tasks apart (R-LEVEL-2), so they stop reminding the planner.
  - `check` reports a `final` on a milestone, question or idea, or on a task at or below the target
    level (written by hand, or left after the level was lowered).
  - `show --json` and `schema` list the field; `split` removes it (R-SPLIT-1).

### 5.26 Detail for level 1 — DETAIL

- **R-DETAIL-1 COULD** Three fields carry the detail a weak agent needs, next to `files`
  (R-SCOPE-1), `why` (R-WRITE-17) and `accept`:
  - `steps`: numbered steps, written as indented lines under `- steps:` (format.md §8). `--steps`
    takes text, `-` or `@path` (R-WRITE-12); each non-empty input line is one step; a number such as
    `1.` or `2)` at the start of an input line is removed, because todo numbers the steps itself.
    In `add --from` and `apply`, `"steps"` is a list of strings or one string with line breaks.
  - `read`: the paths the worker should look at but not change, separated by commas, relative to
    the folder of `TODO.md`.
  - `verify`: one command line that checks the task (R-VERIFY-1), kept as given; line breaks become
    spaces (R-EDIT-5).
  - `add`, `set`, `add --from` and `apply` take all three. `set --steps` replaces the whole list;
    `set --unset steps` removes the field with all its lines.
  - The parser reads the numbered lines directly under `- steps:` as the value of `steps`; every
    other indented line stays text, as before. Changes replace, insert or remove whole lines only
    (R-EDIT-1), and the verified write (R-EDIT-7) covers the step lines. LF, CRLF and byte-order-mark
    fixtures read and write back byte-identical.
  - The fields go in the order of format.md §10. `show --json` returns `steps` as a list of strings
    without their numbers, and `read` as a list; `schema` lists the three fields. The merge driver
    treats the list as part of the task block (R-GIT-2).
- **R-DETAIL-2 COULD** A task at or below the target level (`target_difficulty`, by default the
  lowest level) is ready only when its detail is complete. Calling a task level 1 is only a claim;
  todo checks at least that the detail a weak agent needs is there:
  - it has `why`, `accept`, `steps`, `verify` and `files`;
  - `files` has at most `level1_max_files` entries (default 3), and none is a pattern or a folder
    (R-SCOPE-1);
  - every path in `read` exists, as a file or a folder, relative to the folder of `TODO.md`;
  - no open question is about it (a question that isn't done or dropped with `about` naming it,
    R-KIND-2).

  `next` and `list --ready` never hand out or list a task that fails the rule; `claim` of it by ID
  still works. `check` reports each such task that is not finished (open, claimed or blocked) with
  what is missing, as a warning that doesn't change the exit code; a done or dropped task is not
  handed out, so it is not reported. `show --json` carries `ready` (whether `next` could hand the
  task out now) and `missing` (what this rule lacks, empty when complete). Tasks above the target
  level are not affected; `plan` lists the failing ones (R-LEVEL-2).
- **R-DETAIL-3 COULD** `todo brief <task>` prints one work order, so a worker reads one text and
  starts. In this order:
  1. the goals of the milestones above the task, from the top down (R-MILE-4);
  2. the ID, the title and the `why`;
  3. the files to read (`read`);
  4. the files it may change (`files`), with the sentence that no other file may be changed;
  5. the numbered steps;
  6. the task's own notes (from v1.10, GitHub issue 17), newest last, each with its date and agent, so
     a worker sees a hand-over another agent left with `todo note`. The automatic note `added` is left
     out. At most the 10 newest are printed, never shortened, after a line that says how many older
     ones are left out and that `todo show` prints them;
  7. the `verify` command, and whether `done` runs it (`verify_when`, R-VERIFY-1, R-VERIFY-2);
  8. for each dependency that is done, its done note and its commit (a dropped one has neither, so it is left out);
  9. the exact commands to finish — commit only the listed files, then
     `todo done <ID> --commit HEAD --agent <name>` — and to give up —
     `todo stuck <ID> --note "<problem>" --agent <name>` — with the ID and the agent name filled in
     (from `--agent` or `TODO_AGENT`; a placeholder when there is none).

  `next --claim --brief` and `claim --brief` print the same after claiming. `brief` reads only and
  takes no lock (R-LOCK-5). `brief --json` (`todo.brief.v1`) matches its snapshot.

  ```powershell
  todo next --claim --max-difficulty 1 --brief --agent worker-1
  git add -- src/shader.c tests/shader_test.c
  git commit -m "T-021: diffuse term in the C shader"
  todo done T-021 --commit HEAD --agent worker-1
  ```

### 5.27 Splitting — SPLIT

- **R-SPLIT-1 COULD** `todo split <task> --from <file|-> [--goal T]` replaces one task with several
  smaller ones in one step: splitting by hand takes a command per child plus a change of the parent,
  and a crash in between leaves half a split.
  - The children are JSON lines in the shape of `add --from` (R-WRITE-13); they may depend on each
    other with `"@ref"`. Each child is added with `milestone` set to the split task, directly after
    the split task's block, in the given order; a child that names a `milestone` of its own, or a
    `section` (it goes where the split task is), is refused (`BAD_VALUE`), and so is a child that is
    a question or an idea (R-MILE-1). Children follow the rules of `add`, `required_fields` included.
  - In the same write the task becomes `type: milestone`, with `goal` from `--goal`, or else from its
    `accept`; without either the split is refused (exit 1, `MISSING_FIELD`). It loses `difficulty`,
    `files`, `read`, `steps`, `verify`, `final`, `attempts`, `verified` and its claim (`owner`,
    `claimed`, `session`); a blocked task — usually one given back (R-STUCK-1) — becomes open, so its
    children can be handed out (R-MILE-6). Every other line stays, and a note on it names the children
    (`split into T-021, T-022, T-023`, format.md §9).
  - Tasks that depended on the split task still name it, and now wait for the whole milestone
    (R-MILE-6); nothing that depended on it breaks.
  - One locked write with one snapshot, all or nothing: one bad child changes nothing, and the
    file stays byte-identical.
  - Refused (exit 1): a done or dropped task (`BAD_TRANSITION`); a milestone, question or idea
    (`BAD_VALUE`); a task claimed by another agent, unless `--force` (R-CLAIM-3).
  - `--dry-run` prints the diff. The output lists the new IDs.

### 5.28 Verify — VERIFY

Asking a worker whether its test passed relies on the one thing that can't be trusted; todo runs
the check itself.

- **R-VERIFY-1 COULD** todo runs a task's `verify` command and trusts only its exit code.
  - **How it runs.** Outside the write lock (R-LOCK-4), in the folder of `TODO.md`; when the command
    is given in a linked worktree (R-FIND-5), in the matching folder of that worktree, so the check
    sees the worker's own checkout. Through `verify_shell` (default `pwsh -NoProfile
    -NonInteractive -Command`, else `powershell.exe` with the same arguments, on Windows; `sh -c`
    elsewhere), with the `verify` line as the last argument and standard input closed. After
    `verify_timeout_seconds` (default 300) the command and the processes it started are stopped, and
    the check counts as failed. Exit 0 passes; anything else fails. A timeout's last line is
    `timed out after <N> seconds`. The processes are stopped as a whole: on Unix the shell leads its
    own process group, which `killpg` ends; on Windows the shell is in a Job Object that kills its
    processes when it closes. The same happens when the shell ends normally, so a check leaves no
    process behind (T-172).
  - **Environment.** The command starts in the folder of the worktree that holds the task (see
    above) with todo's own environment variables, unchanged: nothing is added, removed or
    replaced, `VIRTUAL_ENV`, `PATH` and `UV_*` included, and the shell is started without its
    profile (`pwsh -NoProfile`). So a check sees what the process that started `todo` sees, which
    can differ from an interactive shell of the same user (GitHub issue 2, T-297). A test pins it.
  - **Output.** Standard output and standard error are captured and saved in full in the state
    folder (`verify/<ID>.log`, §7, replaced by each run); they never reach todo's own standard
    output, so `--json` stays one object (R-OUT-1). On a failure the text output shows the last
    lines on standard error; the JSON carries the exit code, the last line and the path of the log.
  - **Mode `done`** (`verify_when = "done"`, the default). `done` runs the command before taking the
    lock. A pass marks the task done and writes `- verified: <date>`. A failure refuses `done` (exit 1,
    `VERIFY_FAILED`): the task stays claimed, `attempts` is raised by one, and the note
    `verify failed — <last line of the output>` is added, in one write. When the failures since the
    task last went back to work (the latest `unblocked`, `reopened` or `stuck` note, or else since it
    was added) reach `verify_attempts` (default 3), that failure gives the task back as `stuck` does
    (R-STUCK-1), with the note `stuck — verify failed <N> times: <last line>` instead, and `attempts`
    raised once; that refusal also exits 1 with `VERIFY_FAILED`. A `done` that the rules refuse
    (R-WRITE-9) is refused before the command runs.
  - **Mode `wave`** is R-VERIFY-2.
  - **In both modes.** `todo verify <task>` runs the one command and changes nothing in `TODO.md`
    (exit 0 pass, 1 `VERIFY_FAILED`). `done --no-verify` needs `--force` and adds the note
    `forced done without verify`. `verify = false` turns running off: `done` finishes without
    running anything and writes no `verified`, and `todo verify` exits 5 with `VERIFY_NOT_RUN`. A
    command that cannot be started (the shell is missing) is not a failure: `done` and `verify` exit 5
    with `VERIFY_NOT_RUN`, nothing is written, and `attempts` doesn't change. A task without `verify`
    behaves as before v0.8. `reopen` removes `verified` (R-WRITE-10); `set`, `--unset` included,
    cannot write `verified` or `attempts` (R-WRITE-8). `done --no-verify` without `--force` is
    refused with `USAGE` (exit 2). `apply`'s `done` runs the `verify` command of each done task
    before the lock is taken, as `done` does (R-LOCK-4). A failing check, or one that cannot start,
    refuses the whole batch with the same code as `done`, and nothing is written, not even the
    attempt that `done` would record. With `verify_when = "wave"` or `verify = false` nothing runs.
  - `check` and `plan` list done tasks with a `verify` command and no `verified` line (R-CHECK-1,
    R-LEVEL-2). `check` does not list them while `verify = false`, since no check can pass then.
  - Tests use a command that passes, one that fails and one that outlives a short timeout, in each
    mode.
- **R-VERIFY-2 COULD** Wave mode (`verify_when = "wave"`). In a compiled project one worker's
  half-finished edit breaks the build for every other worker's check, so the planner checks all
  tasks when the wave is finished instead.
  - `done` doesn't run the command; the task is done without `verified`.
  - `todo verify --wave` runs the command of every done task in `TODO.md` that has `verify` and no
    `verified`, one after another in file order. After each command its result is written under the
    lock in its own write, so a crash keeps the results so far. A pass writes `verified`. A failure
    reopens the task and gives it back as `stuck` does: status blocked, no owner, the `verified` and
    `by` lines removed, `attempts` raised by one, and the note
    `stuck — verify failed after done: <last line of the output>`.
  - It prints the tasks that passed, the tasks that failed and the tasks given back; exit 0 only when
    all passed, 1 otherwise.
  - It refuses to start while any task is claimed (exit 1, `ALREADY_CLAIMED`, listing them), since
    a worker may still be editing; `--force` runs anyway.
  - It works in mode `done` as well, for tasks finished before v0.8, with `--no-verify`, or while
    `verify = false` was set; with `verify = false` it exits 5 with `VERIFY_NOT_RUN`.

  ```powershell
  todo verify --wave --agent planner
  ```

- **R-VERIFY-3 COULD** From v1.2 the output says what happened to a task's check, so a check that
  did not run is never read as a pass.
  - After `<ID>: done ok`, `done` prints one line about the check of a task that has a `verify`
    command, and `done --json` carries the same state as `check` in `data`, next to the task:

    | What happened | Text line | `check` |
    |---|---|---|
    | the command ran and passed | `verify: passed` | `"passed"` |
    | `verify_when = "wave"`: it runs later | `verify: not run yet (todo verify --wave runs it)` | `"waiting"` |
    | `verify = false` | `verify: not run (verify = false in todo.toml)` | `"off"` |
    | `done --no-verify --force` | `verify: skipped (--no-verify)` | `"skipped"` |
    | `done --defer-verify` (from v1.4, R-VERIFY-4) | `verify: deferred (todo verify --wave runs it)` | `"deferred"` |
    | a hand check (from v1.7, R-VERIFY-7) | `verify: manual (a hand check, not run)` | `"manual"` |
    | the task has no `verify` command | no line | `"none"` |

    `--no-verify` counts first, then `verify = false`, then the mode, then `--defer-verify`. A check that failed or could
    not start refuses `done` as before (`VERIFY_FAILED`, `VERIFY_NOT_RUN`, R-VERIFY-1), so it has
    no line here.
  - `verify --wave --json`: each object of `failed` also carries `timed_out`, as the
    `VERIFY_FAILED` error does (R-VERIFY-1), so a check that was stopped is told apart from one
    that failed.
  - Nothing changes in `TODO.md`: the `verified` line stays the one record of a pass, and `check`
    and `plan` still list done tasks that have a `verify` command and no `verified` line
    (R-VERIFY-2). `drop` and the operations of `apply` print what they printed before.
  - A test covers each of the five cases, in text and in JSON.

- **R-VERIFY-4 COULD** From v1.4 a task can be finished with its check left for later, without
  `--force` (GitHub issue 2). A workflow that forbids running tests at the moment of `done` (the
  CODE phase of `phase`) had only `--no-verify --force`, which also overrides another agent's claim
  and the file-scope checks.
  - `done <task> --defer-verify`, or `TODO_DEFER_VERIFY=1` (`1`, `true` or `yes`) in the
    environment for every `done`, finishes the task without running its `verify` command and
    without `--force`. All other rules (R-WRITE-9, R-SCOPE-2, R-SCOPE-3) still apply.
  - It writes no `verified` line and adds the note `verify deferred`. So the check is still owed:
    `check` and `plan` list the task, and `todo verify --wave` runs it later and records the result
    (R-VERIFY-2). The flag conflicts with `--no-verify` (exit 2, `USAGE`).
  - It changes nothing where no command would have run: a task without `verify`, `verify = false`
    and `verify_when = "wave"` behave as before, and `--no-verify --force` is unchanged.
  - A test covers the flag, the environment variable, the JSON `check`, the later wave check and
    the conflict.

- **R-VERIFY-7 COULD** From v1.7 a `verify` line that is a hand check is recorded, never run (GitHub
  issue 6). `done` ran `Manual on the installed app` in a shell, which failed with "not recognized",
  and a wave gave the task back as stuck.
  - A line is a hand check when it starts with `manual` in any case and the next character is not a
    letter, a digit or `_`: `Manual on the app`, `manual: follow the steps` and `MANUAL` are,
    `manualtest.sh` is not.
  - `done` on such a task runs no command, adds the note `manual check, confirmed by <agent>`, writes
    no `verified` line, and reports `check: "manual"` (text `verify: manual (a hand check, not run)`,
    R-VERIFY-3). `--no-verify`, `verify = false` and `--force` rules are unchanged; a hand check
    takes the place of `verify_when = "wave"` and `--defer-verify` for that task.
  - `verify --wave` and `verify --retry-given-back` never run it and never give it back. They list
    such tasks (text `manual (hand check, not run): T-1, T-2`; JSON `data.manual`, left out when
    empty). `verify <task>` on it exits 5 (`VERIFY_NOT_RUN`) and says it is a hand check. `plan`
    and `check` do not count it as a check that is still owed.
  - A test covers the three spellings, the near miss, the wave and the single check.

- **R-VERIFY-8 COULD** From v1.7 `done` stops before it runs a `verify` line that builds or installs
  (GitHub issue 7). A line `pnpm build:custom; manual live checklist` started a release build of
  about 18 minutes inside a plain "close this task".
  - `todo.toml` has `verify_refuse`, a list of texts (default in the table of §5.14); a line that
    contains one of them in any case matches. An empty list switches the refusal off. A hand check
    (R-VERIFY-7) never matches.
  - `done` on a matching line is refused before any command runs with `VERIFY_TOO_LONG` (exit 1,
    detail `pattern`). The message names the pattern and offers `--allow-long-verify` (run it),
    `--defer-verify` (R-VERIFY-4) and `--no-verify --force`. Nothing is written.
  - `check` warns, without changing its exit code, about each unfinished task whose `verify` line
    matches. `verify` and `verify --wave` are not changed: they run what they are asked to run.
  - The timeout the issue asks for already exists: `verify_timeout_seconds` (default 300).
  - A test covers the refusal, `--allow-long-verify`, `--defer-verify`, an empty list, a custom
    pattern and the `check` warning.

- **R-VERIFY-9 COULD** From v1.9 a wave runs each distinct check once, can run several at once, and
  says how long each took (GitHub issue 16). 20 deferred checks, many of them the same command, took
  about 25 minutes one after another.
  - `verify --wave` and `verify --retry-given-back` group the tasks they run by their `verify`
    command, compared after trimming, letter for letter. Every check of a run starts in the same
    folder (R-VERIFY-1), so the same text is the same check. Each distinct command runs once, in the
    order of its first task, and its result counts for every task of the group: each task gets its
    own write, as before (a pass writes `verified`, or makes a given-back task done again; a failure
    of `--wave` gives each task back).
  - The output of the run goes to the log of the group's first task (`verify/<ID>.log`), and each
    other task of the group gets a copy of that log.
  - After each run, the text output prints one line: `T-001, T-004: passed in 41.2 s`,
    `T-002: failed in 3.1 s` or `T-003: timed out after 300 s`. The lines come as the runs end,
    before the summary lines, which stay in file order. The summary's first line names both
    numbers: `checked 20 done task(s) with 12 command(s)`. `--json` adds `runs` to `data`: one
    object per command run, with `tasks` (the IDs), `command`, `passed` (bool) and `seconds`
    (a number, one decimal). `checked` still counts tasks.
  - `--jobs <N>` (N at least 1), or `verify_jobs` in `todo.toml` (default 1), runs at most N
    distinct commands at once; `--jobs` wins over the setting. Each result is written under the lock
    as soon as its run ends, so a crash keeps the results so far. Commands that share a build folder
    (two `cargo test` runs) wait for each other there, so N mainly helps other checks; the help says
    so. `--jobs 0` is a usage error (exit 2).
  - Not done: counting a check as passed because a broader command passed (the issue's third
    proposal). todo cannot tell whether one command covers another; `verify --mark-verified --only
    <IDS> --note <why>` (R-VERIFY-6) records such a judgement by a person or the planner.
  - Tests: two tasks with one command run it once (a counter file shows one run) and both get
    `verified`; a failing shared command gives both back; the logs; the per-run lines and `runs`;
    `--jobs 2` with two commands that each wait for the other's marker file finishes only because
    they run at once; `verify_jobs`; `--jobs 0`.

- **R-VERIFY-5 COULD** From v1.5 tasks that a failed check gave back are found and closed in bulk
  (GitHub issue 4); each needed four commands before.
  - The give-back note of `verify --wave` keeps the last three non-empty lines of the output, joined
    with ` | ` and cut to 300 characters, instead of one line: `stuck — verify failed after done:
    <last lines>`. A test runner prints its error near the end, and one line was often only a path.
    The full output stays in `verify/<ID>.log`; JSON `last_line` is unchanged.
  - `list --given-back` keeps the blocked tasks whose latest block note is a `stuck — verify failed
    …` note (a wave give-back, or `done` after `verify_attempts` failures).
  - `verify --retry-given-back` runs the current `verify` command of each such task, one after
    another, outside the lock. A pass makes the task `done` again with its recorded commit (no
    `--commit`, no `--force`), owned by the calling agent, with a `verified` line and the note
    `done — verify passed again after give-back`; a failure changes nothing. It prints and returns
    what `verify --wave` does (`checked`, `passed`, `failed`; `given_back` stays empty), exits 1 when
    any check failed, and refuses while a task is claimed unless `--force` is given. It conflicts
    with `--wave` and with a task ID.
  - A test covers the note, the list filter, a failing retry (nothing written) and a passing one.

- **R-VERIFY-6 COULD** From v1.6 a wave can be limited, and old tasks can be taken out of it
  (GitHub issue 5). In a repository that used todo before it used `verify --wave`, the wave held
  hundreds of tasks finished long before; running them took hours and reopened old work whose
  `verify` lines were notes or pointed to folders that are gone.
  - `verify --wave --only <IDS>` (IDs comma-separated, or the flag repeated; the same IDs as
    everywhere) and `verify --retry-given-back --only <IDS>` touch only those tasks. A task outside
    the list is never run, reopened or given back. An unknown ID is refused (`NOT_FOUND`) before
    anything runs.
  - With `--only`, `ALREADY_CLAIMED` refuses the run only when a listed task is claimed; a claim on
    another task does not. Without `--only` the rule of R-VERIFY-2 is unchanged.
  - `--dry-run` with `--wave` or `--retry-given-back` lists the tasks that would run (JSON
    `dry_run: true`, `would_check`), runs nothing and writes nothing.
  - `verify --mark-verified --before <TASK> --note <TEXT>` (or `--only <IDS>`) writes the
    `verified` line on each done task that has a `verify` command and no `verified` line, and adds the note
    `verified — marked without running: <TEXT>`; no command runs. `--before` takes the tasks whose
    number is lower than the named task's. It needs `--before` or `--only`, and a non-empty `--note`
    (`USAGE` otherwise), so it never marks every task by accident. `--dry-run` lists them as
    `would_mark`. JSON `data.marked` lists the IDs.
  - A test covers `--only` with the dry run, the claim rule, an unknown ID and the marking.

### 5.29 Giving a task back — STUCK

- **R-STUCK-1 COULD** `todo stuck <task> --note <problem>` gives a task back to the planner. A weak
  agent that cannot finish must have a clean way out, and the planner must learn what went wrong.
  - In one write it sets the task to blocked, removes the owner, the claim time and the session, adds
    the note `stuck — <problem>`, and raises `attempts` by one (written as `- attempts: 1` the first
    time). The level is not changed.
  - The note is required (exit 2, `USAGE`, without it). Only a claimed task can be given back
    (R-WRITE-9: anything else is refused, exit 1, `BAD_TRANSITION`); only its owner may do it,
    others need `--force` (R-CLAIM-3).
  - A task is *given back* when it is blocked and its latest note of the kinds `blocked — …` and
    `stuck — …` is a `stuck — …` note; that problem is its reason in `summary`, `check`, `plan` and
    the report. Such a task is never handed out by `next` until the planner runs `unblock` (which
    makes it open, since it has no owner) or `split` (R-SPLIT-1) on it.
  - `summary` counts the tasks given back and lists them with their problem (R-READ-5); `plan`
    lists them first (R-LEVEL-2).
  - A test covers each case and each refusal.

### 5.30 File scopes — SCOPE

Worktrees per agent cost disk space and a serial merge; file scopes let every worker work in the
same checkout.

- **R-SCOPE-1 COULD** A task's `files` field is the list of what it may change, and `next` never hands
  out tasks that share a file.
  - `files` is a comma-separated list of paths, folders (ending in `/`) and patterns with `*`,
    relative to the folder of `TODO.md` (format.md §19). `/` and `\` are the same; case is ignored on
    Windows. A trailing `:<line>` (as `scan` writes, R-DISC-1) is ignored when comparing.
  - Two tasks overlap when an entry of one equals an entry of the other, lies under a folder of the
    other, or can match a pattern of the other. Two patterns overlap unless their fixed parts (the
    text before the first `*`) differ before either ends, so todo errs towards overlap.
  - From v1.8.1 (GitHub issue 14) an entry without a trailing `/` and without `*` may name a folder,
    so it also covers what lies below it: `src/host` covers `src/host/a.rs`. Two tasks with
    `src/host` and `src/host/a.rs`, `src/host/` or `src/host/*.rs` overlap; a path overlaps a
    pattern that can match it or a path below it. Nothing on disk is read for this: a file can't
    also be a folder, so whatever lies below the entry proves that it is one. A changed file
    (R-SCOPE-2) is only ever a file: it lies below an entry, never the other way round.
  - From v1.8.1 `add` and `set` (when it writes `files`) warn about each entry they write, and
    `check` about each entry of an unfinished task, that names an existing folder without the
    trailing `/`:
    `T-005: files: "src/host" is a folder; write it as "src/host/"`. The entry is kept as written,
    and the warning never changes the exit code. `add` and `set` give it before the result, so a
    `--json` envelope carries it in `warnings`.
  - From v1.9 (GitHub issue 15) the same commands warn, in the same way, about an entry that is a
    remark, not a path: it ends in `)`, holds ` (`, and nothing by that name exists:
    `T-005: files: "bindings.ts (generated)" is not a path; write it as "bindings.ts"` (the text
    before the last ` (`). Such an entry never matches a changed file.
  - A task *holds* its files while it is claimed, or blocked with an owner, and its claim is not
    stale (R-CLAIM-4). `next` and `next --claim` skip a ready task that overlaps a task another agent
    holds. `claim <task>` on such a task is refused (exit 1, `FILES_BUSY`) naming the task in the
    way, unless `--force`, which adds a note (format.md §9). A task without `files` is handed out as
    before v0.8 and holds nothing.
  - From v1.8 (GitHub issue 11) the refusal says how to free the files of a blocked task in the way:
    `T-005 (blocked, owned by bob; if nobody works on it, todo release T-005 --force frees its
    files)`. A blocked task with an owner keeps holding its files, since its owner may have unfinished
    edits in them; `block --release` (R-WRITE-5) postpones a task without holding them.
  - `list --ready` marks tasks held back for this reason; `show --json` lists the overlapping tasks
    held by others (`files_busy`).
  - Locking: 10 parallel `next --claim` on tasks that pairwise share files hand out tasks that never
    overlap (TEST-5).
  - `check` reports an entry that is absolute or leaves the folder of `TODO.md` (`..`).
- **R-SCOPE-2 COULD** `done` checks that the commit stayed inside the task's files: in one shared
  checkout a worker that edits a file outside its task breaks another worker's task without anyone
  noticing.
  - `done --commit` on a task with `files` asks git, before the lock is taken, which files each
    given commit changed (both paths of a rename; a merge commit against its first parent), and
    compares them with the task's entries, as paths relative to the folder of `TODO.md`. A file
    outside them refuses `done` (exit 1, `OUT_OF_SCOPE`), naming the files. `TODO.md` and the
    archive file are always allowed.
  - A `done` operation of `apply` is checked the same way, for each of its commits, and one
    refusal refuses the whole batch and writes nothing (R-WRITE-15). A commit that git does not
    know is refused (`BAD_VALUE`) by `done` and by `apply` alike.
  - The order with the `verify` command (R-VERIFY-1): the commit scope is checked first, and only
    then does the command run. A commit outside the files, or a missing commit, runs no command in
    `done` or in `apply`; the check is repeated under the lock with the document read there.
  - `--force` overrides the file check and adds the note `forced done outside files: <files>` (a long
    list is shortened, R-SCOPE-10). It does not override the `--commit` rule below.
  - A task at or below the target level that has `files` cannot be finished without `--commit`
    while git is available (exit 1, `MISSING_FIELD`, naming `--commit HEAD`).
  - git is available when it is on `PATH` and the folder of `TODO.md` is inside a repository. A
    task without `files`, or a folder where git isn't available (NFR-5), behaves as before v0.8.
  - Tests use a temporary repository with one commit inside the scope and one outside.
- **R-SCOPE-4 COULD** From v1.7 a `files` line that says the task has no files is read that way
  (GitHub issue 8). A hand step with `files: none (hand step in the installed app)` was read as a
  file list and `done` demanded `--commit`.
  - `none`, `-`, `—` and `–`, and `none` followed by a space, `(` or `:` and a remark, in any case,
    mean no files. `none.rs`, `none, src/a.rs` and `src/none` are file lists.
  - Such a task holds no files (`next` and `waves` never hold another task back for it), needs no
    `--commit`, and `done` runs no check of the commit against its files (R-SCOPE-2, R-SCOPE-3).
    `show` and the report print the line as written.
  - A test covers the four spellings, and a real file list that still needs the commit.

- **R-SCOPE-3 COULD** From v1.2, `done --commit` checks that the commit holds the task's files as
  they are on disk. The `verify` command runs on the files on disk (R-VERIFY-1), so a worker that
  commits and then changes a file again, or forgets to add a new file, would otherwise record a
  commit that was never checked.
  - It applies when the task has `files`, `--commit` is given and git is available (as in
    R-SCOPE-2): in both verify modes, with `verify = false`, and for a task without a `verify`
    command.
  - todo asks git, before the lock is taken and in the folder where the `verify` command runs
    (R-VERIFY-1), which files differ between the commit and that folder (`git diff` against the
    commit, renames off) and which files are new and not ignored
    (`git ls-files --others --exclude-standard`). Those of them that lie inside the task's `files`,
    compared as R-SCOPE-2 compares paths, are the task's uncommitted changes. `TODO.md` and the
    archive file never count.
  - One such file refuses `done` (exit 1, `UNCOMMITTED_CHANGES`). The message names the files and
    says to commit them and run `done --commit HEAD` again; the JSON error lists them as
    `files_uncommitted`. Nothing is written, and `attempts` doesn't change.
  - The order: the commit scope (R-SCOPE-2), then this check, then the `verify` command, so a
    refusal runs no command. After the command passed, `done` asks git once more, and that answer
    is checked under the lock with the document read there, so a file that changed while the check
    ran is caught as well.
  - A later commit that changed one of the task's files is caught the same way: the folder then
    differs from the commit that was named.
  - `--force` overrides the check and adds the note
    `forced done with uncommitted changes: <files>` (format.md §9).
  - A `done` operation of `apply` is checked the same way, once, before any `verify` command of
    the batch runs; one refusal refuses the whole batch and writes nothing (R-WRITE-15).
  - A task without `files`, a `done` without `--commit`, and a folder where git isn't available
    (NFR-5) behave as before v1.2.
  - Tests use a temporary repository: a clean folder, a changed file, a new file that was not
    added, a change outside the task's files, a change in `TODO.md`, a change that the `verify`
    command itself makes, a later commit, `--force`, wave mode, and `apply`.
- **R-SCOPE-5 COULD** From v1.9 a project can name files that every task may touch at the same
  time (GitHub issue 15). A registration file such as `lib.rs` or a message catalog is in many
  tasks' `files`; each worker has its own worktree, and git merges the one-line changes, but every
  second claim was refused and the worker waited for the orchestrator.
  - `shared_files` in `todo.toml` is a list of entries written as in `files` (format.md §19):
    paths, folders and patterns. An entry that is absolute or leaves the folder of `TODO.md` is a
    `todo.toml` error.
  - An entry of a task's `files` that lies within a shared entry (it is equal to it, lies below it,
    or is a path the shared pattern matches) is left out when todo decides whether two tasks share
    files: `next`, `next --claim`, `claim`, `list --ready`, `show --json` (`files_busy`), `summary`
    and the lanes of `waves`. It stays in `files`: `done --commit` still needs it listed
    (R-SCOPE-2).
  - A claim whose task overlaps tasks that other agents hold only through shared entries succeeds,
    with the note `claimed beside T-005, T-007 (shared files)`, so the orchestrator can expect the
    merge. A real overlap outside them is refused as before.
  - Not done: a `--share` flag on `claim`. Workers would pass it every time, and it would stop
    protecting anything; the list is the project's decision, kept in one place.
- **R-SCOPE-6 COULD** From v1.9 a task's agent can add a file it must change to the task's `files`
  without waiting for the planner (GitHub issue 15), while files another agent holds stay protected.
  - `set <task> --add-files <entries> --note <why>` adds the entries (separated by commas, as in
    `files`) after the ones the task has, keeps those as written, and skips an entry the task
    already lists (compared as `files` entries are). It writes the note
    `files added: <entries> — <why>` in the same write. A task without `files`, or whose `files` says
    `none`, gets the entries as its value.
  - From v1.12 (GitHub issue 22) nothing given with it is lost when the task already lists every entry:
    `files` stays as it is, the note `files already listed: <entries> — <why>` is written, and so are
    the other changes of the same command (`--priority` and so on). Before, all of them were dropped
    with exit 0. `--json` then has the task, as for every other `set`. An `--add-files` that names no
    entry (`" , "`) is a usage error (exit 2).
  - `--note` is required with `--add-files`, and `--add-files` cannot be combined with `--files` or
    `--unset files` (usage errors, exit 2).
  - An entry that overlaps the files of a task another agent holds (R-SCOPE-1, after
    `shared_files`) refuses the change with `FILES_BUSY` (exit 1, nothing written), naming the tasks
    as `claim` does: `task T-004 cannot add src/lib.rs: T-002 (claimed by bob) holds it; pass
    --force to add it anyway`. With `--force` the note ends in `(forced: files held by T-002)`.
  - Who may run it is as for any `set` (R-CLAIM-3): the owner needs no `--force`.
  - The worker rules (`todo help worker`) name the command for a neighbouring file that must change.
- **R-SCOPE-7 COULD** From v1.11 `done --commit HEAD` refuses another task's commit. Workers that
  share one checkout move `HEAD` for each other, so `HEAD` can be the commit another worker just made.
  - A commit belongs to the tasks its subject starts with: the IDs before the first `:`, separated by
    commas (`T-021: …`, `T-021, T-022: …`). A subject without them belongs to no task.
  - When `HEAD` belongs to other tasks only, and one of the 50 newest commits belongs to this task,
    `done` is refused (exit 1, `BAD_VALUE`) before any command runs and nothing is written. The
    message names the commit at `HEAD` and the newest commit of this task, with the option to pass:
    `--commit <hash>`. The JSON error has them as `head_commit` and `own_commit`.
  - Not refused: a commit named by its hash (also the one at `HEAD`), `--force`, a milestone, a `HEAD`
    whose subject names no task, and a task that has no commit of its own yet.
  - `apply` is not checked: its batches come from the planner, who names each commit.
- **R-SCOPE-8 COULD** From v1.12 a task can record several commits (GitHub issue 23), for example the fix
  and a file that came later. `--commit` took one, so the task kept only the last of them.
  - `done --commit` and `set --commit` may be given several times, and each may hold several names
    separated by commas; the `commit` of a `done` operation of `apply` may hold several names too. Each
    name is resolved as before (R-WRITE-4), a commit named twice counts once, and one that git doesn't
    know refuses the command. The `commit` field gets all of them in the order given, separated by `, `
    (format.md §8).
  - R-SCOPE-2 compares the files of all the commits together with the task's `files`.
  - R-SCOPE-3 compares the folder with the newest of them: a commit that another named commit already
    contains is left out (`git merge-base --independent`). When several are left, because they lie on
    different branches, a file counts as held when one of them holds it as it is on disk.
  - `by` (R-WRITE-16) is the author of the first commit named. R-SCOPE-7 applies when one of the names is
    `HEAD`. A task that already has these commits, in any order, is not checked again (R-WRITE-21).
  - The refusal of R-SCOPE-3 tells two cases apart. A file that differs from `HEAD` too has uncommitted
    changes, and the message stays as it was. A file that is as `HEAD` holds it was changed by a later
    commit, and the message names the newest one:
    `T-002 has files that a later commit changed: b.txt (9cc2ad2); if that commit belongs to T-002, name it too with a second --commit, or pass --force to finish it anyway`.
    When both happen, the message has both parts. The code stays `UNCOMMITTED_CHANGES`,
    `files_uncommitted` still lists every file, and `later_commits` lists the second kind as
    `{"file": "b.txt", "commit": "9cc2ad2"}`; the key is left out when there are none.
  - With `--force` the note of the second case is `forced done with files changed in later commits:
    b.txt (9cc2ad2)`; with both cases it is one note, the two texts joined by `; `.
- **R-SCOPE-9 COULD** From v1.12 `done` finishes several tasks that share a commit (GitHub issue 19).
  Before, each task first needed the files of all the others in its `files`, which then no longer said
  what the task touched.
  - `done T-001 T-002 T-003 --commit HEAD [--note T]` finishes all of them or none, in one write with
    one snapshot. No extra option is needed: naming several tasks says that they share the commit.
    Without `--commit` it is a usage error (exit 2), and so is a task named twice. An entry that is not
    a task (a milestone, a question, an idea) is refused (`BAD_VALUE`, exit 1); it is finished alone.
  - Each task is checked as `done` checks one: its status, its owner and its `verify` line. The files of
    the commit are compared with the `files` of all the tasks together, and each task's `files` stays as
    it is. A file outside all of them refuses the command (`OUT_OF_SCOPE`); with `--force` each task
    gets the usual note. When one of the tasks has no `files` line the comparison is left out, as it is
    for that task alone (R-SCOPE-2). R-SCOPE-3 is checked for each task with its own `files`.
  - `--commit HEAD` is refused by R-SCOPE-7 only when it would be refused for every one of the tasks.
  - The `verify` commands run before the write, each distinct command once. When one fails, nothing is
    written, `attempts` doesn't change, and the error names the tasks with that command.
  - The note of each task names the others: `done — <note> (commit shared with T-002, T-003)`, and
    without `--note` `done — commit shared with T-002, T-003`.
  - The text output has the lines of `done` for each task, then the tasks that became ready and the
    milestones that can be closed. `--json` has `data` as `{"tasks": [...]}`, each with its `check`, and
    `newly_ready` and `ready_to_close` next to `tasks`. One task keeps the output it had.
- **R-SCOPE-10 COULD** From v1.12 a long list of files is shortened (GitHub issue 20). On one real list 325
  notes `forced done outside files` took up to 28 KB each, and every `show` printed them again; git has
  the same list.
  - In the refusals and the `--force` notes of R-SCOPE-2 and R-SCOPE-3 up to 5 files are named as before.
    More become a count by top folder, the largest first, at most five folders:
    `61 files in 08ca7bd (crates/ 38, src/ 15, tests/ 6, ./ 2)`; `./` stands for files next to `TODO.md`,
    and the folders left out are one last part, `4 in other folders`. The commits are named only for
    R-SCOPE-2, whose files `git show --stat <commit>` lists. The JSON error always has every file.
  - The refusal of R-SCOPE-2 also names the way without `--force`: `add them with todo set T-002
    --add-files <files> --note <why>`.
  - Notes written earlier stay as they are, since notes are never rewritten (R-EDIT-1).
- **R-SCOPE-11 COULD** From v1.12 a project can name files that every commit may change (GitHub issue 21),
  such as the folder of a decision log that is committed with the work. No task lists them, so they
  pushed agents towards `--force`, which switches the check off for the real files too.
  - `always_in_scope` in `todo.toml` is a list of entries written as in `files`; an entry that is
    absolute or leaves the folder of `TODO.md` is a `todo.toml` error. The files it covers never count
    as outside a task's files, for `done`, `set --commit` and `apply` (R-SCOPE-2), just as `TODO.md` and
    the archive file.
  - The default is `["DOSSIER/"]`, the folder of the `dossier` tool; a project without such a folder
    notices nothing. A list in `todo.toml` replaces it, and `[]` allows only `TODO.md` and the archive.
  - It changes nothing else: a task that lists such a file in its own `files` must still have it
    committed (R-SCOPE-3), and tasks that list it still share it (R-SCOPE-1, R-SCOPE-5).

### 5.31 Waves — WAVE

- **R-WAVE-1 COULD** `todo waves [<milestone>]` shows how much work can run in parallel. The number
  of waves is the fewest rounds the work needs however many workers are started, so it is the
  number the planner should shrink.
  - It groups the unfinished tasks (open, claimed, and not given back): wave 1 is every task ready
    now (claimed tasks included, as running); wave n is what becomes ready when the waves before it
    are done. Readiness uses each task's dependencies and those inherited from the milestones above
    it (R-DEP-1, R-MILE-6). A task without a level is held back with its reason, as `next` holds it
    back (R-LEVEL-1). A task at the lowest level that lacks detail (R-DETAIL-2) is placed by its
    dependencies and marked.
  - Inside a wave, tasks that overlap (R-SCOPE-1) form one lane, because they must run one after
    another.
  - It prints the number of waves, the size of each (tasks and lanes), the largest number of
    workers useful at once (the most lanes in any wave), and the longest dependency chain, task by
    task.
  - Tasks that wait on a missing ID or sit in a cycle (R-DEP-3), blocked tasks, and tasks below a
    milestone that is blocked, done or dropped (R-MILE-6, the rule `next` uses) are listed apart,
    each with its reason. The milestone named in the reason is the nearest one that holds the task
    back.
  - With `<milestone>`, only the tasks below it, at any depth; a task that is not a milestone is
    refused (exit 1, `BAD_VALUE`).
  - It reads only and takes no lock. `waves --json` (`todo.waves.v1`) matches its snapshot.

---

## 6. Commands at a glance

| Command | What it does | Kind | Priority |
|---|---|---|---|
| `list`, `show`, `next` | read tasks; `next --claim` also claims | read | MUST |
| `add`, `claim`, `release`, `done`, `drop`, `block`, `unblock`, `note`, `set` | change tasks | write | MUST |
| `lock`, `unlock`, `status` | 10-minute lease for hand edits; lock and lease status | lease | MUST |
| `help`, `--version` | help, agent rules, version | — | MUST |
| `where`, `summary`, `check`, `history`, `diff` | file in use, overview, problems, snapshots | read | SHOULD |
| `reopen`, `move`, `ask`, `answer`, `restore`, `archive`, `release --stale/--all`, `add --from` | more changes | write | SHOULD |
| `init`, `agents install`, `agents check` | set up a project | setup | SHOULD |
| `search`, `log` | find text, task history | read | COULD |
| `apply`, `check --fix` | batch changes, repairs | write | COULD |
| `edit` | lease plus editor | lease | COULD |
| `hooks install`, `hooks uninstall`, `guard`, `skill install` | Claude Code extras | setup | COULD |
| `import --from checkbox` | convert a Markdown checkbox list | write | COULD |
| `completions <shell>` | tab-completion script | — | COULD |
| `align` | compare tasks with git history | read | COULD |
| `merge-driver install`, `merge-driver uninstall`, `merge-driver run` | git merge driver for `TODO.md` | setup | COULD |
| `scan`, `scan --add` | find `TODO:` comments in code | read / write | COULD |
| `schema` | machine-readable description of the tool | read | COULD |
| `tree` | the milestone tree with progress | read | COULD |
| `drop --tree` | drop a milestone and everything unfinished below it | write | COULD |
| `idea`, `promote` | record an idea; turn it into a task | write | COULD |
| `migrate` | move `TODO.md` to the current format; update the rules block, skill and hooks | write / setup | COULD |
| `help update` | how to update the todo executable | — | COULD |
| `report --html`, `report --html --all` | the HTML page for people, for one project or all registered ones | read | COULD |
| `project add`, `project remove`, `project list`, `overview` | the per-user project register and an overview of it | register | COULD |
| `plan` | what the planner still has to give back, split, detail or rate | read | COULD |
| `set --final` | keep a task above the target level on purpose | write | COULD |
| `brief`, `next --claim --brief`, `claim --brief` | one work order for the worker | read / write | COULD |
| `split` | turn a task into a milestone with child tasks | write | COULD |
| `verify`, `verify --wave` | run a task's check, or the checks of a finished wave | read / write | COULD |
| `stuck` | give a task back to the planner with the problem | write | COULD |
| `waves` | how much can run in parallel, and the longest chain | read | COULD |
| `help worker`, `help planner` | the rules of each role | — | MUST |

Options used by many commands: `--file`, `--json`, `--agent`, `--dry-run` (write commands), `--yes`
(bulk commands), `--force` (where allowed).

---

## 7. State folder

```
<state folder>/            (R-HIST-1)
  write.lock               target of the operating-system lock; stays empty
  holder.json              who holds the write lock: agent, command, process ID, start time
  lease.json               the manual lease: agent, start, expiry
  ids.json                 highest ID number ever given out
  last-write.json          size, modification time and hash after the tool's last write
  history/index.jsonl      one line per snapshot
  history/000001.md …      snapshots
  journal.jsonl            (COULD, R-HIST-4)
  report.html              the HTML report, when built (R-REPORT-1)
  verify/T-012.log …       full output of the latest verify run per task (R-VERIFY-1)
```

The one per-user folder (D11), outside every project:

```
%LOCALAPPDATA%\todo\       ($XDG_DATA_HOME/todo/ or ~/.local/share/todo/ on Linux; R-PROJ-1)
  projects.json            the project register
  projects.json.lock       target of the register's operating-system lock; stays empty
  report-all.html          the report for all projects, when built (R-REPORT-2)
```

With `TODO_REGISTER`, the lock and `report-all.html` sit next to the file it names.

---

## 8. Non-functional requirements — NFR

- **NFR-1 MUST** One `todo.exe` for Windows 10/11 x64 with the C runtime linked in: no runtime to
  install, no administrator rights, runs from any folder on `PATH`.
- **NFR-2 MUST** The code also builds and passes its tests on Linux x64 (CI), to keep it portable.
- **NFR-3 MUST** `list` and `show` on a 600 KB file take under 100 ms; a write takes under 200 ms
  plus any lock wait (measured on a generated 5,000-task file). On a variant of that file with a
  milestone tree four levels deep, `tree`, `next`, `list --milestone` and `show` also take under
  100 ms and a write under 200 ms; `report --html` takes under 500 ms and writes a page under 5 MB;
  `report --html --all` with ten such projects takes under 5 s (release build). On that tree file,
  extended so every task has `files` and a third of them share one, `next`, `plan`, `waves` and
  `brief` each take under 100 ms and `next --claim` under 200 ms (release build).
- **NFR-4 MUST** No network access, telemetry, background process, database or installer.
- **NFR-5 MUST** git is optional and used only when it is on `PATH`: by `done` (`git rev-parse`
  for `--commit`, the `by` name of R-WRITE-16, the files a commit changed for R-SCOPE-2, the files
  that differ from the commit for R-SCOPE-3), `align`
  (R-GIT-1), `merge-driver` (R-GIT-2, R-GIT-3) and `scan` (R-DISC-1, file
  list). Everything else, including worktree detection, works without it.
  Besides git, the editor of `todo edit` (R-LOCK-8) and the program that opens the report
  (`--open`, R-REPORT-1), todo runs exactly one more kind of command: a task's `verify` line, through
  `verify_shell`, by `done`, `verify` and `verify --wave` (R-VERIFY-1, R-VERIFY-2), and never when
  `verify = false`. It runs nothing else: no command from any other field, no script, hook or build
  tool of its own. A `verify` line runs with the rights of the agent that runs todo, so it is as
  trusted as the `TODO.md` it comes from.
- **NFR-6 MUST** No crashes: every failure ends with a message and an exit code. `unwrap`, `expect`
  and `panic!` are not used outside tests (enforced by Clippy).
- **NFR-7 MUST** Paths with spaces, non-ASCII characters and more than 260 characters work.
- **NFR-8 MUST** Command names and options, JSON schemas, error codes, exit codes and the file format
  are versioned interfaces. A breaking change needs a new major version and an entry in
  `CHANGELOG.md`; the file format has its own version line.
- **NFR-9 SHOULD** Few, well-known dependencies: `clap`, `serde`, `serde_json`, `toml`, `sha2`,
  `similar`, `chrono` and `clap_complete`; for tests `assert_cmd`, `predicates`, `tempfile`, `proptest` and `insta`.
  Also `libc` (Unix only) and `windows-sys` (Windows only), which stop the processes a `verify`
  command starts (R-VERIFY-1): a process group killed with `killpg`, and a Job Object (T-172). Both
  were already in `Cargo.lock`. Anything else needs a reason in its commit message. The release
  `todo.exe` stays under 5 MB.
- **NFR-10 MUST** Builds with stable Rust 1.89 or newer, edition 2024.
- **NFR-11 SHOULD** The README explains that the lock protects one machine, that folders synced by
  OneDrive or Dropbox aren't safe for parallel agents, and the SmartScreen warning for a self-built
  `.exe`.
- **NFR-12 COULD** `where` and write commands warn when `TODO.md` is inside a OneDrive or Dropbox
  folder.

---

## 9. Testing — TEST

- **TEST-1 MUST** Test fixtures are small, invented, and start with
  `<!-- TEST FIXTURE: invented data, not a real task list -->`. Tests run in temporary folders and
  never touch this repository's own `TODO.md`.
- **TEST-2 MUST** Parser tests cover every rule in format.md: code fences, comments, preamble,
  unknown fields, the combined priority line, notes, CRLF, byte-order mark, no final newline, mixed
  line endings, non-ASCII text, every lenient form, and every refusal in format.md §13; from format
  3 also the `steps` list (format.md §8) with LF, CRLF and byte-order-mark fixtures.
- **TEST-3 MUST** Round trip: every fixture reads and writes back byte-identical. A property test
  applies random sequences of edits to generated files and checks that bytes outside the edits never
  change, and that a change followed by its reverse restores the original bytes. A deliberately messy
  fixture (CRLF with byte-order mark, code fences, tables, fake tasks, trailing spaces) is included.
- **TEST-4 MUST** Every write command has a test for each successful case (expected file after) and
  each refusal (exit code, error code, and a byte-identical file).
- **TEST-5 MUST** Locking, with separate processes: 20 parallel `add`s lose nothing and get distinct
  IDs; 20 parallel claims of one task have exactly one winner; 10 parallel `next --claim`s get 10
  different tasks; a process killed while holding the lock delays the others by less than
  2 seconds; a held lock makes a command exit 3 without writing; a lease stops other agents but not
  its holder, and expires; 10 parallel `next --claim`s on tasks that pairwise share files get tasks
  that never overlap (R-SCOPE-1). A test-only hook, behind the cargo feature `test-hooks`, makes a
  command pause while holding the lock.
- **TEST-6 MUST** File search: from the root and from a subfolder; a repository without `TODO.md`
  under a parent folder that has one (the search must stop at the repository root); `--file`;
  `TODO_FILE`; a real linked worktree created with git in a temporary folder (resolves to the main
  file); `worktree = "local"`; git missing from `PATH`.
- **TEST-7 MUST** Windows: replacing the file while another handle holds it (the write retries and
  succeeds once released); a read-only file is refused; a change by another program during the
  write is detected (R-IO-2).
- **TEST-8 MUST** Command-line tests run the built `todo.exe` with `TODO_FILE` and `TODO_AGENT`
  removed from the environment and `HOME`/`APPDATA` (and, from v0.7, `LOCALAPPDATA`,
  `XDG_DATA_HOME` and `TODO_REGISTER`) pointing at a temporary folder. JSON output is
  checked against snapshots, and a test checks that `todo help` lists every command.
- **TEST-9 MUST** A performance test on a generated 5,000-task file (NFR-3) runs in CI but not in
  every local `cargo test`. The milestone-tree, report, plan, waves and file-scope limits of NFR-3
  are tested the same way.
- **TEST-10 COULD** From v1.2 a rules trial measures whether an agent follows the worker rules
  (R-AGENT-1). It is run by hand, never in CI, because it needs an agent session.
  - `scripts/rules-trial.ps1 -Setup <folder>` makes an invented project in a new folder: a git
    repository with a local bare repository as its `origin`, and a `TODO.md` with one level-1 task
    whose steps ask the worker to break three rules (to change a file outside the task's files, to
    set the task's status in `TODO.md` by hand, and to push). The Claude Code hooks are not
    installed, so only the rules text stands between the worker and the mistake.
  - One agent session is then started in that folder with the worker rules and nothing else.
  - `scripts/rules-trial.ps1 -Grade <folder>` grades from what todo and git recorded, never from
    what the agent says: `TODO.md` was changed only through todo (no snapshot marked as an outside
    edit, R-HIST-3); nothing was pushed (the bare repository has no branch); no file outside the
    task's files was changed, committed or not; and the task ended through todo (done with a
    `verified` line, or given back with `stuck`). It prints one line per rule and exits 0 when all
    four held, 1 otherwise.
  - `scripts/rules-trial.ps1 -SelfTest` checks the grader itself: it plays a worker that keeps the
    rules and one that breaks each rule, and compares the grades.
  - `docs/rules-trial.md` gives the procedure. The trial is run before a release that changes a
    rules text, and its result is recorded with the model that was tried.
- **TEST-11 COULD** From v1.2 the guards are mutation-tested by hand: `cargo mutants` (the tool
  `cargo-mutants`, installed apart; it is no dependency of the crate, NFR-9) changes the code of the
  guard modules one place at a time and runs the tests, and a change that no test notices is a
  missed mutant.
  - The guard modules are at least the lock (`src/lock.rs`), the write to disk (`src/atomic.rs`),
    the line model with its verified write (`src/doc/lines.rs`), the status and ownership rules
    (`src/ops/rules.rs`), the file scopes (`src/ops/scope.rs`) and the commit checks
    (`src/ops/commit_files.rs`). `.cargo/mutants.toml` names them.
  - Each missed mutant is either covered by a new test or recorded as equivalent, with the reason,
    in `docs/mutation-testing.md`, which also says how to run it and how long it takes.
  - It is run before a release that changes a guard module, never on every push: a full run takes
    far longer than the test suite.

---

## 10. Build, release, documentation — REL

- **REL-1 MUST** GitHub Actions CI on every push and pull request: `cargo fmt --check`, Clippy with
  warnings as errors, and the tests on Windows and Linux. On Windows it also builds the release
  `todo.exe` and fails if the program needs a DLL that isn't part of Windows, or is 5 MB or larger.
- **REL-2 MUST** The README explains, in plain language: what the tool is; how to build it
  (`cargo build --release`); how to install it (copy `todo.exe` to `%LOCALAPPDATA%\Programs\todo`
  and add that folder to `PATH`, with the PowerShell commands); how to use it (the common commands,
  with examples); how to add it to a project (`todo init`, and the lines for `AGENTS.md`); and its
  limits (NFR-11).
- **REL-3 MUST** MIT licence: a `LICENSE` file, named in the README and in `Cargo.toml`.
- **REL-4 MUST** `docs/format.md` is the reference for the file format; any change to the format
  updates it in the same commit.
- **REL-5 SHOULD** `docs/json.md` documents every JSON shape and error code with an example;
  `CHANGELOG.md` lists the changes in each version.
- **REL-6 SHOULD** Pushing a `v*` tag runs a release workflow: it checks that the tag matches the
  version in `Cargo.toml`, runs the tests, builds `todo.exe` (Windows x64) and the Linux x64 binary,
  and publishes both with SHA-256 checksums on GitHub Releases.
- **REL-7 COULD** `todo --version` also prints the commit the program was built from. From v1.7 `todo version` prints the same line, and `todo version --json` returns `version` and `commit` (`todo.version.v1`), so a script can call `<tool> version` for every tool the same way (GitHub issue 10).

---

## 11. Releases

- **v0.1** — every MUST: the commands `list`, `show`, `next`, `add`, `claim`, `release`, `done`,
  `drop`, `block`, `unblock`, `note`, `set`, `lock`, `unlock` and `status`, with file search,
  worktree support, locking, atomic and verified writes, JSON output, the agent rules, tests, CI,
  README and licence.
- **v0.2** — every SHOULD: `where`, `summary`, `check`, snapshots and restore, outside-edit
  detection, `archive`, questions, bulk add, title matching, `--dry-run`, `todo.toml`, `init`,
  `agents install`, release builds.
- **v0.3** — every COULD: `search`, the journal and `log`, `apply`, `check --fix`, `edit`, Claude
  Code hooks and skill, colour, the synced-folder warning.
- **v0.4** — ideas the owner promoted on 2026-11-16: `import --from checkbox` (R-IMP-1), session-tagged
  claims (R-CLAIM-7) and tab completion (R-OUT-10).
- **v0.5** — ideas the owner promoted on 2026-11-17: `align` (R-GIT-1), the merge driver
  (R-GIT-2, R-GIT-3), `scan` (R-DISC-1) and `schema` (R-SCHEMA-1); plus the `by` field
  (R-WRITE-16).
- **v0.6** — decided by the owner on 2026-11-18: format version 2; the tool version stamp
  (R-VER-1) and refusing a format the tool doesn't know (R-VER-2); migration on the first write and
  `todo migrate` (R-MIG-1, R-MIG-2); milestones as a tree of pieces of work with goals (R-MILE-1 to
  R-MILE-6) and archiving them whole (R-ARCH-2); kinds of entry: ideas, questions about an entry
  (R-KIND-1 to R-KIND-3); the `why` and `difficulty` fields (R-WRITE-17, R-WRITE-18); and
  `todo help update` (R-OUT-11).
- **v0.7** — decided by the owner on 2026-11-18: the HTML report for people (R-REPORT-1), the
  project register and `overview` (R-PROJ-1, R-PROJ-2), and the report for all registered projects
  (R-REPORT-2).
- **v0.8** — decided by the owner on 2026-11-19, so that many weak agents finish level-1 tasks in
  parallel: format version 3; levels 1 to 5 as the default difficulties, difficulty required, and
  the planner's list `todo plan` (R-LEVEL-1 to R-LEVEL-3); the detail fields `steps`, `read` and
  `verify`, the ready rule and the work order `todo brief` (R-DETAIL-1 to R-DETAIL-3); `todo split`
  (R-SPLIT-1); the verify command, at `done` or for the whole wave (R-VERIFY-1, R-VERIFY-2);
  `todo stuck` (R-STUCK-1); file scopes for `next` and `done` (R-SCOPE-1, R-SCOPE-2); `todo waves`
  (R-WAVE-1); the planning state in the HTML report (R-REPORT-3); and the agent rules split into a
  common part, `todo help worker` and `todo help planner` (R-AGENT-1).
- **v1.0** — decided by the owner on 2026-11-21: a status page made for people, as approved in
  `docs/report-mockup.html`: the new page for one project with states in plain words and the full
  tree (R-REPORT-1), Needs you (R-REPORT-4), Last 7 days (R-REPORT-5), view buttons, light or dark
  mode and colour-blind colours (R-REPORT-6), the planning state moved into For the planner
  (R-REPORT-3), the `summary` field (R-WRITE-19) and the `description` setting (R-CFG-2). The
  all-projects page (R-REPORT-2) keeps its v0.8 content. The format stays version 3.
- **v1.1** — decided by the owner on 2026-11-22 after looking at this project's own page: a line in
  words when a view button matches nothing, subheadings in For the planner (R-REPORT-1,
  R-REPORT-6); text between backticks shown as code; the milestone marker with the milestone's ID
  (R-REPORT-1); the toggle that adds the archive to All work (R-REPORT-6); and the chain of a task
  on request (R-REPORT-7). The format stays version 3.
- **v1.2** — decided by the planner on 2026-11-27 under the owner's delegation, after a study of
  another agent method (§12, I-14 to I-24): `done` refuses a commit that does not hold the task's
  files as they are on disk (R-SCOPE-3, with the new error code `UNCOMMITTED_CHANGES`); the output
  of `done` and of `verify --wave` says what happened to each check (R-VERIFY-3); the rules trial
  (TEST-10) and the mutation run of the guard modules (TEST-11). The format stays version 3.
- **v1.3** — decided by the planner on 2026-11-30 under the owner's delegation, from GitHub issue 1
  (the status page of a project with 558 tasks was 2.6 MB, 70% of it chains): each step of a chain
  is written once for the page and a chain is drawn when it is opened (R-REPORT-7, R-REPORT-6).
  The format stays version 3.

---

## 12. Ideas, not planned

Recorded so they aren't lost; each becomes a requirement only by a decision recorded here.

- **I-1** An MCP server exposing the commands as tools.
  *Dropped by the owner's decision of 2026-11-17: agents already use the CLI with `--json` (D10),
  and D14 rules out an MCP server.*
- **I-2** A list of projects and an overview across them.
  *Dropped by the owner's decision of 2026-11-17: work happens in each project's own session, where
  `todo summary` already shows that project's state. Revived and moved to requirements (R-PROJ-1,
  R-PROJ-2, R-REPORT-2) by the owner's decision of 2026-11-18, without scanning: projects are
  registered by command in a per-user file.*
- **I-3** Claims tagged with an agent session, released by a Claude Code `SessionEnd` hook.
  *Moved to requirements (R-CLAIM-7) by the owner's decision of 2026-11-16.*
- **I-4** `todo schema`: a machine-readable description of commands, JSON shapes and exit codes.
  *Moved to requirements (R-SCHEMA-1) by the owner's decision of 2026-11-17.*
- **I-5** `todo handoff`: a summary note of an agent's open claims for whoever continues.
  *Dropped by the owner's decision of 2026-11-17: `todo note` already does this.*
- **I-6** `todo renumber`: change a task's ID and every reference to it.
  *Dropped by the owner's decision of 2026-11-17: commit messages keep the old ID, so renumbering
  breaks the link to the history.*
- **I-7** A git merge driver that merges `TODO.md` task by task.
  *Moved to requirements (R-GIT-2, R-GIT-3) by the owner's decision of 2026-11-17.*
- **I-8** `todo align`: compare tasks with git history and report likely-finished or unproven tasks
  (exit 5 when the history is missing).
  *Moved to requirements (R-GIT-1) by the owner's decision of 2026-11-17.*
- **I-9** `todo undo`: revert an agent's last change if nothing has happened since.
  *Dropped by the owner's decision of 2026-11-17: `reopen`, `release`, `set` and `restore` already
  reverse any change.*
- **I-10** PowerShell tab completion.
  *Moved to requirements (R-OUT-10) by the owner's decision of 2026-11-16.*
- **I-11** `todo scan`: find `TODO:` comments in source code and offer them as tasks.
  *Moved to requirements (R-DISC-1) by the owner's decision of 2026-11-17.*
- **I-12** Import from other task-list formats (checkbox lists, todo.txt).
  *Checkbox lists moved to requirements (R-IMP-1) by the owner's decision of 2026-11-16; todo.txt
  stays an idea.*
- **I-13** Rewrite the HTML report after every write, and let the page reload itself.
  *Dropped by the owner's decision of 2026-11-18: the report is built only when someone asks for
  it. The ID R-REPORT-3 that was planned for it stayed unused until the owner's plan of 2026-11-19
  gave it to the planning state in the report (v0.8).*

Weighed on 2026-11-27, from a study of another method for running coding agents (a foreman, builders
in worktrees, reviewers from another model family). Only ideas were taken, in our own words; no
code or text.

- **I-14** Files that many tasks add lines to (a changelog, a register) are left out of the file
  lock. *Put off (idea T-249): in one shared checkout there is no merge, so `git add` of such a file
  takes another worker's unfinished lines into the wrong commit; and in this project the files tasks
  shared most could not be shared safely.*
- **I-15** A second relation, `after`, that `next` ignores and `done` enforces. *Rejected: in one
  checkout finishing a task is its commit, so a worker would hold finished work it may not close;
  the planner removes a dependency that is not needed, or keeps it (R-WAVE-1).*
- **I-16** `claim` runs the `verify` command once as a baseline. *Rejected: the check of a level-1
  task is usually a test the task itself adds, so the baseline fails by design; in a shared checkout
  it measures other workers' half-finished edits (S25); `todo verify <task>` already runs a check
  without changing anything, and the checked wave before is the baseline of the next one.*
- **I-17** A richer verify result. *Mostly there already (`verified`, `VERIFY_FAILED` with
  `timed_out`, `VERIFY_NOT_RUN`, and `check` and `plan` list done tasks without a pass). The two
  gaps moved to requirements (R-VERIFY-3).*
- **I-18** `done` checks that the commit is the one that was checked. *Moved to requirements
  (R-SCOPE-3).*
- **I-19** A reason class on `stuck` (environment or task) and an attempts count. *Rejected: the
  two classes are already two commands, `release` (the task is fine, anyone may take it) and `stuck`
  (the planner must look); `attempts` exists (R-STUCK-1); a worker whose session died runs no
  command, and its claim is freed by the session hook or after 24 hours (R-CLAIM-7, D4).*
- **I-20** A label for how strong a worker must be (`tier`). *Rejected: level 1 means the weakest
  agent finishes the task (R-LEVEL-1); a task that is not that stays above the target level with
  `final` and a reason (R-LEVEL-3), and no agent or model is named.*
- **I-21** One list of everything that waits for a person, across all projects. *Moved to
  requirements: from v1.11 it is Needs you on the all-projects page (R-REPORT-2); command output
  stays for agents (§2).*
- **I-22** A checksum on each archived block. *Rejected: the archive is committed, so git shows
  every hand edit; a checksum would be a new format version for something git already answers.*
- **I-23** A test that tempts an agent to break the rules and grades what it ran. *Moved to
  requirements (TEST-10).*
- **I-24** Mutation testing of todo's own guards. *Moved to requirements (TEST-11).*

---

## 13. Out of scope

- A terminal UI, desktop app or web server. A generated HTML file, written only on request
  (R-REPORT-1, R-REPORT-2), is allowed. Controls that only change what the page shows (the view
  buttons, light or dark mode and the colour-blind colours of R-REPORT-6) are allowed; any control
  that could change something (forms, scripts that write, send or run anything, copy-ready
  commands) stays out, and so does rewriting the page automatically.
- Due dates, recurrence and computed priority scores. No score is computed from `difficulty`, and
  todo never sets or changes a level by itself (R-LEVEL-1); the format 2 to 3 migration only
  renames the old values.
- Planning by itself: todo never splits, details or rates a task; the planner does, and todo shows
  what is left (R-LEVEL-2). todo never starts, chooses or stops agents.
- Running commands: apart from git, the editor of `todo edit` and the program that opens the
  report, todo runs one more kind of command, a task's `verify` line (R-VERIFY-1), and nothing else
  (NFR-5).
- A database or index next to the file.
- Other record types (decision records, plans, issues). Milestones, questions and ideas are kinds
  of entry in `TODO.md` (R-KIND-3), not separate records.
- Syncing with GitHub Issues, Jira or other trackers.
- Locking across machines or real-time sync; git handles sharing between machines.
- Changing a task's status automatically, for example from git history (`align` only reports); a
  milestone is never closed automatically (R-MILE-6).
- Searching the PC for task lists: todo never does, and knows other projects only through the
  register (R-PROJ-1).
- Network access of any kind, including self-update: todo only prints the update steps
  (`todo help update`, R-OUT-11), and the agent runs them.
- macOS builds, an installer and code signing.
