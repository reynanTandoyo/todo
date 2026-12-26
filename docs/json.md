# `todo` JSON Output & Error Reference

When `--json` is passed, every `todo` command—whether read, write, or failed—prints **one** JSON object on standard output (`R-OUT-1`).

## Envelopes

### Success envelope

```json
{
  "schema": "todo.<command>.v1",
  "ok": true,
  "data": { ... },
  "warnings": []
}
```

When `--dry-run` is active on a write command, `"dry_run": true` and `"diff": "..."` (a unified diff) are included on the envelope.

### Error envelope

```json
{
  "schema": "todo.show.v1",
  "ok": false,
  "error": {
    "code": "NOT_FOUND",
    "message": "task T-999 not found",
    "task": "T-999"
  },
  "warnings": []
}
```

The details of an error sit in the `error` object next to `code` and `message`, not under a
`details` key. They are left out when empty, and may be `task`, `owner`, `candidates`, `file`,
`line`, or command-specific fields such as `count` and `problems` (`check`). The exit code of each
error is in the table under "Error Codes".

---

## Shared `TaskJson` Shape

Returned by `show`, `add`, `claim`, `release`, `done`, `drop`, `block`, `unblock`, `stuck`, `note`, `set`, `reopen`, `move`, `ask`, `answer`, `idea`, `promote`, and as `next.task`. The example is the `show` output under "`todo show <task> --json`" below, which lists every key. Every key is always present: a value that is not set is `null`, and a list or an object with nothing in it is `[]` or `{}`.

- `type` is the `type` field as written; `section` is the `##` section the entry is under, or `null`.
- `archived` is `true` for an entry read from `TODO-archive.md`.
- `why` is what the entry is for (`R-WRITE-17`); `summary` is what it is about, in one or two plain sentences written for people (`R-WRITE-19`). Both are the text as written, `null` when absent. `brief` prints `why` but not `summary`.
- `stale` is `true` when the claim is past its timeout (`R-CLAIM-4`); `ready` is `true` when `next` could hand the entry out now, files and detail included.
- `missing` lists what the detail rule lacks (`R-DETAIL-2`) for a task at or below the target level, in a fixed order: `why`, `accept`, `steps`, `verify`, `files`, `files: more than <n>`, `files: folder or pattern`, `read: <path> does not exist`, then `open question <ID>` for each open question about it. It is `[]` when complete, and always for a task above the target level, a milestone, a question or an idea. `ready` is `false` while it lists anything.
- `files_busy` lists the tasks of other agents that hold a file this entry names (`R-SCOPE-1`), in file order, each with `id`, `title`, `status` (`claimed` or `blocked`) and `owner`. It is `[]` when none holds one, and `ready` is `false` while it lists a task. A task owned by the same agent is not listed.
- `milestones` lists the milestones above the entry, from the top down, with `goal` and `status`; `milestone` is the parent as written.
- `children` lists the entries whose `milestone` is this entry, with `kind` (`task` or `milestone`).
- `depends` holds the dependency tokens as written. `dependencies` has one entry per token: `raw`, `id`, `exists`, `archived`, `status`, `title` and `satisfied` (`true` when the target is done or dropped; `null` and `false` when it does not exist).
- `dependents` lists the tasks whose `depends` names this entry; `questions` the questions whose `about` names it (`R-KIND-2`).
- `fields` holds the unknown `key: value` fields as written.
- `notes` has `date`, `agent`, `text` and `line`, the 1-based line of the note in the file. `line_start` and `line_end` are the 1-based first and last lines of the block.

---

## Command Shapes

### `todo --json` (`todo.overview.v1`)

```json
{
  "schema": "todo.overview.v1",
  "ok": true,
  "data": {
    "name": "todo",
    "version": "1.3.0",
    "about": "Concurrency-safe editor for TODO.md task lists",
    "commands": [
      { "kind": "read", "name": "list", "summary": "List and filter tasks" }
    ]
  },
  "warnings": []
}
```

The list of the projects in the project register is `todo overview --json` (`todo.projects.v1`,
below), not this command.

### `todo --version --json` and `todo version --json` (`todo.version.v1`)

```json
{
  "schema": "todo.version.v1",
  "ok": true,
  "data": { "version": "1.3.0", "commit": "abc1234" },
  "warnings": []
}
```

### `todo help [<command>|agents|worker|planner] --json` (`todo.help.v1`)

```json
{
  "schema": "todo.help.v1",
  "ok": true,
  "data": {
    "name": "claim",
    "summary": "Claim a task for an agent",
    "kind": "write",
    "details": "...",
    "examples": ["todo claim T-012 --agent agent-1"]
  },
  "warnings": []
}
```

For `todo help agents --json`, `todo help worker --json` and `todo help planner --json`, `data` is `{"topic":"agents"|"worker"|"planner","rules":"..."}`, the text of that topic (`R-AGENT-1`).

### `todo help update --json` (`todo.help.v1`)

For `todo help update --json`, `data` has `topic` (always `update`), `version`, `executable` (the full path of the running executable, or `null` when it cannot be read), `repository`, `latest_release`, `assets` (each with `platform`, `file` and `checksum`), `network`, and `windows` and `linux`. Each of those two is an object with `shell` and `steps`, and a step has `text` and `commands`. todo runs none of the commands; the agent does. Example, with the steps shortened:

```json
{
  "schema": "todo.help.v1",
  "ok": true,
  "data": {
    "topic": "update",
    "version": "1.3.0",
    "executable": "C:\\Users\\alice\\AppData\\Local\\Programs\\todo\\todo.exe",
    "repository": "https://github.com/reynanTandoyo/todo",
    "latest_release": "https://github.com/reynanTandoyo/todo/releases/latest",
    "assets": [
      { "platform": "windows-x86_64", "file": "todo.exe", "checksum": "todo.exe.sha256" },
      { "platform": "linux-x86_64", "file": "todo-linux-x86_64", "checksum": "todo-linux-x86_64.sha256" }
    ],
    "network": "todo never connects to the network. The agent runs these steps itself, one after another, and stops at the first failure.",
    "windows": {
      "shell": "PowerShell",
      "steps": [
        { "text": "Read the latest version. ...", "commands": ["gh release view --repo reynanTandoyo/todo --json tagName --jq .tagName"] }
      ]
    },
    "linux": { "shell": "POSIX sh", "steps": [ { "text": "...", "commands": ["..."] } ] }
  },
  "warnings": []
}
```

### `todo list --json` (`todo.list.v1`)

```json
{
  "schema": "todo.list.v1",
  "ok": true,
  "data": {
    "archive": false,
    "count": 1,
    "tasks": [
      {
        "id": "T-001",
        "title": "First task",
        "section": "Tasks",
        "status": "open",
        "owner": null,
        "claimed": null,
        "stale": false,
        "priority": "P1",
        "difficulty": null,
        "type": null,
        "area": null,
        "depends": [],
        "ready": true,
        "files_busy": [],
        "fields": {},
        "line_start": 7,
        "line_end": 11
      }
    ]
  },
  "warnings": []
}
```

From todo 1.4, `todo list --json --fields commit,verify` adds `"values": {"commit": "56783a1", "verify": null}` to
each row: one key per name given, the field as written or `null`. Without `--fields` the key is absent.

### `todo show <task> --json` (`todo.show.v1`)

From todo 1.4 `todo show T-001 T-002 --json` returns `data` as `{"tasks": [...]}`, one object of the shape below per ID, in the order given. One ID keeps the shape below.

`data` is the Shared `TaskJson` shape, for the milestone `T-011`. The fixture has a parent milestone (`T-010`), a dependency (`T-003`), a dependent (`T-020`), a question about it (`T-005`) and a task below it (`T-012`):

```json
{
  "schema": "todo.show.v1",
  "ok": true,
  "data": {
    "id": "T-011",
    "title": "Lighting",
    "section": "Tasks",
    "archived": false,
    "status": "open",
    "owner": null,
    "claimed": null,
    "stale": false,
    "priority": "P1",
    "difficulty": null,
    "type": "milestone",
    "area": null,
    "goal": "point and directional lights match the reference images",
    "milestone": "T-010",
    "milestones": [
      { "id": "T-010", "title": "Develop the renderer", "goal": "the test scene renders with lighting at 60 frames per second", "status": "open" }
    ],
    "children": [
      { "id": "T-012", "title": "C shader", "kind": "task", "status": "open" }
    ],
    "why": null,
    "summary": null,
    "final": null,
    "depends": ["T-003"],
    "dependencies": [
      { "raw": "T-003", "id": "T-003", "exists": true, "archived": false, "status": "done", "title": "Setup", "satisfied": true }
    ],
    "dependents": [
      { "id": "T-020", "title": "Ship lighting", "status": "open", "archived": false }
    ],
    "questions": [
      { "id": "T-005", "title": "Are shadows in scope?", "status": "open", "archived": false }
    ],
    "ready": false,
    "missing": [],
    "files_busy": [],
    "files": null,
    "read": [],
    "problem": null,
    "fix": null,
    "steps": [],
    "accept": null,
    "verify": null,
    "attempts": null,
    "verified": null,
    "commit": [],
    "fields": {},
    "notes": [
      { "date": "2026-11-15", "agent": "planner", "text": "added", "line": 27 }
    ],
    "line_start": 20,
    "line_end": 27
  },
  "warnings": []
}
```

`warnings` holds the warnings that the text output prints on standard error.

### `todo brief <task> --json` (`todo.brief.v1`, `R-DETAIL-3`)

The work order of one task (the text is the same parts, in the order of `R-DETAIL-3`). `milestones`
is the chain above the task from the top down, as `show` gives it (`R-MILE-4`). `files` is empty
when no `files` are listed, which means the task may change any file. `verify` is `null` when the
task has no check; `runs` is `done`, `wave` (`todo verify --wave` runs it) or `never` (`verify = false`).
`notes` (from 1.10) holds the task's own notes, newest last, in the shape `show` gives them, without the
automatic note `added` and with at most the 10 newest; `notes_left_out` is how many older ones are missing.
`finished_dependencies` lists the dependencies that are done, in the order of `depends`, each with
the text of its latest `done` note and its commits. `commands.finish` is the three lines that commit
only the listed files and finish the task, and `commands.give_up` is the command that gives it back.
`commands.agent` is `null` when no agent name is set; the text then prints `<agent>`.

```json
{
  "schema": "todo.brief.v1",
  "ok": true,
  "data": {
    "id": "T-021",
    "title": "Diffuse term in the C shader",
    "milestones": [
      { "id": "T-010", "title": "Develop the renderer", "goal": "the test scene renders with lighting", "status": "open" }
    ],
    "why": "lit surfaces need the diffuse term",
    "read": ["src/light.h", "docs"],
    "files": ["src/shader.c", "tests/shader test.c"],
    "steps": ["open src/shader.c", "add the diffuse term"],
    "notes": [
      { "date": "2026-11-21", "agent": "worker-2", "text": "the light direction is in view space", "line": 58 }
    ],
    "notes_left_out": 0,
    "verify": { "command": "cargo test shader", "runs": "done" },
    "finished_dependencies": [
      { "id": "T-020", "title": "Parse the config file", "note": "the parser reads every key", "commit": ["1a2b3c4d"] }
    ],
    "commands": {
      "agent": "worker-1",
      "finish": [
        "git add -- src/shader.c 'tests/shader test.c'",
        "git commit -m 'T-021: Diffuse term in the C shader'",
        "todo done T-021 --commit HEAD --agent worker-1"
      ],
      "give_up": "todo stuck T-021 --note \"<problem>\" --agent worker-1"
    }
  },
  "warnings": []
}
```

The `finish` and `give_up` lines are PowerShell: a word with a space or another character outside
letters, digits and `- _ . / \ : = +` is in single quotes, with each single quote doubled.

`next --brief` (with or without `--claim`) puts the same object under a `brief` key of the
`todo.next.v1` data, and `claim --brief` puts it under `brief` next to the task fields of
`todo.claim.v1`. Without `--brief` there is no `brief` key.

### `todo next --json` (`todo.next.v1`)

`task` is the Shared `TaskJson` shape (see above) of the task that `next` hands out. The example is
the output for a fixture with one open task:

```json
{
  "schema": "todo.next.v1",
  "ok": true,
  "data": {
    "task": {
      "id": "T-001",
      "title": "Write the parser",
      "section": "Tasks",
      "archived": false,
      "status": "open",
      "owner": null,
      "claimed": null,
      "stale": false,
      "priority": "P1",
      "difficulty": "2",
      "type": "feature",
      "area": "cli",
      "goal": null,
      "milestone": null,
      "milestones": [],
      "children": [],
      "why": "the reader needs it first",
      "summary": null,
      "final": null,
      "depends": [],
      "dependencies": [],
      "dependents": [],
      "questions": [],
      "ready": true,
      "missing": [],
      "files_busy": [],
      "files": null,
      "read": [],
      "problem": null,
      "fix": null,
      "steps": [],
      "accept": null,
      "verify": null,
      "attempts": null,
      "verified": null,
      "commit": [],
      "fields": {},
      "notes": [
        { "date": "2026-11-15", "agent": "planner", "text": "added", "line": 12 }
      ],
      "line_start": 7,
      "line_end": 12
    },
    "claimed": false,
    "already_claimed": false
  },
  "warnings": []
}
```

- `claimed` is `true` when `--claim` wrote the claim in this run; then `task` shows the claim
  (`owner` and `claimed`, and a `session` entry in `fields` when a session is known).
- `already_claimed` is `true` when the task was already the agent's own claim. `next` returns that
  task first unless `--new` is given.
- When no ready task exists, `task` is `null` and `claimed` and `already_claimed` are `false`.
- With `next --claim --brief` (or `--brief` alone), `data.brief` holds the work order of the picked task, in the
  `todo.brief.v1` shape of `todo brief --json`; the key is left out without `--brief`. `--max-difficulty 1` hands
  out only tasks at the lowest level (`R-READ-3`).

### `todo summary --json` (`todo.summary.v1`)

```json
{
  "schema": "todo.summary.v1",
  "ok": true,
  "data": {
    "file": "TODO.md",
    "counts": { "open": 2, "claimed": 1, "blocked": 1, "done": 3, "dropped": 0, "total": 7, "questions": 1, "ideas": 1 },
    "open_by_priority": [{ "priority": "P0", "count": 1 }],
    "to_split": 0,
    "to_detail": 0,
    "without_level": 0,
    "milestones": [{ "id": "T-010", "title": "Develop the renderer", "priority": "P1", "status": "open", "progress": { "done": 1, "total": 3 } }],
    "claimed": [
      { "id": "T-002", "title": "Work", "owner": "alice", "claimed": "2026-11-15T18:00+01:00", "age_hours": 2, "stale": false }
    ],
    "blocked": [{ "id": "T-004", "title": "Wait", "reason": "waiting on key" }],
    "next_ready": [{ "id": "T-001", "title": "First", "priority": "P0", "section": "Tasks" }],
    "open_questions": [{ "id": "T-007", "title": "Ship today?", "status": "open" }]
  },
  "warnings": []
}
```

`next_ready` lists up to five tasks that `next` could hand out now, in its order. A task whose files another agent holds is left out, as its `ready` is `false` in `show --json` (`R-SCOPE-1`).

`ready_to_close` (`R-MILE-6`) lists the milestones that are ready to close, as `{ "id", "title" }`; the key is left out when there are none.

`given_back` (`R-STUCK-1`) lists the blocked tasks that `todo stuck` gave back to the planner, each as a `blocked` entry whose `reason` is the problem; the key is left out when there are none.

`kept_on_purpose` (`R-LEVEL-3`) is the number of open or blocked tasks above the target level that keep a `final` reason; the key is left out when there are none.

`counts` covers tasks only: `open`, `claimed`, `blocked`, `done`, `dropped` and `total` (their sum) leave out milestones, which are listed under `milestones`. `questions` and `ideas` count the open ones (not done or dropped) apart from the rest (`R-KIND-3`, `R-KIND-1`); the open questions are listed in `open_questions`.

### `todo tree --json` (`todo.tree.v1`)

`nodes` is nested: each milestone lists its `children` (milestones and tasks, in file order), and
top-level tasks come after the top-level milestones. `progress` is `{done, total}` for a milestone
and `null` for a task; `goal` is set only for a milestone. `questions` and `ideas` list the open
ones only for the whole tree (no milestone argument and no `--area`); otherwise they are `[]`.
`archived` is `true` for an entry from `TODO-archive.md`, which is read and shown only with `--all`
(done and dropped entries are shown only with `--all` too).

```json
{
  "schema": "todo.tree.v1",
  "ok": true,
  "data": {
    "file": "TODO.md",
    "all": false,
    "milestone": null,
    "area": null,
    "milestones": 1,
    "tasks": 1,
    "nodes": [
      {
        "id": "T-010",
        "title": "Develop the renderer",
        "kind": "milestone",
        "status": "open",
        "priority": "P1",
        "difficulty": null,
        "area": null,
        "goal": "the test scene renders with lighting at 60 frames per second",
        "progress": { "done": 1, "total": 2 },
        "archived": false,
        "children": [
          { "id": "T-012", "title": "C shader", "kind": "task", "status": "open", "priority": "P1", "difficulty": "hard", "area": "cli", "goal": null, "progress": null, "archived": false, "children": [] }
        ]
      }
    ],
    "questions": [
      { "id": "T-004", "title": "Should the C shader support shadows?", "status": "open", "about": "T-012", "archived": false }
    ],
    "ideas": [
      { "id": "T-005", "title": "Hot-reload shaders while the scene runs", "status": "open", "about": "T-010", "archived": false }
    ]
  },
  "warnings": []
}
```

### `todo waves --json` (`todo.waves.v1`, `R-WAVE-1`)

```json
{
  "schema": "todo.waves.v1",
  "ok": true,
  "data": {
    "file": "TODO.md",
    "milestone": null,
    "tasks": 3,
    "wave_count": 2,
    "max_workers": 1,
    "longest_chain": [
      { "id": "T-001", "title": "Parse the config", "status": "open", "owner": null, "level": "1", "missing": [] },
      { "id": "T-002", "title": "Load the config", "status": "open", "owner": null, "level": "2", "missing": [] }
    ],
    "waves": [
      {
        "wave": 1,
        "size": { "tasks": 1, "lanes": 1 },
        "lanes": [[{ "id": "T-001", "title": "Parse the config", "status": "open", "owner": null, "level": "1", "missing": [] }]]
      },
      {
        "wave": 2,
        "size": { "tasks": 1, "lanes": 1 },
        "lanes": [[{ "id": "T-002", "title": "Load the config", "status": "open", "owner": null, "level": "2", "missing": [] }]]
      }
    ],
    "apart": [
      { "id": "T-003", "title": "Blocked for now", "status": "blocked", "reason": "blocked: waiting for the key" }
    ]
  },
  "warnings": []
}
```

`waves` (`R-WAVE-1`) groups the unfinished tasks (open and claimed) into waves: wave 1 holds every
task that is ready now, and wave `n` the tasks that become ready when the waves before it are done.
Each wave lists its `lanes`, and the tasks of one lane share files, so they run one after another.
`size` gives the `tasks` and `lanes` of the wave. `wave_count` is the number of waves, which is the
length of `longest_chain`, the longest dependency chain task by task. `max_workers` is the most lanes
in any wave: the most workers useful at once.

`apart` lists the unfinished tasks that are in no wave, in file order, each with its `reason`:
`blocked: …` or `given back: …` (`todo stuck`), `below blocked milestone T-…`, `below done milestone
T-…` or `below dropped milestone T-…` (the milestone above the task that holds it back, `R-MILE-6`),
`depends on T-…, which does not exist`, `in a dependency cycle: T-… -> T-… -> T-…`, `no level: give it one with
todo set T-… --difficulty <level>` (`R-LEVEL-1`, the rule of `next`), `level 9 is not configured (configured: 1, 2, …); give it
one with todo set T-… --difficulty <level>` for a difficulty that is not configured, or `waits on T-…`.

`level` is the task's difficulty as written; a task without a usable level is in `apart`, not in a wave. `missing`
lists what the task lacks for the detail rule at the lowest level (`R-DETAIL-2`): `why`, `accept`,
`steps`, `verify`, `files`, `files: more than 3` or `files: folder or pattern`. It is `[]` when the
task has all of it, and when it is at another level. A task with a missing item is still placed in
its wave.

`todo waves <milestone>` limits `tasks`, the waves and `apart` to the tasks below the milestone;
`milestone` then holds its ID, and `null` otherwise. The wave numbers are those of the whole file.

### `todo plan --json` (`todo.plan.v1`, `R-LEVEL-2`)

`data` has one list per group of the planner's list, in the order of the list. Each task is in the
first group it fits, so no task is in two groups. The example holds one task in each group:

```json
{
  "schema": "todo.plan.v1",
  "ok": true,
  "data": {
    "file": "TODO.md",
    "milestone": null,
    "clean": false,
    "given_back": [
      { "id": "T-003", "title": "Retry the upload", "level": "2", "problem": "the build breaks", "attempts": "2" }
    ],
    "to_split": [
      { "id": "T-001", "title": "Renderer lighting", "level": "4", "priority": "P1" }
    ],
    "to_detail": [
      { "id": "T-002", "title": "Load the config", "level": "1", "missing": ["accept", "steps", "verify", "files"] }
    ],
    "without_level": [
      { "id": "T-004", "title": "Write the notes", "priority": "P2", "status": "open", "reason": "no level: give it one with todo set T-004 --difficulty <level>" }
    ],
    "kept_on_purpose": [
      { "id": "T-005", "title": "Shader design", "level": "3", "reason": "the design is open" }
    ],
    "unverified": [
      { "id": "T-006", "title": "Parse the config", "verify": "cargo test" }
    ]
  },
  "warnings": []
}
```

- `given_back` lists the tasks a worker gave back (`R-STUCK-1`), with the `problem` and `attempts`
  of the task, both `null` when unset.
- `to_split` lists the tasks above the target level, hardest level first; `to_detail` the tasks at
  or below it that are not ready for lack of detail, with what is `missing` (`R-DETAIL-2`).
- `without_level` lists the tasks without a usable level: no difficulty, or one that is not one of
  the configured `difficulties` (`R-LEVEL-1`). `reason` says which, and how to give the task a level.
- `kept_on_purpose` and `unverified` are counted apart: they do not change the exit code.
  `kept_on_purpose` holds the tasks kept above the target with `final` (`R-LEVEL-3`); `unverified`
  the done tasks with a `verify` command and no `verified` line (`R-VERIFY-2`), and it is `[]`
  while `verify = false`.
- The JSON always has every entry of `unverified`. The text of `plan` shows five of them and counts the rest, so a long
  history stays short (`R-CHECK-3`).
- `clean` is `true` when the first four lists are empty; the exit code is then 0, and 1 otherwise.
- Done, dropped and claimed entries, milestones, ideas and questions are left out.
- `todo plan <milestone>` limits the lists to the entries below that milestone, and `milestone`
  then holds its ID.

### `todo where --json` (`todo.where.v1`)

```json
{
  "schema": "todo.where.v1",
  "ok": true,
  "data": {
    "file": "C:\\Project\\todo\\TODO.md",
    "found_by": "worktree-main",
    "repo_root": "C:\\Project\\todo",
    "state_dir": "C:\\Project\\todo\\.git\\todo\\todo.md",
    "write_lock": { "held": false },
    "format_version": 2,
    "tool_stamp": "0.6.0",
    "running_version": "1.3.0",
    "counts": { "open": 10, "claimed": 4, "blocked": 0, "done": 27, "dropped": 3, "total": 44, "milestones": 2, "questions": 1, "ideas": 3 }
  },
  "warnings": []
}
```

- `file` is the `TODO.md` in use and `found_by` says how it was found (`flag`, `env`, `walk`,
  `worktree-main`, ...). `repo_root` is the git repository root, or `null` outside a repository.
- `state_dir` is the folder that holds the lock and the state files. `write_lock.held` is `true`
  while a command holds the write lock; then `write_lock` also has `holder` with `agent`,
  `command`, `pid` and `started_at`.
- `lease` is present only while a manual lease (`todo lock`) is active: `agent`, `started_at`,
  `expires_at` and `remaining_seconds`.
- `format_version` is the version in the format line (`format.md` §4), or `null` when the file has
  none. `tool_stamp` is the version in the tool line (`R-VER-1`), or `null` when there is none, and
  `running_version` is the version of the todo that ran. When the stamp is newer than
  `running_version`, a warning says to run `todo help update`.
- `counts` holds the number of tasks per status (`open`, `claimed`, `blocked`, `done`, `dropped`) and
  `total`, their sum. `milestones`, `questions` and `ideas` count the entries of those kinds that are
  not done or dropped, apart from the tasks (`R-KIND-3`). When the format version is newer than this
  todo knows, `where` still succeeds but leaves out `counts`, because the tasks are not read
  (R-VER-2).

### `todo check --json` (`todo.check.v1`)

Clean (`exit 0`):

```json
{
  "schema": "todo.check.v1",
  "ok": true,
  "data": { "clean": true, "count": 0, "problems": [] },
  "warnings": []
}
```

Problems found (`exit 1`): `ok: false`, `error.code: "BAD_VALUE"`, `error.count`, and `error.problems` (`[{"file":"TODO.md","line":10,"message":"..."}]`), as in:

```json
{
  "schema": "todo.check.v1",
  "ok": false,
  "error": {
    "code": "BAD_VALUE",
    "message": "1 problem(s) found",
    "count": 1,
    "problems": [
      { "file": "TODO.md", "line": 17, "message": "T-002: stale claim by agent-ui-1" }
    ]
  },
  "warnings": []
}
```

From todo 1.12 `warnings` holds the same lines as the text output, and `check` groups the warnings of one kind when
there are more than five of them (`R-CHECK-3`): one line gives the count, the first three IDs and what to do. Five or
fewer are printed one by one. For example:

```text
TODO.md: 412 done tasks whose verify command has not passed: T-001, T-002, T-003, … (todo verify --wave runs them; todo check --all lists them)
```

`todo check --all` gives every warning on its own line, and `todo check --all --json` has each one in `warnings`.
Problems and the exit code do not change.

### `todo history --json` (`todo.history.v1`)

```json
{
  "schema": "todo.history.v1",
  "ok": true,
  "data": {
    "count": 1,
    "snapshots": [
      {
        "number": 1,
        "time": "2026-11-15T20:00:00+01:00",
        "agent": "agent-1",
        "command": "add",
        "sha256": "e3b0c442...",
        "file": "000001.md"
      }
    ]
  },
  "warnings": []
}
```

### `todo diff <n> [<m>] --json` (`todo.diff.v1`)

```json
{
  "schema": "todo.diff.v1",
  "ok": true,
  "data": {
    "from": 1,
    "to": 2,
    "changed": true,
    "diff": "--- a/TODO.md#1\n+++ b/TODO.md#2\n..."
  },
  "warnings": []
}
```

### Single-task write commands (`add`, `claim`, `release`, `done`, `drop`, `block`, `unblock`, `stuck`, `note`, `set`, `reopen`, `move`, `ask`, `answer`, `idea`, `promote`)

Each emits `"schema": "todo.<command>.v1"` with `data` equal to the post-edit `TaskJson`.

- `answer --json` (`todo.answer.v1`): the question's `TaskJson`, plus `about` with the `TaskJson` of the entry the question names in its `about` field. `about` is left out when the question has none.
- `show --json` and every other `TaskJson` carry `questions`: the questions whose `about` field names the entry, each `{"id", "title", "status", "archived"}`, in file order (`[]` when there are none).
- `add --from <file|-> --json` (`todo.add.v1`): `{"added": [<TaskJson>, ...], "count": N}`.
- `release --stale --json` / `release --all --json` (`todo.release.v1`): `{"released": [<TaskJson>, ...], "count": N}`.

### `todo stuck <task> --note <problem> --json` (`todo.stuck.v1`, `R-STUCK-1`)

`data` is the `TaskJson` of the task after it was given back: `status` is `blocked`, `owner` and
`claimed` are `null`, `attempts` is one more than before (`"1"` the first time), and `notes` ends
with `stuck — <problem>`. `level` (`difficulty`) is unchanged. `plan` lists the task in its first group,
with the same problem.

### `todo split <task> --from <file|-> --json` (`todo.split.v1`, `R-SPLIT-1`)

`data` has the task that became a milestone (`task`, a `TaskJson`), the IDs of the children in order
(`ids`), the children as `add --from` reports them (`added`, a list of `TaskJson`) and their number
(`count`). Every key of `TaskJson` is present in `task` and in each entry of `added`; the example
shows the keys that differ from a plain task.

```json
{
  "schema": "todo.split.v1",
  "ok": true,
  "data": {
    "task": { "id": "T-001", "title": "Parse the config", "type": "milestone", "goal": "the config parses", "children": [{ "id": "T-002", "title": "Read the file", "kind": "task", "status": "open" }], "...": "every TaskJson key" },
    "ids": ["T-002", "T-003"],
    "added": [{ "id": "T-002", "title": "Read the file", "milestone": "T-001", "difficulty": "1", "missing": ["steps"], "...": "every TaskJson key" }],
    "count": 2
  },
  "warnings": []
}
```

The split task loses `difficulty`, `files`, `read`, `steps`, `verify`, `final`, `attempts` and `verified`,
and it is a milestone, so `plan` no longer lists it; its children are the tasks to plan. A refusal
(a milestone, question, idea, done or dropped task, or a task another agent claims) is the error envelope with exit 1.

### `todo restore <n> --yes --json` (`todo.restore.v1`)

```json
{
  "schema": "todo.restore.v1",
  "ok": true,
  "data": {
    "restored_from": 2,
    "applied": true,
    "changed": true
  },
  "warnings": []
}
```

### `todo archive --yes --json` (`todo.archive.v1`)

```json
{
  "schema": "todo.archive.v1",
  "ok": true,
  "data": {
    "archive_file": "TODO-archive.md",
    "applied": true,
    "count": 2,
    "tasks": [
      { "id": "T-001", "title": "Old task", "status": "done", "section": "Tasks" }
    ],
    "kept_back": [
      { "id": "T-002", "title": "Lighting", "status": "done", "section": "Tasks", "reason": "milestone T-000 is still open" }
    ]
  },
  "warnings": []
}
```

`kept_back` lists the finished entries that stayed in `TODO.md` because of the milestone rules
(R-ARCH-2), in file order, each with the `reason` in words; `[]` when there are none. `count` and
`tasks` list only the entries that moved, a whole milestone tree included.

### `todo migrate --json` (`todo.migrate.v1`)

```json
{
  "schema": "todo.migrate.v1",
  "ok": true,
  "data": {
    "file": "TODO.md",
    "current_format": 2,
    "migrated": [
      { "file": "TODO.md", "from": 1, "to": 2 },
      { "file": "TODO-archive.md", "from": 1, "to": 2 }
    ],
    "changed": true,
    "project": [
      { "file": "TODO.md", "kind": "rules_block", "updated": true },
      { "file": "AGENTS.md", "kind": "rules_block", "updated": true },
      { "file": ".claude/skills/todo/SKILL.md", "kind": "skill", "updated": true },
      { "file": ".claude/settings.json", "kind": "hooks", "events": ["SessionStart"], "updated": true }
    ]
  },
  "warnings": []
}
```

`migrated` is empty when nothing was in an older format; `changed` is `false` when the file was not written (including `--dry-run`, which also sets `dry_run` and `diff`). `project` lists each installed project file that is out of date (R-MIG-2): `kind` is `rules_block`, `skill` or `hooks`; `events` names the hook events whose entries are out of date (hooks only); `updated` is `true` when `--yes` changed the file. Without `--yes` every row has `updated: false`.

### `todo lock --json`, `todo unlock --json`, `todo status --json`

- `lock`: `{"agent":"alice","started_at":"...","expires_at":"...","minutes":10}`
- `unlock`: `{"unlocked":true,"forced":false,"previous_holder":"alice"}`
- `status`: `{"file":"TODO.md","state_dir":".git/todo/todo.md","write_lock":{"held":false}}`; while a manual lease is active it also has `lease` with `agent`, `started_at`, `expires_at` and `remaining_seconds`.

### `todo init --json` (`todo.init.v1`)

```json
{
  "schema": "todo.init.v1",
  "ok": true,
  "data": {
    "file": "TODO.md",
    "created": true,
    "agents_snippet": "<!-- todo:begin -->\n...\n<!-- todo:end -->"
  },
  "warnings": []
}
```

### `todo import --json` (`todo.import.v1`)

```json
{
  "schema": "todo.import.v1",
  "ok": true,
  "data": {
    "source": "notes.md",
    "target": "TODO.md",
    "written": false,
    "backup": null,
    "checkbox_lines": 7,
    "tasks": 7,
    "problems": 0,
    "converted": [
      { "id": "T-001", "title": "Add export", "status": "open", "source_line": 11 }
    ],
    "text": "<!-- todo-format: 2 -->\n<!-- todo-tool: 0.6.0 -->\n..."
  },
  "warnings": []
}
```

`written` is `true` with `--yes` (and no `--dry-run`); then `backup` is the path of the
`<name>.pre-import` copy when the target already existed, otherwise `null`. Without `--yes`, `text`
holds the converted file when the target does not exist, and `diff` (unified diff) when it does;
neither is present after a write. `checkbox_lines` and `tasks` are always equal; a result that fails
the `todo check` rules or the count is an error (`BAD_VALUE`, exit 1, `details.problems`).

### `todo completions <shell> --json` (`todo.completions.v1`)

`{"shell":"powershell","script":"<the completion script>"}`. Without `--json` the script itself is
printed, ready to pipe into `Invoke-Expression`.

### `todo agents install --json` and `todo agents check --json` (`todo.agents.v1`)

- `install`: `{"file":"AGENTS.md","applied":true,"changed":true,"created":false}`
- `check` (clean): `{"file":"AGENTS.md","status":"current","line":3}`

### `todo search --json` (`todo.search.v1`)

```json
{
  "schema": "todo.search.v1",
  "ok": true,
  "data": {
    "archive": false,
    "query": "parser",
    "count": 1,
    "matches": [
      {
        "id": "T-001",
        "status": "open",
        "title": "Fix parser",
        "field": "title",
        "line": 7,
        "text": "Fix parser"
      }
    ]
  },
  "warnings": []
}
```

### `todo log --json` (`todo.log.v1`)

```json
{
  "schema": "todo.log.v1",
  "ok": true,
  "data": {
    "task": "T-001",
    "count": 1,
    "entries": [
      {
        "time": "2026-11-15T20:00:00+01:00",
        "agent": "alice",
        "command": "claim",
        "arguments": ["claim", "T-001", "--agent", "alice"],
        "tasks": ["T-001"],
        "hash_before": "...",
        "hash_after": "..."
      }
    ]
  },
  "warnings": []
}
```

An entry written by a write that migrated the file (R-MIG-1) also has `"migrated": "TODO.md: format 1 to 2"`; the field is absent otherwise.

### `todo apply --json` (`todo.apply.v1`)

```json
{
  "schema": "todo.apply.v1",
  "ok": true,
  "data": {
    "count": 2,
    "applied": [
      { "index": 1, "op": "claim", "task": "T-001" },
      { "index": 2, "op": "done", "task": "T-001" }
    ]
  },
  "warnings": []
}
```

### `todo done --json` and `todo drop --json` (`newly_ready`, `R-DEP-4`)

A `done` can be refused: `OUT_OF_SCOPE` (exit 1), before anything is written, when `--commit` changed files outside
the task's `files` (the error names them, and `files_outside` lists every one); `UNCOMMITTED_CHANGES` (exit 1), before
any command runs and again after the command passed, when a file inside the task's `files` differs from the commit or
is new (the error lists them as `files_uncommitted`), or when a later commit changed one of them (`later_commits`, from
todo 1.12); and `VERIFY_FAILED` (exit 1) when the `verify` command failed or timed out;
that failed check adds the note `verify failed — <last line>` and leaves the task claimed, and after
`verify_attempts` failures the task is given back as stuck. Also
`VERIFY_NOT_RUN` (exit 5) when no shell could start the command; `todo verify` also refuses with it while
`verify = false`. Each is in the error table below. A `done` with a passing `verify` writes `verified`.

From todo 1.2 the `data` of `done --json` also carries `check`, what happened to the task's `verify` command.
The text output says the same in one line after `<ID>: done ok`:

| `check` | What happened | Text line |
|---|---|---|
| `"passed"` | the command ran and passed | `verify: passed` |
| `"waiting"` | `verify_when = "wave"`: `todo verify --wave` runs it later | `verify: not run yet (todo verify --wave runs it)` |
| `"off"` | `verify = false` in `todo.toml`: nothing runs | `verify: not run (verify = false in todo.toml)` |
| `"skipped"` | `done --no-verify --force`: the check was skipped | `verify: skipped (--no-verify)` |
| `"deferred"` | `done --defer-verify` (from todo 1.4): `todo verify --wave` runs it later | `verify: deferred (todo verify --wave runs it)` |
| `"manual"` | the `verify` line is a hand check, it starts with `manual` (from todo 1.7): nothing ran | `verify: manual (a hand check, not run)` |
| `"none"` | the task has no `verify` command | no line |

`drop` has no `check`. A `done` whose check passed looks like this; the example leaves out the rest of the
`TaskJson` keys:

```json
{
  "schema": "todo.done.v1",
  "ok": true,
  "data": {
    "id": "T-012",
    "status": "done",
    "check": "passed"
  },
  "warnings": []
}
```

When finishing or dropping a task makes other tasks ready, their summaries appear in `"newly_ready"`:

```json
"newly_ready": [
  { "id": "T-003", "priority": "P1", "title": "Follow-up task" }
]
```

A task whose files another agent's live claim holds is left out, as `next` would not hand it out (`R-SCOPE-1`); the text output's `now ready` lines come from the same list.

When it finishes the last unfinished entry below a milestone, the milestone appears in `"ready_to_close"` (`R-MILE-6`). Nothing closes it; `todo done <id>` does. The key is left out when it is empty.

```json
"ready_to_close": [
  { "id": "T-010", "title": "Renderer" }
]
```

From todo 1.12 `data.commit` lists every commit the task records, in the order given: `done --commit` may name
several, repeated or separated by commas (`R-SCOPE-8`).

From todo 1.12 `done` may finish several tasks that share one commit (`R-SCOPE-9`), for example
`todo done T-012 T-013 --commit HEAD`. Then `data` is `{"tasks": [...], "newly_ready": [...], "ready_to_close": [...]}`:
`tasks` holds each finished task with its `check`, and `newly_ready` and `ready_to_close` are as for one task. With one
task `data` keeps the shape above. The example leaves out the rest of the `TaskJson` keys:

```json
{
  "schema": "todo.done.v1",
  "ok": true,
  "data": {
    "tasks": [
      { "id": "T-012", "status": "done", "check": "passed", "commit": ["1a2b3c4"] },
      { "id": "T-013", "status": "done", "check": "passed", "commit": ["1a2b3c4"] }
    ],
    "newly_ready": [
      { "id": "T-003", "priority": "P1", "title": "Follow-up task" }
    ],
    "ready_to_close": [
      { "id": "T-010", "title": "Renderer" }
    ]
  },
  "warnings": []
}
```

### `todo verify <task> --json` and `todo verify --wave --json` (`todo.verify.v1`, `R-VERIFY-1`, `R-VERIFY-2`)

A passing `verify <task>` prints `data` with `task`, `passed: true` and `log` (the path of
`verify/<ID>.log`). A failing one is the `VERIFY_FAILED` error above. The output of the command never
reaches the JSON; it is in the log file.

`verify --retry-given-back` (from todo 1.5, `R-VERIFY-5`) prints the same `data` for the tasks that a failed check gave back and that are still blocked: `passed` lists the tasks made `done` again, `failed` the ones whose check still fails (nothing is written for them), and `given_back` is empty. `list --given-back --json` keeps only those tasks in `data.tasks`.

`verify --wave --only <IDS>` and `verify --retry-given-back --only <IDS>` (from todo 1.6, `R-VERIFY-6`) print the same `data` for the listed tasks only. With `--dry-run` they print `data` with `dry_run: true` and `would_check` (the IDs that would run) and run nothing. `verify --mark-verified` prints `data.marked` (the IDs it wrote `verified` on), or with `--dry-run` `dry_run: true` and `would_mark`.

`verify --wave` and `verify --retry-given-back` also print `manual` (from todo 1.7, `R-VERIFY-7`): the IDs whose `verify` line is a hand check, which is never run or given back; the key is left out when there are none.

`verify --wave` prints `data` with `checked` (the number of done tasks that were checked), `passed`
(the IDs that passed), `failed` (one object per failed task: `task`, `exit_code`, `last_line`, `timed_out` and
`log`) and `given_back` (the IDs given back as `stuck`). It is `ok: true` with exit 1 when anything
failed, as `align` is. `timed_out` is `true` when the check was stopped after `verify_timeout_seconds`, and
`false` when the command exited with a failing code (R-VERIFY-3), so a stopped check is told apart from one
that failed.

From todo 1.9 (`R-VERIFY-9`) `verify --wave` and `verify --retry-given-back` also print `runs`: one
object per command that ran, with `tasks` (the IDs whose `verify` line is that command; it ran once for
all of them), `command`, `passed` (bool) and `seconds` (the time it took, one decimal). With
`--jobs` above 1 the objects are in the order the runs ended. `checked` still counts tasks; a failed
group has one `failed` object per task, all with the same log text.

```json
{
  "schema": "todo.verify.v1",
  "ok": true,
  "data": {
    "checked": 2,
    "passed": ["T-001"],
    "failed": [
      { "task": "T-002", "exit_code": 1, "last_line": "2 tests failed", "timed_out": false, "log": "…/verify/T-002.log" }
    ],
    "given_back": ["T-002"],
    "runs": [
      { "tasks": ["T-001"], "command": "cargo test --test cmd_a", "passed": true, "seconds": 41.2 },
      { "tasks": ["T-002"], "command": "cargo test --test cmd_b", "passed": false, "seconds": 3.1 }
    ]
  },
  "warnings": []
}
```

### Sessions: `fields.session`, `todo release --session --json`, `todo session-end --json` (`R-CLAIM-7`)

- A claim made with a session shows it in the task's `fields`: `{"fields":{"session":"6f0c1c2e-…"}}`.
- `release --session <id> --json` has the same shape as the other bulk releases
  (`todo.release.v1`): `{"released":[<TaskJson>…],"count":2}`.
- The hidden `session-end` command (the `SessionEnd` hook; `--json` is for tests and scripts) prints
  `todo.session-end.v1` with `{"session":"6f0c1c2e-…","released":[<TaskJson>…],"count":1}`;
  `session` is `null` when neither the hook input nor the environment names one.

### `todo edit --json`, `todo hooks --json`, `todo guard --json`, `todo skill --json`

- `edit`: `{"file":"TODO.md","editor":"notepad","clean":true,"problems":0}`
- `hooks`: `{"file":".claude/settings.json","action":"install","applied":true,"changed":true,"backup":".claude/settings.json.bak"}`
- `guard`: `{"allowed":true,"target":"src/main.rs"}`
- `skill`: `{"file":".claude/skills/todo/SKILL.md","applied":true,"changed":true,"created":true}`

### `todo align --json` (`todo.align.v1`, `R-GIT-1`)

```json
{"clean":false,"count":1,"findings":[
  {"task":"T-002","line":28,"kind":"COMMITTED_NOT_DONE","commits":["7d23e38"]}
]}
```

`kind` is `COMMITTED_NOT_DONE`, `DONE_WITHOUT_COMMIT`, `COMMIT_MISSING` or (from todo 1.4, with
`--branch <ref>`) `COMMIT_NOT_ON_BRANCH`. A `COMMIT_MISSING` finding also carries `suggested`, the commits
whose subject starts with the task's ID, when there are any. With findings the
envelope is still `"ok":true` and the exit code is 1. Without usable git history the result is an
error envelope with `NO_GIT_HISTORY` and exit 5.

### `todo merge-driver install|uninstall --json` (`todo.merge-driver.v1`, `R-GIT-3`)

```json
{"action":"install","changed":true,"attributes_file":"C:\work\shop\.gitattributes","path":"TODO.md"}
```

`merge-driver run` is called by git and prints nothing on success.

### `todo scan --json` (`todo.scan.v1`, `R-DISC-1`)

```json
{"count":1,"found":[{"path":"src/a.rs","line":1,"text":"TODO: tidy this"}],"added":["T-002"]}
```

`text` is the comment from the marker on; `added` (the new task IDs) is present only with `--add`.

### `todo schema --json` (`todo.schema.v1`, `R-SCHEMA-1`)

`data` has `tool`, `version`, `commit`, `envelope`, `exit_codes` (`{code, meaning}`),
`error_codes`, `task` (the `TaskJson` fields), `global_options` and `commands`. Each command is
`{"name","schema","summary","subcommands":[…],"arguments":[…],"options":[…]}`, and each option
`{"name","value_name","required","repeatable","help"}`. `todo schema <command>` returns just that
command.

### `todo report --html --json` (`todo.report.v1`, `R-REPORT-1`)

`data` has `path` (the file written, as a full path), `bytes` (its size) and `opened` (`true` only
when `--open` started the program). The page itself is HTML, not part of the JSON. The `--all` page
(R-REPORT-2), written with `todo report --html --all --json`, has the same `data`, and from 1.11
`pages_folder`: the folder with the page of each project, or `null` when no project can be shown.

The page shows the planning state (`R-REPORT-3`) in the closed part *For the planner*, under More: the open
tasks per level, the tasks not ready for lack of detail, the tasks given back with their attempts, the tasks kept
above the target level, and the number of waves. The JSON does not repeat these counts; `todo plan --json` and `todo summary --json` do.

```json
{
  "schema": "todo.report.v1",
  "ok": true,
  "data": {
    "path": "C:\\Project\\todo\\.todo\\report.html",
    "bytes": 48213,
    "opened": false
  },
  "warnings": []
}
```

### `by` field (`R-WRITE-16`)

`done` may add `{"fields":{"by":"reyna-gh"}}` to the task: the person who finished it, after
`.mailmap`. Never an email address.

### `todo project add --json` (`todo.project.v1`, `R-PROJ-1`)

```json
{
  "schema": "todo.project.v1",
  "ok": true,
  "data": {
    "project": { "name": "renderer", "path": "C:\\Projekte\\Grafik Engine\\TODO.md", "added": "2026-11-19T10:00+01:00" },
    "register": "C:\\Users\\Example\\AppData\\Local\\todo\\projects.json"
  },
  "warnings": []
}
```

`register` is the file that holds the projects: `%LOCALAPPDATA%\todo\projects.json`, or the file
named by `TODO_REGISTER`. The same file, or the same name, as a project already registered is refused
with `DUPLICATE_PROJECT`.

### `todo project remove <name|path> --json` (`todo.project.v1`, `R-PROJ-1`)

```json
{
  "schema": "todo.project.v1",
  "ok": true,
  "data": {
    "removed": { "name": "renderer", "path": "C:\\Projekte\\Grafik Engine\\TODO.md", "added": "2026-11-19T10:00+01:00" },
    "register": "C:\\Users\\Example\\AppData\\Local\\todo\\projects.json"
  },
  "warnings": []
}
```

### `todo project list --json` (`todo.project.v1`, `R-PROJ-1`)

```json
{
  "schema": "todo.project.v1",
  "ok": true,
  "data": {
    "projects": [
      { "name": "renderer", "path": "C:\\Projekte\\Grafik Engine\\TODO.md", "added": "2026-11-19T10:00+01:00" }
    ],
    "register": "C:\\Users\\Example\\AppData\\Local\\todo\\projects.json"
  },
  "warnings": []
}
```

`projects` is empty when the register has no project yet, or does not exist yet.

### `todo overview --json` (`todo.projects.v1`, `R-PROJ-2`)

The schema is `todo.projects.v1`, not `todo.overview.v1`: that name is the one of `todo --json`
with no command, which lists the commands above. The overview reads only the register and each
project's `TODO.md`, never searches folders and writes nothing.

```json
{
  "schema": "todo.projects.v1",
  "ok": true,
  "data": {
    "projects": [
      {
        "name": "renderer",
        "path": "C:\\Projekte\\Grafik Engine\\TODO.md",
        "added": "2026-11-19T10:00+01:00",
        "problem": null,
        "format_version": 2,
        "tool_stamp": "0.6.0",
        "needs_migration": false,
        "tasks": { "open": 2, "claimed": 1, "blocked": 0, "done": 3, "dropped": 0, "total": 6 },
        "milestones": { "done": 0, "total": 1 },
        "stale_claims": 0,
        "open_questions": 1
      },
      {
        "name": "archiv",
        "path": "D:\\Archiv\\TODO.md",
        "added": "2026-11-10T09:00+01:00",
        "problem": { "code": "NO_FILE", "message": "TODO.md not found" },
        "format_version": null,
        "tool_stamp": null,
        "needs_migration": null,
        "tasks": null,
        "milestones": null,
        "stale_claims": null,
        "open_questions": null
      }
    ],
    "register": "C:\\Users\\Example\\AppData\\Local\\todo\\projects.json"
  },
  "warnings": []
}
```

- Each figure comes from the project's `TODO.md` (not its archive). `tasks` counts tasks per status;
  `milestones` counts the top-level milestones that are done, out of those not dropped; `stale_claims`
  and `open_questions` are as in `summary`.
- `problem` is set when the file is gone, cannot be read, has a problem that blocks writes, or is in a
  format this todo does not know (`TOOL_TOO_OLD`); the figures are then `null`, and the other
  projects are still shown. The exit code is 0.
- `needs_migration` is `true` when the format is older than this todo's, or the stamp is missing or
  older than the running todo: `todo migrate --yes` brings the file up to date.
- `format_version` is 1 when the file has no format line.

---

## Error Codes (`R-OUT-2`, `R-OUT-3`)

| Code | Exit | Meaning | Example |
|---|---|---|---|
| `NO_FILE` | 4 | `TODO.md` or `@path` file not found; for `project add`, a folder that is not there or has no `TODO.md`; no folder for the project register | `{"code":"NO_FILE","message":"no TODO.md found"}` |
| `NO_AGENT` | 2 | Write command without `--agent` or `TODO_AGENT` | `{"code":"NO_AGENT","message":"missing agent name: pass --agent <name> or set TODO_AGENT"}` |
| `USAGE` | 2 | Invalid CLI flags, arguments, or agent name | `{"code":"USAGE","message":"invalid agent name \"bad name\""}` |
| `NOT_FOUND` | 1 | Task, snapshot, target file, or registered project not found | `{"code":"NOT_FOUND","message":"task T-999 not found","task":"T-999"}` |
| `AMBIGUOUS` | 1 | Title substring matched multiple tasks | `{"code":"AMBIGUOUS","message":"\"retry\" matched 2 tasks","candidates":["T-001","T-002"]}` |
| `ALREADY_CLAIMED` | 1 | Task is already claimed by another agent | `{"code":"ALREADY_CLAIMED","message":"T-012 is claimed by bob","owner":"bob","task":"T-012"}` |
| `NOT_OWNER` | 1 | Task or lease belongs to another agent without `--force` | `{"code":"NOT_OWNER","message":"T-012 is owned by bob; pass --force","owner":"bob","task":"T-012"}` |
| `BAD_TRANSITION` | 1 | Disallowed status transition (R-WRITE-9; e.g. `unblock` on an open task) | `{"code":"BAD_TRANSITION","message":"cannot unblock task T-012 while status is open; allowed from open: claim, block, done, drop","task":"T-012"}` |
| `DUPLICATE_TITLE` | 1 | `add` title matches an existing task | `{"code":"DUPLICATE_TITLE","message":"task with title \"Setup\" already exists"}` |
| `UNKNOWN_SECTION` | 1 | Named `--section` does not exist, or `add` has no `--section` while the file has several sections and no `default_section` (R-WRITE-1) | `{"code":"UNKNOWN_SECTION","message":"multiple sections exist; pass --section <name>. Available sections: Now, Later"}` |
| `AMBIGUOUS_SECTION` | 1 | A `--section` name matches more than one section | `{"code":"AMBIGUOUS_SECTION","message":"section 'Next' is ambiguous (matches: Next steps, Next release); available sections: Next steps, Next release"}` |
| `MISSING_FIELD` | 1 | Required field (e.g. `priority`) missing on `add` | `{"code":"MISSING_FIELD","message":"missing required field: priority"}` |
| `BAD_VALUE` | 1 | Invalid field, config, snapshot number, or `check` failure (refused by a rule: R-WRITE-18, R-MILE-1) | `{"code":"BAD_VALUE","message":"invalid priority \"P9\""}` |
| `BUSY` | 3 | Write lock held by another process past wait timeout | `{"code":"BUSY","message":"write lock busy: held by agent bob","owner":"bob"}` |
| `LEASE_HELD` | 3 | Manual editing lease held by another agent | `{"code":"LEASE_HELD","message":"manual lease held by alice until ...","owner":"alice"}` |
| `CHANGED_DURING_WRITE` | 3 | Target file changed on disk between read and replace | `{"code":"CHANGED_DURING_WRITE","message":"TODO.md changed on disk during write"}` |
| `UNSAFE_FILE` | 4 | Invalid UTF-8, conflict markers, unclosed fence/comment, duplicate ID, `init` target exists, or a project register that is not valid JSON of this format | `{"code":"UNSAFE_FILE","message":"TODO.md:4: git conflict marker"}` |
| `READ_ONLY` | 4 | Target file is read-only | `{"code":"READ_ONLY","message":"TODO.md is read-only"}` |
| `WRITE_FAILED` | 4 | Atomic write or rename failed | `{"code":"WRITE_FAILED","message":"failed writing temporary file"}` |
| `NO_GIT_HISTORY` | 5 | `align` without git, outside a repository, in a shallow clone or with no commits | `{"code":"NO_GIT_HISTORY","message":"not inside a git repository"}` |
| `TOOL_TOO_OLD` | 4 | `TODO.md`, the archive or the project register names a format version this todo does not know; update todo first (R-VER-2) | `{"code":"TOOL_TOO_OLD","message":"format version 3 is newer than this todo 0.7.0 supports; ...","line":1,"file":"TODO.md"}` |
| `FILES_BUSY` | 1 | `claim` of a task whose `files` overlap a task another agent holds (R-SCOPE-1, R-CLAIM-2); `--force` overrides it | `{"code":"FILES_BUSY","message":"task T-002 shares files with T-001 (claimed by alice); pass --force to claim it anyway","task":"T-002","files_busy":["T-001"]}` |
| `OUT_OF_SCOPE` | 1 | `done --commit` whose commit changed files outside the task's `files` (R-SCOPE-2); the message names the way without `--force` (`todo set <task> --add-files <files> --note <why>`) and counts more than 5 files by folder (R-SCOPE-10); `files_outside` always has every file; `--force` finishes it and notes the files | `{"code":"OUT_OF_SCOPE","message":"T-001 changed files outside its files: other/x.txt; add them with todo set T-001 --add-files <files> --note <why>, name every task this commit finishes in one done, or pass --force to finish it anyway","task":"T-001","files_outside":["other/x.txt"]}` |
| `UNCOMMITTED_CHANGES` | 1 | `done --commit` on a task whose `files` hold changes that the commit does not hold (R-SCOPE-3), or that a later commit changed (R-SCOPE-8); `files_uncommitted` lists every such file, and `later_commits` (from todo 1.12) lists the files a later commit changed as `{"file": "b.txt", "commit": "9cc2ad2"}`, left out when there are none; `--force` finishes it and notes the files | `{"code":"UNCOMMITTED_CHANGES","message":"T-001 has changes in its files that the commit does not hold: src/a.rs; commit them and run done again with --commit HEAD, or pass --force to finish it anyway","task":"T-001","files_uncommitted":["src/a.rs"]}` |
| `DUPLICATE_PROJECT` | 1 | `project add` for a file, or a name, that the project register already has (R-PROJ-1) | `{"code":"DUPLICATE_PROJECT","message":"C:\\Projekte\\TODO.md is already registered as renderer"}` |
| `VERIFY_FAILED` | 1 | A task's `verify` command failed or timed out: `done` is refused (the task stays claimed, or is given back as `stuck`), or `todo verify <task>` failed (R-VERIFY-1) | `{"code":"VERIFY_FAILED","message":"verify of T-012 failed (exit code 1), so T-012 is not done and stays claimed: tests failed","task":"T-012","exit_code":1,"last_line":"tests failed","timed_out":false,"log":"C:\\Projekte\\.git\\todo\\TODO.md\\verify\\T-012.log"}` |
| `VERIFY_TOO_LONG` | 1 | `done` on a task whose `verify` line matches a long-build pattern of `verify_refuse`; nothing ran or was written; `--allow-long-verify` runs it (R-VERIFY-8) | `{"code":"VERIFY_TOO_LONG","message":"the verify line of T-001 matches the long-build pattern \"pnpm build\" (verify_refuse), so it was not run; ...","pattern":"pnpm build"}` |
| `VERIFY_NOT_RUN` | 5 | A `verify` command could not run: no shell could start, or `verify = false` in `todo.toml`; nothing is written (R-VERIFY-1) | `{"code":"VERIFY_NOT_RUN","message":"verify commands are off: verify = false in todo.toml"}` |

From todo 1.12 a refusal or `--force` note that names more than five files (`R-SCOPE-10`) counts them by top folder,
the largest first, at most five folders, for example `61 files in 08ca7bd (crates/ 38, src/ 15, tests/ 6, ./ 2)` for
`OUT_OF_SCOPE`: `./` stands for the files next to `TODO.md`, and the folders left out are one last part, `4 in other
folders`. The JSON error always has every file, in `files_outside` or `files_uncommitted`.

### `TOOL_TOO_OLD` (`R-VER-2`)

A `TODO.md` or archive whose format line names a version this todo does not know (for example
`<!-- todo-format: 3 -->` for todo 0.6) stops every command that reads or changes task content, with
exit 4 and the error below. The message names the version stamped in the file's tool line and the
running version. Nothing is written. Run `todo help update --json` for the steps that update todo.

```json
{
  "schema": "todo.list.v1",
  "ok": false,
  "error": {
    "code": "TOOL_TOO_OLD",
    "message": "format version 3 is newer than this todo 0.7.0 supports; the file was last written by todo 0.9.0. Update the todo executable first (`todo help update`).",
    "line": 1,
    "file": "TODO.md"
  },
  "warnings": []
}
```

`where --json` still succeeds for such a file. It shows `format_version` (3), `tool_stamp` (`0.9.0`)
and `running_version` (`0.7.0`), leaves out `counts` because the tasks are not read, and warns on the
format line and the tool line.
