#!/usr/bin/env python3
"""
vci_bridge.py — 32-bit standalone bridge for ACTIA Evolution XS VCIAccess.dll
Python stdlib only (no PySide6/Qt). Communicates via JSON lines on stdin/stdout.
"""

import sys
import json
import ctypes
import os
import argparse
import re
from datetime import datetime
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple, Union


class MockVCI:
    """In-memory mock backend for testing without hardware."""

    def __init__(self):
        self.connected = False
        self.configured = False
        self.protocol = None
        self.ecu_desc = None
        self.mock_version = 322
        self.mock_firmware = "MOCK_FW_1.0"

    def _openSession(self) -> int:
        self.connected = True
        return 0

    def _closeSession(self) -> int:
        self.connected = False
        self.configured = False
        return 0

    def _getVersion(self) -> int:
        return self.mock_version

    def _getFirmwareVersion(self, buffer: ctypes.c_char_p, size: int) -> int:
        data = self.mock_firmware.encode()
        if len(data) < size:
            ctypes.memmove(buffer, data, len(data))
            return len(data)
        return -10

    def _changeComLine(self, line: int) -> int:
        return 0

    def _bindProtocol(self, desc: bytes, length: int) -> int:
        return 0

    def _writeAndRead(self, ecu_desc: bytes, ecu_len: int, in_buf: bytes, in_len: int,
                      out_buf: ctypes.c_char_p, out_size: int, timeout: int) -> int:
        if in_buf[0:2] == b'\x10\x03':
            resp = bytes.fromhex("5003003201F0")
        elif in_buf[0:1] == b'\x22':
            resp = bytes.fromhex("62" + in_buf[1:3].hex() + "00112233445566778899AABBCCDDEEFF")
        else:
            resp = bytes.fromhex("7F" + in_buf[0:1].hex() + "11")
        if len(resp) < out_size:
            ctypes.memmove(out_buf, resp, len(resp))
            return len(resp)
        return -10

    def _writeAndReadMultipleFrames(self, ecu_desc: bytes, ecu_len: int, in_buf: bytes, in_len: int,
                                    responses: int, out_buf: ctypes.c_char_p, out_size: int, timeout: int) -> int:
        return self._writeAndRead(ecu_desc, ecu_len, in_buf, in_len, out_buf, out_size, timeout)

    def _performInit(self, ecu_desc: bytes, ecu_len: int, out_buf: ctypes.c_char_p, out_size: int) -> int:
        resp = bytes.fromhex("5003003201F0")
        if len(resp) < out_size:
            ctypes.memmove(out_buf, resp, len(resp))
            return len(resp)
        return -10

    def _getAnalogicData(self, channel: int, value_ptr: ctypes.POINTER(ctypes.c_float)) -> int:
        ctypes.memmove(value_ptr, ctypes.byref(ctypes.c_float(12.34)), ctypes.sizeof(ctypes.c_float))
        return 0


class VCIBridge:
    KWP2000_PSA = 1
    PSA2 = 2
    DIAG_ON_CAN = 3
    KWP2000_FIAT = 6
    KWP_ON_CAN_FIAT = 7
    UDS_PSA = 11

    LINE_CAN_DIAG = 17
    LINE_CAN_IS = 18
    LINE_CAN_PSA2000 = 0
    LINE_CAN_FIAT_LS6 = 47
    LINE_CAN_FIAT_LS3 = 48

    pd_DIAG_ON_CAN = "03 10 E8"
    pd_KWP_ON_CAN_FIAT = "07"
    pd_KWP2000PSA = "01 00"
    pd_UDS_PSA = "0B"

    MSG_BUFFER = 2048

    def __init__(self, dll_path: str, awroot: str, mock: bool):
        self.dll_path = dll_path
        self.awroot = awroot
        self.mock = mock
        self.vci = None
        self.mock_vci = MockVCI() if mock else None
        self.connected = False
        self.currEcuDesc: Optional[Tuple[bytes, int]] = None
        self.active_protocol: Optional[str] = None
        self.awroot_drive = str(Path(awroot).drive or "C:") + "\\"

    def log(self, message: str):
        self.send_response("log", {"message": f"[VCI-32] {message}"})

    def send_response(self, command: str, data: Dict[str, Any]):
        response = {
            "command": command,
            "timestamp": datetime.now().isoformat(),
            "data": data
        }
        print(json.dumps(response), flush=True)

    def statusToStr(self, code: int) -> str:
        status_codes = {
            0: "OPERATION SUCCEEDED",
            1: "OPERATION SUCCEEDED (ALT)",
            -1: "HARDWARE ERROR",
            -2: "SOFTWARE ERROR",
            -3: "MISSING DRIVER RESOURCE",
            -4: "CABLE IS UNPLUGGED",
            -5: "NO RESPONSE FROM ECU",
            -6: "INVALID COMMUNICATION LINE",
            -7: "INVALID PROTOCOL DESCRIPTOR",
            -8: "INVALID ECU DESCRIPTOR",
            -9: "INVALID FUNCTION ORDER",
            -10: "RESPONSE BUFFER OVERFLOW",
            -11: "COMMUNICATION TIMEOUT",
            -12: "VCI BUSY",
            -13: "INVALID PARAMETER",
            -14: "INITIALIZATION FAILED",
            -15: "PROTOCOL NOT SUPPORTED"
        }
        return status_codes.get(code, f"UNKNOWN ERROR {code}")

    def bytesEncode(self, pd: str, divisor: Optional[str] = " ") -> Tuple[bytes, int]:
        if divisor is None:
            byt = re.findall('.{1,2}', pd)
        else:
            byt = pd.split(" ")
        out = [int(by, 16) for by in byt]
        buf = ctypes.create_string_buffer(bytes(out), len(out))
        return buf.raw[:len(out)], len(out)

    def _with_drive_root(self, func):
        saved_cwd = os.getcwd()
        try:
            os.chdir(self.awroot_drive)
            return func()
        finally:
            os.chdir(saved_cwd)

    def load_dll(self) -> bool:
        if self.mock:
            self.vci = self.mock_vci
            self.log("Mock VCI backend loaded")
            return True
        try:
            self.vci = ctypes.CDLL(self.dll_path)
            self._setup_dll_signatures()
            self.log(f"VCI DLL loaded: {self.dll_path}")
            return True
        except Exception as e:
            self.log(f"Failed to load VCI DLL: {e}")
            self.vci = None
            return False

    def _setup_dll_signatures(self):
        self.vci._openSession.restype = ctypes.c_int
        self.vci._closeSession.restype = ctypes.c_int
        self.vci._getVersion.restype = ctypes.c_int
        self.vci._getFirmwareVersion.restype = ctypes.c_int
        self.vci._getFirmwareVersion.argtypes = [ctypes.c_char_p, ctypes.c_int]
        self.vci._changeComLine.restype = ctypes.c_int
        self.vci._changeComLine.argtypes = [ctypes.c_int]
        self.vci._bindProtocol.restype = ctypes.c_int
        self.vci._bindProtocol.argtypes = [ctypes.c_char_p, ctypes.c_int]
        self.vci._writeAndRead.restype = ctypes.c_int
        self.vci._writeAndRead.argtypes = [
            ctypes.c_char_p, ctypes.c_int,
            ctypes.c_char_p, ctypes.c_int,
            ctypes.c_char_p, ctypes.c_int,
            ctypes.c_int
        ]
        self.vci._writeAndReadMultipleFrames.restype = ctypes.c_int
        self.vci._writeAndReadMultipleFrames.argtypes = [
            ctypes.c_char_p, ctypes.c_int,
            ctypes.c_char_p, ctypes.c_int,
            ctypes.c_int,
            ctypes.c_char_p, ctypes.c_int,
            ctypes.c_int
        ]
        self.vci._performInit.restype = ctypes.c_int
        self.vci._performInit.argtypes = [
            ctypes.c_char_p, ctypes.c_int,
            ctypes.c_char_p, ctypes.c_int
        ]
        self.vci._getAnalogicData.restype = ctypes.c_int
        self.vci._getAnalogicData.argtypes = [ctypes.c_int, ctypes.POINTER(ctypes.c_float)]

    def connect(self) -> Dict[str, Any]:
        if self.vci is None:
            return {"success": False, "error": "VCI DLL not loaded"}

        try:
            result = self._with_drive_root(lambda: self.vci._openSession())
            if result in (0, 1):
                self.connected = True
                api_version = self._with_drive_root(lambda: self.vci._getVersion())
                if api_version > 0:
                    major = api_version // 100
                    minor = api_version % 100
                    api_ver = f"{major}.{minor:02d}"
                else:
                    api_ver = f"Unknown ({api_version})"

                fw_buffer = ctypes.create_string_buffer(40)
                fw_len = self._with_drive_root(lambda: self.vci._getFirmwareVersion(fw_buffer, len(fw_buffer)))
                if fw_len > 0:
                    fw_ver = fw_buffer.raw[:fw_len].decode(errors="ignore")
                else:
                    fw_ver = "Unknown"

                self.log("Connected to Evolution XS VCI successfully")
                return {
                    "success": True,
                    "api_version": api_ver,
                    "firmware_version": fw_ver
                }
            else:
                return {"success": False, "error": self.statusToStr(result)}
        except Exception as e:
            self.log(f"VCI connection error: {e}")
            return {"success": False, "error": str(e)}

    def disconnect(self) -> Dict[str, Any]:
        if not self.connected or self.vci is None:
            return {"success": True}
        try:
            result = self._with_drive_root(lambda: self.vci._closeSession())
            self.connected = False
            self.currEcuDesc = None
            self.active_protocol = None
            if result >= 0:
                self.log("VCI disconnected")
                return {"success": True}
            else:
                return {"success": False, "error": self.statusToStr(result)}
        except Exception as e:
            self.log(f"VCI disconnect exception: {e}")
            return {"success": False, "error": str(e)}

    def info(self) -> Dict[str, Any]:
        return {
            "connected": self.connected,
            "configured": self.currEcuDesc is not None,
            "protocol": self.active_protocol,
            "api_version": "Unknown",
            "firmware_version": "Unknown",
            "dll_path": self.dll_path
        }

    def _changeComLine(self, num_line: int) -> bool:
        try:
            result = self.vci._changeComLine(num_line)
            self.log(f"ChangeComLine({num_line}): {self.statusToStr(result)}")
            return result >= 0
        except Exception as e:
            self.log(f"ChangeComLine error: {e}")
            return False

    def _bindProtocol(self, protocol: int) -> bool:
        try:
            desc, length = self.protocolToProtocolDescriptor(protocol)
            if desc is None:
                return False
            result = self.vci._bindProtocol(desc, length)
            self.log(f"BindProtocol: {self.statusToStr(result)}")
            return result >= 0
        except Exception as e:
            self.log(f"BindProtocol error: {e}")
            return False

    def protocolToProtocolDescriptor(self, protocol: int) -> Tuple[Optional[bytes], int]:
        if protocol == self.DIAG_ON_CAN:
            return self.bytesEncode(self.pd_DIAG_ON_CAN)
        elif protocol == self.KWP_ON_CAN_FIAT:
            return self.bytesEncode(self.pd_KWP_ON_CAN_FIAT)
        elif protocol == self.KWP2000_PSA:
            return self.bytesEncode(self.pd_KWP2000PSA)
        elif protocol == self.UDS_PSA:
            return self.bytesEncode(self.pd_UDS_PSA)
        else:
            self.log(f"Protocol {protocol} not implemented")
            return None, 0

    def ecuToEcuDescriptor(self, tx_h: Optional[str], rx_h: Optional[str],
                           protocol: int, kwp_id: Optional[str] = None,
                           dialog_type: str = "0") -> Optional[Tuple[bytes, int]]:
        try:
            if protocol == self.DIAG_ON_CAN:
                if not (tx_h and rx_h):
                    self.log("Invalid ECU headers for DIAG_ON_CAN")
                    return None
                if len(tx_h) == 3:
                    tx_h = "0" + tx_h
                if len(rx_h) == 3:
                    rx_h = "0" + rx_h
                return self.bytesEncode(" ".join(re.findall('.{1,2}', rx_h + tx_h)))

            elif protocol == self.KWP_ON_CAN_FIAT:
                if not (tx_h and rx_h and kwp_id):
                    self.log("Invalid parameters for KWP_ON_CAN_FIAT")
                    return None
                if len(tx_h) == 3:
                    tx_h = "0" + tx_h
                if len(rx_h) == 3:
                    rx_h = "0" + rx_h
                if len(str(kwp_id)) == 1:
                    kwp_id = "0" + str(kwp_id)
                descriptor = rx_h + tx_h + str(kwp_id) + "00"
                self.log(f"FIAT ECU descriptor: {descriptor}")
                return self.bytesEncode(" ".join(re.findall('.{1,2}', descriptor)))

            elif protocol in (self.PSA2, self.KWP2000_PSA):
                if not kwp_id:
                    self.log("KWP ID required for PSA2/KWP2000_PSA")
                    return None
                return self.bytesEncode(" ".join(re.findall('.{1,2}', str(kwp_id))))

            else:
                self.log(f"Unsupported protocol for ECU descriptor: {protocol}")
                return None
        except Exception as e:
            self.log(f"Error creating ECU descriptor: {e}")
            return None

    def configure(self, tx_h: str = "752", rx_h: str = "652", bus: str = "DIAG",
                  protocol: str = "DIAGONCAN", target: Optional[str] = None,
                  dialog_type: str = "0") -> Dict[str, Any]:
        if not self.connected:
            conn = self.connect()
            if not conn["success"]:
                return conn

        try:
            proto_map = {
                "DIAGONCAN": self.DIAG_ON_CAN,
                "KWPONCAN_FIAT": self.KWP_ON_CAN_FIAT,
                "PSA2000": self.KWP2000_PSA,
                "UDS_PSA": self.UDS_PSA
            }
            proto_val = proto_map.get(protocol)
            if proto_val is None:
                return {"success": False, "error": f"Unsupported protocol: {protocol}"}

            if bus == "0":
                bus, protocol = "IS", "DIAGONCAN"
            elif bus == "1":
                bus, protocol = "DIAG", "DIAGONCAN"
            elif bus == "2":
                bus, protocol = "DIAG", "KWPONCAN_FIAT"
            elif bus == "3":
                bus, protocol = "IS", "KWPONCAN_FIAT"
            elif bus == "4":
                bus, protocol = "IS", "PSA2000"

            self.log(f"Configuring VCI: {tx_h}:{rx_h} {bus}, {protocol}, target={target}, dialog={dialog_type}")

            if protocol == "DIAGONCAN":
                if bus == "DIAG":
                    self.log("Using CAN DIAG connection (pins 3/8)")
                    self.currEcuDesc = self.ecuToEcuDescriptor(tx_h, rx_h, self.DIAG_ON_CAN)
                    if not (self._changeComLine(self.LINE_CAN_DIAG) and self._bindProtocol(self.DIAG_ON_CAN)):
                        return {"success": False, "error": "Failed to set DIAG line/protocol"}
                elif bus == "IS":
                    self.log("Using CAN I/S connection (pins 6/14)")
                    self.currEcuDesc = self.ecuToEcuDescriptor(tx_h, rx_h, self.DIAG_ON_CAN)
                    if not (self._changeComLine(self.LINE_CAN_IS) and self._bindProtocol(self.DIAG_ON_CAN)):
                        return {"success": False, "error": "Failed to set IS line/protocol"}
                else:
                    return {"success": False, "error": f"Unknown bus for DIAGONCAN: {bus}"}

            elif protocol == "KWPONCAN_FIAT":
                if bus == "DIAG":
                    self.log("Using FIAT BCAN connection on LS6/14")
                    self.currEcuDesc = self.ecuToEcuDescriptor(tx_h, rx_h, self.KWP_ON_CAN_FIAT, target, dialog_type)
                    if not (self._changeComLine(self.LINE_CAN_FIAT_LS6) and self._bindProtocol(self.KWP_ON_CAN_FIAT)):
                        return {"success": False, "error": "Failed to set FIAT LS6 line/protocol"}
                elif bus == "IS":
                    self.log("Using FIAT BCAN connection on LS3/8")
                    self.currEcuDesc = self.ecuToEcuDescriptor(tx_h, rx_h, self.KWP_ON_CAN_FIAT, target, dialog_type)
                    if not (self._changeComLine(self.LINE_CAN_FIAT_LS3) and self._bindProtocol(self.KWP_ON_CAN_FIAT)):
                        return {"success": False, "error": "Failed to set FIAT LS3 line/protocol"}
                else:
                    return {"success": False, "error": f"Unknown bus for KWPONCAN_FIAT: {bus}"}

            elif protocol == "PSA2000":
                self.log("Using PSA2000 K-Line protocol")
                if target is None:
                    target = "0D"
                try:
                    target_int = int(target, 16) if isinstance(target, str) else int(target)
                    dialog_int = int(dialog_type)
                except ValueError:
                    return {"success": False, "error": f"Invalid target code or dialog_type: {target} / {dialog_type}"}
                self.currEcuDesc = self.ecuToEcuDescriptor(protocol=self.KWP2000_PSA,
                                                            kwp_id=hex(target_int)[2:].upper().zfill(2))
                if not (self._changeComLine(dialog_int) and self._bindProtocol(self.KWP2000_PSA)):
                    return {"success": False, "error": "Failed to set PSA2000 line/protocol"}
                if not self.perform_init()["success"]:
                    return {"success": False, "error": "PSA2000 initialization failed"}

            else:
                return {"success": False, "error": f"Unsupported protocol: {protocol}"}

            self.active_protocol = protocol
            self.log(f"VCI configured successfully for {protocol} on {bus}")
            return {"success": True}

        except Exception as e:
            self.log(f"VCI configure error: {e}")
            return {"success": False, "error": str(e)}

    def send_receive(self, data: str, timeout: int = 1500) -> Dict[str, Any]:
        if self.currEcuDesc is None:
            return {"response": "", "error": "VCI not configured"}

        try:
            in_buf, in_len = self.bytesEncode(data, None)
            ecu_desc, ecu_len = self.currEcuDesc
            out_buf = ctypes.create_string_buffer(self.MSG_BUFFER)

            result = self.vci._writeAndRead(ecu_desc, ecu_len, in_buf, in_len,
                                            out_buf, self.MSG_BUFFER, timeout)

            if result > 0:
                out = "".join(f"{b:02X}" for b in out_buf.raw[:result])
                return {"response": out, "error": ""}
            else:
                return {"response": "", "error": self.statusToStr(result)}

        except Exception as e:
            self.log(f"Send/Receive error: {e}")
            return {"response": "", "error": str(e)}

    def send_receive_multiple(self, data: str, responses: int = 1, timeout: int = 1500) -> Dict[str, Any]:
        if self.currEcuDesc is None:
            return {"response": "", "error": "VCI not configured"}

        try:
            in_buf, in_len = self.bytesEncode(data, None)
            ecu_desc, ecu_len = self.currEcuDesc
            out_buf = ctypes.create_string_buffer(self.MSG_BUFFER)

            result = self.vci._writeAndReadMultipleFrames(ecu_desc, ecu_len, in_buf, in_len,
                                                          responses, out_buf, self.MSG_BUFFER, timeout)

            if result > 0:
                out = "".join(f"{b:02X}" for b in out_buf.raw[:result])
                return {"response": out, "error": ""}
            else:
                return {"response": "", "error": self.statusToStr(result)}

        except Exception as e:
            self.log(f"Send/Receive Multiple error: {e}")
            return {"response": "", "error": str(e)}

    def perform_init(self) -> Dict[str, Any]:
        if self.currEcuDesc is None:
            return {"success": False, "error": "No ECU descriptor available"}

        try:
            ecu_desc, ecu_len = self.currEcuDesc
            out_buf = ctypes.create_string_buffer(self.MSG_BUFFER)

            result = self.vci._performInit(ecu_desc, ecu_len, out_buf, self.MSG_BUFFER)

            if result > 0:
                out = "".join(f"{b:02X}" for b in out_buf.raw[:result])
                self.log(f"ECU Init Response: {out}")
                return {"success": True, "response": out, "error": ""}
            elif result == 0:
                self.log("ECU initialization completed (no response)")
                return {"success": True, "response": "", "error": ""}
            else:
                return {"success": False, "error": self.statusToStr(result)}

        except Exception as e:
            self.log(f"ECU initialization error: {e}")
            return {"success": False, "error": str(e)}

    def get_analog_data(self, channel: int) -> Dict[str, Any]:
        try:
            value = ctypes.c_float()
            result = self.vci._getAnalogicData(channel, ctypes.byref(value))

            if result >= 0:
                self.log(f"Analog channel {channel}: {value.value:.2f}V")
                return {"voltage": value.value, "error": ""}
            else:
                return {"voltage": None, "error": self.statusToStr(result)}

        except Exception as e:
            self.log(f"Analog data error: {e}")
            return {"voltage": None, "error": str(e)}

    def handle_command(self, cmd_data: Dict[str, Any]) -> bool:
        command = cmd_data.get("command")
        params = cmd_data.get("params", {})

        if command == "connect":
            resp = self.connect()
            self.send_response("connect_response", resp)

        elif command == "disconnect":
            resp = self.disconnect()
            self.send_response("disconnect_response", resp)

        elif command == "info":
            resp = self.info()
            self.send_response("info_response", resp)

        elif command == "configure":
            resp = self.configure(**params)
            self.send_response("configure_response", resp)

        elif command == "send_receive":
            resp = self.send_receive(params.get("data", ""), params.get("timeout", 1500))
            self.send_response("send_receive_response", resp)

        elif command == "send_receive_multiple":
            resp = self.send_receive_multiple(
                params.get("data", ""),
                params.get("responses", 1),
                params.get("timeout", 1500)
            )
            self.send_response("send_receive_multiple_response", resp)

        elif command == "perform_init":
            resp = self.perform_init()
            self.send_response("perform_init_response", resp)

        elif command == "get_analog_data":
            resp = self.get_analog_data(params.get("channel", 0))
            self.send_response("get_analog_data_response", resp)

        elif command == "quit":
            self.disconnect()
            self.send_response("quit_response", {"success": True})
            return False

        else:
            self.log(f"Unknown command: {command}")

        return True

    def run(self):
        self.log("VCI Bridge started")
        try:
            while True:
                line = sys.stdin.readline()
                if not line:
                    break
                try:
                    cmd_data = json.loads(line.strip())
                    if not self.handle_command(cmd_data):
                        break
                except json.JSONDecodeError as e:
                    self.log(f"JSON decode error: {e}")
                except Exception as e:
                    self.log(f"Command handling error: {e}")
        except KeyboardInterrupt:
            self.log("Bridge interrupted")
        except Exception as e:
            self.log(f"Bridge error: {e}")
        finally:
            self.disconnect()
            self.log("VCI Bridge stopped")


def main():
    parser = argparse.ArgumentParser(description="VCI Bridge for ACTIA Evolution XS")
    parser.add_argument("--dll", default=r"C:\AWRoot\drv\VCIAccess.dll",
                        help="Path to VCIAccess.dll")
    parser.add_argument("--awroot", default=r"C:\AWRoot",
                        help="AWRoot path (drive root used for CWD switching)")
    parser.add_argument("--mock", action="store_true",
                        help="Run with in-memory mock backend")
    args = parser.parse_args()

    bridge = VCIBridge(args.dll, args.awroot, args.mock)
    if not bridge.load_dll():
        sys.exit(1)
    bridge.run()


if __name__ == "__main__":
    main()