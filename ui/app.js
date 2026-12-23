'use strict';

// ============================================================================
// IPC Bridge (Native Rust WebView2 IPC + Browser Preview Fallback)
// ============================================================================
const pendingCalls = new Map();
let ipcSeq = 1;

window.__onRustResponse = function (env) {
  const entry = pendingCalls.get(env.id);
  if (!entry) return;
  pendingCalls.delete(env.id);
  if (env.ok) entry.resolve(env.data);
  else entry.reject(new Error(typeof env.data === 'string' ? env.data : 'İşlem başarısız'));
};

const eventListeners = new Map();
window.__onRustEvent = function (env) {
  const fns = eventListeners.get(env.name);
  if (!fns) return;
  for (const fn of fns) fn(env.payload);
};

function onRustEvent(name, fn) {
  if (!eventListeners.has(name)) eventListeners.set(name, []);
  eventListeners.get(name).push(fn);
}

function invoke(cmd, payload = {}) {
  if (window.ipc && typeof window.ipc.postMessage === 'function') {
    return new Promise((resolve, reject) => {
      const id = ipcSeq++;
      pendingCalls.set(id, { resolve, reject });
      window.ipc.postMessage(JSON.stringify({ id, cmd, payload }));
    });
  }
  return previewShim(cmd, payload);
}

// ============================================================================
// Application State
// ============================================================================
const state = {
  view: 'converter',
  settings: {
    theme: 'dark',
    limit: 12,
    auto_copy: true,
    output_format: 'BBCode',
    include_score: false,
    include_genres: false,
    include_type: false,
    include_year: false,
    include_episodes: false,
    include_image_tag: false,
    preserve_original_title: true,
    batch_list_style: 'plain',
    custom_template: "[b][URL='{url}']{title}[/URL][/b] — {score}",
    inline_brackets: true,
    window_geometry: '1260x780',
  },
  // Converter
  converting: false,
  originalText: '',
  proofs: [],
  proofFilter: 'all',
  // Search & Batch
  searchResults: [],
  selectedAnime: null,
  selectedIndex: -1,
  lastSearchQuery: '',
  batchList: [],
  // History & Cache
  history: [],
  cacheStats: { query_entries: 0, history_entries: 0, cache_file_bytes: 0 },
};

const SAMPLE_MESSAGE = `Biraz geç oldu ama gene de bir şeyler yazayım. Üstte daha önceden atılanlardan bence önce izlemelisin dediklerimi bir araya toplayayım dedim. Sonrasında ise seveceğin klasik animelerden önereyim.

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
Mob Psycho 100`;

const PREVIEW_ANIME = {
  mal_id: 9253,
  title: 'Steins;Gate',
  url: 'https://myanimelist.net/anime/9253',
  score: 9.07,
  year: 2011,
  type: 'TV',
  episodes: 24,
  genres: ['Drama', 'Sci-Fi', 'Thriller'],
  image_url: 'https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx9253-7pdcVzQSkPFm.jpg',
};

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => Array.from(document.querySelectorAll(sel));

let toastTimer = null;
function showToast(text, level = 'info', duration = 3200) {
  const el = $('#global-toast');
  const txt = $('#global-toast-text');
  el.dataset.level = level;
  txt.textContent = text;
  clearTimeout(toastTimer);
  if (duration > 0) {
    toastTimer = setTimeout(() => {
      el.dataset.level = 'info';
      txt.textContent = 'Hazır';
    }, duration);
  }
}

function coverProxyUrl(url) {
  if (!url) return '';
  if (window.ipc && typeof window.ipc.postMessage === 'function') {
    return `/cover?url=${encodeURIComponent(url)}`;
  }
  return url;
}

function escapeHtml(str) {
  return String(str ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function formatScore(val) {
  if (val === null || val === undefined) return '';
  return Number(val).toFixed(2).replace(/\.?0+$/, '');
}

function formatRelativeTime(unixSecs) {
  if (!unixSecs) return '';
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - unixSecs);
  if (diff < 60) return 'az önce';
  if (diff < 3600) return `${Math.floor(diff / 60)} dk önce`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} sa önce`;
  return `${Math.floor(diff / 86400)} gün önce`;
}

// ============================================================================
// Settings Sync & Theme
// ============================================================================
function applyTheme(theme) {
  const mode = theme === 'light' ? 'light' : 'dark';
  document.documentElement.dataset.theme = mode;
  const sun = $('#theme-icon-sun');
  const moon = $('#theme-icon-moon');
  const label = $('#theme-toggle-label');
  if (mode === 'dark') {
    sun.classList.remove('is-hidden');
    moon.classList.add('is-hidden');
    label.textContent = 'Washi Açık';
  } else {
    sun.classList.add('is-hidden');
    moon.classList.remove('is-hidden');
    label.textContent = 'Sumi Koyu';
  }
}

function syncUiFromSettings() {
  const s = state.settings;
  applyTheme(s.theme);

  $$('#format-segmented .seg-btn').forEach((btn) => {
    const active = btn.dataset.format === s.output_format;
    btn.classList.toggle('is-active', active);
    btn.setAttribute('aria-checked', String(active));
  });
  $('#conv-format-tag').textContent = s.output_format === 'Custom' ? 'Özel' : s.output_format === 'Plain' ? 'Düz' : s.output_format;

  $$('#meta-toggles .chip-toggle').forEach((chip) => {
    const key = chip.dataset.setting;
    chip.setAttribute('aria-pressed', String(Boolean(s[key])));
  });

  $('#preserve-title-chk').checked = Boolean(s.preserve_original_title);
  $('#set-preserve-title').checked = Boolean(s.preserve_original_title);
  $('#auto-copy-chk').checked = Boolean(s.auto_copy);
  $('#set-auto-copy').checked = Boolean(s.auto_copy);
  $('#set-inline-brackets').checked = Boolean(s.inline_brackets);
  $('#search-limit').value = String(s.limit || 12);
  $('#custom-template-input').value = s.custom_template || '';

  $$('#batch-style-seg .seg-btn').forEach((btn) => {
    const active = btn.dataset.style === s.batch_list_style;
    btn.classList.toggle('is-active', active);
    btn.setAttribute('aria-checked', String(active));
  });

  updateTemplatePreview();
}

let saveTimer = null;
function commitSettings(immediate = false) {
  const doSave = async () => {
    try {
      await invoke('save_settings', state.settings);
    } catch (err) {
      showToast(err.message, 'error');
    }
  };
  clearTimeout(saveTimer);
  if (immediate) doSave();
  else saveTimer = setTimeout(doSave, 200);
}

async function onOutputOptionsChanged() {
  syncUiFromSettings();
  commitSettings();
  if (state.proofs.length > 0 && state.originalText) {
    await rerenderConvertedOutput();
  }
  if (state.selectedAnime) {
    await updateSingleCodePreview(false);
  }
}

// ============================================================================
// Navigation
// ============================================================================
function switchView(viewName) {
  state.view = viewName;
  $$('.nav-item').forEach((btn) => {
    const active = btn.dataset.view === viewName;
    btn.classList.toggle('is-active', active);
    btn.setAttribute('aria-selected', String(active));
  });
  $$('.view').forEach((sec) => {
    sec.classList.toggle('is-active', sec.id === `view-${viewName}`);
  });
  if (viewName === 'search') {
    setTimeout(() => $('#search-input').focus(), 20);
  }
}

function updateBadges() {
  const batchBadge = $('#nav-batch-count');
  const batchCount = state.batchList.length;
  batchBadge.textContent = String(batchCount);
  batchBadge.hidden = batchCount === 0;
  $('#batch-count-chip').textContent = String(batchCount);
  $('#btn-copy-batch').disabled = batchCount === 0;
  $('#btn-clear-batch').disabled = batchCount === 0;

  const histBadge = $('#nav-history-count');
  const histCount = state.history.length;
  histBadge.textContent = String(histCount);
  histBadge.hidden = histCount === 0;

  const qCount = state.cacheStats.query_entries || 0;
  $('#rail-cache-count').textContent = `${qCount} kayıt`;
  const kb = ((state.cacheStats.cache_file_bytes || 0) / 1024).toFixed(1);
  $('#history-stats-pill').textContent = `${histCount} geçmiş · ${qCount} önbellek (${kb} KB)`;
}

// ============================================================================
// View 1: Smart Message Converter + Interactive Proof Inspector
// ============================================================================
function updateInputStats() {
  const val = $('#conv-input').value;
  const lines = val ? val.split(/\r?\n/).length : 0;
  $('#input-stats').textContent = `${lines} satır`;
}

function setConverterRunning(running) {
  state.converting = running;
  const btn = $('#btn-convert');
  const lbl = $('#btn-convert-label');
  const rail = $('#conv-progress-rail');
  btn.classList.toggle('is-cancelling', running);
  lbl.textContent = running ? 'İptal Et' : 'Mesajı Dönüştür';
  rail.hidden = !running;
  if (!running) {
    $('#conv-progress-fill').style.width = '0%';
  }
}

async function runMessageConversion() {
  if (state.converting) {
    await invoke('cancel_conversion');
    showToast('Dönüştürme iptal ediliyor...', 'warning');
    return;
  }

  const text = $('#conv-input').value;
  if (!text.trim()) {
    showToast('Önce dönüştürülecek bir mesaj yapıştırın.', 'warning');
    $('#conv-input').focus();
    return;
  }

  setConverterRunning(true);
  $('#conv-progress-fill').style.width = '6%';
  $('#proof-inspector').classList.remove('is-empty');
  $('#proof-live-status').textContent = 'Satırlar analiz ediliyor...';
  $('#proof-controls').hidden = true;
  $('#proof-list').innerHTML = `
    <div class="skeleton-row"></div>
    <div class="skeleton-row"></div>
    <div class="skeleton-row"></div>
  `;

  try {
    const res = await invoke('convert_message', { text, settings: state.settings });
    state.originalText = res.original_text;
    state.proofs = res.proofs || [];

    $('#conv-output').value = res.output_text || '';
    $('#conv-empty-state').hidden = Boolean(res.output_text);
    $('#btn-copy-converted').disabled = !res.output_text;

    const pill = $('#conv-summary-pill');
    if (res.total_candidates === 0) {
      pill.textContent = 'Anime adayı bulunamadı';
      pill.hidden = false;
      $('#proof-inspector').classList.add('is-empty');
      $('#proof-live-status').textContent = 'Metinde anime başlığı adayı tespit edilmedi. Paragraf içinde [[Anime Adı]] kullanabilirsiniz.';
      $('#proof-controls').hidden = true;
      $('#proof-list').innerHTML = '';
      showToast('Dönüştürülecek anime başlığı bulunamadı.', 'info');
    } else {
      const sec = (res.elapsed_ms / 1000).toFixed(2);
      const cachePart = res.cache_hits > 0 ? ` · ${res.cache_hits} önbellek` : '';
      pill.textContent = `${res.matched_count}/${res.total_candidates} eşleşti${cachePart} · ${sec}sn`;
      pill.hidden = false;
      $('#proof-live-status').textContent = res.cancelled
        ? 'İşlem iptal edildi; tamamlanan eşleşmeler aşağıda listelendi.'
        : 'Herhangi bir satırda farklı sezon/OVA seçmek için açılır listeyi kullanın.';
      renderProofInspector();
      showToast(`${res.matched_count} anime bağlantıya dönüştürüldü.`, res.matched_count > 0 ? 'success' : 'warning');
    }
  } catch (err) {
    showToast(`Dönüştürme hatası: ${err.message}`, 'error', 5000);
    $('#proof-list').innerHTML = '';
  } finally {
    setConverterRunning(false);
  }
}

async function rerenderConvertedOutput() {
  if (!state.originalText || state.proofs.length === 0) return;
  try {
    const res = await invoke('render_converted', {
      original_text: state.originalText,
      proofs: state.proofs,
      settings: state.settings,
    });
    $('#conv-output').value = res.output_text;
    $('#conv-empty-state').hidden = !res.output_text;
    $('#btn-copy-converted').disabled = !res.output_text;
  } catch (err) {
    showToast(err.message, 'error');
  }
}

function renderProofInspector() {
  const inspector = $('#proof-inspector');
  const list = $('#proof-list');
  const controls = $('#proof-controls');
  if (state.proofs.length === 0) {
    inspector.classList.add('is-empty');
    controls.hidden = true;
    list.innerHTML = '';
    return;
  }

  inspector.classList.remove('is-empty');
  controls.hidden = false;
  const attentionCount = state.proofs.filter((p) => !p.matched || p.confidence < 0.85).length;
  $('#pf-all-count').textContent = String(state.proofs.length);
  $('#pf-attn-count').textContent = String(attentionCount);

  const visible = state.proofFilter === 'attention'
    ? state.proofs.filter((p) => !p.matched || p.confidence < 0.85)
    : state.proofs;

  if (visible.length === 0) {
    list.innerHTML = `<div class="pane-empty pane-empty-compact"><p class="empty-desc">Düşük güvenli veya eşleşmeyen satır yok — tüm eşleşmeler yüksek doğrulukta.</p></div>`;
    return;
  }

  list.innerHTML = visible.map((p) => {
    const selected = p.candidates[p.selected_index];
    const confPct = Math.round((selected ? selected.confidence : p.confidence) * 100);
    const confClass = !p.matched ? 'conf-low' : confPct >= 88 ? 'conf-high' : 'conf-mid';
    const confLabel = !p.matched ? 'Yok' : `%${confPct}`;
    const lineTag = `L${String(p.line_number).padStart(2, '0')}`;

    let selectorHtml = '';
    if (p.candidates && p.candidates.length > 0) {
      const opts = p.candidates.map((c, idx) => {
        const meta = [c.anime.type, c.anime.year, c.anime.score ? `★${formatScore(c.anime.score)}` : null]
          .filter(Boolean)
          .join(' · ');
        const label = meta ? `${c.anime.title} (${meta})` : c.anime.title;
        return `<option value="${idx}" ${idx === p.selected_index ? 'selected' : ''}>${escapeHtml(label)}</option>`;
      }).join('');
      selectorHtml = `<select class="proof-select" data-proof-select="${p.id}" ${p.skipped ? 'disabled' : ''}>${opts}</select>`;
    } else {
      selectorHtml = `<span class="proof-miss">Uygun katalog kaydı bulunamadı</span>`;
    }

    const malUrl = selected?.anime?.url || '';
    const srcText = p.from_cache ? 'Önbellek' : (selected?.anime?.provider || '—');

    return `
      <div class="proof-row ${p.skipped ? 'is-skipped' : ''}" data-proof-id="${p.id}">
        <span class="proof-line mono">${lineTag}</span>
        <span class="proof-query" title="${escapeHtml(p.original_query)}">${escapeHtml(p.original_query)}</span>
        <div>${selectorHtml}</div>
        <span class="conf-badge mono ${confClass}">${confLabel}</span>
        <span class="src-badge">${escapeHtml(srcText)}</span>
        <div class="proof-actions">
          <button type="button" class="btn-icon-xs" data-proof-open="${escapeHtml(malUrl)}" title="MAL'da aç" ${malUrl ? '' : 'disabled'}>
            <svg class="ico ico-xs" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
              <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>
              <polyline points="15 3 21 3 21 9"/>
              <line x1="10" y1="14" x2="21" y2="3"/>
            </svg>
          </button>
          <button type="button" class="btn btn-ghost btn-xs" data-proof-skip="${p.id}" title="${p.skipped ? 'Yeniden etkinleştir' : 'Orijinal metne döndür'}">
            ${p.skipped ? 'Geri Al' : 'Atla'}
          </button>
        </div>
      </div>
    `;
  }).join('');
}

// ============================================================================
// View 2: Search & Reorderable Batch Folio
// ============================================================================
async function performSearch(forceRefresh = false) {
  const query = $('#search-input').value.trim();
  const limit = Number($('#search-limit').value) || 12;
  if (!query) {
    showToast('Aranacak bir anime adı yazın.', 'warning');
    return;
  }

  state.settings.limit = limit;
  state.lastSearchQuery = query;
  commitSettings();

  const btn = $('#btn-search');
  btn.disabled = true;
  btn.textContent = '...';
  $('#search-provider-pill').hidden = true;
  $('#btn-search-refresh').hidden = true;

  $('#search-results-list').innerHTML = Array.from({ length: 6 }, () => `<div class="skeleton-row"></div>`).join('');

  try {
    const res = await invoke('search', { query, limit, force_refresh: forceRefresh });
    state.searchResults = res.results || [];
    state.selectedIndex = -1;

    const pill = $('#search-provider-pill');
    const cacheTag = res.from_cache ? 'Önbellek · ' : '';
    pill.textContent = `${cacheTag}${res.provider} · ${res.elapsed_ms}ms`;
    pill.hidden = false;
    $('#btn-search-refresh').hidden = false;

    renderSearchResults();
    if (state.searchResults.length > 0) {
      selectSearchResult(0);
      showToast(`${state.searchResults.length} sonuç bulundu.`, 'info');
    } else {
      showToast('Arama sonucu bulunamadı.', 'warning');
    }
  } catch (err) {
    $('#search-results-list').innerHTML = `
      <div class="error-banner">
        <span class="error-banner-title">Arama tamamlanamadı</span>
        <span class="error-banner-msg">${escapeHtml(err.message)}</span>
        <div><button type="button" class="btn btn-secondary btn-sm" id="btn-retry-search">Tekrar Dene</button></div>
      </div>
    `;
    const retry = $('#btn-retry-search');
    if (retry) retry.addEventListener('click', () => performSearch(true));
    showToast('Arama sırasında ağ hatası oluştu.', 'error');
  } finally {
    btn.disabled = false;
    btn.textContent = 'Ara';
  }
}

function renderThumbHtml(anime) {
  const imgSrc = coverProxyUrl(anime.image_url);
  const initial = escapeHtml((anime.title || '?').trim().slice(0, 2).toUpperCase());
  if (!imgSrc) {
    return `<div class="result-thumb-wrap"><span class="result-thumb-mono mono">${initial}</span></div>`;
  }
  return `<div class="result-thumb-wrap"><img class="result-thumb" src="${escapeHtml(imgSrc)}" alt="" loading="lazy" onerror="this.replaceWith(Object.assign(document.createElement('span'),{className:'result-thumb-mono mono',textContent:'${initial}'}))" /></div>`;
}

function renderSearchResults() {
  const list = $('#search-results-list');
  if (state.searchResults.length === 0) {
    list.innerHTML = `<div class="pane-empty pane-empty-compact"><p class="empty-title">Sonuç bulunamadı</p><p class="empty-desc">Farklı bir yazım veya Romaji/İngilizce ad deneyin.</p></div>`;
    return;
  }

  list.innerHTML = state.searchResults.map((anime, idx) => {
    const altTitle = anime.title_english && anime.title_english !== anime.title ? anime.title_english : null;
    const meta = [anime.type, anime.year, anime.episodes ? `${anime.episodes} blm` : null, altTitle]
      .filter(Boolean)
      .join(' · ');
    return `
      <div class="result-item ${idx === state.selectedIndex ? 'is-selected' : ''}" role="option" aria-selected="${idx === state.selectedIndex}" data-res-idx="${idx}">
        ${renderThumbHtml(anime)}
        <div class="result-main">
          <span class="result-title">${escapeHtml(anime.title)}</span>
          <span class="result-meta">${escapeHtml(meta || '—')}</span>
        </div>
        <span class="result-score mono">${anime.score ? formatScore(anime.score) : '—'}</span>
        <button type="button" class="btn-icon-xs result-quick-add" data-quick-add="${idx}" title="Toplu listeye ekle">
          <svg class="ico ico-xs" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
            <line x1="12" y1="5" x2="12" y2="19"/>
            <line x1="5" y1="12" x2="19" y2="12"/>
          </svg>
        </button>
      </div>
    `;
  }).join('');
}

async function selectSearchResult(idx) {
  const anime = state.searchResults[idx];
  if (!anime) return;
  state.selectedIndex = idx;
  state.selectedAnime = anime;

  $$('#search-results-list .result-item').forEach((el, i) => {
    const sel = i === idx;
    el.classList.toggle('is-selected', sel);
    el.setAttribute('aria-selected', String(sel));
  });

  renderCatalogDetail(anime);
  await updateSingleCodePreview(state.settings.auto_copy);

  try {
    const histRes = await invoke('record_history', { anime, source: 'search' });
    if (histRes.history) {
      state.history = histRes.history;
      state.cacheStats = histRes.cache_stats || state.cacheStats;
      updateBadges();
      renderHistoryList();
    }
  } catch (_) {}
}

function renderCatalogDetail(anime) {
  $('#catalog-empty').hidden = true;
  $('#catalog-content').hidden = false;

  $('#detail-title').textContent = anime.title;

  const scoreEl = $('#detail-score');
  const scoreValEl = $('#detail-score-val');
  if (anime.score) {
    scoreValEl.textContent = formatScore(anime.score);
    scoreEl.hidden = false;
  } else {
    scoreEl.hidden = true;
  }

  const alt = anime.title_english && anime.title_english !== anime.title
    ? anime.title_english
    : (anime.title_romaji && anime.title_romaji !== anime.title ? anime.title_romaji : '');
  const subEl = $('#detail-subtitle');
  subEl.textContent = alt;
  subEl.hidden = !alt;

  const metaParts = [
    anime.type,
    anime.year,
    anime.episodes ? `${anime.episodes} bölüm` : null,
    anime.mal_id ? `MAL #${anime.mal_id}` : null,
  ].filter(Boolean);
  $('#detail-meta-line').textContent = metaParts.join(' · ');

  $('#detail-genres').innerHTML = (anime.genres || [])
    .slice(0, 6)
    .map((g) => `<span class="genre-chip">${escapeHtml(g)}</span>`)
    .join('');

  const img = $('#detail-poster');
  const fallback = $('#detail-poster-fallback');
  if (anime.image_url) {
    fallback.hidden = true;
    img.hidden = false;
    img.src = coverProxyUrl(anime.image_url);
    img.onerror = () => {
      img.hidden = true;
      fallback.hidden = false;
    };
  } else {
    img.hidden = true;
    fallback.hidden = false;
  }
}

async function updateSingleCodePreview(triggerAutoCopy) {
  if (!state.selectedAnime) return;
  try {
    const res = await invoke('format_single', {
      anime: state.selectedAnime,
      settings: state.settings,
    });
    $('#single-code-output').value = res.code || '';
    if (triggerAutoCopy && res.code) {
      await copyToClipboard(res.code, 'Kod otomatik kopyalandı.');
    }
  } catch (err) {
    showToast(err.message, 'error');
  }
}

function addToBatch(anime) {
  if (!anime) return;
  if (state.batchList.some((a) => a.mal_id === anime.mal_id)) {
    showToast(`'${anime.title}' zaten listede.`, 'warning');
    return;
  }
  state.batchList.push(anime);
  renderBatchList();
  updateBadges();
  showToast(`'${anime.title}' listeye eklendi.`, 'success');
}

function renderBatchList() {
  const list = $('#batch-list');
  if (state.batchList.length === 0) {
    list.innerHTML = `<div class="pane-empty pane-empty-compact"><p class="empty-desc">Öneri listesi oluşturmak için soldan anime ekleyin. Kopyalandığında aralarında ekstra boş satır olmadan alt alta sıralanır.</p></div>`;
    return;
  }

  list.innerHTML = state.batchList.map((anime, idx) => `
    <div class="batch-row">
      <span class="batch-idx mono">${idx + 1}</span>
      <span class="batch-row-title" title="${escapeHtml(anime.title)}">${escapeHtml(anime.title)}</span>
      <div class="batch-row-actions">
        <button type="button" class="btn-icon-xs" data-batch-up="${idx}" title="Yukarı taşı" ${idx === 0 ? 'disabled' : ''}>
          <svg class="ico ico-xs" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><polyline points="18 15 12 9 6 15"/></svg>
        </button>
        <button type="button" class="btn-icon-xs" data-batch-down="${idx}" title="Aşağı taşı" ${idx === state.batchList.length - 1 ? 'disabled' : ''}>
          <svg class="ico ico-xs" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><polyline points="6 9 12 15 18 9"/></svg>
        </button>
        <button type="button" class="btn-icon-xs" data-batch-del="${idx}" title="Listeden çıkar">
          <svg class="ico ico-xs" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>
        </button>
      </div>
    </div>
  `).join('');
}

// ============================================================================
// View 3: History & Cache
// ============================================================================
function renderHistoryList() {
  const list = $('#history-list');
  const filter = ($('#history-filter').value || '').trim().toLowerCase();
  const rows = filter
    ? state.history.filter((h) => h.anime.title.toLowerCase().includes(filter))
    : state.history;

  if (rows.length === 0) {
    list.innerHTML = `
      <div class="pane-empty pane-empty-compact">
        <p class="empty-title">${filter ? 'Filtreye uygun kayıt yok' : 'Henüz geçmiş kaydı yok'}</p>
        <p class="empty-desc">Arama yaptığınız veya Mesaj Dönüştürücü ile bağladığınız animeler burada toplanır.</p>
      </div>`;
    return;
  }

  list.innerHTML = rows.map((entry) => {
    const a = entry.anime;
    const srcLabel = entry.source === 'converter' ? 'Dönüştürücü' : 'Arama';
    const meta = [a.type, a.year].filter(Boolean).join(' · ') || '—';
    return `
      <div class="history-row">
        ${renderThumbHtml(a)}
        <div class="result-main">
          <span class="result-title">${escapeHtml(a.title)}</span>
          <span class="result-meta mono">${escapeHtml(meta)} · MAL #${a.mal_id}</span>
        </div>
        <span class="src-badge">${srcLabel}</span>
        <span class="counter mono">${escapeHtml(formatRelativeTime(entry.timestamp))}</span>
        <span class="result-score mono">${a.score ? formatScore(a.score) : '—'}</span>
        <div class="history-actions">
          <button type="button" class="btn btn-secondary btn-xs" data-hist-copy="${a.mal_id}">Kopyala</button>
          <button type="button" class="btn btn-ghost btn-xs" data-hist-add="${a.mal_id}">+ Liste</button>
          <button type="button" class="btn-icon-xs" data-hist-del="${a.mal_id}" title="Geçmişten sil">
            <svg class="ico ico-xs" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>
          </button>
        </div>
      </div>
    `;
  }).join('');
}

// ============================================================================
// View 4: Custom Template Studio
// ============================================================================
async function updateTemplatePreview() {
  const tempSettings = { ...state.settings, output_format: 'Custom' };
  try {
    const res = await invoke('format_single', {
      anime: PREVIEW_ANIME,
      settings: tempSettings,
    });
    $('#template-live-preview').textContent = res.code || '';
  } catch (_) {}
}

// ============================================================================
// Clipboard Helper with Visual Button Feedback
// ============================================================================
async function copyToClipboard(text, successMsg, feedbackBtn = null, feedbackLabelEl = null) {
  if (!text || !text.trim()) {
    showToast('Kopyalanacak içerik yok.', 'warning');
    return;
  }
  try {
    await invoke('copy_text', { text });
    showToast(successMsg || 'Panoya kopyalandı.', 'success');
    if (feedbackBtn && feedbackLabelEl) {
      const orig = feedbackLabelEl.textContent;
      feedbackBtn.classList.add('is-copied');
      feedbackLabelEl.textContent = 'Kopyalandı';
      setTimeout(() => {
        feedbackBtn.classList.remove('is-copied');
        feedbackLabelEl.textContent = orig;
      }, 1600);
    }
  } catch (err) {
    showToast(err.message, 'error');
  }
}

// ============================================================================
// Wire Events & Bootstrap
// ============================================================================
function bindEvents() {
  // Navigation
  $$('.nav-item').forEach((btn) => {
    btn.addEventListener('click', () => switchView(btn.dataset.view));
  });

  // Theme toggle
  $('#theme-toggle-btn').addEventListener('click', () => {
    state.settings.theme = state.settings.theme === 'dark' ? 'light' : 'dark';
    applyTheme(state.settings.theme);
    commitSettings(true);
    showToast(state.settings.theme === 'dark' ? 'Sumi Koyu tema etkin.' : 'Washi Açık tema etkin.', 'info');
  });

  // External website link
  $('#open-site-btn').addEventListener('click', () => {
    invoke('open_url', { url: 'https://lexix.neocities.org' }).catch((e) => showToast(e.message, 'error'));
  });

  // Universal Format Segmented Control
  $$('#format-segmented .seg-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.settings.output_format = btn.dataset.format;
      onOutputOptionsChanged();
    });
  });

  // Universal Metadata Chips
  $$('#meta-toggles .chip-toggle').forEach((chip) => {
    chip.addEventListener('click', () => {
      const key = chip.dataset.setting;
      state.settings[key] = !state.settings[key];
      onOutputOptionsChanged();
    });
  });

  // Converter controls
  $('#conv-input').addEventListener('input', updateInputStats);
  $('#btn-convert').addEventListener('click', runMessageConversion);

  $('#btn-load-sample').addEventListener('click', () => {
    $('#conv-input').value = SAMPLE_MESSAGE;
    updateInputStats();
    showToast('13 animelik örnek mesaj yüklendi.', 'info');
  });

  $('#btn-clear-converter').addEventListener('click', () => {
    $('#conv-input').value = '';
    $('#conv-output').value = '';
    $('#conv-empty-state').hidden = false;
    $('#btn-copy-converted').disabled = true;
    $('#conv-summary-pill').hidden = true;
    state.originalText = '';
    state.proofs = [];
    renderProofInspector();
    $('#proof-live-status').textContent = 'Dönüştürme sonrası her anime başlığını burada doğrulayıp tek tıkla alternatif seçebilirsiniz.';
    updateInputStats();
  });

  $('#btn-copy-converted').addEventListener('click', () => {
    copyToClipboard(
      $('#conv-output').value,
      'Dönüştürülen mesaj panoya kopyalandı.',
      $('#btn-copy-converted'),
      $('#btn-copy-converted-label')
    );
  });

  $('#preserve-title-chk').addEventListener('change', (e) => {
    state.settings.preserve_original_title = e.target.checked;
    onOutputOptionsChanged();
  });

  // Proof Inspector interactions (delegated)
  $$('[data-proof-filter]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.proofFilter = btn.dataset.proofFilter;
      $$('[data-proof-filter]').forEach((b) => b.classList.toggle('is-active', b === btn));
      renderProofInspector();
    });
  });

  $('#btn-toggle-inspector-size').addEventListener('click', () => {
    $('#proof-inspector').classList.toggle('is-expanded');
  });

  $('#proof-list').addEventListener('change', (e) => {
    const sel = e.target.closest('[data-proof-select]');
    if (!sel) return;
    const id = Number(sel.dataset.proofSelect);
    const proof = state.proofs.find((p) => p.id === id);
    if (!proof) return;
    proof.selected_index = Number(sel.value);
    proof.matched = true;
    proof.skipped = false;
    renderProofInspector();
    rerenderConvertedOutput();
  });

  $('#proof-list').addEventListener('click', (e) => {
    const openBtn = e.target.closest('[data-proof-open]');
    if (openBtn && openBtn.dataset.proofOpen) {
      invoke('open_url', { url: openBtn.dataset.proofOpen }).catch((err) => showToast(err.message, 'error'));
      return;
    }
    const skipBtn = e.target.closest('[data-proof-skip]');
    if (skipBtn) {
      const id = Number(skipBtn.dataset.proofSkip);
      const proof = state.proofs.find((p) => p.id === id);
      if (!proof) return;
      proof.skipped = !proof.skipped;
      renderProofInspector();
      rerenderConvertedOutput();
    }
  });

  // Search view
  $('#search-form').addEventListener('submit', (e) => {
    e.preventDefault();
    performSearch(false);
  });

  $('#btn-search-refresh').addEventListener('click', () => {
    if (state.lastSearchQuery) {
      $('#search-input').value = state.lastSearchQuery;
      performSearch(true);
    }
  });

  $('#search-results-list').addEventListener('click', (e) => {
    const addBtn = e.target.closest('[data-quick-add]');
    if (addBtn) {
      e.stopPropagation();
      const idx = Number(addBtn.dataset.quickAdd);
      addToBatch(state.searchResults[idx]);
      return;
    }
    const row = e.target.closest('[data-res-idx]');
    if (row) {
      selectSearchResult(Number(row.dataset.resIdx));
    }
  });

  $('#btn-add-batch').addEventListener('click', () => addToBatch(state.selectedAnime));
  $('#btn-open-mal').addEventListener('click', () => {
    if (state.selectedAnime?.url) {
      invoke('open_url', { url: state.selectedAnime.url }).catch((err) => showToast(err.message, 'error'));
    }
  });
  $('#btn-copy-single').addEventListener('click', () => {
    copyToClipboard($('#single-code-output').value, 'Kod panoya kopyalandı.');
  });

  $('#auto-copy-chk').addEventListener('change', (e) => {
    state.settings.auto_copy = e.target.checked;
    $('#set-auto-copy').checked = e.target.checked;
    commitSettings();
  });

  // Batch Folio controls
  $$('#batch-style-seg .seg-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.settings.batch_list_style = btn.dataset.style;
      syncUiFromSettings();
      commitSettings();
    });
  });

  $('#btn-clear-batch').addEventListener('click', () => {
    state.batchList = [];
    renderBatchList();
    updateBadges();
    showToast('Toplu liste temizlendi.', 'info');
  });

  $('#btn-copy-batch').addEventListener('click', async () => {
    if (state.batchList.length === 0) return;
    try {
      const res = await invoke('format_batch', {
        items: state.batchList,
        settings: state.settings,
      });
      await copyToClipboard(res.text, `${state.batchList.length} anime alt alta kopyalandı.`);
    } catch (err) {
      showToast(err.message, 'error');
    }
  });

  $('#batch-list').addEventListener('click', (e) => {
    const up = e.target.closest('[data-batch-up]');
    if (up) {
      const i = Number(up.dataset.batchUp);
      if (i > 0) {
        [state.batchList[i - 1], state.batchList[i]] = [state.batchList[i], state.batchList[i - 1]];
        renderBatchList();
      }
      return;
    }
    const down = e.target.closest('[data-batch-down]');
    if (down) {
      const i = Number(down.dataset.batchDown);
      if (i < state.batchList.length - 1) {
        [state.batchList[i + 1], state.batchList[i]] = [state.batchList[i], state.batchList[i + 1]];
        renderBatchList();
      }
      return;
    }
    const del = e.target.closest('[data-batch-del]');
    if (del) {
      const i = Number(del.dataset.batchDel);
      state.batchList.splice(i, 1);
      renderBatchList();
      updateBadges();
    }
  });

  // History view
  $('#history-filter').addEventListener('input', renderHistoryList);

  $('#history-list').addEventListener('click', async (e) => {
    const copyBtn = e.target.closest('[data-hist-copy]');
    if (copyBtn) {
      const id = Number(copyBtn.dataset.histCopy);
      const entry = state.history.find((h) => h.anime.mal_id === id);
      if (entry) {
        const res = await invoke('format_single', { anime: entry.anime, settings: state.settings });
        await copyToClipboard(res.code, `'${entry.anime.title}' kopyalandı.`);
      }
      return;
    }
    const addBtn = e.target.closest('[data-hist-add]');
    if (addBtn) {
      const id = Number(addBtn.dataset.histAdd);
      const entry = state.history.find((h) => h.anime.mal_id === id);
      if (entry) addToBatch(entry.anime);
      return;
    }
    const delBtn = e.target.closest('[data-hist-del]');
    if (delBtn) {
      const id = Number(delBtn.dataset.histDel);
      const res = await invoke('remove_history', { mal_id: id });
      state.history = res.history || [];
      state.cacheStats = res.cache_stats || state.cacheStats;
      renderHistoryList();
      updateBadges();
    }
  });

  $('#btn-clear-cache').addEventListener('click', async () => {
    const res = await invoke('clear_cache');
    state.cacheStats = res.cache_stats || state.cacheStats;
    updateBadges();
    showToast('Yerel sorgu önbelleği temizlendi.', 'info');
  });

  $('#btn-clear-history').addEventListener('click', async () => {
    const res = await invoke('clear_history');
    state.history = res.history || [];
    state.cacheStats = res.cache_stats || state.cacheStats;
    renderHistoryList();
    updateBadges();
    showToast('Geçmiş temizlendi.', 'info');
  });

  // Settings & Template Studio
  $('#custom-template-input').addEventListener('input', (e) => {
    state.settings.custom_template = e.target.value;
    updateTemplatePreview();
    commitSettings();
    if (state.settings.output_format === 'Custom') {
      if (state.proofs.length > 0) rerenderConvertedOutput();
      if (state.selectedAnime) updateSingleCodePreview(false);
    }
  });

  $('#template-var-chips').addEventListener('click', (e) => {
    const chip = e.target.closest('[data-var]');
    if (!chip) return;
    const input = $('#custom-template-input');
    const start = input.selectionStart ?? input.value.length;
    const end = input.selectionEnd ?? input.value.length;
    const token = chip.dataset.var;
    input.value = input.value.slice(0, start) + token + input.value.slice(end);
    input.focus();
    input.setSelectionRange(start + token.length, start + token.length);
    input.dispatchEvent(new Event('input'));
  });

  $$('[data-preset]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const input = $('#custom-template-input');
      input.value = btn.dataset.preset;
      state.settings.output_format = 'Custom';
      input.dispatchEvent(new Event('input'));
      onOutputOptionsChanged();
      showToast('Özel şablon uygulandı.', 'success');
    });
  });

  $('#set-inline-brackets').addEventListener('change', (e) => {
    state.settings.inline_brackets = e.target.checked;
    commitSettings();
  });

  $('#set-preserve-title').addEventListener('change', (e) => {
    state.settings.preserve_original_title = e.target.checked;
    onOutputOptionsChanged();
  });

  $('#set-auto-copy').addEventListener('change', (e) => {
    state.settings.auto_copy = e.target.checked;
    $('#auto-copy-chk').checked = e.target.checked;
    commitSettings();
  });

  // Keyboard shortcuts
  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey && e.key === 'Enter') {
      e.preventDefault();
      if (state.view === 'converter') runMessageConversion();
      else if (state.view === 'search') performSearch(false);
      return;
    }
    if (e.ctrlKey && e.shiftKey && (e.key === 'C' || e.key === 'c')) {
      e.preventDefault();
      if (state.view === 'converter' && $('#conv-output').value) {
        $('#btn-copy-converted').click();
      } else if (state.view === 'search') {
        if (state.batchList.length > 0) $('#btn-copy-batch').click();
        else if ($('#single-code-output').value) $('#btn-copy-single').click();
      }
      return;
    }
    if (e.ctrlKey && (e.key === 'k' || e.key === 'K')) {
      e.preventDefault();
      switchView('search');
      $('#search-input').focus();
      $('#search-input').select();
      return;
    }
    if (e.ctrlKey && !e.shiftKey && ['1', '2', '3', '4'].includes(e.key)) {
      e.preventDefault();
      const map = { '1': 'converter', '2': 'search', '3': 'history', '4': 'settings' };
      switchView(map[e.key]);
      return;
    }
    if (state.view === 'search' && document.activeElement !== $('#search-input') && state.searchResults.length > 0) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        selectSearchResult(Math.min(state.searchResults.length - 1, state.selectedIndex + 1));
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        selectSearchResult(Math.max(0, state.selectedIndex - 1));
      }
    }
  });

  // Rust push events
  onRustEvent('conversion_progress', (p) => {
    const pct = Math.max(5, Math.min(98, Math.round((p.current / Math.max(1, p.total)) * 100)));
    $('#conv-progress-fill').style.width = `${pct}%`;
    const tag = p.from_cache ? ' (önbellek)' : '';
    $('#proof-live-status').textContent = `İşleniyor (${p.current}/${p.total}): ${p.query}${tag}`;
  });

  onRustEvent('cache_stats_updated', (stats) => {
    state.cacheStats = stats;
    updateBadges();
  });

  onRustEvent('history_updated', (payload) => {
    if (payload.history) state.history = payload.history;
    if (payload.cache_stats) state.cacheStats = payload.cache_stats;
    renderHistoryList();
    updateBadges();
  });
}

async function bootstrap() {
  bindEvents();
  try {
    const data = await invoke('init');
    if (data.settings) state.settings = { ...state.settings, ...data.settings };
    if (data.history) state.history = data.history;
    if (data.cache_stats) state.cacheStats = data.cache_stats;
    if (data.version) $('#app-version').textContent = `v${data.version}`;
  } catch (_) {}

  syncUiFromSettings();
  updateBadges();
  updateInputStats();
  renderHistoryList();
}

// ============================================================================
// Lightweight Preview Shim (only active outside Rust WebView2 for UI QA)
// ============================================================================
function previewShim(cmd, payload) {
  const fmt = (a, s, override) => {
    const title = override || a.title;
    if (s.output_format === 'Custom') {
      return (s.custom_template || '')
        .replaceAll('{title}', title)
        .replaceAll('{url}', a.url)
        .replaceAll('{score}', a.score ?? '-')
        .replaceAll('{year}', a.year ?? '-')
        .replaceAll('{type}', a.type ?? '-')
        .replaceAll('{episodes}', a.episodes ?? '?')
        .replaceAll('{genres}', (a.genres || []).join(', '))
        .replaceAll('{image}', a.image_url || '');
    }
    const parts = [];
    if (s.include_score && a.score) parts.push(`Puan: ${a.score}`);
    if (s.include_genres && a.genres?.length) parts.push(`Tür: ${a.genres.join(', ')}`);
    if (s.include_type && a.type) parts.push(`Tip: ${a.type}`);
    if (s.include_episodes && a.episodes) parts.push(`Bölüm: ${a.episodes}`);
    if (s.include_year && a.year) parts.push(`Yıl: ${a.year}`);
    const extra = parts.length ? ` (${parts.join(' | ')})` : '';
    if (s.output_format === 'Markdown') return `[${title}](${a.url})${extra}`;
    if (s.output_format === 'Plain') return `${title} - ${a.url}${extra}`;
    return `[URL='${a.url}']${title}[/URL]${extra}`;
  };

  if (cmd === 'init') {
    return Promise.resolve({
      settings: state.settings,
      history: [{ anime: PREVIEW_ANIME, timestamp: Math.floor(Date.now() / 1000) - 180, source: 'converter' }],
      cache_stats: { query_entries: 13, history_entries: 1, cache_file_bytes: 18432 },
      version: '2.0.0',
    });
  }
  if (cmd === 'format_single') return Promise.resolve({ code: fmt(payload.anime, payload.settings, payload.override_title) });
  if (cmd === 'format_batch') return Promise.resolve({ text: (payload.items || []).map((a) => fmt(a, payload.settings)).join('\n') });
  if (cmd === 'copy_text') return Promise.resolve({ copied: true });
  if (cmd === 'save_settings') return Promise.resolve(payload);
  return Promise.resolve({});
}

document.addEventListener('DOMContentLoaded', bootstrap);
