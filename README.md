# Yami Browser

**A lightweight browser. A quiet space on the internet.**

Yami Browser is an open-source Windows browser built with Rust, Tao, and Wry. It uses the system WebView2 runtime instead of bundling Chromium.

## Features

- Dark, minimal browser UI with an interactive animated star background
- Multi-tab browsing with crash recovery and an optional session-restore setting
- Google, Bing, and DuckDuckGo search
- Bookmarks and browsing history, with Netscape HTML import/export
- Smart Sidebar for bookmarks, history, open tabs, tab groups, and quick notes
- Tab groups, per-site zoom, and per-site camera, microphone, location, and notification permissions
- Clear browsing data for website storage, browsing history, and download history
- Appearance settings for accent color and animated background
- Native WebView2 download manager with progress, pause, resume, cancel, and folder access
- Ad blocking powered by EasyList and EasyPrivacy, with built-in fallback rules and per-site exceptions
- Automatic filter-list refresh every seven days when a connection is available
- Privacy dashboard with blocked-request count and filter-list status
- Reader Mode and Picture-in-Picture
- Per-site Dark Mode Override
- Tab search
- Keyboard shortcuts
- Inactive-tab suspension to reduce background resource use; tabs playing audio are kept active

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl + T | New tab |
| Ctrl + W | Close tab |
| Ctrl + L | Focus address bar |
| Ctrl + J | Downloads |
| Ctrl + Shift + A | Search tabs |
| Ctrl + Shift + R | Toggle Reader Mode |
| Ctrl + Shift + P | Picture-in-Picture |

## Build without installing Rust locally

GitHub Actions builds the Windows executable and installer for this repository.

1. Open the **Actions** tab.
2. Select **Build Windows Installer**.
3. Run the workflow with **Run workflow**, or push a commit to main.
4. Open the completed workflow run and download the **YamiBrowser-Windows-x64** artifact.

When a version tag such as `v0.1.0` is pushed, the workflow also attaches the installer to a GitHub Release.

## Local data and privacy

Browser-owned data such as bookmarks, history, shortcuts, tab groups, notes, settings, site zoom, site permissions, and the recovery session is stored locally in:

`%LOCALAPPDATA%\YamiBrowser\browser-data.json`

The Terms of Use acceptance is stored separately in the same application data folder. Yami Browser does not require a Yami account or send this browser-owned data to a Yami cloud service. Website cookies and other website storage remain managed by WebView2 and can be cleared from Settings.

## Requirements

- Windows 10 or Windows 11, 64-bit
- Microsoft Edge WebView2 Runtime
- A recent WebView2 Runtime for cross-origin iframe filtering

The installer packages the app, not the WebView2 Runtime. Most Windows systems with Microsoft Edge already have the runtime, but it may need to be installed separately on some systems.

## Technology

- Rust
- Tao for the native window and event loop
- Wry for the embedded system WebView
- WebView2 on Windows
- Brave's `adblock-rust` engine for Adblock Plus-compatible filter lists
- JavaScript for the browser interface

## Project status

Yami Browser is still under active development. Build success verifies compilation and packaging; browser behavior still needs hands-on testing on Windows 10 and Windows 11. Filter-list coverage depends on the upstream lists and does not guarantee that every advertisement is blocked.

## License

MIT. See LICENSE.
