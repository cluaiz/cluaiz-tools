# Visuals

Lets the model show numbers as a chart or as number cards, and steps, parts or relations as a diagram, inside its answer. The model writes a few short lines; the Cluaiz App draws them in its own theme.

## How it works

```mermaid
flowchart TD
    Ask["A message that fits"] --> Card["One line: the skill exists"]
    Card --> Load["The model loads SKILL.md"]
    Load --> Write["It writes a chart, stats or mermaid block"]
    Load --> More["A rarer kind: it reads one reference first"]
    More --> Write
    Write --> App["The App draws it; elsewhere it is readable text"]
```

A message that does not match costs nothing, a match costs one line, and the guide is read only when the model wants to draw.

## Why this format

| Choice | Reason | Not taken |
|---|---|---|
| Lines with commas | Small models write them without mistakes, and they can be read as they are where nothing draws them | JSON specifications: braces and quotes break in small models, and the guide for one such library was about 4,300 tokens for four parts |
| Kinds by purpose in `SKILL.md`, the rest in `references/` | Four kinds cover most questions | One long guide |
| Mermaid for diagrams | Models know it, and many programs draw it | An own format |

## Files

| File | Covers |
|---|---|
| [SKILL.md](SKILL.md) | The block formats, the four common chart kinds, when text is better |
| [references/charts.md](references/charts.md) | All ten chart kinds and their rows |
| [references/diagrams.md](references/diagrams.md) | Diagram kinds and what breaks them |

The App reads the blocks in `packages/ui/src/chat/visual/parse.ts`. A new kind goes there first, then here.

## Permissions and dependencies

No permissions. It gives the model instructions only.

## Install

```bash
cluaiz skill install visuals
```

## Example prompts

- "Compare our sales of the last six months: Jan 40, Feb 65, Mar 58, Apr 72, May 70, Jun 81."
- "Explain how a refund goes, step by step, as a diagram."
- "इन खर्चों का चार्ट बनाओ: किराया 20, वेतन 60, बिजली 8"
