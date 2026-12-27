<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Logo von Ledger Git">

<h1>Ledger Git</h1>

Ein Git-Client für Terminal und Desktop, der Verlauf und Diffs zeigt, einzelne Zeilen stagt und den Verlauf nie umschreibt.

[Website (Englisch)](https://ledger-git.nafru.com/en/) | [Download](https://github.com/0furkancolak/ledger-git/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

[English](README.md) | [Türkçe](README.tr.md) | Deutsch

[![Neueste Version](https://img.shields.io/github/v/release/0furkancolak/ledger-git?label=Version)](https://github.com/0furkancolak/ledger-git/releases/latest)
[![Status der CI](https://github.com/0furkancolak/ledger-git/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/ledger-git/actions/workflows/ci.yml)
[![Lizenz: Apache-2.0](https://img.shields.io/badge/Lizenz-Apache--2.0-blue)](LICENSE)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ekran-koyu.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/ekran.png">
  <img src="docs/ekran.png" alt="Das Fenster von Ledger Git: links Branches und Tags, oben die Commits mit Branch-Graph, darunter der gewählte Commit mit Dateien und Diff">
</picture>

## Ein falscher Klick, und ein halber Tag ist weg

In vielen Git-Clients liegen Verwerfen, Hard Reset und Force Push wenige Pixel neben dem Commit-Knopf. Auf der Kommandozeile braucht es Geduld, eine einzelne geänderte Zeile in einen Commit zu bringen.

Ledger Git lässt die gefährlichen Befehle weg. Push, Reset, Rebase, Amend, das Verwerfen von Änderungen und erzwungene Branch-Wechsel gibt es nicht. Sie lesen den Verlauf, wählen Dateien, Hunks oder einzelne Zeilen und committen sie. Ihre Dateien ändern sich nur, wenn Sie einen Branch wechseln oder anlegen oder einen Stash erstellen oder anwenden. Git verweigert alles, was ungespeicherte Arbeit überschreiben würde. Ihre eigenen Hooks können trotzdem Dateien ändern.

## Funktionen

- **Genau das stagen, was Sie meinen.** Ganze Dateien, Hunks oder im Fenster eine einzelne Zeile per Klick auf ihr `+` oder `-`.
- **Suchen per Beschreibung.** Filter wie `author:ada since:30d file:src/main.rs code:"fn main"` lassen sich kombinieren.
- **Wissen, woher eine Zeile kommt.** Dateiverlauf und Blame führen zu dem Commit, der sie geschrieben hat.
- **Branches im Blick.** Ein Graph, Branch-Wechsel sowie neue Branches und Tags von jedem Commit aus.
- **Vergleichen und beiseitelegen.** Zwei Commits vergleichen, Stashes erstellen und anwenden.
- **Ihr eigenes Git.** Alles läuft über den Befehl `git`, Ihre Einstellungen und Hooks gelten also. Lehnt ein Hook den Commit ab, sehen Sie den Grund, und Ihre Nachricht bleibt erhalten.
- **Zwei Ansichten.** Ein Terminalbildschirm und ein Fenster mit hellen und dunklen Farben. `⌘K` oder `Ctrl+K` findet jeden Befehl beim Namen.

## Installation

Sie brauchen `git` 2.31 oder neuer. Alle Pakete enthalten das Fenster.

### macOS

Mit [Homebrew](https://brew.sh). Das Mac-Paket läuft auf Apple Silicon und Intel.

```sh
brew install --cask 0furkancolak/tap/ledger-git
```

### Windows

Mit [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install ledger-git
```

### Installationsdateien

Auf [der Seite der neuesten Version](https://github.com/0furkancolak/ledger-git/releases/latest) liegen `.dmg` für den Mac, `-setup.exe` für Windows, `.deb` für Debian und Ubuntu und ein `.tar.gz` für andere Linux-Systeme. Das Mac-Paket ist signiert und von Apple freigegeben. Die Windows-Datei ist nicht signiert, deshalb warnt Windows beim Öffnen.

### Aus dem Quellcode

Mit Rust 1.88 oder neuer, für das Fenster 1.101 oder neuer:

```sh
git clone https://github.com/0furkancolak/ledger-git
cd ledger-git
cargo install --locked --path .                  # nur Terminal
cargo install --locked --path . --features gui   # mit Fenster
```

Unter Linux braucht das Fenster einige weitere Pakete. Sie stehen in [der englischen Referenz](docs/usage.md#building-from-source).

## Schnellstart

```sh
ledger-git                  # das Repository des aktuellen Verzeichnisses, im Terminal
ledger-git ~/project        # ein anderes Repository
ledger-git --gui ~/project  # im Fenster
ledger-git --gui            # fragt nach einem Repository, wenn hier keines ist
```

Im Fenster liegen oben die Seiten Changes, History, Stashes und Statistics. Die nützlichsten Tasten in beiden Ansichten:

| Taste | Wirkung |
| --- | --- |
| `Tab` | Wechselt im Terminal den Bereich |
| `Leertaste` | Stagt die gewählte Datei oder den Hunk oder nimmt sie zurück |
| `n`, `p` | Nächster, vorheriger Hunk |
| `c` | Öffnet die Commit-Nachricht, `Ctrl+S` committet |
| `/` | Durchsucht den Verlauf |
| `b` | Wechselt den Branch |
| `f` | Führt `git fetch` aus |
| `?` | Listet alle Tasten auf |

## Grenzen

- **Push und Pull gibt es nicht.** Beides bleibt bei `git` im Terminal. Konflikte werden angezeigt, lassen sich hier aber nicht lösen. Branches, Tags und Stashes können nicht gelöscht werden.
- Einzelne Zeilen, Stashes, Blame, Vergleich, Statistik und das Anlegen von Branches oder Tags gibt es nur im Fenster.
- Schließen Sie das Programm nicht während eines Branch-Wechsels. Git wird dann angehalten, und ein Teil der Dateien kann schon geändert sein.
- Getestet unter macOS 27.3 auf einem Apple M4. Die gepackte App, Mausklicks, ein echter Intel-Mac und ältere macOS-Versionen wurden nicht getestet.
- **Unter Windows hat es noch niemand von Hand benutzt.** Die Tests laufen dort, und das Fenster war auf einem Rechner von GitHub einige Sekunden offen.
- Das heutige Aussehen des Fensters wurde unter Linux noch nicht getestet. Wayland, ein echter entfernter Server, SSH und signierte Commits wurden gar nicht getestet.
- Die Oberfläche ist auf Englisch.

[Alle Grenzen](docs/usage.md#limits) (auf Englisch)

## Dokumentation

- [Ausführliche Referenz](docs/usage.md) (auf Englisch): alle Tasten und Filter, das Fenster, die Arbeitsweise und alle Grenzen
- [Änderungen](CHANGELOG.md) (auf Englisch)

## Mitmachen

Fehler und Ideen sind in [den Issues](https://github.com/0furkancolak/ledger-git/issues) willkommen. `cargo test` führt die Tests aus. Sicherheitsprobleme gehören nicht in ein öffentliches Issue. [SECURITY.md](SECURITY.md) beschreibt die private Meldung.

## Unterstützung

Wenn Ihnen Ledger Git nützt, können Sie das Projekt über [GitHub Sponsors](https://github.com/sponsors/nafrucom) unterstützen. Alle Funktionen bleiben in jedem Fall kostenlos. Für alles andere gibt es [die Kontaktseite von Nafru](https://nafru.com/de/kontakt).

## Lizenz

[Apache-2.0](LICENSE). Die Lizenzen der enthaltenen Software stehen in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
