use super::{handle, host::testing::Fake};
use serde_json::{json, Value};

fn read(options: Value, html: &str, cut: bool) -> Value {
    let mut args = options;
    args["url"] = json!("example.org");
    let mut http = Fake::new(|_| {
        json!({
            "status":200,"content_type":"text/html","final_url":"https://example.org/",
            "body":html,"truncated":cut
        })
    });
    let result = handle(args.to_string().as_bytes(), &mut http);
    assert_eq!(http.calls.len(), 1);
    result
}

#[test]
fn scoped_prices_and_explicit_menu_text() {
    let page =
        "<nav id=menu>Shop<script>skip</script> now</nav><b class=price>1</b><b class=price>2</b>";
    assert_eq!(
        read(json!({"selector":"#menu"}), page, false)["items"],
        json!(["Shop now"])
    );
    assert_eq!(
        read(json!({"selector":"b.price"}), page, false)["items"],
        json!(["1", "2"])
    );
}

#[test]
fn hrefs_keep_position_and_do_not_follow_links() {
    let page = "<nav><a href='/pay'>Pay</a><a>Help</a></nav>";
    let r = read(json!({"selector":"nav a","attribute":"href"}), page, false);
    assert_eq!(r["items"], json!(["/pay", null]));
}

#[test]
fn raw_source_and_selected_markup_are_distinct() {
    let page = "<DIV><b>A</b></DIV>";
    assert_eq!(
        read(json!({"format":"html"}), page, false)["items"],
        json!([page])
    );
    assert_eq!(
        read(json!({"format":"html","selector":"b"}), page, false)["items"],
        json!(["<b>A</b>"])
    );
}

#[test]
fn incomplete_page_and_missing_match_are_distinct() {
    for cut in [true, false] {
        let r = read(json!({"selector":"#absent"}), "<div>Hi</div>", cut);
        assert_eq!(r["items"], json!([]));
        assert_eq!(r["source_truncated"], cut);
        assert_eq!(r["output_truncated"], false);
    }
}

#[test]
fn limit_is_shared_and_counts_unicode() {
    let r = read(
        json!({"selector":"p","max_chars":3}),
        "<p>ab</p><p>हिंदी</p>",
        false,
    );
    assert_eq!(r["items"], json!(["ab", "ह"]));
    assert_eq!(r["output_truncated"], true);
    let r = read(json!({"selector":"p"}), &"<p></p>".repeat(101), false);
    assert_eq!(r["items"].as_array().unwrap().len(), 100);
    assert_eq!(r["output_truncated"], true);
}

#[test]
fn bad_options_never_issue_requests() {
    let mut http = Fake::new(|_| panic!("invalid request reached host"));
    for field in ["url", "query"] {
        for mut input in [
            json!({"selector":"["}),
            json!({"selector":false}),
            json!({"format":"pdf"}),
            json!({"attribute":"href"}),
            json!({"format":"html","selector":"a","attribute":"href"}),
        ] {
            input[field] = json!("https://example.org/");
            assert_eq!(
                handle(input.to_string().as_bytes(), &mut http)["status"],
                "error"
            );
        }
    }
    assert!(http.calls.is_empty());
}

#[test]
fn selection_requires_html() {
    let mut http =
        Fake::new(|_| json!({"status":200,"body":"{}","content_type":"application/json"}));
    assert_eq!(
        handle(br#"{"url":"example.org","selector":"p"}"#, &mut http)["status"],
        "error"
    );
}

#[test]
fn empty_url_and_bad_limits_never_fetch() {
    let mut http = Fake::new(|_| panic!("unexpected network call"));
    for input in [
        json!({"url":" "}),
        json!({"url":"example.org","max_chars":-1}),
        json!({"url":"example.org","max_chars":"3"}),
        json!({"url":"example.org","max_chars":0}),
    ] {
        assert_eq!(
            handle(input.to_string().as_bytes(), &mut http)["status"],
            "error"
        );
    }
    assert!(http.calls.is_empty());
}

#[test]
fn mime_parameters_cannot_turn_plain_text_into_html() {
    let mut http = Fake::new(
        |_| json!({"status":200,"body":"<p>literal</p>","content_type":"text/plain; name=page.html"}),
    );
    assert_eq!(
        handle(br#"{"url":"example.org","selector":"p"}"#, &mut http)["status"],
        "error"
    );
}
