# Browser

Lets a model use a real Chromium browser through [agent-browser](https://github.com/vercel-labs/agent-browser): open pages, read them, click, type, and take screenshots. It also tests a website: script errors, console messages, failed requests, and an accessibility audit.

```text
Test the sign-up form on http://localhost:3000 and tell me what is broken.
```

## Technical Specification

- **Purpose:** Provides full browser automation, interactive DOM snapshots, console/network diagnostics, and accessibility auditing for JavaScript-rendered websites and local development servers.
- **Package Type:** MCP Server (`npx -y agent-browser@0.41.2 mcp --tools core,debug,network`)
- **Platform Support:** Tested on Windows; requires Node.js and a Chromium browser.
- **Security Boundary:** Runs in an isolated browser profile; `expose` in `package.json` restricts the model to 24 listed tools and blocks arbitrary page JavaScript evaluation (`eval`).

## System Architecture & Execution Flow

```mermaid
sequenceDiagram
    actor User as "User"
    participant Engine as "Cluaiz Engine (expose Filter)"
    participant MCP as "agent-browser MCP Server (stdio)"
    participant Chromium as "Isolated Chromium Profile"

    User->>Engine: "Test localhost:3000 sign-up form"
    Engine->>MCP: "1. agent_browser_open(url)"
    MCP->>Chromium: "Launch / navigate isolated tab"
    Engine->>MCP: "2. agent_browser_snapshot(interactive: true)"
    MCP-->>Engine: "Element refs (@e1, @e2, ...) & accessibility tree"
    Engine->>MCP: "3. agent_browser_fill / click + console / network audit"
    Chromium-->>MCP: "DOM state, console errors & HTTP status codes"
    MCP-->>Engine: "Bounded diagnostic report"
    Engine-->>User: "Test findings & broken form elements"
```

## What It Needs

- **Node**, for `npx`. It downloads `agent-browser` the first time.
- **A Chromium browser.** It finds an installed one, such as Chrome or Brave. If there is none, run `npx -y agent-browser@0.41.2 install` once, which downloads Chrome for Testing.

Firefox and Safari are not supported.

## What the Model Can Reach

The browser runs in its own window and profile, so the model does not get your logins. `expose` in `package.json` gives the model 24 of the server's tools. It cannot run JavaScript in a page, change certificate settings, or pass extra arguments, and the Engine refuses such a call.

The model can open any address the browser can, including local ones such as `http://localhost:3000`, so a website under development can be tested. Calls ask for approval unless you allow them.

## Settings

The browser runs without a window, and closes itself after 5 minutes without a call. There are two ways to see it:

- **For one task:** ask the model to show you, and it opens the browser with a window.
- **Always:**

```bash
cluaiz mcp config browser AGENT_BROWSER_HEADED 1
```

Or set the system environment variable `AGENT_BROWSER_HEADED=1`, which the Engine reads first.

Set it to an empty value to hide the window again. A change applies when the server next starts.

Switching between hidden and visible restarts the browser, which loses the open page. The window shows what happens on the page, but no mouse pointer is drawn.

The browser belongs to the Cluaiz session: it closes when the session ends, for example when a one-off `cluaiz agent -p "..."` task finishes. To keep looking at a page, use `cluaiz agent` and keep the session open.

## Watching a Running Browser

To watch the browser at any time, including a hidden one, without restarting it:

```bash
npx -y agent-browser@0.41.2 dashboard
```

Then open the address it prints, which is `http://localhost:4848` by default. It shows the open page live, its address and tabs, and the commands that ran after you opened it, with console and network tabs. You can click on the page there. Stop it with `npx -y agent-browser@0.41.2 dashboard stop`.

If something else already uses that port, the command still prints the address but the dashboard does not start. Choose another port:

```bash
npx -y agent-browser@0.41.2 dashboard start --port 4857
```

## Permissions and dependencies

| Permission | At install | Info |
|---|---|---|
| Internet (`network`): full: any public host | Allowed | Opens the web pages that are chosen, including local addresses |
| Programs (`programs`): `chrome`, `msedge`, `brave`, `chromium` | Not allowed, asked for (sensitive) | Starts a Chromium browser installed on this computer, such as Chrome, Edge or Brave |
| Files (`files`): `create` in the workspace | Not allowed, asked for (sensitive) | Saves a screenshot to the path it is given |

While a permission is refused, the Engine asks before each call. The tool runs as a normal program, so the Engine cannot block that access itself.

Allow or refuse them with `cluaiz mcp permission browser [<permission> on|off]`, the App's tool page, or `tools.set_settings`. In `strict` mode every permission is asked for at install.

| Setting (`env`) | Need | Info |
|---|---|---|
| `AGENT_BROWSER_HEADED` | optional | Set to 1 to show the browser window |

The Engine reads each from the system environment variable of that name first; otherwise set it with `cluaiz mcp config browser <NAME>`. Values are hidden and never stored in the tool's folder.

No dependencies.

## Installation & Status

```bash
cluaiz mcp install browser
```

## Navigation checks

Run 150 on Linux used the pinned MCP server with a local JavaScript fixture.
The 20 calls covered a delayed price, a click, history in both directions,
reload and a PNG screenshot. Use the run's nav150.py with nav150.sh to repeat
the sequence inside an isolated browser. Wait for the element to be attached
before reading text below the viewport. Scroll to it before clicking.

## Resource controls

A network route with abort set to true stops matching requests before the
browser downloads them. Choose the resource types and URL pattern before
opening the page. Remove only that pattern after the task. The model gets
no mock response, certificate or script arguments.

Run 150 used media150.py and media150.sh on two local origins. The fixture
received nine requests normally and two with image, font, stylesheet, media
and script blocked. The frame still loaded. Blocking the script also stopped
the text update. A different port tests a second origin on the same host.

## Pending

| Check | Where |
| --- | --- |
| Repeat the navigation sequence through the installed package | Engine MCP client |

## Element HTML

`agent_browser_get_html` reads an element's rendered inner HTML. Select body
for the rendered document body. It does not return outer HTML or original
response bytes. The pinned 0.41.2 server offers this action only in its all
profile; Engine `expose` still filters both listed tools and actual calls.
Only selector is exposed. Eval, extraArgs and network credentials stay outside
the allowlist. Pinned tools/list evidence: Engine Run 153.

The VM fixture `test/cloud/remote/web_api040/browser.cjs` checks delayed cards,
XPath text selection, HTML, click, scroll, screenshot and each resource mode.
Its execution result is still an open acceptance check.
