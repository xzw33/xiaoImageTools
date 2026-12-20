use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{IpAddr, ToSocketAddrs};
use std::path::Path;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use encoding_rs::{Encoding, UTF_8};
use flate2::read::GzDecoder;
use reqwest::blocking::{Client, Response};
use reqwest::header::{HeaderName, HeaderValue, CONTENT_TYPE, RETRY_AFTER};
use reqwest::redirect::Policy;
use reqwest::{Method, StatusCode};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::error::CompositeError;

const MAX_REDIRECTS: usize = 10;
const MAX_FETCH_TEXT_BYTES: usize = 5 * 1024 * 1024;
pub(crate) const MAX_DOWNLOAD_BYTES: u64 = 100 * 1024 * 1024;
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

const BLOCKED_HEADERS: [&str; 5] = [
    "cookie",
    "authorization",
    "proxy-authorization",
    "host",
    "content-length",
];

#[derive(Debug, Clone)]
pub(crate) struct HttpOptions {
    pub(crate) allow_loopback: bool,
    pub(crate) min_interval: Duration,
    pub(crate) max_retries: u32,
}

impl Default for HttpOptions {
    fn default() -> Self {
        Self {
            allow_loopback: false,
            min_interval: Duration::from_millis(300),
            max_retries: 2,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct AllowedHosts {
    patterns: Vec<String>,
    allow_loopback: bool,
}

fn normalize_host_pattern(raw: &str) -> Result<String, CompositeError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CompositeError::invalid_input("允许访问的域名不能为空"));
    }
    let (wildcard, host_part) = match trimmed.strip_prefix("*.") {
        Some(rest) => (true, rest),
        None => (false, trimmed),
    };
    if host_part.is_empty()
        || host_part.contains("://")
        || host_part.contains('/')
        || host_part.contains('@')
        || host_part.contains('?')
        || host_part.contains('#')
    {
        return Err(CompositeError::invalid_input(format!(
            "域名格式不合法：{raw}"
        )));
    }
    let url = Url::parse(&format!("https://{host_part}"))
        .map_err(|_| CompositeError::invalid_input(format!("域名格式不合法：{raw}")))?;
    if url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(CompositeError::invalid_input(format!(
            "只填写域名，不要包含协议、端口或路径：{raw}"
        )));
    }
    let host = url
        .host_str()
        .ok_or_else(|| CompositeError::invalid_input(format!("域名格式不合法：{raw}")))?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if wildcard && host.parse::<IpAddr>().is_ok() {
        return Err(CompositeError::invalid_input("通配符域名不能用于 IP 地址"));
    }
    Ok(if wildcard {
        format!("*.{host}")
    } else {
        host
    })
}

fn host_matches(pattern: &str, host: &str) -> bool {
    if let Some(suffix) = pattern.strip_prefix("*.") {
        host.len() > suffix.len()
            && host.ends_with(suffix)
            && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
    } else {
        pattern == host
    }
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            !(ip.is_unspecified()
                || ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_multicast()
                || ip.is_documentation())
        }
        IpAddr::V6(ip) => {
            let first = ip.segments()[0];
            !(ip.is_unspecified()
                || ip.is_loopback()
                || ip.is_multicast()
                || (first & 0xfe00) == 0xfc00
                || (first & 0xffc0) == 0xfe80)
        }
    }
}

impl AllowedHosts {
    pub(crate) fn new(hosts: &[String], allow_loopback: bool) -> Result<Self, CompositeError> {
        if hosts.is_empty() {
            return Err(CompositeError::invalid_input("至少需要允许一个来源域名"));
        }
        let mut patterns = Vec::with_capacity(hosts.len());
        for host in hosts {
            let normalized = normalize_host_pattern(host)?;
            if !patterns.contains(&normalized) {
                patterns.push(normalized);
            }
        }
        Ok(Self {
            patterns,
            allow_loopback,
        })
    }

    pub(crate) fn check_url_syntax(&self, url: &Url) -> Result<(), CompositeError> {
        if url.scheme() != "https" && !(self.allow_loopback && url.scheme() == "http") {
            return Err(CompositeError::host_not_allowed(format!(
                "只允许 HTTPS 地址：{url}"
            )));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(CompositeError::host_not_allowed(
                "URL 中不允许包含用户名或密码",
            ));
        }
        let host = url
            .host_str()
            .ok_or_else(|| CompositeError::host_not_allowed(format!("URL 没有主机名：{url}")))?
            .trim_end_matches('.')
            .to_ascii_lowercase();
        if !self.patterns.iter().any(|pattern| host_matches(pattern, &host)) {
            return Err(CompositeError::host_not_allowed(format!(
                "域名 {host} 不在允许列表内：{url}"
            )));
        }
        Ok(())
    }

    pub(crate) fn check_url(&self, url: &Url) -> Result<(), CompositeError> {
        self.check_url_syntax(url)?;
        if self.allow_loopback {
            return Ok(());
        }
        let host = url
            .host_str()
            .ok_or_else(|| CompositeError::host_not_allowed(format!("URL 没有主机名：{url}")))?
            .trim_end_matches('.')
            .to_ascii_lowercase();
        let port = url.port_or_known_default().unwrap_or(443);
        let addrs = (host.as_str(), port).to_socket_addrs().map_err(|e| {
            CompositeError::network(format!("解析域名 {host} 失败：{e}"))
        })?;
        let mut found = false;
        for addr in addrs {
            found = true;
            if !is_public_ip(addr.ip()) {
                return Err(CompositeError::host_not_allowed(format!(
                    "域名 {host} 解析到非公网地址 {}，已拒绝访问",
                    addr.ip()
                )));
            }
        }
        if !found {
            return Err(CompositeError::network(format!(
                "域名 {host} 没有可用地址"
            )));
        }
        Ok(())
    }
}

pub(crate) fn parse_https_url(raw: &str) -> Result<Url, CompositeError> {
    let url = Url::parse(raw.trim())
        .map_err(|e| CompositeError::invalid_input(format!("链接格式不合法：{e}")))?;
    if url.scheme() != "https" {
        return Err(CompositeError::invalid_input("下载链接必须使用 HTTPS"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(CompositeError::invalid_input(
            "下载链接不允许包含用户名或密码",
        ));
    }
    if url.host_str().is_none() {
        return Err(CompositeError::invalid_input("下载链接没有主机名"));
    }
    Ok(url)
}

fn header_name(name: &str) -> Result<HeaderName, CompositeError> {
    let lower = name.to_ascii_lowercase();
    if BLOCKED_HEADERS.contains(&lower.as_str()) {
        return Err(CompositeError::host_not_allowed(format!(
            "不允许脚本设置请求头 {name}"
        )));
    }
    HeaderName::from_bytes(name.as_bytes())
        .map_err(|e| CompositeError::invalid_input(format!("请求头名称不合法 {name}：{e}")))
}

fn header_value(name: &str, value: &str) -> Result<HeaderValue, CompositeError> {
    if value.contains('\r') || value.contains('\n') {
        return Err(CompositeError::invalid_input(format!(
            "请求头 {name} 的值不能包含换行"
        )));
    }
    HeaderValue::from_str(value)
        .map_err(|e| CompositeError::invalid_input(format!("请求头 {name} 的值不合法：{e}")))
}

pub(crate) fn validate_custom_headers(
    headers: &BTreeMap<String, String>,
) -> Result<(), CompositeError> {
    for (name, value) in headers {
        header_name(name)?;
        header_value(name, value)?;
    }
    Ok(())
}

fn apply_custom_headers(
    builder: reqwest::blocking::RequestBuilder,
    headers: &BTreeMap<String, String>,
) -> Result<reqwest::blocking::RequestBuilder, CompositeError> {
    let mut result = builder;
    for (name, value) in headers {
        result = result.header(header_name(name)?, header_value(name, value)?);
    }
    Ok(result)
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FetchOptions {
    method: Option<String>,
    headers: Option<BTreeMap<String, String>>,
    body: Option<String>,
}

pub(crate) struct HttpClient {
    client: Client,
    hosts: AllowedHosts,
    options: HttpOptions,
    last_request: Mutex<Option<Instant>>,
    cancel: CancellationToken,
}

fn retryable_status(status: StatusCode) -> bool {
    matches!(status.as_u16(), 408 | 425 | 429 | 500 | 502 | 503 | 504)
}

fn response_retry_delay(response: &Response, attempt: u32) -> Duration {
    if let Some(value) = response.headers().get(RETRY_AFTER) {
        if let Ok(text) = value.to_str() {
            if let Ok(seconds) = text.trim().parse::<u64>() {
                return Duration::from_secs(seconds).min(MAX_RETRY_DELAY);
            }
        }
    }
    Duration::from_millis(400 * (1u64 << attempt.min(5))).min(MAX_RETRY_DELAY)
}

fn retry_delay(attempt: u32) -> Duration {
    Duration::from_millis(400 * (1u64 << attempt.min(5))).min(MAX_RETRY_DELAY)
}

impl HttpClient {
    #[allow(deprecated)]
    pub(crate) fn new(
        hosts: AllowedHosts,
        options: HttpOptions,
        cancel: CancellationToken,
    ) -> Result<Self, CompositeError> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let redirect_hosts = hosts.clone();
        let policy = Policy::custom(move |attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS {
                return attempt.error("redirect limit exceeded");
            }
            match redirect_hosts.check_url(attempt.url()) {
                Ok(()) => attempt.follow(),
                Err(_) => attempt.error("redirect host not allowed"),
            }
        });
        let client = Client::builder()
            .user_agent(format!("xiaoImageTools/{}", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .redirect(policy)
            .build()
            .map_err(|e| CompositeError::network(format!("初始化 HTTP 客户端失败：{e}")))?;
        Ok(Self {
            client,
            hosts,
            options,
            last_request: Mutex::new(None),
            cancel,
        })
    }

    fn sleep(&self, duration: Duration) -> Result<(), CompositeError> {
        let mut remaining = duration;
        while !remaining.is_zero() {
            if self.cancel.is_cancelled() {
                return Err(CompositeError::Cancelled);
            }
            let step = remaining.min(Duration::from_millis(50));
            thread::sleep(step);
            remaining = remaining.saturating_sub(step);
        }
        if self.cancel.is_cancelled() {
            return Err(CompositeError::Cancelled);
        }
        Ok(())
    }

    fn wait_for_slot(&self) -> Result<(), CompositeError> {
        if self.cancel.is_cancelled() {
            return Err(CompositeError::Cancelled);
        }
        let interval = self.options.min_interval;
        if !interval.is_zero() {
            loop {
                let wait = {
                    let last = self
                        .last_request
                        .lock()
                        .map_err(|e| CompositeError::io(format!("HTTP 限速锁失败：{e}")))?;
                    last.map(|timestamp| {
                        (timestamp + interval).saturating_duration_since(Instant::now())
                    })
                    .unwrap_or(Duration::ZERO)
                };
                if wait.is_zero() {
                    break;
                }
                self.sleep(wait)?;
            }
        }
        let mut last = self
            .last_request
            .lock()
            .map_err(|e| CompositeError::io(format!("HTTP 限速锁失败：{e}")))?;
        *last = Some(Instant::now());
        Ok(())
    }

    fn map_error(&self, url: &Url, error: reqwest::Error) -> CompositeError {
        let mut chain = String::new();
        let mut source: Option<&(dyn std::error::Error + 'static)> = Some(&error);
        while let Some(current) = source {
            chain.push_str(&current.to_string());
            chain.push('\n');
            source = current.source();
        }
        if chain.contains("redirect host not allowed") {
            return CompositeError::host_not_allowed(format!("重定向目标不在允许列表内：{url}"));
        }
        if error.is_timeout() {
            return CompositeError::network(format!("请求超时：{url}"));
        }
        CompositeError::network(format!(
            "请求 {url} 失败：{}",
            chain.trim().replace('\n', "：")
        ))
    }

    fn should_retry_error(error: &reqwest::Error) -> bool {
        error.is_timeout() || error.is_connect() || error.is_request() || error.is_body()
    }

    fn read_limited(response: Response, max_bytes: usize) -> Result<Vec<u8>, CompositeError> {
        if let Some(length) = response.content_length() {
            if length > max_bytes as u64 {
                return Err(CompositeError::network(format!(
                    "响应大小 {length} 超过上限 {max_bytes} 字节"
                )));
            }
        }
        let mut body = Vec::new();
        response
            .take(max_bytes as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|e| CompositeError::network(format!("读取响应失败：{e}")))?;
        if body.len() > max_bytes {
            return Err(CompositeError::network(format!(
                "响应大小超过上限 {max_bytes} 字节"
            )));
        }
        Ok(body)
    }

    fn decode_text(bytes: &[u8], content_type: Option<&str>) -> String {
        if let Some((encoding, _)) = Encoding::for_bom(bytes) {
            return encoding.decode(bytes).0.into_owned();
        }
        let encoding = content_type
            .and_then(|value| {
                value.split(';').find_map(|part| {
                    let (name, value) = part.trim().split_once('=')?;
                    if name.trim().eq_ignore_ascii_case("charset") {
                        Encoding::for_label(value.trim().trim_matches('"').as_bytes())
                    } else {
                        None
                    }
                })
            })
            .unwrap_or(UTF_8);
        encoding.decode(bytes).0.into_owned()
    }

    fn decompress_gzip(bytes: &[u8]) -> Result<Vec<u8>, CompositeError> {
        let mut output = Vec::new();
        GzDecoder::new(bytes)
            .take(MAX_FETCH_TEXT_BYTES as u64 + 1)
            .read_to_end(&mut output)
            .map_err(|e| CompositeError::network(format!("解压 gzip 响应失败：{e}")))?;
        if output.len() > MAX_FETCH_TEXT_BYTES {
            return Err(CompositeError::network(format!(
                "解压后的响应超过上限 {MAX_FETCH_TEXT_BYTES} 字节"
            )));
        }
        Ok(output)
    }

    pub(crate) fn fetch_text(
        &self,
        raw_url: &str,
        options_json: &str,
    ) -> Result<String, CompositeError> {
        let url = Url::parse(raw_url)
            .map_err(|e| CompositeError::invalid_input(format!("URL 格式不合法：{e}")))?;
        self.hosts.check_url(&url)?;
        let options: FetchOptions = serde_json::from_str(options_json)
            .map_err(|e| CompositeError::invalid_input(format!("fetch 选项不合法：{e}")))?;
        let method_text = options.method.unwrap_or_else(|| "GET".to_string());
        let method = Method::from_bytes(method_text.as_bytes())
            .map_err(|e| CompositeError::invalid_input(format!("请求方法不合法：{e}")))?;
        if !matches!(method, Method::GET | Method::POST | Method::HEAD) {
            return Err(CompositeError::invalid_input(
                "脚本的 fetch 只支持 GET、POST 和 HEAD",
            ));
        }
        let headers = options.headers.unwrap_or_default();
        validate_custom_headers(&headers)?;
        let body = options.body;
        let max_attempts = self.options.max_retries.saturating_add(1);
        for attempt in 0..max_attempts {
            self.wait_for_slot()?;
            let mut builder = self.client.request(method.clone(), url.clone());
            builder = apply_custom_headers(builder, &headers)?;
            builder = builder.timeout(Duration::from_secs(60));
            if let Some(body) = &body {
                builder = builder.body(body.clone());
            }
            match builder.send() {
                Ok(response) => {
                    let status = response.status();
                    if status.is_success() {
                        let content_type = response
                            .headers()
                            .get(CONTENT_TYPE)
                            .and_then(|value| value.to_str().ok())
                            .map(str::to_owned);
                        let gzip_body = url.path().ends_with(".gz")
                            || content_type.as_deref().is_some_and(|value| {
                                value.to_ascii_lowercase().contains("application/gzip")
                                    || value
                                        .to_ascii_lowercase()
                                        .contains("application/x-gzip")
                            });
                        let bytes = Self::read_limited(response, MAX_FETCH_TEXT_BYTES)?;
                        let bytes = if gzip_body {
                            Self::decompress_gzip(&bytes)?
                        } else {
                            bytes
                        };
                        return Ok(Self::decode_text(&bytes, content_type.as_deref()));
                    }
                    if retryable_status(status) && attempt + 1 < max_attempts {
                        let delay = response_retry_delay(&response, attempt);
                        self.sleep(delay)?;
                        continue;
                    }
                    return Err(CompositeError::network(format!(
                        "请求 {url} 失败：HTTP {status}"
                    )));
                }
                Err(error) => {
                    if attempt + 1 < max_attempts && Self::should_retry_error(&error) {
                        self.sleep(retry_delay(attempt))?;
                        continue;
                    }
                    return Err(self.map_error(&url, error));
                }
            }
        }
        Err(CompositeError::network(format!("请求 {url} 失败")))
    }

    pub(crate) fn download_file(
        &self,
        raw_url: &str,
        headers: Option<&BTreeMap<String, String>>,
        target: &Path,
    ) -> Result<(), CompositeError> {
        let url = Url::parse(raw_url)
            .map_err(|e| CompositeError::invalid_input(format!("URL 格式不合法：{e}")))?;
        self.hosts.check_url(&url)?;
        let custom_headers = headers.cloned().unwrap_or_default();
        validate_custom_headers(&custom_headers)?;
        let max_attempts = self.options.max_retries.saturating_add(1);
        for attempt in 0..max_attempts {
            if self.cancel.is_cancelled() {
                return Err(CompositeError::Cancelled);
            }
            self.wait_for_slot()?;
            let _ = std::fs::remove_file(target);
            let mut builder = self.client.get(url.clone());
            builder = apply_custom_headers(builder, &custom_headers)?;
            builder = builder.timeout(Duration::from_secs(600));
            let response = match builder.send() {
                Ok(response) => response,
                Err(error) => {
                    if attempt + 1 < max_attempts && Self::should_retry_error(&error) {
                        self.sleep(retry_delay(attempt))?;
                        continue;
                    }
                    return Err(self.map_error(&url, error));
                }
            };
            let status = response.status();
            if !status.is_success() {
                if retryable_status(status) && attempt + 1 < max_attempts {
                    let delay = response_retry_delay(&response, attempt);
                    self.sleep(delay)?;
                    continue;
                }
                return Err(CompositeError::network(format!(
                    "下载 {url} 失败：HTTP {status}"
                )));
            }
            if let Some(length) = response.content_length() {
                if length > MAX_DOWNLOAD_BYTES {
                    return Err(CompositeError::network(format!(
                        "文件大小 {length} 超过上限 {MAX_DOWNLOAD_BYTES} 字节：{url}"
                    )));
                }
            }
            match self.write_response(response, target) {
                Ok(()) => return Ok(()),
                Err(CompositeError::Cancelled) => return Err(CompositeError::Cancelled),
                Err(CompositeError::Network { message })
                    if message.starts_with("读取下载内容失败") =>
                {
                    let _ = std::fs::remove_file(target);
                    if attempt + 1 < max_attempts {
                        self.sleep(retry_delay(attempt))?;
                        continue;
                    }
                    return Err(CompositeError::Network { message });
                }
                Err(error) => {
                    let _ = std::fs::remove_file(target);
                    return Err(error);
                }
            }
        }
        Err(CompositeError::network(format!("下载 {url} 失败")))
    }

    fn write_response(&self, mut response: Response, target: &Path) -> Result<(), CompositeError> {
        let mut file = std::fs::File::create(target)
            .map_err(|e| CompositeError::io(format!("创建临时文件失败：{e}")))?;
        let mut buffer = [0u8; 64 * 1024];
        let mut written: u64 = 0;
        loop {
            if self.cancel.is_cancelled() {
                return Err(CompositeError::Cancelled);
            }
            let read = response
                .read(&mut buffer)
                .map_err(|e| CompositeError::network(format!("读取下载内容失败：{e}")))?;
            if read == 0 {
                break;
            }
            written += read as u64;
            if written > MAX_DOWNLOAD_BYTES {
                return Err(CompositeError::network(format!(
                    "文件超过大小上限 {MAX_DOWNLOAD_BYTES} 字节"
                )));
            }
            file.write_all(&buffer[..read])
                .map_err(|e| CompositeError::io(format!("写入临时文件失败：{e}")))?;
        }
        file.flush()
            .map_err(|e| CompositeError::io(format!("刷新临时文件失败：{e}")))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::test_support::{TestResponse, TestServer};
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn test_options(max_retries: u32) -> HttpOptions {
        HttpOptions {
            allow_loopback: true,
            min_interval: Duration::ZERO,
            max_retries,
        }
    }

    fn test_client(host: &str, options: HttpOptions) -> HttpClient {
        let hosts = AllowedHosts::new(&[host.to_string()], true).unwrap();
        HttpClient::new(hosts, options, CancellationToken::new()).unwrap()
    }

    #[test]
    fn fetches_text_from_allowed_loopback_host() {
        let server = TestServer::start(|_method, path, _seq| {
            if path == "/doc" {
                TestResponse::text(200, "hello 世界")
            } else {
                TestResponse::text(404, "missing")
            }
        });
        let client = test_client(&server.host, test_options(0));
        let text = client.fetch_text(&server.url("/doc"), "{}").unwrap();
        assert_eq!(text, "hello 世界");
    }

    #[test]
    fn rejects_non_allowlisted_hosts_before_network() {
        let client = test_client("example.com", test_options(0));
        let error = client
            .fetch_text("https://not-allowed.example/doc", "{}")
            .unwrap_err();
        assert!(matches!(error, CompositeError::HostNotAllowed { .. }));
    }

    #[test]
    fn retries_retryable_status_and_transport_failures() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_server = calls.clone();
        let server = TestServer::start(move |_method, _path, _seq| {
            if calls_server.fetch_add(1, Ordering::SeqCst) == 0 {
                TestResponse::text(503, "busy")
            } else {
                TestResponse::text(200, "ok")
            }
        });
        let client = test_client(&server.host, test_options(1));
        assert_eq!(client.fetch_text(&server.url("/retry"), "{}").unwrap(), "ok");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn rejects_redirect_to_host_outside_allowlist() {
        let server = TestServer::start(|_method, _path, _seq| {
            TestResponse::redirect("http://localhost/secret")
        });
        let client = test_client(&server.host, test_options(0));
        let target = format!("http://{}:{}/redirect", server.host, server.port);
        let error = client.fetch_text(&target, "{}").unwrap_err();
        assert!(matches!(error, CompositeError::HostNotAllowed { .. }));
    }

    #[test]
    fn downloads_file_body_to_target() {
        let server = TestServer::start(|_method, path, _seq| {
            if path == "/file.bin" {
                TestResponse::bytes(200, b"downloaded-bytes")
            } else {
                TestResponse::text(404, "missing")
            }
        });
        let client = test_client(&server.host, test_options(0));
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join(".part");
        client
            .download_file(&server.url("/file.bin"), None, &target)
            .unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"downloaded-bytes");
    }

    #[test]
    fn decompresses_application_gzip_json_responses() {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(b"{\"title\":\"hero\"}").unwrap();
        let compressed = encoder.finish().unwrap();
        let server = TestServer::start(move |_method, path, _seq| {
            if path == "/detail.json.gz" {
                TestResponse {
                    status: 200,
                    headers: vec![(
                        "Content-Type".to_string(),
                        "application/gzip".to_string(),
                    )],
                    body: compressed.clone(),
                }
            } else {
                TestResponse::text(404, "missing")
            }
        });
        let client = test_client(&server.host, test_options(0));
        let text = client
            .fetch_text(&server.url("/detail.json.gz"), "{}")
            .unwrap();
        assert_eq!(text, "{\"title\":\"hero\"}");
    }

    #[test]
    fn blocks_sensitive_request_headers() {
        let client = test_client("example.com", test_options(0));
        let mut headers = BTreeMap::new();
        headers.insert("Cookie".to_string(), "session=secret".to_string());
        let error = client
            .fetch_text(
                "https://example.com/doc",
                &serde_json::json!({ "headers": headers }).to_string(),
            )
            .unwrap_err();
        assert!(matches!(error, CompositeError::HostNotAllowed { .. }));
    }
}
