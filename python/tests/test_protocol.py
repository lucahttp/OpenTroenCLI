import json
import pytest
from psadiag.protocol import RequestBuilder, ResponseParser, RpcRequest, RpcResponse
from psadiag.models import EcuTarget, DtcReport, GlobalScanReport, LiveSample, DecodedZone
from psadiag.errors import RpcErrorPayload, SafetyConfirmationRequired, UsageError, TransportError, EcuError, InternalError


class TestRequestBuilder:
    def test_ping(self):
        req = RequestBuilder.ping(id="1")
        data = json.loads(req.to_json())
        assert data["id"] == "1"
        assert data["method"] == "ping"
        assert "params" not in data

    def test_discover_devices(self):
        req = RequestBuilder.discover_devices(awroot="/path", id="2")
        data = json.loads(req.to_json())
        assert data["id"] == "2"
        assert data["method"] == "discover_devices"
        assert data["params"]["awroot"] == "/path"

    def test_connect(self):
        from psadiag.models import TransportConfig
        config = TransportConfig(kind="sim", port=None, baud=115200)
        req = RequestBuilder.connect(config, id="3")
        data = json.loads(req.to_json())
        assert data["id"] == "3"
        assert data["method"] == "connect"
        assert data["params"]["kind"] == "sim"

    def test_read_dtcs(self):
        target = EcuTarget(tx_id="7E0", rx_id="7E8", protocol="uds", bus="DIAG")
        req = RequestBuilder.read_dtcs(target, dtc_family="engine", id="4")
        data = json.loads(req.to_json())
        assert data["id"] == "4"
        assert data["method"] == "read_dtcs"
        assert data["params"]["target"]["tx_id"] == "7E0"
        assert data["params"]["dtc_family"] == "engine"

    def test_clear_dtcs_requires_confirmed(self):
        target = EcuTarget(tx_id="7E0", rx_id="7E8", protocol="uds", bus="DIAG")
        req = RequestBuilder.clear_dtcs(target, confirmed=True, id="5")
        data = json.loads(req.to_json())
        assert data["params"]["confirmed"] is True

        req2 = RequestBuilder.clear_dtcs(target, confirmed=False, id="6")
        data2 = json.loads(req2.to_json())
        assert data2["params"]["confirmed"] is False

    def test_write_zones(self):
        req = RequestBuilder.write_zones(
            ecu_profile="EDC17C10",
            items=[("Z123", "ABCDEF")],
            key="1234",
            write_traceability=True,
            dry_run=False,
            confirmed=True,
            bus="DIAG",
            id="7",
        )
        data = json.loads(req.to_json())
        assert data["method"] == "write_zones"
        assert data["params"]["ecu_profile"] == "EDC17C10"
        assert data["params"]["items"] == [["Z123", "ABCDEF"]]
        assert data["params"]["confirmed"] is True

    def test_flash_ecu_requires_both_flags(self):
        target = EcuTarget(tx_id="7E0", rx_id="7E8", protocol="uds", bus="DIAG")
        req = RequestBuilder.flash_ecu(target, "/path/to/file.bin", dry_run=False, confirmed=True, id="8")
        data = json.loads(req.to_json())
        assert data["method"] == "flash_ecu"
        assert data["params"]["confirmed"] is True
        assert data["params"]["dry_run"] is False


class TestResponseParser:
    def test_parse_dtcs_response(self):
        resp_json = {
            "id": "1",
            "event": "dtcs",
            "data": {
                "tx_id": "7E0",
                "rx_id": "7E8",
                "protocol": "uds",
                "dtc_family": "engine",
                "raw_hex": "1234",
                "dtcs": [{
                    "code": "P0100",
                    "failure_type_byte": "00",
                    "failure_type": "Generic",
                    "description": "Mass Air Flow Circuit",
                    "status_byte": "27",
                    "status_flags": ["confirmed", "pending"],
                    "confirmed": True,
                    "pending": True,
                    "active": False,
                    "mil": True,
                }]
            }
        }
        resp = RpcResponse(**resp_json)
        result = ResponseParser.parse(resp)
        assert isinstance(result, DtcReport)
        assert result.tx_id == "7E0"
        assert len(result.dtcs) == 1
        assert result.dtcs[0].code == "P0100"

    def test_parse_scan_progress(self):
        resp_json = {
            "id": "2",
            "event": "scan_progress",
            "data": {
                "op_id": "2",
                "current": 5,
                "total": 20,
                "ecu": "Engine ECU",
            }
        }
        resp = RpcResponse(**resp_json)
        result = ResponseParser.parse(resp)
        assert result["current"] == 5
        assert result["total"] == 20
        assert result["ecu"] == "Engine ECU"

    def test_parse_scan_complete(self):
        resp_json = {
            "id": "3",
            "event": "scan_complete",
            "data": {
                "op_id": "3",
                "report": {
                    "scanned_count": 20,
                    "present_count": 15,
                    "total_faults": 3,
                    "battery_voltage": 12.5,
                    "ecus": [{
                        "id": "engine",
                        "name": "Engine ECU",
                        "family": "Engine",
                        "tx_id": "7E0",
                        "rx_id": "7E8",
                        "bus": "DIAG",
                        "protocol": "uds",
                        "present": True,
                        "fault_count": 2,
                    }]
                }
            }
        }
        resp = RpcResponse(**resp_json)
        result = ResponseParser.parse(resp)
        assert isinstance(result, GlobalScanReport)
        assert result.scanned_count == 20
        assert result.present_count == 15

    def test_parse_live_samples(self):
        resp_json = {
            "id": "4",
            "event": "live_samples",
            "data": {
                "op_id": "4",
                "samples": [{
                    "id": "RPM",
                    "name": "Engine Speed",
                    "category": "Engine",
                    "value": 800.0,
                    "unit": "rpm",
                    "raw_hex": "0320",
                    "timestamp_ms": 1234567890,
                }]
            }
        }
        resp = RpcResponse(**resp_json)
        result = ResponseParser.parse(resp)
        assert isinstance(result, list)
        assert len(result) == 1
        assert isinstance(result[0], LiveSample)
        assert result[0].id == "RPM"
        assert result[0].value == 800.0

    def test_parse_error_code_2_usage(self):
        resp_json = {
            "id": "5",
            "event": "error",
            "data": {"op_id": "5", "code": 2, "message": "Invalid argument"}
        }
        resp = RpcResponse(**resp_json)
        result = ResponseParser.parse(resp)
        assert isinstance(result, RpcErrorPayload)
        exc = result.to_exception()
        assert isinstance(exc, UsageError)
        assert exc.exit_code == 2

    def test_parse_error_code_3_transport(self):
        resp_json = {
            "id": "6",
            "event": "error",
            "data": {"op_id": "6", "code": 3, "message": "Connection timeout"}
        }
        resp = RpcResponse(**resp_json)
        result = ResponseParser.parse(resp)
        exc = result.to_exception()
        assert isinstance(exc, TransportError)
        assert exc.exit_code == 3

    def test_parse_error_code_4_ecu(self):
        resp_json = {
            "id": "7",
            "event": "error",
            "data": {"op_id": "7", "code": 4, "message": "NRC 0x22"}
        }
        resp = RpcResponse(**resp_json)
        result = ResponseParser.parse(resp)
        exc = result.to_exception()
        assert isinstance(exc, EcuError)
        assert exc.exit_code == 4

    def test_parse_error_code_5_safety(self):
        resp_json = {
            "id": "8",
            "event": "error",
            "data": {"op_id": "8", "code": 5, "message": "Confirmation required"}
        }
        resp = RpcResponse(**resp_json)
        result = ResponseParser.parse(resp)
        exc = result.to_exception()
        assert isinstance(exc, SafetyConfirmationRequired)
        assert exc.exit_code == 5

    def test_parse_error_code_1_internal(self):
        resp_json = {
            "id": "9",
            "event": "error",
            "data": {"op_id": "9", "code": 1, "message": "Internal error"}
        }
        resp = RpcResponse(**resp_json)
        result = ResponseParser.parse(resp)
        exc = result.to_exception()
        assert isinstance(exc, InternalError)
        assert exc.exit_code == 1


class TestModels:
    def test_ecu_target_to_dict(self):
        target = EcuTarget(tx_id="7E0", rx_id="7E8", protocol="uds", bus="DIAG")
        d = target.to_dict()
        assert d["tx_id"] == "7E0"
        assert d["rx_id"] == "7E8"
        assert d["protocol"] == "uds"
        assert d["bus"] == "DIAG"

    def test_transport_config_to_dict(self):
        from psadiag.models import TransportConfig
        config = TransportConfig(kind="serial", port="COM3", baud=115200)
        d = config.to_dict()
        assert d["kind"] == "serial"
        assert d["port"] == "COM3"
        assert d["baud"] == 115200

    def test_dtc_report_from_dict(self):
        data = {
            "tx_id": "7E0",
            "rx_id": "7E8",
            "protocol": "uds",
            "dtc_family": "engine",
            "raw_hex": "1234",
            "dtcs": [{
                "code": "P0100",
                "failure_type_byte": "00",
                "failure_type": "Generic",
                "description": "Test",
                "status_byte": "27",
                "status_flags": [],
                "confirmed": True,
                "pending": False,
                "active": True,
                "mil": True,
            }]
        }
        report = DtcReport.from_dict(data)
        assert report.tx_id == "7E0"
        assert len(report.dtcs) == 1

    def test_global_scan_report_from_dict(self):
        data = {
            "scanned_count": 10,
            "present_count": 8,
            "total_faults": 2,
            "battery_voltage": 12.6,
            "ecus": [{
                "id": "engine",
                "name": "Engine",
                "family": "Engine",
                "tx_id": "7E0",
                "rx_id": "7E8",
                "bus": "DIAG",
                "protocol": "uds",
                "present": True,
                "fault_count": 1,
            }]
        }
        report = GlobalScanReport.from_dict(data)
        assert report.scanned_count == 10
        assert len(report.ecus) == 1


if __name__ == "__main__":
    pytest.main([__file__, "-v"])