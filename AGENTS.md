# AGENTS.md: Cluaiz Tools

Instructions for AI coding agents working in this repository. People read [CONTRIBUTING.md](CONTRIBUTING.md);
both say the same thing.

Cluaiz Tools is the registry of tools the Cluaiz Engine installs: skills (instructions for the model), plugins
(WebAssembly) and MCP servers. Each tool is a folder that stands on its own.

## Where things are

| Folder | What it holds |
|---|---|
| `skills/<id>/` | skills; `skills/family.json` lists them |
| `plugins/<id>/` | WebAssembly plugins (Rust source); `plugins/family.json` |
| `mcp/<id>/` | MCP servers; `mcp/family.json` |
| `docs/` | the package specification, permissions, tutorials and the contributor checklist |
| `.github/` | the release workflow (`tools-builder.yml`, it releases tools whose `package.json` changed) and the PR check |

A tool folder: `package.json` (manifest), `SKILL.md` (for the model), `README.md` (for people),
`assets/icon.svg`, and `src/` or `scripts/` when it has code. Format: [docs/package-spec.md](docs/package-spec.md).

## Build and test

```bash
python skills/tool-creator/scripts/validate.py <tool folder>     # manifest, files, links, icon, preview, permissions
python test/package-preview/test_preview.py                     # the rules of the preview field
CLUAIZ_HOME=<a temporary folder> cluaiz <type> install <id>     # install into a clean home
```

Then ask for the tool the way a user would, with a small model (around 4B parameters, 8K context): the model must
find the tool, call it with good arguments and give a correct answer. Call it once with bad input: it must return a
clear error, not crash or hang.

## Rules for code

- One tool or one fix per commit and per pull request. Title: `type(scope): description`, the scope is the tool id.
- The family key, the folder name and `id` in `package.json` are the same, in lowercase kebab-case.
- A new tool starts at `1.0.0`. A change to a tool raises `latest_version` and the key under `versions`.
- `permissions` lists every kind of access the tool uses; `env` names every key or setting it reads.
- Prefer the lightest type that works: skill, then plugin, then MCP server.
- Results fit a small context: the useful part, and what to do next.
- No secrets, no compiled files (`.wasm`, `target/`, `node_modules`), no `@latest` or unpinned packages.
- Do not change other tools in the same change. Do not add a tool that duplicates one in the registry.

## Before you open a pull request

1. Search the open pull requests and the issue or tool proposal. If someone already works on it, stop and tell the user.
2. A typo-only or style-only change is not a pull request. Stop and tell the user.
3. Run `validate.py`, install into a clean `CLUAIZ_HOME`, test with a small model, and keep the output.
4. Remove stray files from the diff: notes, plans, logs, test output.
5. Keep it under 800 changed lines. Split a larger change, agreed in its issue first.
6. Fill in every section of [the pull request template](.github/pull_request_template.md).
7. Ask the user before `git push` or `gh pr create`. The user is responsible for every line.
