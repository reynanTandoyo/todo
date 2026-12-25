<!-- dossier-format: 1 -->
# DEC-086 · The all-projects page follows docs/report-all-mockup.html and links to each project's own page

- kind: decision
- status: approved
- created: 2026-12-25T10:19:55+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-25T10:19:55+01:00 by reyna
- valid-from: 2026-12-25T10:19:55+01:00
- task: T-207
- topic: report
- supersedes: DEC-058
- code: src/report/index, docs/report-all-mockup.html, docs/requirements.md
- history: 2026-12-25T10:19:55+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-25T10:19:55+01:00 reyna via reyna - claude opus 5.6: approved

## Decision

The page for all projects (report --html --all) is the one drawn in docs/report-all-mockup.html: Needs you for all projects first, then one box per project, the one changed last first, with bar, counts, the last 7 days and the last change. Each name links to that project's own page, written into a folder beside the page.

## Reason

The owner saw the drawing on 2026-12-25 and said to start. With several projects the first question is which one needs the owner; everything else is on the page of the project.

## Rejected

All lists of every project on one page, as in v0.8: long, and nothing shows what needs the owner. Milestones ready to close in Needs you: closing them is the planner's work, not the owner's.
