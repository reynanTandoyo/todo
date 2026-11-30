<!-- dossier-format: 1 -->
# DEC-075 · From v1.3 the status page writes each step of the chains once, in a template, an

- kind: decision
- status: approved
- created: 2026-11-30T19:32:20+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-11-30T19:32:20+01:00 by reyna
- valid-from: 2026-11-30T19:32:20+01:00
- task: T-277
- tags: report,chain,page-size,script
- topic: report
- code: src/report/page
- history: 2026-11-30T19:32:20+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-11-30T19:32:20+01:00 reyna via reyna - claude opus 5.5: approved

## Decision

From v1.3 the status page writes each step of the chains once, in a template, and a chain part holds only positions that the page's script draws as lines the first time it is opened; without scripts an opened chain names the entries before and after the task by ID (R-REPORT-7 no longer says the chain needs no script)

## Reason

the repeated steps made the dossier project's page 2.6 MB (FND-064); writing each step once brings it to about 0.85 MB with the same lines; shorter markup without a script saves at most about 40 percent, and showing only the direct neighbours loses the paths that R-REPORT-7 exists for
