use crate::models::{AnimeItem, AppSettings};

pub fn format_anime(
    anime: &AnimeItem,
    settings: &AppSettings,
    override_title: Option<&str>,
) -> String {
    let title = override_title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(anime.title.as_str());

    let url = if anime.url.is_empty() {
        "#"
    } else {
        anime.url.as_str()
    };

    if settings.output_format == "Custom" {
        return format_custom_template(anime, title, url, &settings.custom_template);
    }

    let mut extra_parts: Vec<String> = Vec::new();
    if settings.include_score {
        if let Some(score) = anime.score {
            extra_parts.push(format!("Puan: {:.2}", score).trim_end_matches('0').trim_end_matches('.').to_string());
        }
    }
    if settings.include_genres && !anime.genres.is_empty() {
        extra_parts.push(format!("Tür: {}", anime.genres.join(", ")));
    }
    if settings.include_type {
        if let Some(ref anime_type) = anime.anime_type {
            if !anime_type.is_empty() {
                extra_parts.push(format!("Tip: {}", anime_type));
            }
        }
    }
    if settings.include_episodes {
        if let Some(eps) = anime.episodes {
            extra_parts.push(format!("Bölüm: {}", eps));
        }
    }
    if settings.include_year {
        if let Some(year) = anime.year {
            extra_parts.push(format!("Yıl: {}", year));
        }
    }

    let extra_str = if extra_parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", extra_parts.join(" | "))
    };

    let image_tag = if settings.include_image_tag {
        if let Some(ref img) = anime.image_url {
            match settings.output_format.as_str() {
                "BBCode" => format!(" [img]{}[/img]", img),
                "Markdown" => format!(" ![]({})", img),
                _ => String::new(),
            }
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    match settings.output_format.as_str() {
        "BBCode" => format!("[URL='{}']{}[/URL]{}{}", url, title, extra_str, image_tag),
        "Markdown" => format!("[{}]({}){}{}", title, url, extra_str, image_tag),
        _ => format!("{} - {}{}", title, url, extra_str),
    }
    .trim()
    .to_string()
}

fn format_custom_template(anime: &AnimeItem, title: &str, url: &str, template: &str) -> String {
    let score_str = anime
        .score
        .map(|s| format!("{:.2}", s).trim_end_matches('0').trim_end_matches('.').to_string())
        .unwrap_or_else(|| "-".to_string());
    let year_str = anime
        .year
        .map(|y| y.to_string())
        .unwrap_or_else(|| "-".to_string());
    let type_str = anime.anime_type.as_deref().unwrap_or("-");
    let episodes_str = anime
        .episodes
        .map(|e| e.to_string())
        .unwrap_or_else(|| "?".to_string());
    let genres_str = if anime.genres.is_empty() {
        "-".to_string()
    } else {
        anime.genres.join(", ")
    };
    let img_str = anime.image_url.as_deref().unwrap_or("");

    template
        .replace("{title}", title)
        .replace("{url}", url)
        .replace("{score}", &score_str)
        .replace("{year}", &year_str)
        .replace("{type}", type_str)
        .replace("{episodes}", &episodes_str)
        .replace("{genres}", &genres_str)
        .replace("{image}", img_str)
        .trim()
        .to_string()
}

pub fn format_batch_list(items: &[AnimeItem], settings: &AppSettings) -> String {
    items
        .iter()
        .enumerate()
        .map(|(i, anime)| {
            let line = format_anime(anime, settings, None);
            match settings.batch_list_style.as_str() {
                "dash" => format!("- {}", line),
                "numbered" => format!("{}. {}", i + 1, line),
                _ => line,
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_anime() -> AnimeItem {
        AnimeItem {
            mal_id: 9253,
            title: "Steins;Gate".to_string(),
            title_romaji: Some("Steins;Gate".to_string()),
            title_english: Some("Steins;Gate".to_string()),
            title_native: None,
            synonyms: vec![],
            url: "https://myanimelist.net/anime/9253".to_string(),
            score: Some(9.07),
            year: Some(2011),
            anime_type: Some("TV".to_string()),
            episodes: Some(24),
            popularity: Some(13),
            genres: vec!["Drama".into(), "Sci-Fi".into(), "Thriller".into()],
            image_url: Some("https://cdn.example/sg.jpg".to_string()),
            provider: "AniList".to_string(),
        }
    }

    #[test]
    fn formats_bbcode_cleanly() {
        let s = AppSettings::default();
        let out = format_anime(&sample_anime(), &s, None);
        assert_eq!(
            out,
            "[URL='https://myanimelist.net/anime/9253']Steins;Gate[/URL]"
        );
    }

    #[test]
    fn formats_batch_without_blank_lines() {
        let s = AppSettings::default();
        let a1 = sample_anime();
        let mut a2 = sample_anime();
        a2.title = "Death Note".to_string();
        a2.url = "https://myanimelist.net/anime/1535".to_string();
        let out = format_batch_list(&[a1, a2], &s);
        assert_eq!(
            out,
            "[URL='https://myanimelist.net/anime/9253']Steins;Gate[/URL]\n[URL='https://myanimelist.net/anime/1535']Death Note[/URL]"
        );
        assert!(!out.contains("\n\n"));
    }

    #[test]
    fn formats_custom_template() {
        let mut s = AppSettings::default();
        s.output_format = "Custom".to_string();
        s.custom_template = "[b][URL='{url}']{title}[/URL][/b] ({year} | {score})".to_string();
        let out = format_anime(&sample_anime(), &s, None);
        assert_eq!(
            out,
            "[b][URL='https://myanimelist.net/anime/9253']Steins;Gate[/URL][/b] (2011 | 9.07)"
        );
    }
}
