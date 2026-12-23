use crate::models::AnimeItem;
use reqwest::Client;
use serde_json::{json, Value};
use std::time::Duration;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 AnimeLinkGenerator/2.0";

#[derive(Clone)]
pub struct AnimeApiClient {
    client: Client,
}

impl AnimeApiClient {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(9))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .expect("Failed to create HTTP client");
        Self { client }
    }

    /// Search with resilient fallback: AniList -> Tenrai -> Jikan.
    /// AniList is primary because it returns full Romaji, English, Native, and Synonym titles
    /// alongside official MAL IDs, eliminating sequel/OVA hijack issues.
    pub async fn search(
        &self,
        query: &str,
        limit: usize,
        prefer_anilist: bool,
    ) -> Result<(Vec<AnimeItem>, String), String> {
        let order: [&str; 3] = if prefer_anilist {
            ["AniList", "Tenrai", "Jikan"]
        } else {
            ["Tenrai", "AniList", "Jikan"]
        };

        let mut errors: Vec<String> = Vec::new();
        for provider in order {
            let res = match provider {
                "AniList" => self.fetch_anilist(query, limit).await,
                "Tenrai" => self.fetch_tenrai(query, limit).await,
                _ => self.fetch_jikan(query, limit).await,
            };

            match res {
                Ok(items) => return Ok((items, provider.to_string())),
                Err(e) => errors.push(format!("{}: {}", provider, e)),
            }
        }

        Err(format!(
            "Tüm API kaynaklarına erişilemedi ({})",
            errors.last().cloned().unwrap_or_else(|| "Bilinmeyen ağ hatası".to_string())
        ))
    }

    pub async fn fetch_image_bytes(&self, url: &str) -> Result<(Vec<u8>, String), String> {
        let resp = self
            .client
            .get(url)
            .header("Accept", "image/*,*/*;q=0.8")
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("image/jpeg")
            .to_string();
        let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        Ok((bytes.to_vec(), content_type))
    }

    async fn fetch_anilist(&self, query: &str, limit: usize) -> Result<Vec<AnimeItem>, String> {
        let gql = r#"
        query ($search: String, $perPage: Int) {
          Page(perPage: $perPage) {
            media(search: $search, type: ANIME, sort: SEARCH_MATCH) {
              id
              idMal
              title {
                romaji
                english
                native
              }
              synonyms
              coverImage {
                extraLarge
                large
                medium
              }
              averageScore
              seasonYear
              startDate {
                year
              }
              format
              episodes
              popularity
              genres
              siteUrl
            }
          }
        }
        "#;

        let resp = self
            .client
            .post("https://graphql.anilist.co")
            .header("Accept", "application/json")
            .json(&json!({
                "query": gql,
                "variables": { "search": query, "perPage": limit }
            }))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }

        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        let media = body
            .pointer("/data/Page/media")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut results = Vec::with_capacity(media.len());
        for item in media {
            let romaji = item
                .pointer("/title/romaji")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let english = item
                .pointer("/title/english")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let native = item
                .pointer("/title/native")
                .and_then(|v| v.as_str())
                .map(str::to_string);

            // Prefer romaji when it's clean MAL standard, fallback to english/native
            let title = romaji
                .clone()
                .or_else(|| english.clone())
                .or_else(|| native.clone())
                .unwrap_or_else(|| "?".to_string());

            let id_mal = item.get("idMal").and_then(|v| v.as_u64());
            let al_id = item.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let url = if let Some(mal) = id_mal {
                format!("https://myanimelist.net/anime/{}", mal)
            } else {
                item.get("siteUrl")
                    .and_then(|v| v.as_str())
                    .unwrap_or("#")
                    .to_string()
            };

            let score = item
                .get("averageScore")
                .and_then(|v| v.as_f64())
                .map(|s| (s / 10.0 * 100.0).round() / 100.0);

            let year = item
                .get("seasonYear")
                .and_then(|v| v.as_i64())
                .or_else(|| item.pointer("/startDate/year").and_then(|v| v.as_i64()))
                .map(|y| y as i32);

            let anime_type = item
                .get("format")
                .and_then(|v| v.as_str())
                .map(normalize_format_label);

            let episodes = item
                .get("episodes")
                .and_then(|v| v.as_u64())
                .map(|e| e as u32);

            let popularity = item
                .get("popularity")
                .and_then(|v| v.as_u64())
                .map(|p| p as u32);

            let genres = item
                .get("genres")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|g| g.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();

            let synonyms = item
                .get("synonyms")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| s.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();

            let image_url = item
                .pointer("/coverImage/extraLarge")
                .or_else(|| item.pointer("/coverImage/large"))
                .or_else(|| item.pointer("/coverImage/medium"))
                .and_then(|v| v.as_str())
                .map(str::to_string);

            results.push(AnimeItem {
                mal_id: id_mal.unwrap_or(al_id),
                title,
                title_romaji: romaji,
                title_english: english,
                title_native: native,
                synonyms,
                url,
                score,
                year,
                anime_type,
                episodes,
                popularity,
                genres,
                image_url,
                provider: "AniList".to_string(),
            });
        }

        Ok(results)
    }

    async fn fetch_tenrai(&self, query: &str, limit: usize) -> Result<Vec<AnimeItem>, String> {
        let resp = self
            .client
            .get("https://api.tenrai.org/v1/anime")
            .header("Accept", "application/json")
            .query(&[
                ("q", query),
                ("limit", &limit.to_string()),
                ("sfw", "true"),
            ])
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }

        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        Ok(parse_mal_like_items(&body, "Tenrai"))
    }

    async fn fetch_jikan(&self, query: &str, limit: usize) -> Result<Vec<AnimeItem>, String> {
        let resp = self
            .client
            .get("https://api.jikan.moe/v4/anime")
            .header("Accept", "application/json")
            .query(&[
                ("q", query),
                ("limit", &limit.to_string()),
                ("sfw", "true"),
            ])
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }

        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        Ok(parse_mal_like_items(&body, "Jikan"))
    }
}

fn normalize_format_label(raw: &str) -> String {
    match raw {
        "TV" => "TV".to_string(),
        "TV_SHORT" => "TV Short".to_string(),
        "MOVIE" => "Movie".to_string(),
        "SPECIAL" => "Special".to_string(),
        "OVA" => "OVA".to_string(),
        "ONA" => "ONA".to_string(),
        "MUSIC" => "Music".to_string(),
        other => other.to_string(),
    }
}

fn parse_mal_like_items(body: &Value, provider: &str) -> Vec<AnimeItem> {
    let data = body
        .get("data")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::with_capacity(data.len());
    for item in data {
        let mal_id = item.get("mal_id").and_then(|v| v.as_u64()).unwrap_or(0);
        let title = item
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("?")
            .to_string();
        let title_english = item
            .get("title_english")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let title_native = item
            .get("title_japanese")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let synonyms = item
            .get("title_synonyms")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();

        let url = item
            .get("url")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| format!("https://myanimelist.net/anime/{}", mal_id));

        let score = item.get("score").and_then(|v| v.as_f64());
        let year = item
            .get("year")
            .and_then(|v| v.as_i64())
            .or_else(|| item.pointer("/aired/prop/from/year").and_then(|v| v.as_i64()))
            .map(|y| y as i32);

        let anime_type = item
            .get("type")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let episodes = item
            .get("episodes")
            .and_then(|v| v.as_u64())
            .map(|e| e as u32);
        let popularity = item
            .get("members")
            .and_then(|v| v.as_u64())
            .map(|m| m as u32);

        let genres = item
            .get("genres")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|g| {
                        g.get("name")
                            .and_then(|n| n.as_str())
                            .or_else(|| g.as_str())
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();

        let image_url = item
            .pointer("/images/jpg/large_image_url")
            .or_else(|| item.pointer("/images/jpg/image_url"))
            .or_else(|| item.pointer("/images/jpg/small_image_url"))
            .and_then(|v| v.as_str())
            .map(str::to_string);

        out.push(AnimeItem {
            mal_id,
            title: title.clone(),
            title_romaji: Some(title),
            title_english,
            title_native,
            synonyms,
            url,
            score,
            year,
            anime_type,
            episodes,
            popularity,
            genres,
            image_url,
            provider: provider.to_string(),
        });
    }
    out
}

#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::parser::{is_confident_match, rank_candidates};

    #[tokio::test]
    #[ignore = "live network check"]
    async fn live_api_matches_tricky_titles_accurately() {
        let client = AnimeApiClient::new();
        let cases = [
            ("Steins;Gate", 9253u64),
            ("Code Geass: Hangyaku no Lelouch", 1575u64),
            ("Cyberpunk: Edgerunners", 42310u64),
            ("Shigatsu wa Kimi no Uso", 23273u64),
            ("Hunter x Hunter (2011)", 11061u64),
            ("Fullmetal Alchemist: Brotherhood", 5114u64),
        ];

        for (query, expected_mal_id) in cases {
            let (items, provider) = client
                .search(query, 5, true)
                .await
                .unwrap_or_else(|e| panic!("API failed for {query}: {e}"));
            let ranked = rank_candidates(query, &items);
            assert!(
                is_confident_match(&ranked),
                "Expected confident match for {query}, got {ranked:?}"
            );
            let top = &ranked[0];
            println!(
                "[{provider}] {query:35} -> {} (MAL #{}, conf={:.2})",
                top.anime.title, top.anime.mal_id, top.confidence
            );
            assert_eq!(
                top.anime.mal_id, expected_mal_id,
                "Wrong MAL ID for {query}: got {} ({})",
                top.anime.mal_id, top.anime.title
            );
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }
}
