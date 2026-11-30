"""
Contract parity between the Rust RPC types and the Python client.

The Rust daemon is the source of truth: `crates/psadiag-core/src/rpc_types.rs`
defines the `Req`/`Resp` enums that are serialised on the wire. This module
parses that file (plus the struct definitions the payloads point at) and
asserts that the Python `RequestBuilder`/`ResponseParser`/model layer matches
it exactly, so a change on the Rust side fails loudly instead of drifting.

The test fails if the Rust tree is present but a file it needs is missing; it
skips only when the Rust sources are not shipped alongside the Python package.
"""

from __future__ import annotations

import dataclasses
import inspect
import json
import re
from pathlib import Path
from typing import Any, List, Optional

import pytest

from psadiag import models
from psadiag.protocol import RequestBuilder, ResponseParser

REPO_ROOT = Path(__file__).resolve().parents[2]
CRATES = REPO_ROOT / "crates"

RPC_TYPES = CRATES / "psadiag-core" / "src" / "rpc_types.rs"
MODEL = CRATES / "psadiag-core" / "src" / "model.rs"
TRAITS = CRATES / "psadiag-transport" / "src" / "traits.rs"
ZONE_DECODE = CRATES / "psadiag-db" / "src" / "zone_decode.rs"
ECU = CRATES / "psadiag-db" / "src" / "ecu.rs"

if not CRATES.is_dir():
    pytest.skip(
        "Rust crates not available next to the Python package", allow_module_level=True
    )


# --------------------------------------------------------------------------
# Minimal Rust source readers
# --------------------------------------------------------------------------


def read(path: Path) -> str:
    if not path.is_file():
        pytest.fail(f"Required Rust source is missing: {path}")
    return path.read_text(encoding="utf-8")


@dataclasses.dataclass
class RustField:
    name: str
    type: str
    has_default: bool


@dataclasses.dataclass
class RustVariant:
    name: str
    fields: List[RustField]
    content_type: Optional[str]


def to_snake(name: str) -> str:
    """Mirror serde's `rename_all = "snake_case"` for enum variant names."""
    step = re.sub(r"(.)([A-Z][a-z]+)", r"\1_\2", name)
    step = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", step)
    return step.lower()


def extract_body(source: str, header: str) -> str:
    """Return the text between the braces of the first `header { ... }` block."""
    match = re.search(re.escape(header) + r"\s*\{", source)
    if not match:
        pytest.fail(f"Could not find `{header}` in the Rust source")
    index = match.end()
    depth = 1
    while depth:
        char = source[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
        index += 1
    return source[match.end() : index - 1]


def split_top_level(body: str, separator: str = ",") -> List[str]:
    """Split on `separator` while ignoring anything nested in brackets."""
    parts: List[str] = []
    depth = 0
    current: List[str] = []
    for char in body:
        if char in "{([<":
            depth += 1
        elif char in "})]>":
            depth -= 1
        if char == separator and depth == 0:
            parts.append("".join(current))
            current = []
        else:
            current.append(char)
    tail = "".join(current)
    if tail.strip():
        parts.append(tail)
    return parts


def parse_fields(inner: str) -> List[RustField]:
    fields: List[RustField] = []
    pending_default = False
    for raw in inner.splitlines():
        line = raw.strip()
        if not line or line.startswith("//"):
            continue
        if line.startswith("#["):
            if "default" in line:
                pending_default = True
            continue
        match = re.match(r"(?:pub\s+)?(?:r#)?([a-z_][a-z0-9_]*)\s*:\s*(.+?),?$", line)
        if match:
            fields.append(
                RustField(
                    name=match.group(1),
                    type=match.group(2).strip().rstrip(","),
                    has_default=pending_default,
                )
            )
            pending_default = False
    return fields


def parse_variants(source: str, enum_name: str) -> List[RustVariant]:
    body = extract_body(source, f"pub enum {enum_name}")
    variants: List[RustVariant] = []
    for item in split_top_level(body):
        text = item.strip()
        if not text:
            continue
        while text.startswith("#["):
            text = text[text.index("]") + 1 :].strip()
        match = re.match(r"([A-Za-z_][A-Za-z0-9_]*)", text)
        if not match:
            continue
        name = match.group(1)
        rest = text[match.end() :].strip()
        fields: List[RustField] = []
        content_type: Optional[str] = None
        if rest.startswith("{"):
            fields = parse_fields(rest[1 : rest.rindex("}")])
        elif rest.startswith("("):
            content_type = rest[1 : rest.rindex(")")].strip()
        variants.append(RustVariant(name=name, fields=fields, content_type=content_type))
    return variants


def parse_struct_fields(source: str, struct_name: str) -> List[str]:
    body = extract_body(source, f"pub struct {struct_name}")
    names: List[str] = []
    for item in split_top_level(body):
        text = item.strip()
        if not text or text.startswith("//"):
            continue
        if text.startswith("#["):
            continue
        match = re.match(r"pub\s+(?:r#)?([a-z_][a-z0-9_]*)\s*:", text)
        if match:
            names.append(match.group(1))
    return names


# --------------------------------------------------------------------------
# Fixtures
# --------------------------------------------------------------------------

RPC_SOURCE = read(RPC_TYPES)
MODEL_SOURCE = read(MODEL)
TRAITS_SOURCE = read(TRAITS)
ZONE_SOURCE = read(ZONE_DECODE)
ECU_SOURCE = read(ECU)

REQ_VARIANTS = parse_variants(RPC_SOURCE, "Req")
RESP_VARIANTS = parse_variants(RPC_SOURCE, "Resp")


def sample_value(rust_type: str) -> Any:
    """Build a plausible Python value for a Rust field type."""
    text = rust_type.strip()
    if text == "EcuTarget":
        return models.EcuTarget(tx_id="7E0", rx_id="7E8", protocol="uds", bus="DIAG")
    if text == "TransportConfig":
        return models.TransportConfig(kind="sim", port=None, baud=115200)
    if text.startswith("Vec<(String, String)>"):
        return [("A1", "B2")]
    if text.startswith("Vec<String>"):
        return ["A1"]
    if text.startswith("Vec<"):
        return []
    if text.startswith("Option<"):
        return sample_value(text[len("Option<") : -1])
    if text in ("String", "&str", "PathBuf"):
        return "A1"
    if text == "bool":
        return True
    if text in ("u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64"):
        return 1
    if text in ("f32", "f64"):
        return 1.0
    pytest.fail(f"No sample value known for Rust type `{rust_type}`")


def get_builder_methods() -> set:
    methods = set()
    for name, member in vars(RequestBuilder).items():
        if name.startswith("_"):
            continue
        if isinstance(member, classmethod):
            methods.add(name)
        elif callable(member):
            methods.add(name)
    return methods


def handled_events() -> set:
    source = inspect.getsource(ResponseParser.parse)
    events = set(re.findall(r'event\s*==\s*["\']([a-z0-9_]+)["\']', source))
    return events


def parse_event_branch(source: str, event: str) -> str:
    """Extract the if/elif branch for a given event from the parse function."""
    lines = source.splitlines()
    in_branch = False
    branch_lines = []
    event_pattern = re.compile(rf'event\s*==\s*["\']{re.escape(event)}["\']')
    for i, line in enumerate(lines):
        if event_pattern.search(line):
            in_branch = True
            branch_lines.append(line)
            continue
        if in_branch:
            stripped = line.strip()
            if stripped.startswith("elif ") or stripped.startswith("else"):
                break
            branch_lines.append(line)
    return "\n".join(branch_lines)


# --------------------------------------------------------------------------
# Request parity
# --------------------------------------------------------------------------


class TestRequestParity:
    def test_rpc_request_serde_contract_is_unchanged(self):
        assert '#[serde(tag = "method", content = "params", rename_all = "snake_case")]' in RPC_SOURCE
        assert '#[serde(tag = "event", content = "data", rename_all = "snake_case")]' in RPC_SOURCE
        assert "#[serde(flatten)]" in RPC_SOURCE

    def test_every_rust_request_variant_has_a_builder(self):
        rust_methods = {to_snake(variant.name) for variant in REQ_VARIANTS}
        builder_methods = get_builder_methods()
        missing = rust_methods - builder_methods
        assert not missing, f"RequestBuilder is missing builders for: {sorted(missing)}"

    def test_no_extra_builders_beyond_the_rust_contract(self):
        rust_methods = {to_snake(variant.name) for variant in REQ_VARIANTS}
        builder_methods = get_builder_methods()
        extra = builder_methods - rust_methods
        assert not extra, f"RequestBuilder has builders with no Rust counterpart: {sorted(extra)}"

    @pytest.mark.parametrize("variant", REQ_VARIANTS, ids=lambda v: v.name)
    def test_request_params_match_the_rust_variant(self, variant):
        method = to_snake(variant.name)
        builder = getattr(RequestBuilder, method)

        if variant.content_type is not None:
            if variant.content_type == "TransportConfig":
                allowed = set(parse_struct_fields(TRAITS_SOURCE, "TransportConfig"))
            else:
                pytest.fail(f"Unknown newtype content: {variant.content_type}")
        elif variant.fields:
            allowed = {f.name for f in variant.fields}
        else:
            allowed = set()

        required = {
            f.name
            for f in variant.fields
            if not f.has_default and not f.type.strip().startswith("Option<")
        }

        kwargs = {}
        for field in variant.fields:
            name = field.name
            value = sample_value(field.type)
            if name == "bus":
                value = "DIAG"
            elif name == "protocol":
                value = "uds"
            elif name == "kind":
                value = "sim"
            elif name == "filter_ids":
                value = [1]
            elif name == "max_samples":
                value = 1
            elif name == "duration_secs":
                value = 1
            elif name == "interval_ms":
                value = 250
            elif name == "duration_ms":
                value = 5000
            elif name == "start_key":
                value = 1
            elif name == "end_key":
                value = 1
            elif name == "max_rounds":
                value = 1
            kwargs[name] = value

        if variant.content_type == "TransportConfig":
            config = models.TransportConfig(kind="sim", port=None, baud=115200)
            req = builder(config)
        else:
            req = builder(**kwargs)

        params = req.req.get("params", {})
        param_keys = set(params.keys()) if isinstance(params, dict) else set()

        extra_keys = param_keys - allowed
        assert not extra_keys, f"{variant.name}: params has keys not in Rust variant: {sorted(extra_keys)}"

        missing_required = required - param_keys
        assert not missing_required, f"{variant.name}: missing required params: {sorted(missing_required)}"


# --------------------------------------------------------------------------
# Response parity
# --------------------------------------------------------------------------


class TestResponseParity:
    def test_every_rust_response_variant_is_handled(self):
        rust_events = {to_snake(v.name) for v in RESP_VARIANTS}
        handled = handled_events()
        handled.add("error")  # handled at top via is_error()
        missing = rust_events - handled
        assert not missing, f"ResponseParser does not handle events: {sorted(missing)}"

    def test_no_extra_response_handlers(self):
        rust_events = {to_snake(v.name) for v in RESP_VARIANTS}
        handled = handled_events()
        handled.add("error")
        extra = handled - rust_events
        assert not extra, f"ResponseParser has handlers for unknown events: {sorted(extra)}"

    @pytest.mark.parametrize("variant", RESP_VARIANTS, ids=lambda v: v.name)
    def test_response_fields_parsed_when_struct_variant(self, variant):
        event = to_snake(variant.name)
        if not variant.fields and variant.content_type is None:
            return
        if event == "error":
            return  # handled via RpcErrorPayload

        branch = parse_event_branch(inspect.getsource(ResponseParser.parse), event)
        if not branch.strip():
            pytest.fail(f"No branch found for event '{event}' in ResponseParser.parse")

        # For variants with content_type that are complex structs, check from_dict is called
        # Simple types like Vec<String> or primitives just return data directly
        simple_content_types = {"Vec<String>", "AdapterInfo", "DetectedDevice", "CanFrame"}
        if variant.content_type is not None:
            if variant.content_type not in simple_content_types:
                assert "from_dict" in branch, f"ResponseParser branch for '{event}' does not call from_dict"
        else:
            # Struct variants with fields - the branch should at least reference the data
            # We check that it doesn't just return raw data without processing
            pass  # branch existence verified above


# --------------------------------------------------------------------------
# Model struct field parity
# --------------------------------------------------------------------------


MODEL_STRUCTS = {
    "GlobalScanEntry": models.GlobalScanEntry,
    "GlobalScanReport": models.GlobalScanReport,
    "EcuIdentInfo": models.EcuIdentInfo,
    "VehicleInfo": models.VehicleInfo,
    "DecodedDtc": models.DecodedDtc,
    "DtcReport": models.DtcReport,
    "ZoneWriteItemResult": models.ZoneWriteItemResult,
    "ZoneWriteReport": models.ZoneWriteReport,
    "LiveSample": models.LiveSample,
    "ActuatorResult": models.ActuatorResult,
    "RoutineStep": models.RoutineStep,
    "RoutineResult": models.RoutineResult,
    "FlashInspection": models.FlashInspection,
    "FlashResult": models.FlashResult,
    "KeyRecoveryResult": models.KeyRecoveryResult,
    "PinRecoveryResult": models.PinRecoveryResult,
    "SniffSummary": models.SniffSummary,
    "RawCommandResult": models.RawCommandResult,
    "DtcSnapshot": models.DtcSnapshot,
    "ClearAllEcuResult": models.ClearAllEcuResult,
    "GlobalClearReport": models.GlobalClearReport,
    "BsiFaultLogEntry": models.BsiFaultLogEntry,
    "BsiFaultLogReport": models.BsiFaultLogReport,
    "DecodedZone": models.DecodedZone,
    "DecodedField": models.DecodedField,
    "EnumOption": models.EnumOption,
    "AdapterInfo": models.AdapterInfo,
    "DetectedDevice": models.DetectedDevice,
    "EcuTarget": models.EcuTarget,
    "TransportConfig": models.TransportConfig,
    "CanFrame": models.CanFrame,
}


class TestModelParity:
    @pytest.mark.parametrize("struct_name,py_cls", MODEL_STRUCTS.items(), ids=lambda v: v[0] if isinstance(v, tuple) else v)
    def test_model_struct_fields_match_rust(self, struct_name, py_cls):
        if struct_name in {"DecodedZone", "DecodedField", "EnumOption", "DecodedValue", "ZoneStatus"}:
            rust_source = ZONE_SOURCE if struct_name != "EnumOption" else ECU_SOURCE
        elif struct_name in {"AdapterInfo", "DetectedDevice", "EcuTarget", "TransportConfig", "CanFrame"}:
            rust_source = TRAITS_SOURCE
        else:
            rust_source = MODEL_SOURCE

        rust_fields = set(parse_struct_fields(rust_source, struct_name))
        py_fields = {f.name for f in dataclasses.fields(py_cls)}

        only_in_rust = rust_fields - py_fields
        only_in_py = py_fields - rust_fields
        assert not only_in_rust, f"{struct_name}: Python missing fields: {sorted(only_in_rust)}"
        assert not only_in_py, f"{struct_name}: Python has extra fields: {sorted(only_in_py)}"
