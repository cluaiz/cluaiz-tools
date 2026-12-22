use crate::{error, host::Http};
use scraper::{Html, Selector};
use serde_json::{json, Value};
use std::collections::HashSet;
use url::Url;

pub fn seed(value: &Value) -> Result<Url, Value> {
    let mut url = Url::parse(value.as_str().unwrap_or("")).map_err(|_| error("Use an absolute HTTPS URL"))?;
    url.set_fragment(None);
    if !valid(&url) { return Err(error("Expected HTTPS without credentials, up to 2048 bytes")); }
    Ok(url)
}

fn valid(url: &Url) -> bool {
    url.scheme() == "https" && url.username().is_empty() && url.password().is_none()
        && url.as_str().len() <= 2048 && !url.as_str().contains("{{")
}

pub fn request(http: &mut dyn Http, url: &Url, single: bool) -> Result<Value, Value> {
    let answer = http.fetch(&json!({"url":url.as_str(),"max_bytes":524288,"method":if single {"GET_NO_REDIRECT"} else {"GET"}}));
    if let Some(message) = answer["error"].as_str() { return Err(error(message)); }
    if answer["final_url"].as_str() != Some(url.as_str()) {
        return Err(error("Redirected response discarded. Use the destination as a new seed."));
    }
    Ok(answer)
}

pub fn page(http: &mut dyn Http, url: &Url, single: bool) -> Result<Value, Value> {
    let answer = request(http, url, single)?;
    let status = answer["status"].as_u64().unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(json!({"status":"error","http_status":status,"message":"Page request failed"}));
    }
    let mime = answer["content_type"].as_str().unwrap_or("").split(';').next().unwrap_or("").trim();
    if !mime.eq_ignore_ascii_case("text/html") && !mime.eq_ignore_ascii_case("application/xhtml+xml") {
        return Err(error("Link discovery requires HTML"));
    }
    Ok(answer)
}

pub fn links(url: &Url, body: &str, allow: impl Fn(&Url) -> bool) -> Result<(Vec<Value>, bool), Value> {
    links_in(url, body, |target| target.origin() == url.origin() && allow(target))
}

pub fn links_in(url: &Url, body: &str, allow: impl Fn(&Url) -> bool) -> Result<(Vec<Value>, bool), Value> {
    let doc = Html::parse_document(body);
    let css = |s| Selector::parse(s).map_err(|_| error("Link selector failed"));
    let base = doc.select(&css("base[href]")?).next()
        .and_then(|e| url.join(e.attr("href")?).ok()).unwrap_or_else(|| url.clone());
    let mut seen = HashSet::from([url.clone()]);
    let mut output = Vec::new();
    let mut remaining = 24000;
    for node in doc.select(&css("a[href], area[href]")?) {
        let Some(raw) = node.attr("href") else { continue };
        if raw.len() > 2048 || raw.trim().is_empty() { continue; }
        let Ok(mut target) = base.join(raw) else { continue };
        target.set_fragment(None);
        if !valid(&target) || !allow(&target) || !seen.insert(target.clone()) { continue; }
        let label: String = node.text().take(32).flat_map(|s| s.chars()).take(120).collect();
        let size = target.as_str().len() + label.len();
        if output.len() >= 100 || size > remaining { return Ok((output, true)); }
        remaining -= size;
        output.push(json!({"url":target.as_str(),"text":label.trim()}));
    }
    Ok((output, false))
}

pub fn discover(http: &mut dyn Http, input: &Value) -> Result<Value, Value> {
    let url = seed(input)?;
    let answer = page(http, &url, false)?;
    let (links, cut) = links(&url, answer["body"].as_str().unwrap_or(""), |_| true)?;
    Ok(json!({"status":"success","url":url.as_str(),"links":links,
        "source_truncated":answer["truncated"] == true,"output_truncated":cut}))
}