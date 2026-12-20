use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Write,
    collections::HashMap,
    path::PathBuf,
};
use url::Url;

const MAX_BOOKMARKS: usize = 500;
const MAX_HISTORY: usize = 500;
const MAX_SHORTCUTS: usize = 24;
const MAX_SESSION_TABS: usize = 20;
const MAX_URL_LENGTH: usize = 2048;
const MAX_TITLE_LENGTH: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppData {
    pub schema_version: u32,
    pub bookmarks: Vec<SavedPage>,
    pub history: Vec<SavedPage>,
    pub shortcuts: Vec<Shortcut>,
    pub session: Vec<String>,
    pub site_zoom: HashMap<String, u16>,
    pub site_permissions: HashMap<String, HashMap<String, String>>,
    pub tab_groups: Vec<TabGroup>,
    pub notes: String,
    pub settings: BrowserSettings,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            schema_version: 1,
            bookmarks: Vec::new(),
            history: Vec::new(),
            shortcuts: vec![
                Shortcut { name: "YouTube".to_string(), url: "https://www.youtube.com".to_string() },
                Shortcut { name: "GitHub".to_string(), url: "https://github.com".to_string() },
                Shortcut { name: "Gmail".to_string(), url: "https://mail.google.com".to_string() },
            ],
            session: Vec::new(),
            site_zoom: HashMap::new(),
            site_permissions: HashMap::new(),
            tab_groups: Vec::new(),
            notes: String::new(),
            settings: BrowserSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPage {
    pub title: String,
    pub url: String,
}

impl Default for SavedPage {
    fn default() -> Self {
        Self { title: String::new(), url: String::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcut {
    pub name: String,
    pub url: String,
}

impl Default for Shortcut {
    fn default() -> Self {
        Self { name: String::new(), url: String::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TabGroup {
    pub name: String,
    pub urls: Vec<String>,
}

impl Default for TabGroup {
    fn default() -> Self {
        Self { name: String::new(), urls: Vec::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserSettings {
    pub search_engine: String,
    pub restore_session: bool,
    pub accent_color: String,
    pub animations_enabled: bool,
}

impl Default for BrowserSettings {
    fn default() -> Self {
        Self {
            search_engine: "google".to_string(),
            restore_session: true,
            accent_color: "purple".to_string(),
            animations_enabled: true,
        }
    }
}

impl AppData {
    pub fn normalize(&mut self) {
        self.schema_version = 1;

        self.bookmarks.retain(|item| is_web_url(&item.url) && item.url.len() <= MAX_URL_LENGTH);
        for item in &mut self.bookmarks {
            item.title = item.title.chars().take(MAX_TITLE_LENGTH).collect();
        }
        self.bookmarks.truncate(MAX_BOOKMARKS);

        self.history.retain(|item| is_web_url(&item.url) && item.url.len() <= MAX_URL_LENGTH);
        for item in &mut self.history {
            item.title = item.title.chars().take(MAX_TITLE_LENGTH).collect();
        }
        self.history.truncate(MAX_HISTORY);

        self.shortcuts.retain(|item| {
            !item.name.trim().is_empty()
                && item.name.chars().count() <= 24
                && item.url.len() <= MAX_URL_LENGTH
                && is_web_url(&item.url)
        });
        self.shortcuts.truncate(MAX_SHORTCUTS);

        self.session.retain(|url| url.len() <= MAX_URL_LENGTH && is_web_url(url));
        self.session.dedup();
        self.session.truncate(MAX_SESSION_TABS);

        self.site_zoom.retain(|host, zoom| {
            !host.trim().is_empty() && host.len() <= 253 && (50..=200).contains(zoom)
        });
        self.site_permissions.retain(|host, permissions| {
            !host.trim().is_empty() && host.len() <= 253 && {
                permissions.retain(|kind, state| {
                    ["camera", "microphone", "geolocation", "notifications"].contains(&kind.as_str())
                        && ["allow", "deny"].contains(&state.as_str())
                });
                !permissions.is_empty()
            }
        });
        self.tab_groups.retain(|group| !group.name.trim().is_empty() && group.name.chars().count() <= 32);
        for group in &mut self.tab_groups {
            group.urls.retain(|url| url.len() <= MAX_URL_LENGTH && is_web_url(url));
            group.urls.dedup();
            group.urls.truncate(MAX_SESSION_TABS);
        }
        self.tab_groups.truncate(20);
        self.notes = self.notes.chars().take(5000).collect();

        if !["google", "bing", "duckduckgo"].contains(&self.settings.search_engine.as_str()) {
            self.settings.search_engine = "google".to_string();
        }
        if !["purple", "blue", "pink", "green"].contains(&self.settings.accent_color.as_str()) {
            self.settings.accent_color = "purple".to_string();
        }
    }
}

pub fn is_web_url(value: &str) -> bool {
    Url::parse(value)
        .ok()
        .is_some_and(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
}

fn data_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("YamiBrowser").join("browser-data.json"))
}

pub fn load() -> AppData {
    let Some(path) = data_path() else {
        return AppData::default();
    };

    let backup = path.with_extension("bak");
    let mut data = fs::read_to_string(&path)
        .ok()
        .and_then(|contents| serde_json::from_str::<AppData>(&contents).ok())
        .or_else(|| {
            fs::read_to_string(&backup)
                .ok()
                .and_then(|contents| serde_json::from_str::<AppData>(&contents).ok())
        })
        .unwrap_or_default();

    data.normalize();
    data
}

pub fn save(data: &AppData) -> Result<(), String> {
    let path = data_path().ok_or_else(|| "Local app-data folder is unavailable".to_string())?;
    let parent = path.parent().ok_or_else(|| "Invalid app-data path".to_string())?;
    fs::create_dir_all(parent).map_err(|error| format!("Could not create app-data folder: {error}"))?;

    let mut safe_data = data.clone();
    safe_data.normalize();
    let encoded = serde_json::to_vec_pretty(&safe_data)
        .map_err(|error| format!("Could not encode browser data: {error}"))?;

    let temporary = path.with_extension("tmp");
    let backup = path.with_extension("bak");
    {
        let mut file = File::create(&temporary)
            .map_err(|error| format!("Could not create temporary data file: {error}"))?;
        file.write_all(&encoded)
            .and_then(|_| file.sync_all())
            .map_err(|error| format!("Could not write browser data: {error}"))?;
    }

    let had_previous = path.exists();
    if had_previous {
        let _ = fs::remove_file(&backup);
        fs::rename(&path, &backup)
            .map_err(|error| format!("Could not preserve previous browser data: {error}"))?;
    }

    if let Err(error) = fs::rename(&temporary, &path) {
        if had_previous {
            let _ = fs::rename(&backup, &path);
        }
        let _ = fs::remove_file(&temporary);
        return Err(format!("Could not replace browser data: {error}"));
    }

    let _ = fs::remove_file(&backup);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_rejects_non_web_urls_and_limits_collections() {
        let mut data = AppData::default();
        data.bookmarks = vec![
            SavedPage { title: "Safe".into(), url: "https://example.com".into() },
            SavedPage { title: "Invalid".into(), url: "file:///secret".into() },
        ];
        data.session = vec![
            "https://example.com".into(),
            "javascript:alert(1)".into(),
            "https://example.com".into(),
        ];
        data.settings.search_engine = "unknown".into();
        data.settings.accent_color = "url(javascript:alert(1))".into();
        data.site_zoom.insert("example.com".into(), 350);
        data.site_zoom.insert("safe.example".into(), 125);
        data.site_permissions.insert("example.com".into(), HashMap::from([
            ("camera".into(), "allow".into()),
            ("unknown".into(), "allow".into()),
            ("microphone".into(), "maybe".into()),
        ]));
        data.tab_groups = vec![TabGroup {
            name: "Work".into(),
            urls: vec!["https://example.com".into(), "file:///private".into()],
        }];

        data.normalize();

        assert_eq!(data.bookmarks.len(), 1);
        assert_eq!(data.session, vec!["https://example.com"]);
        assert_eq!(data.settings.search_engine, "google");
        assert_eq!(data.settings.accent_color, "purple");
        assert_eq!(data.site_zoom.get("safe.example"), Some(&125));
        assert!(!data.site_zoom.contains_key("example.com"));
        assert_eq!(data.site_permissions["example.com"].len(), 1);
        assert_eq!(data.tab_groups[0].urls, vec!["https://example.com"]);
    }
}
