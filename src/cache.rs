use crate::models::{AnimeItem, AppSettings, CacheStats, HistoryEntry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const CACHE_TTL_SECS: u64 = 14 * 24 * 3600; // 14 gün
const MAX_HISTORY_ENTRIES: usize = 80;
const MAX_CACHE_ENTRIES: usize = 500;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedQuery {
    pub provider: String,
    pub timestamp: u64,
    pub results: Vec<AnimeItem>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CacheFile {
    queries: HashMap<String, CachedQuery>,
    history: Vec<HistoryEntry>,
}

pub struct AppStorage {
    pub settings_path: PathBuf,
    pub cache_path: PathBuf,
    cache: CacheFile,
}

impl AppStorage {
    pub fn new() -> Self {
        let base_dir = Self::resolve_data_dir();
        let settings_path = base_dir.join("anime_app_settings.json");
        let cache_path = base_dir.join("anime_cache.json");
        let cache = Self::load_cache_file(&cache_path);
        Self {
            settings_path,
            cache_path,
            cache,
        }
    }

    fn resolve_data_dir() -> PathBuf {
        // Prefer directory alongside the executable if writable, else current_dir
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                if parent.join("anime_app_settings.json").exists() {
                    return parent.to_path_buf();
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            if cwd.join("anime_app_settings.json").exists() {
                return cwd;
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                return parent.to_path_buf();
            }
        }
        PathBuf::from(".")
    }

    pub fn load_settings(&self) -> AppSettings {
        if let Ok(raw) = fs::read_to_string(&self.settings_path) {
            if let Ok(mut settings) = serde_json::from_str::<AppSettings>(&raw) {
                settings.normalize();
                return settings;
            }
        }
        AppSettings::default()
    }

    pub fn save_settings(&self, settings: &AppSettings) {
        if let Ok(json) = serde_json::to_string_pretty(settings) {
            let _ = fs::write(&self.settings_path, json);
        }
    }

    fn load_cache_file(path: &PathBuf) -> CacheFile {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(mut parsed) = serde_json::from_str::<CacheFile>(&raw) {
                let cutoff = now_unix().saturating_sub(CACHE_TTL_SECS);
                parsed.queries.retain(|_, v| v.timestamp >= cutoff);
                return parsed;
            }
        }
        CacheFile::default()
    }

    fn persist_cache(&self) {
        if let Ok(json) = serde_json::to_string(&self.cache) {
            let _ = fs::write(&self.cache_path, json);
        }
    }

    fn cache_key(query: &str, limit: usize) -> String {
        format!("{}::{}", query.trim().to_lowercase(), limit)
    }

    pub fn get_cached_query(&self, query: &str, limit: usize) -> Option<CachedQuery> {
        let now = now_unix();
        // Exact limit match first
        let exact_key = Self::cache_key(query, limit);
        if let Some(entry) = self.cache.queries.get(&exact_key) {
            if now.saturating_sub(entry.timestamp) < CACHE_TTL_SECS {
                return Some(entry.clone());
            }
        }
        // Reuse a cached query with >= requested limit if available
        let q_prefix = format!("{}::", query.trim().to_lowercase());
        for (k, entry) in &self.cache.queries {
            if k.starts_with(&q_prefix) && now.saturating_sub(entry.timestamp) < CACHE_TTL_SECS {
                if let Some(cached_lim) = k.strip_prefix(&q_prefix).and_then(|s| s.parse::<usize>().ok()) {
                    if cached_lim >= limit && !entry.results.is_empty() {
                        let mut sliced = entry.clone();
                        sliced.results.truncate(limit);
                        return Some(sliced);
                    }
                }
            }
        }
        None
    }

    pub fn put_cached_query(&mut self, query: &str, limit: usize, provider: &str, results: Vec<AnimeItem>) {
        if results.is_empty() {
            return;
        }
        let key = Self::cache_key(query, limit);
        self.cache.queries.insert(
            key,
            CachedQuery {
                provider: provider.to_string(),
                timestamp: now_unix(),
                results,
            },
        );
        if self.cache.queries.len() > MAX_CACHE_ENTRIES {
            // Evict oldest 10%
            let mut entries: Vec<(String, u64)> = self
                .cache
                .queries
                .iter()
                .map(|(k, v)| (k.clone(), v.timestamp))
                .collect();
            entries.sort_by_key(|(_, ts)| *ts);
            for (k, _) in entries.into_iter().take(50) {
                self.cache.queries.remove(&k);
            }
        }
        self.persist_cache();
    }

    pub fn record_history(&mut self, anime: AnimeItem, source: &str) {
        self.cache.history.retain(|h| h.anime.mal_id != anime.mal_id);
        self.cache.history.insert(
            0,
            HistoryEntry {
                anime,
                timestamp: now_unix(),
                source: source.to_string(),
            },
        );
        if self.cache.history.len() > MAX_HISTORY_ENTRIES {
            self.cache.history.truncate(MAX_HISTORY_ENTRIES);
        }
        self.persist_cache();
    }

    pub fn get_history(&self) -> Vec<HistoryEntry> {
        self.cache.history.clone()
    }

    pub fn remove_history_item(&mut self, mal_id: u64) {
        self.cache.history.retain(|h| h.anime.mal_id != mal_id);
        self.persist_cache();
    }

    pub fn clear_history(&mut self) {
        self.cache.history.clear();
        self.persist_cache();
    }

    pub fn clear_query_cache(&mut self) {
        self.cache.queries.clear();
        self.persist_cache();
    }

    pub fn stats(&self) -> CacheStats {
        let bytes = fs::metadata(&self.cache_path).map(|m| m.len()).unwrap_or(0);
        CacheStats {
            query_entries: self.cache.queries.len(),
            history_entries: self.cache.history.len(),
            cache_file_bytes: bytes,
        }
    }
}
