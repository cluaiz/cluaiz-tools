# HTTP Request

Read public HTTPS endpoints. GET returns a JSON value or text. HEAD reads
metadata and OPTIONS can report allowed methods. Each call visits one URL.
The host checks network permissions and refuses redirects and private addresses.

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

## Pending

| Topic | Next check |
| --- | --- |
| Credentials | Check project and organisation isolation before using private APIs. |
