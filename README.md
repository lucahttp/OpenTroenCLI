# OpenTroenCLI

**OpenTroenCLI** (workspace `psadiag`) — motor de diagnóstico **PSA / Citroën /
Peugeot** para la familia **Lexia 3 / PP2000 / Diagbox**,
reconstruido como proyecto **Rust** (motor + CLI) con una **API Python** encima.

> Licencia: **AGPL-3.0-or-later** — ver [`LICENSE`](LICENSE) y
> [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) (atribución y política de
> contenido: **no se distribuye ningún dato o binario de software OEM**).

> ## ⚠️ Estado
>
> - El motor, los formatos de datos, los protocolos y las guardas de seguridad están **implementados y testeados**.
> - **NO** ha sido validado contra un vehículo real ni contra una caja ACTIA real:
>   la validación disponible hoy es contra **corpus reales** (ficheros
>   `.DBZ`/`.ZCL`), **vectores criptográficos** y el **simulador de ECUs**.
> - Es una reimplementación de **funcionalidad de diagnóstico**. No incluye cracking de
>   licencias, keygens ni elusión de controles de acceso.

---

## Qué hace

| Área | Detalle |
|---|---|
| **Diagnóstico** | Scan global de fallas, lectura/borrado de DTC, valores en vivo, test de actuadores, rutinas de servicio, reset de ECU, lectura/escritura de zonas |
| **Programación** | Inspección de `.CAL`/`.ULP` (Motorola S-record) y descarga de ECU (`0x34`/`0x36`/`0x37`), borrado y escritura de bloque ZI |
| **Protocolos** | UDS (ISO 14229), KWP2000 IS, KWP2000 HAB, PSA2000 K-Line |
| **Hardware** | Caja ACTIA Evolution XS (Lexia 3 clon) vía `VCIAccess.dll`; adaptadores ASCII serie; ELM327/STN1110; SLCAN; puente ESP32 por WebSocket; simulador de ECUs |
| **Datos** | Lectores `.DBZ` / `.ZCL`, perfiles de zona, catálogo EPC/TIS (motor con dataset vacío) |
| **Interfaces** | CLI (`psadiag`), daemon JSON-RPC y API Python — **sin UI gráfica** |

---

## Arquitectura

```
┌───────────────────────────────────────────────────────────────┐
│ psadiag-cli          CLI + daemon JSON-RPC (stdin/stdout)    │
├───────────────────────────────────────────────────────────────┤
│ psadiag-core         Orquestación: backend, sesiones,         │
│                      seguridad, zonas, scan, flash            │
├───────────────────────────────────────────────────────────────┤
│ psadiag-proto        UDS · KWP2000 · seed/key · CRC16 ·       │
│                      DTC · S-record · DBZ · ZCL               │
├───────────────────────────────────────────────────────────────┤
│ psadiag-transport    ACTIA VCI · serie ASCII · ELM327 ·       │
│                      SLCAN · WebSocket · simulador            │
├───────────────────────────────────────────────────────────────┤
│ psadiag-db           SQLite + FTS5: perfiles de zona,         │
│                      catálogos, fichas técnicas               │
├───────────────────────────────────────────────────────────────┤
│ psadiag-sb           Catálogo EPC/TIS (Service Box)            │
├───────────────────────────────────────────────────────────────┤
│ psadiag-i18n         en-US · es-ES · fr-FR                    │
├───────────────────────────────────────────────────────────────┤
│ psadiag-vci32        Puente de 32 bits a VCIAccess.dll        │
└───────────────────────────────────────────────────────────────┘
```

| Crate | Responsabilidad |
|---|---|
| `psadiag-proto` | Protocolo puro: UDS, KWP2000, PSA2000, seed/key, CRC16-X25, decodificador de DTC, S-record, lectores DBZ/ZCL |
| `psadiag-transport` | Transportes: VCI ACTIA, serie ASCII, ELM327, SLCAN, WebSocket, simulador |
| `psadiag-core` | `BackendHandle`: despacha las 24 peticiones, aplica guardas, emite eventos de progreso |
| `psadiag-db` | Almacén SQLite + FTS5, perfiles de zona, decodificación de valores |
| `psadiag-sb` | Motor de catálogo EPC/TIS con importador idempotente |
| `psadiag-cli` | CLI `psadiag` + daemon JSON-RPC + REPL |
| `psadiag-i18n` | Localización (`locales/{en-US,es-ES,fr-FR}/*.ftl`) |
| `psadiag-vci32` | Helper de 32 bits para `VCIAccess.dll` (Borland C++, 64-bit-safe) |

**Contrato único:** las peticiones y respuestas RPC viven **solo** en
`crates/psadiag-core/src/rpc_types.rs` (25 variantes `Req`, 31 variantes `Resp`). La CLI y el paquete Python usan ese mismo contrato.

---

## Compilación

```powershell
# Workspace completo (desde la raíz del repo)
cargo build --workspace

# Puente de 32 bits (solo si usas la caja ACTIA en Windows de 64 bits)
rustup target add i686-pc-windows-msvc
cargo build -p psadiag-vci32 --target i686-pc-windows-msvc
```

Paquete Python (solo stdlib, sin dependencias de terceros):

```powershell
pip install -e .\python
```

Entry point: `psadiag-py`.

---

## Uso — CLI

```powershell
psadiag doctor                              # entorno, adaptadores, simulador
psadiag devices --json                      # dispositivos detectados
psadiag connect --transport vci --awroot C:\AWRoot
psadiag ecu list                            # perfiles de ECU disponibles
psadiag scan --output json                  # scan global de fallas
psadiag dtc read --ecu BSI2010 --output json    # leer fallas de un ECU
psadiag dtc clear --ecu BSI --yes           # borrar fallas (requiere --yes)
psadiag zones read --ecu BSI --all          # leer zonas
psadiag live once --ecu BSI --param rpm      # valor en vivo
psadiag routine run --id eco-mode-exit --yes
psadiag actuator run --id wiper --yes
psadiag reset ecu --ecu BSI --type soft --yes
psadiag flash inspect --file calibracion.CAL
psadiag flash write --ecu BSI --file calibracion.CAL --i-know-what-i-am-doing --yes
psadiag raw --ecu BSI 190209                # comando en crudo
psadiag rpc                                 # daemon JSON-RPC en stdin/stdout
psadiag repl                                # REPL interactivo
```

Flags globales: `--lang {en-us,es-es,fr-fr}`, `--output {table,json,ndjson,csv}`,
`--dry-run`, `--yes`, `--timeout `, `--verbose`, `--transport`, `--port`, `--baud`,
`--bus`, `--protocol`, `--awroot`, `--vci-dll`, `--vci-bridge`, `--assets-dir`.

### Códigos de salida

| Código | Significado |
|---:|---|
| `0` | OK |
| `1` | error interno |
| `2` | error de uso |
| `3` | error de transporte / timeout |
| `4` | NRC del ECU / rechazo de seguridad |
| `5` | **se requiere confirmación**: no se envió nada al vehículo |

---

## Uso — API Python

```python
from psadiag import Psadiag, create_client

# Uso con context manager
with Psadiag() as c:
    print(c.ping())
    c.connect(transport="vci", awroot=r"C:\AWRoot")
    report = c.scan()
    for ecu in report.ecus:
        print(ecu.name, ecu.present, ecu.fault_count)

# O con helper que gestiona el daemon
with create_client() as c:
    print(c.ping())
    c.connect(transport="vci", awroot=r"C:\AWRoot")
    report = c.scan()
    for ecu in report.ecus:
        print(ecu.name, ecu.present, ecu.fault_count)
```

El cliente habla **JSON Lines** por stdin/stdout contra el daemon:

```powershell
psadiag rpc
```

Petición:
```json
{"id":"1","method":"read_dtcs","params":{"target":{"tx_id":"0x752","rx_id":"0x652","protocol":"uds","bus":"diag"},"dtc_family":null}}
```

Respuesta (evento):
```json
{"id":"1","event":"dtcs","data":{"tx_id":"0x752","rx_id":"0x652","protocol":"uds","dtc_family":"BSI","raw_hex":"5902...","dtcs":[{"code":"P0641","description":"...","confirmed":true,"pending":false,"active":true,"mil":false}]}}
```

Los eventos de progreso (`scan_progress`, `zone_progress`, `flash_progress`,
`key_progress`, `can_frame`) se emiten en el mismo flujo.

---

## Modelo de seguridad

Dos capas, y ambas cortan **antes** de tocar el vehículo:

1. **Contrato** — las peticiones destructivas llevan `confirmed: true`.
2. **CLI** — `--yes` en todas las operaciones destructivas; el flash exige además
   `--i-know-what-i-am-doing`.

| Operación | Confirmación |
|---|---|
| `clear_dtcs` | `--yes` |
| `write_zones` | `--yes` |
| `run_routine` | `--yes` |
| `run_actuator` | `--yes` |
| `reset_ecu` | `--yes` |
| `flash_ecu` | `--yes` **y** `--i-know-what-i-am-doing` |

Además:

- `--dry-run` simula la operación sin escribir nada.
- **Nunca** se reenvían escrituras a ciegas (`2E`, `34`, `3B`): si se pierde el ACK, se
  **relee** y se **compara**.
- Tras escribir una zona protegida se ejecuta la escritura de trazabilidad
  `2E 29 01 FD 00 00 00 01 01 01`.

---

## Hardware soportado

| Adaptador | Transporte | Notas |
|---|---|---|
| **ACTIA Evolution XS / Lexia 3 clon** | `VCIAccess.dll` (32 bits) | `VID_103A`, PIDs `f000`–`f008`. Requiere `C:\AWRoot` y `CWD = C:\` al cargar la DLL |
| **Arduino PSA CAN** | Serie 115200 8N1 | Comandos `>TX:RX`, `L<id>`, `KU`/`KK`, `V`, `R` |
| **ELM327 / STN1110 / vLinker** | BT / USB serie | ISO-TP nativo (`AT CAF1`) o sniffer manual (`AT CAF0`) |
| **Lawicel / SLCAN** | Serie / USB CDC | `S6` 500 kbps, `S4` 125 kbps, `O`, `C`, `t<id><dlc><data>` |
| **ESP32 WebSocket** | TCP/WS | `{"id":"7E0","data":"1003","ext":false}` |
| **Simulador** | interno | Para desarrollo sin vehículo |

### Códigos de línea VCI

| Código | Línea |
|---:|---|
| `0` | PSA2000 K-Line |
| `17` | CAN-DIAG (pines 3/8) |
| `18` | CAN I/S (pines 6/14) |
| `47` / `48` | FIAT KWP-on-CAN |

### Descriptores de protocolo

| Descriptor | Bytes | Protocolo |
|---|---|---|
| `DIAG_ON_CAN` | `03 10 E8` | CAN de diagnóstico |
| `UDS_PSA` | `0B` | UDS sobre CAN |
| `KWP2000_PSA` | `01 00` | KWP2000 sobre K-Line |
| `KWP_ON_CAN_FIAT` | `07` | KWP2000 sobre CAN (FIAT) |

---

## Datos

| Formato | Qué es | Detalle |
|---|---|---|
| `.DBZ` | Pool de strings | Magic `42 13 42 13`; cabecera de 100 B; índice de **4 bytes** con offsets **absolutos**; CP1252 |
| `.ZCL` | Diccionario | Magic `31 42 31 42`; `data_start = 108 + 4 × count`; tag **variable** en offset 100 (`CITTA/CITTD/CITTS`) |
| `.CAL` / `.ULP` | Calibración | Motorola S-record (`S0`/`S1`/`S2`/`S3`/`S7`–`S9`); jerarquía `FOUR/SYST/APLI/VERS` |

Estructura esperada de datos en `assets/` (**no incluida en el repo**, ver
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) §2.3):

```
assets/data/{ECU_FAMILIES,ECU_SUPPLIERS,IdentKWPECU,IdentUDSECU,
              ErrorResponse,DTCFailureType,ToolType}.json
assets/data/dtc/*.json        # detalle de fallas por familia
assets/json/**                # perfiles de zona (~54)
assets/simu/                  # car.json + CSV de ECU (simulador)
```

> `IdentKWPECU.json` / `IdentUDSECU.json` son **configuración de zonas**, no tablas de
> identificadores.

El catálogo EPC/TIS es un **motor** (modelo + importador idempotente + SQLite/FTS5) con
el dataset **vacío**. Los únicos registros de ejemplo están marcados `source = "EXAMPLE"`.
No se clonan datos de OEM.

---

## Pruebas

```powershell
cargo test  --workspace
cargo clippy --workspace

python -m pytest .\python\tests -q
```

> **Nota sobre `assets/`**: los directorios `assets/data/`, `assets/json/` y
> `assets/simu/` **no se distribuyen en el repo** por origen OEM (ver
> [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) §2.3). Sin ellos el motor
> compila y los tests del resto de crates pasan; los tests de `psadiag-db` que
> requieren datos de ejemplo fallarán hasta que copies los datos desde una
> fuente que poseas.

Los tests de **corpus real** están marcados `#[ignore]` (el corpus no viaja en el repo):
para ejecutarlos hay que pedirlos explícitamente y apuntar a tu propio corpus con
variables de entorno:

```powershell
$env:PSADIAG_CORPUS_DIR = "C:\ruta\a\tu\corpus\dico"   # THESAUFR.DBZ, dicoAFR.zcl
$env:PSADIAG_ZCL_DIR    = "C:\ruta\a\tu\corpus\zcl"    # 99 .zcl
cargo test -p psadiag-proto -- --ignored
```

Cubren `test_dbz_real_file`, `test_zcl_real_file`, `test_zcl_corpus_all_files` (los
99 `.zcl` reales) y `test_zcl_corpus_tag_distribution`. Sin el corpus presente, esos
tests se saltan solos.

| Validado contra | Estado |
|---|---|
| Corpus real `.DBZ` / `.ZCL` (99 ficheros `.zcl`, `THESAUFR.DBZ` con 150 282 registros) | ✅ |
| Vectores criptográficos (seed/key, CRC16-X25) | ✅ |
| Simulador de ECUs | ✅ |
| Contrato RPC compartido Rust ↔ Python | ✅ |
| **Caja ACTIA real** | ❌ sin hardware |
| **Vehículo real** | ❌ sin hardware |

---

## Documentación

| Documento | Contenido |
|---|---|
| [`ARCHITECTURE.md`](ARCHITECTURE.md) | Contrato de arquitectura y los 8 invariantes de Definition of Done |
| [`docs/PROTOCOL.md`](docs/PROTOCOL.md) | Especificación viva del motor: hardware, VCI, protocolos, cripto, formatos |
| [`docs/HARDWARE.md`](docs/HARDWARE.md) | Caja ACTIA, drivers, montaje y puesta en marcha |
| [`docs/UI_INTEGRATION.md`](docs/UI_INTEGRATION.md) | Cómo consumir el daemon desde una UI |
| [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) | Atribución de terceros y política de contenido (DMCA) |
| [`LICENSE`](LICENSE) | AGPL-3.0-or-later |

---

## Alcance y límites

Este proyecto reimplementa **funcionalidad de diagnóstico** con fines de interoperabilidad,
investigación y preservación de software. No incluye, no muestra y no facilita:

- cracking de licencias ni generación de keys,
- elusión de controles de acceso ni de autenticación,
- copia de código, assets, marca o datos de OEM.

El material original (Lexia 3 / PP2000 / Diagbox) se usa **solo** para **análisis
estático**: no se ejecuta ningún binario original ni extraído.

---

## Estructura

```
OpenTroenCLI/
├── Cargo.toml                 # workspace
├── LICENSE                    # AGPL-3.0-or-later
├── THIRD_PARTY_NOTICES.md     # atribución + política de contenido
├── ARCHITECTURE.md            # contrato + invariantes
├── docs/                      # PROTOCOL.md, HARDWARE.md, UI_INTEGRATION.md
├── crates/
│   ├── psadiag-proto/
│   ├── psadiag-transport/
│   ├── psadiag-core/
│   ├── psadiag-db/
│   ├── psadiag-sb/
│   ├── psadiag-cli/
│   ├── psadiag-i18n/
│   └── psadiag-vci32/
├── python/
│   ├── pyproject.toml
│   └── psadiag/               # API + CLI Python
├── assets/                    # data/ json/ simu/ NO incluidos (ver THIRD_PARTY_NOTICES)
├── scripts/
│   ├── actia_winusb.inf       # INF WinUSB propio (autoria del proyecto)
│   └── vci_bridge.py          # puente de 32 bits sin dependencias
└── locales/{en-US,es-ES,fr-FR}/
```

---

*OpenTroenCLI — reimplementación independiente del comportamiento de
diagnóstico de la cadena Lexia 3 / PP2000 / Diagbox. Licencia AGPL-3.0-or-later.
Sin afiliación con Stellantis ni ACTIA.*