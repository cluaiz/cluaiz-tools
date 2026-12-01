<!-- Fill in every section. The "PR check" fails while a section is empty. See CONTRIBUTING.md. -->

## What and why

<!-- One or two sentences: which tool, what changed, and why it is needed. -->

## Issue

<!-- Closes #123 (the bug report or the tool proposal) -->

## How it was tested

<!-- The validate.py output, the install into a clean CLUAIZ_HOME, the model and the prompt you used, and what the
     tool answered. Put long output inside <details>. -->

<details>
<summary>Commands and output</summary>

```text

```

</details>

## Machine

<!-- OS, the Engine version (cluaiz --version), the model (around 4B, 8K context) and its file. -->

## Tested against

<!-- The main commit you built on (git rev-parse --short HEAD) and the Engine release you used. -->

## Status

<!-- Write one: "tested and working", or "partly tested" followed by what was not tested and why. -->

## Checklist

- [ ] `python skills/tool-creator/scripts/validate.py <tool folder>` reports no errors.
- [ ] The tool's version is raised in `package.json` (a new tool starts at `1.0.0`).
- [ ] The checklist in `docs/get-started/contributing.md` is done.
- [ ] No secrets and no compiled files.
- [ ] One tool or one fix in this pull request; the title is `type(scope): description`.
