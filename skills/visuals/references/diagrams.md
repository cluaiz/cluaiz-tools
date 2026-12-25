# Diagram kinds

Language `mermaid`. The first line is the kind. Keep it under 15 boxes, with names of one to five words.

- `flowchart TD` (down) or `flowchart LR` (to the right): `a["Order placed"] --> b{"Paid?"}`, then `b -->|yes| c["Ship it"]`
- `mindmap`: the topic on the next line as `root(("Topic"))`; each level below it is two spaces further in
- `sequenceDiagram`: `User->>Shop: Order`, and the answer `Shop-->>User: Receipt`
- `timeline`: `title Name`, then `2024 : What happened`
- `gantt`: `dateFormat YYYY-MM-DD`, `section Name`, then `Task : 2026-01-05, 7d`
- `stateDiagram-v2`: `Draft --> Review : sent`
- `erDiagram`: `CUSTOMER ||--o{ ORDER : places`

Rules:
1. Put every text of a flowchart in double quotes; brackets, `#`, `;` and quotes inside a text break it.
2. An id is one word of Latin letters (`a`, `pay1`), never `end`. The text may be in any language.
3. One statement per line. No colours and no styles: the App gives the diagram its own.
