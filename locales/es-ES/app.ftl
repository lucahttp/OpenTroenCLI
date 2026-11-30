# Application metadata
app-name = psadiag
app-description = Herramienta de diagnóstico nativa Rust para PSA/Lexia3/Diagbox
app-version = { $version }

# CLI/UI Navigation
nav-file = Archivo
nav-diagnostics = Diagnósticos
nav-settings = Configuración
nav-about = Acerca de
nav-help = Ayuda

# Transport names
transport-sim = Simulador
transport-vci = VCI (Lexia3/PP2000/Diagbox)
transport-serial = Arduino Serial
transport-elm327 = ELM327 Bluetooth
transport-slcan = SLCAN
transport-ws = WebSocket

# Status labels
status-connected = Conectado
status-disconnected = Desconectado
status-scanning = Escaneando…
status-idle = Inactivo
status-cancelled = Cancelado

# Safety prompts
safety-confirm-title = Confirmar Acción
safety-confirm-message = ¿Está seguro de que desea { $action }?
safety-confirm-yes = Sí
safety-confirm-no = No
safety-dry-run-notice = Modo simulación: no se escribirán cambios
safety-flash-warning = ⚠️ FLASHEO DE ECU — Puede dejar la ECU inutilizable. Escriba "I KNOW WHAT I AM DOING" para confirmar.
safety-write-warning = ⚠️ OPERACIÓN DE ESCRITURA — Modificará datos del vehículo. Confirme con --yes.
safety-confirm-required = Confirmación de seguridad requerida. Use --yes o --i-know-what-i-am-doing.
flash-confirm-required = Confirmación de flasheo requerida — Escriba "I KNOW WHAT I AM DOING" para confirmar.

# Common actions
action-connect = Conectar
action-disconnect = Desconectar
action-scan = Escanear
action-read = Leer
action-write = Escribir
action-clear = Borrar
action-backup = Respaldar
action-restore = Restaurar
action-flash = Flashear
action-reset = Reiniciar
action-cancel = Cancelar
action-close = Cerrar
action-save = Guardar
action-load = Cargar

# Generic labels
label-ecu = ECU
label-vin = VIN
label-opr = OPR
label-dam = DAM
label-dtc = DTC
label-zone = Zona
label-parameter = Parámetro
label-actuator = Actuador
label-routine = Rutina
label-service = Servicio
label-flash = Flash
label-key = Llave
label-pin = PIN
label-can = CAN
label-sniffer = Sniffer
label-raw = Consola Raw

# System Doctor
doctor-title = Diagnóstico del Sistema
doctor-version = Versión: { $version }
doctor-awroot = AWRoot: { $path }
doctor-devices-found = { $count } dispositivo(s) encontrado(s)
doctor-simulator = Simulador PSA integrado disponible
doctor-bridge-check = Verificación del Puente VCI
doctor-no-adapter = No se encontró adaptador hardware. Conecte un dispositivo VCI o use el simulador.
doctor-complete = Diagnóstico del sistema completado