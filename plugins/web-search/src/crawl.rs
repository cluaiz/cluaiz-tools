use crate::{discovery, error, host::Http, html};
use serde_json::{json, Value};
use crate::{frontier, sitemap};
use url::Url;

fn limit(args: &Value, name: &str, default: u64, min: u64, max: u64) -> Result<u64, Value> {
    let Some(raw) = args.get(name) else { return Ok(default) };
    raw.as_u64().filter(|n| (min..=max).contains(n))
        .ok_or_else(|| error(format!("{name} must be an integer from {min} to {max}")))
}

pub(crate) fn rules(http: &mut dyn Http, seed: &Url) -> Result<String, Value> {
    let path = seed.join("/robots.txt").map_err(|_| error("Invalid robots URL"))?;
    let response = discovery::request(http, &path, true)?;
    match response["status"].as_u64() {
        Some(404 | 410) => Ok(String::new()),
        Some(200) if response["truncated"] == false => {
            let body = response["body"].as_str().ok_or_else(|| error("Missing robots body"))?;
            if body.trim_start().starts_with('<') { return Err(error("Expected text robots rules")); }
            Ok(body.to_owned())
        }
        _ => Err(error("Could not confirm robots rules. Crawl stopped.")),
    }
}

pub fn run(http: &mut dyn Http, args: &Value) -> Result<Value, Value> {
    let seed = discovery::seed(&args["crawl_url"])?;
    let origins = crate::origins::Origins::parse(args, &seed)?;
    let depth = limit(args, "depth", 1, 0, 10)?;
    let pages = limit(args, "max_pages", 4, 1, 15)?;
    let chars = limit(args, "max_chars", 1000, 1, 3000)?;
    let paths = crate::paths::Paths::parse(args, &seed)?;
    let map = sitemap::source(args, &seed, depth, &paths)?;
    let mut scope = if args.get("include_paths").is_some() || args.get("exclude_paths").is_some() {
        json!([args["include_paths"], args["exclude_paths"]])
    } else { Value::Null };
    if let Some(url) = &map { scope = json!([scope, url.as_str()]); }
    if args.get("allowed_origins").is_some() { scope = json!([scope, origins.names()]); }
    let (mut seen, mut queue) = frontier::restore_in(&seed, depth, args.get("continuation"), |u| origins.allows(u))?;
    if let Some(state) = args.get("continuation") {
        if state["scope"] != scope || queue.iter().any(|(url, _, _)| !paths.allows(url)) {
            return Err(error("Continuation does not match crawl paths"));
        }
    }
    let mut maps = Vec::new();
    if let (Some(url), Some(state)) = (&map, args.get("continuation")) {
        let raw = state["maps"].as_array().filter(|v| v.len() <= 4)
            .ok_or_else(|| error("Invalid sitemap history"))?;
        maps = raw.iter().map(discovery::seed).collect::<Result<Vec<_>, _>>()?;
        if maps.first() != Some(url) || maps.iter().any(|m| m.origin() != seed.origin() || seen.contains(m)) {
            return Err(error("Invalid sitemap history"));
        }
    }
    let mut robots_by_origin = std::collections::HashMap::new();
    let robots = rules(http, &seed)?;
    robots_by_origin.insert(seed.origin().ascii_serialization(), robots.clone());
    let mut results = Vec::new();
    let mut blocked = 0;
    let mut partial = false;
    let mut failed = 0;
    let mut sitemap_requests = 0;
    if let Some(url) = map.filter(|_| args.get("continuation").is_none()) {
        if !sitemap::allowed(&robots, &seed) { return Err(error("Seed disallowed by robots.txt")); }
        let (urls, sources, cut) = sitemap::discover(http, &url, &paths, &robots)?;
        maps = sources;
        if maps.contains(&seed) { return Err(error("Seed listed as a sitemap")); }
        sitemap_requests = maps.len() as u64;
        partial |= cut;
        for target in urls {
            if maps.contains(&target) || seen.contains(&target) { continue; }
            if seen.len() >= 128 { partial = true; break; }
            seen.insert(target.clone());
            queue.push_back((target, 1, Some(seed.to_string())));
        }
    }
    let sitemap_truncated = partial;
    let mut requests = 1 + sitemap_requests;
    while results.len() < pages as usize && requests < 16 {
        let Some((url, level, parent)) = queue.pop_front() else { break };
        let origin = url.origin().ascii_serialization();
        if !robots_by_origin.contains_key(&origin) {
            if requests + 2 > 16 { queue.push_front((url, level, parent)); break; }
            requests += 1;
            match rules(http, &url) {
                Ok(policy) => { robots_by_origin.insert(origin.clone(), policy); }
                Err(mut problem) => {
                    failed += 1; problem["url"] = json!(url.as_str());
                    problem["depth"] = json!(level); problem["parent"] = json!(parent);
                    results.push(problem); continue;
                }
            }
        }
        let policy = robots_by_origin.get(&origin).map(String::as_str).unwrap_or("");
        if !sitemap::allowed(policy, &url) {
            if level == 0 { return Err(error("Seed disallowed by robots.txt")); }
            blocked += 1;
            continue;
        }
        requests += 1;
        let mut row = match discovery::page(http, &url, true) {
            Err(problem) => { failed += 1; problem }
            Ok(answer) => {
                let body = answer["body"].as_str().unwrap_or("");
                let mut clipped = false;
                if level < depth {
                    let (links, cut) = discovery::links_in(&url, body, |target| origins.allows(target) && paths.allows(target) && !maps.contains(target))?;
                    clipped = cut;
                    for link in links {
                        if seen.len() >= 128 { clipped = true; break; }
                        let target = discovery::seed(&link["url"])?;
                        if seen.insert(target.clone()) {
                            queue.push_back((target, level + 1, Some(url.to_string())));
                        }
                    }
                }
                let text = html::text_of(body);
                let snippet: String = text.chars().take(chars as usize).collect();
                let title: String = html::details_of(body).0.chars().take(160).collect();
                partial |= clipped || answer["truncated"] == true;
                json!({"status":"success","title":title,"content":snippet,
                    "content_truncated":snippet.len() < text.len(),"links_truncated":clipped,
                    "source_truncated":answer["truncated"]})
            }
        };
        row["url"] = json!(url.as_str());
        row["depth"] = json!(level);
        row["parent"] = json!(parent);
        results.push(row);
    }
    let pending = queue.len();
    let mut continuation = frontier::save(&seed,depth,seen,queue);
    if pending > 0 { continuation["scope"] = scope; }
    if pending > 0 && !maps.is_empty() {
        continuation["maps"] = json!(maps.iter().map(Url::as_str).collect::<Vec<_>>());
    }
    Ok(json!({"status":if failed>0 && failed == results.len() {"error"} else if failed>0 || partial || pending>0 {"partial"} else {"success"},
        "requests":requests,"sitemap_requests":sitemap_requests,"sitemap_truncated":sitemap_truncated,
        "pages":results,"failed":failed,"blocked":blocked,"pending":pending,"continuation":continuation}))
}
