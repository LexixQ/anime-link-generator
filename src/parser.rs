use crate::formatter::format_anime;
use crate::models::{AnimeItem, AppSettings, MatchCandidate, MatchProof};
use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

const MIN_MATCH_CONFIDENCE: f64 = 0.68;

#[derive(Debug, Clone)]
pub struct DetectedTarget {
    pub line_index: usize,
    pub mode: String, // "line" | "inline"
    pub prefix: String,
    pub query: String,
    pub raw_token: String,
}

fn bullet_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^(\s*(?:\d+[\.\)]\s+|[-*•▪▸►–—]\s+))(.+)$").unwrap()
    })
}

fn multi_sentence_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"[.!?]\s+[A-Za-zÇĞİÖŞÜçğıöşü]").unwrap()
    })
}

fn inline_bracket_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[\[([^\[\]\n]{2,85})\]\]").unwrap())
}

fn already_linked_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)(\[url=|https?://|\]\(https?://)").unwrap())
}

fn word_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[A-Za-zÇĞİÖŞÜçğıöşü0-9]+").unwrap())
}

fn prose_words() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| {
        [
            "ama", "bence", "çünkü", "dedim", "yazayım", "önereyim", "gerçekten", "keşke",
            "bayadır", "falan", "filan", "merhaba", "selam", "teşekkürler", "harika",
            "izlemelisin", "toplayayım", "sonrasında", "seveceğin", "içimden", "geldi",
            "beğendim", "puanlamalarını", "görmek", "isteyen", "gibi", "kadar", "şöyle",
            "böyle", "olarak", "özellikle", "klasik", "klasiklerden", "gene", "daha",
            "önceden", "atılanlardan", "araya", "biraz", "oldu", "şeyler", "profilini",
            "rastgele", "vermemiş", "birisini", "güzel", "kelimeyle", "mükemmel", "senin",
            "olsa", "öneri", "kesinlikle", "tavsiye", "ederim", "izle", "bölüm", "sezon",
            "arkadaşlar", "herkese", "selamlar", "listem", "listesi", "animeler", "aşağıda",
            "yukarıda", "bunlar", "şunlar", "ancak", "fakat", "lakin", "eğer", "zaten",
            "ayrıca", "mesela", "örneğin", "bunun", "şunun", "onun", "benim", "sizin",
            "seyirler", "iyi",
        ]
        .into_iter()
        .collect()
    })
}

/// Checks if a full line is a standalone anime title candidate (optionally bulleted/numbered).
pub fn parse_candidate_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if already_linked_regex().is_match(trimmed) {
        return None;
    }

    let leading_ws_len = line.len() - line.trim_start().len();
    let leading_ws = &line[..leading_ws_len];

    let (prefix, content) = if let Some(caps) = bullet_regex().captures(line) {
        (caps[1].to_string(), caps[2].trim().to_string())
    } else {
        (leading_ws.to_string(), trimmed.to_string())
    };

    let char_count = content.chars().count();
    if !(2..=85).contains(&char_count) {
        return None;
    }

    // Reject multi-sentence paragraphs
    if multi_sentence_regex().is_match(&content) {
        return None;
    }

    // Reject lines ending with a colon (section headings like "Tavsiye listem:")
    if content.ends_with(':') && !content.contains(": ") {
        return None;
    }

    // Count Turkish conversational prose words
    let prose = prose_words();
    let mut prose_hits = 0usize;
    let mut total_words = 0usize;
    for m in word_regex().find_iter(&content) {
        total_words += 1;
        let w = turkish_lower(m.as_str());
        if prose.contains(w.as_str()) {
            prose_hits += 1;
        }
    }

    if prose_hits >= 2 {
        return None;
    }
    if total_words <= 3 && prose_hits >= 1 && content.ends_with(['.', '!', '?']) {
        return None;
    }

    Some((prefix, content))
}

/// Extract all line-level and optional inline `[[Anime]]` targets from full text.
pub fn extract_targets(full_text: &str, enable_inline_brackets: bool) -> Vec<DetectedTarget> {
    let mut targets = Vec::new();
    for (idx, line) in full_text.lines().enumerate() {
        if enable_inline_brackets && line.contains("[[") {
            let mut found_inline = false;
            for caps in inline_bracket_regex().captures_iter(line) {
                let raw_token = caps[0].to_string();
                let query = caps[1].trim().to_string();
                if query.chars().count() >= 2 {
                    targets.push(DetectedTarget {
                        line_index: idx,
                        mode: "inline".to_string(),
                        prefix: String::new(),
                        query,
                        raw_token,
                    });
                    found_inline = true;
                }
            }
            if found_inline {
                continue;
            }
        }

        if let Some((prefix, query)) = parse_candidate_line(line) {
            targets.push(DetectedTarget {
                line_index: idx,
                mode: "line".to_string(),
                prefix,
                query: query.clone(),
                raw_token: query,
            });
        }
    }
    targets
}

fn turkish_lower(s: &str) -> String {
    s.replace('İ', "i")
        .replace('I', "ı")
        .to_lowercase()
}

pub fn normalize_title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = true;
    for ch in s.to_lowercase().chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

/// Rank API results against user query with normalized exact matching,
/// format preference (TV/Movie over Special/Picture Drama/Music on ties),
/// and popularity tie-breaking.
pub fn rank_candidates(query: &str, items: &[AnimeItem]) -> Vec<MatchCandidate> {
    let q_raw = query.trim().to_lowercase();
    let q_norm = normalize_title(query);

    let mut scored: Vec<(MatchCandidate, f64)> = items
        .iter()
        .map(|item| {
            let mut title_pool: Vec<&str> = vec![item.title.as_str()];
            if let Some(ref r) = item.title_romaji {
                title_pool.push(r.as_str());
            }
            if let Some(ref e) = item.title_english {
                title_pool.push(e.as_str());
            }
            for syn in &item.synonyms {
                title_pool.push(syn.as_str());
            }

            let mut best_sim = 0.0_f64;
            for t in title_pool {
                let t_raw = t.trim().to_lowercase();
                let t_norm = normalize_title(t);
                if t_raw.is_empty() {
                    continue;
                }
                let sim = if t_raw == q_raw || t_norm == q_norm {
                    1.0
                } else {
                    let s1 = strsim::normalized_levenshtein(&q_norm, &t_norm);
                    let s2 = strsim::jaro_winkler(&q_norm, &t_norm);
                    // Blend levenshtein (strict length) and jaro_winkler (prefix match)
                    // Penalize extra sequel suffixes like "2", "r2", "picture drama" when query doesn't have them
                    let blended = s1 * 0.72 + s2 * 0.28;
                    if t_norm.starts_with(&q_norm) && t_norm.len() > q_norm.len() + 1 {
                        (blended * 0.94).min(0.95)
                    } else {
                        blended
                    }
                };
                if sim > best_sim {
                    best_sim = sim;
                }
            }

            // Format tie-breaker so TV / Movie wins over Special / OVA / Music / Picture Drama
            let format_bonus = match item.anime_type.as_deref().unwrap_or("") {
                "TV" => 0.035,
                "Movie" | "MOVIE" => 0.025,
                "ONA" => 0.015,
                "OVA" => 0.005,
                "Special" | "SPECIAL" => -0.02,
                "Music" | "MUSIC" => -0.04,
                _ => 0.0,
            };

            // Small popularity tie-breaker (max +0.015)
            let pop_bonus = item
                .popularity
                .map(|p| ((p as f64).ln_1p() / 15.0).min(0.015))
                .unwrap_or(0.0);

            let sort_score = best_sim + format_bonus + pop_bonus;
            (
                MatchCandidate {
                    anime: item.clone(),
                    confidence: (best_sim * 100.0).round() / 100.0,
                },
                sort_score,
            )
        })
        .collect();

    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    // Deduplicate by mal_id
    let mut seen = HashSet::new();
    scored
        .into_iter()
        .filter(|(c, _)| seen.insert(c.anime.mal_id))
        .take(5)
        .map(|(c, _)| c)
        .collect()
}

pub fn is_confident_match(candidates: &[MatchCandidate]) -> bool {
    candidates
        .first()
        .map(|c| c.confidence >= MIN_MATCH_CONFIDENCE)
        .unwrap_or(false)
}

/// Rebuild the full converted message text from original text + interactive proofs + settings.
/// Runs in <1ms so toggling format, metadata, alternative candidates, or skip updates instantly!
pub fn render_converted_text(
    original_text: &str,
    proofs: &[MatchProof],
    settings: &AppSettings,
) -> String {
    let mut lines: Vec<String> = original_text.lines().map(str::to_string).collect();
    if original_text.ends_with('\n') {
        lines.push(String::new());
    }

    for proof in proofs {
        if proof.skipped || !proof.matched {
            continue;
        }
        let Some(candidate) = proof.candidates.get(proof.selected_index) else {
            continue;
        };
        let Some(target_line) = lines.get_mut(proof.line_index) else {
            continue;
        };

        let override_title = if settings.preserve_original_title {
            Some(proof.original_query.as_str())
        } else {
            None
        };
        let formatted = format_anime(&candidate.anime, settings, override_title);

        if proof.mode == "inline" {
            *target_line = target_line.replacen(&proof.raw_token, &formatted, 1);
        } else {
            *target_line = format!("{}{}", proof.prefix, formatted);
        }
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_item(id: u64, title: &str, romaji: &str, english: Option<&str>, kind: &str, pop: u32) -> AnimeItem {
        AnimeItem {
            mal_id: id,
            title: title.to_string(),
            title_romaji: Some(romaji.to_string()),
            title_english: english.map(str::to_string),
            title_native: None,
            synonyms: vec![],
            url: format!("https://myanimelist.net/anime/{}", id),
            score: Some(8.7),
            year: Some(2006),
            anime_type: Some(kind.to_string()),
            episodes: Some(25),
            popularity: Some(pop),
            genres: vec!["Action".into()],
            image_url: None,
            provider: "AniList".to_string(),
        }
    }

    #[test]
    fn extracts_user_sample_message_accurately() {
        let sample = "Biraz geç oldu ama gene de bir şeyler yazayım. Üstte daha önceden atılanlardan bence önce izlemelisin dediklerimi bir araya toplayayım dedim. Sonrasında ise seveceğin klasik animelerden önereyim.

Steins;Gate
Overlord
Shigatsu wa Kimi no Uso
Death Note
Akame ga Kill!
Code Geass: Hangyaku no Lelouch
Made in Abyss
Cyberpunk: Edgerunners

Bu arada içimden geldi gerçekten profilini çok beğendim. Puanlamalarını rastgele vermemiş olan birisini görmek ne güzel. Bayadır böyle bir profil görmedim. Tek kelimeyle. Mükemmel. Keşke her öneri isteyen senin gibi olsa.

Cowboy Bebop
Hunter x Hunter (2011)
Shingeki no Kyojin
Fullmetal Alchemist: Brotherhood
Mob Psycho 100";

        let targets = extract_targets(sample, true);
        let queries: Vec<&str> = targets.iter().map(|t| t.query.as_str()).collect();
        assert_eq!(
            queries,
            vec![
                "Steins;Gate",
                "Overlord",
                "Shigatsu wa Kimi no Uso",
                "Death Note",
                "Akame ga Kill!",
                "Code Geass: Hangyaku no Lelouch",
                "Made in Abyss",
                "Cyberpunk: Edgerunners",
                "Cowboy Bebop",
                "Hunter x Hunter (2011)",
                "Shingeki no Kyojin",
                "Fullmetal Alchemist: Brotherhood",
                "Mob Psycho 100",
            ]
        );
    }

    #[test]
    fn extracts_inline_brackets_and_bullets() {
        let text = "Bence kesinlikle [[Steins;Gate]] ve [[Death Note]] izle!\n- Overlord\n1. Mob Psycho 100\nTavsiye listem:";
        let targets = extract_targets(text, true);
        assert_eq!(targets.len(), 4);
        assert_eq!(targets[0].mode, "inline");
        assert_eq!(targets[0].query, "Steins;Gate");
        assert_eq!(targets[1].mode, "inline");
        assert_eq!(targets[1].query, "Death Note");
        assert_eq!(targets[2].prefix, "- ");
        assert_eq!(targets[2].query, "Overlord");
        assert_eq!(targets[3].prefix, "1. ");
        assert_eq!(targets[3].query, "Mob Psycho 100");
    }

    #[test]
    fn ranks_code_geass_s1_above_r2_and_picture_drama() {
        let items = vec![
            mk_item(1953, "Code Geass: Hangyaku no Lelouch Picture Drama", "Code Geass: Hangyaku no Lelouch Picture Drama", None, "Special", 20000),
            mk_item(2904, "Code Geass: Hangyaku no Lelouch R2", "Code Geass: Hangyaku no Lelouch R2", Some("Code Geass: Lelouch of the Rebellion R2"), "TV", 600000),
            mk_item(1575, "Code Geass: Lelouch of the Rebellion", "Code Geass: Hangyaku no Lelouch", Some("Code Geass: Lelouch of the Rebellion"), "TV", 800000),
        ];
        let ranked = rank_candidates("Code Geass: Hangyaku no Lelouch", &items);
        assert_eq!(ranked[0].anime.mal_id, 1575);
        assert_eq!(ranked[0].confidence, 1.0);
    }

    #[test]
    fn renders_inline_and_line_proofs() {
        let original = "Öneri: [[Steins;Gate]] izle!\n- Death Note";
        let proofs = vec![
            MatchProof {
                id: 0,
                line_index: 0,
                line_number: 1,
                mode: "inline".into(),
                prefix: "".into(),
                original_query: "Steins;Gate".into(),
                raw_token: "[[Steins;Gate]]".into(),
                matched: true,
                selected_index: 0,
                skipped: false,
                confidence: 1.0,
                from_cache: false,
                candidates: vec![MatchCandidate {
                    anime: mk_item(9253, "Steins;Gate", "Steins;Gate", Some("Steins;Gate"), "TV", 900000),
                    confidence: 1.0,
                }],
            },
            MatchProof {
                id: 1,
                line_index: 1,
                line_number: 2,
                mode: "line".into(),
                prefix: "- ".into(),
                original_query: "Death Note".into(),
                raw_token: "Death Note".into(),
                matched: true,
                selected_index: 0,
                skipped: false,
                confidence: 1.0,
                from_cache: true,
                candidates: vec![MatchCandidate {
                    anime: mk_item(1535, "Death Note", "Death Note", Some("Death Note"), "TV", 1000000),
                    confidence: 1.0,
                }],
            },
        ];
        let s = AppSettings::default();
        let out = render_converted_text(original, &proofs, &s);
        assert_eq!(
            out,
            "Öneri: [URL='https://myanimelist.net/anime/9253']Steins;Gate[/URL] izle!\n- [URL='https://myanimelist.net/anime/1535']Death Note[/URL]"
        );
    }
}
