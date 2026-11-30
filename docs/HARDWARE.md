# HARDWARE — Referencia operativa ACTIA / PSA XS

Checklist de una página para poner en marcha y verificar la caja ACTIA USB.

> ## ⚠️ Anti-brick
> **No flashear V4.4.0 en clones de PP2000/Lexia 3.** Firmware seguro: **921815C / V4.3.2**.
> `psadiag` no envía opcodes de flasheo ni de escritura (`actia_usb_wire::is_allowed_opcode`).

---

## 1. Identificación

| | |
|---|---|
| VID / PID | `0x103A` / `0xF008` |
| `InstanceId` | `USB\VID_103A&PID_F008\...` |
| `unit_id` | `0x09` (PPi Evolution) |
| Endpoints | OUT `0x06`, IN `0x85` (bulk 64 B) |
| Driver | **WinUSB** (firmado por Microsoft) — ver §1.1 |
| `VCIAccess.dll` | PE32 → requiere puente de 32 bits (opcional, camino B) |

### 1.1 Camino de driver soportado: WinUSB

El transporte USB nativo de `psadiag` (`nusb`) habla directamente con **WinUSB**,
que viene firmado por Microsoft en el inbox de Windows; **no** se necesita el
driver propietario de 2006 ni los puertos COM virtuales.

El INF propio del proyecto (`scripts/actia_winusb.inf`) es una *external INF*
que enlaza las secciones de `winusb.inf` mediante `Include`/`Needs`: el binario
que se carga es el de Microsoft, no uno de terceros.

```text
Status=OK  Class=USBDevice  FriendlyName="ACTIA PPi Evolution (WinUSB)"
Service=WINUSB  ProblemCode=0
```

Instalación:

```powershell
pnputil /add-driver .\scripts\actia_winusb.inf /install
```

Alternativa: `Zadig` para asignar WinUSB al dispositivo `103A:F008`.

> **Pendiente de hardware:** el handshake completo de 4 pasos, la tensión de
> batería y cualquier diálogo con una ECU real **requieren un vehículo conectado**
> al OBD. Sin vehículo, `board_info` / `test_comm` / `measure_voltage` dan
> timeout (esperado).

---

## 2. Requisitos del binario

El directorio de trabajo **debe** contener `assets\`, o hay que pasar `--assets-dir`
(ver [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md) §2.3: los datos no se
distribuyen con el repo).

```powershell
.\target\debug\psadiag.exe doctor
# Error "Asset directory not found at any search path" -> faltan assets o CWD incorrecto
```

---

## 3. Verificación rápida (orden)

```powershell
# 1) Estado PnP
Get-PnpDevice -InstanceId "USB\VID_103A&PID_F008*" |
  Format-List FriendlyName, Status, Problem
#   OK -> Status: OK, Problem: CM_PROB_SUCCESS

# 2) Driver cargado (WinUSB es el que usa el camino USB nativo)
Get-CimInstance Win32_PnPEntity | Where-Object DeviceID -match 'VID_103A' |
  Select-Object Name, Service, Status | Format-Table -AutoSize
#   Service=WINUSB  Status=OK

# 3) Deteccion USB nativa
.\target\debug\psadiag.exe actia-probe
#   Found: YES
#   Version: 921815C   (NO V4.4.0)
#   Communication test: PASS
#   Battery voltage: 12.60 V

# 4) Diagnostico global
.\target\debug\psadiag.exe doctor
.\target\debug\psadiag.exe devices
```

`actia-probe` es de **solo lectura**: `0x00/0x09` (Board Info, payload `[0x16,0x06]`),
`0x00/0xFE` (Test Comm), `0x00/0x0B` canal `0x03` (tensión; `resp[0] + resp[1]*0.01`).
Traza: `--usb-trace` (hex a stderr).

---

## 4. Líneas VCI y protocolos

### 4.1 Líneas (código VCI)

| Código | Línea | Protocolo típico | Velocidad |
|---:|---|---|---|
| `0` | PSA2000 K-Line | `KWP2000_PSA` | 9600 baud, init 5-baud |
| `17` | CAN-DIAG | `UDS_PSA` / `DIAG_ON_CAN` | 500 kbps (inferido) |
| `18` | CAN I/S | `UDS_PSA` | 500 kbps (inferido) |
| `47` | FIAT CAN Low Speed (vía 6/14) | `KWP_ON_CAN_FIAT` | 125 kbps |
| `48` | FIAT CAN Low Speed (vía 3/8) | `KWP_ON_CAN_FIAT` | 125 kbps |

> **Pines:** la asignación física de las vías **17/18 no está resuelta**. Los
> números 3/8 y 6/14 son **vías internas de la toma ACTIA** (CAN Low Speed,
> líneas 47/48). No asumir pines OBD-II para 17/18.

### 4.2 Descriptores de protocolo

| Protocolo | Valor | Descriptor |
|---|---:|---|
| `KWP2000_PSA` | 1 | `01 00` |
| `PSA2` | 2 | — |
| `DIAG_ON_CAN` | 3 | `03 10 E8` |
| `KWP2000_FIAT` | 6 | — |
| `KWP_ON_CAN_FIAT` | 7 | `07` |
| `UDS_PSA` | 11 | `0B` |

### 4.3 Comandos

```powershell
--bus      diag | is | kline | auto
--protocol uds | kwp_is | kwp_hab | psa2000 | fiat_kwp
--transport sim | vci | actia-usb | serial | elm327 | slcan | ws
```

```powershell
# UDS sobre CAN-DIAG
.\target\debug\psadiag.exe --transport actia-usb --bus diag --protocol uds connect
# KWP2000 sobre K-Line
.\target\debug\psadiag.exe --transport actia-usb --bus kline --protocol psa2000 connect
```

### 4.4 Inicialización de línea

| Modo | Payload |
|---|---|
| Fast init | `[ecu_addr, 0xF1]` |
| 5-baud | `[ecu_addr]` |

Comandos: `0xDD/0x01` = CAN & KWP-on-CAN, `0xDD/0x02` = K-Line.

---

## 5. Camino B — VCI clásico (`VCIAccess.dll`)

Solo si el USB nativo no funciona o se dispone de una **copia propia y legal**
del stack VCI de 32 bits (`VCIAccess.dll` de la distribución de la caja). Ese
binario **no** se distribuye con este proyecto.

```
psadiag (64) --JSON Lines--> psadiag-vci32.exe (32) --DLL--> VCIAccess.dll (32) --> caja
```

| Requisito | Notas |
|---|---|
| `VCIAccess.dll` (PE32) | Proveedor por el usuario; apuntar con `--vci-dll` |
| `psadiag-vci32.exe` | Compilar: `cargo build -p psadiag-vci32 --target i686-pc-windows-msvc` |
| `scripts/vci_bridge.py` | Fallback en Python puro (no bloqueante) |

```powershell
.\target\debug\psadiag.exe --transport vci `
  --awroot "C:\AWRoot" `
  --vci-dll "C:\AWRoot\Common\VCIAccess.dll" `
  --vci-bridge ".\target\debug\psadiag-vci32.exe" `
  devices
```

> **CWD crítico:** `VCIAccess.dll` espera el directorio de trabajo en la **raíz
> de la unidad** (`C:\`). El puente de 32 bits hace `SetCurrentDirectory("C:\\")`
> antes de cargarla (`crates/psadiag-transport/src/vci.rs`, `scripts/vci_bridge.py`).

### Comandos VCI

`connect` · `disconnect` · `info` · `configure` · `perform_init` ·
`send_receive` · `send_receive_multiple` · `get_analog_data` · `quit`

`get_analog_data`: canal `0x03` = +VBat, `0x04` = auxiliar.

---

## 6. Notas de protocolo (resumen)

- Cabecera de aplicación de 20 bytes; `reply[0x0E]` = estado (`0x01`/`0x03` = OK); datos desde `reply[20]`.
- Longitud del payload: little-endian en `raw[3]`/`raw[4]`.
- Allowlist (`is_allowed_opcode`): `0x00` -> `{0x03,0x04,0x05,0x09,0x0A,0x0B,0x16,0x40,0xFE}`;
  `0xDD` -> `{0x01,0x02,0xFF}`. Nada más sale.
- Comandos ASCII de la caja: `V`, `R`, `K`, `S`, `KU`, `KK`, `L<id>`, `>TX:RX`;
  payload hex **MAYÚSCULAS** + `\n`; respuesta hasta `\r`.
- Respuestas PSA: `7F 3E 03` (acceso denegado), `7F xx 78` (pending, esperar hasta 30 s).
- Borrado de fallas PSA2000 K-Line: `18 00 FF 00` (no `14 FF 00`).

---

## 7. Seguridad

- Estacionado, freno de mano, motor OFF salvo indicación expresa.
- **No** cortar ni puentear la batería con la caja conectada.
- Nada de flasheo / programación de llaves / escritura de EEPROM o FLASH.
- Leer identificadores antes de cualquier escritura.
- Solo operaciones `--yes` explícitas para todo lo destructivo.
