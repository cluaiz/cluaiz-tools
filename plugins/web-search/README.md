# Web Search

Searches the web and reads web pages as clean text from a single WebAssembly plugin. Works out of the box and supports user-configured search providers (`SearXNG`, `Tavily`, `Exa`, `Brave Search`, `Marginalia`, `DuckDuckGo`, and `Wikipedia`) through the Cluaiz Engine's secret-injected `http_fetch` bridge.

## Technical Specification

- **Purpose:** Gives local models live web search and page extraction inside a memory-safe WebAssembly sandbox without exposing API keys to the plugin or model context.
- **Package Type:** WebAssembly Plugin (`build_type: "wasm"`)
- **Platform Support:** Cross-platform (`wasm32-unknown-unknown`)
- **Host ABI Requirement:** Requires Cluaiz Engine `cluaiz.http_fetch` host import (the `network` permission with `full` access).

## System Architecture & Provider Cascade

```mermaid
flowchart TD
    Call["web_search(query) / web_fetch(url)"] --> Wasm["web-search.wasm Sandbox"]
    Wasm -->|"1. If configured"| Searx["SearXNG (SEARXNG_URL)"]
    Wasm -->|"2. Fallback cascade"| APIs["Tavily -> Exa -> Brave -> Marginalia"]
    Wasm -->|"3. Keyless fallback"| Keyless["DuckDuckGo -> English Wikipedia"]
    Searx & APIs & Keyless --> Bridge["Engine cluaiz.http_fetch (Injects {{secret:KEY}} per allowed host)"]
    Bridge --> Parse["HTML-to-Text Sanitizer & Snippet Extractor"]
    Parse --> Output["Structured JSON Results"]
```

## API Contract

| Function | Input | Result |
|---|---|---|
| `web_search` | `query`, optional `max_results` (1 to 10) | Titles, links, snippets, and the provider that answered |
| `web_fetch` | `url`, optional `max_chars` (up to 50000), `selector`, `attribute`, `format` | Default: title, description and body text. See targeted extraction below |

## Targeted extraction

Use `{"url":"https://www.iana.org/help/example-domains","selector":"#example-domains"}` to read a heading.
Use `{"url":"https://www.iana.org/help/example-domains","selector":".navigation a","attribute":"href"}` to read link targets without following them. Relative links remain relative.

Without a selector the default response still has `content`. CSS selection returns `items` in document order. Missing attributes are null. An empty array means no matches in the downloaded portion. Check `source_truncated` before concluding a page has no matches. The plugin limits each download to 2 MiB. The first 100 matches share the character budget. Check `output_truncated` before using the last item. For HTML use `format: "html"` without an attribute. This returns decoded source or serialized matching elements. Treat markup as untrusted data and escape it before display.

The existing scraper parser reads static HTML. Explicit selectors include menu text that the article reader discards. For JavaScript-generated content use the browser tool. An invalid selector fails before fetching. Correct the CSS and repeat the call.

## Discover a page's links

Call web_discover with {"discover_url":"https://www.iana.org/help/example-domains"}.
One static page yields up to 100 distinct same-origin HTTPS destinations and short labels.
The first base URL resolves relative references. Fragments collapse, queries stay distinct.
External destinations and credentials are excluded. A redirected response is discarded after
the Engine follows the redirect. Supply the intended final address directly. Check both
truncation flags. Discovery only reads the seed and does not verify the linked pages.
Run cargo test discovery to check URL resolution, filtering, redirects and limits.

## Search Providers

Providers are tried in this order. One that is not set up costs no request.

| Provider | Setting | Notes |
|---|---|---|
| Your own SearXNG | `SEARXNG_URL` | No limit of its own. The search engines behind it can still block your server. Turn on the `json` format in its `settings.yml` |
| Tavily | `TAVILY_API_KEY` | Has a free monthly allowance |
| Exa | `EXA_API_KEY` | Has a free monthly allowance |
| Brave Search | `BRAVE_API_KEY` | Monthly credit. Its site asks for a card |
| Marginalia | `MARGINALIA_API_KEY` | A small independent index. Check its licence for your use |
| DuckDuckGo | None | Best effort. It often answers automated requests with a challenge, which is reported as blocked and never worked around |
| Wikipedia | None | English Wikipedia only, and labelled as such in the answer |

Check each provider's terms and current prices on its own site.

If every provider fails, the answer says so and lists what was tried. Results are never made up. When only Wikipedia answered, or nothing did, the answer tells the model to search with the browser tool if it has one, and otherwise to ask the user whether to install it. The plugin never installs anything.

## Settings & Secret Isolation

They are listed in `env` in `package.json`. The Engine takes each from the system environment variable of the same name first. Otherwise set it with one command; leave out the value to be asked for it without it showing on screen:

```bash
cluaiz plugin config web-search TAVILY_API_KEY
cluaiz plugin config web-search SEARXNG_URL http://localhost:8080
```

They are kept in `config/tool_settings.json` in the Engine's data folder, not in the plugin's files.

An app sets them through the API, with the CEP method `tools.set_settings`:

```json
{"jsonrpc": "2.0", "id": 1, "method": "tools.set_settings",
 "params": {"kind": "plugin", "name": "web-search", "patch": {"user_settings": {"TAVILY_API_KEY": "tvly-..."}}}}
```

An empty string removes a value. `tools.get_settings` lists the settings a tool asks for, with `secret` and `set` for each, and never returns a value.

The plugin never sees a key. It asks for `{{secret:TAVILY_API_KEY}}` in a header, and the Engine fills in the value. With `full` access the Engine may send a key to any public host the plugin reaches; the plugin's own code sends each key only to its provider.

## What It Can Reach

Every request goes through the Engine, which allows only `https` to public addresses and checks each redirect again. A page is read up to 2 MB. `SEARXNG_URL` is the only address that may be local or plain `http`, because the user chose it.

## Permissions and dependencies

| Permission | At install | Info |
|---|---|---|
| Internet (`network`): full: any public host | Allowed | Sends searches to search services and reads the pages that are chosen |

While a permission is refused, the Engine refuses that access: the function answers `permission_off` with the command that allows it.

Allow or refuse them with `cluaiz plugin permission web-search [<permission> on|off]`, the App's tool page, or `tools.set_settings`. In `strict` mode every permission is asked for at install.

| Setting (`env`) | Need | Info |
|---|---|---|
| `TAVILY_API_KEY` | optional | A Tavily key, for better search results. It has a free monthly allowance |
| `EXA_API_KEY` | optional | An Exa key, another search service with a free monthly allowance |
| `BRAVE_API_KEY` | optional | A Brave Search key. Its site asks for a card |
| `MARGINALIA_API_KEY` | optional | A Marginalia key, a small independent search index |
| `SEARXNG_URL` | optional | The address of your own SearXNG server, such as http://localhost:8888 |

The Engine reads each from the system environment variable of that name first; otherwise set it with `cluaiz plugin config web-search <NAME>`. Values are hidden and never stored in the tool's folder.

| Depends on | Need | Info |
|---|---|---|
| `browser` (mcp) | optional | Searches in a real browser when every search service fails or is blocked |

A `required` tool is installed with this one (asked first in `sandboxed` mode when it needs a sensitive permission, and in `strict` mode). A `recommended` one is asked about, except in `full_access` mode. An `optional` one is only suggested.

## Build & Installation

```bash
cluaiz plugin install web-search
```

To build and test from source:

```bash
cargo build --release --target wasm32-unknown-unknown
cargo test
```

The tests run natively against a stand-in for the Engine.

## Verification and pending work

Run 144 used Engine 0.3.0 on an isolated Linux CPU VM. The final native suite passed 28 tests.
Six direct CEP checks covered heading, links, HTML, no match, invalid CSS and the default reader.
Qwen3 4B returned 21 of 22 link entries in both completed answers, including all 17 distinct URLs.
Use the tool result when duplicate counts matter. Repeat with cargo test --locked and the WebAssembly build above.

| Pending | Check |
| --- | --- |
| Model transcription | Compare every returned href in order, including duplicates. |
| Dynamic pages | Check browser extraction after navigation separately. |

## Bounded crawl

Use web_crawl with crawl_url (absolute HTTPS), depth (0 to 10, default 1), max_pages
(1 to 15, default 4) and max_chars (1 to 3000 per page, default 1000).
Depth zero reads the seed. The crawler visits same-origin links in breadth-first
order, removes fragments and checks robots.txt for Cluaiz before fetching.
A missing policy (404 or 410) allows reading. Unavailable or truncated policies
stop the call. The host must support GET_NO_REDIRECT. Older hosts refuse the call.
A redirect is an error. Choose the final URL explicitly after checking it.

Check pages, failed, blocked and pending. Partial results can include failed requests,
an incomplete source, a link cap or pages left in the queue. Up to 128 distinct
URLs enter the crawl. The 512 KiB per response cap applies to discovery too.
Run cargo test crawl for depth, robot exclusions, duplicate links and bad budgets.

### Continue a crawl

Pass the complete continuation object back with the same crawl_url and depth.
A null continuation ends traversal. Each batch rechecks robots rules, keeps the
original parent for each pending URL and skips visited pages. Treat the state
as caller-owned input. Store it alongside earlier results and combine all batch
errors and truncation flags. Use the full tool response rather than asking a
model to transcribe the queue. Resume does not retry failed pages automatically.
Run cargo test crawl_resume for a 100-link frontier and a policy change.

Use include_paths and exclude_paths for discovered pages. Repeat them on resume.
The seed may sit outside include_paths. Excluding the seed stops the call.
Use 1 to 32 paths per list. Each matches the exact URL path or its descendants.
For example, /docs includes /docs?page=2 and /docs/start but skips /docstore.
Exclusions win. Matching uses the serialized path, including percent escapes.
These filters guide discovery. They do not control access on the server.

Pass sitemap_url for an HTTPS XML sitemap on the seed origin at depth 1 or more.
Repeat it on resume. The first batch checks robots and reads the map once.
An index can supply up to three child maps. Use plain XML up to 512 KiB each.
Each map request reduces the 15 page slots by one. The seed is the traversal
parent for map entries at depth 1, even when the seed has no link to them.
Exclusions apply to maps and pages. Includes apply to discovered pages.
Check sitemap_requests and sitemap_truncated. If clipped, run narrower crawls
or submit child maps separately. Resume continues from the saved queue without rereading the sitemap.

### Recheck a saved page

Call web_fetch with refresh set to {} and an absolute HTTPS URL. Save the
complete result and its refresh object together. Repeat that object with the
same URL, selector, attribute, format and max_chars in the next scheduled run.
Each call checks robots and refuses redirects. HTTP 304 returns not_modified
without content. Keep the old copy on that status or any error, including
truncation. On 429 or 503 use retry_after when present to schedule a later call.
Only a complete success supplies a replacement candidate. Compare content or
items before writing because a site can return HTTP 200 even for identical data.
Keep the new refresh object after comparison. Run cargo test refresh to check.

## Page formats

Use web_fetch with format links, images, ids, classes or metadata for items
in document order. Each image keeps its alt text and each link keeps its label.
Relative addresses use the final URL and the first HTTP or HTTPS base.
Classes stay grouped by element. Whole entries count toward max_chars and
the result reports truncation after 100 entries or when the next entry will
not fit. Use a CSS selector with text or html for a smaller target.

The markdown view returns heading, paragraph, list and preformatted blocks
as plain Markdown with normalized whitespace. It does not preserve inline
formatting. The json view requires a complete, valid input within max_chars.
Run cargo test --locked for the page fixtures and query checks.

Use a row selector such as article with fields such as
{"price":{"selector":".price"},"link":{"selector":"a","attribute":"href"}}.
Each of up to 12 fields takes the first matching descendant. An absent field is
null. Use exclude to skip matching subtrees. A row must fit in full.

CSV uses `format: "csv"` with a row selector and optional fields. It returns
`content` with a quoted header and CRLF records. Missing cells are empty strings.
The header and escaped records share max_chars; a record is never split.
The implementation follows RFC 4180 (https://www.rfc-editor.org/rfc/rfc4180).

Crawls default to the seed origin. `allowed_origins` adds 1 to 8 exact HTTPS
origins, including a subdomain's explicit port. It grants neither sibling
subdomains nor a wildcard. Repeat the same scope on continuation. Every origin
gets its own robots check each batch, within the shared 16-request call budget.
The Engine still applies its network permissions and public-address checks.

## Pending checks

| Item | Command |
|---|---|
| CSV escaping, whole records and exact character bounds | `cargo test --locked csv` |
| Cross-origin continuation and robots | `cargo test --locked extra_origins` |
| Current installed host and model | Engine `test/cloud/remote/web_api040/prepare-and-check.sh` on the authorized VM |
