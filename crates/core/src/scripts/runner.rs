use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rquickjs::{
    CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Module, Object, Runtime, Value,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::contract::ImageDownloadPayload;
use crate::downloads::http::{AllowedHosts, HttpClient, HttpOptions};
use crate::error::CompositeError;
use crate::scripts::payload::{validate_payload, RawImageDownloadPayload};

const SCRIPT_TIME_LIMIT: Duration = Duration::from_secs(300);
const SCRIPT_MEMORY_LIMIT: usize = 64 * 1024 * 1024;
const SCRIPT_STACK_LIMIT: usize = 512 * 1024;
const MAX_HOST_REQUESTS: u32 = 500;

const SETUP_JS: &str = r#"
(function () {
  const hostFetch = globalThis.__hostFetch;
  const hostSelect = globalThis.__hostSelect;
  const hostResolveUrl = globalThis.__hostResolveUrl;
  const hostLink = globalThis.__hostLink;
  globalThis.__planCtx = Object.freeze({
    link: hostLink,
    fetchText: async function (url, options) {
      return hostFetch(String(url), JSON.stringify(options ?? {}));
    },
    fetchJson: async function (url, options) {
      return JSON.parse(hostFetch(String(url), JSON.stringify(options ?? {})));
    },
    select: function (html, selector) {
      return JSON.parse(hostSelect(String(html), String(selector)));
    },
    resolveUrl: function (base, relative) {
      return hostResolveUrl(String(base), String(relative));
    }
  });
  delete globalThis.__hostFetch;
  delete globalThis.__hostSelect;
  delete globalThis.__hostResolveUrl;
  delete globalThis.__hostLink;
})();
"#;

struct ScriptHost {
    http: HttpClient,
    deadline: Instant,
    requests: AtomicU32,
}

impl ScriptHost {
    fn fetch(&self, url: &str, options_json: &str) -> Result<String, CompositeError> {
        if Instant::now() >= self.deadline {
            return Err(CompositeError::script_failed("脚本解析超时"));
        }
        let count = self.requests.fetch_add(1, Ordering::SeqCst) + 1;
        if count > MAX_HOST_REQUESTS {
            return Err(CompositeError::script_failed(format!(
                "脚本请求次数超过上限 {MAX_HOST_REQUESTS}"
            )));
        }
        self.http.fetch_text(url, options_json)
    }

    fn select(&self, html: &str, selector_text: &str) -> Result<String, CompositeError> {
        let selector = scraper::Selector::parse(selector_text)
            .map_err(|e| CompositeError::script_failed(format!("CSS 选择器不合法：{e:?}")))?;
        let document = scraper::Html::parse_document(html);
        let items = document
            .select(&selector)
            .map(|element| {
                let attrs: BTreeMap<String, String> = element
                    .value()
                    .attrs()
                    .map(|(name, value)| (name.to_string(), value.to_string()))
                    .collect();
                json!({
                    "text": element.text().collect::<Vec<_>>().join(""),
                    "html": element.html(),
                    "attrs": attrs
                })
            })
            .collect::<Vec<_>>();
        serde_json::to_string(&items)
            .map_err(|e| CompositeError::script_failed(format!("序列化选择结果失败：{e}")))
    }

    fn resolve_url(&self, base: &str, relative: &str) -> Result<String, CompositeError> {
        let base = Url::parse(base)
            .map_err(|e| CompositeError::script_failed(format!("基础 URL 不合法：{e}")))?;
        base.join(relative)
            .map(|url| url.to_string())
            .map_err(|e| CompositeError::script_failed(format!("解析相对 URL 失败：{e}")))
    }
}

fn engine_error(error: impl std::fmt::Display) -> CompositeError {
    CompositeError::script_failed(format!("脚本引擎错误：{error}"))
}

fn caught_error(ctx: &Ctx<'_>, error: CaughtError<'_>) -> CompositeError {
    match error {
        CaughtError::Exception(exception) => {
            let message = exception
                .message()
                .unwrap_or_else(|| "脚本抛出异常".to_string());
            let stack = exception.stack().unwrap_or_default();
            if stack.is_empty() {
                CompositeError::script_failed(message)
            } else {
                CompositeError::script_failed(format!("{message}\n{stack}"))
            }
        }
        CaughtError::Value(value) => {
            CompositeError::script_failed(format!("脚本抛出异常值：{value:?}"))
        }
        CaughtError::Error(error) => {
            if ctx.has_exception() {
                let caught = ctx.catch();
                if let Some(exception) = caught.as_exception() {
                    let message = exception
                        .message()
                        .unwrap_or_else(|| "脚本执行被中断".to_string());
                    return CompositeError::script_failed(message);
                }
            }
            engine_error(error)
        }
    }
}

fn throw_host_error(ctx: &Ctx<'_>, error: CompositeError) -> rquickjs::Error {
    Exception::throw_message(ctx, &error.to_string())
}

/// 只编译脚本，验证语法；不执行任何顶层代码。
pub(crate) fn validate_script_source(source: &str) -> Result<(), CompositeError> {
    let runtime = Runtime::new().map_err(engine_error)?;
    let context = Context::full(&runtime).map_err(engine_error)?;
    context.with(|ctx| {
        Module::declare(ctx.clone(), "download-script.mjs", source.as_bytes().to_vec())
            .catch(&ctx)
            .map_err(|error| caught_error(&ctx, error))?;
        Ok(())
    })
}

/// 在 QuickJS 中执行脚本并校验标准图片下载数据。
pub(crate) fn run_script_payload(
    source: &str,
    link: &str,
    allowed_hosts: &[String],
    token: &CancellationToken,
    options: &HttpOptions,
) -> Result<ImageDownloadPayload, CompositeError> {
    let hosts = AllowedHosts::new(allowed_hosts, options.allow_loopback)?;
    let http = HttpClient::new(hosts, options.clone(), token.clone())?;
    let deadline = Instant::now() + SCRIPT_TIME_LIMIT;
    let host = Arc::new(ScriptHost {
        http,
        deadline,
        requests: AtomicU32::new(0),
    });

    let runtime = Runtime::new().map_err(engine_error)?;
    runtime.set_memory_limit(SCRIPT_MEMORY_LIMIT);
    runtime.set_max_stack_size(SCRIPT_STACK_LIMIT);
    let interrupt_token = token.clone();
    let start = Instant::now();
    runtime.set_interrupt_handler(Some(Box::new(move || {
        interrupt_token.is_cancelled() || start.elapsed() >= SCRIPT_TIME_LIMIT
    })));
    let context = Context::full(&runtime).map_err(engine_error)?;

    let result = context.with(|ctx| -> Result<ImageDownloadPayload, CompositeError> {
        let globals = ctx.globals();
        globals
            .set("__hostLink", link.to_string())
            .map_err(engine_error)?;

        let fetch_host = host.clone();
        let fetch_function = Function::new(
            ctx.clone(),
            move |ctx: Ctx<'_>, url: String, options_json: String| -> rquickjs::Result<String> {
                fetch_host
                    .fetch(&url, &options_json)
                    .map_err(|error| throw_host_error(&ctx, error))
            },
        )
        .map_err(engine_error)?;
        globals
            .set("__hostFetch", fetch_function)
            .map_err(engine_error)?;

        let select_host = host.clone();
        let select_function = Function::new(
            ctx.clone(),
            move |ctx: Ctx<'_>, html: String, selector: String| -> rquickjs::Result<String> {
                select_host
                    .select(&html, &selector)
                    .map_err(|error| throw_host_error(&ctx, error))
            },
        )
        .map_err(engine_error)?;
        globals
            .set("__hostSelect", select_function)
            .map_err(engine_error)?;

        let resolve_host = host.clone();
        let resolve_function = Function::new(
            ctx.clone(),
            move |ctx: Ctx<'_>, base: String, relative: String| -> rquickjs::Result<String> {
                resolve_host
                    .resolve_url(&base, &relative)
                    .map_err(|error| throw_host_error(&ctx, error))
            },
        )
        .map_err(engine_error)?;
        globals
            .set("__hostResolveUrl", resolve_function)
            .map_err(engine_error)?;

        ctx.eval::<(), _>(SETUP_JS)
            .catch(&ctx)
            .map_err(|error| caught_error(&ctx, error))?;

        let module = Module::declare(
            ctx.clone(),
            "download-script.mjs",
            source.as_bytes().to_vec(),
        )
        .catch(&ctx)
        .map_err(|error| caught_error(&ctx, error))?;
        let (module, evaluation) = module
            .eval()
            .catch(&ctx)
            .map_err(|error| caught_error(&ctx, error))?;
        evaluation
            .finish::<()>()
            .catch(&ctx)
            .map_err(|error| caught_error(&ctx, error))?;
        let namespace = module
            .namespace()
            .catch(&ctx)
            .map_err(|error| caught_error(&ctx, error))?;
        let plan_function: Function = namespace.get("default").map_err(|_| {
            CompositeError::script_failed("脚本必须 export default 一个 async function plan(ctx)")
        })?;
        let plan_context: Object = globals
            .get("__planCtx")
            .map_err(|error| engine_error(error))?;
        let value: Value = plan_function
            .call((plan_context,))
            .catch(&ctx)
            .map_err(|error| caught_error(&ctx, error))?;
        let value = if value.is_promise() {
            let promise = value
                .into_promise()
                .ok_or_else(|| CompositeError::script_failed("脚本返回了无效的 Promise"))?;
            promise
                .finish::<Value>()
                .catch(&ctx)
                .map_err(|error| caught_error(&ctx, error))?
        } else {
            value
        };
        let json = ctx
            .json_stringify(value)
            .catch(&ctx)
            .map_err(|error| caught_error(&ctx, error))?
            .ok_or_else(|| CompositeError::script_failed("脚本没有返回结果"))?;
        let json = json.to_string().map_err(engine_error)?;
        let raw: RawImageDownloadPayload = serde_json::from_str(&json).map_err(|error| {
            CompositeError::script_failed(format!("脚本返回结构不符合约定：{error}"))
        })?;
        validate_payload(raw, allowed_hosts, options.allow_loopback)
    });

    if token.is_cancelled() {
        return Err(CompositeError::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(CompositeError::script_failed("脚本解析超时"));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::test_support::{TestResponse, TestServer};

    fn test_options() -> HttpOptions {
        HttpOptions {
            allow_loopback: true,
            min_interval: Duration::ZERO,
            max_retries: 0,
        }
    }

    #[test]
    fn runs_async_plan_with_fetch_select_and_resolve() {
        let server = TestServer::start(|_method, path, _seq| {
            if path == "/list" {
                TestResponse::html(
                    200,
                    r#"<a class="char" href="/img/a.png" data-file="a.png">玛微卡</a>
                       <a class="char" href="/img/b.png" data-file="b.png">胡桃</a>"#,
                )
            } else {
                TestResponse::text(404, "missing")
            }
        });
        let link = server.url("/list");
        let source = r#"
export default async function plan(ctx) {
  const html = await ctx.fetchText(ctx.link);
  const items = ctx.select(html, "a.char");
  return {
    schemaVersion: 1,
    title: "角色列表",
    groups: items.map((item) => ({
      name: item.text.trim(),
      images: [{
        url: ctx.resolveUrl(ctx.link, item.attrs.href),
        fileName: item.attrs["data-file"]
      }]
    }))
  };
}
"#;
        let plan = run_script_payload(
            source,
            &link,
            &[server.host.clone()],
            &CancellationToken::new(),
            &test_options(),
        )
        .unwrap();
        assert_eq!(plan.title.as_deref(), Some("角色列表"));
        assert_eq!(plan.groups.len(), 2);
        assert_eq!(plan.groups[0].name, "玛微卡");
        assert_eq!(plan.groups[1].name, "胡桃");
        assert_eq!(
            plan.groups[0].images[0].url,
            format!("http://{}:{}/img/a.png", server.host, server.port)
        );
        assert_eq!(plan.groups[0].images[0].file_name, "a.png");
    }

    #[test]
    fn rejects_syntax_errors_and_missing_default_export() {
        assert!(matches!(
            validate_script_source("export default function ("),
            Err(CompositeError::ScriptFailed { .. })
        ));
        validate_script_source(
            "export default async function plan(ctx) { return { schemaVersion: 1, groups: [] } }",
        )
            .unwrap();
        let error = run_script_payload(
            "export const value = 1;",
            "https://example.com/list",
            &["example.com".to_string()],
            &CancellationToken::new(),
            &HttpOptions::default(),
        )
        .unwrap_err();
        assert!(matches!(error, CompositeError::ScriptFailed { .. }));
        assert!(error.to_string().contains("export default"));
    }

    #[test]
    fn parses_json_api_results_into_groups() {
        let server = TestServer::start(|_method, path, _seq| {
            if path == "/api" {
                TestResponse::text(200, r#"{"items":["玛微卡","胡桃"]}"#)
            } else {
                TestResponse::text(404, "missing")
            }
        });
        let source = r#"
export default async function plan(ctx) {
  const data = await ctx.fetchJson(ctx.link);
  return {
    schemaVersion: 1,
    groups: data.items.map((name) => ({ name, images: [] }))
  };
}
"#;
        let plan = run_script_payload(
            source,
            &server.url("/api"),
            &[server.host.clone()],
            &CancellationToken::new(),
            &test_options(),
        )
        .unwrap();
        assert_eq!(plan.groups.len(), 2);
        assert_eq!(plan.groups[0].name, "玛微卡");
        assert_eq!(plan.groups[1].name, "胡桃");
    }

    #[test]
    fn blocks_fetch_and_file_urls_outside_allowed_hosts() {
        let fetch_source = r#"
export default async function plan(ctx) {
  await ctx.fetchText("https://not-allowed.example/");
  return { schemaVersion: 1, groups: [] };
}
"#;
        let error = run_script_payload(
            fetch_source,
            "https://example.com/list",
            &["example.com".to_string()],
            &CancellationToken::new(),
            &HttpOptions::default(),
        )
        .unwrap_err();
        assert!(error.to_string().contains("不在允许列表内"), "{error}");

        let plan_source = r#"
export default function plan(ctx) {
  return {
    schemaVersion: 1,
    groups: [{
      name: "玛微卡",
      images: [{ url: "https://not-allowed.example/a.png", fileName: "a.png" }]
    }]
  };
}
"#;
        let error = run_script_payload(
            plan_source,
            "https://example.com/list",
            &["example.com".to_string()],
            &CancellationToken::new(),
            &HttpOptions::default(),
        )
        .unwrap_err();
        assert!(error.to_string().contains("不被允许"), "{error}");
    }
}
