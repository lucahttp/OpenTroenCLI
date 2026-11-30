# ISO 14229 / PSA Negative Response Codes (NRC)

# NRC 0x11
nrc-11 = Service Not Supported
nrc-11-desc = The requested service is not supported by the ECU.

# NRC 0x12
nrc-12 = Sub-Function Not Supported
nrc-12-desc = The requested sub-function is not supported by the ECU.

# NRC 0x13
nrc-13 = Incorrect Message Length or Invalid Format
nrc-13-desc = The message length is incorrect or the format is invalid.

# NRC 0x14
nrc-14 = Response Too Long
nrc-14-desc = The response exceeds the maximum allowed length.

# NRC 0x21
nrc-21 = Busy Repeat Request
nrc-21-desc = The ECU is busy. Repeat the request later.

# NRC 0x22
nrc-22 = Conditions Not Correct
nrc-22-desc = The conditions for the requested operation are not met (e.g., engine not running, wrong gear).

# NRC 0x24
nrc-24 = Request Sequence Error
nrc-24-desc = The request sequence is invalid (e.g., missing prerequisite steps).

# NRC 0x25
nrc-25 = No Response from Subnet Component
nrc-25-desc = A subnet component (gateway/ECU) did not respond.

# NRC 0x26
nrc-26 = Failure Prevents Execution of Requested Action
nrc-26-desc = An internal failure prevents the requested action.

# NRC 0x31
nrc-31 = Request Out of Range
nrc-31-desc = The request parameters are out of the valid range.

# NRC 0x33
nrc-33 = Security Access Denied
nrc-33-desc = Security access denied. Invalid key or insufficient privileges.

# NRC 0x35
nrc-35 = Invalid Key
nrc-35-desc = The security key provided is invalid.

# NRC 0x36
nrc-36 = Exceeded Number of Attempts
nrc-36-desc = Maximum number of security access attempts exceeded. Wait before retrying.

# NRC 0x37
nrc-37 = Required Time Delay Not Expired
nrc-37-desc = Required time delay after failed attempts has not expired.

# NRC 0x38
nrc-38 = Secure Data Transmission Required
nrc-38-desc = Secure data transmission is required for this operation.

# NRC 0x39
nrc-39 = Secure Data Transmission Not Allowed
nrc-39-desc = Secure data transmission is not allowed for this operation.

# NRC 0x3A
nrc-3a = Secure Data Transmission Failed
nrc-3a-desc = Secure data transmission failed.

# NRC 0x3B
nrc-3b = Secure Data Transmission Key Not Available
nrc-3b-desc = Secure data transmission key is not available.

# NRC 0x3C
nrc-3c = Secure Data Transmission Key Not Authorized
nrc-3c-desc = Secure data transmission key is not authorized for this operation.

# NRC 0x3D
nrc-3d = Secure Data Transmission Key Expired
nrc-3d-desc = Secure data transmission key has expired.

# NRC 0x3E
nrc-3e = Secure Data Transmission Counter Overflow
nrc-3e-desc = Secure data transmission counter has overflowed.

# NRC 0x3F
nrc-3f = Secure Data Transmission Authentication Failed
nrc-3f-desc = Secure data transmission authentication failed.

# NRC 0x41
nrc-41 = Request Not Supported in Current Session
nrc-41-desc = The requested service is not supported in the current diagnostic session.

# NRC 0x51
nrc-51 = Invalid Security Access Type
nrc-51-desc = The security access type (seed/key) is invalid.

# NRC 0x52
nrc-52 = Security Access Required
nrc-52-desc = Security access is required to perform this operation.

# NRC 0x53
nrc-53 = Security Access Not Allowed
nrc-53-desc = Security access is not allowed in current state.

# NRC 0x54
nrc-54 = Security Access Locked
nrc-54-desc = Security access is locked due to too many failed attempts.

# NRC 0x71
nrc-71 = Transfer Data Suspended
nrc-71-desc = Data transfer has been suspended.

# NRC 0x72
nrc-72 = General Programming Failure
nrc-72-desc = General programming failure during flash/write operation.

# NRC 0x73
nrc-73 = Wrong Block Sequence Counter
nrc-73-desc = Incorrect block sequence counter during data transfer.

# NRC 0x74
nrc-74 = Request Correctly Received - Response Pending
nrc-74-desc = Request received correctly, response is pending (long operation).

# NRC 0x75
nrc-75 = Request Correctly Received - Response Pending (Extended)
nrc-75-desc = Request received correctly, extended response pending.

# NRC 0x76
nrc-76 = Request Correctly Received - Response Pending (Long)
nrc-76-desc = Request received correctly, long response pending.

# NRC 0x77
nrc-77 = Sub-Function Not Supported in Active Session
nrc-77-desc = The requested sub-function is not supported in the active session.

# NRC 0x78
nrc-78 = Service Not Supported in Active Session
nrc-78-desc = The requested service is not supported in the active session.

# NRC 0x7E
nrc-7e = RPM Too High
nrc-7e-desc = Engine RPM is too high for the requested operation.

# NRC 0x7F
nrc-7f = RPM Too Low
nrc-7f-desc = Engine RPM is too low for the requested operation.

# NRC Generic
nrc-unknown = Unknown NRC: 0x{ $code:hex-upper }
nrc-unknown-desc = The ECU returned an undocumented negative response code.

# Transport Errors
error-transport-open = Failed to open transport: { $error }
error-transport-close = Failed to close transport: { $error }
error-transport-read = Transport read error: { $error }
error-transport-write = Transport write error: { $error }
error-transport-timeout = Transport timeout after { $timeout }ms
error-transport-disconnected = Transport disconnected unexpectedly
error-transport-not-connected = Not connected to any transport
error-transport-invalid-config = Invalid transport configuration: { $error }
error-transport-vci-not-found = VCI device not found. Install VCIAccess.dll (32-bit).
error-transport-vci-init = Failed to initialize VCI: { $error }
error-transport-serial-port = Serial port error: { $error }
error-transport-serial-baud = Invalid baud rate: { $baud }
error-transport-elm327-pair = Failed to pair ELM327: { $error }
error-transport-elm327-connect = Failed to connect ELM327: { $error }
error-transport-slcan-open = Failed to open SLCAN: { $error }
error-transport-ws-connect = Failed to connect WebSocket: { $error }

# Timeout Errors
error-timeout = Operation timed out after { $timeout }ms
error-timeout-read = Read timeout
error-timeout-write = Write timeout
error-timeout-ecu = ECU did not respond in time

# Security Errors
error-security-access-denied = Security access denied. Incorrect key or locked.
error-security-seed-failed = Failed to request seed from ECU
error-security-key-failed = Failed to send key to ECU
error-security-delay = Security access delay active: wait { $seconds }s

# Safety Errors
error-safety-confirmation-required = Safety confirmation required. Use --yes or --i-know-what-i-am-doing.
error-safety-dry-run = Dry run mode: operation not executed
error-safety-invalid-confirmation = Invalid confirmation. Expected: { $expected }

# Protocol Errors
error-protocol-unsupported = Unsupported protocol: { $protocol }
error-protocol-mismatch = Protocol mismatch: expected { $expected }, got { $actual }
error-protocol-invalid-frame = Invalid frame format
error-protocol-checksum = Checksum error in frame

# Database Errors
error-db-load = Failed to load database: { $error }
error-db-ecu-not-found = ECU not found in database: { $ecu }
error-db-invalid-config = Invalid ECU configuration: { $error }

# General Errors
error-internal = Internal error: { $error }
error-invalid-argument = Invalid argument: { $arg }
error-not-implemented = Not implemented: { $feature }
error-io = I/O error: { $error }
error-parse = Parse error: { $error }

# ECU/DTC/BSI Errors
ecu-ident-error = Failed to read ECU identification: { $error }
dtc-clear-all-error = Failed to clear DTCs across all ECUs: { $error }
dtc-freeze-frame-error = Failed to read DTC freeze frame: { $error }
bsi-log-error = Failed to read BSI fault log: { $error }