# Project Code

The Code page of the Cluaiz App uses this skill to let a model work on the open project.

```mermaid
flowchart LR
    M["Model"] --> E["Engine: asks for approval"]
    E --> P["scripts/project.py in the project folder"]
    P --> F["Files of the project"]
    P --> C["npm, node, python, git or cargo"]
```

The Engine supplies the working directory and approval policy. Use project_read for UTF-8 text, project_write for exclusive creation and project_edit for a unique literal replacement. Read again if the source changed. project_build invokes npm run build at the open project root. For a named subfolder use project_build_in. Both require a local package.json so npm cannot pick an ancestor by mistake. project_terminal takes an argument list and an optional project folder. Programs run with host permissions. Review commands and package scripts before approval.
