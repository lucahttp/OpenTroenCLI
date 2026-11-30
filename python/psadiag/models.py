from __future__ import annotations

from dataclasses import dataclass, field
from typing import Optional, List, Dict, Any
import json


PROTOCOL_ALIASES = {
    "uds": "uds",
    "kwp_is": "kwp_is",
    "kwp-is": "kwp_is",
    "kwp_hab": "kwp_hab",
    "kwp-hab": "kwp_hab",
    "psa2000": "psa2000",
    "kwp2000": "psa2000",
    "fiat_kwp": "fiat_kwp",
    "fiat-kwp": "fiat_kwp",
}

TRANSPORT_ALIASES = {
    "sim": "sim",
    "simulator": "sim",
    "vci": "vci",
    "lexia": "vci",
    "actia": "vci",
    "serial": "serial",
    "arduino": "serial",
    "elm327": "elm327",
    "elm": "elm327",
    "bluetooth": "elm327",
    "bt": "elm327",
    "slcan": "slcan",
    "lawicel": "slcan",
    "ws": "websocket",
    "websocket": "websocket",
    "actia_usb": "actia_usb",
    "actia-usb": "actia_usb",
    "actiausb": "actia_usb",
}


def normalize_protocol(protocol: Optional[str]) -> Optional[str]:
    """Map a protocol alias to the Rust ProtocolKind serde name."""
    if protocol is None:
        return None
    return PROTOCOL_ALIASES.get(protocol.strip().lower(), protocol.strip().lower())


def normalize_bus(bus: Optional[str]) -> Optional[str]:
    """Map a bus alias to the Rust BusKind serde name (UPPERCASE)."""
    if bus is None:
        return None
    return bus.strip().upper()


def normalize_transport(kind: Optional[str]) -> Optional[str]:
    """Map a transport alias to the Rust TransportKind serde name."""
    if kind is None:
        return None
    return TRANSPORT_ALIASES.get(kind.strip().lower(), kind.strip().lower())


@dataclass
class GlobalScanEntry:
    id: str
    name: str
    family: str
    tx_id: str
    rx_id: str
    bus: str
    protocol: str
    present: bool
    fault_count: int
    part_number: Optional[str] = None
    supplier: Optional[str] = None
    software_version: Optional[str] = None
    calibration_ref: Optional[str] = None
    profile_hint: Optional[str] = None
    dtc_family: Optional[str] = None
    error: Optional[str] = None

    @classmethod
    def from_dict(cls, data: dict) -> GlobalScanEntry:
        return cls(**data)

    def to_dict(self) -> dict:
        return {
            k: v for k, v in self.__dict__.items() if v is not None
        }


@dataclass
class GlobalScanReport:
    scanned_count: int
    present_count: int
    total_faults: int
    battery_voltage: Optional[float] = None
    ecus: List[GlobalScanEntry] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> GlobalScanReport:
        ecus = [GlobalScanEntry.from_dict(e) for e in data.get("ecus", [])]
        return cls(
            scanned_count=data.get("scanned_count", 0),
            present_count=data.get("present_count", 0),
            total_faults=data.get("total_faults", 0),
            battery_voltage=data.get("battery_voltage"),
            ecus=ecus,
        )

    def to_dict(self) -> dict:
        return {
            "scanned_count": self.scanned_count,
            "present_count": self.present_count,
            "total_faults": self.total_faults,
            "battery_voltage": self.battery_voltage,
            "ecus": [e.to_dict() for e in self.ecus],
        }


@dataclass
class EcuIdentInfo:
    tx_id: str
    rx_id: str
    protocol: str
    vin: Optional[str] = None
    part_number: Optional[str] = None
    supplier: Optional[str] = None
    production_date: Optional[str] = None
    serial_number: Optional[str] = None
    calibration_ref: Optional[str] = None
    traceability: Optional[str] = None
    raw_zones: List[tuple] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> EcuIdentInfo:
        raw_zones = data.get("raw_zones", [])
        if isinstance(raw_zones, list):
            raw_zones = [tuple(z) for z in raw_zones]
        return cls(
            tx_id=data["tx_id"],
            rx_id=data["rx_id"],
            protocol=data["protocol"],
            vin=data.get("vin"),
            part_number=data.get("part_number"),
            supplier=data.get("supplier"),
            production_date=data.get("production_date"),
            serial_number=data.get("serial_number"),
            calibration_ref=data.get("calibration_ref"),
            traceability=data.get("traceability"),
            raw_zones=raw_zones,
        )

    def to_dict(self) -> dict:
        return {
            "tx_id": self.tx_id,
            "rx_id": self.rx_id,
            "protocol": self.protocol,
            "vin": self.vin,
            "part_number": self.part_number,
            "supplier": self.supplier,
            "production_date": self.production_date,
            "serial_number": self.serial_number,
            "calibration_ref": self.calibration_ref,
            "traceability": self.traceability,
            "raw_zones": [list(z) for z in self.raw_zones],
        }


@dataclass
class VehicleInfo:
    vin: Optional[str] = None
    manufacturer: Optional[str] = None
    mileage_km: Optional[float] = None
    battery_voltage: Optional[float] = None
    opr: Optional[str] = None
    build_date: Optional[str] = None
    factory: Optional[str] = None
    bsi_ident: Optional[EcuIdentInfo] = None

    @classmethod
    def from_dict(cls, data: dict) -> VehicleInfo:
        bsi = data.get("bsi_ident")
        return cls(
            vin=data.get("vin"),
            manufacturer=data.get("manufacturer"),
            mileage_km=data.get("mileage_km"),
            battery_voltage=data.get("battery_voltage"),
            opr=data.get("opr"),
            build_date=data.get("build_date"),
            factory=data.get("factory"),
            bsi_ident=EcuIdentInfo.from_dict(bsi) if bsi else None,
        )

    def to_dict(self) -> dict:
        result = {}
        for k, v in self.__dict__.items():
            if v is not None:
                if k == "bsi_ident" and v:
                    result[k] = v.__dict__
                else:
                    result[k] = v
        return result


@dataclass
class DecodedDtc:
    code: str
    failure_type_byte: str
    failure_type: str
    description: str
    status_byte: str
    status_flags: List[str] = field(default_factory=list)
    confirmed: bool = False
    pending: bool = False
    active: bool = False
    mil: bool = False

    @classmethod
    def from_dict(cls, data: dict) -> DecodedDtc:
        return cls(**data)


@dataclass
class DtcReport:
    tx_id: str
    rx_id: str
    protocol: str
    dtc_family: Optional[str] = None
    raw_hex: str = ""
    dtcs: List[DecodedDtc] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> DtcReport:
        dtcs = [DecodedDtc.from_dict(d) for d in data.get("dtcs", [])]
        return cls(
            tx_id=data["tx_id"],
            rx_id=data["rx_id"],
            protocol=data["protocol"],
            dtc_family=data.get("dtc_family"),
            raw_hex=data.get("raw_hex", ""),
            dtcs=dtcs,
        )

    def to_dict(self) -> dict:
        return {
            "tx_id": self.tx_id,
            "rx_id": self.rx_id,
            "protocol": self.protocol,
            "dtc_family": self.dtc_family,
            "raw_hex": self.raw_hex,
            "dtcs": [d.__dict__ for d in self.dtcs],
        }


@dataclass
class DtcSnapshot:
    """Mirror of Rust `DtcSnapshot` (freeze frame for one DTC)."""

    dtc_code: str
    snapshot_raw_hex: str
    extended_raw_hex: Optional[str] = None
    mileage_km: Optional[float] = None
    battery_voltage: Optional[float] = None
    entries: List[tuple] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> DtcSnapshot:
        entries = data.get("entries", [])
        if isinstance(entries, list):
            entries = [tuple(e) for e in entries]
        return cls(
            dtc_code=data.get("dtc_code", ""),
            snapshot_raw_hex=data.get("snapshot_raw_hex", ""),
            extended_raw_hex=data.get("extended_raw_hex"),
            mileage_km=data.get("mileage_km"),
            battery_voltage=data.get("battery_voltage"),
            entries=entries,
        )

    def to_dict(self) -> dict:
        return {
            "dtc_code": self.dtc_code,
            "snapshot_raw_hex": self.snapshot_raw_hex,
            "extended_raw_hex": self.extended_raw_hex,
            "mileage_km": self.mileage_km,
            "battery_voltage": self.battery_voltage,
            "entries": [list(e) for e in self.entries],
        }


@dataclass
class ClearAllEcuResult:
    """Mirror of Rust `ClearAllEcuResult`."""

    id: str
    name: str
    tx_id: str
    rx_id: str
    ok: bool
    error: Optional[str] = None

    @classmethod
    def from_dict(cls, data: dict) -> ClearAllEcuResult:
        return cls(
            id=data.get("id", ""),
            name=data.get("name", ""),
            tx_id=data.get("tx_id", ""),
            rx_id=data.get("rx_id", ""),
            ok=data.get("ok", False),
            error=data.get("error"),
        )

    def to_dict(self) -> dict:
        return {
            "id": self.id,
            "name": self.name,
            "tx_id": self.tx_id,
            "rx_id": self.rx_id,
            "ok": self.ok,
            "error": self.error,
        }


@dataclass
class GlobalClearReport:
    """Mirror of Rust `GlobalClearReport`."""

    total_attempted: int
    cleared_count: int
    failed_count: int
    results: List[ClearAllEcuResult] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> GlobalClearReport:
        results = [ClearAllEcuResult.from_dict(r) for r in data.get("results", [])]
        return cls(
            total_attempted=data.get("total_attempted", 0),
            cleared_count=data.get("cleared_count", 0),
            failed_count=data.get("failed_count", 0),
            results=results,
        )

    def to_dict(self) -> dict:
        return {
            "total_attempted": self.total_attempted,
            "cleared_count": self.cleared_count,
            "failed_count": self.failed_count,
            "results": [r.to_dict() for r in self.results],
        }


@dataclass
class BsiFaultLogEntry:
    """Mirror of Rust `BsiFaultLogEntry`."""

    index: int
    dtc_code: str
    status_byte: str
    mileage_km: Optional[float] = None
    raw_hex: str = ""

    @classmethod
    def from_dict(cls, data: dict) -> BsiFaultLogEntry:
        return cls(
            index=data.get("index", 0),
            dtc_code=data.get("dtc_code", ""),
            status_byte=data.get("status_byte", ""),
            mileage_km=data.get("mileage_km"),
            raw_hex=data.get("raw_hex", ""),
        )

    def to_dict(self) -> dict:
        return {
            "index": self.index,
            "dtc_code": self.dtc_code,
            "status_byte": self.status_byte,
            "mileage_km": self.mileage_km,
            "raw_hex": self.raw_hex,
        }


@dataclass
class BsiFaultLogReport:
    """Mirror of Rust `BsiFaultLogReport`."""

    raw_hex: str
    entries: List[BsiFaultLogEntry] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> BsiFaultLogReport:
        entries = [BsiFaultLogEntry.from_dict(e) for e in data.get("entries", [])]
        return cls(
            raw_hex=data.get("raw_hex", ""),
            entries=entries,
        )

    def to_dict(self) -> dict:
        return {
            "raw_hex": self.raw_hex,
            "entries": [e.to_dict() for e in self.entries],
        }


@dataclass
class ZoneWriteItemResult:
    zone_id: str
    before_hex: Optional[str] = None
    requested_hex: str = ""
    after_hex: Optional[str] = None
    ok: bool = False
    verified: bool = False
    dry_run: bool = False
    message: str = ""

    @classmethod
    def from_dict(cls, data: dict) -> ZoneWriteItemResult:
        return cls(**data)


@dataclass
class ZoneWriteReport:
    ecu_name: str
    dry_run: bool
    total: int
    succeeded: int
    failed: int
    traceability_written: bool
    traceability_message: str
    cleanup_ok: bool
    items: List[ZoneWriteItemResult] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> ZoneWriteReport:
        items = [ZoneWriteItemResult.from_dict(i) for i in data.get("items", [])]
        return cls(
            ecu_name=data["ecu_name"],
            dry_run=data["dry_run"],
            total=data["total"],
            succeeded=data["succeeded"],
            failed=data["failed"],
            traceability_written=data["traceability_written"],
            traceability_message=data["traceability_message"],
            cleanup_ok=data["cleanup_ok"],
            items=items,
        )

    def to_dict(self) -> dict:
        return {
            "ecu_name": self.ecu_name,
            "dry_run": self.dry_run,
            "total": self.total,
            "succeeded": self.succeeded,
            "failed": self.failed,
            "traceability_written": self.traceability_written,
            "traceability_message": self.traceability_message,
            "cleanup_ok": self.cleanup_ok,
            "items": [i.__dict__ for i in self.items],
        }


ZONE_STATUS_OK = "Ok"
ZONE_STATUS_NO_RESPONSE = "NoResponse"
ZONE_STATUS_ERROR = "Error"
ZONE_STATUS_INTEGRITY_ERROR = "IntegrityError"


@dataclass
class ZoneStatus:
    """Mirror of Rust `psadiag_db::zone_decode::ZoneStatus` (externally tagged)."""

    variant: str
    message: Optional[str] = None

    @classmethod
    def from_dict(cls, data: Any) -> ZoneStatus:
        if isinstance(data, str):
            return cls(variant=data)
        if isinstance(data, dict):
            if len(data) == 1:
                key, value = next(iter(data.items()))
                return cls(variant=key, message=value if isinstance(value, str) else None)
        raise ValueError(f"Invalid ZoneStatus payload: {data!r}")

    def to_dict(self) -> Any:
        if self.variant == ZONE_STATUS_ERROR and self.message is not None:
            return {ZONE_STATUS_ERROR: self.message}
        return self.variant

    def is_ok(self) -> bool:
        return self.variant == ZONE_STATUS_OK


@dataclass
class DecodedValue:
    """Mirror of Rust `DecodedValue` (internally tagged with content)."""

    kind: str
    value: Any = None

    @classmethod
    def from_dict(cls, data: Any) -> DecodedValue:
        if not isinstance(data, dict):
            raise ValueError(f"Invalid DecodedValue payload: {data!r}")
        kind = data.get("kind")
        value = data.get("value")
        if kind == "enum" and isinstance(value, dict):
            value = {"code": value.get("code"), "label": value.get("label")}
        return cls(kind=kind, value=value)

    def to_dict(self) -> dict:
        return {"kind": self.kind, "value": self.value}


@dataclass
class EnumOption:
    """Mirror of Rust `psadiag_db::ecu::EnumOption`."""

    name: Optional[str] = None
    value: Optional[int] = None
    mask: Optional[str] = None
    label: Optional[str] = None

    @classmethod
    def from_dict(cls, data: dict) -> EnumOption:
        return cls(
            name=data.get("name"),
            value=data.get("value"),
            mask=data.get("mask"),
            label=data.get("label"),
        )

    def to_dict(self) -> dict:
        return {k: v for k, v in self.__dict__.items() if v is not None}


@dataclass
class DecodedField:
    """Mirror of Rust `DecodedField`."""

    id: Optional[str]
    name: str
    form_type: str
    byte: int
    bit_mask: Optional[str]
    raw_hex: str
    display_value: str
    value: DecodedValue
    options: List[EnumOption]
    read_only: bool
    active: bool
    integrity_ok: bool

    @classmethod
    def from_dict(cls, data: dict) -> DecodedField:
        return cls(
            id=data.get("id"),
            name=data.get("name", ""),
            form_type=data.get("form_type", ""),
            byte=data.get("byte", 0),
            bit_mask=data.get("bit_mask"),
            raw_hex=data.get("raw_hex", ""),
            display_value=data.get("display_value", ""),
            value=DecodedValue.from_dict(data["value"]) if data.get("value") is not None else DecodedValue("raw_hex", ""),
            options=[EnumOption.from_dict(o) for o in data.get("options", [])],
            read_only=data.get("read_only", False),
            active=data.get("active", False),
            integrity_ok=data.get("integrity_ok", True),
        )

    def to_dict(self) -> dict:
        return {
            "id": self.id,
            "name": self.name,
            "form_type": self.form_type,
            "byte": self.byte,
            "bit_mask": self.bit_mask,
            "raw_hex": self.raw_hex,
            "display_value": self.display_value,
            "value": self.value.to_dict(),
            "options": [o.to_dict() for o in self.options],
            "read_only": self.read_only,
            "active": self.active,
            "integrity_ok": self.integrity_ok,
        }


@dataclass
class DecodedZone:
    """Mirror of Rust `psadiag_db::zone_decode::DecodedZone`."""

    zone_id: str
    name: str
    tab: str
    raw_hex: str
    read_only: bool
    status: ZoneStatus
    display_value: str
    value: Optional[DecodedValue]
    fields: List[DecodedField]
    integrity_ok: bool

    @classmethod
    def from_dict(cls, data: dict) -> DecodedZone:
        return cls(
            zone_id=data.get("zone_id", ""),
            name=data.get("name", ""),
            tab=data.get("tab", ""),
            raw_hex=data.get("raw_hex", ""),
            read_only=data.get("read_only", False),
            status=ZoneStatus.from_dict(data.get("status", ZONE_STATUS_OK)),
            display_value=data.get("display_value", ""),
            value=DecodedValue.from_dict(data["value"]) if data.get("value") is not None else None,
            fields=[DecodedField.from_dict(f) for f in data.get("fields", [])],
            integrity_ok=data.get("integrity_ok", True),
        )

    def to_dict(self) -> dict:
        return {
            "zone_id": self.zone_id,
            "name": self.name,
            "tab": self.tab,
            "raw_hex": self.raw_hex,
            "read_only": self.read_only,
            "status": self.status.to_dict(),
            "display_value": self.display_value,
            "value": self.value.to_dict() if self.value is not None else None,
            "fields": [f.to_dict() for f in self.fields],
            "integrity_ok": self.integrity_ok,
        }


@dataclass
class LiveSample:
    id: str
    name: str
    category: str
    value: float
    unit: str
    raw_hex: str
    timestamp_ms: int

    @classmethod
    def from_dict(cls, data: dict) -> LiveSample:
        return cls(**data)

    def to_dict(self) -> dict:
        return self.__dict__


@dataclass
class ActuatorResult:
    actuator_id: str
    did_hex: str
    activated: bool
    returned_to_ecu: bool
    activate_response: str
    return_response: str
    duration_ms: int

    @classmethod
    def from_dict(cls, data: dict) -> ActuatorResult:
        return cls(**data)


@dataclass
class RoutineStep:
    poll: int
    status_hex: str
    message: str
    finished: bool
    ok: bool

    @classmethod
    def from_dict(cls, data: dict) -> RoutineStep:
        return cls(**data)


@dataclass
class RoutineResult:
    routine_id: str
    rid_hex: str
    ok: bool
    outcome: str
    elapsed_ms: int
    steps: List[RoutineStep] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> RoutineResult:
        steps = [RoutineStep.from_dict(s) for s in data.get("steps", [])]
        return cls(
            routine_id=data["routine_id"],
            rid_hex=data["rid_hex"],
            ok=data["ok"],
            outcome=data["outcome"],
            elapsed_ms=data["elapsed_ms"],
            steps=steps,
        )


@dataclass
class FlashInspection:
    path: str
    valid: bool
    family_mux: str
    family_name: str
    cal_type: str
    unlock_key: str
    supplier_code: str
    supplier_name: str
    cal_number: str
    data_records: int
    errors: List[str] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> FlashInspection:
        return cls(**data)


@dataclass
class FlashResult:
    path: str
    dry_run: bool
    ok: bool
    frames_sent: int
    total_frames: int
    zi_written: bool
    elapsed_ms: int
    message: str

    @classmethod
    def from_dict(cls, data: dict) -> FlashResult:
        return cls(**data)


@dataclass
class KeyRecoveryResult:
    tx_id: str
    rx_id: str
    protocol: str
    session_hex: str
    sa_level: int
    rounds: int
    elapsed_ms: int
    confirmed_keys: List[str] = field(default_factory=list)
    remaining_candidates: List[str] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> KeyRecoveryResult:
        return cls(**data)


@dataclass
class PinRecoveryResult:
    frames_captured: int
    pairs_matched: int
    pairs_hex: List[tuple] = field(default_factory=list)
    candidates: List[str] = field(default_factory=list)
    elapsed_ms: int = 0

    @classmethod
    def from_dict(cls, data: dict) -> PinRecoveryResult:
        pairs = data.get("pairs_hex", [])
        if isinstance(pairs, list):
            pairs = [tuple(p) for p in pairs]
        return cls(
            frames_captured=data["frames_captured"],
            pairs_matched=data["pairs_matched"],
            pairs_hex=pairs,
            candidates=data.get("candidates", []),
            elapsed_ms=data.get("elapsed_ms", 0),
        )


@dataclass
class CanFrame:
    can_id: int
    payload: List[int] = field(default_factory=list)
    timestamp_ms: float = 0.0

    @classmethod
    def from_dict(cls, data: dict) -> CanFrame:
        return cls(**data)


@dataclass
class SniffSummary:
    total_frames: int
    unique_ids: List[int] = field(default_factory=list)
    elapsed_ms: int = 0
    sample_frames: List[CanFrame] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> SniffSummary:
        frames = [CanFrame.from_dict(f) for f in data.get("sample_frames", [])]
        return cls(
            total_frames=data["total_frames"],
            unique_ids=data.get("unique_ids", []),
            elapsed_ms=data.get("elapsed_ms", 0),
            sample_frames=frames,
        )


@dataclass
class RawCommandResult:
    sent: str
    received: str
    elapsed_ms: int
    nrc: Optional[tuple] = None

    @classmethod
    def from_dict(cls, data: dict) -> RawCommandResult:
        nrc = data.get("nrc")
        if nrc and isinstance(nrc, list):
            nrc = tuple(nrc)
        return cls(
            sent=data["sent"],
            received=data["received"],
            elapsed_ms=data["elapsed_ms"],
            nrc=nrc,
        )


@dataclass
class AdapterInfo:
    name: str
    kind: str
    connected: bool
    configured: bool
    firmware: Optional[str] = None
    api_version: Optional[str] = None
    features: List[str] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict) -> AdapterInfo:
        return cls(**data)


@dataclass
class DetectedDevice:
    name: str
    port: str
    kind_hint: str
    description: str
    vid: Optional[int] = None
    pid: Optional[int] = None
    available: bool = True

    @classmethod
    def from_dict(cls, data: dict) -> DetectedDevice:
        # The one-shot CLI emits "kind" (Rust Debug name, e.g. "ActiaUsb"),
        # the RPC daemon emits "kind_hint" (serde snake_case, e.g. "actia_usb").
        kind = data.get("kind_hint", data.get("kind", ""))
        return cls(
            name=data.get("name", ""),
            port=data.get("port", ""),
            kind_hint=normalize_transport(kind) or "",
            description=data.get("description", ""),
            vid=data.get("vid"),
            pid=data.get("pid"),
            available=data.get("available", True),
        )

    def to_dict(self) -> dict:
        return {
            "name": self.name,
            "port": self.port,
            "kind_hint": self.kind_hint,
            "description": self.description,
            "vid": self.vid,
            "pid": self.pid,
            "available": self.available,
        }


@dataclass
class EcuTarget:
    tx_id: str
    rx_id: str
    protocol: str
    bus: str
    lin_id: Optional[str] = None
    target: Optional[str] = None
    dialog_type: Optional[str] = None

    @classmethod
    def from_dict(cls, data: dict) -> EcuTarget:
        return cls(
            tx_id=data["tx_id"],
            rx_id=data["rx_id"],
            protocol=data["protocol"],
            bus=data["bus"],
            lin_id=data.get("lin_id"),
            target=data.get("target"),
            dialog_type=data.get("dialog_type"),
        )

    def to_dict(self) -> dict:
        result = {
            "tx_id": self.tx_id,
            "rx_id": self.rx_id,
            "protocol": normalize_protocol(self.protocol),
            "bus": normalize_bus(self.bus),
        }
        if self.lin_id is not None:
            result["lin_id"] = self.lin_id
        if self.target is not None:
            result["target"] = self.target
        if self.dialog_type is not None:
            result["dialog_type"] = self.dialog_type
        return result


@dataclass
class TransportConfig:
    kind: str = "sim"
    port: Optional[str] = None
    baud: int = 115200
    url: Optional[str] = None
    awroot: Optional[str] = None
    vci_dll: Optional[str] = None
    vci_bridge_bin: Optional[str] = None
    assets_dir: Optional[str] = None
    isotp_mode: Optional[str] = None
    timeout_ms: int = 3000

    def to_dict(self) -> dict:
        return {
            "kind": normalize_transport(self.kind),
            "port": self.port,
            "baud": self.baud,
            "url": self.url,
            "awroot": self.awroot,
            "vci_dll": self.vci_dll,
            "vci_bridge_bin": self.vci_bridge_bin,
            "assets_dir": self.assets_dir,
            "isotp_mode": self.isotp_mode,
            "timeout_ms": self.timeout_ms,
        }


@dataclass
class DtcOutput:
    """One-shot CLI shape of `psadiag dtc read` (Rust `commands::dtc::DtcOutput`)."""

    code: str
    description: str
    status: str
    confirmed: bool
    pending: bool
    active: bool
    mil: bool

    @classmethod
    def from_dict(cls, data: dict) -> DtcOutput:
        return cls(
            code=data.get("code", ""),
            description=data.get("description", ""),
            status=data.get("status", ""),
            confirmed=data.get("confirmed", False),
            pending=data.get("pending", False),
            active=data.get("active", False),
            mil=data.get("mil", False),
        )


@dataclass
class ZoneOutput:
    """One-shot CLI shape of `psadiag zones read` (Rust `commands::zones::ZoneOutput`)."""

    zone_id: str
    name: str
    value: str
    hex: str
    tab: str
    read_only: bool

    @classmethod
    def from_dict(cls, data: dict) -> ZoneOutput:
        return cls(
            zone_id=data.get("zone_id", ""),
            name=data.get("name", ""),
            value=data.get("value", ""),
            hex=data.get("hex", ""),
            tab=data.get("tab", ""),
            read_only=data.get("read_only", False),
        )
