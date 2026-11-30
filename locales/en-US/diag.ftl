# Diagnostic workflow headings & labels

# Global Scan
global-scan-title = Global Scan
global-scan-description = Scan all ECUs on the vehicle
global-scan-start = Start Global Scan
global-scan-progress = Scanning { $current } of { $total } ECUs…
global-scan-complete = Global scan complete. Found { $count } ECU(s).
global-scan-error = Global scan failed: { $error }
scan-complete = Scan complete. Found { $count } ECU(s).
scan-error = Scan failed: { $error }

# Vehicle Info
vehicle-info-title = Vehicle Information
vehicle-info-vin = VIN
vehicle-info-opr = OPR
vehicle-info-dam = DAM
vehicle-info-ecu-family = ECU Family
vehicle-info-ecu-supplier = ECU Supplier
vehicle-info-protocol = Protocol

# Connection
connect-error = Connection failed: { $error }
connect-success = Connected to { $name } ({ $kind }) — Firmware: { $firmware }

# VIN
vin-title = VIN Operations
vin-read = Read VIN
vin-write = Write VIN
vin-current = Current VIN: { $vin }
vin-new-placeholder = Enter new VIN (17 chars)

# OPR/DAM
opr-dam-title = OPR / DAM
opr-read = Read OPR
opr-write = Write OPR
dam-read = Read DAM
dam-write = Write DAM

# Identification
identification-title = ECU Identification
identification-read = Read Identification
identification-ecu-name = ECU Name
identification-part-number = Part Number
identification-software-version = Software Version
identification-hardware-version = Hardware Version

# DTC Read/Clear/Snapshot
dtc-title = Diagnostic Trouble Codes
dtc-read = Read DTCs
dtc-clear = Clear DTCs
dtc-snapshot = DTC Snapshot
dtc-count = { $count } DTC(s) found
dtc-status-present = Present
dtc-status-history = History
dtc-status-permanent = Permanent
dtc-none = No DTCs stored
dtc-read-error = Failed to read DTCs: { $error }
dtc-clear-dry-run = [Dry run] Would clear DTCs from { $ecu }
dtc-clear-error = Failed to clear DTCs: { $error }
dtc-clear-failed = DTC clear operation failed
dtc-cleared-success = DTCs cleared successfully

# Telecoding / Zones
telecoding-title = Telecoding / Zones
telecoding-read = Read Zones
telecoding-write = Write Zones
telecoding-diff = Diff Zones
telecoding-backup = Backup Zones
telecoding-restore = Restore Zones
telecoding-zone-name = Zone
telecoding-zone-value = Value
telecoding-zone-hex = Hex
telecoding-zone-ascii = ASCII
telecoding-modified = Modified: { $count } zone(s)
zones-read-count = Read { $count } zone(s)
zones-read-error = Failed to read zones: { $error }
zones-write-error = Failed to write zones: { $error }
zones-write-summary = Zones write: { $total } total, { $succeeded } succeeded, { $failed } failed

# Live Parameters
live-title = Live Parameters
live-start = Start Live Data
live-stop = Stop Live Data
live-parameter-name = Parameter
live-parameter-value = Value
live-parameter-unit = Unit
live-parameter-min = Min
live-parameter-max = Max
live-polling-rate = Polling Rate (ms)
live-read-error = Failed to read live data: { $error }
live-start-error = Failed to start live watch: { $error }
live-watch-error = Live watch error: { $error }

# Actuator Tests
actuator-title = Actuator Tests
actuator-select = Select Actuator
actuator-start = Start Test
actuator-stop = Stop Test
actuator-test-name = Test
actuator-test-status = Status
actuator-test-result = Result
actuator-warning = ⚠️ Actuator test will activate vehicle components. Ensure safe conditions.
actuator-dry-run = [Dry run] Would run actuator test { $id }
actuator-complete = Actuator test complete. Activated: { $activated }
actuator-error = Actuator test failed: { $error }

# Service Routines
service-title = Service Routines
service-routine-name = Routine
service-routine-description = Description
service-routine-start = Start Routine
service-routine-stop = Stop Routine
service-routine-status = Status
routine-dry-run = [Dry run] Would run routine { $id }
routine-complete = Routine complete: { $outcome }
routine-error = Routine failed: { $error }

# ECU Flashing
flash-title = ECU Flashing
flash-read = Read Flash
flash-write = Write Flash
flash-verify = Verify Flash
flash-erase = Erase Flash
flash-file = Firmware File
flash-progress = Flashing… { $percent }%
flash-warning = ⚠️ ECU FLASHING — Irreversible operation. Power loss will brick the ECU.
flash-inspect-error = Failed to inspect flash file: { $error }
flash-write-dry-run = [Dry run] Would flash { $ecu } with { $file }
flash-write-error = Flash write failed: { $error }
flash-complete = Flash operation complete. Success: { $success } — { $message }

# Key Bruteforcer
key-title = Key Bruteforcer
key-start = Start Bruteforce
key-stop = Stop Bruteforce
key-progress = Trying key { $current } of { $total }…
key-found = Key found: { $key }
key-not-found = Key not found in range
key-recovery-complete = Key recovery complete. Found: { $found } key(s)
key-recovery-error = Key recovery failed: { $error }

# PIN Extractor
pin-title = PIN Extractor
pin-extract = Extract PIN
pin-challenge = Challenge: { $challenge }
pin-response = Response: { $response }
pin-result = PIN: { $pin }
pin-error = Failed to extract PIN: { $error }

# CAN Sniffer
can-title = CAN Sniffer
can-start = Start Sniffing
can-stop = Stop Sniffing
can-filter = Filter
can-id = CAN ID
can-data = Data
can-timestamp = Timestamp
can-direction = Dir

# ECU Reset
reset-title = ECU Reset
reset-hard = Hard Reset
reset-soft = Soft Reset
reset-progress = Resetting ECU…
reset-complete = ECU reset complete
reset-dry-run = [Dry run] Would reset ECU { $ecu } ({ $type })
reset-error = ECU reset failed: { $error }

# Raw Console
raw-title = Raw Console
raw-send = Send
raw-clear = Clear
raw-input-placeholder = Enter hex command (e.g., 22F190)
raw-response = Response
raw-timestamp = Time
raw-error = Raw command failed: { $error }