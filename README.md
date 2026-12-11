# Terminal Pro

<img height="96" alt="Terminal Pro" src="terminal-pro/logo/terminal-pro.png" align="left">

iTerm2 alışkanlıklarıyla çalışan, **açık kaynak**, **Mac ve Windows'ta aynı** görünen bir terminal.
Sekmeler solda alt alta, tüm ayarlar tek panelde, Türkçe arayüz, kullanıma hazır ayarlar.

<br clear="left">

## Derleme ve kurulum (Mac)

[Rust](https://rustup.rs) gerekir. Depoyu indir, klasörün içinde:

```sh
zsh terminal-pro/derle.sh          # dist/Terminal Pro.app oluşturur
zsh terminal-pro/derle.sh --kur    # /Applications/Terminal Pro.app olarak kurar
```

## Neler hazır?

- **Sekme arama:** ⌘P ile yazmaya başla, eşleşen sekmeye Enter ile git. Onlarca sekmede kaybolmazsın.
- **Konuya göre sekme adları:** Claude Code çalışan sekmede konuşmanın konusu, boş sekmede klasörün adı yazar. İstersen ⌘⇧R ile kendin ad verirsin.
- **Arka planda iş bitince nokta (●):** Başka sekmede bir iş bittiyse sekmenin adında nokta çıkar.
- **Boş bellek göstergesi:** Sağ üstte Mac'in boş belleği görünür; azalınca turuncu, çok azalınca kırmızı olur.
- **Açık/koyu tema:** Bilgisayarın moduna göre kendiliğinden değişir.
- **Türkçe klavye:** ⌥ ile yazılan @, [ ], { }, | gibi karakterler doğru çıkar.
- **Claude Code:** ⇧Enter göndermeden yeni satır açar.
- **iTerm2 alışkanlıkları:** ⌘T, ⌘W, ⌘D, ⌘K, ⌘1…9 aynı çalışır.

## Sekmeler ve ayarlar

- **Ayarlar (sağ üstteki dişli ya da ⌘,):** her özellik konusuna göre tek yerde, yanında kısayoluyla. Kısayol ezberlemek gerekmez; aç/kapa seçenekleri de burada.
- **Sol sekme paneli:** sekmeler solda alt alta; **sürükleyip istediğin sıraya koyarsın** (sıra kapatıp açınca da korunur).
- **Sağ tık menüsü:** başlık/açıklama, ikon, renk, klasör işlemleri, Claude park, kapat.
- **Arama kutusu:** tıkla ya da ⌘P, yaz; ad, konu ve açıklamada arar. ↑/↓ seç, Enter geç, Esc kapat.
- **Sekme kartı:** bir sekmenin üzerinde bekle; açıklaması, klasörü ve kaç gündür kullanılmadığı görünür.
- **Klasör düğmesi:** her satırın sağındaki klasör simgesi projenin klasörünü Finder / Explorer'da açar.
- **⌥Space (Windows: Ctrl+Alt+Space):** Terminal Pro'yu her yerden öne getirir, tekrar basınca gizler.

## Oturum ve geçmiş

- **Oturum geri gelir:** kapatıp açınca sekmeler klasörü, adı, rengi, ikonu ve açıklamasıyla geri gelir. Claude çalışan sekmede Claude hemen açılmaz (RAM); devam komutu istem satırında hazırdır, Enter yeter.
- **Kapatılan sekmeyi geri aç (⌘⇧T):** en son kapatılanı geri getirir; Claude konuşması kaldığı yerden açılır.
- **Kapatılan sekmeler geçmişi (⌘Y):** yanlışlıkla kapattıklarının listesi (ne zaman kapandı, hangi klasör, Claude konuşması var mı). Seç, kaldığın yerden açılsın. Uygulama kapanınca da kalır, son 50 sekme.
- **Claude park (RAM):** 6 saat boşta kalan Claude `/exit` ile kapanır, sekme açık kalır, devam komutu yazılır. Boş bellek %15'in altına inerse 30 dakika boşta kalanlar da park edilir. Mac ve Windows'ta aynı.
- **Sekmeye ikon (⌘⇧I) ve açıklama (⌘⇧E).**
- **Tema:** Ayarlar (⌘,) → Görünüm → Tema… Seçtiğin an uygulanır. **macOS** teması Mac’in açık-koyu moduna uyar, Sistem Ayarları’ndaki vurgu rengini ve SF Mono’yu kullanır; sekme paneli buzlu cam, terminal düz, aralarında ince çizgi ve yumuşak gölge var ("Saydamlığı azalt" açıksa düz görünür). "Yeni tema oluştur…" şu anki temanın kopyasını `~/.wezterm-temalar/` klasörüne yazar ve açar; renkleri değiştirip kaydedince pencere hemen güncellenir. O klasördeki her tema seçicide görünür, paket güncellemesinde silinmez.
- **Arka plan görseli (⌘⇧B):** istediğin görseli seç; koyuluğunu aynı menüden ayarla.

- **Panel genişliği:** `kisisel.lua` içinde `require('ayarlar.sekmeler').yan_paneli_ac(config, '300pt')`.

## Kısayollar

Hepsini Terminal Pro'nun içinde **⌘/** ile ya da Ayarlar'da (⌘,) görebilirsin. Windows'ta ⌘ yerine **Ctrl+Shift** kullan.

| Ne yapar | Kısayol |
|---|---|
| Ayarlar (her şey burada) | ⌘, |
| Sekme ara | ⌘P |
| Tüm komutlar | ⌘⇧P |
| Sekmeye ad ver | ⌘⇧R |
| Yeni sekme / kapat | ⌘T / ⌘W |
| Kapatılan sekmeyi geri aç | ⌘⇧T |
| Kapatılan sekmeler (geçmiş) | ⌘Y |
| Sekmeye ikon / açıklama | ⌘⇧I / ⌘⇧E |
| Arka plan görseli | ⌘⇧B |
| Terminal Pro'yu her yerden aç | ⌥Space (Windows: Ctrl+Alt+Space) |
| Yan yana böl / alta böl | ⌘D / ⌘⇧D |
| Paneller arası geç | ⌘⌥ + oklar (Windows: Alt + oklar) |
| Paneli büyüt / geri al | ⌘⇧Enter |
| Ekranı temizle | ⌘K |
| Metinde ara | ⌘F |
| Hızlı seç (yol, link, hash) | ⌘⇧Boşluk |
| Çalışma alanları | ⌘⇧S |
| Sekmeyi sola / sağa taşı | ⌘⇧← / ⌘⇧→ |

## Kendine göre değiştir

Yalnız **`terminal-pro/config/kisisel.lua`** dosyasını düzenle. Paketi güncellediğinde bu dosya olduğu gibi kalır. Kaydettiğin anda Terminal Pro değişikliği uygular; kapatıp açmana gerek yok.

İçinde örnekler var: tema, yazı boyutu, saydamlık, kendi kısayolun.

Ayarların kendisi `terminal-pro/config/ayarlar/` klasöründe, her konu ayrı dosyada:

| Dosya | İçinde ne var |
|---|---|
| `gorunum.lua` | Tema, yazı tipi, pencere, renkler |
| `sekmeler.lua` | Sekme adları ve ● işareti |
| `kisayollar.lua` | Tüm kısayollar ve ⌘/ listesi |
| `durum.lua` | Sağ üstteki bellek, pil, saat |
| `oturum.lua` | Geri yükleme, ⌘⇧T, Claude park (RAM) |
| `duzen.lua` | İkon, açıklama, arka plan görseli |
| `tercihler.lua` | Ayarlar panelinde açıp kapattıkların |
| `tema.lua` | Hazır temalar ve tema seçici |
| `platform.lua` | Mac ile Windows farkları |

Bir şey bozulursa Terminal Pro hatayı pencerenin üstünde gösterir ve son çalışan ayarla açılmaya devam eder.

## Lisans

MIT. Ayrıntılar ve telif notları: [LICENSE.md](LICENSE.md) ve [licenses/](licenses/).
