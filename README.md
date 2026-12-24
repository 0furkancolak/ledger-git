# ledger-git

Terminalde çalışan küçük bir git istemcisi. Commit geçmişini, değişen dosyaları ve renkli farkı tek ekranda gösterir. Dosyaları stage ve unstage edebilir, mesaj yazıp commit atabilirsiniz.

Programda push, reset, rebase ve değişiklik silme yoktur. Çalışma dizinindeki dosyalarınızı değiştiren bir komut çalıştırmaz (kendi kurduğunuz hook'lar bunu yapabilir).

## Çalıştırma

Rust 1.88 veya üstü ve `git` 2.31 veya üstü gerekir. Program git 2.43 ile denendi.

```sh
cargo run --release              # bulunduğunuz dizindeki repo
cargo run --release -- ~/projem  # başka bir repo
cargo install --path .           # ledger-git komutu olarak kurar
```

Örnek ekran:

```text
┌ demo (main) ───────────────────────────────────┐┌ main.rs ──────────────────────────────┐
│Uncommitted changes (3)                         ││diff --git a/main.rs b/main.rs         │
│b6b0d98 (HEAD -> main) Notları ekle  Ada, 2026-1││index 85118ef..92c1c4c 100644          │
│d72316e İlk sürüm  Ada, 2026-12-24 21:46        ││--- a/main.rs                          │
│                                                ││+++ b/main.rs                          │
│                                                ││@@ -1,3 +1,3 @@                        │
└───────────────────────────────────── 2 commits ┘│ fn main() {                           │
┌ Files (3) ─────────────────────────────────────┐│-    println!("merhaba");              │
│[x] M günlük notlar.md                          ││+    println!("merhaba dünya");        │
│[ ] M main.rs                                   ││ }                                     │
│[ ] ? satır\nsonu.txt                           ││                                       │
└────────────────────────────────────────────────┘└───────────────────────────────────────┘
```

Geçmişin ilk satırı commit edilmemiş değişikliklerdir. `[x]` stage edilmiş, `[ ]` edilmemiş dosyayı gösterir. İki tarafta da değişikliği olan dosya art arda iki satırda listelenir.

Dosyalar yola göre sıralıdır. Stage veya unstage edilen dosya yerinde kalır, yalnızca işareti değişir ve imleç üzerinde durur. Dosyaları sırayla stage etmek için `Boşluk`, `↓`, `Boşluk` kullanabilirsiniz. Aynı dosyada ikinci `Boşluk` işlemi geri alır, iki istisnayla:

- Stage edilmiş bir yeniden adlandırmayı (`R`) unstage ederseniz git bunu iki ayrı dosya olarak gösterir: yeni ad (`?`) ve silinen eski ad (`D`). İkinci `Boşluk` yalnızca yeni adı stage eder. Eski adı da stage etmeden commit atarsanız commit'te iki dosya da kalır.
- Dosyanın önceki işlemi henüz bitmediyse ikinci basış yok sayılır ve alt satırda "Key ignored" yazar. İşlem bitince yeniden basabilirsiniz.

| Tuş | İş |
| --- | --- |
| `Tab`, `Shift+Tab` | Panel değiştirir |
| `↑` `↓` veya `k` `j`, `PgUp` `PgDn`, `Home` `End` veya `g` `G` | Seçili panelde gezer |
| `←` `→` veya `h` `l` | Farkı yana kaydırır |
| `Boşluk` | Dosyayı stage veya unstage eder (Files paneli) |
| `s`, `u` | Yalnızca stage eder, yalnızca unstage eder (Files paneli) |
| `c` | Commit mesajı penceresini açar. `Ctrl+S` commit atar, `Esc` metni saklayıp kapatır |
| `r` | Repoyu yeniden okur. Seçili commit, dosya ve kaydırma konumu korunur |
| `Esc` | Çalışan git komutunu iptal eder. Hata penceresinde `↑` `↓` kaydırır, diğer tuşlar kapatır |
| `q` | Çıkar. Bir işlem sürüyorsa önce `Esc` ister |
| `Ctrl+C` | Hemen çıkar ve süren işlemi iptal eder |

## Nasıl çalışır

- Bütün işler `git` komutuyla yapılır, bu yüzden hook'larınız ve git ayarlarınız geçerlidir. Çıktı `--porcelain=v2 -z` gibi makine için tasarlanmış biçimlerde okunur.
- Dosya yolları kabuktan geçmez, `--` işaretinden sonra verilir ve desen sayılmaz. Stage ve unstage yalnızca seçilen girdiyi değiştirir. Boşluk, satır sonu, Türkçe harf veya `*` içeren adlar bu nedenle sorunsuzdur.
- Commit mesajı standart girdiden gider. Hook commit'i reddederse çıktısı gösterilir ve mesajınız kaybolmaz.
- Bir birleştirme sürerken commit penceresi git'in hazırladığı mesajla (yorum satırları olmadan) açılır.
- Geçmiş 200'lük sayfalarla, listede ilerledikçe yüklenir.
- Git arka planda çalışır, aynı anda tek iş yürür. Bir stage sürerken başka dosyalarda bastığınız stage tuşları sıraya alınır. Okumalar 30 saniyeyle, stage, unstage ve commit 10 dakikayla sınırlıdır.
- İptal, zaman aşımı veya çıkışta git ve başlattığı hook'lar birlikte durdurulur. Commit oluştuktan sonraki bir hook durdurulursa commit'in atıldığı yazılır. `SIGTERM`, `SIGINT` ve `SIGHUP` geldiğinde de terminal eski hâline döner. Terminal penceresi kapanırsa program kendiliğinden sonlanır.
- Gezinmek repoya yazmaz: `textconv` ve `fsmonitor` programları bu sırada çalıştırılmaz. Temizleme filtreleri (`filter.*.clean`, örneğin Git LFS) git'in karşılaştırması için gerekli olduğundan çalışabilir.
- Git ve hook'lar terminalden ayrı bir oturumda çalışır, ekranın üzerine yazamaz.
- Dosya içeriğindeki ve adlardaki kontrol karakterleri kaçışlı yazılır, terminale komut olarak ulaşmaz.

| Dosya | Konu |
| --- | --- |
| `src/process.rs` | Süreç çalıştırma, zaman ve boyut sınırı, iptal |
| `src/git.rs`, `src/git/` | Git komutları ve çıktılarının okunması |
| `src/app.rs`, `src/app/` | Ekranın durumu, tuşlar, arka plan işleri |
| `src/ui.rs`, `src/ui/` | Çizim |
| `src/terminal.rs` | Terminalin açılıp kapanması, olay döngüsü |

Denetimler:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

## Sınırlar

- **macOS'ta denenmedi.** Linux'ta geliştirildi ve denendi. Kod macOS (Apple Silicon) hedefi için yalnızca derleme denetiminden (`cargo clippy --target aarch64-apple-darwin`) geçirildi, orada çalıştırılmadı.
- Stage ve unstage dosya bütünüyle yapılır, satır veya parça seçilemez.
- Dal değiştirme, dal grafiği, arama, stash, amend, fetch ve çakışma çözme ekranı yoktur. Geçmişte commit mesajının yalnızca ilk satırı görünür.
- Bir dosyanın yerini aynı adlı bir dizin aldıysa index ikisini birden tutamaz. Önce silinen dosyayı, sonra dizindekileri stage etmeniz (geri alırken tersini yapmanız) gerekir. Yanlış sırada git'in hatası gösterilir ve hiçbir şey değişmez.
- Sparse checkout kullanan bir repoda koninin dışındaki dosyalar da stage edilebilir. `git add` bunu reddeder.
- Alt modülün içindeki değişiklikler (`m`) buradan stage edilemez, önce alt modülde commit atmanız gerekir.
- Çakışan dosyayı stage etmek, git'te olduğu gibi onu çözülmüş sayar. İçinde çakışma işareti kalıp kalmadığı denetlenmez.
- Stage edilmiş değişiklik yokken commit penceresi açılmaz. Değişiklik içermeyen bir merge'i komut satırından tamamlamanız gerekir.
- Birleştirme commit'leri yalnızca ilk ebeveynle karşılaştırılır.
- Dışarıda yapılan değişiklikler kendiliğinden görünmez, `r` ile yenileyebilirsiniz.
- Bir yenilemede 200'den fazla yeni commit gelirse seçili commit bulunamayabilir, imleç o zaman en üste döner.
- Bir farkın ilk 4 MiB'ı, bir satırın ilk 2000 karakteri gösterilir. Commit mesajı 64 KiB'ı aşamaz.
- Hook'lar ve imzalama programı terminalden soru soramaz. Parolası bellekte tutulan ya da kendi penceresini açan bir imzalama aracı gerekir. İmzalı commit denenmedi.
- Program `SIGKILL` ile öldürülürse o sırada süren git işlemi arkada kalabilir.
- `GIT_DIR` ve `GIT_WORK_TREE` gibi değişkenler dikkate alınmaz, repo yalnızca verilen yoldan bulunur. Bare repo açılmaz.
