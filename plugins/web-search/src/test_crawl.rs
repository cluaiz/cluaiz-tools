use crate::{handle, host::testing::Fake};
use serde_json::{json, Value};

fn site(args: Value, policy: &str) -> (Value, Vec<String>) {
    let mut host = Fake::new(|r| {
        assert_eq!(r["method"], "GET_NO_REDIRECT");
        let path = r["url"]
            .as_str()
            .unwrap()
            .strip_prefix("https://site.test")
            .unwrap();
        let body=match path {
            "/robots.txt"=>policy,
            "/"=>"<title>Start</title><a href='/a'>A</a><a href='/a#more'>Again</a><a href='/b'>B</a><a href='/hidden'>X</a>",
            "/a"=>"<a href='/'>Home</a><a href='/c?page=2'>Refund</a>",
            "/b"=>"<a href='/c?page=2'>duplicate</a>",
            "/c?page=2"=>"<title>Refund</title><p>30 days</p>",
            _=>panic!("unexpected page {path}")
        };
        json!({"status":200,"content_type":"text/html","body":body,"truncated":false,"final_url":r["url"]})
    });
    let result = handle(args.to_string().as_bytes(), &mut host);
    (result, host.calls)
}

#[test]
fn crawl_depth_and_first_parent_are_stable() {
    for (depth, count) in [(0, 1), (1, 3), (2, 4)] {
        let (r, calls) = site(
            json!({"crawl_url":"https://site.test/","depth":depth}),
            "User-agent: *\nDisallow: /hidden\n",
        );
        assert_eq!(r["status"], "success");
        assert_eq!(calls.len(), count + 1);
        assert_eq!(r["pages"].as_array().unwrap().len(), count);
        if depth == 2 {
            assert_eq!(r["blocked"], 1);
            assert_eq!(r["pages"][3]["title"], "Refund");
            assert_eq!(r["pages"][3]["parent"], "https://site.test/a");
            assert_eq!(r["pages"][3]["depth"], 2);
            assert_eq!(r["pages"][3]["content"], "30 days");
        }
    }
}

#[test]
fn crawl_budget_is_not_a_claim_of_completeness() {
    let (r, calls) = site(json!({"crawl_url":"https://site.test","max_pages":1}), "");
    assert_eq!(calls.len(), 2);
    assert_eq!(r["status"], "partial");
    assert_eq!(r["pending"], 3);
}

#[test]
fn crawl_checks_robots_before_seed() {
    let (r, calls) = site(
        json!({"crawl_url":"https://site.test/"}),
        "User-agent: Cluaiz\nDisallow: /\n",
    );
    assert_eq!(r["status"], "error");
    assert_eq!(calls, ["https://site.test/robots.txt"]);
}

#[test]
fn crawl_fails_closed_on_missing_policy_or_bad_arguments() {
    for status in [403, 429, 503] {
        let mut host = Fake::new(|r| json!({"status":status,"final_url":r["url"]}));
        let reply = handle(br#"{"crawl_url":"https://site.test/"}"#, &mut host);
        assert_eq!(reply["status"], "error");
        assert_eq!(host.calls.len(), 1);
    }
    for args in [
        json!({"depth":11}),
        json!({"max_pages":16}),
        json!({"max_chars":0}),
        json!({"url":"https://other.test"}),
    ] {
        let mut input = args;
        input["crawl_url"] = json!("https://site.test/");
        let (r, calls) = site(input, "");
        assert_eq!(r["status"], "error");
        assert!(calls.is_empty());
    }
}

#[test]
fn crawl_resume_keeps_history_and_rechecks_rules() {
    let mut args = json!({"crawl_url":"https://site.test/","depth":2,"max_pages":1});
    let (first, _) = site(args.clone(), "");
    args["continuation"] = first["continuation"].clone();
    args["max_pages"] = json!(10);
    let (rest, calls) = site(args.clone(), "User-agent: *\nDisallow: /hidden");
    assert_eq!(rest["blocked"], 1);
    assert_eq!(
        calls,
        [
            "https://site.test/robots.txt",
            "https://site.test/a",
            "https://site.test/b",
            "https://site.test/c?page=2"
        ]
    );
    assert_eq!(rest["pages"][2]["parent"], "https://site.test/a");
    assert!(rest["continuation"].is_null());
    args["continuation"]["pending"][0]["url"] = json!("https://foreign.test/x");
    let (denied, calls) = site(args, "");
    assert_eq!(denied["status"], "error");
    assert!(calls.is_empty());
}

#[test]
fn crawl_resume_preserves_more_than_eight_links() {
    let body: String = (0..100).map(|i| format!("<a href='/{i}'>go</a>")).collect();
    let mut host = Fake::new(
        |r| json!({"status":200,"body":if r["url"].as_str().unwrap().ends_with("robots.txt"){""}else{&body},"final_url":r["url"],"content_type":"text/html","truncated":false}),
    );
    let r = handle(
        br#"{"crawl_url":"https://site.test/","max_pages":1}"#,
        &mut host,
    );
    assert_eq!(r["continuation"]["pending"].as_array().unwrap().len(), 100);
}
