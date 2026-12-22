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

#[test]
fn page_views_keep_associations_and_bound_output() {
    let page="<base href='/shop/'><title>Shop</title><h2 id='top'>Shop</h2><p class='price hot'>42</p><a href='item'>Details</a><img src='p.jpg' alt='Box'><a href='javascript:void(0)'>skip</a>";
    let view=|s|read(json!({"format":s}),page,false);
    assert_eq!(view("links")["items"],json!([{"url":"https://example.org/shop/item","text":"Details"}]));
    assert_eq!(view("images")["items"][0]["text"],"Box");
    assert_eq!(view("ids")["items"][0],"top");
    assert_eq!(view("classes")["items"][0],json!(["price","hot"]));
    assert_eq!(view("metadata")["items"][0]["value"],"Shop");
    assert_eq!(view("markdown")["content"],"## Shop\n\n42");
    assert_eq!(read(json!({"format":"links","max_chars":3}),page,false)["truncated"],true);
    assert_eq!(read(json!({"format":"json"}),"[42]",false)["content"],json!([42]));
    assert_eq!(read(json!({"format":"json"}),"[42]",true)["status"],"error");
}

#[test]
fn only_retained_items_count_towards_view_limits() {
    let page="<a href='/x'>x</a>".repeat(100)+"<a href='javascript:void(0)'>bad</a>";
    assert_eq!(read(json!({"format":"links"}),&page,false)["truncated"],false);
    assert_eq!(read(json!({"format":"markdown","max_chars":2}),"<p>Hi</p>",false)["content"],"Hi");
    let out=read(json!({"format":"images"}),"<base href='data:,bad'><base href='/good/'><img src=''><img src='x'>",false);
    assert_eq!(out["items"],json!([{"url":"https://example.org/good/x","text":""}]));
}

#[test]
fn missing_fields_never_shift_rows_and_exclusions_remove_descendants() {
    let page="<article><a href='a'>A</a></article><article><a href='b'>B</a><b>42<i>x</i></b></article><article class='ad'><b>5</b></article>";
    let args=json!({"selector":"article","exclude":".ad,i","fields":{"url":{"selector":"a","attribute":"href"},"price":{"selector":"b"}}});
    let result=read(args.clone(),page,false);
    assert_eq!(result["items"],json!([{"url":"a","price":null},{"url":"b","price":"42"}]));
    let mut limited=args;
    limited["max_chars"]=json!(2);
    let limited=read(limited,page,false);
    assert_eq!(limited["items"],json!([]));
    assert_eq!(limited["truncated"],true);
}

#[test]
fn csv_uses_encoded_records_including_header_and_keeps_full_rows() {
    let page = format!("<article><a href='{}'>name</a></article>", "\\".repeat(20));
    let args = json!({"format":"csv","selector":"article","fields":{"a":{"selector":"a","attribute":"href"}},"max_chars":30});
    let out = read(args, &page, false);
    assert_eq!(out["content"], format!("\"a\"\r\n\"{}\"\r\n", "\\".repeat(20)));
    assert_eq!(out["truncated"], false);
    assert_eq!(handle(br#"{"url":"example.org","format":"csv"}"#, &mut Fake::new(|_| panic!("invalid csv reached host")))["status"], "error");
    assert_eq!(read(json!({"format":"csv","selector":"p","max_chars":14}), "<p>x</p><p>long</p>", false)["content"], "\"value\"\r\n\"x\"\r\n");
}
