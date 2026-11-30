<!-- dossier-format: 1 -->
# FND-064 · On the dossier project's TODO.md (558 tasks), todo 1.2.0 report --html writes 2,

- kind: finding
- status: approved
- created: 2026-11-30T19:32:11+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-11-30T19:32:11+01:00 by reyna
- valid-from: 2026-11-30T19:32:11+01:00
- task: T-277
- tags: report,chain,page-size,html
- topic: report
- code: src/report/page/chain_html.rs
- history: 2026-11-30T19:32:11+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-11-30T19:32:11+01:00 reyna via reyna - claude opus 5.5: approved

## Observation

On the dossier project's TODO.md (558 tasks), todo 1.2.0 report --html writes 2,618 KB, of which the Show chain parts are 1,827 KB (70%): 473 parts hold 10,026 steps but only 431 different ones; the rest of the page is about 1.4 KB per task. On this repository's page (984 KB) the chains are 539 KB (55%), 2,747 steps for 148 different ones

## Evidence

GitHub issue 1; todo report --html --out on both projects, measured with a script on 2026-11-30
