from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any, Dict, List, Optional, Union
from .models import EcuTarget, TransportConfig


@dataclass
class RpcRequest:
    id: Optional[str] = None
    req: Dict[str, Any] = field(default_factory=dict)

    UNIT_VARIANTS = {
        "ping",
        "disconnect",
        "adapter_info",
        "list_ecus",
        "read_bsi_fault_log",
        "shutdown",
    }

    def to_json(self) -> str:
        import json
        obj = {}
        if self.id is not None:
            obj["id"] = self.id
        method = self.req["method"]
        obj["method"] = method
        params = self.req.get("params")
        if method not in self.UNIT_VARIANTS:
            obj["params"] = params if params is not None else {}
        return json.dumps(obj, separators=(",", ":"))


@dataclass
class RpcResponse:
    id: Optional[str] = None
    event: Optional[str] = None
    data: Any = None

    @classmethod
    def from_json(cls, line: str) -> RpcResponse:
        import json
        data = json.loads(line)
        return cls(
            id=data.get("id"),
            event=data.get("event"),
            data=data.get("data"),
        )

    def is_error(self) -> bool:
        return self.event == "error"

    def is_progress(self) -> bool:
        return self.event in {
            "scan_progress",
            "zone_progress",
            "live_samples",
            "flash_progress",
            "key_progress",
            "can_frame",
            "routine_step",
        }

    def is_final(self) -> bool:
        return not self.is_progress() and self.event not in {"log", "cancelled"}


class RequestBuilder:
    """Build RPC request objects matching the Rust Req enum."""

    _counter = 0

    @classmethod
    def _next_id(cls) -> str:
        cls._counter += 1
        return str(cls._counter)

    @classmethod
    def ping(cls, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(id=id or cls._next_id(), req={"method": "ping", "params": {}})

    @classmethod
    def discover_devices(cls, awroot: Optional[str] = None, id: Optional[str] = None) -> RpcRequest:
        params = {}
        if awroot:
            params["awroot"] = awroot
        return RpcRequest(id=id or cls._next_id(), req={"method": "discover_devices", "params": params})

    @classmethod
    def connect(cls, config: TransportConfig, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(id=id or cls._next_id(), req={"method": "connect", "params": config.to_dict()})

    @classmethod
    def disconnect(cls, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(id=id or cls._next_id(), req={"method": "disconnect", "params": {}})

    @classmethod
    def adapter_info(cls, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(id=id or cls._next_id(), req={"method": "adapter_info", "params": {}})

    @classmethod
    def list_ecus(cls, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(id=id or cls._next_id(), req={"method": "list_ecus", "params": {}})

    @classmethod
    def vehicle_info(cls, opr: Optional[str] = None, id: Optional[str] = None) -> RpcRequest:
        params = {}
        if opr:
            params["opr"] = opr
        return RpcRequest(id=id or cls._next_id(), req={"method": "vehicle_info", "params": params})

    @classmethod
    def global_scan(cls, bus: Optional[str] = None, id: Optional[str] = None) -> RpcRequest:
        params = {}
        if bus:
            params["bus"] = bus
        return RpcRequest(id=id or cls._next_id(), req={"method": "global_scan", "params": params})

    @classmethod
    def read_dtcs(cls, target: EcuTarget, dtc_family: Optional[str] = None, id: Optional[str] = None) -> RpcRequest:
        params = {"target": target.to_dict()}
        if dtc_family:
            params["dtc_family"] = dtc_family
        return RpcRequest(id=id or cls._next_id(), req={"method": "read_dtcs", "params": params})

    @classmethod
    def clear_dtcs(cls, target: EcuTarget, confirmed: bool = False, id: Optional[str] = None) -> RpcRequest:
        params = {"target": target.to_dict(), "confirmed": confirmed}
        return RpcRequest(id=id or cls._next_id(), req={"method": "clear_dtcs", "params": params})

    @classmethod
    def read_zones(
        cls,
        ecu_profile: str,
        zones: Optional[List[str]] = None,
        bus: Optional[str] = None,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {"ecu_profile": ecu_profile}
        if zones:
            params["zones"] = zones
        if bus:
            params["bus"] = bus
        return RpcRequest(id=id or cls._next_id(), req={"method": "read_zones", "params": params})

    @classmethod
    def write_zones(
        cls,
        ecu_profile: str,
        items: List[tuple],
        key: Optional[str] = None,
        write_traceability: bool = True,
        dry_run: bool = False,
        confirmed: bool = False,
        bus: Optional[str] = None,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {
            "ecu_profile": ecu_profile,
            "items": items,
            "write_traceability": write_traceability,
            "dry_run": dry_run,
            "confirmed": confirmed,
        }
        if key:
            params["key"] = key
        if bus:
            params["bus"] = bus
        return RpcRequest(id=id or cls._next_id(), req={"method": "write_zones", "params": params})

    @classmethod
    def read_live_once(cls, param_ids: List[str], id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(
            id=id or cls._next_id(),
            req={"method": "read_live_once", "params": {"param_ids": param_ids}},
        )

    @classmethod
    def start_live_watch(
        cls,
        param_ids: List[str],
        interval_ms: int = 250,
        max_samples: Optional[int] = None,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {"param_ids": param_ids, "interval_ms": interval_ms}
        if max_samples is not None:
            params["max_samples"] = max_samples
        return RpcRequest(id=id or cls._next_id(), req={"method": "start_live_watch", "params": params})

    @classmethod
    def run_actuator(
        cls,
        actuator_id: str,
        duration_secs: Optional[int] = None,
        confirmed: bool = False,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {"actuator_id": actuator_id, "confirmed": confirmed}
        if duration_secs is not None:
            params["duration_secs"] = duration_secs
        return RpcRequest(id=id or cls._next_id(), req={"method": "run_actuator", "params": params})

    @classmethod
    def run_routine(
        cls,
        routine_id: str,
        key: Optional[str] = None,
        arg_hex: Optional[str] = None,
        confirmed: bool = False,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {"routine_id": routine_id, "confirmed": confirmed}
        if key:
            params["key"] = key
        if arg_hex:
            params["arg_hex"] = arg_hex
        return RpcRequest(id=id or cls._next_id(), req={"method": "run_routine", "params": params})

    @classmethod
    def reset_ecu(
        cls,
        target: EcuTarget,
        reset_type: str = "soft",
        ecu_name: Optional[str] = None,
        confirmed: bool = False,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {
            "target": target.to_dict(),
            "reset_type": reset_type,
            "confirmed": confirmed,
        }
        if ecu_name:
            params["ecu_name"] = ecu_name
        return RpcRequest(id=id or cls._next_id(), req={"method": "reset_ecu", "params": params})

    @classmethod
    def read_ecu_ident(cls, target: EcuTarget, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(
            id=id or cls._next_id(),
            req={"method": "read_ecu_ident", "params": {"target": target.to_dict()}},
        )

    @classmethod
    def clear_all_dtcs(
        cls,
        bus: Optional[str] = None,
        confirmed: bool = False,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {"confirmed": confirmed}
        if bus:
            params["bus"] = bus
        return RpcRequest(id=id or cls._next_id(), req={"method": "clear_all_dtcs", "params": params})

    @classmethod
    def read_dtc_snapshot(
        cls,
        target: EcuTarget,
        dtc_code: str,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {"target": target.to_dict(), "dtc_code": dtc_code}
        return RpcRequest(id=id or cls._next_id(), req={"method": "read_dtc_snapshot", "params": params})

    @classmethod
    def read_bsi_fault_log(cls, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(id=id or cls._next_id(), req={"method": "read_bsi_fault_log", "params": {}})

    @classmethod
    def inspect_flash(cls, path: str, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(
            id=id or cls._next_id(),
            req={"method": "inspect_flash", "params": {"path": path}},
        )

    @classmethod
    def flash_ecu(
        cls,
        target: EcuTarget,
        path: str,
        dry_run: bool = False,
        confirmed: bool = False,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {
            "target": target.to_dict(),
            "path": path,
            "dry_run": dry_run,
            "confirmed": confirmed,
        }
        return RpcRequest(id=id or cls._next_id(), req={"method": "flash_ecu", "params": params})

    @classmethod
    def recover_key(
        cls,
        target: EcuTarget,
        start_key: Optional[int] = None,
        end_key: Optional[int] = None,
        max_rounds: Optional[int] = None,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {"target": target.to_dict()}
        if start_key is not None:
            params["start_key"] = start_key
        if end_key is not None:
            params["end_key"] = end_key
        if max_rounds is not None:
            params["max_rounds"] = max_rounds
        return RpcRequest(id=id or cls._next_id(), req={"method": "recover_key", "params": params})

    @classmethod
    def sniff_pin(cls, duration_ms: int = 5000, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(
            id=id or cls._next_id(),
            req={"method": "sniff_pin", "params": {"duration_ms": duration_ms}},
        )

    @classmethod
    def sniff_can(
        cls,
        filter_ids: Optional[List[int]] = None,
        duration_ms: int = 5000,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {"duration_ms": duration_ms}
        if filter_ids:
            params["filter_ids"] = filter_ids
        return RpcRequest(id=id or cls._next_id(), req={"method": "sniff_can", "params": params})

    @classmethod
    def raw_command(
        cls,
        command_hex: str,
        target: Optional[EcuTarget] = None,
        id: Optional[str] = None,
    ) -> RpcRequest:
        params = {"command_hex": command_hex}
        if target:
            params["target"] = target.to_dict()
        return RpcRequest(id=id or cls._next_id(), req={"method": "raw_command", "params": params})

    @classmethod
    def cancel(cls, op_id: str, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(
            id=id or cls._next_id(),
            req={"method": "cancel", "params": {"op_id": op_id}},
        )

    @classmethod
    def shutdown(cls, id: Optional[str] = None) -> RpcRequest:
        return RpcRequest(id=id or cls._next_id(), req={"method": "shutdown", "params": {}})


class ResponseParser:
    """Parse RPC response objects into Python model objects."""

    @staticmethod
    def parse(response: RpcResponse) -> Any:
        if response.is_error():
            from .errors import RpcErrorPayload
            return RpcErrorPayload.from_dict(response.data or {})

        event = response.event
        data = response.data

        if event == "pong":
            return None
        elif event == "devices":
            from .models import DetectedDevice
            return [DetectedDevice.from_dict(d) for d in (data or [])]
        elif event == "connected":
            from .models import AdapterInfo
            return AdapterInfo.from_dict(data)
        elif event == "disconnected":
            return None
        elif event == "adapter_info":
            from .models import AdapterInfo
            return AdapterInfo.from_dict(data) if data else None
        elif event == "ecu_list":
            return data or []
        elif event == "vehicle_info":
            from .models import VehicleInfo
            return VehicleInfo.from_dict(data)
        elif event == "scan_progress":
            return data
        elif event == "scan_complete":
            from .models import GlobalScanReport
            return GlobalScanReport.from_dict(data["report"])
        elif event == "dtcs":
            from .models import DtcReport
            return DtcReport.from_dict(data)
        elif event == "dtcs_cleared":
            return data.get("ok", False)
        elif event == "zone_progress":
            return data
        elif event == "zones_read":
            from .models import DecodedZone
            return [DecodedZone.from_dict(z) for z in data.get("zones", [])]
        elif event == "zones_written":
            from .models import ZoneWriteReport
            return ZoneWriteReport.from_dict(data["report"])
        elif event == "live_samples":
            from .models import LiveSample
            return [LiveSample.from_dict(s) for s in data.get("samples", [])]
        elif event == "live_done":
            return data.get("count", 0)
        elif event == "actuator_done":
            from .models import ActuatorResult
            return ActuatorResult.from_dict(data)
        elif event == "routine_step":
            from .models import RoutineStep
            return RoutineStep.from_dict(data["step"])
        elif event == "routine_done":
            from .models import RoutineResult
            return RoutineResult.from_dict(data["result"])
        elif event == "ecu_reset_done":
            return {"ok": data.get("ok", False), "response": data.get("response", "")}
        elif event == "ecu_ident":
            from .models import EcuIdentInfo
            return EcuIdentInfo.from_dict(data)
        elif event == "all_dtcs_cleared":
            from .models import GlobalClearReport
            return GlobalClearReport.from_dict(data["report"])
        elif event == "dtc_snapshot":
            from .models import DtcSnapshot
            return DtcSnapshot.from_dict(data)
        elif event == "bsi_fault_log":
            from .models import BsiFaultLogReport
            return BsiFaultLogReport.from_dict(data)
        elif event == "flash_inspected":
            from .models import FlashInspection
            return FlashInspection.from_dict(data)
        elif event == "flash_progress":
            return data
        elif event == "flash_done":
            from .models import FlashResult
            return FlashResult.from_dict(data["result"])
        elif event == "key_progress":
            return data
        elif event == "key_done":
            from .models import KeyRecoveryResult
            return KeyRecoveryResult.from_dict(data["result"])
        elif event == "can_frame":
            from .models import CanFrame
            return CanFrame.from_dict(data["frame"])
        elif event == "pin_done":
            from .models import PinRecoveryResult
            return PinRecoveryResult.from_dict(data["result"])
        elif event == "sniff_done":
            from .models import SniffSummary
            return SniffSummary.from_dict(data["summary"])
        elif event == "raw_result":
            from .models import RawCommandResult
            return RawCommandResult.from_dict(data)
        elif event == "cancelled":
            return {"op_id": data.get("op_id")}
        elif event == "log":
            return {"level": data.get("level"), "message": data.get("message")}
        else:
            return data