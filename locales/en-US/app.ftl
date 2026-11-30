# Application metadata
app-name = psadiag
app-description = PSA/Lexia3/Diagbox native Rust diagnostic tool
app-version = { $version }

# CLI/UI Navigation
nav-file = File
nav-diagnostics = Diagnostics
nav-settings = Settings
nav-about = About
nav-help = Help

# Transport names
transport-sim = Simulator
transport-vci = VCI (Lexia3/PP2000/Diagbox)
transport-serial = Arduino Serial
transport-elm327 = ELM327 Bluetooth
transport-slcan = SLCAN
transport-ws = WebSocket

# Status labels
status-connected = Connected
status-disconnected = Disconnected
status-scanning = Scanning…
status-idle = Idle
status-cancelled = Cancelled

# Safety prompts
safety-confirm-title = Confirm Action
safety-confirm-message = Are you sure you want to { $action }?
safety-confirm-yes = Yes
safety-confirm-no = No
safety-dry-run-notice = Dry run mode: no changes will be written
safety-flash-warning = ⚠️ FLASHING ECU — This can brick your ECU. Type "I KNOW WHAT I AM DOING" to confirm.
safety-write-warning = ⚠️ WRITE OPERATION — This will modify vehicle data. Confirm with --yes.
safety-confirm-required = Safety confirmation required. Use --yes or --i-know-what-i-am-doing.
flash-confirm-required = Flash confirmation required — Type "I KNOW WHAT I AM DOING" to confirm.

# Common actions
action-connect = Connect
action-disconnect = Disconnect
action-scan = Scan
action-read = Read
action-write = Write
action-clear = Clear
action-backup = Backup
action-restore = Restore
action-flash = Flash
action-reset = Reset
action-cancel = Cancel
action-close = Close
action-save = Save
action-load = Load

# Generic labels
label-ecu = ECU
label-vin = VIN
label-opr = OPR
label-dam = DAM
label-dtc = DTC
label-zone = Zone
label-parameter = Parameter
label-actuator = Actuator
label-routine = Routine
label-service = Service
label-flash = Flash
label-key = Key
label-pin = PIN
label-can = CAN
label-sniffer = Sniffer
label-raw = Raw Console

# System Doctor
doctor-title = System Doctor
doctor-version = Version: { $version }
doctor-awroot = AWRoot: { $path }
doctor-devices-found = Found { $count } device(s)
doctor-simulator = Built-in PSA simulator available
doctor-bridge-check = VCI Bridge Check
doctor-no-adapter = No hardware adapter found. Connect a VCI device or use the simulator.
doctor-complete = Doctor check complete