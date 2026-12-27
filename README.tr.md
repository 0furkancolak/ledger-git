<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Ledger Git logosu">

<h1>Ledger Git</h1>

Geçmişi ve farkları gösteren, tek bir satırı bile stage edebilen ve geçmişi hiç değiştirmeyen, terminalde ve pencerede çalışan git istemcisi.

[Web sitesi](https://ledger-git.nafru.com/) | [İndirme](https://github.com/0furkancolak/ledger-git/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

[English](README.md) | Türkçe | [Deutsch](README.de.md)

[![Son sürüm](https://img.shields.io/github/v/release/0furkancolak/ledger-git?label=s%C3%BCr%C3%BCm)](https://github.com/0furkancolak/ledger-git/releases/latest)
[![CI durumu](https://github.com/0furkancolak/ledger-git/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/ledger-git/actions/workflows/ci.yml)
[![Lisans: Apache-2.0](https://img.shields.io/badge/lisans-Apache--2.0-blue)](LICENSE)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ekran-koyu.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/ekran.png">
  <img src="docs/ekran.png" alt="Ledger Git penceresi: solda dallar ve etiketler, üstte dal grafiğiyle commit listesi, altta seçili commit, dosyaları ve farkı">
</picture>

## Yanlış bir düğme, silinen yarım gün

Birçok git arayüzünde değişiklikleri atma, hard reset ve zorla push, commit düğmesinin birkaç piksel ötesinde durur. Komut satırında ise değişen tek bir satırı commit'e almak sabır ister.

Ledger Git tehlikeli komutları dışarıda bırakır. Push, reset, rebase, amend, değişiklik silme ve zorla dal geçişi yoktur. Geçmişi okuyabilir, dosyaları, parçaları ya da tek tek satırları seçip commit edebilirsiniz. Dosyalarınız yalnızca dal değiştirdiğinizde, yeni dal açtığınızda, stash oluşturduğunuzda veya uyguladığınızda değişir. Git, kaydedilmemiş işin üzerine yazacak işlemi reddeder. Kendi hook'larınız yine de dosya değiştirebilir.

## Özellikler

- **Tam istediğinizi stage eder.** Dosyanın tamamı, bir parça ya da pencerede `+` veya `-` işaretine tıklayarak tek bir satır.
- **Tarif ederek arar.** `author:ada since:30d file:src/main.rs code:"fn main"` gibi süzgeçler birleştirilebilir.
- **Bir satırın nereden geldiğini gösterir.** Dosya geçmişi ve blame, satırı yazan commit'e götürür.
- **Dalları gösterir.** Dal grafiği, dal geçişi, herhangi bir commit'ten yeni dal ve etiket vardır.
- **Karşılaştırır ve kenara koyar.** İki commit karşılaştırılabilir, stash oluşturulup uygulanabilir.
- **Kendi git'inizi kullanır.** Her iş `git` komutuyla yapılır, bu yüzden ayarlarınız ve hook'larınız geçerlidir. Hook commit'i reddederse nedeni görünür ve mesajınız kaybolmaz.
- **İki görünümü vardır.** Terminal ekranı ve açık ya da koyu renkli bir pencere. `⌘K` veya `Ctrl+K` her komutu adıyla bulur.

## Kurulum

`git` 2.31 veya üstü gerekir. Bütün paketler pencereyi de içerir.

### macOS

[Homebrew](https://brew.sh) ile. Mac paketi Apple Silicon ve Intel işlemcide çalışır.

```sh
brew install --cask 0furkancolak/tap/ledger-git
```

### Windows

[Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install ledger-git
```

### Kurulum dosyaları

[Son sürümün sayfasında](https://github.com/0furkancolak/ledger-git/releases/latest) Mac için `.dmg`, Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`, diğer Linux sistemleri için `.tar.gz` bulunur. Mac paketi imzalı ve Apple onaylıdır. Windows dosyası imzasızdır, bu yüzden Windows açılışta uyarır.

### Kaynaktan derleme

Rust 1.88 veya üstü, pencere için 1.101 veya üstü gerekir:

```sh
git clone https://github.com/0furkancolak/ledger-git
cd ledger-git
cargo install --locked --path .                  # yalnızca terminal
cargo install --locked --path . --features gui   # pencereyle birlikte
```

Linux'ta pencere için ek paketler gerekir. Listesi [ayrıntılı kullanım sayfasındadır](docs/usage.tr.md#kaynaktan-derleme).

## Hızlı başlangıç

```sh
ledger-git                  # bulunduğunuz dizindeki repo, terminalde
ledger-git ~/project        # başka bir repo
ledger-git --gui ~/project  # pencerede
ledger-git --gui            # burada repo yoksa hangisini açacağını sorar
```

Pencerede Changes, History, Stashes ve Statistics sayfaları üsttedir. İki görünümde de en çok işe yarayan tuşlar:

| Tuş | İş |
| --- | --- |
| `Tab` | Terminal ekranında panel değiştirir |
| `Boşluk` | Seçili dosyayı veya parçayı stage ya da unstage eder |
| `n`, `p` | Sonraki, önceki parçaya geçer |
| `c` | Commit mesajını açar, `Ctrl+S` commit atar |
| `/` | Geçmişte arar |
| `b` | Dal değiştirir |
| `f` | `git fetch` yapar |
| `?` | Bütün tuşları listeler |

## Sınırlar

- **Push ve pull yoktur.** İkisi de terminaldeki `git` ile yapılır. Çakışmalar gösterilir ama burada çözülemez. Dal, etiket ve stash silinemez.
- Tek satır stage etme, stash, blame, karşılaştırma, istatistik, dal ve etiket oluşturma yalnızca penceredendir.
- Dal geçişi sürerken program kapatılırsa git durdurulur ve dosyaların bir kısmı değişmiş kalabilir.
- macOS 27.3 üzerinde, Apple M4 ile denendi. Paketlenmiş uygulama, fareyle tıklama, gerçek bir Intel Mac ve eski macOS sürümleri denenmedi.
- **Windows'ta henüz kimse elle kullanmadı.** Testler orada çalışır, pencere GitHub'ın bir makinesinde birkaç saniye açıldı.
- Pencerenin bugünkü görünümü Linux'ta denenmedi. Wayland, gerçek bir uzak sunucu, SSH ve imzalı commit hiç denenmedi.
- Arayüz İngilizcedir.

[Sınırların tamamı](docs/usage.tr.md#sınırlar)

## Belgeler

- [Ayrıntılı kullanım](docs/usage.tr.md): bütün tuşlar ve süzgeçler, pencere, çalışma biçimi ve bütün sınırlar
- [Değişiklikler](CHANGELOG.md) (İngilizce)

## Katkı

Hatalar ve öneriler için [issue sayfasını](https://github.com/0furkancolak/ledger-git/issues) kullanabilirsiniz. Testleri `cargo test` çalıştırır. Güvenlik sorunları herkese açık issue olarak yazılmamalıdır. Özel bildirimin yolu [SECURITY.md](SECURITY.md) dosyasındadır.

## Destek

Ledger Git işinize yarıyorsa [GitHub Sponsors](https://github.com/sponsors/nafrucom) üzerinden destek olabilirsiniz. Destek olsanız da olmasanız da bütün özellikler ücretsiz kalır. Diğer konular için [Nafru iletişim sayfasını](https://nafru.com/tr/iletisim) kullanabilirsiniz.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki yazılımların lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.
