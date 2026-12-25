---
name: visuals
description: "Draws charts, number cards and diagrams in the answer: bar, line, pie, mind map, flowchart, timeline. Use when numbers are compared or change over time, or when steps, parts or relations are easier to see than to read."
---

# Visuals

Write one of these code blocks in your answer and the app draws it. There is nothing to call. Names and numbers come from the user's message, a tool or an earlier answer.

Asked "Tea 12, coffee 30, juice 9 as a chart", answer:

Coffee sells more than tea and juice together.

```chart
bar | Drinks sold | cups
Tea, 12
Coffee, 30
Juice, 9
```

The first word is the kind: `bar` compares things, `line` shows change over time, `pie` shows shares of a whole, `stack` shows parts inside totals. Then the title and the unit. More kinds: `references/charts.md`.

Several series, with their names in the first row:

```chart
line | Rain | mm
month, 2025, 2026
Jan, 40, 52
Feb, 35, 41
```

Two to six key figures:

```stats
Orders: 340 | 12 more than May
Refunds: 4
```

Steps:

```mermaid
flowchart TD
    A[Order arrives] --> B{In stock?}
    B -->|Yes| C[Ship it]
    B -->|No| D[Tell the customer]
```

A topic and its parts, by indentation only:

```mermaid
mindmap
  root((Garden))
    Plants
      Roses
    Tools
```

A whole web page or small app: one `html` block that starts with `<!doctype html>`, with all style and script inside and no files from the internet. It opens beside the chat.

Who talks to whom (`sequenceDiagram`), dates (`timeline`) and others: `references/diagrams.md`.

Rules:
1. One visual with one or two sentences. Do not repeat its numbers in text.
2. Numbers go in a `chart` block, never in `mermaid`. Rows hold plain numbers, without unit or thousands separator.
3. If you made up sample numbers, say so in the title.
4. A single number, a yes or no, or a short list stays text.
5. Use the user's language for titles and names.
