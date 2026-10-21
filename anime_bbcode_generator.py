# -*- coding: utf-8 -*-
import tkinter
import customtkinter as ctk
import requests
import threading
import webbrowser
import platform
import json
import os
import re
import time
import difflib
from io import BytesIO
from PIL import Image, ImageTk

try:
    import pyperclip
except ImportError:
    pyperclip = None

# --- Ayarlar ---
SETTINGS_FILE = "anime_app_settings.json"
DEFAULT_SETTINGS = {
    "theme": "dark",
    "limit": 10,
    "auto_copy": True,
    "output_format": "BBCode",
    "include_score": False,
    "include_genres": False,
    "include_type": False,
    "include_year": False,
    "include_image_tag": False,
    "preserve_original_title": True,
    "window_geometry": "1150x650"
}

# --- Ayar Yükleme/Kaydetme ---
def load_settings():
    if os.path.exists(SETTINGS_FILE):
        try:
            with open(SETTINGS_FILE, 'r', encoding='utf-8') as f:
                loaded = json.load(f)
                settings = {**DEFAULT_SETTINGS, **loaded}
            for key, value in DEFAULT_SETTINGS.items():
                settings.setdefault(key, value)
            settings.pop("sort_history_by", None)
            if settings.get("theme") not in ["dark", "light", "system"]:
                settings["theme"] = DEFAULT_SETTINGS["theme"]
            return settings
        except (json.JSONDecodeError, IOError) as e:
            print(f"Ayarlar yüklenemedi: {e}. Varsayılanlar kullanılacak.")
            return DEFAULT_SETTINGS.copy()
    return DEFAULT_SETTINGS.copy()

def save_settings(settings):
    try:
        settings.pop("sort_history_by", None)
        with open(SETTINGS_FILE, 'w', encoding='utf-8') as f:
            json.dump(settings, f, indent=4)
    except IOError as e:
        print(f"Ayarlar kaydedilemedi: {e}")

# --- API Servisleri (Yedekli ve Dayanıklı Arama Mimarisi) ---
API_HEADERS = {
    "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36 AnimeLinkGenerator/1.2",
    "Accept": "application/json"
}

def fetch_from_tenrai(query, limit):
    """Tenrai API (MyAnimeList Kataloğu) üzerinden arama yapar."""
    params = {"q": query, "limit": limit, "sfw": "true"}
    resp = requests.get("https://api.tenrai.org/v1/anime", params=params, headers=API_HEADERS, timeout=8)
    resp.raise_for_status()
    data = resp.json()
    return data.get("data", [])

def fetch_from_anilist(query, limit):
    """AniList GraphQL API üzerinden arama yapar ve MyAnimeList uyumlu şemaya dönüştürür."""
    gql_query = """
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
          genres
          siteUrl
        }
      }
    }
    """
    resp = requests.post(
        "https://graphql.anilist.co",
        json={"query": gql_query, "variables": {"search": query, "perPage": limit}},
        headers=API_HEADERS,
        timeout=8
    )
    resp.raise_for_status()
    raw_list = resp.json().get("data", {}).get("Page", {}).get("media", [])
    results = []
    for item in raw_list:
        title_obj = item.get("title", {}) or {}
        romaji = title_obj.get("romaji")
        english = title_obj.get("english")
        native = title_obj.get("native")
        title = english or romaji or native or "?"
        id_mal = item.get("idMal")
        mal_url = f"https://myanimelist.net/anime/{id_mal}" if id_mal else item.get("siteUrl", "#")
        score = round(item["averageScore"] / 10.0, 2) if item.get("averageScore") is not None else None
        year = item.get("seasonYear") or (item.get("startDate", {}) or {}).get("year")
        anime_type = item.get("format")
        genres = [{"name": g} for g in (item.get("genres") or [])]
        cover = item.get("coverImage") or {}
        results.append({
            "mal_id": id_mal or item.get("id"),
            "title": title,
            "title_romaji": romaji,
            "title_english": english,
            "title_native": native,
            "url": mal_url,
            "score": score,
            "year": year,
            "type": anime_type,
            "genres": genres,
            "images": {
                "jpg": {
                    "large_image_url": cover.get("extraLarge"),
                    "image_url": cover.get("large"),
                    "small_image_url": cover.get("medium")
                }
            }
        })
    return results

def fetch_from_jikan(query, limit):
    """Jikan API v4 üzerinden arama yapar (ekstra yedek olarak)."""
    params = {"q": query, "limit": limit, "sfw": "true"}
    resp = requests.get("https://api.jikan.moe/v4/anime", params=params, headers=API_HEADERS, timeout=8)
    resp.raise_for_status()
    data = resp.json()
    return data.get("data", [])

# --- Metin Analiz ve Eşleme Fonksiyonları ---
def is_candidate_line(line):
    """Bir satırın anime başlığı adayı olup olmadığını belirler."""
    s = line.strip()
    if not s:
        return False, "", ""
    bullet_match = re.match(r"^(\s*[-*•\d]+[\.\)]\s*|\s*[-*•]\s*)(.+)$", s)
    prefix = bullet_match.group(1) if bullet_match else ""
    content = bullet_match.group(2).strip() if bullet_match else s

    if len(content) < 2 or len(content) > 85:
        return False, prefix, content
    if len(re.findall(r"[.!?]\s+[A-ZÇĞİÖŞÜa-zçğıöşü]", content)) > 0:
        return False, prefix, content

    prose_words = {
        'ama', 'bence', 'çünkü', 'dedim', 'yazayım', 'önereyim', 'gerçekten', 'keşke',
        'bayadır', 'falan', 'filan', 'merhaba', 'selam', 'teşekkürler', 'harika',
        'izlemelisin', 'toplayayım', 'sonrasında', 'seveceğin', 'içimden', 'geldi',
        'beğendim', 'puanlamalarını', 'görmek', 'isteyen', 'gibi', 'kadar', 'şöyle',
        'böyle', 'olarak', 'özellikle', 'klasik', 'klasiklerden', 'gene', 'daha',
        'önceden', 'atılanlardan', 'araya'
    }
    words = set(re.findall(r"\b\w+\b", content.lower()))
    if len(words.intersection(prose_words)) >= 2:
        return False, prefix, content
    return True, prefix, content

def search_best_anime_match(query):
    """Verilen sorgu için AniList ve Tenrai üzerinden en iyi eşleşen animeyi bulur."""
    q_clean = query.strip().lower()
    if not q_clean:
        return None

    providers = [
        ("AniList", fetch_from_anilist),
        ("Tenrai", fetch_from_tenrai)
    ]

    for _, fetch_func in providers:
        try:
            results = fetch_func(query, 5)
            if not results:
                continue
            best_item = None
            best_score = 0.0
            for item in results:
                titles_to_check = [
                    item.get("title"),
                    item.get("title_romaji"),
                    item.get("title_english")
                ]
                for t in titles_to_check:
                    if not t:
                        continue
                    t_clean = t.strip().lower()
                    if q_clean == t_clean:
                        score = 1.0
                    else:
                        score = difflib.SequenceMatcher(None, q_clean, t_clean).ratio()
                    if score > best_score:
                        best_score = score
                        best_item = item
            if best_score >= 0.70 and best_item:
                return best_item
        except Exception:
            continue
    return None

# --- Kod Biçimlendirici ---
def format_code(data, format_type, include_score, include_genres, include_type, include_year, include_image_tag):
    if not data:
        return ""
    title = data.get('title', '?')
    mal_url = data.get('mal_url', data.get('url', '#'))
    score = data.get('score')
    year = data.get('year')
    anime_type = data.get('type')
    genres_val = data.get('genres', '')
    genres_list = []
    if isinstance(genres_val, str):
        genres_list = [g.strip() for g in genres_val.split(',') if g.strip()]
    elif isinstance(genres_val, list):
        if genres_val and isinstance(genres_val[0], dict):
            genres_list = [g.get('name') for g in genres_val if g.get('name')]
        else:
            genres_list = genres_val

    image_url = None
    if 'images' in data and isinstance(data['images'], dict):
        image_url = data['images'].get('jpg', {}).get('large_image_url')
    if not image_url and 'images' in data and isinstance(data['images'], dict):
        image_url = data['images'].get('jpg', {}).get('image_url')
    if not image_url and 'images' in data and isinstance(data['images'], dict):
        image_url = data['images'].get('jpg', {}).get('small_image_url')
    elif 'image_url' in data:
        image_url = data['image_url']

    extra_parts = []
    if include_score and score is not None:
        extra_parts.append(f"Puan: {score}")
    if include_genres and genres_list:
        extra_parts.append(f"Tür: {', '.join(genres_list)}")
    if include_type and anime_type:
        extra_parts.append(f"Tip: {anime_type}")
    if include_year and year:
        extra_parts.append(f"Yıl: {year}")

    extra_info_str = f" ({' | '.join(extra_parts)})" if extra_parts else ""
    image_tag = ""
    if include_image_tag and image_url:
        if format_type == "BBCode":
            image_tag = f" [img]{image_url}[/img]"
        elif format_type == "Markdown":
            image_tag = f" ![]({image_url})"

    if format_type == "BBCode":
        formatted_code = f"[URL='{mal_url}']{title}[/URL]{extra_info_str}{image_tag}"
    elif format_type == "Markdown":
        formatted_code = f"[{title}]({mal_url}){extra_info_str}{image_tag}"
    else:
        formatted_code = f"{title} - {mal_url}"
    return formatted_code.strip()

# --- Ana Uygulama Sınıfı ---
class AnimeBBCodeApp(ctk.CTk):
    def __init__(self, settings):
        super().__init__()
        self.settings = settings
        self.title("Gelişmiş Anime Link Oluşturucu")
        self.geometry(self.settings.get("window_geometry", DEFAULT_SETTINGS["window_geometry"]))
        ctk.set_appearance_mode(self.settings.get("theme", DEFAULT_SETTINGS["theme"]))

        # Grid Ayarları
        self.grid_columnconfigure(0, weight=1)
        self.grid_rowconfigure(1, weight=1)

        # Değişkenler
        self.output_format_var = ctk.StringVar(value=self.settings.get("output_format", DEFAULT_SETTINGS["output_format"]))
        self.auto_copy_var = ctk.BooleanVar(value=self.settings.get("auto_copy", DEFAULT_SETTINGS["auto_copy"]))
        self.include_score_var = ctk.BooleanVar(value=self.settings.get("include_score", DEFAULT_SETTINGS["include_score"]))
        self.include_genres_var = ctk.BooleanVar(value=self.settings.get("include_genres", DEFAULT_SETTINGS["include_genres"]))
        self.include_type_var = ctk.BooleanVar(value=self.settings.get("include_type", DEFAULT_SETTINGS["include_type"]))
        self.include_year_var = ctk.BooleanVar(value=self.settings.get("include_year", DEFAULT_SETTINGS["include_year"]))
        self.include_image_tag_var = ctk.BooleanVar(value=self.settings.get("include_image_tag", DEFAULT_SETTINGS["include_image_tag"]))
        self.preserve_title_var = ctk.BooleanVar(value=self.settings.get("preserve_original_title", DEFAULT_SETTINGS["preserve_original_title"]))

        self.search_results_data = []
        self.batch_list_data = []
        self.selected_anime_data = None
        self.current_ctk_image = None
        self.is_converting = False

        # --- Üst Başlık ve Tema Çubuğu ---
        header_frame = ctk.CTkFrame(self, fg_color="transparent")
        header_frame.grid(row=0, column=0, padx=15, pady=(10, 0), sticky="ew")
        header_frame.grid_columnconfigure(1, weight=1)

        app_title_lbl = ctk.CTkLabel(header_frame, text="🎌 Anime Link Generator", font=("Segoe UI", 15, "bold"))
        app_title_lbl.grid(row=0, column=0, sticky="w", padx=5)

        self.website_label = ctk.CTkLabel(header_frame, text="lexix.neocities.org", text_color="#26A0F5", cursor="hand2", anchor="e")
        self.website_label.grid(row=0, column=2, sticky="e", padx=(0, 10))
        self.website_label.bind("<Button-1>", self.open_website)

        self.theme_button = ctk.CTkButton(header_frame, text="☀️/🌙", width=42, height=28, command=self.toggle_theme)
        self.theme_button.grid(row=0, column=3, sticky="e", padx=5)

        # --- Sekmeli Ana Panel ---
        self.tabview = ctk.CTkTabview(self)
        self.tabview.grid(row=1, column=0, padx=10, pady=(5, 5), sticky="nsew")

        self.tab_search = self.tabview.add("🔍 Tekli & Liste Arama")
        self.tab_converter = self.tabview.add("📝 Akıllı Mesaj Dönüştürücü")

        self.setup_search_tab()
        self.setup_converter_tab()

        # --- Alt Durum Çubuğu ---
        self.statusbar_frame = ctk.CTkFrame(self, height=24, fg_color="transparent")
        self.statusbar_frame.grid(row=2, column=0, padx=15, pady=(0, 6), sticky="ew")
        self.statusbar_frame.grid_columnconfigure(0, weight=1)

        self.status_label = ctk.CTkLabel(self.statusbar_frame, text="Hazır", anchor="w")
        self.status_label.grid(row=0, column=0, sticky="w")

        self.protocol("WM_DELETE_WINDOW", self.on_closing)

    # -------------------------------------------------------------
    # SEKME 1: TEKLİ & LİSTE ARAMA
    # -------------------------------------------------------------
    def setup_search_tab(self):
        tab = self.tab_search
        tab.grid_columnconfigure(0, weight=1)
        tab.grid_rowconfigure(1, weight=1)

        # Üst Arama Çubuğu
        top_frame = ctk.CTkFrame(tab)
        top_frame.grid(row=0, column=0, padx=5, pady=(5, 5), sticky="ew")
        top_frame.grid_columnconfigure(1, weight=1)

        ctk.CTkLabel(top_frame, text="Anime Adı:").grid(row=0, column=0, padx=5, pady=5)
        self.search_entry = ctk.CTkEntry(top_frame)
        self.search_entry.grid(row=0, column=1, padx=5, pady=5, sticky="ew")
        self.search_entry.bind("<Return>", self.start_search_thread)

        ctk.CTkLabel(top_frame, text="Limit:").grid(row=0, column=2, padx=(10, 5), pady=5)
        self.limit_var = ctk.StringVar(value=str(self.settings.get("limit", DEFAULT_SETTINGS["limit"])))
        self.limit_entry = ctk.CTkEntry(top_frame, width=45, textvariable=self.limit_var)
        self.limit_entry.grid(row=0, column=3, padx=5, pady=5)

        self.search_button = ctk.CTkButton(top_frame, text="Ara", width=70, command=self.start_search_thread)
        self.search_button.grid(row=0, column=4, padx=5, pady=5)

        # Orta Panel
        middle_frame = ctk.CTkFrame(tab)
        middle_frame.grid(row=1, column=0, padx=5, pady=5, sticky="nsew")
        middle_frame.grid_columnconfigure(0, weight=4)
        middle_frame.grid_columnconfigure(1, weight=5)
        middle_frame.grid_rowconfigure(0, weight=1)

        # Sol Panel (Arama ve Sepet Listesi)
        left_frame = ctk.CTkFrame(middle_frame, fg_color="transparent")
        left_frame.grid(row=0, column=0, padx=(0, 5), pady=0, sticky="nsew")
        left_frame.grid_rowconfigure(0, weight=1)
        left_frame.grid_rowconfigure(2, weight=1)
        left_frame.grid_columnconfigure(0, weight=1)

        # 1. Arama Sonuçları
        search_res_container = ctk.CTkFrame(left_frame)
        search_res_container.grid(row=0, column=0, pady=(5, 5), sticky="nsew")
        search_res_container.grid_rowconfigure(1, weight=1)
        search_res_container.grid_columnconfigure(0, weight=1)

        ctk.CTkLabel(search_res_container, text="Arama Sonuçları:").grid(row=0, column=0, sticky="w", padx=5, pady=(5, 0))
        self.results_listbox = tkinter.Listbox(search_res_container, height=6, bg="#2B2B2B", fg="white", selectbackground="#1F6AA5", borderwidth=0, highlightthickness=0, font=("Segoe UI", 10), selectmode=tkinter.BROWSE)
        self.results_listbox.grid(row=1, column=0, pady=5, padx=5, sticky="nsew")
        self.results_listbox.bind("<<ListboxSelect>>", self.on_result_select)

        res_btn_frame = ctk.CTkFrame(search_res_container, fg_color="transparent")
        res_btn_frame.grid(row=2, column=0, padx=5, pady=5, sticky="ew")
        res_btn_frame.grid_columnconfigure(0, weight=1)
        res_btn_frame.grid_columnconfigure(1, weight=1)

        self.open_mal_search_button = ctk.CTkButton(res_btn_frame, text="MAL'da Aç", command=self.open_mal_page_search, state="disabled", height=24)
        self.open_mal_search_button.grid(row=0, column=0, padx=(0, 2), sticky="ew")
        self.add_batch_button = ctk.CTkButton(res_btn_frame, text="Listeye Ekle (+)", command=self.add_to_batch_list, state="disabled", height=24, fg_color="#2E7D32", hover_color="#1B5E20")
        self.add_batch_button.grid(row=0, column=1, padx=(2, 0), sticky="ew")

        # 2. Sepet (Batch) Listesi
        batch_frame = ctk.CTkFrame(left_frame)
        batch_frame.grid(row=2, column=0, pady=(5, 5), sticky="nsew")
        batch_frame.grid_rowconfigure(1, weight=1)
        batch_frame.grid_columnconfigure(0, weight=1)

        ctk.CTkLabel(batch_frame, text="Toplu Kopyalama Listesi:").grid(row=0, column=0, sticky="w", padx=5, pady=(5, 0))
        self.batch_listbox = tkinter.Listbox(batch_frame, height=6, bg="#2B2B2B", fg="white", selectbackground="#C62828", borderwidth=0, highlightthickness=0, font=("Segoe UI", 10), selectmode=tkinter.BROWSE)
        self.batch_listbox.grid(row=1, column=0, pady=5, padx=5, sticky="nsew")

        batch_btn_frame = ctk.CTkFrame(batch_frame, fg_color="transparent")
        batch_btn_frame.grid(row=2, column=0, padx=5, pady=5, sticky="ew")
        batch_btn_frame.grid_columnconfigure(0, weight=1)
        batch_btn_frame.grid_columnconfigure(1, weight=1)

        self.remove_batch_button = ctk.CTkButton(batch_btn_frame, text="Çıkar (-)", command=self.remove_from_batch_list, height=24, fg_color="#C62828", hover_color="#B71C1C")
        self.remove_batch_button.grid(row=0, column=0, padx=(0, 2), sticky="ew")
        self.copy_batch_list_button = ctk.CTkButton(batch_btn_frame, text="Hepsini Kopyala", command=self.copy_batch_list, height=24, fg_color="#F57F17", hover_color="#E65100")
        self.copy_batch_list_button.grid(row=0, column=1, padx=(2, 0), sticky="ew")

        # Sağ Panel (Resim ve Kod Çıktısı)
        output_image_frame = ctk.CTkFrame(middle_frame)
        output_image_frame.grid(row=0, column=1, padx=(5, 0), pady=5, sticky="nsew")
        output_image_frame.grid_columnconfigure(0, weight=0, minsize=260)
        output_image_frame.grid_columnconfigure(1, weight=1)
        output_image_frame.grid_rowconfigure(1, weight=1)

        self.image_label = ctk.CTkLabel(output_image_frame, text="")
        self.image_label.grid(row=0, column=0, rowspan=4, padx=10, pady=10, sticky="nw")

        ctk.CTkLabel(output_image_frame, text="Oluşturulan Kod:").grid(row=0, column=1, sticky="nw", padx=5, pady=(5, 0))
        self.code_output_entry = ctk.CTkTextbox(output_image_frame, height=120)
        self.code_output_entry.grid(row=1, column=1, pady=5, padx=5, sticky="nsew")

        output_controls_frame = ctk.CTkFrame(output_image_frame)
        output_controls_frame.grid(row=2, column=1, pady=(0, 5), padx=5, sticky="ew")
        output_controls_frame.grid_columnconfigure(0, weight=1)

        self.format_segmented_button = ctk.CTkSegmentedButton(
            output_controls_frame,
            values=["BBCode", "Markdown"],
            variable=self.output_format_var,
            command=self.sync_format_and_regenerate
        )
        self.format_segmented_button.grid(row=0, column=0, padx=5, sticky="w")

        button_container = ctk.CTkFrame(output_controls_frame, fg_color="transparent")
        button_container.grid(row=0, column=1, sticky="e")

        self.auto_copy_checkbox = ctk.CTkCheckBox(button_container, text="Otomatik Kopyala", variable=self.auto_copy_var, command=self.update_setting_from_widget)
        self.auto_copy_checkbox.pack(side="right", padx=(10, 5))

        self.copy_button = ctk.CTkButton(button_container, text="Panoya Kopyala", command=self.copy_to_clipboard, state="disabled")
        self.copy_button.pack(side="right", padx=5)

        # Filtre ve Ekleme Seçenekleri
        extra_info_frame = ctk.CTkFrame(output_image_frame)
        extra_info_frame.grid(row=3, column=1, pady=5, padx=5, sticky="ew")
        extra_info_frame.grid_columnconfigure(0, weight=0)
        extra_info_frame.grid_columnconfigure(1, weight=0)
        extra_info_frame.grid_columnconfigure(2, weight=0)

        ctk.CTkLabel(extra_info_frame, text="Koda Ekle:").grid(row=0, column=0, columnspan=3, sticky="w", padx=(0, 10), pady=(0, 3))
        self.include_score_checkbox = ctk.CTkCheckBox(extra_info_frame, text="Puan", variable=self.include_score_var, command=self.regenerate_code_if_selected)
        self.include_score_checkbox.grid(row=1, column=0, padx=2, pady=2, sticky="w")
        self.include_genres_checkbox = ctk.CTkCheckBox(extra_info_frame, text="Tür", variable=self.include_genres_var, command=self.regenerate_code_if_selected)
        self.include_genres_checkbox.grid(row=1, column=1, padx=2, pady=2, sticky="w")
        self.include_type_checkbox = ctk.CTkCheckBox(extra_info_frame, text="Tip", variable=self.include_type_var, command=self.regenerate_code_if_selected)
        self.include_type_checkbox.grid(row=1, column=2, padx=2, pady=2, sticky="w")
        self.include_year_checkbox = ctk.CTkCheckBox(extra_info_frame, text="Yıl", variable=self.include_year_var, command=self.regenerate_code_if_selected)
        self.include_year_checkbox.grid(row=2, column=0, padx=2, pady=2, sticky="w")
        self.include_image_tag_checkbox = ctk.CTkCheckBox(extra_info_frame, text="Resim [img]", variable=self.include_image_tag_var, command=self.regenerate_code_if_selected)
        self.include_image_tag_checkbox.grid(row=2, column=1, padx=2, pady=2, sticky="w")

    # -------------------------------------------------------------
    # SEKME 2: AKILLI MESAJ DÖNÜŞTÜRÜCÜ
    # -------------------------------------------------------------
    def setup_converter_tab(self):
        tab = self.tab_converter
        tab.grid_columnconfigure(0, weight=1)
        tab.grid_rowconfigure(1, weight=1)

        # Üst Ayarlar ve Eylem Çubuğu
        ctrl_frame = ctk.CTkFrame(tab)
        ctrl_frame.grid(row=0, column=0, padx=5, pady=5, sticky="ew")
        ctrl_frame.grid_columnconfigure(3, weight=1)

        self.converter_format_button = ctk.CTkSegmentedButton(
            ctrl_frame,
            values=["BBCode", "Markdown"],
            variable=self.output_format_var,
            command=self.sync_format_and_regenerate
        )
        self.converter_format_button.grid(row=0, column=0, padx=5, pady=5)

        opt_frame = ctk.CTkFrame(ctrl_frame, fg_color="transparent")
        opt_frame.grid(row=0, column=1, padx=5, pady=5)

        ctk.CTkCheckBox(opt_frame, text="Puan", variable=self.include_score_var, command=self.update_setting_from_widget).pack(side="left", padx=4)
        ctk.CTkCheckBox(opt_frame, text="Tür", variable=self.include_genres_var, command=self.update_setting_from_widget).pack(side="left", padx=4)
        ctk.CTkCheckBox(opt_frame, text="Yıl", variable=self.include_year_var, command=self.update_setting_from_widget).pack(side="left", padx=4)
        ctk.CTkCheckBox(opt_frame, text="Orijinal Başlığı Koru", variable=self.preserve_title_var, command=self.update_setting_from_widget).pack(side="left", padx=6)

        btn_box = ctk.CTkFrame(ctrl_frame, fg_color="transparent")
        btn_box.grid(row=0, column=4, padx=5, pady=5, sticky="e")

        self.convert_button = ctk.CTkButton(
            btn_box,
            text="✨ Mesajı Dönüştür",
            fg_color="#2E7D32",
            hover_color="#1B5E20",
            font=("Segoe UI", 11, "bold"),
            command=self.start_message_conversion
        )
        self.convert_button.pack(side="left", padx=4)

        self.clear_converter_btn = ctk.CTkButton(
            btn_box,
            text="Temizle",
            width=65,
            fg_color="#555555",
            hover_color="#444444",
            command=self.clear_converter_fields
        )
        self.clear_converter_btn.pack(side="left", padx=4)

        # Orta Bölüm: Yan Yana İki Metin Kutusu (Split View)
        split_frame = ctk.CTkFrame(tab, fg_color="transparent")
        split_frame.grid(row=1, column=0, padx=5, pady=5, sticky="nsew")
        split_frame.grid_columnconfigure(0, weight=1)
        split_frame.grid_columnconfigure(1, weight=1)
        split_frame.grid_rowconfigure(1, weight=1)

        # Sol: Girdi Kutusu
        left_box = ctk.CTkFrame(split_frame)
        left_box.grid(row=0, column=0, rowspan=2, padx=(0, 4), sticky="nsew")
        left_box.grid_columnconfigure(0, weight=1)
        left_box.grid_rowconfigure(1, weight=1)

        lbl_in_frame = ctk.CTkFrame(left_box, fg_color="transparent")
        lbl_in_frame.grid(row=0, column=0, padx=8, pady=(6, 2), sticky="ew")
        lbl_in_frame.grid_columnconfigure(0, weight=1)

        ctk.CTkLabel(lbl_in_frame, text="Orijinal Mesajınız (Forum / Discord Yazısı):", font=("Segoe UI", 11, "bold")).grid(row=0, column=0, sticky="w")
        sample_btn = ctk.CTkButton(lbl_in_frame, text="Örnek Doldur", width=75, height=22, font=("Segoe UI", 9), command=self.load_sample_message)
        sample_btn.grid(row=0, column=1, sticky="e")

        self.converter_input_textbox = ctk.CTkTextbox(left_box, font=("Segoe UI", 10), wrap="word")
        self.converter_input_textbox.grid(row=1, column=0, padx=8, pady=(0, 8), sticky="nsew")

        # Sağ: Çıktı Kutusu
        right_box = ctk.CTkFrame(split_frame)
        right_box.grid(row=0, column=1, rowspan=2, padx=(4, 0), sticky="nsew")
        right_box.grid_columnconfigure(0, weight=1)
        right_box.grid_rowconfigure(1, weight=1)

        lbl_out_frame = ctk.CTkFrame(right_box, fg_color="transparent")
        lbl_out_frame.grid(row=0, column=0, padx=8, pady=(6, 2), sticky="ew")
        lbl_out_frame.grid_columnconfigure(0, weight=1)

        ctk.CTkLabel(lbl_out_frame, text="Dönüştürülmüş Mesaj (Linkli Hali):", font=("Segoe UI", 11, "bold")).grid(row=0, column=0, sticky="w")
        self.converter_copy_btn = ctk.CTkButton(
            lbl_out_frame,
            text="📋 Panoya Kopyala",
            width=110,
            height=24,
            fg_color="#F57F17",
            hover_color="#E65100",
            font=("Segoe UI", 10, "bold"),
            command=self.copy_converter_output
        )
        self.converter_copy_btn.grid(row=0, column=1, sticky="e")

        self.converter_output_textbox = ctk.CTkTextbox(right_box, font=("Segoe UI", 10), wrap="word")
        self.converter_output_textbox.grid(row=1, column=0, padx=8, pady=(0, 8), sticky="nsew")

        # Alt İlerleme Çubuğu ve Bilgi
        prog_frame = ctk.CTkFrame(tab, fg_color="transparent")
        prog_frame.grid(row=2, column=0, padx=5, pady=(0, 5), sticky="ew")
        prog_frame.grid_columnconfigure(1, weight=1)

        self.converter_progressbar = ctk.CTkProgressBar(prog_frame, height=10)
        self.converter_progressbar.grid(row=0, column=0, columnspan=2, padx=5, pady=(2, 4), sticky="ew")
        self.converter_progressbar.set(0)

        self.converter_status_lbl = ctk.CTkLabel(prog_frame, text="Dönüştürmek istediğiniz metni yapıştırıp '✨ Mesajı Dönüştür' butonuna basın.", anchor="w")
        self.converter_status_lbl.grid(row=1, column=0, sticky="w", padx=5)

    # -------------------------------------------------------------
    # MESAJ DÖNÜŞTÜRÜCÜ METODLARI
    # -------------------------------------------------------------
    def start_message_conversion(self):
        if self.is_converting:
            return
        input_text = self.converter_input_textbox.get("1.0", "end-1c").strip()
        if not input_text:
            self.converter_status_lbl.configure(text="Lütfen dönüştürülecek bir mesaj girin veya yapıştırın.")
            return

        self.is_converting = True
        self.convert_button.configure(state="disabled", text="İşleniyor...")
        self.converter_progressbar.set(0)
        self.converter_status_lbl.configure(text="Mesaj analiz ediliyor ve animeler tespit ediliyor...")

        threading.Thread(target=self.process_message_conversion, args=(input_text,), daemon=True).start()

    def process_message_conversion(self, full_text):
        lines = full_text.splitlines()
        candidate_indices = []

        for idx, line in enumerate(lines):
            is_cand, prefix, content = is_candidate_line(line)
            if is_cand:
                candidate_indices.append((idx, prefix, content))

        total_candidates = len(candidate_indices)
        if total_candidates == 0:
            self.after(0, self.finish_message_conversion, full_text, 0, 0)
            return

        format_type = self.output_format_var.get()
        include_score = self.include_score_var.get()
        include_genres = self.include_genres_var.get()
        include_type = self.include_type_var.get()
        include_year = self.include_year_var.get()
        include_image = self.include_image_tag_var.get()
        preserve_title = self.preserve_title_var.get()

        converted_count = 0
        output_lines = list(lines)

        for step, (idx, prefix, content) in enumerate(candidate_indices, start=1):
            progress_ratio = step / total_candidates
            self.after(0, self.update_converter_progress, step, total_candidates, content, progress_ratio)

            match = search_best_anime_match(content)
            if match:
                data = dict(match)
                if preserve_title:
                    data['title'] = content
                formatted_link = format_code(
                    data,
                    format_type,
                    include_score,
                    include_genres,
                    include_type,
                    include_year,
                    include_image
                )
                output_lines[idx] = f"{prefix}{formatted_link}"
                converted_count += 1
            else:
                output_lines[idx] = lines[idx]

            time.sleep(0.2)

        result_text = "\n".join(output_lines)
        self.after(0, self.finish_message_conversion, result_text, converted_count, total_candidates)

    def update_converter_progress(self, current, total, anime_name, progress_ratio):
        self.converter_progressbar.set(progress_ratio)
        self.converter_status_lbl.configure(text=f"Aranıyor ({current}/{total}): '{anime_name}'...")

    def finish_message_conversion(self, result_text, converted_count, total_count):
        self.converter_output_textbox.delete("1.0", "end")
        self.converter_output_textbox.insert("1.0", result_text)
        self.converter_progressbar.set(1.0)
        self.convert_button.configure(state="normal", text="✨ Mesajı Dönüştür")
        self.is_converting = False

        if total_count == 0:
            msg = "Metin içinde dönüştürülecek anime başlığı bulunamadı."
        else:
            msg = f"✓ Tamamlandı! {converted_count}/{total_count} anime başarıyla linklendi."
        self.converter_status_lbl.configure(text=msg)
        self.update_status(msg, "success" if converted_count > 0 else "info")

    def copy_converter_output(self):
        text = self.converter_output_textbox.get("1.0", "end-1c").strip()
        if not text:
            self.update_status("Kopyalanacak dönüştürülmüş metin yok.", "warning")
            return
        try:
            if pyperclip:
                pyperclip.copy(text)
                self.update_status("Dönüştürülen mesaj panoya kopyalandı!", "success")
                return
            self.clipboard_clear()
            self.clipboard_append(text)
            self.update_idletasks()
            self.update_status("Dönüştürülen mesaj panoya kopyalandı! (tkinter)", "success")
        except Exception as e:
            self.update_status(f"Kopyalama hatası: {e}", "error")

    def clear_converter_fields(self):
        self.converter_input_textbox.delete("1.0", "end")
        self.converter_output_textbox.delete("1.0", "end")
        self.converter_progressbar.set(0)
        self.converter_status_lbl.configure(text="Temizlendi. Mesajınızı yapıştırıp dönüştürebilirsiniz.")

    def load_sample_message(self):
        sample = """Biraz geç oldu ama gene de bir şeyler yazayım. Üstte daha önceden atılanlardan bence önce izlemelisin dediklerimi bir araya toplayayım dedim. Sonrasında ise seveceğin klasik animelerden önereyim.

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
Mob Psycho 100"""
        self.converter_input_textbox.delete("1.0", "end")
        self.converter_input_textbox.insert("1.0", sample)
        self.converter_status_lbl.configure(text="Örnek mesaj yüklendi. Şimdi '✨ Mesajı Dönüştür' butonuna basın.")

    # -------------------------------------------------------------
    # GENEL YARDIMCI VE ARAMA METODLARI
    # -------------------------------------------------------------
    def sync_format_and_regenerate(self, *args):
        self.update_setting_from_widget()
        self.regenerate_code_if_selected()

    def toggle_theme(self):
        current_mode = ctk.get_appearance_mode()
        new_mode = "light" if current_mode.lower() == "dark" else "dark"
        ctk.set_appearance_mode(new_mode)
        self.settings["theme"] = new_mode
        self.update_status(f"Tema '{new_mode}' olarak değiştirildi.", "info")

    def update_setting_from_widget(self, *args):
        self.settings["limit"] = self.limit_var.get()
        self.settings["auto_copy"] = self.auto_copy_var.get()
        self.settings["output_format"] = self.output_format_var.get()
        self.settings["include_score"] = self.include_score_var.get()
        self.settings["include_genres"] = self.include_genres_var.get()
        self.settings["include_type"] = self.include_type_var.get()
        self.settings["include_year"] = self.include_year_var.get()
        self.settings["include_image_tag"] = self.include_image_tag_var.get()
        self.settings["preserve_original_title"] = self.preserve_title_var.get()

    def load_image_async(self, url, callback):
        def _load():
            try:
                headers = {"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36"}
                response = requests.get(url, headers=headers, stream=True, timeout=10)
                response.raise_for_status()
                image_data = response.content
                pil_image = Image.open(BytesIO(image_data))
                pil_image.thumbnail((250, 370))
                ctk_image = ctk.CTkImage(light_image=pil_image, dark_image=pil_image, size=pil_image.size)
                self.after(0, callback, ctk_image)
            except Exception as e:
                print(f"Resim yükleme hatası: {e}")
                self.after(0, callback, None)
        threading.Thread(target=_load, daemon=True).start()

    def start_search_thread(self, event=None):
        query = self.search_entry.get().strip()
        limit_str = self.limit_var.get().strip()
        if not query:
            self.update_status("Lütfen aranacak bir anime adı girin.", "warning")
            return
        try:
            limit = int(limit_str)
            limit = max(1, min(limit, 25))
        except ValueError:
            limit = 10
        self.limit_var.set(str(limit))
        self.settings["limit"] = str(limit)
        self.search_button.configure(state="disabled", text="...")
        self.search_entry.configure(state="disabled")
        self.results_listbox.delete(0, "end")
        self.clear_output_and_image()
        self.disable_result_actions()
        self.update_status(f"'{query}' aranıyor (limit: {limit})...")
        threading.Thread(target=self.search_anime, args=(query, limit), daemon=True).start()

    def search_anime(self, query, limit):
        providers = [
            ("Tenrai", fetch_from_tenrai),
            ("AniList", fetch_from_anilist),
            ("Jikan", fetch_from_jikan),
        ]
        results = None
        used_provider = None
        error_details = []

        for name, fetch_func in providers:
            try:
                results = fetch_func(query, limit)
                used_provider = name
                break
            except Exception as e:
                error_details.append(f"{name}: {e}")

        if results is not None:
            self.after(0, self.display_search_results, results, used_provider)
        else:
            last_err = error_details[-1] if error_details else "Bilinmeyen hata"
            self.after(0, self.show_search_error, f"Tüm API'ler başarısız oldu ({last_err})")

        self.after(0, self.enable_search_controls)

    def display_search_results(self, results, provider_name=None):
        self.results_listbox.delete(0, "end")
        self.search_results_data = results
        self.selected_anime_data = None
        self.disable_result_actions()
        if not results:
            self.update_status("Arama sonucu bulunamadı.", "info")
            return
        for anime in results:
            title = anime.get('title', '?')
            year = anime.get('year', '?')
            score = anime.get('score')
            display_text = f"{title} ({year}){' - ' + str(score) if score else ''}"
            self.results_listbox.insert("end", display_text)
        status_msg = f"{len(results)} sonuç bulundu."
        if provider_name and provider_name != "Tenrai":
            status_msg += f" (Kaynak: {provider_name})"
        self.update_status(f"{status_msg} Lütfen birini seçin.", "info")

    def show_search_error(self, error_message):
        self.update_status(f"Hata: {error_message}", "error")

    def enable_search_controls(self):
        self.search_button.configure(state="normal", text="Ara")
        self.search_entry.configure(state="normal")

    def add_to_batch_list(self):
        if not self.selected_anime_data:
            return
        anime_id = self.selected_anime_data.get('mal_id')
        if any(a.get('mal_id') == anime_id for a in self.batch_list_data):
            self.update_status("Bu anime zaten listede var.", "warning")
            return
        self.batch_list_data.append(self.selected_anime_data)
        title = self.selected_anime_data.get('title', '?')
        self.batch_listbox.insert("end", title)
        self.update_status(f"'{title}' listeye eklendi.", "success")

    def remove_from_batch_list(self):
        selected_indices = self.batch_listbox.curselection()
        if not selected_indices:
            return
        index = selected_indices[0]
        title = self.batch_list_data[index].get('title', '?')
        del self.batch_list_data[index]
        self.batch_listbox.delete(index)
        self.update_status(f"'{title}' listeden çıkarıldı.", "info")

    def copy_batch_list(self):
        if not self.batch_list_data:
            self.update_status("Liste boş!", "warning")
            return
        format_type = self.output_format_var.get()
        include_score = self.include_score_var.get()
        include_genres = self.include_genres_var.get()
        include_type = self.include_type_var.get()
        include_year = self.include_year_var.get()
        include_image = self.include_image_tag_var.get()
        codes = []
        for anime in self.batch_list_data:
            codes.append(format_code(anime, format_type, include_score, include_genres, include_type, include_year, include_image))
        full_text = "\n".join(codes)
        try:
            if pyperclip:
                pyperclip.copy(full_text)
                self.update_status(f"{len(codes)} anime kopyalandı!", "success")
                return
            self.clipboard_clear()
            self.clipboard_append(full_text)
            self.update_idletasks()
            self.update_status(f"{len(codes)} anime kopyalandı! (tkinter)", "success")
        except Exception as e:
            self.update_status(f"Kopyalama hatası: {e}", "error")

    def disable_result_actions(self):
        self.copy_button.configure(state="disabled")
        self.open_mal_search_button.configure(state="disabled")
        self.add_batch_button.configure(state="disabled")
        self.clear_output_and_image()

    def on_result_select(self, event=None):
        selected_indices = self.results_listbox.curselection()
        if not selected_indices:
            self.disable_result_actions()
            return
        selected_index = selected_indices[0]
        if 0 <= selected_index < len(self.search_results_data):
            self.selected_anime_data = self.search_results_data[selected_index]
            image_url = self.selected_anime_data.get('images', {}).get('jpg', {}).get('large_image_url')
            if not image_url:
                image_url = self.selected_anime_data.get('images', {}).get('jpg', {}).get('image_url')
            if not image_url:
                image_url = self.selected_anime_data.get('images', {}).get('jpg', {}).get('small_image_url')
            if image_url:
                self.update_status("Resim yükleniyor...", "info")
                self.load_image_async(image_url, self.update_image_label)
            else:
                self.clear_output_and_image(clear_image=True)
            self.generate_code_and_update_ui()
            self.copy_button.configure(state="normal")
            self.add_batch_button.configure(state="normal")
            if self.selected_anime_data.get('url'):
                self.open_mal_search_button.configure(state="normal")
        else:
            self.selected_anime_data = None
            self.disable_result_actions()

    def generate_code_and_update_ui(self, data=None):
        source_data = data if data is not None else self.selected_anime_data
        if not source_data:
            self.code_output_entry.delete("1.0", "end")
            return
        format_type = self.output_format_var.get()
        include_score = self.include_score_var.get()
        include_genres = self.include_genres_var.get()
        include_type = self.include_type_var.get()
        include_year = self.include_year_var.get()
        include_image = self.include_image_tag_var.get()
        self.update_setting_from_widget()
        generated_code = format_code(source_data, format_type, include_score, include_genres, include_type, include_year, include_image)
        self.code_output_entry.delete("1.0", "end")
        self.code_output_entry.insert("1.0", generated_code)
        if data is None:
            self.update_status("Kod oluşturuldu.", "success")
        if self.auto_copy_var.get() and generated_code and data is None:
            self.copy_to_clipboard()

    def regenerate_code_if_selected(self, *args):
        if self.selected_anime_data:
            self.generate_code_and_update_ui(self.selected_anime_data)
        else:
            self.code_output_entry.delete("1.0", "end")
            self.clear_output_and_image()

    def update_image_label(self, ctk_image):
        if ctk_image:
            self.image_label.configure(image=ctk_image)
            self.current_ctk_image = ctk_image
        else:
            self.image_label.configure(image=None)
            self.current_ctk_image = None

    def clear_output_and_image(self, clear_image=True, clear_output=True):
        if clear_image:
            self.image_label.configure(image=None)
            self.current_ctk_image = None
        if clear_output:
            self.code_output_entry.delete("1.0", "end")

    def copy_to_clipboard(self):
        code_to_copy = self.code_output_entry.get("1.0", "end-1c").strip()
        if not code_to_copy:
            self.update_status("Kopyalanacak kod yok.", "warning")
            return
        try:
            if pyperclip:
                pyperclip.copy(code_to_copy)
                self.update_status("Kod panoya kopyalandı!", "success")
                return
            self.clipboard_clear()
            self.clipboard_append(code_to_copy)
            self.update_idletasks()
            self.update_status("Kod panoya kopyalandı! (tkinter)", "success")
        except Exception as e:
            self.update_status(f"Panoya kopyalama hatası: {e}", "error")

    def open_mal_page_search(self):
        if self.selected_anime_data and self.selected_anime_data.get('url'):
            webbrowser.open(self.selected_anime_data['url'])
        else:
            self.update_status("Açılacak geçerli bir MAL URL'si bulunamadı.", "warning")

    def open_website(self, event=None):
        try:
            webbrowser.open("https://lexix.neocities.org")
            self.update_status("Web sitesi açılıyor...", "info")
        except Exception as e:
            self.update_status(f"Web sitesi açılamadı: {e}", "error")

    def update_status(self, message, level="info"):
        color_map = {
            "info": ("white", "black"),
            "success": ("#00E676", "#00C853"),
            "warning": ("#FFA726", "#FF9100"),
            "error": ("#FF5252", "#FF1744")
        }
        current_theme = ctk.get_appearance_mode().lower()
        text_color = color_map.get(level, ("white", "black"))[1 if current_theme == "light" else 0]
        self.status_label.configure(text=message, text_color=text_color)
        self.update_idletasks()

    def on_closing(self):
        self.settings["window_geometry"] = self.geometry()
        self.update_setting_from_widget()
        save_settings(self.settings)
        print("Ayarlar kaydedildi. Uygulama kapatılıyor.")
        self.destroy()

# --- Uygulamayı Başlatma ---
if __name__ == "__main__":
    if platform.system() == "Windows":
        os.system("chcp 65001 > nul")
    current_settings = load_settings()
    app = AnimeBBCodeApp(current_settings)
    app.mainloop()
