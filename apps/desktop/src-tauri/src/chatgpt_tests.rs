use super::*;
#[test]
fn state_and_issued_client_are_required() {
    assert!(callback("/auth/callback?state=a&code=x", "b", DYNAMIC).is_none());
    assert!(callback("/auth/callback?state=a&code=x", "a", DYNAMIC)
        .unwrap()
        .is_err());
    assert!(
        callback("/auth/callback?state=a&error=access_denied", "a", DYNAMIC)
            .unwrap()
            .is_err()
    );
    assert_eq!(
        callback("/auth/callback?state=a&code=x&client_id=id", "a", DYNAMIC)
            .unwrap()
            .unwrap(),
        ("x".to_string(), "id".to_string())
    );
}

// Self-contained synthetic public key and signed fixture. No private key or account.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn verify_signed_id_and_reject_wrong_nonce_audience_and_signature() {
    let jwks = json!({"keys":[{"kid":"test","kty":"RSA","n":"y9AQBYUYx0SuO20564FcuHN6Tf1bK_SG-KRxxZ0DT4HqVteA8tujhGEjBD5rvLQ9BegRq9sGSY2pmqdZHCGn83El6HcZUKBfTNQHD8zk60xg5htcCI2oAcnCP5gSeg3-4_8uNFMcMrbjasYKdeKA0SOHIykLX_R-tK3T7ItvHblc1XO8NHJYms_HkGOGQY2C85UEoXklJnAA6efO63QNcxPRgG_MJE9liu0rWAu9QHG-CYMuHkVaW1UB6hZStWb86HgTpObpzl-fI5Wkp0BZsmT0h-2z3fVKQI8y-b_peDxt6ICXOTqxQ6Wd62HEDIIf_oFKLQSLutlccGDRi_CUFw","e":"AQAB"}]});
    let token="eyJhbGciOiJSUzI1NiIsImtpZCI6InRlc3QifQ.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsIm5vbmNlIjoibiIsInN1YiI6InRlc3QtdXNlciIsImF1ZCI6ImFwcCIsImV4cCI6NDEwMjQ0NDgwMH0.TfqKfVZWg2Od-gA8YfzjbBLfa22KDTC5mcMZvkZPhNkV3HDyL_H47VHGJ3c6XYTisKB54Xufuls8ZAQFQRIe-IgbpBjsWAH8rKug7zFnoFqmP3VV4hxDg58ibbBhqTPoL0xxxEUXcDDvjC0Pgr8PJPk9cg4LPyVspcG_qkvF_5i1cyZLbijt6w24w2-C0lS_sYBQOtIDjsU5GHe44qahhQURyMndW0quZfseVqQKo2II3-hCWvi-d6y2d3VPriIlkIg0hpH14_2MuKhFVKFZvA_R8uxImJ2fgHriDdhj10nvuhsMI4eqApfAhHfzWsiYLlI5XKArmoPRNE15FOVvRw";
    assert_eq!(
        identity(token, &jwks, "app", "n").unwrap(),
        digest("test-user")
    );
    assert!(identity(token, &jwks, "other", "n").is_err());
    assert!(identity(token, &jwks, "app", "other").is_err());
    let (prefix, sig) = token.rsplit_once('.').unwrap();
    let mut bytes = decode(sig).unwrap();
    bytes[0] ^= 1;
    assert!(identity(
        &format!("{prefix}.{}", B64.encode(bytes)),
        &jwks,
        "app",
        "n"
    )
    .is_err());
}
#[test]
fn scoped_models_and_routes_never_fall_back_to_api_billing() {
    assert!(permissions(&json!({"scope":"openid email"})).is_err());
    assert!(permissions(&json!({"scope":"openid chatgpt.tokens.use.direct"})).is_ok());
    let choices=models(&json!({"models":[{"slug":"one","visibility":"hidden"},{"slug":"two","display_name":"Two","visibility":"list"}]})).unwrap();
    assert_eq!(choices, vec![("two".into(), "Two".into())]);
    let info = Info {
        route: "chatgpt:abc".into(),
        models: choices,
        first: false,
    };
    assert!(check(&info, "chatgpt:other", "two").is_err());
    assert!(check(&info, "chatgpt:abc", "one").is_err());
    assert!(check(&info, "chatgpt:abc", "two").is_ok());
    assert!(super::super::model_api::complete("chatgpt:abc", "key", b"{}", 50).is_err());
    assert!(fetch(
        "https://example.org/v1/responses",
        "ignored",
        "POST",
        &[],
        "application/json",
        50,
        &Default::default()
    )
    .is_err());
}
#[test]
fn responses_input_and_stream_for_deck_vision_and_battle() {
    let data=convert(&json!({"model":"two","messages":[{"role":"system","content":"read"},{"role":"user","content":[{"type":"text","text":"go"},{"type":"image_url","image_url":{"url":"data:image/jpeg;base64,/9j/"}}]}]})).unwrap();
    assert_eq!(data["instructions"], "read");
    assert_eq!(data["store"], false);
    assert_eq!(data["stream"], true);
    assert_eq!(data["input"][0]["content"][1]["type"], "input_image");
    let chat =
        convert(&json!({"model":"two","messages":[{"content":"choose"},{"content":"battle"}]}))
            .unwrap();
    assert_eq!(chat["input"][0]["content"], "battle");
    let partial = r#"data: {"type":"response.output_text.delta","delta":"test"}
"#;
    assert!(completed(partial.as_bytes()).is_err());
    let bytes = format!("{partial}data: {{\"type\":\"response.completed\"}}");
    assert_eq!(
        completed(bytes.as_bytes()).unwrap()["choices"][0]["message"]["content"],
        "test"
    );
}
#[test]
fn rfc7636_challenge() {
    assert_eq!(
        digest("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn remembered_account_requires_fresh_access() {
    let a = Account {
        client: "test".into(),
        refresh: "refresh".into(),
        access: "ACCESS_NOT_STORED".into(),
        expires: 99999,
        info: Info {
            route: "chatgpt:saved".into(),
            models: vec![("a".into(), "A".into())],
            first: false,
        },
    };
    let stored = serde_json::to_string(&a).unwrap();
    assert!(!stored.contains("ACCESS_NOT_STORED"));
    let restored: Account = serde_json::from_str(&stored).unwrap();
    assert!(restored.access.is_empty());
    assert_eq!(restored.expires, 0);
    assert_eq!(restored.refresh, "refresh");
    assert!(check(&restored.info, "chatgpt:saved", "a").is_ok());
}

#[test]
fn subscription_converts_explicit_reasoning_only() {
    let mut chat = json!({"model":"gpt-5.4","messages":[{"content":"rules"},{"content":"view"}]});
    assert!(convert(&chat).unwrap().get("reasoning").is_none());
    chat["reasoning_effort"] = json!("low");
    assert_eq!(
        convert(&chat).unwrap()["reasoning"],
        json!({"effort":"low"})
    );
}
