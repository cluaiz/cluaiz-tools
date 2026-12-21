use serde_json::{json, Value};
use url::Url;

#[cfg(test)]
mod test_http;

#[cfg(target_arch = "wasm32")]
mod host;

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn allocate(len: u32) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(len as usize);
    let start = buffer.as_mut_ptr();
    core::mem::forget(buffer);
    start
}

/// # Safety
/// The Engine passes an input it wrote through `allocate`.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn execute_cel(start: *const u8, len: u32) -> u64 {
    let input = if len > 0 && !start.is_null() {
        core::slice::from_raw_parts(start, len as usize)
    } else {
        &[]
    };
    let answer = handle(input, host::send).to_string().into_bytes();
    let (at, length) = (answer.as_ptr() as u64, answer.len() as u64);
    core::mem::forget(answer);
    (at << 32) | length
}

pub fn handle(input: &[u8], mut send: impl FnMut(&Value) -> Value) -> Value {
    if let Ok(args) = serde_json::from_slice::<Value>(input) {
        if args.get("pagination").is_some() { return pagination(&args, &mut send); }
    }
    single(input, &mut send)
}

fn pagination(args: &Value, send: &mut impl FnMut(&Value) -> Value) -> Value {
    let invalid = || json!({"status":"error","code":"bad_request","message":"Use numbered public GET pages, 1 to 8 calls"});
    let p=&args["pagination"];
    let Some(map)=p.as_object() else { return invalid() };
    if map.keys().any(|k| !matches!(k.as_str(),"parameter"|"first"|"pages"))
        || args.get("connection").is_some() || args.get("operation").is_some()
        || args.get("method").is_some_and(|v| v!="GET") { return invalid(); }
    let Some(parameter)=p["parameter"].as_str().filter(|s| !s.is_empty() && s.len()<=64) else { return invalid() };
    let Some(first)=p["first"].as_u64() else { return invalid() };
    let Some(count)=p["pages"].as_u64().filter(|n| (1..=8).contains(n)) else { return invalid() };
    if first.checked_add(count).is_none() { return invalid(); }
    let mut base=args.clone();
    if let Some(map)=base.as_object_mut() { map.remove("pagination"); }
    let Ok(request)=prepare(&base) else { return invalid() };
    let Ok(url)=Url::parse(request["url"].as_str().unwrap_or("")) else { return invalid() };
    if url.query_pairs().any(|(k,_)| k==parameter) { return invalid(); }
    let mut inputs=Vec::new();
    for page in first..first+count {
        let mut input=base.clone();
        let mut query=input["query"].as_array().cloned().unwrap_or_default();
        query.push(json!([parameter,page.to_string()]));
        input["query"]=json!(query);
        if prepare(&input).is_err() { return invalid(); }
        inputs.push((page,input));
    }
    let mut replies=Vec::new();
    for (page,input) in inputs {
        let reply=single(input.to_string().as_bytes(),send);
        let ok=reply["status"]=="response" && reply["http_status"].as_u64().is_some_and(|n|(200..300).contains(&n))
            && reply["truncated"]==false && reply.get("body_error").is_none();
        replies.push(json!({"page":page,"response":reply}));
        if !ok { return json!({"status":"partial","pages":replies,"next_page":page}); }
    }
    json!({"status":"success","pages":replies,"next_page":first+count})
}

fn single(input: &[u8], send: &mut impl FnMut(&Value) -> Value) -> Value {
    let Ok(args) = serde_json::from_slice::<Value>(input) else {
        return json!({"status":"error","code":"invalid_json"});
    };
    let request = if args["operation"] == "spend_approval" {
        // Older hosts reject this verb. The host constructs the approved request itself.
        json!({"method":"APPROVED_HTTP","url":""})
    } else {
        match prepare(&args) {
            Ok(r) => r,
            Err(reason) => return json!({"status":"error","code":"bad_request","message":reason}),
        }
    };
    let reply = send(&request);
    let Some(status) = reply["status"].as_u64() else {
        return json!({"status":"error","code":reply["code"],"message":"HTTP request failed"});
    };
    let mime = reply["content_type"].as_str().unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let truncated = status == 206 || reply["truncated"] != false;
    let empty = args["method"] == "HEAD" || matches!(status, 204 | 205 | 304);
    let mut out = json!({"status":"response","http_status":status,"content_type":mime,
        "truncated":truncated,"headers":{}});
    for key in ["etag","last_modified","retry_after","allow"] {
        if let Some(value) = reply[key].as_str() { out["headers"][key] = json!(value); }
    }
    if empty || truncated { return out; }
    let body = reply["body"].as_str().unwrap_or("");
    if mime == "application/json" || mime.ends_with("+json") {
        match serde_json::from_str::<Value>(body) {
            Ok(v) => out["json"] = v,
            Err(_) => out["body_error"] = json!("invalid_json"),
        }
    } else if mime.starts_with("text/") {
        out["text"] = json!(body);
    } else if !body.is_empty() {
        out["body_error"] = json!("unsupported_content_type");
    }
    out
}

fn prepare(args: &Value) -> Result<Value, &'static str> {
    let fields = args.as_object().ok_or("Expected an object")?;
    if fields.keys().any(|k| !matches!(k.as_str(), "url" | "method" | "query" | "headers" | "timeout_ms" | "max_bytes")) {
        return Err("Unknown field, use a public read without credentials or body");
    }
    let method = match args.get("method") {
        None => "GET",
        Some(m) => m.as_str().ok_or("Expected a method")?,
    };
    let verb = match method {
        "GET" => "GET_NO_REDIRECT",
        "HEAD" | "OPTIONS" => method,
        _ => return Err("Use GET, HEAD or OPTIONS"),
    };
    let raw = args["url"].as_str().ok_or("Missing URL")?;
    let mut url = Url::parse(raw).map_err(|_| "Invalid URL")?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some()
        || url.fragment().is_some() || raw.contains("{{") || raw.len() > 4096 {
        return Err("Use an HTTPS URL without credentials, templates or fragments");
    }
    if let Some(query) = args.get("query") {
        for pair in query.as_array().filter(|a| a.len() <= 64).ok_or("Expected up to 64 query pairs")? {
            let pair = pair.as_array().filter(|a| a.len()==2).ok_or("Expected a name and value")?;
            let key = pair[0].as_str().filter(|k| !k.is_empty()).ok_or("Missing query name")?;
            let value = pair[1].as_str().ok_or("Query values must be strings")?;
            url.query_pairs_mut().append_pair(key, value);
        }
    }
    if url.as_str().len()>4096 || url.query_pairs().any(|(k,_)| matches!(
        k.to_ascii_lowercase().replace('-', "_").as_str(),
        "key" | "api_key" | "apikey" | "token" | "access_token" | "password" | "authorization" | "secret" | "signature"
    )) { return Err("Keep URLs within 4096 bytes and omit credentials"); }
    let mut headers = json!({});
    if let Some(values) = args.get("headers") {
        for (key,value) in values.as_object().ok_or("Expected header object")? {
            let key = key.to_ascii_lowercase();
            if !matches!(key.as_str(),"accept"|"accept-language"|"if-none-match"|"if-modified-since")
                || headers.get(&key).is_some() { return Err("Unsupported or duplicate header"); }
            let text = value.as_str().ok_or("Expected header text")?;
            if text.len()>512 || text.contains("{{") || !text.bytes().all(|b| (32..127).contains(&b)) {
                return Err("Invalid header value");
            }
            headers[key] = json!(text);
        }
    }
    let mut req = json!({"method":verb,"url":url.as_str(),"headers":headers});
    for (key,default,max) in [("timeout_ms",10000u64,20000u64),("max_bytes",16384,65536)] {
        let n = args.get(key).map_or(Some(default), Value::as_u64)
            .filter(|n| (1..=max).contains(n)).ok_or("Invalid timeout_ms or max_bytes")?;
        req[key] = json!(n);
    }
    Ok(req)
}
