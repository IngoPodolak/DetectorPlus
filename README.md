# Detector+

Desktop-App zum Einstellen von Präsenz- und Bewegungsmeldern.

- **Bluetooth®-Melder** (230 V und DALI-2): finden, verbinden (auch per MAC-Adresse), alle Einstellungen,
  DALI-Zonen, Taster, Funktionen, Werkzeuge, Vorlagen, PIN, Ereignisprotokoll.
- **Firmware-Update** offline aus einem Firmware-Paket, Modi „Alle automatisch“, „Nur nach Auswahl“, „Alle manuell“.
- **Infrarot-Melder** über einen BLE-IR-Adapter: Serien 41-400 / 41-700 und 41 weitere IR-Melder
  (Standard, DALI Broadcast, DALI Basic/Comfort, Duo) mit Bedienung, Schnellkonfiguration, Status,
  Zonen, EnOcean, Light tuning, Lux-Messung; Konfigurationen als `.brg` speichern und weitergeben.
- **Handbücher** offline speichern, **Demo-Melder** zum Ausprobieren ohne Hardware.
- Ansichten: Smartphone, Smartphone quer, Tablet, Tablet hochkant (Seitenmenü → Ansicht).

## Download

Fertige Programme stehen unter **Releases**:

| System | Datei |
|---|---|
| Windows 10/11 (64 Bit) | `DetectorPlus-windows-x64.zip` → `Detector+.exe` starten |
| macOS (Apple Silicon / Intel) | `DetectorPlus-macos-…zip` → `Detector+.app` (beim ersten Start Rechtsklick → Öffnen) |
| Linux Debian/Ubuntu | `DetectorPlus-linux-x64.deb` installieren |
| Linux Flatpak | `DetectorPlus-linux-x64.flatpak` → `flatpak install --user …` |
| Linux (x64, ohne Installation) | `DetectorPlus-linux-x64.tar.gz` → `./detector-plus` (BlueZ nötig) |
| Android 8+ (64 Bit) | `DetectorPlus-android.apk` (noch ohne Bluetooth) |

iOS ist geplant, aber noch nicht enthalten.

## Selbst bauen

```
cargo build --release
```

Linux braucht dazu `libdbus-1-dev`, `libgtk-3-dev`, `pkg-config`.
Android: im Ordner `android/` mit `cargo apk build --release` (Android-SDK und -NDK nötig).
Eine neue Version entsteht, wenn ein Tag `v…` (z. B. `v1.0.0`) gepusht wird.

## Hinweis

Unabhängiges Projekt, nicht vom Hersteller der Melder unterstützt oder geprüft. Benutzung auf eigene Verantwortung.
Verhalten und Telegramme sind in `MECHANICS.md` beschrieben.
