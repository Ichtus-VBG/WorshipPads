<div align="center">

# Worship Pads

**Ambient worship pads in elke toonsoort, te spelen vanuit een setlist, het toetsenbord of een MIDI-controller.**

[English](README.md)

![Worship Pads speelt "Way Maker" in E vanuit een setlist](docs/images/main-window-dutch.png)

</div>

Worship Pads is een kleine, gratis desktop-app die de warme, langzaam bewegende pad speelt die onder een worship-set
ligt. Kies een toonsoort of loop door de liederen van de setlist, en de pad fadet vloeiend naar de nieuwe toonsoort.

Het is één programma van ongeveer 10 MB: geen installatie, geen samplebibliotheek, geen account. De klank wordt live
gesynthetiseerd, dus elke toonsoort klinkt even goed, en de app is gebouwd om een hele dienst door te spelen.

## Mogelijkheden

- **Alle 12 toonsoorten**, met vloeiende crossfades.
- **Vier klankkleuren** (Warm, Helder, Zacht, Orgel) en **vier akkoorden**: 1 – 5 (zonder terts), Majeur, Mineur en Sus2.
- **Schuiven** voor helderheid, shimmer, galm, beweging en fade-tijd.
- **Setlists** met per lied een toonsoort, akkoord en desgewenst een **eigen klank**; met *Vorige* en *Volgende* loop je erdoorheen.
- **MIDI**: noten en Program Changes kiezen toonsoorten, en elke regelaar koppel je met **MIDI learn** aan een knop, fader of pedaal.
- **Pickup**, zodat de klank nooit verspringt als een knop anders staat dan de instelling.
- **Handsfree**: spatie voor Play/Stop, pijltjes en PageUp/PageDown voor de setlist (zo werken de meeste bladomslagpedalen).
- **Keuze van audio-uitgang**, bijvoorbeeld een aparte uitgang van je audio-interface naar de mengtafel.
- **Nederlands en Engels**, volgens de taal van je systeem.

## Downloaden

Download het bestand voor jouw computer bij de [nieuwste release](https://github.com/Ichtus-VBG/WorshipPads/releases/latest):

| Computer | Bestand |
| --- | --- |
| Windows, de meeste pc's (Intel of AMD) | `WorshipPads-windows-x64.exe` |
| Windows op ARM (bijvoorbeeld Snapdragon-laptops) | `WorshipPads-windows-arm64.exe` |
| Mac, Apple Silicon of Intel | `WorshipPads-macos-universal.zip` |

Op Windows start je gewoon de `.exe`. Op een Mac pak je de zip uit en sleep je **Worship Pads** naar *Programma's*.

**De eerste keer openen:** de app is nog niet ondertekend met een betaald ontwikkelaarscertificaat.

- **Windows:** bij de SmartScreen-melding klik je op *Meer informatie* en dan *Toch uitvoeren*.
- **macOS:** rechtsklik op de app, kies *Open* en bevestig met *Open*. Op nieuwe macOS-versies kan het nodig zijn om
  *Systeeminstellingen → Privacy en beveiliging → Open toch* te gebruiken.

## Gebruik

- **Spelen:** klik een toonsoort om te starten, dezelfde toonsoort nogmaals om te stoppen. De grote knop onder de
  toetsen wisselt tussen **Stop** en **Play**; Play start de laatst gespeelde toonsoort opnieuw.
- **Setlist:** klik in het tabblad *Setlist* op **Bewerken** om liederen met titel, toonsoort en akkoord toe te voegen.
  Tijdens de dienst klik je een lied aan of gebruik je **Vorige** en **Volgende**.
- **Klank per lied:** start het lied, stel de klank in en klik op **Klank opslaan in lied**. Aanpassingen tijdens een lied
  zijn tijdelijk tot je ze opslaat; volume en fade-tijd blijven voor de hele dienst gelijk.
- **MIDI:** noten (elk octaaf) en Program Change 0–11 kiezen C t/m B, Program Change 12 is stop. In het tabblad *MIDI*
  koppel je met *Learn* knoppen aan Play, Stop, Vorig lied, Volgend lied, de schuiven en (met *Learn 12 knoppen*) de
  toonsoorten, handig voor controllers zoals de Korg nanoKONTROL2 die alleen CC sturen.
- **Pickup:** staat een knop anders dan de instelling, dan neemt hij het pas over zodra je hem langs die waarde draait.
  In het tabblad *Klank* zie je waar de knop staat, bijvoorbeeld *knop op 80% →*.
- **Sneltoetsen:** spatie = Play/Stop, → of PageDown = volgend lied, ← of PageUp = vorig lied, Esc = MIDI learn annuleren.

Instellingen en setlists worden automatisch bewaard in `%APPDATA%\Worship Pads\data\app.ron` (Windows) en
`~/Library/Application Support/Worship-Pads/app.ron` (macOS).

## Zelf bouwen

Zie de Engelse [README](README.md#building-from-source). Kort: installeer [Rust](https://rustup.rs) 1.95 of nieuwer en
voer `cargo run --release` uit. Op een Mac kun je ook dubbelklikken op `scripts/install-mac.command`: dat installeert
wat nodig is, bouwt de app en zet hem in *Programma's*.

## Licentie

Naar keuze onder de [Apache-licentie 2.0](LICENSE-APACHE) of de [MIT-licentie](LICENSE-MIT).
