#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adblock;
mod app_data;
mod filter_engine;

use app_data::{load as load_app_data, save as save_app_data, AppData};

use serde::{Deserialize, Serialize};
use tao::{
    dpi::{LogicalPosition, LogicalSize, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Window, WindowBuilder},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
};
use url::Url;
use filter_engine::{FilterEngine, FilterStatus};
use webview2_com::{
    take_pwstr, BytesReceivedChangedEventHandler, ClearBrowsingDataCompletedHandler,
    SetPermissionStateCompletedHandler, DownloadStartingEventHandler, StateChangedEventHandler,
    TrySuspendCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_3, ICoreWebView2_4, ICoreWebView2_8, ICoreWebView2_13,
        ICoreWebView2Profile2, ICoreWebView2Profile4, ICoreWebView2Controller2,
        COREWEBVIEW2_PERMISSION_KIND_CAMERA, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION, COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
        COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY,
        COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
        COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE,
        COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
        COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY,
        COREWEBVIEW2_COLOR, COREWEBVIEW2_DOWNLOAD_STATE,
        COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED,
        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED,
        COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS,
    },
};
use windows::{core::{BOOL, HSTRING, Interface, PWSTR}, Win32::{Foundation::HWND, UI::WindowsAndMessaging::{SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE}}};
use wry::{Rect, WebView, WebViewBuilder, WebViewExtWindows};

const CHROME_HEIGHT: u32 = 104;

#[derive(Debug, Deserialize)]
struct BrowserMessage {
    command: String,
    id: Option<u64>,
    value: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct DownloadSnapshot {
    id: u64,
    name: String,
    url: String,
    path: String,
    received: u64,
    total: u64,
    status: String,
}

#[derive(Debug)]
enum UserEvent {
    Command(BrowserMessage),
    AdBlocked,
    DownloadUpdated(DownloadSnapshot),
    FilterListsDownloaded(Result<(String, String), String>),
    BrowsingDataCleared(Result<(), String>),
    SitePermissionUpdated { kind: String, host: String, state: String, result: Result<(), String> },
}

struct Tab {
    id: u64,
    title: String,
    url: String,
    address_text: String,
    webview: Option<WebView>,
    suspended: bool,
}

#[derive(Serialize)]
struct TabSnapshot {
    id: u64,
    title: String,
    url: String,
}


fn adblock_setting_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("YamiBrowser").join("adblock.txt"))
}

const LEGAL_VERSION: &str = "1.0";

fn legal_acceptance_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("YamiBrowser").join("legal-acceptance.txt"))
}

fn load_legal_acceptance() -> bool {
    legal_acceptance_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|value| value.trim() == LEGAL_VERSION)
        .unwrap_or(false)
}

fn save_legal_acceptance() -> bool {
    let Some(path) = legal_acceptance_path() else {
        return false;
    };
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    std::fs::write(path, LEGAL_VERSION).is_ok()
}

fn load_adblock_setting() -> bool {
    adblock_setting_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|value| value.trim() != "false")
        .unwrap_or(true)
}

fn save_adblock_setting(enabled: bool) {
    let Some(path) = adblock_setting_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, if enabled { "true" } else { "false" });
}

fn search_url(query: &str, search_engine: &str) -> String {
    let encoded = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("q", query)
        .finish();
    match search_engine {
        "bing" => format!("https://www.bing.com/search?{encoded}"),
        "duckduckgo" => format!("https://duckduckgo.com/?{encoded}"),
        _ => format!("https://www.google.com/search?{encoded}"),
    }
}

fn destination(input: &str, search_engine: &str) -> String {
    let input = input.trim();
    if input.is_empty() {
        return match search_engine {
            "bing" => "https://www.bing.com".to_string(),
            "duckduckgo" => "https://duckduckgo.com".to_string(),
            _ => "https://www.google.com".to_string(),
        };
    }

    // Explicit HTTP(S) URLs are opened directly.
    if let Ok(parsed) = Url::parse(input) {
        if matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some() {
            return parsed.to_string();
        }
    }

    // Plain words are searches; domain-like input, localhost, and IPs are URLs.
    let host_candidate = input.split('/').next().unwrap_or(input);
    let looks_like_host = host_candidate.eq_ignore_ascii_case("localhost")
        || host_candidate.parse::<std::net::IpAddr>().is_ok()
        || host_candidate.contains('.');
    if looks_like_host && !input.chars().any(char::is_whitespace) {
        let candidate = format!("https://{input}");
        if let Ok(parsed) = Url::parse(&candidate) {
            if parsed.host_str().is_some() {
                return parsed.to_string();
            }
        }
    }

    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("q", input)
        .finish();
    match search_engine { "bing" => format!("https://www.bing.com/search?{query}"), "duckduckgo" => format!("https://duckduckgo.com/?{query}"), _ => format!("https://www.google.com/search?{query}") }
}
fn page_title(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .unwrap_or_else(|| "New Tab".to_string())
}

fn bounds(size: PhysicalSize<u32>, scale_factor: f64, top: bool) -> Rect {
    let logical = size.to_logical::<u32>(scale_factor);
    let y = if top { 0 } else { CHROME_HEIGHT };
    let height = if top {
        logical.height
    } else {
        logical.height.saturating_sub(CHROME_HEIGHT)
    };

    Rect {
        position: LogicalPosition::new(0, y).into(),
        size: LogicalSize::new(logical.width, height.max(1)).into(),
    }
}

fn build_page(window: &Window, size: PhysicalSize<u32>, url: &str) -> wry::Result<WebView> {
    let _ = url;
    WebViewBuilder::new()
        .with_bounds(bounds(size, window.scale_factor(), false))
        .with_new_window_req_handler(|_url, _features| wry::NewWindowResponse::Deny)
        .build_as_child(window)
}

fn sync_ui(
    chrome: &WebView,
    tabs: &[Tab],
    active_id: u64,
    adblock_enabled: bool,
    blocked_count: u64,
    session_restored: bool,
    search_engine: &str,
    dark_mode_override: bool,
    downloads: &[DownloadSnapshot],
    filter_status: &FilterStatus,
    filter_engine: &FilterEngine,
) {
    let snapshots: Vec<TabSnapshot> = tabs
        .iter()
        .map(|tab| TabSnapshot {
            id: tab.id,
            title: tab.title.clone(),
            url: tab.url.clone(),
        })
        .collect();

    if let Ok(json) = serde_json::to_string(&snapshots) {
        let search_engine_json = serde_json::to_string(search_engine).unwrap();
        let downloads_json = serde_json::to_string(downloads).unwrap();
        let filter_status_json = serde_json::to_string(filter_status).unwrap();
        let active_url = tabs.iter().find(|tab| tab.id == active_id).map(|tab| tab.url.as_str()).unwrap_or("");
        let site_whitelisted = filter_engine.is_whitelisted(active_url);
        let script = format!(
            "window.yamiSetState({{tabs:{json},activeId:{active_id},adBlockEnabled:{adblock_enabled},blockedCount:{blocked_count},sessionRestored:{session_restored},searchEngine:{search_engine_json},darkModeOverride:{dark_mode_override},downloads:{downloads_json},filterStatus:{filter_status_json},siteWhitelisted:{site_whitelisted}}});"
        );
        let _ = chrome.evaluate_script(&script);
    }
}


fn download_status(state: COREWEBVIEW2_DOWNLOAD_STATE) -> String {
    if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
        "Completed".to_string()
    } else if state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
        "Interrupted".to_string()
    } else {
        "In progress".to_string()
    }
}

#[cfg(windows)]
fn install_download_handler(
    webview: &WebView,
    proxy: tao::event_loop::EventLoopProxy<UserEvent>,
    operations: Rc<RefCell<HashMap<u64, webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation>>>,
    next_download_id: Arc<AtomicU64>,
) -> Result<(), String> {
    let core = webview.webview();
    let core4 = core.cast::<ICoreWebView2_4>()
        .map_err(|error| format!("WebView2 downloads are unavailable: {error}"))?;

    let handler = DownloadStartingEventHandler::create(Box::new(move |_sender, args| {
        let Some(args) = args else { return Ok(()); };
        let operation = unsafe { args.DownloadOperation()? };
        let id = next_download_id.fetch_add(1, Ordering::Relaxed);

        let mut uri = PWSTR::null();
        unsafe { operation.Uri(&mut uri)?; }
        let url = take_pwstr(uri);
        let mut file_path = PWSTR::null();
        unsafe { operation.ResultFilePath(&mut file_path)?; }
        let path = take_pwstr(file_path);
        let name = std::path::Path::new(&path)
            .file_name().map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Download".to_string());

        operations.borrow_mut().insert(id, operation.clone());
        let mut received = 0i64;
        let mut total = 0i64;
        unsafe {
            operation.BytesReceived(&mut received)?;
            operation.TotalBytesToReceive(&mut total)?;
        }
        let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
        unsafe { operation.State(&mut state)?; }
        let initial = DownloadSnapshot {
            id, name, url, path, received: received.max(0) as u64, total: total.max(0) as u64, status: download_status(state),
        };
        let _ = proxy.send_event(UserEvent::DownloadUpdated(initial.clone()));

        let bytes_proxy = proxy.clone();
        let bytes_operation = operation.clone();
        let bytes_initial = initial.clone();
        let bytes_handler = BytesReceivedChangedEventHandler::create(Box::new(move |_sender, _args| {
            let mut received = 0i64;
            let mut total = 0i64;
            let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
            unsafe {
                bytes_operation.BytesReceived(&mut received)?;
                bytes_operation.TotalBytesToReceive(&mut total)?;
                bytes_operation.State(&mut state)?;
            }
            let mut update = bytes_initial.clone();
            update.received = received.max(0) as u64;
            update.total = total.max(0) as u64;
            update.status = download_status(state);
            let _ = bytes_proxy.send_event(UserEvent::DownloadUpdated(update));
            Ok(())
        }));
        let mut bytes_token = 0;
        unsafe { operation.add_BytesReceivedChanged(&bytes_handler, &mut bytes_token)?; }

        let state_proxy = proxy.clone();
        let state_operation = operation.clone();
        let state_initial = initial.clone();
        let state_handler = StateChangedEventHandler::create(Box::new(move |_sender, _args| {
            let mut received = 0i64;
            let mut total = 0i64;
            let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
            unsafe {
                state_operation.BytesReceived(&mut received)?;
                state_operation.TotalBytesToReceive(&mut total)?;
                state_operation.State(&mut state)?;
            }
            let mut update = state_initial.clone();
            update.received = received.max(0) as u64;
            update.total = total.max(0) as u64;
            update.status = download_status(state);
            let _ = state_proxy.send_event(UserEvent::DownloadUpdated(update));
            Ok(())
        }));
        let mut state_token = 0;
        unsafe { operation.add_StateChanged(&state_handler, &mut state_token)?; }

        unsafe { args.SetHandled(true)?; }
        Ok(())
    }));

    let mut token = 0;
    unsafe { core4.add_DownloadStarting(&handler, &mut token) }
        .map_err(|error| format!("Failed to register download manager: {error}"))?;
    Ok(())
}

fn site_zoom_level(app_data: &AppData, url: &str) -> u16 {
    Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .and_then(|host| app_data.site_zoom.get(&host).copied())
        .unwrap_or(100)
}

fn apply_site_zoom(webview: &WebView, url: &str, app_data: &AppData) {
    let factor = f64::from(site_zoom_level(app_data, url)) / 100.0;
    let _ = unsafe { webview.controller().SetZoomFactor(factor) };
}

fn raise_webview(webview: &WebView) {
    unsafe {
        let _ = SetWindowPos(webview.hwnd(), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
    }
}

fn set_active_visibility(tabs: &mut [Tab], active_id: u64, menu_open: bool, chrome: &WebView) {
    for tab in tabs.iter_mut() {
        if let Some(webview) = &tab.webview {
            let is_active = tab.id == active_id;
            let _ = webview.set_visible(is_active);

            if is_active && tab.suspended {
                if let Ok(core3) = webview.webview().cast::<ICoreWebView2_3>() {
                    let _ = unsafe { core3.Resume() };
                }
                tab.suspended = false;
            } else if !is_active && !tab.suspended {
                let core = webview.webview();
                if let Ok(core8) = core.cast::<ICoreWebView2_8>() {
                    let mut is_playing_audio = BOOL(0);
                    if unsafe { core8.IsDocumentPlayingAudio(&mut is_playing_audio) }.is_ok()
                        && is_playing_audio.as_bool()
                    {
                        continue;
                    }
                }
                if let Ok(core3) = core.cast::<ICoreWebView2_3>() {
                    let handler = TrySuspendCompletedHandler::create(Box::new(|_error, _result| Ok(())));
                    if unsafe { core3.TrySuspend(&handler) }.is_ok() {
                        tab.suspended = true;
                    }
                }
            }
        }
    }
    if menu_open {
        raise_webview(chrome);
    } else if let Some(active) = tabs.iter().find(|tab| tab.id == active_id) {
        if let Some(webview) = &active.webview { raise_webview(webview); } else { raise_webview(chrome); }
    }
}

fn main() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let adblock_enabled = Arc::new(AtomicBool::new(load_adblock_setting()));
    let blocked_count = Arc::new(AtomicU64::new(0));
    let filter_engine = Arc::new(FilterEngine::new());
    let mut filter_status = filter_engine.status();
    if filter_engine.needs_update() {
        filter_status.updating = true;
        let update_proxy = proxy.clone();
        std::thread::spawn(move || {
            let result = FilterEngine::download_lists();
            let _ = update_proxy.send_event(UserEvent::FilterListsDownloaded(result));
        });
    }

    let window = WindowBuilder::new()
        .with_title("Yami Browser")
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(720.0, 480.0))
        .build(&event_loop)
        .expect("failed to create the Yami Browser window");

    let initial_size = window.inner_size();
    let chrome_proxy = proxy.clone();
    let legal_already_accepted = load_legal_acceptance();
    let mut app_data = load_app_data();
    let app_data_json = serde_json::to_string(&app_data).unwrap_or_else(|_| "{}".to_string());
    let legal_init_script = format!(
        "window.__YAMI_LEGAL_ACCEPTED = {}; window.__YAMI_APP_DATA = {};",
        if legal_already_accepted { "true" } else { "false" },
        app_data_json
    );
    let chrome = WebViewBuilder::new()
        .with_bounds(bounds(initial_size, window.scale_factor(), true))
        .with_initialization_script(&legal_init_script)
        .with_html(include_str!("../ui/app.html"))
        .with_ipc_handler(move |request| {
            if let Ok(message) = serde_json::from_str::<BrowserMessage>(request.body()) {
                let _ = chrome_proxy.send_event(UserEvent::Command(message));
            }
        })
        .build_as_child(&window)?;
    if let Ok(controller2) = chrome.controller().cast::<ICoreWebView2Controller2>() {
        let _ = unsafe { controller2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 0, R: 0, G: 0, B: 0 }) };
    }

    let mut tabs = vec![Tab {
        id: 1,
        title: "New Tab".to_string(),
        url: String::new(),
        address_text: String::new(),
        webview: None,
        suspended: false,
    }];
    let mut active_id = 1;
    let mut next_id = 2;
    let mut menu_open = false;
    let mut session_restored = false;
    let mut search_engine = app_data.settings.search_engine.clone();
    let download_operations: Rc<RefCell<HashMap<u64, webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation>>> = Rc::new(RefCell::new(HashMap::new()));
    let download_counter = Arc::new(AtomicU64::new(1));
    let mut downloads: Vec<DownloadSnapshot> = Vec::new();
    if let Err(error) = install_download_handler(
        &chrome, proxy.clone(), download_operations.clone(), download_counter.clone(),
    ) {
        eprintln!("Chrome UI download handler setup failed: {error}");
    }
    let mut dark_mode_override = false;
    sync_ui(
        &chrome, &tabs, active_id,
        adblock_enabled.load(Ordering::Relaxed),
        blocked_count.load(Ordering::Relaxed),
        session_restored, &search_engine, dark_mode_override, &downloads, &filter_status, &filter_engine,
    );

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(UserEvent::Command(message)) => {
                let target_id = message.id.unwrap_or(active_id);

                match message.command.as_str() {
                    "new-tab" => {
                        let id = next_id;
                        next_id += 1;
                        tabs.push(Tab {
                            id,
                            title: "New Tab".to_string(),
                            url: String::new(),
                            address_text: String::new(),
                            webview: None,
                            suspended: false,
                        });
                        active_id = id;
                    }
                    "switch-tab" => {
                        if tabs.iter().any(|tab| tab.id == target_id) {
                            active_id = target_id;
                        }
                    }
                    "close-tab" => {
                        if tabs.len() > 1 {
                            if let Some(index) = tabs.iter().position(|tab| tab.id == target_id) {
                                tabs.remove(index);
                                if active_id == target_id {
                                    active_id = tabs[index.min(tabs.len() - 1)].id;
                                }
                            }
                        } else if let Some(tab) = tabs.first_mut() {
                            tab.title = "New Tab".to_string();
                            tab.url.clear();
                            tab.address_text.clear();
                            tab.webview = None;
                            tab.suspended = false;
                            active_id = tab.id;
                        }
                    }
                    "navigate" => {
                        if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == target_id) {
                            let entered = message.value.as_deref().unwrap_or_default().trim().to_string();
                            let url = destination(&entered, &search_engine);
                            tab.title = page_title(&url);
                            tab.url = url.clone();
                            tab.address_text = entered;

                            if let Some(webview) = &tab.webview {
                                apply_site_zoom(webview, &url, &app_data);
                                let _ = webview.load_url(&url);
                            } else if let Ok(webview) = build_page(&window, window.inner_size(), &url) {
                                #[cfg(windows)]
                                {
                                    let blocked_proxy = proxy.clone();
                                    if let Err(error) = adblock::install(
                                        &webview,
                                        adblock_enabled.clone(),
                                        filter_engine.clone(),
                                        move || {
                                            let _ = blocked_proxy.send_event(UserEvent::AdBlocked);
                                        },
                                    ) {
                                        eprintln!("Ad blocker setup failed: {error}");
                                    }
                                }
                                // Install request filters and download events before navigation.
                                #[cfg(windows)]
                                if let Err(error) = install_download_handler(
                                    &webview, proxy.clone(), download_operations.clone(), download_counter.clone(),
                                ) { eprintln!("Download manager setup failed: {error}"); }
                                apply_site_zoom(&webview, &url, &app_data);
                                let _ = webview.load_url(&url);
                                tab.webview = Some(webview);
                            }
                            active_id = target_id;
                        }
                    }
                    "back" | "forward" | "reload" => {
                        if let Some(Some(webview)) = tabs
                            .iter()
                            .find(|tab| tab.id == target_id)
                            .map(|tab| tab.webview.as_ref())
                        {
                            let script = match message.command.as_str() {
                                "back" => "history.back();",
                                "forward" => "history.forward();",
                                _ => "location.reload();",
                            };
                            let _ = webview.evaluate_script(script);
                        }
                    }
                    "home" => {
                        if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == target_id) {
                            tab.title = "New Tab".to_string();
                            tab.url.clear();
                            tab.webview = None;
                            active_id = target_id;
                        }
                    }
                    "download-pause" | "download-resume" | "download-cancel" => {
                        if let Some(id) = message.value.as_deref().and_then(|value| value.parse::<u64>().ok()) {
                            if let Some(operation) = download_operations.borrow().get(&id) {
                                match message.command.as_str() {
                                    "download-pause" => { let _ = unsafe { operation.Pause() }; }
                                    "download-resume" => { let _ = unsafe { operation.Resume() }; }
                                    _ => { let _ = unsafe { operation.Cancel() }; }
                                }
                            }
                        }
                    }
                    "download-open-folder" => {
                        if let Some(id) = message.value.as_deref().and_then(|value| value.parse::<u64>().ok()) {
                            if let Some(item) = downloads.iter().find(|item| item.id == id) {
                                if let Some(parent) = std::path::Path::new(&item.path).parent() {
                                    let _ = std::process::Command::new("explorer").arg(parent).spawn();
                                }
                            }
                        }
                    }
                    "toggle-whitelist" => {
                        if let Some(tab) = tabs.iter().find(|tab| tab.id == target_id) {
                            if let Err(error) = filter_engine.toggle_whitelist(&tab.url) {
                                eprintln!("Could not update site exception: {error}");
                            }
                        }
                    }
                    "update-filters" => {
                        if !filter_status.updating {
                            filter_status.updating = true;
                            let update_proxy = proxy.clone();
                            std::thread::spawn(move || {
                                let result = FilterEngine::download_lists();
                                let _ = update_proxy.send_event(UserEvent::FilterListsDownloaded(result));
                            });
                        }
                    }
                    "accept-legal" => {
                        let saved = save_legal_acceptance();
                        let result = if saved { "true" } else { "false" };
                        let script = format!("window.yamiLegalAcceptedByHost && window.yamiLegalAcceptedByHost({result});");
                        let _ = chrome.evaluate_script(&script);
                    }
                    "save-app-data" => {
                        if let Some(value) = message.value.as_deref().filter(|value| value.len() <= 2 * 1024 * 1024) {
                            if let Ok(mut incoming) = serde_json::from_str::<AppData>(value) {
                                incoming.normalize();
                                if save_app_data(&incoming).is_ok() {
                                    app_data = incoming;
                                    let _ = chrome.evaluate_script("window.yamiAppDataSaved && window.yamiAppDataSaved(true);");
                                } else {
                                    let _ = chrome.evaluate_script("window.yamiAppDataSaved && window.yamiAppDataSaved(false);");
                                }
                            }
                        }
                    }
                    "set-site-permission" => {
                        if let Some(value) = message.value.as_deref() {
                            if let Ok(request) = serde_json::from_str::<serde_json::Value>(value) {
                                let kind_name = request.get("kind").and_then(|item| item.as_str()).unwrap_or_default().to_string();
                                let state_name = request.get("state").and_then(|item| item.as_str()).unwrap_or_default().to_string();
                                let kind = match kind_name.as_str() {
                                    "camera" => Some(COREWEBVIEW2_PERMISSION_KIND_CAMERA),
                                    "microphone" => Some(COREWEBVIEW2_PERMISSION_KIND_MICROPHONE),
                                    "geolocation" => Some(COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION),
                                    "notifications" => Some(COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS),
                                    _ => None,
                                };
                                let permission_state = match state_name.as_str() {
                                    "allow" => Some(COREWEBVIEW2_PERMISSION_STATE_ALLOW),
                                    "deny" => Some(COREWEBVIEW2_PERMISSION_STATE_DENY),
                                    "default" => Some(COREWEBVIEW2_PERMISSION_STATE_DEFAULT),
                                    _ => None,
                                };
                                let origin = tabs.iter().find(|tab| tab.id == target_id)
                                    .and_then(|tab| Url::parse(&tab.url).ok())
                                    .map(|url| url.origin().ascii_serialization())
                                    .filter(|origin| origin != "null");
                                if let (Some(kind), Some(permission_state), Some(origin)) = (kind, permission_state, origin) {
                                    if let Some(host) = Url::parse(&origin).ok().and_then(|url| url.host_str().map(str::to_string)) {
                                    let permission_proxy = proxy.clone();
                                    let callback_kind = kind_name.clone();
                                    let callback_host = host.clone();
                                    let callback_state = state_name.clone();
                                    let handler = SetPermissionStateCompletedHandler::create(Box::new(move |error| {
                                        let result = if error.is_ok() {
                                            Ok(())
                                        } else {
                                            Err(format!("WebView2 permission update failed: {error:?}"))
                                        };
                                        let _ = permission_proxy.send_event(UserEvent::SitePermissionUpdated {
                                            kind: callback_kind,
                                            host: callback_host,
                                            state: callback_state,
                                            result,
                                        });
                                        Ok(())
                                    }));
                                    let origin_wide = HSTRING::from(origin.as_str());
                                    
                                    let started = chrome.webview()
                                        .cast::<ICoreWebView2_13>()
                                        .and_then(|core| unsafe { core.Profile() })
                                        .and_then(|profile| profile.cast::<ICoreWebView2Profile4>())
                                        .and_then(|profile| unsafe {
                                            profile.SetPermissionState(kind, &origin_wide, permission_state, &handler)
                                        });
                                    if let Err(error) = started {
                                        eprintln!("Could not set site permission: {error}");
                                        let kind_json = serde_json::to_string(&kind_name).unwrap_or_else(|_| "\"unknown\"".to_string());
                                        let host_json = serde_json::to_string(&host).unwrap_or_else(|_| "\"unknown\"".to_string());
                                        let state_json = serde_json::to_string(&state_name).unwrap_or_else(|_| "\"default\"".to_string());
                                        let script = format!("window.yamiSitePermissionUpdated && window.yamiSitePermissionUpdated({kind_json}, {host_json}, {state_json}, false);");
                                        let _ = chrome.evaluate_script(&script);
                                    }
                                    }
                                }
                            }
                        }
                    }
                    "clear-browsing-data" => {
                        let clear_proxy = proxy.clone();
                        let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |error| {
                            let result = if error.is_ok() {
                                Ok(())
                            } else {
                                Err(format!("WebView2 clear browsing data failed: {error:?}"))
                            };
                            let _ = clear_proxy.send_event(UserEvent::BrowsingDataCleared(result));
                            Ok(())
                        }));
                        let kinds = COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE
                            | COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY
                            | COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY;
                        let started = chrome.webview()
                            .cast::<ICoreWebView2_13>()
                            .and_then(|core| unsafe { core.Profile() })
                            .and_then(|profile| profile.cast::<ICoreWebView2Profile2>())
                            .and_then(|profile| unsafe { profile.ClearBrowsingData(kinds, &handler) });
                        if let Err(error) = started {
                            eprintln!("Could not start clear browsing data: {error}");
                            let _ = chrome.evaluate_script("window.yamiBrowsingDataCleared && window.yamiBrowsingDataCleared(false);");
                        }
                    }
                    "toggle-adblock" => {
                        let enabled = !adblock_enabled.load(Ordering::Relaxed);
                        adblock_enabled.store(enabled, Ordering::Relaxed);
                        save_adblock_setting(enabled);
                    }
                    "set-search-engine" => {
                        if let Some(value) = message.value.as_deref() {
                            if ["google", "bing", "duckduckgo"].contains(&value) {
                                search_engine = value.to_string();
                                app_data.settings.search_engine = search_engine.clone();
                                let _ = save_app_data(&app_data);
                            }
                        }
                    }
                    "set-zoom" => {
                        if let Some(zoom) = message.value.as_deref().and_then(|value| value.parse::<u16>().ok()) {
                            let zoom = zoom.clamp(50, 200);
                            if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == target_id) {
                                if let Some(host) = Url::parse(&tab.url).ok().and_then(|parsed| parsed.host_str().map(str::to_string)) {
                                    let previous = app_data.site_zoom.get(&host).copied().unwrap_or(100);
                                    if zoom == 100 {
                                        app_data.site_zoom.remove(&host);
                                    } else {
                                        app_data.site_zoom.insert(host, zoom);
                                    }
                                    if previous != zoom {
                                        let _ = save_app_data(&app_data);
                                    }
                                    if let Some(webview) = &tab.webview {
                                        let _ = unsafe { webview.controller().SetZoomFactor(f64::from(zoom) / 100.0) };
                                    }
                                }
                            }
                        }
                    }
                    "toggle-dark-mode" => {
                        dark_mode_override = !dark_mode_override;
                        if let Some(Some(webview)) = tabs.iter().find(|tab| tab.id == target_id).map(|tab| tab.webview.as_ref()) {
                            let script = if dark_mode_override {
                                "(()=>{let s=document.getElementById('yami-dark-mode');if(!s){s=document.createElement('style');s.id='yami-dark-mode';document.documentElement.appendChild(s)}s.textContent='html{color-scheme:dark!important}body{background:#111!important;color:#eee!important}body *{border-color:#444!important}';})();"
                            } else {
                                "document.getElementById('yami-dark-mode')?.remove();"
                            };
                            let _ = webview.evaluate_script(script);
                        }
                    }
                    "reader-mode" => {
                        if let Some(Some(webview)) = tabs.iter().find(|tab| tab.id == target_id).map(|tab| tab.webview.as_ref()) {
                            let script = r#"(()=>{const old=document.getElementById('yami-reader-overlay');if(old){old.remove();return}const source=document.querySelector('article')||document.querySelector('main')||document.body;const clone=source.cloneNode(true);clone.querySelectorAll('script,style,nav,header,footer,aside,form,button,iframe,video,canvas,[aria-hidden=true]').forEach(n=>n.remove());const overlay=document.createElement('div');overlay.id='yami-reader-overlay';overlay.style.cssText='position:fixed;inset:0;z-index:2147483647;overflow:auto;background:#101010;color:#eee;padding:48px max(24px,calc((100vw - 760px)/2));font:18px/1.8 Georgia,serif';const close=document.createElement('button');close.textContent='Close reader';close.style.cssText='position:sticky;top:0;float:right;padding:8px 14px;background:#292929;color:white;border:1px solid #555;border-radius:8px';close.onclick=()=>overlay.remove();const content=document.createElement('div');content.append(clone);overlay.append(close,content);document.body.append(overlay)})();"#;
                            let _ = webview.evaluate_script(script);
                        }
                    }
                    "picture-in-picture" => {
                        if let Some(Some(webview)) = tabs.iter().find(|tab| tab.id == target_id).map(|tab| tab.webview.as_ref()) {
                            let _ = webview.evaluate_script("(()=>{const v=[...document.querySelectorAll('video')].filter(x=>x.readyState>=2)[0];if(v&&document.pictureInPictureEnabled){v.requestPictureInPicture().catch(()=>{});}})();");
                        }
                    }
                    "restore-session" => {
                        if !session_restored {
                            let urls: Vec<String> = message.value.as_deref()
                                .and_then(|value| serde_json::from_str(value).ok())
                                .unwrap_or_default();
                            let urls: Vec<String> = urls.into_iter()
                                .filter(|url| Url::parse(url).ok().is_some_and(|parsed| matches!(parsed.scheme(), "http" | "https")))
                                .take(20).collect();
                            if !urls.is_empty() {
                                tabs.clear();
                                for url in urls {
                                    let id = next_id;
                                    next_id += 1;
                                    let mut tab = Tab {
                                        id, title: page_title(&url), url: url.clone(),
                                        address_text: String::new(), webview: None, suspended: false,
                                    };
                                    if let Ok(webview) = build_page(&window, window.inner_size(), &url) {
                                        let blocked_proxy = proxy.clone();
                                        if let Err(error) = adblock::install(
                                            &webview, adblock_enabled.clone(),
                                            filter_engine.clone(),
                                            move || { let _ = blocked_proxy.send_event(UserEvent::AdBlocked); },
                                        ) { eprintln!("Ad blocker setup failed: {error}"); }
                                        if let Err(error) = install_download_handler(
                                            &webview, proxy.clone(), download_operations.clone(), download_counter.clone(),
                                        ) { eprintln!("Download manager setup failed: {error}"); }
                                        apply_site_zoom(&webview, &url, &app_data);
                                        let _ = webview.load_url(&url);
                                        tab.webview = Some(webview);
                                    }
                                    tabs.push(tab);
                                }
                                if let Some(first) = tabs.first() { active_id = first.id; }
                            }
                            session_restored = true;
                        }
                    }
                    "open-menu" => menu_open = true,
                    "close-menu" => menu_open = false,
                    _ => {}
                }

                set_active_visibility(&mut tabs, active_id, menu_open, &chrome);
                sync_ui(
                    &chrome, &tabs, active_id,
                    adblock_enabled.load(Ordering::Relaxed),
                    blocked_count.load(Ordering::Relaxed),
                    session_restored, &search_engine, dark_mode_override, &downloads, &filter_status, &filter_engine,
                );
            }
            Event::UserEvent(UserEvent::AdBlocked) => {
                blocked_count.fetch_add(1, Ordering::Relaxed);
                sync_ui(
                    &chrome, &tabs, active_id,
                    adblock_enabled.load(Ordering::Relaxed),
                    blocked_count.load(Ordering::Relaxed),
                    session_restored, &search_engine, dark_mode_override, &downloads, &filter_status, &filter_engine,
                );
            }
            Event::UserEvent(UserEvent::DownloadUpdated(update)) => {
                if let Some(existing) = downloads.iter_mut().find(|item| item.id == update.id) {
                    *existing = update;
                } else {
                    downloads.insert(0, update);
                }
                downloads.truncate(100);
                sync_ui(
                    &chrome, &tabs, active_id,
                    adblock_enabled.load(Ordering::Relaxed),
                    blocked_count.load(Ordering::Relaxed),
                    session_restored, &search_engine, dark_mode_override, &downloads, &filter_status, &filter_engine,
                );
            }
            Event::UserEvent(UserEvent::SitePermissionUpdated { kind, host, state, result }) => {
                let success = result.is_ok();
                if success {
                    if state == "default" {
                        let remove_host = if let Some(permissions) = app_data.site_permissions.get_mut(&host) {
                            permissions.remove(&kind);
                            permissions.is_empty()
                        } else { false };
                        if remove_host { app_data.site_permissions.remove(&host); }
                    } else {
                        app_data.site_permissions.entry(host.clone()).or_default().insert(kind.clone(), state.clone());
                    }
                    let _ = save_app_data(&app_data);
                } else if let Err(error) = result {
                    eprintln!("{error}");
                }
                let kind_json = serde_json::to_string(&kind).unwrap_or_else(|_| "\"unknown\"".to_string());
                let host_json = serde_json::to_string(&host).unwrap_or_else(|_| "\"unknown\"".to_string());
                let state_json = serde_json::to_string(&state).unwrap_or_else(|_| "\"default\"".to_string());
                let script = format!("window.yamiSitePermissionUpdated && window.yamiSitePermissionUpdated({kind_json}, {host_json}, {state_json}, {success});");
                let _ = chrome.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::BrowsingDataCleared(result)) => {
                let success = result.is_ok();
                if success {
                    app_data.history.clear();
                    app_data.site_permissions.clear();
                    let _ = save_app_data(&app_data);
                    downloads.retain(|item| item.status == "In progress" || item.status == "Paused");
                } else if let Err(error) = result {
                    eprintln!("{error}");
                }
                let script = format!(
                    "window.yamiBrowsingDataCleared && window.yamiBrowsingDataCleared({success});"
                );
                let _ = chrome.evaluate_script(&script);
                sync_ui(
                    &chrome, &tabs, active_id,
                    adblock_enabled.load(Ordering::Relaxed),
                    blocked_count.load(Ordering::Relaxed),
                    session_restored, &search_engine, dark_mode_override, &downloads, &filter_status, &filter_engine,
                );
            }
            Event::UserEvent(UserEvent::FilterListsDownloaded(result)) => {
                filter_status = match result {
                    Ok((easylist, easyprivacy)) => match filter_engine.apply_lists(easylist, easyprivacy) {
                        Ok(status) => status,
                        Err(error) => {
                            let mut status = filter_engine.status();
                            status.updating = false;
                            status.error = Some(error);
                            status
                        }
                    },
                    Err(error) => {
                        let mut status = filter_engine.status();
                        status.updating = false;
                        status.error = Some(error);
                        status
                    }
                };
                sync_ui(
                    &chrome, &tabs, active_id,
                    adblock_enabled.load(Ordering::Relaxed),
                    blocked_count.load(Ordering::Relaxed),
                    session_restored, &search_engine, dark_mode_override, &downloads, &filter_status, &filter_engine,
                );
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(size),
                ..
            } => {
                let _ = chrome.set_bounds(bounds(size, window.scale_factor(), true));
                for tab in &tabs {
                    if let Some(webview) = &tab.webview {
                        let _ = webview.set_bounds(bounds(size, window.scale_factor(), false));
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
