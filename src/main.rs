#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Deserialize;
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use url::Url;
use wry::WebViewBuilder;

#[derive(Debug)]
enum UserEvent {
    Navigate(String),
    Back,
    Forward,
    Reload,
}

#[derive(Debug, Deserialize)]
struct BrowserMessage {
    command: String,
    value: Option<String>,
}

fn destination(input: &str) -> String {
    let input = input.trim();
    if input.is_empty() {
        return "https://www.google.com".to_string();
    }

    if input.contains(' ') {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("q", input)
            .finish();
        return format!("https://www.google.com/search?{query}");
    }

    if let Ok(parsed) = Url::parse(input) {
        if matches!(parsed.scheme(), "http" | "https") {
            return parsed.to_string();
        }
    }

    let candidate = format!("https://{input}");
    if Url::parse(&candidate).is_ok() {
        candidate
    } else {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("q", input)
            .finish();
        format!("https://www.google.com/search?{query}")
    }
}

fn main() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Yami Browser")
        .with_inner_size(tao::dpi::LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(720.0, 480.0))
        .build(&event_loop)
        .expect("failed to create the Yami Browser window");

    let chrome_script = include_str!("../ui/browser_chrome.js");
    let webview = WebViewBuilder::new()
        .with_url("https://www.google.com")
        .with_initialization_script(chrome_script)
        .with_ipc_handler(move |request| {
            if let Ok(message) = serde_json::from_str::<BrowserMessage>(request.body()) {
                let event = match message.command.as_str() {
                    "navigate" => message.value.map(UserEvent::Navigate),
                    "back" => Some(UserEvent::Back),
                    "forward" => Some(UserEvent::Forward),
                    "reload" => Some(UserEvent::Reload),
                    "home" => Some(UserEvent::Navigate("https://www.google.com".to_string())),
                    _ => None,
                };

                if let Some(event) = event {
                    let _ = proxy.send_event(event);
                }
            }
        })
        .with_new_window_req_handler(|_url, _features| wry::NewWindowResponse::Deny)
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(UserEvent::Navigate(input)) => {
                let url = destination(&input);
                let _ = webview.load_url(&url);
            }
            Event::UserEvent(UserEvent::Back) => {
                let _ = webview.evaluate_script("history.back();");
            }
            Event::UserEvent(UserEvent::Forward) => {
                let _ = webview.evaluate_script("history.forward();");
            }
            Event::UserEvent(UserEvent::Reload) => {
                let _ = webview.evaluate_script("location.reload();");
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
