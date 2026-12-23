**Neu in 1.2.2 / New in 1.2.2**
- Bluetooth-Melder: Wer einen verbundenen Melder verlässt, findet ihn sofort wieder in der Liste –
  die Suche startet nach dem Trennen (und nach einem fehlgeschlagenen Verbinden) von selbst neu.

**Neu in 1.2.1 / New in 1.2.1**
- **Android:** Heruntergeladene Handbücher (PDF) öffnen sich jetzt in der PDF-App des Handys; auch
  Website-, E-Mail- und Telefon-Links funktionieren. Die Handbücher kommen direkt von der Niko-Website.
- Keine persönlichen Daten mehr in der App: neutraler App-Name `app.detectorplus` (Android) bzw.
  `app.detectorplus.DetectorPlus` (Linux/Mac), keine Ordnerpfade und kein Link zur Download-Seite.
  **Android einmalig:** die alte Detector+-App danach deinstallieren (sie gilt als andere App).
- Darstellung: Universal-RC-Suche ohne überlappende Kopfzeile und nur mit BLE-IR-Adaptern; lange
  Fortschrittstexte (z. B. DALI-Zonen) brechen um, statt die Seite zu verbreitern.

**Neu in 1.2.0 / New in 1.2.0**
- **Deutsch und English:** Die ganze App gibt es jetzt auch auf Englisch. Umschalten im Seitenmenü
  oder unter Info → „Sprache / Language“; „System“ folgt der Sprache des Geräts.
  The whole app is now also available in English (side menu or Info → “Sprache / Language”).
- Bluetooth-Melder: Unter Info steht bei echten Meldern jetzt „Kommunikation (Bluetooth)“ mit der
  echten Verbindung statt „simuliert“.
- Universal RC: Die Adapter-Suche zeigt nur noch BLE-IR-Adapter; andere Geräte (auch Bluetooth-Melder)
  erscheinen nur mit dem Haken „Unbekannte Geräte zeigen“.

**Neu in 1.1.6**
- Absturzschutz beim Firmware-Update: hängende Bluetooth-Schritte haben jetzt ein Zeitlimit, und ein
  interner Fehler beendet nur das Update dieses Melders statt der ganzen App. Stürzt die App trotzdem
  ab, steht der Grund beim nächsten Start im Update-Protokoll.
- **Android:** „Kopieren“ funktioniert jetzt (Update-Protokoll, Telefonnummer) – mit Bestätigung
  „✔ Kopiert“.

**Neu in 1.1.5**
- Firmware-Update robuster: verspätete Antworten des Melders bringen die Übertragung nicht mehr
  durcheinander, Schreibfehler werden wiederholt, und bricht eine Übertragung ab, verbindet die App
  sich neu und setzt bis zu 3-mal neu an.
- **Update-Protokoll** unter der Melder-Liste: zeigt jeden Schritt und genau, wo ein Update abbricht
  („Kopieren“ zum Weiterschicken).

**Neu in 1.1.4**
- **Android:** Verbinden mit Bluetooth-Meldern funktioniert wieder – die App stellt jetzt wie die
  Original-App größere Bluetooth-Pakete ein, damit die Einstellungen des Melders vollständig ankommen.
- Während eine Firmware übertragen wird, bleibt der Bildschirm an (Android) bzw. der Computer wach
  (Windows), damit die Übertragung nicht abbricht.

**Neu in 1.1.3**
- **App-Update eingebaut:** Detector+ sucht beim Start nach einer neuen Version und aktualisiert sich
  auf Knopfdruck selbst („Jetzt aktualisieren“ auf der Startseite oder unter Info → App-Update).
  Ab dieser Version muss nicht mehr neu installiert werden.

**Neu in 1.1.2**
- Firmware-Update: Melder, deren Update abgebrochen ist und die noch im Bootloader hängen
  („Niko Boot“), erscheinen bei der Suche in der Liste – rot markiert – und lassen sich erneut
  aktualisieren. Ist der Melder-Typ nicht bekannt, wird er in der Zeile ausgewählt.

**Neu in 1.1.1**
- Bluetooth: Beim Verbinden wird die Gerätesuche angehalten, eine hängende Verbindung wird
  neu aufgebaut (gegen das Hängen bei „Einstellungen lesen…“ / „keine Antwort“ auf Android).
- Smartphone: Kanal-, Empfindlichkeits-, Info- und Gehtest-Seite sowie die Melderliste passen
  jetzt in die Bildschirmbreite; der runde Werkzeug-Knopf verdeckt auf Unterseiten nichts mehr.

**Neu in 1.1**
- **Dunkelmodus:** im Seitenmenü unter „Darstellung“ – Hell, Dunkel oder wie das System.
- **Android:** Bluetooth-Anbindung für Melder und den Universal-RC-Adapter eingebaut (beim ersten
  Start die Bluetooth-Berechtigung erlauben). Statusleiste, Navigationsleiste und Tastatur werden
  freigehalten, die Darstellung läuft jetzt über Vulkan (vorher fehlerhafte Schrift).

| System | Datei | So geht's |
|---|---|---|
| Windows 10/11 (64 Bit) | `DetectorPlus-windows-x64.zip` | Entpacken, `Detector+.exe` starten |
| macOS Apple Silicon | `DetectorPlus-macos-apple-silicon.zip` | Entpacken, `Detector+.app` mit Rechtsklick → Öffnen |
| macOS Intel | `DetectorPlus-macos-intel.zip` | wie oben |
| Linux (Debian, Ubuntu, Mint …) | `DetectorPlus-linux-x64.deb` | Doppelklick oder `sudo apt install ./DetectorPlus-linux-x64.deb` |
| Linux (alle, Flatpak) | `DetectorPlus-linux-x64.flatpak` | `flatpak install --user DetectorPlus-linux-x64.flatpak` (braucht Flathub für die Freedesktop-Laufzeit) |
| Linux (ohne Installation) | `DetectorPlus-linux-x64.tar.gz` | Entpacken, `./detector-plus` starten |
| Android 8 oder neuer (64 Bit) | `DetectorPlus-android.apk` | Auf dem Handy öffnen und „Installation aus unbekannten Quellen“ erlauben |

**Android:** Vorher die alte Version deinstallieren (die App ist neu signiert).
Dateien öffnen und speichern (Firmware-Paket, Konfigurationen) geht auf Android noch nicht.

Unabhängiges Projekt, nicht vom Hersteller der Melder unterstützt oder geprüft.
