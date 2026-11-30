from __future__ import annotations

import json
import os
import subprocess
import sys
import threading
import time
from contextlib import contextmanager
from pathlib import Path
from queue import Queue, Empty
from typing import Any, Dict, Generator, List, Optional, Callable

from .errors import (
    BinaryNotFoundError,
    DaemonError,
    EcuError,
    InternalError,
    PsadiagError,
    SafetyConfirmationRequired,
    TransportError,
    UsageError,
    RpcErrorPayload,
    exception_from_exit_code,
)
from .models import EcuTarget, TransportConfig
from .protocol import RequestBuilder, ResponseParser, RpcRequest, RpcResponse


class DaemonClient:
    """JSON-RPC daemon client for streaming operations."""

    def __init__(
        self,
        binary: Path,
        transport: str = "sim",
        port: Optional[str] = None,
        baud: int = 115200,
        bus: Optional[str] = None,
        protocol: Optional[str] = None,
        timeout: int = 30,
        assets_dir: Optional[str] = None,
    ):
        self.binary = binary
        self.transport = transport
        self.port = port
        self.baud = baud
        self.bus = bus
        self.protocol = protocol
        self.timeout = timeout
        self.assets_dir = assets_dir

        self._process: Optional[subprocess.Popen] = None
        self._reader_thread: Optional[threading.Thread] = None
        self._response_queue: Queue = Queue()
        self._pending: Dict[str, Queue] = {}
        self._stream_callbacks: Dict[str, List[Callable]] = {}
        self._lock = threading.Lock()
        self._running = False
        self._request_counter = 0
        self._connected = False

    def _next_id(self) -> str:
        with self._lock:
            self._request_counter += 1
            return str(self._request_counter)

    def start(self) -> None:
        """Start the daemon subprocess."""
        if self._running:
            return

        common_args = [
            "--transport", self.transport,
            "--baud", str(self.baud),
            "--timeout", str(self.timeout),
        ]
        if self.port:
            common_args.extend(["--port", self.port])
        if self.bus:
            common_args.extend(["--bus", self.bus])
        if self.protocol:
            common_args.extend(["--protocol", self.protocol])
        if self.assets_dir:
            common_args.extend(["--assets-dir", self.assets_dir])

        cmd = [str(self.binary)] + common_args + ["rpc"]

        try:
            self._process = subprocess.Popen(
                cmd,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                bufsize=1,
            )
        except FileNotFoundError:
            raise BinaryNotFoundError(f"Binary not found: {self.binary}")
        except Exception as e:
            raise DaemonError(f"Failed to start daemon: {e}")

        self._running = True
        self._reader_thread = threading.Thread(target=self._read_loop, daemon=True)
        self._reader_thread.start()

        # Wait a bit for daemon to start
        time.sleep(0.1)

        # Check if process died immediately
        if self._process.poll() is not None:
            stderr = self._process.stderr.read() if self._process.stderr else ""
            raise DaemonError(f"Daemon exited immediately: {stderr}")

    def _read_loop(self) -> None:
        """Background thread reading lines from daemon stdout."""
        assert self._process is not None
        assert self._process.stdout is not None

        while self._running:
            line = self._process.stdout.readline()
            if not line:
                # EOF or process ended
                break
            line = line.strip()
            if not line:
                continue

            try:
                resp = RpcResponse.from_json(line)
            except json.JSONDecodeError as e:
                # Log but don't crash - put error in queue
                self._response_queue.put(("malformed", line, e))
                continue

            req_id = resp.id

            if req_id and req_id in self._pending:
                # Direct response to pending request
                self._pending[req_id].put(resp)
            elif req_id and req_id in self._stream_callbacks:
                # Response for streaming op (matched by request ID) - includes both progress and final
                for cb in self._stream_callbacks[req_id]:
                    try:
                        cb(resp)
                    except Exception:
                        pass  # Callback errors shouldn't break reader
            elif resp.is_progress():
                # Streaming event - deliver to callbacks by op_id in data
                op_id = None
                if resp.data and isinstance(resp.data, dict):
                    op_id = resp.data.get("op_id")
                if op_id and op_id in self._stream_callbacks:
                    for cb in self._stream_callbacks[op_id]:
                        try:
                            cb(resp)
                        except Exception:
                            pass
            else:
                # Unmatched response. The Rust daemon drops the request id of
                # error replies to simple requests and leaves the stale id in
                # its FIFO, so a missing/unknown id belongs to the only
                # request that is still waiting for a reply.
                pending = self._only_pending()
                if pending is not None:
                    pending.put(resp)
                else:
                    self._response_queue.put(("response", resp, None))

    def _only_pending(self) -> Optional[Queue]:
        """Return the single pending response queue, if there is exactly one."""
        with self._lock:
            if len(self._pending) == 1:
                return next(iter(self._pending.values()))
        return None

    def stop(self) -> None:
        """Stop the daemon subprocess."""
        if not self._running:
            return

        self._running = False

        if self._process and self._process.stdin:
            try:
                shutdown_req = RequestBuilder.shutdown()
                self._process.stdin.write(shutdown_req.to_json() + "\n")
                self._process.stdin.flush()
            except Exception:
                pass

        if self._process:
            try:
                self._process.wait(timeout=2)
            except subprocess.TimeoutExpired:
                self._process.kill()
                self._process.wait()

        self._process = None
        self._connected = False

    def __enter__(self) -> DaemonClient:
        self.start()
        return self

    def __exit__(self, exc_type, exc_val, exc_tb) -> None:
        self.stop()

    def _send_request(self, request: RpcRequest) -> RpcResponse:
        """Send a request and wait for the matching response."""
        if not self._running:
            self.start()

        if not request.id:
            request.id = self._next_id()

        response_queue: Queue = Queue()
        with self._lock:
            self._pending[request.id] = response_queue

        try:
            assert self._process is not None
            assert self._process.stdin is not None
            self._process.stdin.write(request.to_json() + "\n")
            self._process.stdin.flush()
        except Exception as e:
            with self._lock:
                self._pending.pop(request.id, None)
            raise DaemonError(f"Failed to send request: {e}")

        try:
            resp = response_queue.get(timeout=self.timeout)
        except Empty:
            with self._lock:
                self._pending.pop(request.id, None)
            raise DaemonError(f"Request {request.id} timed out")
        finally:
            with self._lock:
                self._pending.pop(request.id, None)

        return resp

    def request(self, request: RpcRequest) -> Any:
        """Send request and return parsed response data."""
        resp = self._send_request(request)

        if resp.is_error():
            err = RpcErrorPayload.from_dict(resp.data or {})
            raise err.to_exception()

        return ResponseParser.parse(resp)

    def request_stream(
        self,
        request: RpcRequest,
        on_progress: Optional[Callable[[RpcResponse], None]] = None,
    ) -> Generator[Any, None, Any]:
        """Send request and yield progress events, returning final result.
        
        For streaming operations (scan, read_zones, etc.), the daemon does not send
        an immediate response. Instead, it sends progress events and a final result
        all with the original request ID. This method sends the request and then
        waits for events via the callback queue.
        """
        if not request.id:
            request.id = self._next_id()

        op_id = request.id

        # Register progress callbacks
        callbacks = []
        if on_progress:
            callbacks.append(on_progress)

        progress_queue: Queue = Queue()

        def queue_progress(r: RpcResponse) -> None:
            progress_queue.put(r)

        callbacks.append(queue_progress)

        with self._lock:
            self._stream_callbacks[op_id] = callbacks

        # Send request (don't wait for initial response - streaming ops don't send one)
        try:
            assert self._process is not None
            assert self._process.stdin is not None
            self._process.stdin.write(request.to_json() + "\n")
            self._process.stdin.flush()
        except Exception as e:
            with self._lock:
                self._stream_callbacks.pop(op_id, None)
            raise DaemonError(f"Failed to send request: {e}")

        final_result = None
        try:
            while True:
                try:
                    prog_resp = progress_queue.get(timeout=self.timeout)
                except Empty:
                    raise DaemonError(f"Stream {op_id} timed out")

                if prog_resp.is_error():
                    err = RpcErrorPayload.from_dict(prog_resp.data or {})
                    raise err.to_exception()

                if prog_resp.is_final():
                    final_result = ResponseParser.parse(prog_resp)
                    break

                yield ResponseParser.parse(prog_resp)
        finally:
            with self._lock:
                self._stream_callbacks.pop(op_id, None)

        if final_result is not None:
            yield final_result

    def cancel(self, op_id: str) -> None:
        """Cancel an in-progress operation."""
        req = RequestBuilder.cancel(op_id, id=self._next_id())
        self._send_request(req)

    # Convenience methods matching high-level API

    def ping(self) -> None:
        self.request(RequestBuilder.ping())

    def discover_devices(self, awroot: Optional[str] = None) -> List[Any]:
        from .models import DetectedDevice
        return self.request(RequestBuilder.discover_devices(awroot))

    def connect(self, config: TransportConfig) -> Any:
        from .models import AdapterInfo
        result = self.request(RequestBuilder.connect(config))
        self._connected = True
        return result

    def disconnect(self) -> None:
        self.request(RequestBuilder.disconnect())
        self._connected = False

    def transport_config(self) -> TransportConfig:
        """Transport configuration mirroring the CLI's global flags."""
        return TransportConfig(
            kind=self.transport,
            port=self.port,
            baud=self.baud,
            assets_dir=self.assets_dir,
            timeout_ms=self.timeout * 1000,
        )

    def ensure_connected(self) -> None:
        """Open the transport if needed (mirrors the CLI's ensure_connected)."""
        if self._connected:
            return
        self.connect(self.transport_config())

    def adapter_info(self) -> Any:
        from .models import AdapterInfo
        return self.request(RequestBuilder.adapter_info())

    def list_ecus(self) -> List[str]:
        return self.request(RequestBuilder.list_ecus())

    def vehicle_info(self, opr: Optional[str] = None) -> Any:
        from .models import VehicleInfo
        return self.request(RequestBuilder.vehicle_info(opr))

    def global_scan(self, bus: Optional[str] = None) -> Generator[Any, None, Any]:
        req = RequestBuilder.global_scan(bus)
        return self.request_stream(req)

    def read_dtcs(self, target: EcuTarget, dtc_family: Optional[str] = None) -> Any:
        from .models import DtcReport
        return self.request(RequestBuilder.read_dtcs(target, dtc_family))

    def clear_dtcs(self, target: EcuTarget, confirmed: bool = False) -> bool:
        return self.request(RequestBuilder.clear_dtcs(target, confirmed))

    def read_zones(
        self,
        ecu_profile: str,
        zones: Optional[List[str]] = None,
        bus: Optional[str] = None,
    ) -> List[Any]:
        from .models import DecodedZone
        return self.request(RequestBuilder.read_zones(ecu_profile, zones, bus))

    def write_zones(
        self,
        ecu_profile: str,
        items: List[tuple],
        key: Optional[str] = None,
        write_traceability: bool = True,
        dry_run: bool = False,
        confirmed: bool = False,
        bus: Optional[str] = None,
    ) -> Any:
        from .models import ZoneWriteReport
        return self.request(RequestBuilder.write_zones(
            ecu_profile, items, key, write_traceability, dry_run, confirmed, bus
        ))

    def read_live_once(self, param_ids: List[str]) -> List[Any]:
        from .models import LiveSample
        return self.request(RequestBuilder.read_live_once(param_ids))

    def live_watch(
        self,
        param_ids: List[str],
        interval_ms: int = 250,
        max_samples: Optional[int] = None,
    ) -> Generator[Any, None, Any]:
        req = RequestBuilder.start_live_watch(param_ids, interval_ms, max_samples)
        return self.request_stream(req)

    def run_actuator(
        self,
        actuator_id: str,
        duration_secs: Optional[int] = None,
        confirmed: bool = False,
    ) -> Any:
        from .models import ActuatorResult
        return self.request(RequestBuilder.run_actuator(actuator_id, duration_secs, confirmed))

    def run_routine(
        self,
        routine_id: str,
        key: Optional[str] = None,
        arg_hex: Optional[str] = None,
        confirmed: bool = False,
    ) -> Any:
        from .models import RoutineResult
        return self.request(RequestBuilder.run_routine(routine_id, key, arg_hex, confirmed))

    def reset_ecu(
        self,
        target: EcuTarget,
        reset_type: str = "soft",
        ecu_name: Optional[str] = None,
        confirmed: bool = False,
    ) -> bool:
        return self.request(RequestBuilder.reset_ecu(target, reset_type, ecu_name, confirmed))

    def read_ecu_ident(self, target: EcuTarget) -> Any:
        from .models import EcuIdentInfo
        return self.request(RequestBuilder.read_ecu_ident(target))

    def clear_all_dtcs(
        self,
        bus: Optional[str] = None,
        confirmed: bool = False,
    ) -> Any:
        from .models import GlobalClearReport
        return self.request(RequestBuilder.clear_all_dtcs(bus, confirmed))

    def read_dtc_snapshot(self, target: EcuTarget, dtc_code: str) -> Any:
        from .models import DtcSnapshot
        return self.request(RequestBuilder.read_dtc_snapshot(target, dtc_code))

    def read_bsi_fault_log(self) -> Any:
        from .models import BsiFaultLogReport
        return self.request(RequestBuilder.read_bsi_fault_log())

    def inspect_flash(self, path: str) -> Any:
        from .models import FlashInspection
        return self.request(RequestBuilder.inspect_flash(path))

    def flash_ecu(
        self,
        target: EcuTarget,
        path: str,
        dry_run: bool = False,
        confirmed: bool = False,
    ) -> Any:
        from .models import FlashResult
        return self.request(RequestBuilder.flash_ecu(target, path, dry_run, confirmed))

    def recover_key(
        self,
        target: EcuTarget,
        start_key: Optional[int] = None,
        end_key: Optional[int] = None,
        max_rounds: Optional[int] = None,
    ) -> Any:
        from .models import KeyRecoveryResult
        return self.request(RequestBuilder.recover_key(target, start_key, end_key, max_rounds))

    def raw_command(
        self,
        command_hex: str,
        target: Optional[EcuTarget] = None,
    ) -> Any:
        from .models import RawCommandResult
        return self.request(RequestBuilder.raw_command(command_hex, target))


@contextmanager
def daemon_client(*args, **kwargs) -> Generator[DaemonClient, None, None]:
    """Context manager for DaemonClient."""
    client = DaemonClient(*args, **kwargs)
    try:
        client.start()
        yield client
    finally:
        client.stop()