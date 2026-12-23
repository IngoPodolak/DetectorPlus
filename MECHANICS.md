# Mechanics sheet – detector tool module

The original is a .NET MAUI Android app (.NET 9, assemblies LZ4-packed in
`libassemblies.arm64-v8a.blob.so`). The detector logic is managed .NET code,
not compiled ahead of time (the package has no `libaot-*.so`), so it was read
from the IL; sources name the .NET type and method. The only app-specific
native code is `libCypress.so`, the firmware-update library; its rules are in
the section "Firmware files" with function addresses. The other native files
are the .NET runtime, SkiaSharp, SQLite and Sentry. Nothing was copied; the
desktop code is written from this sheet.

## Detector kinds and dashboard tabs
Source: `Niko.Common.SensorModelFactory::Get*TitleAndCategories`, `InstantiateViewModelFromCategory`; `UniqueSensorType` enum.

| Kind (UniqueSensorType) | Tabs |
|---|---|
| Master230V = 1 | Channels, Buttons, Fine-tuning, Functions, Info |
| Slave230V = 2 | Fine-tuning, Info |
| MasterDaliStandard = 3 | Settings, Fine-tuning, Buttons, Info |
| SlaveDali = 4 / SlaveBMS = 5 | Fine-tuning, Info |
| MasterDaliComfort = 6 | Settings, Fine-tuning, Buttons, Functions, Info |

The walk test sits in the original's Tools popup (`ToolsPage`); here it opens from the same round tools button.

## Model data
Source: embedded resource `NikoMobileApp.Resources.sensorSourceBLE.json` (49 models).
Range: MR 14 m, LR 32 m, HC 40 m, P49MR 13 m, P49LR 37 m, M49HC 53 m.
Mount: flush-mounting box / flush mounting / surface mounting.

## Demo sensors
Source: `CommonResources.DemoSensorsDataProvider`, `NikoBleLibrary.BleClientDemo`.
All 49 catalogue models appear as demo detectors (see `catalog.rs`, `detector.rs::demo_models`), MAC prefix 10:B9:F7; the original's demo list has 16.
- 230 V defaults: sensitivity 3/3/3, off delay 300 s, lux 500, levels 20/20, `CFG_ZONE_COMMON_FUNC1` = 114 (bit 2 = switch-off above lux set).
- DALI defaults: off delay 900 s, lux 300, presence/absence 40/20 %.
- DALI comfort: max 254, min 1, power-on 254, sys-fail 254, fade time 5, fade rate 7, HCL 24 × (2700 K, 20 lx), TW presets all 0.
- Firmware string: "App: 01.15 Boot: 5.12 BLE: 3.5.2.344" (SensorSwVersion.json).

## Option lists
- Switch-off delay 230 V — `Niko.ServiceModule.Model.ValuesProvider::TimerParameterValues` (verified in IL by the builder): 15, 30, 120, 300, 600, 900, 1200, 1500, 1800, 2100, 2400, 2700, 3000, 3300, 3600, 4500, 5400, 7200 s, 65533 = pulse every 20 s, 65534 = pulse every minute, 65535 = infinite.
- Switch-off delay DALI — `ValuesProvider::SwitchOffDaliParameterValues`: 30 s … 7200 s + infinite.
- Standby switch-off delay: 15 s … 120 min.
- HVAC switch-on delay — `ValuesProvider::SwitchOnTimerParameterValues`: disabled, 1–5 min.
- HVAC switch-off delay: 1, 2, 5, 10 … 120 min.
- Night mode timers — `ValuesProvider::NightModeTimerParameterValuesPresenceValues` / `…NoPresenceValues`: 15 s … 120 min + infinite / "Never".
- Lux — `LuxEnum`: 20, 50, 100, 150, 200, 300, 400, 500, 750, 1000, 1500, 2000; 65535 = no daylight control.
- Switch-off above lux — `CFG_OVEREXP_ACTIVE` flag (2) in `CFG_ZONE_COMMON_FUNC1`.
- Behaviour — `BehaviourEnum`: 0 = on movement, 1 = manual.
- Sensitivity — `SensitivityEnum`: Off 0, Minimum 1, Low 2, High 3, Maximum 4; per sector A/B/C (120° each) in `CFG_V_PIRA/B/C`.
- Light levels — `LightLevelEnum`: 0, 1, 10 … 100 %.
- Channel 2 function: Lighting 0, HVAC 1.
- Push buttons 230 V: switch ON/OFF or only ON; channel 1/2; long-press 500 / 1000 / 1600 ms.
- DALI-2 push-button functions: OnOff+dim, On+dim, Warmer, Cooler, TW preset, Light scene, Resume daylight, Presence light level.
- Communication ID — `V230CommunicationIdViewModel::CreateIdValues`: Off (0) or 1–99; IDs used by other masters are disabled.
- DALI parameters — `DaliParametersViewModel`: stored = % × 2.54 (0–254); power-on 255 = remember last level; fallback max 100 %, min 1 %.
- Fade time (s): 0.7, 1.0, 1.4, 2.0, 2.8, 4.0, 5.7, 8.0, 11.3, 16.0, 22.6, 32.0, 45.3, 64.0, 90.5 (DALI index 1–15, 0 = none; equals 0.5·√(2^n)).
- Fade rate (steps/s): 358, 253, 179, 127, 89.4, 63.3, 44.7, 31.6, 22.4, 15.8, 11.2, 7.9, 5.6, 4.0, 2.8 (= 506/√(2^n)).
- Tunable white: 4 presets of (K, lx); 2700–6500 K in 100 K steps.
- Human centric lighting: 24 hourly (K, lx) points; +100 K steps up to 6500; lux steps 20 → 50 → 100, then +100 up to 2000.
- Light scenes: up to 16.
- Detector name: max 13 characters (`SetDetectorNamePage`).
- PIN: four digits (`PincodePage`, telegram CheckPinCode 305, SetPinCode 307).
- Walk test: `CFG_SYSTEM_COMMON_FUNC1` bit 4 (`CFG_WALKTEST_ACTIVE`); light ON 5 s per detection; does not stop by itself.

## Bluetooth detectors — real connection (`niko.rs`, `detble.rs`)
Sources: NikoBleLibrary `NikoBleDevice`, `BlePacketExtensions`, `BleDeviceExtensions::GetAdvertisementData`, `BleAdapter::GetBleDevice`, Niko.Services `FirmwareVersionService`.
- Recognition: no service filter. In the manufacturer data find `10 B9 F7`, then MAC (6), ShortId (1), name (14, ISO-8859-1), NetworkId, Locked. Older detectors carry the article "353-xxxxxx" as text instead. Name "Niko Boot" = detector in bootloader. Type = ShortId → catalogue (`catalog.rs`, 49 models from `sensorSourceBLE.json`).
- Services: application `0003cdd0-0000-1000-8000-00805f9b0131`, bootloader `00060000-f8ce-11e4-abf4-0002a5d5c51b`; write/notify characteristics picked by their properties.
- Telegram: `01 | type u16 LE | total length u16 LE | CRC16 LE | payload`. CRC (`BlePacketExtensions::ComputeCrc`) covers header bytes 0–4 only, CCITT byte steps, start 0x8005. Example Login = `01 10 00 09 00 FB 95 1D 01`.
- Timing: 2000 ms per try, 3 tries, 150 ms between tries; connect timeout 10 s.
- Telegrams (request → reply): Login 16 → 17 (u16 285; reply 1/2/3 = OK) · CheckPin 305 → 306 (u16; 0 = OK) · SetPin 307 · ClearPin 309 · GetProfile 265 · GetUserConfig 267 → 268 (160 bytes) · SetUserConfig 269 · SwVersion 297 → 298 · ActorVersion 299 → 300 · SetDetectorName 563 (version 1, ShortId, 14 bytes) · FactoryReset 261 · LEDPing 277 · JumpToBoot 1 (1 = sensor, 2 = actor) · ActorBootPacket 20 → 21 · ActorBootState 23 → 24 (1 = in boot).
- SetResult: 0 ACK, 1 NACK_RANGE_CHECK, 2 NACK_NVM, 3 NACK_FRAME_SIZE_ERROR, 4 NACK_OPENPERIOD.
- Version text, e.g. "App: 02.18 Boot: 6.02 BLE: 3.5.2.344": word 1 = application, word 3 = bootloader, dots removed (`FirmwareVersionService`); versions compared as numbers.
- Settings block (160 bytes): bytes 8/9/10 PIR sensitivity A/B/C; system timers u16 from 11; 5 zones × 27 bytes from offset 25 (zone +0 flags: 2 = switch-off above lux, 64 = AUTO_ON; +3 off delay s; +13 zone type, 4 = HVAC; +19 lux set point, 65535 = none; +23/+24/+25 presence/absence/orientation level). The app changes only these bytes and writes the rest back unchanged.
- Flow: connect → Login → (PIN if locked) → versions, profile, settings → dashboard. "Auf Melder übertragen" writes the whole block, then reads it back; a new name goes as SetDetectorName.

## Firmware update (`fwupdate.rs`, `detble.rs`, `bootloader.rs`)
Sources: Niko.Services `FirmwareService`, `ToolsMaintenanceFirmwareViewModel`, `BootloaderFirmwareUpdatePhase`, `UpgradeService::.ctor`, `NikoBleDevice::SendFirmwareRequest`; native `libCypress.so` (below).
- Download: GET `https://detectortoolportal.niko.eu/api/firmware/download?version=5` (no login) → `{url, fileName}`; valid only when the name has 38 characters. One zip for all detector types; kept in `%APPDATA%\detector_tool\firmware` for offline use.
- Versions in the name at character 6/10/14/18/22/26/30: 230 V, Slave/BMS, DALI comfort, bootloader, comfort actor, DALI standard, standard actor.
- Images: BL1 bootloader; AP1 230 V; AP3 slave/BMS; AP4 DALI comfort; AP6 DALI standard; AP2/AP5 actors.
- Order: bootloader → application → actor; actor first when the new application is below 02.18. 10 s pause between phases. Settings read before and written back after.
- Sensor phase: JumpToBoot(1), wait 10 s, reconnect on the boot service; Cypress packets ≤ 250 bytes, key `49 A1 34 B6 C7 79`, 1 s per reply, 3 tries, 500 ms pause.
  The original (`NikoBleDevice.SendFirmwareRequest`) waits on one TaskCompletionSource per packet with a
  1000 ms CancellationTokenSource and on failure sleeps 500 ms and calls itself with retries − 1.
- Rebuild choices for detectors whose transfer kept breaking off (reported for an M42, Android and
  Windows): before each packet, answers still waiting are dropped (a late answer after a retry would
  otherwise be taken for the next packet's answer); only whole Cypress frames (`01 … 17`, length
  matching) count as an answer; a failed write is retried like a missing answer; a broken sensor phase
  is started over up to 3 times (`PHASE_ATTEMPTS`: close, 3 s, connect again – the detector waits in its
  bootloader); after each restart connecting is tried in up to 3 rounds 5 s apart. Errors name the row
  ("Zeile 112 von 512: Bootloader antwortet nicht (Befehl 39, keine Antwort)").
- Update log: every start, plan (versions → steps), phase, repeat, error and result goes to
  `update_protokoll.txt` (restarted above 1 MB) and under the list as "Update-Protokoll" with
  "Kopieren", "Datei öffnen", "Leeren" (last 300 lines).
- Crash protection (rebuild choice after a reported crash during an update): every Bluetooth step has a
  time limit (find services 15 s, notifications 10 s, disconnect 5 s); the update task catches internal
  errors and ends that detector as "Interner Fehler im Update: …" instead of closing the app; Android
  Bluetooth answers that throw inside Java are dropped instead of ending the app. If the app still stops,
  Rust and Java both write the reason to `absturz.txt`; at the next start it goes into the update log and
  a red note offers "Protokoll kopieren".
- "Kopieren" on Android goes through the Android clipboard (`MainActivity.copyText`), because the
  drawing library has no clipboard there; a green "✔ Kopiert" shows for 3 s.
- Actor phase: JumpToBoot(2), wait 3 s, BootState must be 1; packets ≤ 72 bytes inside telegram 20/21, no key; no answer to Exit (0x3B) is fine.
- Cypress frame: `01 cmd len(LE) payload checksum(LE) 17`; commands 0x38 enter, 0x32 flash size, 0x37 send data, 0x39 program row, 0x3A verify row, 0x31 verify checksum, 0x3B exit; v1 files 0x49/0x4C/0x4D.
- The original updates one detector at a time; the automatic list mode does the same (one after another), writes MAC, name, type, firmware before/after, status and time to `update_liste.csv`.

## Cloud (`cloud.rs`, read-only)
Source: `ApiService` / portal routes in NikoMobileApp.
- Portal `https://detectortoolportal.niko.eu`; POST `/api/Account/Login {email, password}`, then HTTP Basic.
- Read: `/api/Project/GetAll`, `/api/SensorSetting`, `/api/Template`, `/api/Template/Received`, `/api/Detector/GetByMacAddress/{mac}`, `/api/EventLog/{mac}`.
- Not built: writing to the cloud (would change the person's data) and the app's own security header.

## BLE-IR adapter ("Universal RC" gateway) — real connection
Sources: Niko.URC `Gateway`, `GatewayManager`1::.ctor`, `GatewayCenterManager`; Niko.ServiceModule `URCCommunicationService`, `IrDetectorTypeServodan`, `ProductCreationService::CreateInstance`, `IrSensorSettings::GetDefaultSettings`; Niko `BleIRCommandsService`.
- Scan filter: service `0000AD00-0200-11E4-984A-0002A5D5C51B`. Rebuild (asked for by the person): the
  search list shows only that service and the adapter used last time, like the original; Bluetooth
  detectors (`10:B9:F7…`, on Android often without name or advert data yet) and everything else only
  with "Unbekannte Geräte zeigen". Title on its own line, the controls below it. Connect timeout 13000 ms. Last adapter remembered by address (`LastConnectedDongle`) and reconnected automatically when seen.
- Characteristics `0000ADxx-0200-11E4-984A-0002A5D5C51B`: 01 ControlPoint, 02 Rc3Transmit, 03 Rc3Config, 04 PowerLevel, 05 DeviceName, 06 DaliTransmit (IR send), 07 DaliConfig, 09 AmbientValue (notify, u16 BE). Required: 01, 02, 03 + battery 2A19. Device info 180A (2A29, 2A24, 2A25, 2A26, 2A27, 2A28) read as text.
- Firmware: software revision `URC_…_<build>`; build < 231 needs an update (original runs DFU; the desktop only warns).
- No framing, CRC, PIN or keep-alive. Each write has a 4000 ms timeout.
- IR telegram = write to AD06: `00 82 <payload>` (type 0 broadcast, customer code 130). After each telegram wait 200 ms × payload length.
- Commands: Auto 24 21 4B · Lock 00 · Unlock 00 00 00 · Light on/off ch1 01, ch2 02 · Status ch1 12, ch2 13 · Channel1 10 · Channel2 11 · LED on/off 03 · Push short 1D, long 1E · Test on 1C · Test off 1C 00 · Factory reset 37 · Burn-in on 39, off 38. Test on and factory reset are preceded by Unlock + 3000 ms.
- Lux bytes: no lux 0F, learn 09, 20/30 lx 04, 50 05, 100 06, 200 07, 300 08, 400 0B, 500/600 0C, 700 0D, 1000 0E, 2000 0F.
- Time bytes: pulse 14, 2 min 15, 5 min 16, 10 min 17, 15 min 18, 30 min 19, 60 min 1A.
- Settings sequence: ControlPoint `20 00` → Unlock (+3000 ms) → Channel1 10 → lux1 → time1 → [Channel2 11 → time2 → lux2] → Lock 00 → ControlPoint `20 02`. Values "no change" are skipped.
- Series: 41-400 (lux 30/100/300/600/1000/2000, time pulse…30 min), 41-700 one channel and two channels (lux 20…1000 + no lux, time pulse…60 min). Defaults lux 200, 2 min.
- Buttons: walk test start = Test on; stop = Test off; LED = IndicationOnOff; automatic = Auto; constant on/off = LightOnOff ch; lux/time status = Status ch; learn lux = settings with lux = learn; factory reset.

## Firmware files (native, libCypress.so)
Called from `CypressFwUpdate.SensorUpdate::CyBtldr_Program` (P/Invoke, DllName
"libCypress.so") inside `Niko.Services.FirmwareUpdate.Phases.BootloaderFirmwareUpdatePhase`.
Addresses are function entries in the arm64 library as loaded at 0 (the Deep
engine shows them +0x100000). The rebuild checks files with these rules ("Info → Firmware-Datei prüfen")
and uses them in its own bootloader host (`bootloader.rs`) for the firmware update.

| Rule | Function @ address |
|---|---|
| `CyBtldr_Program` = `CyBtldr_RunAction(action 0 = program, …)` | `CyBtldr_Program` @0x4134 |
| Open file, read first line, pick format; version 0 → `RunAction_v0`, 1 → `RunAction_v1`, else error 1 | `CyBtldr_RunAction` @0x3fdc |
| Format by extension: `.cyacd2` → version = first header byte (hex), 0 is error 4; `.cyacd` → version 0; other → error 1 | `CyBtldr_ParseCyacdFileVersion` @0x597c |
| Hex text to bytes, two characters per byte; odd length → error 3 | `CyBtldr_FromAscii` @0x56d0 |
| v0 header: at least 5 bytes (else error 3); silicon ID = bytes 0–3 big-endian; silicon revision = byte 4; checksum type = byte 5 (0 if missing) | `CyBtldr_ParseHeader` @0x5bc0, big-endian helpers @0x5cb0, @0x6008 |
| v1 header: exactly 12 bytes (else error 3); file version byte 0; silicon ID bytes 1–4 little-endian; revision byte 5; checksum type byte 6; app ID byte 7; product ID bytes 8–11 little-endian | `CyBtldr_ParseHeader_v1` @0x5cf8, little-endian helpers @0x5dfc, @0x63a4 |
| v0 data row: starts with `:` (else error 5), at least 7 characters (else error 3); array ID byte 0, row number bytes 1–2 BE, size bytes 3–4 BE, data, checksum = last byte; size + 6 must equal the byte count (else error 4) | `CyBtldr_ParseRowData` @0x5e44 |
| v0 verify: row checksum + array ID + both row-number bytes + both size bytes (8-bit sum) is compared with the detector | `ProcessDataRow_v0` @0x3758 |
| v1 data row: `:` then address bytes 0–3 LE, data from byte 4, at least 5 bytes (else error 4); row checksum = 8-bit sum of the data | `CyBtldr_ParseRowData_v1` @0x6034 |
| v1 loop: `:` rows are data, `@` rows are metadata (`@APPINFO`, `@EIV:`); abort flag → error 0xFF; verify application at the end | `RunAction_v1` @0x3db4 |
| Packet checksum, type 1 = CRC-16: start 0xFFFF, per bit `c = c>>1` if the low bits match, else `(c>>1) ^ 0x8408`; result inverted and byte-swapped. Type 0 = two's complement of the 16-bit byte sum | `CyBtldr_ComputeChecksum16bit` @0x4238 |

The check shows "Prüfwert der Datei", the 16-bit checksum above computed over
the whole file with the file's own checksum type, so two files can be told apart.

## Detector data and jobs (`sensor.rs`, `flows.rs`)
The app keeps the detector's raw blocks like the original's SensorData: UserConfig 160 bytes
(267/269), SW profile 35 bytes (265/311), wired buttons 21 (275/273), BLE buttons 93 (289/281→288),
DALI buttons 101 (319/317), tunable-white list/presets (341/343), wireless link (552), zone counts
(1088→1089), DALI common values (1040…1046), error state (315). Pages edit a copy and upload it
right away, like the original's "Fertig".
- Telegram frame `01 | type LE16 | len LE16 | CRC LE16 | payload`; 2000 ms per try, 3 tries
  (SensorCommunicationService). Reply = request + 1 except 281→288, 327→335, 1024→1058,
  1026→1060, 1041…1046 → +29. Unsolicited: 1057 (DALI status), 1087, 340, 349 (loop-back).
- Load order: profile, UserConfig, versions, error state, push-button lists, DALI data.
- Commissioning (Komfort/Standard): back up lux and switch-on level, set lux 65535 and turn-on 10,
  upload, wait 5 s, 1024 (retry on NACK 11), wait for 1057 result 3/7/8, then bus scan.
- Factory reset (ToolsFactoryResetViewModel): 261 type 5 → reply 262 result 0, name sent again
  with 563 if it was custom, then everything is read again; PIN protection is gone.
- DALI-Eingänge zurücksetzen (Komfort only, ToolsResetDaliBusViewModel): empty DALI button list
  (317), 261 types 6, 21 (firmware ≥ 234), 9, 10 with 5 s pauses, then a DALI-103 search.
- Zones → broadcast (DaliChangeToBroadcast): 261 types 2, 3, 9, 10, 11, 12, 13 (Komfort), 21 (fw ≥ 234).

## Tools menu (`page_tools.rs`, ToolsViewModel::Initialize)
| Entry | Shown when | Action |
|---|---|---|
| Test | walk-test capable, HVAC zone or DALI master | Gehtest = UserConfig byte 4 bit 0x04; HLK-Test = zone 2/5 FUNC1 bit 0x04 (external relay: DALI_FUNC2 bit 0x02), hours from 550→551; all devices on/off = 1030 `[10, 1/0, 0]` → 1064 (DALI masters) |
| Wartung | always | Leuchtentausch = DALI_FUNC2 bit 0x01 (DALI master, fw ≥ 218); Kalibrierung = 322→323 pending?, else 321 `[1]` (DALI master, not light-level memory); Ereignisprotokoll; firmware page; PIN 307 `[1, PIN LE16]` / clear 309, range 1000–9999; Master-Sekundär count = profile byte 34 |
| Mitteilungen | always | 315 → FatalErrors / Errors / YouGotMail bits (SensorNotificationParser); red error LED = UserConfig byte 4 bit 0x02 when profile byte 7 bit 0x04 |
| Melderhandbuch | always | manual of the article (see Handbücher) |
| Vorlagen | always (original: cloud login) | saved on this computer; applying keeps network ID, FUNC1 bit 0x20, per-zone daylight and desk maximum and (DALI masters) the zone bit; only for the same UserConfig version |
| DALI-Eingänge zurücksetzen | DALI Komfort | see above |
| Reset in Werkseinstellungen | always | see above, with a confirmation |
The event log is app-side like the original (no telegram); here it is a text file in the app's data
folder (`ereignisprotokoll.txt`), demo detectors only in memory.

## Handbücher (`manuals.rs`)
- Address of the original (ToolsViewModel::DetectorManualAction): `https://cdn.niko.eu/article/{Artikel}_{Sprache}_manualtechnical.pdf`,
  languages da-DK, de-DE, en-GB, fr-FR, it-IT, nl-NL, nb-NO, pl-PL, sk-SK, sv-SE. The original only opens the browser.
- The rebuild downloads them for offline use into `handbuecher/<Sprache>/`. Checked on 2026-12-22: this
  address answered 404/403 for the tested articles. Since then the rebuild reads the article's product page
  `https://products.niko.eu/<sprache-land>/article/<Artikel>` (no Italian/Norwegian pages → en-gb) and takes the
  linked manual PDF under `dam.nikocdn.eu/assets/Niko/Documents/Manuals/` (detector manuals first; several
  articles share one PDF, kept once in `_quellen/`); the old address is the last try. "Online ansehen" opens the
  product page. A PDF can still be assigned by hand.

## Universal RC infrared detectors (`urc.rs`, `urc_ui.rs`)
Taken from the second app the person supplied ("Universal RC" 2.0.3, assemblies UniversalRemoteControlLibrary,
Birg.Droid, Birg.Data). All IR goes through the same BLE-IR adapter; the app writes logical telegrams and the
adapter firmware does the infrared modulation. Nothing is read back from a detector: "Status" makes its LED blink.

**Catalogue** — 41 product types (Birg.Data products.json), grouped as ceiling, wall, wall switch and outdoor;
shown with article number and a plain description (no product photos). Four families
(ProductManager.CreateInstance):

| Family | Types | Path | Customer code |
|---|---|---|---|
| Standard RC3 (IQ / AX2 / LX) | 0–29, 34–40 | Rc3Transmit `[word hi, word lo, 10]` after Rc3Config timing | – |
| DALI Broadcast | 30 | DaliTransmit `[0, 135, value]`, 100 ms per byte | 135 |
| DALI Basic / Comfort | 31 / 32 | DaliTransmit `[type, 130, bytes|0x80]` | 130 (+131 extended) |
| Duo (2 channels) | 33 | DaliTransmit `[0, 130, bytes]`, 200 ms per byte | 130 |

**Standard RC3** — Rc3Config `[07 D0, l0on, l0off, l1on, l1off, end]` with IQ 19/34/50/10/1, AX2 15/35/45/14/1,
LX 14/37/54/12/1. Command word = code << 12, configuration word = lux << 8 | sens << 4 | time
(tables in mechanics.json). SendCommand: Test, Ein/Aus-alle and Ferienmodus are preceded by Unlock (0xA000);
2 s after every word. SendConfiguration (in a sequence recording 20 00 … 20 02): Unlock + 200 ms,
configuration word, then each with 1 s before it: mode (LX: Unlock first), detection LED, pet suppression,
technology (TechReset, then TechNext n times: PIR 0, PIR/HF-PIR 1, HF 2, HF or PIR 3, HF and PIR 4),
Impuls 20 s / 60 s, lux learning.

**DALI Broadcast (type 30)** — commands LuxLearn 1, Plus 2, Minus 3, Unlock 4, Test 5, Auto 8, Semi 12,
On/Off 13, Lock 15; configuration = Unlock, mode (500 ms before), 2 s, `[lux, time, standby]` (unused →
100 lx / 15 min / 15 min), 300 ms, lux learning. Lux ± hold: Unlock + Plus/Minus on press, Plus/Minus + Lock
on release.

**DALI Basic/Comfort (31/32)** — every byte OR 0x80; type 2 = 100 ms/byte, type 3 (lux/standby ±) = 10 ms/byte.
Zone patch on commands: first 24 → 23+zone, 69 → 68+zone, 109 → 108+zone. Configuration: sensitivity
`[95, s]` or sectors `[96,A] [97,B] [98,C]`, 13-byte block (type 1), and with "R11" the extended SetLevel
messages night absence / night presence / standby % / daylight control / `[5,2]`. Extended message =
`[3,130,206,254]` then `[3,131,opcode,0,len,data]`, 400 ms. Lux auf Arbeitsfläche = opcode 2 `[zone, lo, hi]`.
Basic sends 127 (no change) for function, relay, zones, HVAC, cut-off, zone 3/4.

**Duo (33)** — Channel1 16 / Channel2 17, lux and time bytes per channel, Unlock `[0,0,0]` + 3 s,
Lock `[0]`, Test 28 / `[28,0]`, factory reset 31, status 18 / 19.

**Screens** — Bedienung (commands; DALI with "Alle Zonen" + Zone 1–3/4 and scenes 1–4 for Comfort; dimming
repeats every second while held), Schnellkonfiguration (situation × lamp presets, PresetsModel) or
Installation (Status prüfen with LED legend, Zonen erstellen/ändern, EnOcean anlernen with an 11 s window and
Lock before and after, burn-in, calibration, factory reset), Konfiguration (all settings of the family,
Technologie/Modus pages, Lux auf Arbeitsfläche, Light tuning with standby/lux ± per zone), Lux-Messung
(live AD09 value, ambient on/off `[A0 01]`/`[A0 00]`, sensor correction ±30 % = 1000 + 10·% on AD0B).
Konfigurationen: saved by name (`universal_rc/konfigurationen.json`), current one per type
(`produkt_<type>.json`), export/import as `profile.brg` (JSON). Imported names that exist get " n".
One telegram sequence at a time; further ones wait in a queue (original: one-slot semaphore).

## Firmware update modes (rebuild choice, asked for by the person)
- "Alle automatisch": every found detector is queued at once. "Nur nach Auswahl" (default): found
  detectors are only listed; a ticked box queues it. "Alle manuell": an "Update" button per detector.
- One update at a time, in queue order (= order of ticking / clicking). Choice kept in `update_modus.txt`.
- Detectors stuck in the bootloader (asked for by the person): while searching, a "Niko Boot" advert
  is listed too (Bluetooth address as MAC, red note "Hängt im Bootloader – Update war abgebrochen").
  It joins the row of the same address if one is listed. The bootloader does not tell the kind, so
  it comes from that row or from `update_typen.txt` (Bluetooth address and MAC → kind, written at
  every real update start, last 500). Otherwise a "Typ" choice is shown and the detector cannot be
  queued until a kind is picked (not even in "Alle automatisch"). The update then runs in boot mode
  (`plan(in_boot = true)`: bootloader + application, + actor for DALI-2), no settings restore, no
  renaming. Demo: one "Niko Boot" demo detector (10:B9:F7:00:B0:07, 230 V Master) is found first.

## Views and back
- Smartphone layout below 700 px window width or below 520 px height (phone turned sideways); checked
  every frame, so rotating the device switches at once. "Ansicht" in the menu sets the window to
  Smartphone hochkant 400×860, Smartphone quer 860×400, Tablet quer 1280×800 or Tablet hochkant 820×1100;
  "Gerät drehen" swaps width and height. Start option `--view phone|phone-quer|tablet|tablet-hoch`.
- Landscape phone: lower top bar, project name beside the Bluetooth®/IR tabs, scan buttons beside the
  heading. Handbücher: one card per manual below 1000 px width, the whole page scrolls on phones.
- Back arrow in the top bar, Esc and the mouse's back button: closes the open page / detector / IR step,
  then returns to the page shown before.

## Explanation screens and customer service (`help.rs`)
- ⓘ marks open an explanation screen (original: ShowInfoScreen actions). Texts are written for this app;
  a detail page picks its topic by words in its title (`key_for_title`), overview pages by page.
  Shown as a modal with an amber "Verstanden" pill. Start option `--page hilfe:<thema>` (scan, ir, firmware …).
- Info → Kundendienst (MenuInfoCustomerServiceViewModel): three entries "Kontaktieren Sie uns" (phone page
  with `tel:` link), "E-Mail senden" (`mailto:` with subject), "Website besuchen" (INFO_CUSTOMER_SERVICE.
  CustomerSupportWebsite, http://www.niko.eu). E-mail and phone per country from the translation tables
  INFO_CUSTOMER_SERVICE_EMAIL / _PHONE (12 entries incl. "International"). Start options `--page kundendienst`,
  `kundendienst-telefon`.

## Zone wizard for DALI IR detectors (rebuild choice, asked for by the person)
- Infrared is one-way: the detector never reports how many luminaires there are or when the last
  one was reached, so the wizard has no count and no progress bar; it goes on until "Fertig".
- "Zonen erstellen": Vorbereiten (checklist, multizone) → "Start" sends AssignZonesStart →
  Adressieren (the detector gives every luminaire an address, they go off one after another; the
  person taps "Eine Leuchte leuchtet – weiter") → Zuordnen (one lit luminaire; a tap on its zone sends
  AssignZone/-Multi/HLK/Cut-Off, then the next one lights, endlessly) → "Fertig" sends
  AssignZonesFinish (= take over) → Übernommen.
- "Zonen ändern": Vorbereiten → "Start" sends ChangeZonesStart → Durchgehen ("Nächste Leuchte" =
  AssignNext steps on without changing; at the right one pick the new zone) → "Fertig" sends
  AssignZonesFinish → Übernommen.
- The list "L1 → Zone 1" is only the app's own note. Opening the page sends nothing by itself;
  leaving it during addressing/assigning sends AssignZonesFinish. Start options
  `urc:32:zones|zones-adressieren|zones-zuordnen|zones-fertig|change|change-durchgehen`.

## Bluetooth DALI: assigning luminaires to a zone
- Tapping a luminaire row switches that luminaire on or off to find it (telegram 1029 [sa, on, 0],
  answer 1063); several can be lit at once, "Alle Leuchten aus" switches all lit ones off.
- The check box on the right only marks the choice (nothing is sent). "Übernehmen" sends the
  assignment for the changes and switches the lit luminaires off; going back also switches them off.

## Start page, menus and animations (rebuild choices, asked for by the person)
- The app opens on a start page: "Detector+", sign-in state, cards Bluetooth®-Melder (real scan),
  Universal RC Sender (IR), Demo-Modus, Firmware-Update, Handbücher, Anmelden/Konto, Info & Kundendienst.
- Side menu (hamburger) slides in from the left over a dimmed page; Esc or a click outside closes it.
- Tools button of a detector opens the original's round menu: dimmed page, amber round buttons with
  labels stacked above the button, the tools mark turns into an "X" (entries = the Tools cards).
- Detector name: 13 characters (NAME_MAX), field with "n/13" counter; "Meldernamen zuweisen" page with
  "Überspringen"/"Speichern" when a detector without a name is opened.
- Animations (all ≤ 0.35 s): page fade-in, start cards slide in one after another, pictograms grow
  ~20 % under the pointer, cards lift with a soft shadow, tab underline grows from the middle, a light
  runs around the selected detector card (one turn ≈ 3.6 s).
- Start options: `--page start|menu|demo|melder-auswahl|x:werkzeuge|x:name`.

## Darstellung (Hell/Dunkel/System) (rebuild choice, asked for by the person)
- The original app is light only. Asked for: a dark mode in the settings, "Hell / Dunkel / System".
- Chosen in the side menu (section "Darstellung" under "Ansicht") and on Info → "Darstellung"; default
  "System". Switches the whole UI at once, no restart. Saved in `darstellung.txt` (`hell|dunkel|system`)
  in the app's data folder and read at start.
- "System" follows the device: on desktop the theme eframe reports, on Android the hint the Android
  shell sets with `theme::set_system_dark_hint(Some(dark))` (wins when set). Checked every frame,
  switched only when it changed.
- Light = the original's colours unchanged. Dark: page #121212, cards #1E1E1E, grey pills #2A2A2A,
  lines #333333, text #ECECEC, grey text #9A9A9A; amber stays #FFC73C with dark text (#1A1A1A) on amber
  buttons, ticks, chips and the tools menu; amber text on dark is lighter (#FFCF5A). Selected/pressed
  standard controls use a deeper amber (#7A5C10) so the light text stays readable.
- Start option `--theme hell|dunkel|system` (or environment variable `DETECTOR_THEME`) for this run only,
  not saved. Screenshot runs (`--screenshot`) are light unless asked and never save the choice.

## Sprache / Language (Deutsch, English, System) (rebuild choice, asked for by the person)
- The person asked for German and English. Every text is written as a German/English pair where it is
  shown (`i18n::tr(de, en)`, `trf!(de, en, …)` in `i18n.rs`), so both stay side by side; switching
  works at once, no restart.
- Chosen in the side menu ("Sprache / Language", under "Darstellung") and on Info; options Deutsch,
  English, System. Saved in `sprache.txt` (`de|en|system`). First start: "System" = German when the
  device language starts with "de", otherwise English (desktop: `sys-locale`; Android: the shell passes
  `Locale.getDefault().toLanguageTag()` via `nativeLanguage`).
- Start option `--lang de|en|system` (or `DETECTOR_LANG`) for this run only, not saved. Screenshot runs
  are German unless asked. Tests run in German.
- Not translated: product and brand names, article numbers, protocol names, file names, values stored
  in files.

## No personal data in the app; opening files on Android (asked for by the person)
- IDs are neutral: Android `app.detectorplus` (Java package, JNI names `Java_app_detectorplus_…`),
  desktop/Flatpak/macOS `app.detectorplus.DetectorPlus` (`lib.rs` `APP_ID`, `packaging/`). Changing the
  Android ID makes it a new app: the old one has to be uninstalled once.
- No folder paths on screen (they contain the user or app name), no link to the download page; the
  update check still reads the newest release in the background (`appupdate.rs` `REPO`), errors say
  "Update-Server". Package metadata (deb maintainer/copyright) says "Detector+".
- Manuals are downloaded from Niko (`cdn.niko.eu`, `dam.nikocdn.eu`), see `manuals.rs`.
- Android has no system "open" command: `cloud::open_url` goes through `MainActivity.openUrl`
  (`set_opener`). Links open with ACTION_VIEW; saved files (manual PDFs) are handed out read-only by
  `FilesProvider` (`content://app.detectorplus.files/…`, only below `files/detector_tool`, only
  .pdf/.apk/.txt/.csv) with a one-time read grant; no PDF app → short notice. The same provider serves
  the app update to the installer. "Ordner öffnen" is hidden on Android.
- Progress cards (`widgets::busy_bar`) wrap long texts so a narrow phone page never gets wider.

## Bluetooth detectors: search after leaving a detector (asked for by the person)
- Connecting stops the search (it disturbs the connection, Android in particular). Leaving the detector
  (`DetClose`) and a failed connection now start the search again, so the detector shows up again
  without "Neu suchen".
- Reports of a known device without advert data keep its last name, services and manufacturer data
  (`ble::merge_found`), so a detector does not drop out of the list after a connection.

## Bluetooth detectors: Info → Kommunikation
- Demo detectors: "Kommunikation (simuliert)" with a note that a simulated detector answers.
- Real detectors (asked for by the person): "Kommunikation (Bluetooth)", "Verbunden mit <MAC> · Signal
  <RSSI> dBm" and the telegrams really sent; the list is cleared when a real detector connects, so no
  demo lines remain.

## Packet size (MTU) and screen during transfers
- NikoBleDevice.ConnectToService asks for `RequestMtuAsync(DefaultMTU)`, DefaultMTU = 300 (static
  constructor, `ldc.i4 300`). Without it Android keeps 23 bytes (20 per notification) and the
  160-byte settings reply (telegram 263) never arrives – connecting hung at "Einstellungen lesen…",
  while the firmware update went through (it only skips saving the settings). btleplug 0.11.8 has no
  MTU call on Android, so `android/java-patches/…/Peripheral.java` (copied over the library's file by
  the build) asks for 300 before discovering the services (services follow on the answer, at the
  latest after 2 s) and takes notification values from the Android 13+ callback directly.
  Windows/macOS/Linux negotiate the size themselves.
- While a real firmware transfer runs or waits in the queue, the screen stays on (`awake.rs`:
  Android FLAG_KEEP_SCREEN_ON via `MainActivity.keepScreenOn`, Windows SetThreadExecutionState with
  display + system required). Note on the firmware page: "Der Bildschirm bleibt an, …".

## App update (rebuild choice, asked for by the person; `appupdate.rs`)
- Source: GitHub "latest release" of IngoPodolak/DetectorPlus (`api.github.com/repos/…/releases/latest`,
  user agent "DetectorPlus-Updater", nothing personal sent). Newer = tag compared number by number
  with the app's own version (`v1.10.0` > `1.9.0`).
- Checked once at start (switch "Beim Start automatisch nach Updates suchen", default on, kept in
  `app_update.txt`). Newer version: amber card on the start page ("Jetzt aktualisieren" / "Später")
  and in Info → "App-Update" (with "Was ist neu?" from the release text, "Nach Updates suchen",
  "Download-Seite").
- File per system: Windows `DetectorPlus-windows-x64.zip` (the .exe is swapped: running file renamed
  to `….alt`, removed at the next start), macOS zip for the processor (the `Detector+.app` bundle is
  swapped, then `open -n`), Linux `.tar.gz` (binary swapped), `.deb` (`pkexec dpkg -i`, else the
  system installer opens the file), Flatpak (`flatpak-spawn --host flatpak install --user --reinstall`,
  needs `--talk-name=org.freedesktop.Flatpak`, from 1.1.3), Android APK (system installer through
  `MainActivity.installApk` and `UpdateProvider` – content://…update/, permission
  REQUEST_INSTALL_PACKAGES; Android asks once to allow installs from Detector+). The download lands
  in `<data>/update/` (removed at the next start).
- Android updates only install over the old app when every version has the same signing key: the
  workflow takes it from the repository secrets ANDROID_KEYSTORE_B64 / DETECTORPLUS_KEY_PASSWORD
  (local copy in `android/release.keystore`, not in git); without them it makes a throw-away key.
- Screenshot routes: `app-update` (Info page), `start-update` (start page), both with a pretend 1.2.0.

## Platforms and packages (rebuild choices)
- Windows, macOS (Apple Silicon + Intel), Linux (.tar.gz, .deb via cargo-deb, Flatpak with the
  Freedesktop 25.08 runtime; file dialogs through the desktop portal) and Android (.apk), built by
  `.github/workflows/release.yml`; a tag `v…` makes a GitHub release.
- Android: Gradle project `android/gradle` with `MainActivity` (a NativeActivity) around the Rust
  library `android/` (cargo-ndk, arm64). The activity starts the Bluetooth bridge (jni-utils +
  btleplug Java parts, copied in at build time) on the Java main thread, asks for BLUETOOTH_SCAN /
  BLUETOOTH_CONNECT (Android 12+) or location (older), and reports the system bar / keyboard sizes
  (kept free as empty margins) and light/dark. Bluetooth threads are attached to the Java VM.
  Rendering uses wgpu (Vulkan); the OpenGL path showed broken letters on a Pixel 10 Pro.
- Connecting to a Bluetooth detector stops the device search first (searching during the
  connection made Android detectors stop answering), closes a left-over Android connection before
  opening a new one, and when the login gets no answer reconnects once from scratch (rebuild choice).
- Phone widths: label-above-control layout below 560 pt (combo boxes, lux slider, sensitivity rows),
  sensitivity picture above the settings below 760 pt, wrapped rows and status lines; the tools
  button is placed inside the free area (not under system bars) and hidden on sub-pages on phones.
- Android limits: no file open/save dialogs yet; every build has a newly made signing key, so an
  older install has to be removed before installing a new APK.

## Real detector list
- Calm list (rebuild choice): signal smoothed over 4 s, order re-checked every 4 s, neighbours swap only
  with 6 dB difference; nothing moves while a detector is selected (second click deselects).

## Estimated (looked for, not found in code)
- Address prefix 10:B9:F7 used as an extra match for real devices (seen in the demo sensor MACs; real devices near this PC carry it but did not advertise a service).
- Radius share per sensitivity step for the coverage preview (0 / 45 / 65 / 85 / 100 %).
- Which demo sensor is PIN-protected and its PIN (one demo sensor, PIN 0000) – chosen to show the PIN flow.
- Scan duration before the list settles (~2.4 s).
- The walk-test person path is a visual simulation.
- Settings mapping not confirmed on a real detector: "manual on" = AUTO_ON flag cleared; HVAC on/off delay at bytes 19/21; standby delay at byte 23; level bytes at zone +23/+24/+25.
- SetPin sends version byte 1 before the PIN; LED ping uses colour 2 (green).
- Demo firmware update takes 6 s per detector; demo bundle version 02.19.
- Real connection and flashing are not yet tested on hardware.
