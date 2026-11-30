# PSA Diagnostic Protocol Specification

> Complete technical reference for Lexia 3 / Diagbox / ACTIA VCI hardware, transport, protocols, cryptography, flashing, and offline data formats.
>
> This document is the single source of truth for `psadiag-proto`, `psadiag-transport`, and `psadiag-core` implementation.

---

## 1. ACTIA Evolution XS / Lexia3 / Diagbox Hardware & Driver Stack

### 1.1 PCB Layout & Firmware

| Component | Detail |
|-----------|--------|
| **Relays** | 12× NEC relays for K-Line / CAN-DIAG / CAN-IS multiplexing |
| **Optocouplers** | 7× isolation channels |
| **Firmware (tested)** | 921815C / V4.3.2 |
| **⚠️ Firmware warning** | **Do NOT flash V4.4.0 on clone hardware** — bricks the VCI (confirmed on multiple PP2000/Lexia3 clones) |

### 1.2 USB Device IDs (`ACTIAUSB.inf` / `VCommUSB.sys`)

| PID (hex) | Product | Notes |
|-----------|---------|-------|
| `f000` | PSA-XS | Standard Lexia 3 / PP2000 |
| `f001` | CMES | |
| `f002` | BBP | |
| `f007` | PassThru+XS | J2534 PassThru mode |
| `f008` | PPiEvolution | |

All share `VID_103A`.

### 1.3 Software Stack

```
Application
    │
    ▼
VCIAccess.dll (32-bit Borland C++, 10 exports)
    │  _openSession, _closeSession, _getVersion, _getFirmwareVersion
    │  _changeComLine, _bindProtocol, _performInit
    │  _writeAndRead, _writeAndReadMultipleFrames, _getAnalogicData
    ▼
GestComm.dll
    │  USBComm transport
    │  Protocol blobs (.68K / .pro):
    │    C_Conf.68k, P_CAN.pro, P_FAST.68K, P_5B.68k,
    │    P_PSA2.68K, P_KWPOnCAN.pro, P_UDSMCV.pro
    ▼
VCommUSB.sys (kernel driver)
```

### 1.4 64-bit Windows Bridge Requirement

`VCIAccess.dll` is **32-bit only** (Borland C++). On 64-bit Windows you must run a 32-bit bridge process:

- **`psadiag-vci32`** — Rust 32-bit helper (compiled with `i686-pc-windows-msvc`)
- **`scripts/vci_bridge.py`** — Zero-dependency Python 3.8+ fallback (`ctypes` only)

Both communicate via **JSON Lines** over stdin/stdout.

**Critical CWD quirk:** The VCI driver expects the current working directory to be the drive root (`C:\`). The bridge **must** `SetCurrentDirectory("C:\\")` before loading `VCIAccess.dll`.

### 1.5 Alternative Open Hardware Adapters (supported by `psadiag-transport`)

| Adapter | Transport | Key Commands / Frames |
|---------|-----------|----------------------|
| **Arduino PSA CAN** (`ludwig-v`) | Serial (115200 8N1) | `>TX:RX`, `L<id>`, `KU`/`KK`/`S`, `V`/`R` |
| **ELM327 / STN1110 / vLinker** | BT / USB Serial | Native ISO-TP: `AT CAF1` + `AT FC SH`/`SD`/`SM`<br>Raw manual ISO-TP (sniffer): `AT CAF0` + `ATMA` |
| **Lawicel / SLCAN** | Serial / USB CDC-ACM | `S6` (500k), `S4` (125k), `O` (open), `C` (close), `t<id><dlc><data>` |
| **ESP32 WebSocket Bridge** | TCP/WebSocket | `ws://<host>/ws` — JSON frames: `{"id":"7E0","data":"1003","ext":false}` |

---

## 2. OBD-II Pinout & Bus Matrix

### 2.1 AEE2010 (Citroën C5 II, C6, C8, 407, 607, etc.)

| Pin | Signal | Bus | Speed | VCI Line Constant |
|-----|--------|-----|-------|-------------------|
| 3 | CAN-DIAG High | CAN-DIAG | 500 kbps | `LINE_CAN_DIAG = 17` |
| 8 | CAN-DIAG Low | CAN-DIAG | 500 kbps | `LINE_CAN_DIAG = 17` |
| 6 | CAN-I/S High | CAN-IS | 500 kbps | `LINE_CAN_IS = 18` |
| 14 | CAN-I/S Low | CAN-IS | 500 kbps | `LINE_CAN_IS = 18` |

> **ELM327 on AEE2010:** Requires custom OBD cable or adapter to access pins 3/8 (CAN-DIAG). Pins 6/14 (CAN-IS) are standard OBD-II.

### 2.2 NEA2020 (Citroën C4 II, DS4, DS5, etc.)

| Pin | Signal | Bus | Speed | Notes |
|-----|--------|-----|-------|-------|
| 6 | CAN High | CAN-IS | 500 kbps | Direct OBD-II |
| 14 | CAN Low | CAN-IS | 500 kbps | Direct OBD-II |
| 3/8 | — | — | — | Not used for diagnostics |

### 2.3 Legacy / Other Buses

| Bus | VCI Line | Init Method | Notes |
|-----|----------|-------------|-------|
| PSA2000 K-Line | `LINE_CAN_PSA2000 = 0` | `_performInit` | Pre-2004 vehicles |
| Fiat KWP-on-CAN LS6 | `LINE_CAN_FIAT_LS6 = 47` | `_bindProtocol` + `P_KWPOnCAN.pro` | **CAN Low Speed**, pines 6/14 |
| Fiat KWP-on-CAN LS3 | `LINE_CAN_FIAT_LS3 = 48` | `_bindProtocol` + `P_KWPOnCAN.pro` | **CAN Low Speed**, pines 3/8 |

> ⚠️ **Corrección 2026-11-29.** Una versión anterior de esta tabla decía "500 kbps" para
> las líneas FIAT 47/48. Los strings del driver lo contradicen: `UsbDrv.dll` las describe
> literalmente como **"CAN Low Speed"** (pines 6 et 14 para 47, pines 3 et 8 para 48).
> CAN Low Speed es 125 kbps, no 500 kbps. Evidencia y tabla completa en
> `docs/05-ANALISIS-BINARIOS-CAJA.md` §5.2 y §7.
>
> El prefijo `LS6`/`LS3` designa el **par de pines** (6 y 14 / 3 y 8), no la velocidad.

### 2.4 Numeración de protocolos y vías del driver (`[MEDIDO]`)

El driver `UsbDrv.dll` contiene la tabla de protocolos con sus números. Son **datos del
driver**, no del protocolo de aplicación: el número es el que se pasa a `_bindProtocol`.

| Nº | Protocolo | Bus | Vehículo |
|---:|---|---|---|
| `1` | KWP 2000 PSA | línea K | PSA |
| `2` | PSA2 (9600 baudios) | línea K | PSA |
| `3` | DIAGonCAN PSA | CAN | PSA |
| `4` | KWP 2000 TOYOTA | línea K | B0-107-C1 |
| `5` | ISO 9141-2 | línea K | B0-107-C1 |
| `6` | KWP 2000 FIAT | línea K | X250 |
| `7` | KWPonCAN FIAT | CAN | X250 |
| `8` | KWPonCAN MMC | CAN | 4x4 I3I4 |
| `9` | KWPonCAN MCV HS | CAN High Speed | MCV |
| `10` | KWPonCAN MCV LS | CAN Low Speed | MCV |

Mapeo literal de "vías" (líneas de la toma de diagnóstico) a buses:

| Protocolo | Vías (códigos) | Bus |
|---|---|---|
| DIAGonCAN PSA | `17` = CANDIAG · `18` = CANIS | CAN de diagnóstico / CAN I/S |
| KWPonCAN MMC LS | `57` = CAN habitable | CAN |
| KWPonCAN MMC HS | `58` = CANIS | CAN |
| KWPonCAN FIAT | `31`, `33`, `37`–`39`, `41`–`43` (31 → vía 1) · `47` = CAN Low Speed (pines 6 y 14) · `48` = CAN Low Speed (pines 3 y 8) | CAN |
| PSA2 | `2`, `6`, `7`, `9`–`14` | línea K |
| KWP 2000 PSA | vías K | línea K |

> El motor implementa los códigos `0`, `17`, `18`, `47` y `48`. Los demás (`31`–`43`,
> `57`, `58` y las vías de PSA2) quedan **documentados pero no implementados** en
> `psadiag-transport`.
>
> Evidencia byte a byte en `docs/05-ANALISIS-BINARIOS-CAJA.md` §5.2 y §7.

---

## 3. Diagnostic Protocols Matrix

| Feature | `uds` (ISO-14229) | `kwp_is` (KWP2000 IS) | `kwp_hab` (KWP2000 HAB) | `psa2000` (K-Line) | `fiat_kwp` |
|---------|-------------------|------------------------|--------------------------|---------------------|------------|
| **Session Start** | `10 03` (ext) / `10 01` (def) / `10 02` (prog) | `81` (start) | `10 C0` (ext) / `10 81` (def) | `81` | `81` |
| **Session Stop** | `10 01` | `82` | `10 81` | `82` | `82` |
| **ECU Reset** | `11 03` (hard) | — | `31 A8 00` → `71 A8 01`<br>IVI/BSRF/RTBM seq: `10 03` → `19 02 09` → `11 03` | — | — |
| **Security Access** | `27 01`/`02` (seed/key, download)<br>`27 03`/`04` (config) | `27 81`/`82` (L1/L2) | `27 81`/`82` (L1/L2)<br>`27 83`/`84` (L3/L4) | `27 81`/`82` | `27 81`/`82` |
| **Read Data** | `22 <DID>` | `21 <addr> <len>` | `21 <addr> <len>` | `21 <addr> <len>` | `21 <addr> <len>` |
| **Write Data** | `2E <DID> <data>` | `34 <addr> FD 00 00 00 <len> <data> <CRC16-X25>` | `3B <addr> <len> <data>` | `3B <addr> <len> <data>` | `34` (same as `kwp_is`) |
| **Secure Traceability** | `2E 29 01 FD 00 00 00 01 01 01` | — | — | — | — |
| **Read DTCs** | `19 02 09` | `17 FF 00` | `17 FF 00` | `17 FF 00` | `17 FF 00` |
| **Clear DTCs** | `14 FF FF FF` | `14 FF 00` | `14 FF 00` | `18 00 FF 00` | `14 FF 00` |
| **I/O Control** | `2F` / `30` | — | — | — | — |
| **Routine Control** | `31 01` (start) / `31 02` (stop) / `31 03` (result) | — | — | — | — |
| **NRC ResponsePending** | `7F xx 78` | — | — | — | — |
| **PSA Custom NRC** | `7F 3E 03` (SecurityAccessDenied) | — | — | — | — |
| **Arduino Commands** | `KU` (UDS), `S` (sniff) | `KK` (KWP), `S` | `KK`, `S` | `KK`, `S` | `KK`, `S` |

---

## 4. Cryptography & Security Algorithms

### 4.1 PSA Seed/Key Algorithm (Security Access Level 1/2)

**Constants:**
```
SEC_1 = (0xB2, 0x3F, 0xAA)
SEC_2 = (0xB1, 0x02, 0xAB)
```

**Test Vector:**
```
PIN    = 0x50A6
Seed   = 0x242F6A10
Key    = 0x5ADF35FE
```

**Algorithm (exact, verified):** the key is built from four `transform()` passes
combined with bitwise OR. `transform(msb, lsb, sec)` where `sec = (modulus, mul_num, mul_rem)`:

```
value = (msb << 8) | lsb
if value & 0x8000:          # signed 16-bit
    value = -value           # remember the sign
rem = value % sec[0]
num = value / sec[0]        # truncated toward zero
if negative:
    rem = -rem ; num = -num
dom1 = int16(rem) * uint8(sec[2])
dom2 = int16(num) * uint8(sec[1])
result = dom1 - dom2
if result < 0:
    result += (sec[0] * sec[2]) + sec[1]
return result & 0xFFFF
```

```
res_msb = transform(pin>>8,  pin&0xFF,          SEC_1)
        | transform(chg>>24, chg&0xFF,          SEC_2)
res_lsb = transform(chg>>16, (chg>>8)&0xFF,    SEC_1)
        | transform(res_msb>>8, res_msb&0xFF,   SEC_2)
key = ((res_msb & 0xFFFF) << 16) | (res_lsb & 0xFFFF)
```

> ⚠️ **Do not use a simplified XOR/multiply formula.** An earlier revision of
> this document carried `key = ((seed ^ SEC_1[0]) * SEC_1[1] + SEC_1[2]) ^
> ((pin ^ SEC_2[0]) * SEC_2[1] + SEC_2[2])`, which does **not** reproduce the
> test vector (it yields `0xE7AB9E51` for seed `0x242F6A10` / pin `0x50A6`).
> The `transform()` formulation above was re-verified against both known
> vectors and is the correct one.

Full implementation in `crates/psadiag-proto/src/seedkey.rs`
(`psadiag_proto::seedkey::compute_response`).

### 4.2 Equivalence-Class Set-Pruning ECU Key Bruteforce

- **Naïve search space:** 65,536 (16-bit key)
- **ECU equivalence classes:** ~50–200 rounds
- **Method:** Partition keys by ECU response pattern (NRC `0x35` vs `0x37` vs success). Test one representative per class.

### 4.3 CRC16-X25 (PSA Byte Order: `[lo, hi]`)

**Polynomial:** `0x8408` (reflected `0x1021`)
**Init:** `0xFFFF`, **XorOut:** `0xFFFF`, **RefIn/RefOut:** true

**Test Vector:**
```
Input:  34 A0 00 00 00 06 05 D8 00 00 00 00
Output: C2 0C  (hex "C20C")
```

### 4.4 4-Char Alphanumeric Immobilizer PIN Extraction

**Frames (CAN):**
| ID | Byte 0 | Meaning |
|----|--------|---------|
| `0x072` | `0x00` | Challenge frame |
| `0x0A8` | `0x04` | Response frame |

**Timing constraint:** Paired within `-2 ms .. +50 ms`

**Search space:** `36^4 = 1,679,616` (A–Z, 0–9)

**Algorithm:** Brute-force PIN → compute response → match captured `0x0A8` frame.

---

## 5. ECU Flashing (`.cal` / `.ulp`) & Service Routines

### 5.1 Motorola S-Record Layout

| Record | Purpose |
|--------|---------|
| `S0` | Header (filename, etc.) |
| `S1` | 16-bit address data |
| `S2` | 24-bit address data (most flash blocks) |
| `S3` | 32-bit address data |
| `S7`/`S8`/`S9` | Termination (entry point) |

### 5.2 Flash Download Session (UDS)

| Step | Request | Description |
|------|---------|-------------|
| 1 | `10 02` | Programming Session |
| 2 | `27 01` / `27 02` | Security Access (Seed/Key) |
| 3 | `31 01 FF 00 <type> F0 5A` | Erase (type: `00`=code, `01`=data, `02`=boot, `04`=ZI) |
| 4 | `34 <type> 11 00 00` | Prepare (set address/size) |
| 5 | `36 <seq> <addr> <len> <data> <CRC16>` | Transfer Data (repeated) |
| 6 | `37` | Request Download Exit |
| ZI Erase | `31 01 FF 04` | Erase ZI (non-volatile config) |
| ZI Write | `34 83 11 00 00` + `36 01 <ZI+crc1> <crc2>` | Write ZI block |

**CRC16** on each `36` block: CRC16-X25 over `<addr><len><data>`.

### 5.3 Verified Diagbox Service Routines (`31 01 <routine>`)

| Routine Name | ECU | Request | Poll | Notes |
|--------------|-----|---------|------|-------|
| `eco-mode-exit` | BSI `752/652` | `22 F0 80` → `10 03` → `31 01 DF 0A 3C` | `31 03 DF 0A` | Stop/start disable |
| `visiopark-calibrate` | NAC/RCC `764/664` | `10 03` → `27 03/04` → `31 01 DF 0C` | `31 03 DF 0C` | States: `01 01`..`03 XX` |
| `battery-register` | Engine `6A8/688` | `10 03` → `31 01 DF 20` | `31 03 DF 20` | New battery registration |
| `scr-reset-df2b` | Engine `6A8/688` | `10 03` → `31 01 DF 2B` | `31 03 DF 2B` | SCR (AdBlue) reset |
| `scr-reset-dd1e` | Engine `6A8/688` | `10 03` → `31 01 DD 1E` | `31 03 DD 1E` | Alt SCR reset |
| `stop-start-off` | Engine `6A8/688` | `10 03` → `31 01 DF C7 02` | `31 03 DF C7` | Disable stop/start |
| `stop-start-normal` | Engine `6A8/688` | `10 03` → `31 01 DF C7 00` | `31 03 DF C7` | Re-enable stop/start |

---

## 6. Lexia3 / Diagbox Offline Data Formats

### 6.1 `.DBZ` — Binary String Pool

**Header (100 bytes):**

| Offset | Size | Value | Meaning |
|--------|------|-------|---------|
| 0x00 | 4 | `42 13 42 13` | Magic |
| 0x04 | 4 | `index_start` | Offset to index table (u32 LE) |
| 0x08 | 4 | `data_start` | Offset to string data (u32 LE) |
| 0x0C | 4 | `count` | Number of strings (u32 LE) |
| 0x10..0x63 | 84 | — | Reserved / padding (observed as zeros) |

**Index Table** (at `index_start`, `count` entries):
```
u32 offset_le     // ABSOLUTE file offset of the NUL-terminated string
```
> Each entry is **4 bytes**, not 8: there is **no hash field**. This was
> confirmed empirically on `THESAUFR.DBZ` (8 770 435 bytes): `index_start =
> 100`, `data_start = 601228`, `count = 150282`, and
> `data_start - index_start = 601128 = 4 × count`. Interpreting the entries as
> 8-byte records desynchronises the whole table.

**String Data** (at `data_start`):
- NUL-terminated CP1252 (Windows-1252) strings
- No alignment padding between strings
- The offsets are absolute file offsets, not relative to `data_start`:
  entry 0 of `THESAUFR.DBZ` points to `0x00092C8C` and decodes to
  `"dépose"`; the last entry points to `0x0085D346` and decodes to
  `"écouter le bruit de fonctionnement du régulateur de pression"`.

**Verified samples:** `ThesauFR.DBZ` = 150 282 records · `Citactfr.DBZ` =
51 674 · `REF_CITACTFR.DBZ` = 47 810 · `CITTTFR.DBZ` = 82.

### 6.2 `.ZCL` — Dictionary / Compression Index

**Header:**

| Offset | Size | Value | Meaning |
|--------|------|-------|---------|
| 0x00 | 4 | `31 42 31 42` | Magic ("1B1B") |
| 0x04 | 4 | `108` (0x6C) | Fixed: offset to first entry |
| 0x08 | 4 | `data_start` | Offset to string data (u32 LE) |
| 0x0C | 4 | `count` | Number of entries (u32 LE) |

**Entries** (from offset 108, 4 bytes each):
```
u32 offset_le     // ABSOLUTE file offset of the NUL-terminated string
```

**Data Start:**
```
data_start = 108 + 4 * count
```

**Pre-data tag at offset 100** (8 bytes, before the index):
```
b'CITTD=0\n'
```
> The tag is **not constant across the family**: `dicodFR.zcl` carries
> `CITTD=0\n` while other members of the collection carry `CITTA=0\n`.
> A reader must expose the 8 bytes as an opaque header string and must NOT
> assert a specific value.

**Verified sample:** `dicodFR.zcl` = 3 751 027 bytes, `count` = 65 536,
`data_start` = 262 252 (= 108 + 4 × 65 536). Entry 0 points to `0x0004006C`
and decodes to `"ThesoDiag"`; entry 1 to `"Déconnecter le calculateur de
contrôle moteur"`.

### 6.3 PSA OPR / DAM / RPO Codes

**Build Date Epoch:** `1976-11-08` (day 0)

**Date Calculation:**
```
build_date = 1976-11-08 + days_from_opr
```

**Factory Code Table (subset):**

| Code | Factory |
|------|---------|
| `0` | Sochaux (France) |
| `1` | Mulhouse (France) |
| `2` | Rennes (France) |
| `3` | Poissy (France) |
| `4` | Vigo (Spain) |
| `5` | Madrid (Spain) |
| `6` | Ryton (UK, closed) |
| `7` | Mangualde (Portugal) |
| `8` | Wuhan (China) |
| `9` | Porto Real (Brazil) |
| `A` | Kenitra (Morocco) |
| `B` | El Palomar (Argentina) |

**VIN WMI Prefixes (PSA Group):**

| WMI | Brand | Region |
|-----|-------|--------|
| `VF1` | Renault (legacy) | France |
| `VF3` | Peugeot | France |
| `VF7` | Citroën | France |
| `VF8` | DS Automobiles | France |
| `VX1` | Opel/Vauxhall (PSA era) | Germany/UK |
| `LRB` | Dongfeng-PSA | China |
| `9BG` | PSA Brazil | Brazil |
| `8AP` | PSA Argentina | Argentina |

---

## 7. Implementation Checklist (for `psadiag-proto`)

- [ ] `VCIAccess.dll` 32-bit bridge (`psadiag-vci32` + `vci_bridge.py`)
- [ ] ISO-TP (multi-frame, flow control, padding)
- [ ] UDS client (sessions, security, DID, routines, DTC, IO control)
- [ ] KWP2000 client (IS & HAB variants, PSA2000 K-Line)
- [ ] Seed/Key (PSA algo + equivalence-class bruteforce)
- [ ] CRC16-X25 (PSA `[lo,hi]` order)
- [ ] PIN extraction (timestamp pairing, 36^4 search)
- [ ] S-Record parser (S0/S1/S2/S3/S7-9)
- [ ] Flash download session (erase/prepare/transfer/exit + ZI)
- [ ] `.DBZ` reader (CP1252, 4-byte absolute-offset index)
- [ ] `.ZCL` reader (dictionary offsets, opaque pre-data tag)
- [ ] OPR/DAM/RPO decoder (epoch, factory, WMI)
- [ ] Unit tests for all crypto vectors (Section 4)

---

*Generated for the OpenTroenCLI (`psadiag`) workspace — `docs/PROTOCOL.md`*