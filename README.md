<img src="assets/logo/logo.svg" alt="ledger-git logosu: git dalı" width="128">

# ledger-git

[English](README.en.md)

Terminalde ya da kendi penceresinde çalışan küçük bir git istemcisi. Commit geçmişini, değişen dosyaları ve renkli farkı gösterir. Dosyaları bütünüyle, parça parça veya satır satır stage edebilir, commit atabilir, geçmişi süzebilir, bir satırı kimin yazdığını görebilir, stash ve dal oluşturabilirsiniz.

![Pencere, açık renkler: solda dallar ve etiketler, üstte commit listesi, altta seçili commit, dosyaları ve farkı](docs/ekran.png)

![Pencere, koyu renkler: stage edilmemiş ve edilmiş dosyalar, commit mesajı ve seçili dosyanın farkı](docs/ekran-koyu.png)

Programda push, reset, rebase, amend, değişiklik silme ve zorla dal geçişi yoktur. Çalışma dizinindeki dosyalarınızı yalnızca dal geçişi, yeni dal açma, stash oluşturma ve stash uygulama değiştirir. Git, kaydedilmemiş bir değişikliğin üzerine yazacak işlemi reddeder. Stash'ler programdan silinemez. Kendi kurduğunuz hook'lar da dosyalarınızı değiştirebilir.

## Kurulum

**macOS**, [Homebrew](https://brew.sh) ile. Paket Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install --cask 0furkancolak/tap/ledger-git
```

**Linux** için paket Releases sayfasındadır.

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install ledger-git
```

Kurulum dosyaları [son sürümün sayfasında](https://github.com/0furkancolak/ledger-git/releases/latest): Mac için `.dmg`, Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`. Windows dosyası imzasız olduğu için ilk açılışta uyarı çıkar.

`git` 2.31 veya üstü gerekir. Program git 2.43 ve 2.55 ile denendi.

Hazır paketler [Releases](https://github.com/0furkancolak/ledger-git/releases) sayfasında durur ve pencereyi de içerir. İndirdiğiniz dosyayı aynı sayfadaki `SHA256SUMS` ile karşılaştırabilirsiniz.

- **macOS (Apple Silicon ve Intel):** `.zip` dosyasını açıp `ledger-git.app`'i Applications klasörüne taşıyabilirsiniz. Paket imzalı ve Apple tarafından onaylıdır. macOS'ta git yoksa `xcode-select --install` ile kurabilirsiniz.
- **Linux (x86_64):** `.tar.gz` dosyasını açıp içindeki `ledger-git` programını çalıştırabilirsiniz. Uygulama menüsünde görünmesi için programı `~/.local/bin`, paketteki `share` klasörünün içeriğini `~/.local/share` altına kopyalayabilirsiniz.
- **Windows (x86_64):** `.zip` dosyasını açıp `ledger-git.exe` programını çalıştırabilirsiniz. Paket imzasızdır, tarayıcıyla indirildiğinde Windows ilk açılışta uyarır. Git yoksa `winget install Git.Git` ile kurabilirsiniz.

`ledger-git.app`, Linux'taki menü girdisi ve Windows'ta `ledger-git.exe` dosyasına çift tıklamak pencereyi açar ve hangi repoyu açacağını sorar. Klasörün yolunu yazabilir veya "Choose a folder" düğmesiyle seçebilirsiniz.

## Çalıştırma

```sh
ledger-git                  # bulunduğunuz dizindeki repo, terminalde
ledger-git ~/projem         # başka bir repo
ledger-git --gui ~/projem   # pencerede
ledger-git --gui            # bulunduğunuz dizindeki repo, orada repo yoksa sorar
ledger-git --help
ledger-git --version
```

Hatada açıklama standart hata çıkışına yazılır ve çıkış kodu 1 olur.

### Kaynaktan derleme

Terminal ekranı Rust 1.88 veya üstüyle derlenir:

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
| `/` | Commit'lerde arar, süzgeçler aşağıdadır. `Enter` başlatır, geçmişte `Esc` aramadan çıkar |
| `f` | Uzak repolardan `git fetch` yapar |
| `m` | Seçili commit'in mesajının tamamını gösterir |
| `b` | Yerel dalları listeler, `Enter` seçilene geçer |
| `a` | Yalnızca bulunulan dalın veya bütün dalların geçmişini gösterir |
| `r` | Repoyu yeniden okur. Seçili commit, dosya ve kaydırma konumu korunur |
| `?` | Tuşları listeler |
| `Esc` | Çalışan git komutunu iptal eder (dal geçişi dışında), açık pencereyi kapatır |
| `q` | Çıkar. Bir işlem sürüyorsa önce `Esc` ister |
| `Ctrl+C` | Hemen çıkar ve süren işlemi iptal eder |

Bulunulan dalın uzak karşılığından kaç commit ileride ve geride olduğu dal adının yanında `↑2 ↓1` biçiminde yazar.

### Arama ve süzgeçler

Düz metin mesajda, yazarda ve commit kimliğinde aranır. Süzgeçleri metinle ve birbirleriyle birleştirebilirsiniz:

| Süzgeç | Anlamı |
| --- | --- |
| `author:ada` | Yazarı |
| `since:2026-01-31`, `since:30d` | Bu günden veya 30 gün öncesinden beri (`w` hafta) |
| `until:2026-01-31`, `until:8w` | Bu güne veya 8 hafta öncesine kadar |
| `file:src/main.rs` | Bir dosyanın geçmişi, yeniden adlandırmalar dahil |
| `code:"fn main"` | Bu metni ekleyen veya çıkaran commit'ler (`git log -S`) |

Boşluk içeren değerleri tırnak içine alabilirsiniz.

### Pencere

Üstteki çubukta reponun adı, bulunulan dal ve dört sayfa vardır: Changes, History, Stashes, Statistics. History sayfasında solda dallar ve etiketler, sağda commit listesi durur. Seçilen commit'in mesajı, dosyaları ve farkı listenin altında görünür. En alttaki satır repo yolunu ve süren işi yazar.

`Ctrl+K` (macOS'ta `⌘K`) komut listesini açar. Bütün işlere, dallara ve etiketlere adının birkaç harfini yazarak ulaşabilirsiniz. Yukarıdaki tuşlar pencerede de geçerlidir, farkları:

| Tuş | İş |
| --- | --- |
| `1` `2` `3` `4` | Değişiklikler, geçmiş, stash'ler, istatistikler. `Ctrl` ile de çalışır |
| `Enter` | Commit listesinden dosyalara, dosyalardan farka geçer |
| `Esc` | Bir adım geri gider veya çalışan işi iptal eder |
| `c` | Commit mesajına geçer. `Ctrl+S` veya `Ctrl+Enter` commit atar |
| `b` | Komut listesini dal geçişi için açar |
| `v` | Farkı bir veya iki sütunda gösterir |
| `t` | Açık ve koyu tema arasında geçer |
| `Shift` ile tıklama | Seçili commit ile tıklananı karşılaştırır |
| `Ctrl+C` | İşaretli fark satırlarını kopyalar |
| `Ctrl+F` | Aramayı açar |
| `Ctrl+R` | Repoyu yeniden okur |
| `Ctrl+Q`, `Ctrl+W` | Çıkar ve süren git işlemini durdurur |

macOS'ta `Ctrl` yerine `⌘` kullanabilirsiniz. Aynı işler menü çubuğunda da durur.

- **Değişiklikler:** Solda "Not staged" ve "Staged" diye gruplanmış dosyalar, altında commit mesajı, sağda seçili dosyanın farkı durur. Çakışan dosyada iki tarafın ne yaptığı farkın üstünde yazar. Parçaları "Stage hunk" ile, tek satırı başındaki `+` veya `-` işaretine tıklayarak, birkaç satırı fareyle işaretleyip `s` veya `u` ile stage ya da unstage edebilirsiniz.
- **Commit düğmeleri:** "New branch" o commit'ten yeni dal açar ve ona geçer, "New tag" etiketler, "Compare" karşılaştırmanın ilk ucunu seçer, "Copy id" kimliği kopyalar.
- **Dosya düğmeleri:** "File history" dosyanın geçmişini, "Blame" her satırı yazan commit'i gösterir. Blame'de bir satıra tıklamak o commit'i açar.
- **Stash'ler:** İçerikleri diğer farklar gibi görünür. Uygulamak stash'i silmez, stage durumunu geri getirmez.
- **İstatistikler:** Commit, yazar ve dosya sayıları, son 53 haftanın günlük commit takvimi ve en etkin yazarlar.
- Eklenen satırlar `+`, silinenler `-` işareti ve renkle ayrılır.
- Açık veya koyu renkler başlangıçta sisteme uyar. Dar pencerede dal listesi gizlenir ve fark tek sütuna iner.

## Nasıl çalışır

- Bütün işler `git` komutuyla yapılır, bu yüzden hook'larınız ve git ayarlarınız geçerlidir. Çıktı `--porcelain=v2 -z` gibi makine için tasarlanmış biçimlerde okunur.
- Dosya yolları kabuktan geçmez, `--` işaretinden sonra verilir ve desen sayılmaz. Stage ve unstage yalnızca seçilen girdiyi değiştirir. Boşluk, satır sonu, Türkçe harf veya `*` içeren adlar bu nedenle sorunsuzdur.
- Parça, `git apply --cached` ile yalnızca index'e uygulanır, önce `--check` ile denetlenir. Dosya, farkın gösterilmesinden sonra değiştiyse hiçbir şey yapılmaz ve bu yazılır. Yeni, silinen ve sembolik bağ olan dosyalarda tek parça dosyanın bütünüdür.
- Dala `git switch --no-guess` ile, zorlamadan geçilir. Git reddederse açıklaması gösterilir. Yarıda kalıp dosyaları karıştırmasın diye geçiş `Esc` ile iptal edilmez.
- Yeni dal `git switch -c`, stash `git stash push --include-untracked` ve `git stash apply` ile oluşturulur ve uygulanır. Hiçbiri zorlanmaz.
- Tek satır için, seçilen satırlardan yeni bir parça hazırlanır ve o da `git apply --cached` ile, denetlenerek uygulanır.
- `git fetch` hiçbir zaman parola sormaz ve en çok beş dakika sürer. Kayıtlı kimlik bilgisi yetmezse git'in hatası gösterilir.
- Sözdizimi renkleri programın içindeki küçük bir çözümleyiciden gelir, ek bağımlılık yoktur. Dil dosya adından anlaşılır.
- Aranan metin büyük küçük harf ayırmaz, `code:` ayırır. En az dört haneli onaltılık bir metin commit kimliğinin başı olarak da denenir.
- Dışarıdaki değişiklikleri görmek için repoya en sık iki saniyede bir yeniden bakılır. Bakmak uzun sürüyorsa ara, süresinin on katına çıkar. Değişiklik yoksa ekrana dokunulmaz.
- Commit mesajı standart girdiden gider. Hook commit'i reddederse çıktısı gösterilir ve mesajınız kaybolmaz.
- Bir birleştirme sürerken commit penceresi git'in hazırladığı mesajla (yorum satırları olmadan) açılır.
- Geçmiş 200'lük sayfalarla, listede ilerledikçe yüklenir.
- Git `PATH` içinde aranır. Finder'dan açılan bir uygulamaya kısa bir `PATH` verildiği için sonuna `/opt/homebrew/bin`, `/usr/local/bin` ve `/opt/local/bin` eklenir. Göreli dizinler çıkarılır, böylece bir reponun içindeki program git yerine çalıştırılamaz. Windows'ta `PATH` sonuna `C:\Program Files\Git\cmd` eklenir.
- Git arka planda çalışır, aynı anda tek iş yürür. Bir stage sürerken başka dosyalarda bastığınız stage tuşları sıraya alınır. Okumalar 30 saniyeyle, fetch 5 dakikayla, diğer değişiklikler 10 dakikayla sınırlıdır. Pencerenin iş parçacığı git'i beklemez.
- İptal, zaman aşımı veya çıkışta git ve başlattığı hook'lar birlikte durdurulur. Commit oluştuktan sonraki bir hook durdurulursa commit'in atıldığı yazılır. `SIGTERM`, `SIGINT` ve `SIGHUP` geldiğinde de terminal eski hâline döner. Terminal penceresi kapanırsa program kendiliğinden sonlanır.
- Gezinmek repoya yazmaz: `textconv` ve `fsmonitor` programları bu sırada çalıştırılmaz. Temizleme filtreleri (`filter.*.clean`, örneğin Git LFS) git'in karşılaştırması için gerekli olduğundan çalışabilir.
- Git ve hook'lar terminalden ayrı bir oturumda çalışır, ekranın üzerine yazamaz. Windows'ta kendi gizli konsollarında çalışırlar. Durdurmak için o konsola `Ctrl+C` gönderilir, süre dolunca kalan süreçler bir iş nesnesiyle (job object) sonlandırılır.
- Dosya içeriğindeki ve adlardaki kontrol karakterleri kaçışlı yazılır, terminale komut olarak ulaşmaz.

| Dosya | Konu |
| --- | --- |
| `src/process.rs` | Süreç çalıştırma, zaman ve boyut sınırı, iptal |
| `src/console.rs` | Windows konsolu |
| `src/git.rs`, `src/git/` | Git komutları ve çıktılarının okunması |
| `src/app.rs`, `src/app/` | Terminalin ve pencerenin ortak durumu, tuşlar, dal grafiği, arka plan işleri |
| `src/opening.rs` | Yol verilmeden açılış: uygulama olarak mı başladı, hangi repo açılacak |
| `src/syntax.rs`, `src/syntax/` | Fark ve blame için sözdizimi renkleri |
| `src/ui.rs`, `src/ui/` | Terminal ekranının çizimi |
| `src/gui.rs`, `src/gui/` | Pencere (GPUI, yalnızca `gui` özelliğiyle) |
| `src/terminal.rs` | Terminalin açılıp kapanması, olay döngüsü |

Programın logosu bu proje için çizildi. Penceredeki simgeler [Lucide](https://lucide.dev) projesindendir ve programa gömülüdür. Lisansı `assets/icons/LICENSE` dosyasındadır.

Denetimler:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --all-targets --features gui -- -D warnings
cargo test --locked --features gui
```

## Sınırlar

- **macOS'ta denenenler** (macOS 27.3, Apple M4, git 2.55): Testlerin tamamı ve terminal ekranı. Boşluk, Türkçe harf ve ayrık Unicode (NFD) içeren adlar, program açıkken dışarıdan değişen dosya, 30.000 commit'lik repo, 400.000 satırlık fark, ikili dosya, çakışma, dalsız HEAD, ek çalışma dizini, alt modül, reddeden hook, boş repo ve repo olmayan klasör denendi. `Ctrl+C`, `SIGTERM` ve kapanan terminalden sonra git süreci veya `index.lock` kalmadığı denetlendi. Pencerede açık ve koyu renkler, Retina ekran, küçük boyut, klasör seçme penceresinin açılıp iptal edilmesi, menü çubuğu, `⌘` kısayolları ve kapanış denendi.
- **macOS'ta denenmeyenler:** `ledger-git.app` paketinin Finder'dan açılışı, klasör seçme penceresinde bir klasörün seçilmesi, fareyle tıklama ve satır işaretleme, git'in hiç kurulu olmadığı bir Mac, gerçek bir Intel Mac (Intel sürümü Rosetta ile denendi) ve daha eski macOS sürümleri. Uygulama paketi yalnızca Linux'ta, aynı klasör yapısı, kısa `PATH` ve `/` dizini ile denendi.
- **Windows:** Testler GitHub'ın Windows Server 2022 makinesinde çalışır, pencere orada yazılımla çizimle birkaç saniye açılıp ekran görüntüsüne bakıldı. Programı Windows'ta henüz kimse elle kullanmadı. Pencere, çift tıklamayla açıldığında yanında kısa süre bir konsol görünebilir. Terminal ekranında yapıştırılan metin tek tek basılmış tuşlar gibi gelir, bu yüzden metni yalnızca commit mesajına veya aramaya yapıştırabilirsiniz.
- Git'in açıklamaları sistem dilinde gelir, pencerenin geri kalanı İngilizcedir.
- Linux'ta "Choose a folder" masaüstünün dosya seçme hizmetini (xdg-desktop-portal) ister. Hizmet yoksa bunu yazar, yolu elle girebilirsiniz. Hizmetin olduğu bir masaüstünde denenmedi.
- Pencerenin önceki görünümü Linux'ta sanal bir X11 ekranında (Xvfb) ve yazılımla çizimle denendi. Bugünkü görünüm orada henüz denenmedi. Wayland, gerçek ekran kartı ve sistem temasının kendiliğinden izlenmesi denenmedi.
- Satır satır stage, stash, karşılaştırma, blame, istatistik, dal ve etiket oluşturma yalnızca penceredendir. Terminal ekranında süzgeçler, fetch ve ileri geri sayısı vardır.
- Yeni, silinen ve sembolik bağ olan dosyalar satır satır stage edilemez. Çakışan dosyalar ve türü değişen dosyalar parçalanamaz. Parça stage edildiğinde dosyanın çalıştırma izni değişikliği stage edilmez.
- Dal ve etiket silme, uzak dalı izleyen yerel dal açma yoktur. Bir uzak dalın commit'inden yeni dal açabilirsiniz.
- Dal geçişi sürerken program kapatılırsa git durdurulur ve dosyaların bir kısmı değişmiş kalabilir.
- Stash silme (`drop`, `pop`), tek dosyalık stash, amend, pull ve çakışma çözme yoktur. Çakışan dosya işaretleriyle gösterilir, düzenlemek için bir metin düzenleyici gerekir.
- Fetch yerel bir bare repo ve parola isteyen yerel bir sunucuyla denendi. İnternetteki bir sunucu ve SSH denenmedi.
- Pencere açıkken başka bir repoya geçilemez, programı yeniden başlatmanız gerekir. Son açılan repoların listesi yoktur. Bunun için kişisel dizin yollarını diskte saklamak gerekirdi, repo yolunu komut satırından verebilirsiniz.
- Fark metni harf harf değil, satır satır işaretlenir. Sözdizimi renkleri yaklaşıktır ve bilinen dillerle sınırlıdır.
- Arama mesaj ve yazar için ayrı ayrı en yeni 1000 eşleşmeyi gösterir. Arama sonuçlarında dal grafiği çizilmez.
- Dal grafiği yalnızca pencerede çizilir ve en çok 9 şerit gösterir. Tarihi ebeveyninden eski olan bir commit'in ebeveyn çizgisi çizilmeyebilir.
- Pencerenin ve terminal ekranının metinleri İngilizcedir.
- Hata ve mesaj metninin en son 500 satırı gösterilir. Pencere en az 560x380 boyutundadır.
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
- Program `SIGKILL` ile öldürülürse o sırada süren git işlemi arkada kalabilir. Windows'ta git de programla birlikte sonlanır ve `index.lock` dosyası kalabilir.
- `GIT_DIR` ve `GIT_WORK_TREE` gibi değişkenler dikkate alınmaz, repo yalnızca verilen yoldan bulunur. Bare repo açılmaz.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki açık kaynak kütüphanelerin ve simgelerin lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır. Değişiklikler [CHANGELOG.md](CHANGELOG.md), güvenlik bildirimi [SECURITY.md](SECURITY.md) dosyasındadır.
