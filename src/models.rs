use serde::{Deserialize, Deserializer, Serialize};

fn deserialize_limit<'de, D>(deserializer: D) -> Result<usize, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrInt {
        Int(usize),
        Str(String),
    }

    match StringOrInt::deserialize(deserializer)? {
        StringOrInt::Int(v) => Ok(v.clamp(1, 25)),
        StringOrInt::Str(s) => Ok(s.trim().parse::<usize>().unwrap_or(10).clamp(1, 25)),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimeItem {
    pub mal_id: u64,
    pub title: String,
    #[serde(default)]
    pub title_romaji: Option<String>,
    #[serde(default)]
    pub title_english: Option<String>,
    #[serde(default)]
    pub title_native: Option<String>,
    #[serde(default)]
    pub synonyms: Vec<String>,
    pub url: String,
    #[serde(default)]
    pub score: Option<f64>,
    #[serde(default)]
    pub year: Option<i32>,
    #[serde(default, rename = "type")]
    pub anime_type: Option<String>,
    #[serde(default)]
    pub episodes: Option<u32>,
    #[serde(default)]
    pub popularity: Option<u32>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: String,
    #[serde(deserialize_with = "deserialize_limit")]
    pub limit: usize,
    pub auto_copy: bool,
    pub output_format: String,
    pub include_score: bool,
    pub include_genres: bool,
    pub include_type: bool,
    pub include_year: bool,
    pub include_episodes: bool,
    pub include_image_tag: bool,
    pub preserve_original_title: bool,
    pub batch_list_style: String,
    pub custom_template: String,
    pub inline_brackets: bool,
    pub window_geometry: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            limit: 12,
            auto_copy: true,
            output_format: "BBCode".to_string(),
            include_score: false,
            include_genres: false,
            include_type: false,
            include_year: false,
            include_episodes: false,
            include_image_tag: false,
            preserve_original_title: true,
            batch_list_style: "plain".to_string(),
            custom_template: "[b][URL='{url}']{title}[/URL][/b] — {score}".to_string(),
            inline_brackets: true,
            window_geometry: "1260x780".to_string(),
        }
    }
}

impl AppSettings {
    pub fn normalize(&mut self) {
        if !matches!(self.theme.as_str(), "dark" | "light") {
            self.theme = "dark".to_string();
        }
        self.limit = self.limit.clamp(1, 25);
        if !matches!(
            self.output_format.as_str(),
            "BBCode" | "Markdown" | "Plain" | "Custom"
        ) {
            self.output_format = "BBCode".to_string();
        }
        if !matches!(self.batch_list_style.as_str(), "plain" | "dash" | "numbered") {
            self.batch_list_style = "plain".to_string();
        }
        if self.custom_template.trim().is_empty() {
            self.custom_template = Self::default().custom_template;
        }
    }

    pub fn parse_window_size(&self) -> (f64, f64) {
        // Supports "1124x541+1972+160" or "1260x780"
        let size_part = self.window_geometry.split('+').next().unwrap_or("1260x780");
        let mut parts = size_part.split('x');
        let w = parts
            .next()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(1260.0)
            .clamp(960.0, 2400.0);
        let h = parts
            .next()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(780.0)
            .clamp(620.0, 1500.0);
        (w, h)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub results: Vec<AnimeItem>,
    pub provider: String,
    pub from_cache: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchCandidate {
    pub anime: AnimeItem,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchProof {
    pub id: usize,
    pub line_index: usize,
    pub line_number: usize,
    pub mode: String, // "line" | "inline"
    pub prefix: String,
    pub original_query: String,
    pub raw_token: String,
    pub matched: bool,
    pub selected_index: usize,
    pub skipped: bool,
    pub confidence: f64,
    pub from_cache: bool,
    pub candidates: Vec<MatchCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionResult {
    pub original_text: String,
    pub output_text: String,
    pub proofs: Vec<MatchProof>,
    pub total_candidates: usize,
    pub matched_count: usize,
    pub cache_hits: usize,
    pub cancelled: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub anime: AnimeItem,
    pub timestamp: u64,
    pub source: String, // "search" | "converter"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    pub query_entries: usize,
    pub history_entries: usize,
    pub cache_file_bytes: u64,
}
