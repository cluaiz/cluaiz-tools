use crate::{handle, host::testing::Fake};
use serde_json::json;

#[test]
fn discovery_resolves_base_deduplicates_and_preserves_queries() {
    let mut host = Fake::new(|r| {
        json!({"status":200,"final_url":r["url"],"content_type":"text/html; charset=utf-8",
        "body":r#"<base href="/docs/"><a href="policy#part">Refund</a><a href="policy">duplicate</a>
        <a href="?p=2">Next</a><a href="//other.org/">external</a><a href="mailto:x">mail</a>
        <a href="https://a@site.test/secret">user</a><a href="https://site.test:444/">port</a>"#})
    });
    let reply = handle(br#"{"discover_url":"https://site.test/"}"#, &mut host);
    assert_eq!(
        reply["links"],
        json!([{"url":"https://site.test/docs/policy","text":"Refund"},
        {"url":"https://site.test/docs/?p=2","text":"Next"}])
    );
    assert_eq!(host.calls.len(), 1);
}

#[test]
fn bad_discovery_inputs_never_fetch() {
    let mut host = Fake::new(|_| panic!("unexpected request"));
    for args in [
        json!({"discover_url":"http://site.test/"}),
        json!({"discover_url":"https://a:b@site.test"}),
        json!({"discover_url":"https://site.test/","query":"other"}),
    ] {
        assert_eq!(
            handle(args.to_string().as_bytes(), &mut host)["status"],
            "error"
        );
    }
}

#[test]
fn discovery_reports_redirects_and_limits() {
    let mut host = Fake::new(|_| json!({"status":200,"final_url":"https://other.test/"}));
    let input = br#"{"discover_url":"https://site.test/"}"#;
    assert_eq!(handle(input, &mut host)["status"], "error");
    let body: String = (0..101).map(|i| format!("<a href='/{i}'>a</a>")).collect();
    let mut host = Fake::new(
        |r| json!({"status":200,"final_url":r["url"],"body":body,"truncated":true,"content_type":"text/html"}),
    );
    let reply = handle(input, &mut host);
    assert_eq!(reply["links"].as_array().unwrap().len(), 100);
    assert_eq!(reply["output_truncated"], true);
    assert_eq!(reply["source_truncated"], true);
}
