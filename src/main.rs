#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod cache;
mod formatter;
mod models;
mod parser;

use api::AnimeApiClient;
use cache::AppStorage;
use formatter::{format_anime, format_batch_list};
use http::Response;
use models::{AnimeItem, AppSettings, ConversionResult, MatchProof, SearchResponse};
use parser::{extract_targets, is_confident_match, rank_candidates, render_converted_text};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, Size};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon, Theme, WindowBuilder};
use tokio::runtime::Runtime;
use wry::{WebContext, WebViewBuilder};

// Embedded static assets compiled straight into the single .exe
const INDEX_HTML: &[u8] = include_bytes!("../ui/index.html");
const STYLES_CSS: &[u8] = include_bytes!("../ui/styles.css");
const APP_JS: &[u8] = include_bytes!("../ui/app.js");
const FONT_FIGTREE_LATIN: &[u8] = include_bytes!("../assets/fonts/figtree-latin.woff2");
const FONT_FIGTREE_LATIN_EXT: &[u8] = include_bytes!("../assets/fonts/figtree-latin-ext.woff2");
const FONT_JB_LATIN: &[u8] = include_bytes!("../assets/fonts/jetbrains-mono-latin.woff2");
const FONT_JB_LATIN_EXT: &[u8] = include_bytes!("../assets/fonts/jetbrains-mono-latin-ext.woff2");
const ICON_RGBA_64: &[u8] = include_bytes!("../assets/icon_64.rgba");

#[derive(Debug)]
enum UserEvent {
    EvalScript(String),
    SetTheme(String),
}

#[derive(Debug, Deserialize)]
struct IpcEnvelope {
    id: u64,
    cmd: String,
    #[serde(default)]
    payload: Value,
}

struct SharedState {
    api: AnimeApiClient,
    storage: Mutex<AppStorage>,
    settings: Mutex<AppSettings>,
    image_cache: Mutex<HashMap<String, (Vec<u8>, String)>>,
    cancel_conversion: Mutex<Arc<AtomicBool>>,
}

fn send_ipc_response(proxy: &EventLoopProxy<UserEvent>, id: u64, ok: bool, data: Value) {
    let envelope = json!({ "id": id, "ok": ok, "data": data });
    if let Ok(serialized) = serde_json::to_string(&envelope) {
        let js = format!("window.__onRustResponse && window.__onRustResponse({});", serialized);
        let _ = proxy.send_event(UserEvent::EvalScript(js));
    }
}

fn send_ipc_event(proxy: &EventLoopProxy<UserEvent>, name: &str, payload: Value) {
    let envelope = json!({ "name": name, "payload": payload });
    if let Ok(serialized) = serde_json::to_string(&envelope) {
        let js = format!("window.__onRustEvent && window.__onRustEvent({});", serialized);
        let _ = proxy.send_event(UserEvent::EvalScript(js));
    }
}

fn extract_query_param(uri_query: Option<&str>, key: &str) -> Option<String> {
    let query = uri_query?;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return urlencoding::decode(v).ok().map(|s| s.into_owned());
            }
        }
    }
    None
}

fn is_allowed_image_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

fn main() {
    let runtime = Arc::new(
        Runtime::new().expect("Tokio çalışma zamanı başlatılamadı"),
    );

    let storage = AppStorage::new();
    let initial_settings = storage.load_settings();
    let (init_w, init_h) = initial_settings.parse_window_size();
    let initial_theme = if initial_settings.theme == "light" {
        Theme::Light
    } else {
        Theme::Dark
    };

    let shared = Arc::new(SharedState {
        api: AnimeApiClient::new(),
        storage: Mutex::new(storage),
        settings: Mutex::new(initial_settings.clone()),
        image_cache: Mutex::new(HashMap::new()),
        cancel_conversion: Mutex::new(Arc::new(AtomicBool::new(false))),
    });

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window_icon = Icon::from_rgba(ICON_RGBA_64.to_vec(), 64, 64).ok();

    let window = WindowBuilder::new()
        .with_title("Anime Link Generator")
        .with_inner_size(LogicalSize::new(init_w, init_h))
        .with_min_inner_size(Size::Logical(LogicalSize::new(960.0, 620.0)))
        .with_theme(Some(initial_theme))
        .with_window_icon(window_icon)
        .build(&event_loop)
        .expect("Uygulama penceresi oluşturulamadı");

    let shared_for_proto = Arc::clone(&shared);
    let rt_for_proto = Arc::clone(&runtime);

    let shared_for_ipc = Arc::clone(&shared);
    let rt_for_ipc = Arc::clone(&runtime);
    let proxy_for_ipc = proxy.clone();

    let webview_data_dir = std::env::var_os("LOCALAPPDATA")
        .map(|base| std::path::PathBuf::from(base).join("AnimeLinkGenerator").join("WebView2"));
    if let Some(ref dir) = webview_data_dir {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut web_context = WebContext::new(webview_data_dir);

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_asynchronous_custom_protocol("app".into(), move |_webview_id, request, responder| {
            let path = request.uri().path().to_string();
            let query = request.uri().query().map(str::to_string);

            if path == "/cover" {
                let shared_img = Arc::clone(&shared_for_proto);
                rt_for_proto.spawn(async move {
                    let Some(target_url) = extract_query_param(query.as_deref(), "url") else {
                        let resp = Response::builder()
                            .status(400)
                            .body(Vec::new())
                            .unwrap();
                        responder.respond(resp);
                        return;
                    };
                    if !is_allowed_image_url(&target_url) {
                        let resp = Response::builder()
                            .status(403)
                            .body(Vec::new())
                            .unwrap();
                        responder.respond(resp);
                        return;
                    }

                    if let Some((bytes, ctype)) = {
                        let cache = shared_img.image_cache.lock().unwrap();
                        cache.get(&target_url).cloned()
                    } {
                        let resp = Response::builder()
                            .status(200)
                            .header("Content-Type", ctype)
                            .header("Cache-Control", "public, max-age=86400")
                            .body(bytes)
                            .unwrap();
                        responder.respond(resp);
                        return;
                    }

                    match shared_img.api.fetch_image_bytes(&target_url).await {
                        Ok((bytes, ctype)) => {
                            {
                                let mut cache = shared_img.image_cache.lock().unwrap();
                                if cache.len() > 250 {
                                    cache.clear();
                                }
                                cache.insert(target_url, (bytes.clone(), ctype.clone()));
                            }
                            let resp = Response::builder()
                                .status(200)
                                .header("Content-Type", ctype)
                                .header("Cache-Control", "public, max-age=86400")
                                .body(bytes)
                                .unwrap();
                            responder.respond(resp);
                        }
                        Err(_) => {
                            let resp = Response::builder()
                                .status(404)
                                .body(Vec::new())
                                .unwrap();
                            responder.respond(resp);
                        }
                    }
                });
                return;
            }

            if path == "/favicon.ico" {
                let resp = Response::builder().status(204).body(Vec::new()).unwrap();
                responder.respond(resp);
                return;
            }

            let (bytes, content_type): (&[u8], &str) = match path.as_str() {
                "/" | "/index.html" => (INDEX_HTML, "text/html; charset=utf-8"),
                "/styles.css" => (STYLES_CSS, "text/css; charset=utf-8"),
                "/app.js" => (APP_JS, "application/javascript; charset=utf-8"),
                "/fonts/figtree-latin.woff2" => (FONT_FIGTREE_LATIN, "font/woff2"),
                "/fonts/figtree-latin-ext.woff2" => (FONT_FIGTREE_LATIN_EXT, "font/woff2"),
                "/fonts/jetbrains-mono-latin.woff2" => (FONT_JB_LATIN, "font/woff2"),
                "/fonts/jetbrains-mono-latin-ext.woff2" => (FONT_JB_LATIN_EXT, "font/woff2"),
                _ => {
                    let resp = Response::builder()
                        .status(404)
                        .header("Content-Type", "text/plain")
                        .body(b"Not Found".to_vec())
                        .unwrap();
                    responder.respond(resp);
                    return;
                }
            };

            let resp = Response::builder()
                .status(200)
                .header("Content-Type", content_type)
                .header("Cache-Control", "no-cache")
                .body(bytes.to_vec())
                .unwrap();
            responder.respond(resp);
        })
        .with_ipc_handler(move |request| {
            let body = request.body().to_string();
            let Ok(msg) = serde_json::from_str::<IpcEnvelope>(&body) else {
                return;
            };
            let shared_ref = Arc::clone(&shared_for_ipc);
            let proxy_ref = proxy_for_ipc.clone();
            rt_for_ipc.spawn(async move {
                handle_ipc_command(msg, shared_ref, proxy_ref).await;
            });
        })
        .with_devtools(cfg!(debug_assertions))
        .with_url("app://localhost/index.html")
        .build(&window)
        .expect("WebView2 oluşturulamadı");

    let shared_for_close = Arc::clone(&shared);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(UserEvent::EvalScript(script)) => {
                let _ = webview.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::SetTheme(theme_name)) => {
                let native_theme = if theme_name == "light" {
                    Theme::Light
                } else {
                    Theme::Dark
                };
                window.set_theme(Some(native_theme));
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let scale = window.scale_factor();
                let phys = window.inner_size();
                let logical_w = (phys.width as f64 / scale).round() as u32;
                let logical_h = (phys.height as f64 / scale).round() as u32;
                if logical_w >= 800 && logical_h >= 500 {
                    let mut settings = shared_for_close.settings.lock().unwrap();
                    settings.window_geometry = format!("{}x{}", logical_w, logical_h);
                    let storage = shared_for_close.storage.lock().unwrap();
                    storage.save_settings(&settings);
                }
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

async fn handle_ipc_command(
    msg: IpcEnvelope,
    shared: Arc<SharedState>,
    proxy: EventLoopProxy<UserEvent>,
) {
    let id = msg.id;
    match msg.cmd.as_str() {
        "init" => {
            let settings = shared.settings.lock().unwrap().clone();
            let (history, stats) = {
                let storage = shared.storage.lock().unwrap();
                (storage.get_history(), storage.stats())
            };
            send_ipc_response(
                &proxy,
                id,
                true,
                json!({
                    "settings": settings,
                    "history": history,
                    "cache_stats": stats,
                    "version": env!("CARGO_PKG_VERSION"),
                }),
            );
        }

        "save_settings" => match serde_json::from_value::<AppSettings>(msg.payload) {
            Ok(mut new_settings) => {
                new_settings.normalize();
                let theme_changed = {
                    let mut current = shared.settings.lock().unwrap();
                    let changed = current.theme != new_settings.theme;
                    // Preserve geometry unless explicitly provided
                    if new_settings.window_geometry.trim().is_empty() {
                        new_settings.window_geometry = current.window_geometry.clone();
                    }
                    *current = new_settings.clone();
                    changed
                };
                {
                    let storage = shared.storage.lock().unwrap();
                    storage.save_settings(&new_settings);
                }
                if theme_changed {
                    let _ = proxy.send_event(UserEvent::SetTheme(new_settings.theme.clone()));
                }
                send_ipc_response(&proxy, id, true, json!(new_settings));
            }
            Err(e) => send_ipc_response(&proxy, id, false, json!(format!("Geçersiz ayar: {e}"))),
        },

        "search" => {
            let query = msg
                .payload
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let limit = msg
                .payload
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(12)
                .clamp(1, 25) as usize;
            let force_refresh = msg
                .payload
                .get("force_refresh")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if query.is_empty() {
                send_ipc_response(&proxy, id, false, json!("Aranacak anime adı boş olamaz."));
                return;
            }

            let start = Instant::now();
            if !force_refresh {
                let cached = {
                    let storage = shared.storage.lock().unwrap();
                    storage.get_cached_query(&query, limit)
                };
                if let Some(entry) = cached {
                    let resp = SearchResponse {
                        results: entry.results,
                        provider: entry.provider,
                        from_cache: true,
                        elapsed_ms: start.elapsed().as_millis() as u64,
                    };
                    send_ipc_response(&proxy, id, true, json!(resp));
                    return;
                }
            }

            match shared.api.search(&query, limit, true).await {
                Ok((results, provider)) => {
                    {
                        let mut storage = shared.storage.lock().unwrap();
                        storage.put_cached_query(&query, limit, &provider, results.clone());
                    }
                    let stats = shared.storage.lock().unwrap().stats();
                    send_ipc_event(&proxy, "cache_stats_updated", json!(stats));
                    let resp = SearchResponse {
                        results,
                        provider,
                        from_cache: false,
                        elapsed_ms: start.elapsed().as_millis() as u64,
                    };
                    send_ipc_response(&proxy, id, true, json!(resp));
                }
                Err(err) => {
                    send_ipc_response(&proxy, id, false, json!(err));
                }
            }
        }

        "cancel_conversion" => {
            let flag = shared.cancel_conversion.lock().unwrap().clone();
            flag.store(true, Ordering::SeqCst);
            send_ipc_response(&proxy, id, true, json!({ "cancelled": true }));
        }

        "convert_message" => {
            let text = msg
                .payload
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let settings: AppSettings = msg
                .payload
                .get("settings")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_else(|| shared.settings.lock().unwrap().clone());

            // Create fresh cancellation token, cancelling any older job
            let cancel_token = Arc::new(AtomicBool::new(false));
            {
                let mut guard = shared.cancel_conversion.lock().unwrap();
                guard.store(true, Ordering::SeqCst);
                *guard = Arc::clone(&cancel_token);
            }

            let start = Instant::now();
            let targets = extract_targets(&text, settings.inline_brackets);
            let total = targets.len();

            if total == 0 {
                let res = ConversionResult {
                    original_text: text.clone(),
                    output_text: text,
                    proofs: vec![],
                    total_candidates: 0,
                    matched_count: 0,
                    cache_hits: 0,
                    cancelled: false,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                };
                send_ipc_response(&proxy, id, true, json!(res));
                return;
            }

            let mut proofs: Vec<MatchProof> = Vec::with_capacity(total);
            let mut matched_count = 0usize;
            let mut cache_hits = 0usize;
            let mut was_cancelled = false;
            let mut session_lookup_memo: HashMap<String, (Vec<AnimeItem>, bool)> = HashMap::new();

            for (idx, target) in targets.into_iter().enumerate() {
                if cancel_token.load(Ordering::SeqCst) {
                    was_cancelled = true;
                    break;
                }

                let q_key = target.query.trim().to_lowercase();
                let (raw_items, from_cache) = if let Some(memo) = session_lookup_memo.get(&q_key) {
                    (memo.0.clone(), true)
                } else {
                    let disk_cached = {
                        let storage = shared.storage.lock().unwrap();
                        storage.get_cached_query(&target.query, 5)
                    };

                    if let Some(entry) = disk_cached {
                        session_lookup_memo.insert(q_key, (entry.results.clone(), true));
                        (entry.results, true)
                    } else {
                        send_ipc_event(
                            &proxy,
                            "conversion_progress",
                            json!({
                                "current": idx + 1,
                                "total": total,
                                "query": target.query,
                                "from_cache": false
                            }),
                        );
                        let fetched = match shared.api.search(&target.query, 5, true).await {
                            Ok((items, provider)) => {
                                let mut storage = shared.storage.lock().unwrap();
                                storage.put_cached_query(&target.query, 5, &provider, items.clone());
                                items
                            }
                            Err(_) => Vec::new(),
                        };
                        session_lookup_memo.insert(q_key, (fetched.clone(), false));
                        // Respect rate limits gently only on real network requests
                        if idx + 1 < total {
                            tokio::time::sleep(Duration::from_millis(190)).await;
                        }
                        (fetched, false)
                    }
                };

                if from_cache {
                    cache_hits += 1;
                    send_ipc_event(
                        &proxy,
                        "conversion_progress",
                        json!({
                            "current": idx + 1,
                            "total": total,
                            "query": target.query,
                            "from_cache": true
                        }),
                    );
                }

                let candidates = rank_candidates(&target.query, &raw_items);
                let matched = is_confident_match(&candidates);
                let confidence = candidates.first().map(|c| c.confidence).unwrap_or(0.0);

                if matched {
                    matched_count += 1;
                    if let Some(top) = candidates.first() {
                        let mut storage = shared.storage.lock().unwrap();
                        storage.record_history(top.anime.clone(), "converter");
                    }
                }

                proofs.push(MatchProof {
                    id: idx,
                    line_index: target.line_index,
                    line_number: target.line_index + 1,
                    mode: target.mode,
                    prefix: target.prefix,
                    original_query: target.query,
                    raw_token: target.raw_token,
                    matched,
                    selected_index: 0,
                    skipped: false,
                    confidence,
                    from_cache,
                    candidates,
                });
            }

            let output_text = render_converted_text(&text, &proofs, &settings);
            let (history, stats) = {
                let storage = shared.storage.lock().unwrap();
                (storage.get_history(), storage.stats())
            };
            send_ipc_event(&proxy, "history_updated", json!({ "history": history, "cache_stats": stats }));

            let res = ConversionResult {
                original_text: text,
                output_text,
                proofs,
                total_candidates: total,
                matched_count,
                cache_hits,
                cancelled: was_cancelled,
                elapsed_ms: start.elapsed().as_millis() as u64,
            };
            send_ipc_response(&proxy, id, true, json!(res));
        }

        "render_converted" => {
            let original_text = msg
                .payload
                .get("original_text")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let proofs: Vec<MatchProof> = msg
                .payload
                .get("proofs")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let settings: AppSettings = msg
                .payload
                .get("settings")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_else(|| shared.settings.lock().unwrap().clone());

            let out = render_converted_text(original_text, &proofs, &settings);
            send_ipc_response(&proxy, id, true, json!({ "output_text": out }));
        }

        "format_single" => {
            let anime: Result<AnimeItem, _> =
                serde_json::from_value(msg.payload.get("anime").cloned().unwrap_or(Value::Null));
            let settings: AppSettings = msg
                .payload
                .get("settings")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_else(|| shared.settings.lock().unwrap().clone());
            let override_title = msg
                .payload
                .get("override_title")
                .and_then(|v| v.as_str());

            match anime {
                Ok(item) => {
                    let formatted = format_anime(&item, &settings, override_title);
                    send_ipc_response(&proxy, id, true, json!({ "code": formatted }));
                }
                Err(e) => send_ipc_response(&proxy, id, false, json!(e.to_string())),
            }
        }

        "format_batch" => {
            let items: Vec<AnimeItem> = msg
                .payload
                .get("items")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let settings: AppSettings = msg
                .payload
                .get("settings")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_else(|| shared.settings.lock().unwrap().clone());

            let text = format_batch_list(&items, &settings);
            send_ipc_response(&proxy, id, true, json!({ "text": text }));
        }

        "copy_text" => {
            let text = msg
                .payload
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if text.is_empty() {
                send_ipc_response(&proxy, id, false, json!("Kopyalanacak metin boş."));
                return;
            }
            match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text)) {
                Ok(_) => send_ipc_response(&proxy, id, true, json!({ "copied": true })),
                Err(e) => send_ipc_response(&proxy, id, false, json!(format!("Pano hatası: {e}"))),
            }
        }

        "open_url" => {
            let url = msg
                .payload
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !url.starts_with("https://") && !url.starts_with("http://") {
                send_ipc_response(&proxy, id, false, json!("Geçersiz URL."));
                return;
            }
            match open::that(url) {
                Ok(_) => send_ipc_response(&proxy, id, true, json!({ "opened": true })),
                Err(e) => send_ipc_response(&proxy, id, false, json!(format!("Tarayıcı açılamadı: {e}"))),
            }
        }

        "record_history" => {
            if let Ok(anime) = serde_json::from_value::<AnimeItem>(
                msg.payload.get("anime").cloned().unwrap_or(Value::Null),
            ) {
                let source = msg
                    .payload
                    .get("source")
                    .and_then(|v| v.as_str())
                    .unwrap_or("search");
                let (history, stats) = {
                    let mut storage = shared.storage.lock().unwrap();
                    storage.record_history(anime, source);
                    (storage.get_history(), storage.stats())
                };
                send_ipc_response(&proxy, id, true, json!({ "history": history, "cache_stats": stats }));
            } else {
                send_ipc_response(&proxy, id, false, json!("Geçersiz geçmiş kaydı."));
            }
        }

        "remove_history" => {
            let mal_id = msg.payload.get("mal_id").and_then(|v| v.as_u64()).unwrap_or(0);
            let (history, stats) = {
                let mut storage = shared.storage.lock().unwrap();
                storage.remove_history_item(mal_id);
                (storage.get_history(), storage.stats())
            };
            send_ipc_response(&proxy, id, true, json!({ "history": history, "cache_stats": stats }));
        }

        "clear_history" => {
            let (history, stats) = {
                let mut storage = shared.storage.lock().unwrap();
                storage.clear_history();
                (storage.get_history(), storage.stats())
            };
            send_ipc_response(&proxy, id, true, json!({ "history": history, "cache_stats": stats }));
        }

        "clear_cache" => {
            let stats = {
                let mut storage = shared.storage.lock().unwrap();
                storage.clear_query_cache();
                storage.stats()
            };
            shared.image_cache.lock().unwrap().clear();
            send_ipc_response(&proxy, id, true, json!({ "cache_stats": stats }));
        }

        _ => {
            send_ipc_response(&proxy, id, false, json!(format!("Bilinmeyen komut: {}", msg.cmd)));
        }
    }
}
