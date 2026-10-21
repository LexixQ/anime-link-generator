# Anime Link Generator 🎌

**Anime Link Generator**, forumlarda (örneğin Türkanime, MyAnimeList vb.) veya Markdown destekleyen platformlarda anime önerileri yaparken işinizi hızlandıran, güçlü ve pratik bir masaüstü aracıdır.

Tek tek link arayıp formatlamakla uğraşmayın! Anime adını yazın, seçin ve anında hazır kodu alın. İster tek bir anime, ister birden fazla animeyi içeren bir liste oluşturun veya **uzun bir forum mesajını yapıştırarak tek tıkla tüm animelerin linklenmesini sağlayın**.

## 🌟 Özellikler

*   **📝 Akıllı Mesaj Dönüştürücü (YENİ!):** Forum veya Discord için yazdığınız uzun öneri mesajlarını doğrudan yapıştırın! Uygulama sohbet paragraflarınıza dokunmadan metin içindeki anime başlıklarını otomatik tespit eder ve saniyeler içinde BBCode veya Markdown linkleriyle değiştirir.
*   **🔍 Hızlı ve Kesintisiz Arama:** Tenrai, AniList ve Jikan yedekli çoklu API altyapısıyla MyAnimeList üzerinden anında ve hatasız anime arayın.
*   **📋 Toplu Kopyalama:** Birden fazla animeyi "Listeye Ekle" diyerek biriktirin ve hepsini tek tıkla kopyalayın. Öneri listeleri hazırlamak için birebir!
*   **🖼️ Görsel Önizleme:** Seçtiğiniz animenin kapak resmini anında görüntüleyin.
*   **📝 Çoklu Format:** Linklerinizi ister **BBCode** (forum siteleri için), ister **Markdown** (GitHub, Discord vb. için) formatında oluşturun.
*   **⚙️ Özelleştirilebilir Çıktı:** Linkinize nelerin dahil edileceğini siz seçin:
    *   Puan ⭐️
    *   Türler 🎭
    *   Yıl 📅
    *   Anime Tipi (TV, Movie vb.) 📺
    *   Kapak Resmi (`[img]` etiketi) 🖼️
    *   Orijinal Başlığı Koru seçeneği
*   **🌓 Tema Desteği:** Göz yormayan **Koyu Mod**, aydınlık sevenler için **Açık Mod** veya sistem temanıza uygun seçenekler.
*   **⚡ Otomatik Kopyalama:** Seçim yaptığınız anda kodu panoya kopyalama seçeneği.

## 🚀 Kurulum ve Çalıştırma

Bu projeyi bilgisayarınızda çalıştırmak çok basittir.

### Gereksinimler
*   **Windows İşletim Sistemi**
*   **Python 3.10+**: Yüklü değilse [buradan](https://www.python.org/downloads/) indirebilirsiniz. (Kurulum sırasında "Add to PATH" seçeneğini işaretlemeyi unutmayın!)

### Adım Adım Kurulum

1.  **Projeyi İndirin:** Bu sayfadan dosyaları indirin veya `git clone` ile çekin.
2.  **Güncelleme/Kurulum:** Klasör içindeki `update.bat` dosyasına **çift tıklayın**.
    *   Bu işlem gerekli kütüphaneleri yükleyecek ve sanal ortamı (venv) kuracaktır.
    *   *Not: Bunu sadece ilk kurulumda veya güncelleme yaparsanız çalıştırmanız yeterlidir.*
3.  **Başlatma:** `run.bat` dosyasına **çift tıklayın** ve programın keyfini çıkarın! 🎉

## 📖 Kullanım

### 1. Akıllı Mesaj Dönüştürücü (Öneri Mesajları İçin)
1.  Üstteki **"📝 Akıllı Mesaj Dönüştürücü"** sekmesine geçin.
2.  Yazdığınız uzun forum mesajını sol kutucuğa yapıştırın (Animeler alt alta veya liste formatında olabilir).
3.  **"✨ Mesajı Dönüştür"** butonuna basın.
4.  Arka planda tüm animeler tespit edilir, MyAnimeList linkleri bulunur ve sağ kutucukta hazır metniniz oluşur.
5.  **"📋 Panoya Kopyala"** butonuna basarak tüm mesajı forumunuza yapıştırın!

### 2. Tekli Arama ve Kopyalama
1.  **Ara:** Anime adını yazın ve Enter'a basın.
2.  **Seç:** Listeden animeyi seçin.
3.  **Kullan:** Sağ tarafta oluşan kodu "Panoya Kopyala" butonuyla alın.

### 3. Toplu Kopyalama (Liste Sepeti)
1.  Bir anime arayıp seçin.
2.  **"Listeye Ekle (+)"** butonuna basın. Anime alttaki **"Toplu Kopyalama Listesi"**ne eklenecektir.
3.  Başka animeler arayıp eklemeye devam edin.
4.  Listeniz hazır olduğunda **"Hepsini Kopyala"** butonuna basın. Tüm animeler seçtiğiniz formatta alt alta sıralanmış şekilde kopyalanır.

## 🛠️ Sorun Giderme

*   **"Python bulunamadı" hatası:** Python'un yüklü olduğundan ve PATH'e eklendiğinden emin olun.
*   **Program açılmıyor:** Önce `update.bat` dosyasını çalıştırıp kurulumun hatasız bittiğinden emin olun.

## 📄 Lisans

Bu proje MIT Lisansı ile sunulmaktadır. Özgürce kullanabilir ve geliştirebilirsiniz.
