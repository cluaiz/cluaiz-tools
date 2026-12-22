# HTTP Request

Read HTTPS endpoints. For an authenticated call, pass a saved connection name
such as connection:shop:orders. The owner sets it in tools.set_settings for
the active project. The host checks the origin and method and sends a bearer
token or X-API-Key only after approval. GET returns a JSON value or text. HEAD reads
metadata and OPTIONS can report allowed methods. A single read visits one URL. Pagination reserves one query pair, leaving 63 for the caller.
The host checks network permissions and refuses redirects and private addresses.

For a service that requires its API key in the query, the owner saves connection
kind `api_key_query`, the service's `parameter` name and the key as `secret`.
Calls still pass only the saved connection name. Omit that parameter from the
URL and query pairs. The host inserts it after approval, removes it from the
returned URL and withholds raw or form-decoded key echoes. Use header credentials
when the service supports them; the receiving service can log query keys.

```mermaid
flowchart LR
    A[Public URL] --> B[Check arguments]
    B --> C[Engine network policy]
    C --> D[One HTTPS response]
    D --> E[Metadata and complete text or JSON]
```

Use query pairs to keep repeated names in order. An existing query stays first.
The URL limit is 4096 bytes after encoding. Use at most 64 pairs. Allowed request
headers are Accept, Accept-Language, If-None-Match and If-Modified-Since.
Use public data only. Arguments can appear in tool history.

Inspect status before using a result. An HTTP error is still a response.
Check http_status, truncated and body_error before reading json or text.
The plugin omits HTTP 206 bodies and data cut by max_bytes so a partial value cannot look complete.
Choose a smaller page or increase max_bytes from 16384 up to 65536.
The request timeout defaults to 10000 ms and can be set from 1 to 20000 ms.

Run cargo test --locked for query ordering, metadata, malformed responses,
limits and denied input. See src/lib.rs for validation before the host call.

## Approved changes

POST, PUT, PATCH and DELETE require a fresh Engine approval for each call.
Supply at most one of json, text or form. The encoded body limit is 65536 bytes.
Use If-Match for version checks or Idempotency-Key where the service supports it.
Never retry a write after an uncertain result without checking the service first.
The Engine constructs the HTTP request. The module receives only the operation
and method. On older hosts a write is rejected before any request.

## Numbered pages

For public GET endpoints, set pagination to an object with parameter, first and
pages. For example, parameter page, first 1 and pages 3 makes at most three
requests. Do not also include that parameter in the URL or query pairs.
The result keeps every page response and next_page. An HTTP error, partial
body or invalid JSON stops the batch and returns status partial with the failed
page as next_page. Let the caller decide whether to resume. The plugin does
not sleep or retry. The host's total deadline still applies.

## Pending

| Topic | Next check |
| --- | --- |
| Credentials | Test the installed client with a private test service. |

Enable file and network permissions first. For an approved upload, use file with project_id, relative path and sha256
from the owner. Add field for a multipart file. Otherwise the body is binary.
The host checks the digest and limits the complete body to 65536 bytes.
Never put file bytes or credentials in arguments.
