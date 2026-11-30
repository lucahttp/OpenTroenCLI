"""
psadiag - Python API for PSA (Citroen/Peugeot) Lexia3/PP2000/Diagbox diagnostic stack
"""

from .client import Psadiag, create_client
from .errors import (
    PsadiagError,
    UsageError,
    TransportError,
    EcuError,
    SafetyConfirmationRequired,
    InternalError,
    BinaryNotFoundError,
    DaemonError,
)
from .models import (
    GlobalScanEntry,
    GlobalScanReport,
    GlobalClearReport,
    ClearAllEcuResult,
    EcuIdentInfo,
    VehicleInfo,
    DecodedDtc,
    DtcReport,
    DtcSnapshot,
    BsiFaultLogEntry,
    BsiFaultLogReport,
    ZoneWriteItemResult,
    ZoneWriteReport,
    DecodedZone,
    DecodedField,
    DecodedValue,
    ZoneStatus,
    EnumOption,
    LiveSample,
    ActuatorResult,
    RoutineStep,
    RoutineResult,
    FlashInspection,
    FlashResult,
    KeyRecoveryResult,
    PinRecoveryResult,
    CanFrame,
    SniffSummary,
    RawCommandResult,
    AdapterInfo,
    DetectedDevice,
    EcuTarget,
    TransportConfig,
    DtcOutput,
    ZoneOutput,
)
from .protocol import RequestBuilder, ResponseParser, RpcRequest, RpcResponse
from .oneshot import find_binary, run_oneshot
from .daemon import DaemonClient, daemon_client

__version__ = "0.1.0"

__all__ = [
    # Client
    "Psadiag",
    "create_client",
    # Errors
    "PsadiagError",
    "UsageError",
    "TransportError",
    "EcuError",
    "SafetyConfirmationRequired",
    "InternalError",
    "BinaryNotFoundError",
    "DaemonError",
    # Models
    "GlobalScanEntry",
    "GlobalScanReport",
    "GlobalClearReport",
    "ClearAllEcuResult",
    "EcuIdentInfo",
    "VehicleInfo",
    "DecodedDtc",
    "DtcReport",
    "DtcSnapshot",
    "BsiFaultLogEntry",
    "BsiFaultLogReport",
    "ZoneWriteItemResult",
    "ZoneWriteReport",
    "DecodedZone",
    "DecodedField",
    "DecodedValue",
    "ZoneStatus",
    "EnumOption",
    "LiveSample",
    "ActuatorResult",
    "RoutineStep",
    "RoutineResult",
    "FlashInspection",
    "FlashResult",
    "KeyRecoveryResult",
    "PinRecoveryResult",
    "CanFrame",
    "SniffSummary",
    "RawCommandResult",
    "AdapterInfo",
    "DetectedDevice",
    "EcuTarget",
    "TransportConfig",
    "DtcOutput",
    "ZoneOutput",
    # Protocol
    "RequestBuilder",
    "ResponseParser",
    "RpcRequest",
    "RpcResponse",
    # One-shot
    "find_binary",
    "run_oneshot",
    # Daemon
    "DaemonClient",
    "daemon_client",
]