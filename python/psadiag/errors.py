from __future__ import annotations

from dataclasses import dataclass
from typing import Optional


class PsadiagError(Exception):
    """Base exception for all psadiag errors."""
    exit_code: int = 1

    def __init__(self, message: str, *, exit_code: Optional[int] = None):
        super().__init__(message)
        if exit_code is not None:
            self.exit_code = exit_code


class UsageError(PsadiagError):
    """Usage/parse error (exit code 2)."""
    exit_code = 2


class TransportError(PsadiagError):
    """Transport/connection/timeout error (exit code 3)."""
    exit_code = 3


class EcuError(PsadiagError):
    """ECU negative response (NRC) or security access failure (exit code 4)."""
    exit_code = 4

    def __init__(
        self,
        message: str,
        *,
        nrc: Optional[int] = None,
        sid: Optional[int] = None,
        exit_code: Optional[int] = None,
    ):
        super().__init__(message, exit_code=exit_code)
        self.nrc = nrc
        self.sid = sid

    def __str__(self) -> str:
        base = super().__str__()
        if self.nrc is not None:
            base += f" (NRC=0x{self.nrc:02X})"
        if self.sid is not None:
            base += f" (SID=0x{self.sid:02X})"
        return base


class SafetyConfirmationRequired(PsadiagError):
    """Safety confirmation required for mutating operation (exit code 5)."""
    exit_code = 5


class InternalError(PsadiagError):
    """Internal error (exit code 1)."""
    exit_code = 1


class BinaryNotFoundError(PsadiagError):
    """Rust binary not found."""
    exit_code = 127


class DaemonError(PsadiagError):
    """Daemon communication error."""
    exit_code = 1


@dataclass
class RpcErrorPayload:
    """Structured error from RPC daemon."""
    op_id: Optional[str]
    code: int
    message: str

    @classmethod
    def from_dict(cls, data: dict) -> RpcErrorPayload:
        return cls(
            op_id=data.get("op_id"),
            code=data.get("code", 1),
            message=data.get("message", "Unknown error"),
        )

    def to_exception(self) -> PsadiagError:
        """Convert to appropriate Python exception based on error code."""
        if self.code == 2:
            return UsageError(self.message)
        elif self.code == 3:
            return TransportError(self.message)
        elif self.code == 4:
            return EcuError(self.message)
        elif self.code == 5:
            return SafetyConfirmationRequired(self.message)
        else:
            return InternalError(self.message)


EXIT_CODE_MAP = {
    0: None,
    1: InternalError,
    2: UsageError,
    3: TransportError,
    4: EcuError,
    5: SafetyConfirmationRequired,
    127: BinaryNotFoundError,
}


def exception_from_exit_code(exit_code: int, message: str) -> PsadiagError:
    """Create appropriate exception from process exit code."""
    exc_class = EXIT_CODE_MAP.get(exit_code, InternalError)
    return exc_class(message, exit_code=exit_code)