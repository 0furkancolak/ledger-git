# ledger-git

Terminalde ya da kendi penceresinde çalışan küçük bir git istemcisi. Commit geçmişini, değişen dosyaları ve renkli farkı tek ekranda gösterir. Dosyaları bütünüyle veya parça parça stage ve unstage edebilir, mesaj yazıp commit atabilir, commit'lerde arama yapabilir ve var olan bir dala geçebilirsiniz.

![Pencere, açık tema: dallar, stage edilmiş ve edilmemiş dosyalar, renkli fark, commit mesajı](docs/ekran.png)

![Pencere, koyu tema: dal grafikli geçmiş ve seçili commit](docs/ekran-koyu.png)

Programda push, reset, rebase, değişiklik silme ve zorla dal geçişi yoktur. Çalışma dizinindeki dosyalarınızı yalnızca dal geçişi değiştirir. Git, kaydedilmemiş bir değişikliğin üzerine yazacak geçişi reddeder. Kendi kurduğunuz hook'lar da dosyalarınızı değiştirebilir.

## Çalıştırma

`git` 2.31 veya üstü gerekir. Program git 2.43 ile denendi. Terminal ekranı Rust 1.88 veya üstüyle derlenir:

```sh
cargo run --release              # bulunduğunuz dizindeki repo
cargo run --release -- ~/projem  # başka bir repo
cargo install --locked --path .  # ledger-git komutu olarak kurar
```

Pencere, varsayılanda kapalı olan `gui` özelliğiyle gelir ve Rust 1.101 veya üstünü ister:

```sh
cargo run --release --features gui -- --gui ~/projem
cargo install --locked --path . --features gui   # sonra: ledger-git --gui ~/projem
```

Linux'ta pencere için ek paketler gerekir. Ubuntu'da `sudo apt-get install libfontconfig-dev libvulkan1 mesa-vulkan-drivers libxkbcommon-x11-dev libwayland-dev` ile kurabilirsiniz. Program `gui` olmadan derlendiyse `--gui` nasıl kurulacağını yazıp çıkar.

Terminal ekranı:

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
| `Boşluk` | Files panelinde dosyayı, fark panelinde işaretli parçayı stage veya unstage eder |
| `s`, `u` | Yalnızca stage eder, yalnızca unstage eder |
| `n`, `p` | Sonraki, önceki parçaya geçer (fark paneli) |
| `c` | Commit mesajını açar. `Ctrl+S` commit atar, `Esc` metni saklayıp kapatır |
| `/` | Mesajda, yazarda ve commit kimliğinde arar. `Enter` başlatır, geçmişte `Esc` aramadan çıkar |
| `m` | Seçili commit'in mesajının tamamını gösterir |
| `b` | Yerel dalları listeler, `Enter` seçilene geçer |
| `a` | Yalnızca bulunulan dalın veya bütün dalların geçmişini gösterir |
| `r` | Repoyu yeniden okur. Seçili commit, dosya ve kaydırma konumu korunur |
| `?` | Tuşları listeler |
| `Esc` | Çalışan git komutunu iptal eder (dal geçişi dışında), açık pencereyi kapatır |
| `q` | Çıkar. Bir işlem sürüyorsa önce `Esc` ister |
| `Ctrl+C` | Hemen çıkar ve süren işlemi iptal eder |

Pencerede aynı tuşlar geçerlidir, her işi fareyle de yapabilirsiniz. Farkları:

- İki sayfası vardır, `1` ve `2` tuşlarıyla da geçebilirsiniz. "Changes" sayfasında dosyalar, fark ve commit mesajı, "History" sayfasında dal grafikli commit listesi ile seçili commit'in mesajı, dosyaları ve farkı durur.
- Dosyalar "Not staged" ve "Staged" diye gruplanır. Bir dosyayı stage edince seçim aynı gruptaki sonraki dosyaya geçer, böylece art arda `Boşluk` ile hepsini stage edebilirsiniz.
- Commit mesajı çok satırlı bir alandır. `Ctrl+S` veya `Ctrl+Enter` commit atar, "History" sayfasındayken atmaz.
- Geçmiş bütün dallarla açılır. "All" ve "Current" düğmeleri `a` tuşunun işini görür.
- Dar pencerede kenar çubuğu gizlenir, sayfalar araç çubuğuna, commit ayrıntıları listenin altına iner.
- Parçaların başında "Stage hunk" veya "Unstage hunk" düğmesi, yerel dalların üzerine gelince "Switch" düğmesi çıkar.
- `Ctrl+F` aramaya götürür. `Ctrl+Q`, `Ctrl+W` ve pencereyi kapatmak programdan çıkar, süren git işlemini durdurur. macOS'ta bu kısayollarda `Ctrl` yerine `⌘` kullanılır. `Ctrl+C` pencerede çıkış yapmaz.
- Açık veya koyu tema sisteme uyar, sağ üstteki düğmeyle değiştirebilirsiniz.

## Nasıl çalışır

- Bütün işler `git` komutuyla yapılır, bu yüzden hook'larınız ve git ayarlarınız geçerlidir. Çıktı `--porcelain=v2 -z` gibi makine için tasarlanmış biçimlerde okunur.
- Dosya yolları kabuktan geçmez, `--` işaretinden sonra verilir ve desen sayılmaz. Stage ve unstage yalnızca seçilen girdiyi değiştirir. Boşluk, satır sonu, Türkçe harf veya `*` içeren adlar bu nedenle sorunsuzdur.
- Parça, `git apply --cached` ile yalnızca index'e uygulanır, önce `--check` ile denetlenir. Dosya, farkın gösterilmesinden sonra değiştiyse hiçbir şey yapılmaz ve bu yazılır. Yeni, silinen ve sembolik bağ olan dosyalarda tek parça dosyanın bütünüdür.
- Dala `git switch --no-guess` ile, zorlamadan geçilir. Git reddederse açıklaması gösterilir. Yarıda kalıp dosyaları karıştırmasın diye geçiş `Esc` ile iptal edilmez.
- Arama düz metindir, büyük küçük harf ayırmaz. En az dört haneli onaltılık bir metin commit kimliğinin başı olarak da denenir.
- Dışarıdaki değişiklikleri görmek için repoya en sık iki saniyede bir yeniden bakılır. Bakmak uzun sürüyorsa ara, süresinin on katına çıkar. Değişiklik yoksa ekrana dokunulmaz.
- Commit mesajı standart girdiden gider. Hook commit'i reddederse çıktısı gösterilir ve mesajınız kaybolmaz.
- Bir birleştirme sürerken commit penceresi git'in hazırladığı mesajla (yorum satırları olmadan) açılır.
- Geçmiş 200'lük sayfalarla, listede ilerledikçe yüklenir.
- Git arka planda çalışır, aynı anda tek iş yürür. Bir stage sürerken başka dosyalarda bastığınız stage tuşları sıraya alınır. Okumalar 30 saniyeyle, stage, unstage, commit ve dal geçişi 10 dakikayla sınırlıdır. Pencerenin iş parçacığı git'i beklemez.
- İptal, zaman aşımı veya çıkışta git ve başlattığı hook'lar birlikte durdurulur. Commit oluştuktan sonraki bir hook durdurulursa commit'in atıldığı yazılır. `SIGTERM`, `SIGINT` ve `SIGHUP` geldiğinde de terminal eski hâline döner. Terminal penceresi kapanırsa program kendiliğinden sonlanır.
- Gezinmek repoya yazmaz: `textconv` ve `fsmonitor` programları bu sırada çalıştırılmaz. Temizleme filtreleri (`filter.*.clean`, örneğin Git LFS) git'in karşılaştırması için gerekli olduğundan çalışabilir.
- Git ve hook'lar terminalden ayrı bir oturumda çalışır, ekranın üzerine yazamaz.
- Dosya içeriğindeki ve adlardaki kontrol karakterleri kaçışlı yazılır, terminale komut olarak ulaşmaz.

| Dosya | Konu |
| --- | --- |
| `src/process.rs` | Süreç çalıştırma, zaman ve boyut sınırı, iptal |
| `src/git.rs`, `src/git/` | Git komutları ve çıktılarının okunması |
| `src/app.rs`, `src/app/` | Terminalin ve pencerenin ortak durumu, tuşlar, dal grafiği, arka plan işleri |
| `src/ui.rs`, `src/ui/` | Terminal ekranının çizimi |
| `src/gui.rs`, `src/gui/` | Pencere (GPUI, yalnızca `gui` özelliğiyle) |
| `src/terminal.rs` | Terminalin açılıp kapanması, olay döngüsü |

Penceredeki simgeler [Lucide](https://lucide.dev) projesindendir ve programa gömülüdür. Lisansı `assets/icons/LICENSE` dosyasındadır.

Denetimler:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --all-targets --features gui -- -D warnings
cargo test --locked --features gui
```

## Sınırlar

- **macOS'ta denenmedi.** Linux'ta geliştirildi. Kod macOS (Apple Silicon) hedefi için `gui` ile ve `gui` olmadan yalnızca derleme denetiminden geçirildi. Pencere orada hiç açılmadı, `⌘` kısayolları ve menü denenmedi. Mac'te ilk derlemenin Metal gölgelendiricileri için Xcode komut satırı araçlarını isteyebileceğini hesaba katabilirsiniz.
- Pencere Linux'ta sanal bir X11 ekranında (Xvfb) ve yazılımla çizimle denendi. Wayland, gerçek ekran kartı ve sistem temasının kendiliğinden izlenmesi denenmedi.
- Parçanın içinden tek satır seçilemez. Çakışan dosyalar ve türü değişen dosyalar parçalanamaz. Parça stage edildiğinde dosyanın çalıştırma izni değişikliği stage edilmez.
- Yalnızca var olan yerel dallara geçilir. Dal oluşturma, silme ve uzak daldan yerel dal açma yoktur.
- Dal geçişi sürerken program kapatılırsa git durdurulur ve dosyaların bir kısmı değişmiş kalabilir.
- Stash, amend, fetch ve çakışma çözme ekranı yoktur.
- Arama mesaj ve yazar için ayrı ayrı en yeni 1000 eşleşmeyi gösterir, dosya içeriğinde aramaz. Arama sonuçlarında dal grafiği çizilmez.
- Dal grafiği yalnızca pencerede çizilir ve en çok 12 şerit gösterir. Tarihi ebeveyninden eski olan bir commit'in ebeveyn çizgisi çizilmeyebilir.
- Pencerenin ve terminal ekranının metinleri İngilizcedir.
- Pencerede fark metni seçilip kopyalanamaz. Hata ve mesaj metninin en son 500 satırı gösterilir. Pencere en az 560x380 boyutundadır.
- Bir dosyanın yerini aynı adlı bir dizin aldıysa index ikisini birden tutamaz. Önce silinen dosyayı, sonra dizindekileri stage etmeniz (geri alırken tersini yapmanız) gerekir. Yanlış sırada git'in hatası gösterilir ve hiçbir şey değişmez.
- Sparse checkout kullanan bir repoda koninin dışındaki dosyalar da stage edilebilir. `git add` bunu reddeder.
- Alt modülün içindeki değişiklikler (`m`) buradan stage edilemez, önce alt modülde commit atmanız gerekir.
- Çakışan dosyayı stage etmek, git'te olduğu gibi onu çözülmüş sayar. İçinde çakışma işareti kalıp kalmadığı denetlenmez.
- Stage edilmiş değişiklik yokken commit penceresi açılmaz. Değişiklik içermeyen bir merge'i komut satırından tamamlamanız gerekir.
- Birleştirme commit'leri yalnızca ilk ebeveynle karşılaştırılır.
- Dışarıda yapılan değişiklikler birkaç saniye gecikmeyle görünür. Dosyanın boyutu ve değişme zamanı aynı kalırsa içerik değişikliği fark edilmez, `r` ile yenileyebilirsiniz.
- Bir yenilemede 200'den fazla yeni commit gelirse seçili commit bulunamayabilir, imleç o zaman en üste döner.
- Bir farkın ilk 4 MiB'ı, bir satırın ilk 2000 karakteri gösterilir. Commit mesajı 64 KiB'ı aşamaz.
- Hook'lar ve imzalama programı terminalden soru soramaz. Parolası bellekte tutulan ya da kendi penceresini açan bir imzalama aracı gerekir. İmzalı commit denenmedi.
- Program `SIGKILL` ile öldürülürse o sırada süren git işlemi arkada kalabilir.
- `GIT_DIR` ve `GIT_WORK_TREE` gibi değişkenler dikkate alınmaz, repo yalnızca verilen yoldan bulunur. Bare repo açılmaz.
