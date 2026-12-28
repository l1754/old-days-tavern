use serde_json::Value;
use tauri::Url;
#[derive(Clone, Copy, Default, serde::Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub(super) enum Stage {
    #[default]
    Preparing,
    Connecting,
    Waiting,
    Receiving,
    Checking,
}
#[derive(Default)]
pub(super) struct Progress(std::sync::Mutex<Stage>);
impl Progress {
    pub(super) fn stage(&self) -> Stage {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn mark(&self, stage: Stage) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = stage;
    }
    fn received(&self, chunk: &[u8]) {
        if chunk.iter().any(|b| !b.is_ascii_whitespace()) {
            self.mark(Stage::Receiving);
        }
    }
}
pub(super) fn endpoint(base: &str) -> Result<Url, String> {
    let mut url = Url::parse(base.trim()).map_err(|_| "请填写接口地址")?;
    if !(url.scheme() == "https"
        || (url.scheme() == "http"
            && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.host_str().is_none()
    {
        return Err("仅支持 HTTPS 或本机 HTTP 接口".into());
    }
    let path = url.path().trim_end_matches('/');
    if !path.ends_with("/chat/completions") {
        url.set_path(&format!("{path}/chat/completions"));
    }
    Ok(url)
}

pub(super) fn validate(base: &str, key: &str, model: &str) -> Result<(), String> {
    if base.starts_with("chatgpt:") {
        if !key.is_empty() {
            return Err("订阅模式不使用 API Key".into());
        }
        return super::chatgpt::validate(base, model);
    }
    endpoint(base).map(|_| ())
}

pub(super) fn complete(base: &str, key: &str, body: &[u8], timeout: i32) -> Result<Value, String> {
    complete_metered(
        base,
        key,
        body,
        timeout,
        &mut Value::Null,
        &Progress::default(),
    )
}

pub(super) fn complete_metered(
    base: &str,
    key: &str,
    body: &[u8],
    timeout: i32,
    usage: &mut Value,
    progress: &Progress,
) -> Result<Value, String> {
    *usage = Value::Null;
    if base.starts_with("chatgpt:") {
        if !key.is_empty() {
            return Err("订阅模式不使用 API Key".into());
        }
        let value = super::chatgpt::infer(base, body, timeout, progress)?;
        record_usage(&value, usage);
        return Ok(value);
    }
    post(&endpoint(base)?, key, body, timeout, usage, progress)
}

pub(super) fn post(
    url: &Url,
    key: &str,
    body: &[u8],
    timeout: i32,
    usage: &mut Value,
    progress: &Progress,
) -> Result<Value, String> {
    let raw = http(
        url,
        key,
        body,
        timeout,
        "POST",
        "application/json",
        progress,
    )?;
    decode_reply(&raw, usage)
}

// Only numeric counters can leave the transport, even on a truncated response.
fn record_usage(value: &Value, usage: &mut Value) {
    let counts = &value["usage"];
    let cached = [
        &counts["prompt_cache_hit_tokens"],
        &counts["prompt_tokens_details"]["cached_tokens"],
        &counts["input_tokens_details"]["cached_tokens"],
    ]
    .into_iter()
    .find_map(Value::as_u64);
    for (name, field, alias) in [
        ("input", "prompt_tokens", "input_tokens"),
        ("output", "completion_tokens", "output_tokens"),
    ] {
        if let Some(n) = counts[field].as_u64().or_else(|| counts[alias].as_u64()) {
            usage[name] = Value::from(n);
        }
    }
    if let Some(n) = cached.filter(|&n| usage["input"].as_u64().is_some_and(|input| n <= input)) {
        usage["cached"] = Value::from(n);
    }
}

#[test]
fn cache_counts_only_accept_reported_input_subsets() {
    for (field, n) in [
        (serde_json::json!({"prompt_cache_hit_tokens":0}), Some(0)),
        (
            serde_json::json!({"prompt_tokens_details":{"cached_tokens":42}}),
            Some(42),
        ),
        (
            serde_json::json!({"input_tokens_details":{"cached_tokens":50}}),
            Some(50),
        ),
        (serde_json::json!({"prompt_cache_hit_tokens":101}), None),
        (Value::Null, None),
    ] {
        let mut counts = field;
        counts["input_tokens"] = Value::from(100);
        let mut usage = Value::Null;
        record_usage(&serde_json::json!({"usage":counts}), &mut usage);
        assert_eq!(usage["cached"].as_u64(), n);
    }
}

// Never relay arbitrary service text: error bodies may echo credentials or the entire prompt.
fn service_error(value: &Value) -> Option<&'static str> {
    let error = value.get("error").filter(|v| !v.is_null())?;
    Some(
        match error["code"].as_str().or_else(|| error["type"].as_str()) {
            Some("insufficient_quota" | "insufficient_balance" | "billing_hard_limit_reached") => {
                "账户额度不足"
            }
            Some("invalid_api_key" | "authentication_error") => "密钥无效或已过期",
            Some("permission_denied" | "permission_error") => "当前账号无权使用此模型",
            Some("model_not_found" | "invalid_model") => "模型不存在或不可用",
            Some("context_length_exceeded" | "input_too_long") => "输入超过模型上下文上限",
            Some("rate_limit_exceeded" | "rate_limit_error") => "请求过于频繁，请稍后重试",
            Some("unsupported_parameter" | "invalid_parameter") => "模型不支持当前请求参数",
            Some("overloaded_error" | "server_error") => "模型服务繁忙",
            _ => return None,
        },
    )
}
fn decode_reply(raw: &[u8], usage: &mut Value) -> Result<Value, String> {
    if raw.iter().all(u8::is_ascii_whitespace) {
        return Err("接口返回空响应".into());
    }
    let value: Value = serde_json::from_slice(raw).map_err(|_| "接口未返回有效 JSON")?;
    if value.get("error").is_some_and(|e| !e.is_null()) {
        return Err(service_error(&value)
            .unwrap_or("接口返回错误，未提供可识别的错误码")
            .into());
    }
    record_usage(&value, usage);
    if let Some(choice) = value["choices"].get(0) {
        match choice["finish_reason"].as_str() {
            Some("length" | "max_tokens") => return Err("模型回复被截断，已达输出上限".into()),
            Some("content_filter") => return Err("模型服务拦截了回复".into()),
            _ => {}
        }
        if choice["message"]["refusal"]
            .as_str()
            .is_some_and(|v| !v.is_empty())
        {
            return Err("模型拒绝了本次请求".into());
        }
    }
    Ok(value)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(super) fn http(
    _: &Url,
    _: &str,
    _: &[u8],
    _: i32,
    _: &str,
    _: &str,
    _: &Progress,
) -> Result<Vec<u8>, String> {
    Err("需要 Windows 客户端".into())
}

#[cfg(target_os = "macos")]
pub(super) fn http(
    url: &Url,
    key: &str,
    body: &[u8],
    timeout_ms: i32,
    method: &str,
    content_type: &str,
    progress: &Progress,
) -> Result<Vec<u8>, String> {
    use std::io::Read;
    use std::time::Duration;
    if !key.bytes().all(|b| b.is_ascii_graphic()) || timeout_ms <= 0 {
        return Err("凭据或超时参数无效".into());
    }
    progress.mark(Stage::Connecting);
    let mut builder = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_millis(timeout_ms as u64));
    if matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")) {
        builder = builder.no_proxy();
    }
    let client = builder.build().map_err(|_| "无法初始化模型网络连接")?;
    let verb = reqwest::Method::from_bytes(method.as_bytes()).map_err(|_| "请求方法无效")?;
    let mut request = client
        .request(verb, url.clone())
        .header(reqwest::header::CONTENT_TYPE, content_type)
        .body(body.to_vec());
    if !key.is_empty() {
        request = request.bearer_auth(key);
    }
    progress.mark(Stage::Waiting);
    let classify = |e: reqwest::Error| {
        if e.is_timeout() {
            format!("模型响应超时（{} 秒）", timeout_ms / 1000)
        } else if e.is_connect() {
            "无法连接模型接口，请检查网络或 TLS".into()
        } else {
            "模型网络请求失败".into()
        }
    };
    let mut response = request.send().map_err(classify)?;
    let status = response.status().as_u16();
    let limit = if status == 200 {
        4 * 1024 * 1024
    } else {
        16384
    };
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = response
            .read(&mut buf)
            .map_err(|_| format!("模型响应读取失败或超时（{} 秒）", timeout_ms / 1000))?;
        if n == 0 {
            break;
        }
        progress.received(&buf[..n]);
        if out.len() + n > limit {
            if status != 200 {
                break;
            }
            return Err("模型响应过长".into());
        }
        out.extend_from_slice(&buf[..n]);
    }
    if status != 200 {
        let detail = serde_json::from_slice(&out)
            .ok()
            .as_ref()
            .and_then(service_error);
        let reason = detail.unwrap_or(match status {
            400 | 422 => "模型请求参数不受支持",
            401 => "模型认证失败，请检查密钥或登录状态",
            402 => "模型账户余额不足",
            403 => "模型访问受限",
            404 => "未找到接口或模型",
            408 | 504 => "模型服务响应超时",
            413 => "请求内容过长",
            429 => "模型请求受限，请稍后重试",
            500..=599 => "模型服务暂时不可用",
            _ => "模型请求失败，请检查模型和接口",
        });
        return Err(format!("{reason}（HTTP {status}）"));
    }
    progress.mark(Stage::Checking);
    Ok(out)
}

#[cfg(windows)]
fn network_error(stage: &str, code: u32) -> String {
    use windows_sys::Win32::Networking::WinHttp::*;
    let reason = match code {
        ERROR_WINHTTP_TIMEOUT => "超时",
        ERROR_WINHTTP_NAME_NOT_RESOLVED => "域名解析失败",
        ERROR_WINHTTP_CANNOT_CONNECT => "无法建立连接",
        ERROR_WINHTTP_CONNECTION_ERROR => "连接中断",
        ERROR_WINHTTP_SECURE_FAILURE => "TLS 证书或安全连接异常",
        ERROR_WINHTTP_AUTODETECTION_FAILED
        | ERROR_WINHTTP_UNABLE_TO_DOWNLOAD_SCRIPT
        | ERROR_WINHTTP_BAD_AUTO_PROXY_SCRIPT => "代理配置异常",
        _ => "网络请求失败",
    };
    format!("模型{stage} · {reason}（WinHTTP {code}）")
}
#[cfg(windows)]
fn last_error(stage: &str) -> String {
    let code = std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or_default();
    network_error(stage, code as u32)
}
#[cfg(windows)]
fn proxy_mode(url: &Url) -> u32 {
    use windows_sys::Win32::Networking::WinHttp::*;
    match url.host_str() {
        Some("localhost") => WINHTTP_ACCESS_TYPE_NO_PROXY,
        Some(host)
            if host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback()) =>
        {
            WINHTTP_ACCESS_TYPE_NO_PROXY
        }

        _ => WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    }
}

#[cfg(windows)]
pub(super) fn http(
    url: &Url,
    key: &str,
    body: &[u8],
    timeout_ms: i32,
    method: &str,
    content_type: &str,
    progress: &Progress,
) -> Result<Vec<u8>, String> {
    progress.mark(Stage::Connecting);
    if !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("凭据格式无效".into());
    }
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::Networking::WinHttp::*;
    const ERROR: &str = "模型接口地址无效";
    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
    fn handle(stage: &str, p: *mut c_void) -> Result<Handle, String> {
        if p.is_null() {
            Err(last_error(stage))
        } else {
            Ok(Handle(p))
        }
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    let agent = wide("OldDays/1");
    let method = wide(method);
    let host = wide(url.host_str().ok_or(ERROR)?);
    let path = wide(url.path());
    let flags = if url.scheme() == "https" {
        WINHTTP_FLAG_SECURE
    } else {
        0
    };
    let mut headers = format!("Content-Type: {content_type}\r\n");
    if !key.is_empty() {
        headers.push_str(&format!("Authorization: Bearer {key}\r\n"));
    }
    // Synchronous handles stay alive through the read. Pointers refer to owned
    // buffers for the entire call. Never forward images or keys on redirects.
    unsafe {
        let session = handle(
            "初始化",
            WinHttpOpen(agent.as_ptr(), proxy_mode(url), null(), null(), 0),
        )?;
        if WinHttpSetTimeouts(session.0, 5000, 10000, 15000, timeout_ms) == 0 {
            return Err(last_error("配置超时参数"));
        }
        let conn = handle(
            "连接",
            WinHttpConnect(
                session.0,
                host.as_ptr(),
                url.port_or_known_default().ok_or(ERROR)?,
                0,
            ),
        )?;
        let req = handle(
            "创建请求",
            WinHttpOpenRequest(
                conn.0,
                method.as_ptr(),
                path.as_ptr(),
                null(),
                null(),
                null(),
                flags,
            ),
        )?;
        let disable: u32 = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
        let size = body.len() as u32;
        let headers = wide(&headers);
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&disable as *const u32).cast(),
            4,
        ) == 0
        {
            return Err(last_error("设置请求选项"));
        }
        // WinHTTP may wait for response headers during SendRequest itself.
        progress.mark(Stage::Waiting);
        if WinHttpSendRequest(
            req.0,
            headers.as_ptr(),
            u32::MAX,
            body.as_ptr().cast(),
            size,
            size,
            0,
        ) == 0
        {
            return Err(last_error("发送请求"));
        }
        if WinHttpReceiveResponse(req.0, null_mut()) == 0 {
            return Err(last_error("等待响应"));
        }
        let mut status = 0u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut 4,
            null_mut(),
        ) == 0
        {
            return Err(last_error("读取响应头"));
        }
        let status_error = |detail: Option<&str>| {
            let reason = detail.unwrap_or(match status {
                400 | 422 => "模型请求参数不受支持",
                401 => "模型认证失败，请检查密钥或登录状态",
                402 => "模型账户余额不足",
                403 => "模型访问受限",
                404 => "未找到接口或模型",
                407 => "代理需要认证",
                408 | 504 => "模型服务响应超时",
                413 => "请求内容过长",
                429 => "模型请求受限，请稍后重试",
                500..=599 => "模型服务暂时不可用",
                _ => "模型请求失败，请检查模型和接口",
            });
            format!("{reason}（HTTP {status}）")
        };
        if status != 200 && !matches!(status, 400 | 403 | 404 | 422 | 429) {
            return Err(status_error(None));
        }
        let started = std::time::Instant::now();
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            if started.elapsed().as_millis() > timeout_ms as u128 {
                return Err(format!("模型响应读取超时（{} 秒）", timeout_ms / 1000));
            }
            let mut available = 0;
            if WinHttpQueryDataAvailable(req.0, &mut available) == 0 {
                if status != 200 {
                    return Err(status_error(None));
                }
                return Err(last_error("读取响应"));
            }
            if available == 0 {
                break;
            }
            let mut n = 0;
            if WinHttpReadData(
                req.0,
                buf.as_mut_ptr().cast(),
                available.min(buf.len() as u32),
                &mut n,
            ) == 0
            {
                if status != 200 {
                    return Err(status_error(None));
                }
                return Err(last_error("读取响应"));
            }
            if n == 0 {
                break;
            }
            progress.received(&buf[..n as usize]);
            out.extend_from_slice(&buf[..n as usize]);
            if status != 200 && out.len() > 16384 {
                return Err(status_error(None));
            }
            if out.len() > 4 * 1024 * 1024 {
                return Err("模型响应过长".into());
            }
        }
        if status != 200 {
            let detail = serde_json::from_slice(&out)
                .ok()
                .as_ref()
                .and_then(service_error);
            return Err(status_error(detail));
        }
        progress.mark(Stage::Checking);
        Ok(out)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY,
    };
    #[test]
    fn loopback_stays_direct_only_remote_uses_system_proxy() {
        for base in [
            "http://127.0.0.1:11434",
            "http://localhost:9000",
            "http://[::1]:9000",
        ] {
            assert_eq!(
                proxy_mode(&endpoint(base).unwrap()),
                WINHTTP_ACCESS_TYPE_NO_PROXY
            )
        }
        assert_eq!(
            proxy_mode(&endpoint("https://api.deepseek.com/v1").unwrap()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
        );
    }
    #[test]
    fn errors_are_actionable_and_distinct() {
        for (code, msg) in [
            (12002, "超时"),
            (12007, "域名解析失败"),
            (12029, "无法建立连接"),
            (12030, "连接中断"),
            (12175, "TLS"),
            (99999, "网络请求失败"),
        ] {
            let error = network_error("等待响应", code);
            assert!(
                error.contains(msg)
                    && error.contains("等待响应")
                    && error.contains(&code.to_string()),
                "{error}"
            );
        }
    }
}

#[cfg(test)]
#[test]
fn failures_are_classified_without_echoing_credentials_or_provider_text() {
    for (raw, reason) in [
        ("", "空响应"),
        ("not json", "有效 JSON"),
        (
            r#"{"error":{"code":"model_not_found","message":"secret-key"}}"#,
            "模型不存在",
        ),
        (r#"{"error":{"code":"secret-key"}}"#, "未提供可识别"),
        (
            r#"{"choices":[{"finish_reason":"length","message":{"content":"secret-key"}}]}"#,
            "截断",
        ),
        (
            r#"{"choices":[{"message":{"refusal":"secret-key"}}]}"#,
            "拒绝",
        ),
    ] {
        let error = decode_reply(raw.as_bytes(), &mut Value::Null).unwrap_err();
        assert!(error.contains(reason) && !error.contains("secret-key"));
    }
}

#[cfg(test)]
#[test]
fn truncated_output_is_not_a_move_but_still_counts_usage() {
    let raw=br#"{"usage":{"prompt_tokens":2710,"completion_tokens":6144,"private":"secret"},"choices":[{"finish_reason":"length","message":{"content":"private"}}]}"#;
    let mut usage = Value::Null;
    let error = decode_reply(raw, &mut usage).unwrap_err();
    assert!(error.contains("输出上限") && !error.contains("private"));
    assert_eq!(usage, serde_json::json!({"input":2710,"output":6144}));
}

#[cfg(all(test, windows))]
#[test]
fn network_stage_ignores_keepalive_and_tracks_response() {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        time::{Duration, Instant},
    };
    let p = Progress::default();
    p.mark(Stage::Waiting);
    p.received(b"  \r\n");
    assert_eq!(p.stage(), Stage::Waiting);
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", server.local_addr().unwrap());
    std::thread::scope(|scope| {
        let worker =
            scope.spawn(|| complete_metered(&base, "test", b"{}", 5000, &mut Value::Null, &p));
        let (mut sock, _) = server.accept().unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
        let mut buf = [0; 4096];
        let mut input = Vec::new();
        while !input.ends_with(b"\r\n\r\n{}") {
            let n = sock.read(&mut buf).unwrap();
            assert!(n > 0);
            input.extend_from_slice(&buf[..n]);
        }
        let wait = |stage| {
            let start = Instant::now();
            while p.stage() != stage {
                assert!(
                    start.elapsed() < Duration::from_secs(3),
                    "wanted {stage:?}, got {:?}",
                    p.stage()
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait(Stage::Waiting);
        let body = r#"{"choices":[{"message":{"content":"ok"},"finish_reason":"stop"}]}"#;
        write!(
            sock,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            &body[..20]
        )
        .unwrap();
        wait(Stage::Receiving);
        sock.write_all(&body.as_bytes()[20..]).unwrap();
        worker.join().unwrap().unwrap();
        assert_eq!(p.stage(), Stage::Checking);
    });
}
