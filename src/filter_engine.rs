use adblock::{
    lists::{FilterSet, ParseOptions},
    request::Request,
    Engine,
};
use serde::Serialize;
use url::Url;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::RwLock,
    time::{SystemTime, UNIX_EPOCH},
};

const EASYLIST_URL: &str = "https://easylist.to/easylist/easylist.txt";
const EASYPRIVACY_URL: &str = "https://easylist.to/easylist/easyprivacy.txt";
const UPDATE_INTERVAL_SECS: u64 = 7 * 24 * 60 * 60;

#[derive(Debug, Clone, Serialize)]
pub struct FilterStatus {
    pub rule_count: usize,
    pub updated_at: Option<u64>,
    pub source: String,
    pub updating: bool,
    pub error: Option<String>,
}

pub struct FilterEngine {
    engine: RwLock<Engine>,
    status: RwLock<FilterStatus>,
    whitelist: RwLock<HashSet<String>>,
}

fn cache_directory() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("YamiBrowser")
        .join("filters")
}

fn list_path(name: &str) -> PathBuf {
    cache_directory().join(name)
}

fn count_rules(list: &str) -> usize {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('!') && !line.starts_with('['))
        .count()
}

fn compile_engine(easylist: &str, easyprivacy: &str) -> Engine {
    let mut filters = FilterSet::new(false);
    filters.add_filter_list(easylist.to_string(), ParseOptions::default());
    if !easyprivacy.trim().is_empty() {
        filters.add_filter_list(easyprivacy.to_string(), ParseOptions::default());
    }
    Engine::new_with_filter_set(filters)
}

impl FilterEngine {
    pub fn new() -> Self {
        let fallback = include_str!("../filters/default.txt").to_string();
        let easylist = std::fs::read_to_string(list_path("easylist.txt"))
            .unwrap_or_else(|_| fallback.clone());
        let easyprivacy = std::fs::read_to_string(list_path("easyprivacy.txt"))
            .unwrap_or_default();
        let has_cached_lists = list_path("easylist.txt").exists();
        let status = FilterStatus {
            rule_count: count_rules(&easylist) + count_rules(&easyprivacy),
            updated_at: std::fs::metadata(list_path("easylist.txt"))
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs()),
            source: if has_cached_lists {
                "EasyList + EasyPrivacy".to_string()
            } else {
                "Built-in fallback rules".to_string()
            },
            updating: false,
            error: None,
        };
        let whitelist = std::fs::read_to_string(cache_directory().join("whitelist.txt"))
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|host| !host.is_empty())
            .map(str::to_string)
            .collect();
        Self {
            engine: RwLock::new(compile_engine(&easylist, &easyprivacy)),
            status: RwLock::new(status),
            whitelist: RwLock::new(whitelist),
        }
    }

    pub fn status(&self) -> FilterStatus {
        self.status.read().expect("filter status lock poisoned").clone()
    }

    pub fn needs_update(&self) -> bool {
        self.status()
            .updated_at
            .is_none_or(|updated| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|now| now.as_secs().saturating_sub(updated) >= UPDATE_INTERVAL_SECS)
                    .unwrap_or(false)
            })
    }

    pub fn is_whitelisted(&self, url: &str) -> bool {
        let Some(host) = Url::parse(url).ok().and_then(|parsed| parsed.host_str().map(str::to_string)) else {
            return false;
        };
        self.whitelist.read().expect("whitelist lock poisoned").contains(&host)
    }

    pub fn toggle_whitelist(&self, url: &str) -> Result<bool, String> {
        let host = Url::parse(url)
            .ok()
            .and_then(|parsed| parsed.host_str().map(str::to_string))
            .ok_or_else(|| "This page does not have a valid website address.".to_string())?;
        let mut whitelist = self.whitelist.write().expect("whitelist lock poisoned");
        let enabled = if whitelist.remove(&host) {
            false
        } else {
            whitelist.insert(host);
            true
        };
        let mut hosts: Vec<_> = whitelist.iter().cloned().collect();
        hosts.sort();
        std::fs::create_dir_all(cache_directory())
            .map_err(|error| format!("Could not save site exceptions: {error}"))?;
        std::fs::write(cache_directory().join("whitelist.txt"), hosts.join("\n"))
            .map_err(|error| format!("Could not save site exceptions: {error}"))?;
        Ok(enabled)
    }

    pub fn should_block(&self, url: &str, source_url: &str, request_type: &str) -> bool {
        if self.is_whitelisted(source_url) {
            return false;
        }
        let Ok(request) = Request::new(url, source_url, request_type, "get") else {
            return false;
        };
        self.engine
            .read()
            .expect("ad filter engine lock poisoned")
            .check_network_request(&request)
            .should_block()
    }

    pub fn update_lists(&self) -> Result<FilterStatus, String> {
        {
            let mut status = self.status.write().expect("filter status lock poisoned");
            status.updating = true;
            status.error = None;
        }

        let result = (|| {
            let easylist = ureq::get(EASYLIST_URL)
                .call()
                .map_err(|error| format!("EasyList download failed: {error}"))?
                .into_string()
                .map_err(|error| format!("EasyList read failed: {error}"))?;
            let easyprivacy = ureq::get(EASYPRIVACY_URL)
                .call()
                .map_err(|error| format!("EasyPrivacy download failed: {error}"))?
                .into_string()
                .map_err(|error| format!("EasyPrivacy read failed: {error}"))?;

            if count_rules(&easylist) < 1000 || count_rules(&easyprivacy) < 100 {
                return Err("Downloaded filter lists were incomplete.".to_string());
            }

            std::fs::create_dir_all(cache_directory())
                .map_err(|error| format!("Could not create filter cache: {error}"))?;
            std::fs::write(list_path("easylist.txt"), &easylist)
                .map_err(|error| format!("Could not save EasyList: {error}"))?;
            std::fs::write(list_path("easyprivacy.txt"), &easyprivacy)
                .map_err(|error| format!("Could not save EasyPrivacy: {error}"))?;

            let rule_count = count_rules(&easylist) + count_rules(&easyprivacy);
            let updated_at = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let compiled = compile_engine(&easylist, &easyprivacy);
            *self.engine.write().expect("ad filter engine lock poisoned") = compiled;

            Ok(FilterStatus {
                rule_count,
                updated_at: Some(updated_at),
                source: "EasyList + EasyPrivacy".to_string(),
                updating: false,
                error: None,
            })
        })();

        match result {
            Ok(status) => {
                *self.status.write().expect("filter status lock poisoned") = status.clone();
                Ok(status)
            }
            Err(error) => {
                let mut status = self.status.write().expect("filter status lock poisoned");
                status.updating = false;
                status.error = Some(error.clone());
                Err(error)
            }
        }
    }
}

impl Default for FilterEngine {
    fn default() -> Self {
        Self::new()
    }
}
