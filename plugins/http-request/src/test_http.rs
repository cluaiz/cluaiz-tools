use super::*;

fn invoke(args: Value, response: Value) -> Value {
    handle(args.to_string().as_bytes(), |_| response)
}

#[test]
fn repeated_fields_and_deadlines_are_preserved() {
    let args = json!({"url":"https://site.test/a?page=2","query":[["tag","one two"],["tag","x&y"]],
        "headers":{"Accept":"application/json"},"timeout_ms":1200,"max_bytes":4096});
    let request = prepare(&args).unwrap();
    assert_eq!(
        request["url"],
        "https://site.test/a?page=2&tag=one+two&tag=x%26y"
    );
    assert_eq!(request["method"], "GET_NO_REDIRECT");
    assert_eq!(request["headers"]["accept"], "application/json");
    assert_eq!(request["timeout_ms"], 1200);
    assert_eq!(request["max_bytes"], 4096);
}

#[test]
fn invalid_input_never_reaches_http() {
    for more in [
        json!({"method":"POST"}),
        json!({"method":"PATCH"}),
        json!({"method":"DELETE"}),
        json!({"method":"PUT"}),
        json!({"method":false}),
        json!({"body":"x"}),
        json!({"url":"https://a:b@site.test/"}),
        json!({"url":"http://site.test"}),
        json!({"url":"https://site.test/?%74oken=x"}),
        json!({"query":[["API-key","x"]]}),
        json!({"headers":{"Authorization":"x"}}),
        json!({"headers":{"Cookie":"x"}}),
        json!({"headers":{"Accept":"{{secret:TEST}}"}}),
        json!({"headers":{"Accept":"a\nb"}}),
        json!({"headers":{"accept":"a","Accept":"b"}}),
        json!({"max_bytes":65537}),
        json!({"timeout_ms":0}),
        json!({"timeout_ms":20001}),
        json!({"query":[["a"]]}),
    ] {
        let mut args = json!({"url":"https://site.test/"});
        args.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let error = handle(args.to_string().as_bytes(), |_| panic!("unexpected HTTP"));
        assert_eq!(error["status"], "error", "{args}");
    }
}

#[test]
fn response_keeps_http_and_transport_errors_distinct() {
    let args = json!({"url":"https://site.test/data"});
    let error = invoke(
        args.clone(),
        json!({"error":"private detail","code":"network"}),
    );
    assert_eq!(error["status"], "error");
    assert!(!error.to_string().contains("private detail"));
    let response = invoke(
        args,
        json!({"status":429,"content_type":"application/problem+json; charset=UTF-8",
        "body":"{\"message\":\"later\"}","truncated":false,"retry_after":"5","set-cookie":"hidden"}),
    );
    assert_eq!(response["http_status"], 429);
    assert_eq!(response["json"]["message"], "later");
    assert_eq!(response["headers"]["retry_after"], "5");
    assert!(!response.to_string().contains("hidden"));
}

#[test]
fn never_expose_a_partial_json_value() {
    let args = json!({"url":"https://site.test"});
    let truncated = invoke(
        args.clone(),
        json!({"status":200,"content_type":"application/json","body":"1","truncated":true}),
    );
    assert!(truncated.get("json").is_none());
    assert_eq!(truncated["truncated"], true);
    let partial = invoke(args.clone(), json!({"status":206,"content_type":"text/plain",
                                              "body":"prefix","truncated":false}));
    assert_eq!(partial["http_status"], 206);
    assert_eq!(partial["truncated"], true);
    assert!(partial.get("text").is_none());
    for (mime, problem) in [
        ("application/json", "invalid_json"),
        ("image/png", "unsupported_content_type"),
    ] {
        let reply = invoke(
            args.clone(),
            json!({"status":200,"content_type":mime,"body":"broken","truncated":false}),
        );
        assert_eq!(reply["body_error"], problem);
    }
}

#[test]
fn metadata_and_text() {
    for verb in ["HEAD", "OPTIONS"] {
        let args = json!({"url":"https://site.test","method":verb});
        assert_eq!(prepare(&args).unwrap()["method"], verb);
        let reply = invoke(
            args,
            json!({"status":204,"allow":"GET, HEAD","truncated":false}),
        );
        assert_eq!(reply["headers"]["allow"], "GET, HEAD");
        assert!(reply.get("text").is_none());
    }
    let reply = invoke(
        json!({"url":"https://site.test"}),
        json!({"status":200,"body":"ok","content_type":"text/plain","truncated":false}),
    );
    assert_eq!(reply["text"], "ok");
}

#[test]
fn protected_execution_only_asks_for_a_host_grant() {
    let args = json!({"operation":"spend_approval","method":"PATCH","url":"https://other.test","text":"ignored"});
    let result = handle(args.to_string().as_bytes(), |req| {
        assert_eq!(req, &json!({"method":"APPROVED_HTTP","url":""}));
        json!({"code":"approval_required","error":"no grant"})
    });
    assert_eq!(result["code"],"approval_required");
    let result = invoke(args,json!({"status":201,"content_type":"application/json","body":"true","truncated":false}));
    assert_eq!(result["json"], true);
}
