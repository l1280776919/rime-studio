//! Shared HTTP client with dynamic system proxy support.
//!
//! Provides a shared `ureq::Agent` configured with the current system proxy,
//! automatically refreshing when system proxy settings change and bypassing
//! loopback/local addresses.

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use super::proxy::{get_system_proxy, should_bypass_proxy};

/// Default User-Agent header using current package version
const DEFAULT_USER_AGENT: &str = concat!("RimeStudio/", env!("CARGO_PKG_VERSION"));

type CachedAgent = (Option<String>, ureq::Agent);

/// Cached default HTTP agent paired with the proxy URL it was built for
static HTTP_AGENT_CACHE: OnceLock<Mutex<Option<CachedAgent>>> = OnceLock::new();

fn build_agent(proxy_url: Option<&str>, timeout: Duration) -> ureq::Agent {
    let builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(timeout);

    if let Some(proxy_url) = proxy_url {
        match ureq::Proxy::new(proxy_url) {
            Ok(proxy) => builder.proxy(proxy).build(),
            Err(e) => {
                log::warn!(
                    "Failed to create proxy from '{}': {}, using direct connection",
                    proxy_url,
                    e
                );
                builder.build()
            }
        }
    } else {
        builder.build()
    }
}

/// Get the shared HTTP agent, automatically refreshing if the system proxy changed.
pub(crate) fn http_agent() -> ureq::Agent {
    let proxy_url = get_system_proxy();
    let cache = HTTP_AGENT_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cached_proxy, agent)) = guard.as_ref() {
        if *cached_proxy == proxy_url {
            return agent.clone();
        }
    }

    match proxy_url.as_deref() {
        Some(url) => log::info!("HTTP agent configured with system proxy: {}", url),
        None => log::info!("No system proxy detected, using direct connection"),
    }

    let agent = build_agent(proxy_url.as_deref(), Duration::from_secs(30));
    *guard = Some((proxy_url, agent.clone()));
    agent
}

pub(crate) fn http_agent_with_read_timeout(timeout: Duration) -> ureq::Agent {
    let proxy_url = get_system_proxy();
    build_agent(proxy_url.as_deref(), timeout)
}

/// Build an HTTP agent for a specific target URL:
/// local/loopback addresses connect directly, remote addresses follow the system proxy.
pub(crate) fn http_agent_for_url(url: &str, timeout: Duration) -> ureq::Agent {
    if should_bypass_proxy(url) {
        build_agent(None, timeout)
    } else {
        http_agent_with_read_timeout(timeout)
    }
}

/// Convenience wrapper for GET requests with default headers.
///
/// Returns a `ureq::Request` that can be further configured and called.
fn is_github_url(url: &str) -> bool {
    url.contains("://api.github.com/")
        || url.contains("://github.com/")
        || url.contains("://raw.githubusercontent.com/")
}

pub(crate) fn http_get(url: &str) -> ureq::Request {
    let agent = if should_bypass_proxy(url) {
        build_agent(None, Duration::from_secs(30))
    } else {
        http_agent()
    };
    let request = agent.get(url).set("User-Agent", DEFAULT_USER_AGENT);
    if is_github_url(url) {
        request.set("Accept", "application/vnd.github+json")
    } else {
        request.set("Accept", "*/*")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_agent_returns_valid_agent() {
        let agent = http_agent();
        // Agent should be created successfully
        assert!(!format!("{:?}", agent).is_empty());
    }

    #[test]
    fn http_get_sets_default_headers() {
        let request = http_get("https://example.com/test");
        // Verify the request was created (we can't easily inspect headers)
        // but we can verify it doesn't panic
        let _ = request;
    }
}
