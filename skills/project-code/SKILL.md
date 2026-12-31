---
name: project-code
description: "Read, create and edit project files or run a project build and terminal commands in the open folder. Use when the user asks to change, build or check the code of the open project."
---

# Project Code

Use project-relative paths. For an npm build call project_build with {} at the root. Only for an explicitly requested subfolder use project_build_in with its relative folder. Read the error, use project_read before project_edit, or project_write for a missing file, then repeat the failed check. Pass a list of arguments to project_terminal. Never retry denied work. Report exit codes and actual files.
