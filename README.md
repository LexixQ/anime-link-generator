# Anime Link Generator v2.0 (Rust)

**Anime Link Generator**, forumlarda (Türkanime, MyAnimeList, DonanımHaber vb.) ve Discord/GitHub gibi Markdown destekleyen platformlarda anime önerisi hazırlayan kullanıcılar için **Rust** ile yeniden yazılmış, tek dosya `.exe` olarak çalışan yüksek hızlı masaüstü uygulamasıdır.

Python sürümünün tam arşivi Git üzerinde `v1-python` dalında ve `v1.0.0-python` etiketinde korunmaktadır.

## Öne Çıkan Özellikler

* **Tek Dosya Yerel `.exe` (Zero Dependency):** Python veya sanal ortam (`venv`) gerektirmez. Tüm arayüz, SVG ikonlar ve Türkçe destekli yazı tipleri (`Figtree` & `JetBrains Mono`) tek bir yerel Windows çalıştırılabilir dosyasında gömülüdür.
* **Akıllı Mesaj Dönüştürücü & Etkileşimli Eşleşme Denetçisi:**
  * Uzun forum/Discord öneri mesajlarınızı doğrudan yapıştırın; sohbet paragraflarınız aynen korunurken ayrı satırlardaki, madde işaretli (`- `, `* `) veya numaralı (`1. `) anime başlıkları otomatik olarak bağlantıya çevrilir.
  * Paragraf içi etiketleme desteği: Cümle içinde `[[Steins;Gate]]` yazarak satır içi linkleme yapabilirsiniz.
  * **Eşleşme Denetçisi:** Dönüştürülen her anime için güven skoru, kaynak bilgisi ve API'nin döndürdüğü en iyi 5 adayı gösteren açılır liste sunulur. Farklı sezon/OVA/remake seçimi veya tek tıkla *Atla/Geri Al* işlemi çıktıyı yeniden sorgu yapmadan anında (`<1ms`) günceller.
  * **İptal Desteği:** Uzun mesajlarda dönüştürmeyi istediğiniz anda durdurabilirsiniz.
* **Doğru Başlık Eşleme & Çoklu Yedekli API:**
  * **AniList GraphQL → Tenrai → Jikan v4** yedekli arama sırası.
  * Romaji, İngilizce ve eş anlamlı başlıklar arasında normalize karşılaştırma ve `TV/Movie` format önceliği sayesinde devam sezonu veya OVA karışıklıklarını (örn. `Code Geass` ↔ `R2`, `Cyberpunk: Edgerunners` ↔ `2`) önler.
* **Kalıcı Yerel Önbellek & Arama Geçmişi:**
  * Sorgular `anime_cache.json` dosyasında 14 gün boyunca önbelleklenir; sık önerilen klasikler sıfır bekleme ve sıfır API limiti riskiyle anında çözülür.
  * Geçmiş sekmesinden önceki aramalarınıza ve dönüştürdüğünüz animelere anında ulaşabilirsiniz.
* **Gelişmiş Arama & Sıralanabilir Toplu Liste:**
  * Hızlı arama, kapak afişi önbellek vekili (kırık afiş sorununa karşı Rust üzerinden proxy), puan/bölüm/tür/MAL ID katalog kartı.
  * Toplu listede sıralama (yukarı/aşağı), tek satır `\n` birleştirme (ekstra boş satır olmadan) ve biçim seçimi (`Düz`, `- Madde`, `1. Sıralı`).
* **Esnek Çıktı Formatları & Özel Şablon Stüdyosu:**
  * **BBCode**, **Markdown**, **Düz Metin** ve değişken destekli **Özel Şablon** (`{title}`, `{url}`, `{score}`, `{year}`, `{type}`, `{episodes}`, `{genres}`, `{image}`).
  * Üst çubuktan tek tıkla `Puan`, `Tür`, `Tip`, `Bölüm`, `Yıl`, `Kapak` alanlarını açıp kapatabilirsiniz.
* **Sumi Koyu & Washi Açık Tema:** Windows pencere başlık çubuğuyla senkronize göz yormayan koyu ve açık temalar.

## Çalıştırma ve Derleme

### Hazır `.exe` ile Çalıştırma
[GitHub Releases](https://github.com/LexixQ/anime-link-generator/releases/latest) sayfasından **`AnimeLinkGenerator.exe`** dosyasını indirip çift tıklamanız yeterlidir. Eski sürümden geçen kullanıcıların mevcut `anime_app_settings.json` ayarları otomatik olarak korunur.

### Kaynak Koddan Derleme (Rust 1.85+ / Windows)
```bash
cargo test
cargo build --release
```
Derlenen binary `target/release/anime-link-generator.exe` konumunda oluşur.

## Klavye Kısayolları

| Kısayol | İşlev |
| :--- | :--- |
| `Ctrl + Enter` | Mesajı dönüştür / Arama yap |
| `Ctrl + Shift + C` | Aktif çıktıyı veya toplu listeyi kopyala |
| `Ctrl + K` | Arama kutusuna odaklan |
| `Ctrl + 1..4` | Sekmeler arasında geçiş yap |
| `↑ / ↓` | Arama sonuçları arasında gezin |

## Lisans

Bu proje MIT Lisansı ile sunulmaktadır.
