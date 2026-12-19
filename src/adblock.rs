use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use url::Url;
use webview2_com::{
    take_pwstr,
    WebResourceRequestedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_22,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
    },
};
use windows::{
    core::{HSTRING, Interface},
    Win32::System::Com::IStream,
};
use wry::{WebView, WebViewExtWindows};

const BLOCKED_HOSTS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "adnxs.com",
    "adform.net",
    "taboola.com",
    "outbrain.com",
    "criteo.com",
    "scorecardresearch.com",
    "quantserve.com",
    "pubmatic.com",
    "openx.net",
    "rubiconproject.com",
    "smartadserver.com",
    "casalemedia.com",
    "advertising.com",
    "serving-sys.com",
    "bidswitch.net",
    "sharethrough.com",
    "lijit.com",
];

fn is_blocked_host(host: &str) -> bool {
    BLOCKED_HOSTS.iter().any(|domain| {
        let domain = domain.trim();
        host == domain || host.ends_with(&format!(".{domain}"))
    })
}

/// Installs request-level filtering on a WebView2 instance.
/// Filters are registered only for known ad/tracker domains to avoid inspecting
/// every network request in the browser.
pub fn install(
    webview: &WebView,
    enabled: Arc<AtomicBool>,
    on_blocked: impl Fn() + 'static,
) -> Result<(), String> {
    let core = webview.webview();
    let core22 = core
        .cast::<ICoreWebView2_22>()
        .map_err(|error| format!("WebView2 runtime does not support cross-origin request filtering: {error}"))?;
    let environment = webview.environment();

    for domain in BLOCKED_HOSTS {
        let domain = domain.trim();
        for pattern in [
            format!("*://{domain}/*"),
            format!("*://*.{domain}/*"),
        ] {
            let filter = HSTRING::from(pattern);
            unsafe {
                core22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                    &filter,
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
                )
            }
            .map_err(|error| format!("Failed to add ad-block filter: {error}"))?;
        }
    }

    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_sender, args| {
        let Some(args) = args else {
            return Ok(());
        };

        if !enabled.load(Ordering::Relaxed) {
            return Ok(());
        }

        let request = unsafe { args.Request()? };
        let mut uri = windows::core::PWSTR::null();
        unsafe { request.Uri(&mut uri)? };
        let request_url = take_pwstr(uri);

        let host = Url::parse(&request_url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_ascii_lowercase));

        if host.as_deref().is_some_and(is_blocked_host) {
            let response = unsafe {
                environment.CreateWebResourceResponse(
                    None::<&IStream>,
                    403,
                    &HSTRING::from("Blocked by Yami Browser"),
                    &HSTRING::from("Content-Type: text/plain; charset=utf-8"),
                )?
            };
            unsafe { args.SetResponse(&response)? };
            on_blocked();
        }

        Ok(())
    }));

    let mut token = 0;
    unsafe { core.add_WebResourceRequested(&handler, &mut token) }
        .map_err(|error| format!("Failed to attach ad-block handler: {error}"))?;

    Ok(())
}
