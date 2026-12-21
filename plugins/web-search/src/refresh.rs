//! The caller owns the last complete copy and its validators.
use crate::{crawl, discovery, error, host::Http, sitemap};
use serde_json::{json, Value};

fn safe(value: &str) -> bool {
    !value.is_empty() && value.len() <= 512 && !value.contains("{{")
        && value.bytes().all(|b| (32..127).contains(&b))
}

fn valid(key: &str, value: &str) -> bool {
    if !safe(value) { return false; }
    if key == "etag" {
        let tag = value.strip_prefix("W/").unwrap_or(value);
        return tag.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
            .is_some_and(|s| !s.contains(['"', ' ']));
    }
    httpdate::parse_http_date(value).is_ok()
}

pub fn read(
    http: &mut dyn Http, target: &str, previous: &Value, args: &Value, limit: u64,
    extract: impl FnOnce(&Value) -> Value,
) -> Result<Value, Value> {
    let url = discovery::seed(&json!(target))?;
    let state = previous.as_object().ok_or_else(|| error("refresh must be an object"))?;
    let mut view = json!([args["selector"], args["attribute"], args["format"], args["max_chars"]]);
    if args.get("fields").is_some() || args.get("exclude").is_some() {
        view=json!([view,args["fields"],args["exclude"]]);
    }
    if !state.is_empty() && (previous["url"] != url.as_str() || previous["view"] != view) {
        return Err(error("Use refresh data from this exact URL and extraction settings"));
    }
    if state.keys().any(|k| !matches!(k.as_str(), "url" | "view" | "etag" | "last_modified")) {
        return Err(error("Unknown refresh field"));
    }
    let fields = [("etag", "If-None-Match"), ("last_modified", "If-Modified-Since")];
    let mut headers = json!({});
    for (key, name) in fields {
        if let Some(raw) = state.get(key) {
            let text = raw.as_str().filter(|s| valid(key, s))
                .ok_or_else(|| error(format!("Invalid refresh {key}")))?;
            headers[name] = json!(text);
        }
    }
    let robots = crawl::rules(http, &url)?;
    if !sitemap::allowed(&robots, &url) { return Err(error("Refresh disallowed by robots.txt")); }
    let response = http.fetch(&json!({"url":url.as_str(),"headers":headers,
        "method":"GET_NO_REDIRECT","max_bytes":limit}));
    if let Some(message) = response["error"].as_str() { return Err(error(message)); }
    if response["final_url"] != url.as_str() { return Err(error("Refresh destination changed")); }
    let status = response["status"].as_u64().unwrap_or(0);
    if status == 304 && headers != json!({}) {
        if let (Some(old), Some(new)) = (previous["etag"].as_str(), response["etag"].as_str()) {
            if !valid("etag", new) || old.trim_start_matches("W/") != new.trim_start_matches("W/") {
                return Err(error("Conflicting ETag on HTTP 304"));
            }
        }
        return Ok(json!({"status":"not_modified","http_status":304,"url":url.as_str(),"refresh":previous}));
    }
    if status != 200 {
        let mut result = error(format!("Refresh returned HTTP {status}"));
        result["http_status"] = json!(status);
        if matches!(status, 429 | 503) {
            if let Some(delay) = response["retry_after"].as_str().filter(|v| {
                valid("date", v) || (v.bytes().all(|b| b.is_ascii_digit()) && v.parse::<u32>().is_ok())
            }) {
                result["retry_after"] = json!(delay);
            }
        }
        return Err(result);
    }
    if response["truncated"] != false || !response["body"].is_string() {
        return Err(error("Incomplete refresh response"));
    }
    let mut output = extract(&response);
    if output["status"] != "success" { return Err(output); }
    if output["truncated"] != false { return Err(error("Refresh exceeds the output limit")); }
    let mut next = json!({"url":url.as_str(),"view":view});
    for (key, _) in fields {
        if let Some(value) = response[key].as_str().filter(|v| valid(key, v)) {
            next[key] = json!(value);
        }
    }
    output["refresh"] = next;
    output["http_status"] = json!(200);
    Ok(output)
}
