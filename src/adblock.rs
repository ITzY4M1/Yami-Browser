use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use crate::filter_engine::FilterEngine;
use url::Url;
use webview2_com::{
    take_pwstr,
    WebResourceRequestedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_22,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER,
        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
    },
};
use windows::{
    core::{HSTRING, Interface, PWSTR},
    Win32::System::Com::IStream,
};
use wry::{WebView, WebViewExtWindows};

fn request_type(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
        "document"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        "script"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
        "image"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET {
        "stylesheet"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT {
        "font"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA {
        "media"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH {
        "fetch"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST {
        "xmlhttprequest"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET {
        "websocket"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING {
        "ping"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER {
        "other"
    } else {
        "other"
    }
}

pub fn install(
    webview: &WebView,
    enabled: Arc<AtomicBool>,
    engine: Arc<FilterEngine>,
    on_blocked: impl Fn() + 'static,
) -> Result<(), String> {
    let core = webview.webview();
    let core22 = core
        .cast::<ICoreWebView2_22>()
        .map_err(|error| format!("WebView2 runtime does not support request filtering: {error}"))?;
    let environment = webview.environment();

    let filter = HSTRING::from("*");
    unsafe {
        core22.AddWebResourceRequestedFilterWithRequestSourceKinds(
            &filter,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
        )
    }
    .map_err(|error| format!("Failed to add ad-block filter: {error}"))?;

    let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
        let Some(args) = args else {
            return Ok(());
        };
        if !enabled.load(Ordering::Relaxed) {
            return Ok(());
        }
        let Some(sender) = sender else {
            return Ok(());
        };

        let request = unsafe { args.Request()? };
        let mut uri = PWSTR::null();
        unsafe { request.Uri(&mut uri)? };
        let request_url = take_pwstr(uri);

        let mut source = PWSTR::null();
        unsafe { sender.Source(&mut source)? };
        let source_url = take_pwstr(source);

        let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER;
        unsafe { args.ResourceContext(&mut context)? };

        if engine.should_block(&request_url, &source_url, request_type(context)) {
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
