use crate::{discovery, error, host::Http, html};
use serde_json::{json, Value};
use crate::frontier;
use url::Url;

fn limit(args: &Value, name: &str, default: u64, min: u64, max: u64) -> Result<u64, Value> {
    let Some(raw) = args.get(name) else { return Ok(default) };
    raw.as_u64().filter(|n| (min..=max).contains(n))
        .ok_or_else(|| error(format!("{name} must be an integer from {min} to {max}")))
}

fn rules(http: &mut dyn Http, seed: &Url) -> Result<String, Value> {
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
    let depth = limit(args, "depth", 1, 0, 10)?;
    let pages = limit(args, "max_pages", 4, 1, 15)?;
    let chars = limit(args, "max_chars", 1000, 1, 3000)?;
    let paths = crate::paths::Paths::parse(args, &seed)?;
    let scope = if args.get("include_paths").is_some() || args.get("exclude_paths").is_some() {
        json!([args["include_paths"], args["exclude_paths"]])
    } else { Value::Null };
    let (mut seen, mut queue) = frontier::restore(&seed, depth, args.get("continuation"))?;
    if let Some(state) = args.get("continuation") {
        if state["scope"] != scope || queue.iter().any(|(url, _, _)| !paths.allows(url)) {
            return Err(error("Continuation does not match crawl paths"));
        }
    }
    let robots = rules(http, &seed)?;
    let mut results = Vec::new();
    let mut blocked = 0;
    let mut partial = false;
    let mut failed = 0;
    while results.len() < pages as usize {
        let Some((url, level, parent)) = queue.pop_front() else { break };
        if !robotstxt::DefaultMatcher::default().one_agent_allowed_by_robots(&robots, "Cluaiz", url.as_str()) {
            if level == 0 { return Err(error("Seed disallowed by robots.txt")); }
            blocked += 1;
            continue;
        }
        let mut row = match discovery::page(http, &url, true) {
            Err(problem) => { failed += 1; problem }
            Ok(answer) => {
                let body = answer["body"].as_str().unwrap_or("");
                let mut clipped = false;
                if level < depth {
                    let (links, cut) = discovery::links(&url, body, |target| paths.allows(target))?;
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
    Ok(json!({"status":if failed>0 && failed == results.len() {"error"} else if failed>0 || partial || pending>0 {"partial"} else {"success"},
        "pages":results,"failed":failed,"blocked":blocked,"pending":pending,"continuation":continuation}))
}
