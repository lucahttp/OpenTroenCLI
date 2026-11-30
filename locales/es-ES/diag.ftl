# Diagnostic workflow headings & labels

# Global Scan
global-scan-title = Escaneo Global
global-scan-description = Escanear todas las ECUs del vehículo
global-scan-start = Iniciar Escaneo Global
global-scan-progress = Escaneando { $current } de { $total } ECUs…
global-scan-complete = Escaneo global completado. { $count } ECU(s) encontrada(s).
global-scan-error = Error en escaneo global: { $error }
scan-complete = Escaneo completado. { $count } ECU(s) encontrada(s).
scan-error = Error en escaneo: { $error }

# Vehicle Info
vehicle-info-title = Información del Vehículo
vehicle-info-vin = VIN
vehicle-info-opr = OPR
vehicle-info-dam = DAM
vehicle-info-ecu-family = Familia ECU
vehicle-info-ecu-supplier = Proveedor ECU
vehicle-info-protocol = Protocolo

# Connection
connect-error = Error de conexión: { $error }
connect-success = Conectado a { $name } ({ $kind }) — Firmware: { $firmware }

# VIN
vin-title = Operaciones VIN
vin-read = Leer VIN
vin-write = Escribir VIN
vin-current = VIN actual: { $vin }
vin-new-placeholder = Ingrese nuevo VIN (17 caracteres)

# OPR/DAM
opr-dam-title = OPR / DAM
opr-read = Leer OPR
opr-write = Escribir OPR
dam-read = Leer DAM
dam-write = Escribir DAM

# Identification
identification-title = Identificación ECU
identification-read = Leer Identificación
identification-ecu-name = Nombre ECU
identification-part-number = Número de Parte
identification-software-version = Versión Software
identification-hardware-version = Versión Hardware

# DTC Read/Clear/Snapshot
dtc-title = Códigos de Fallo (DTC)
dtc-read = Leer DTCs
dtc-clear = Borrar DTCs
dtc-snapshot = Captura DTCs
dtc-count = { $count } DTC(s) encontrado(s)
dtc-status-present = Presente
dtc-status-history = Histórico
dtc-status-permanent = Permanente
dtc-none = No hay DTCs almacenados
dtc-read-error = Error leyendo DTCs: { $error }
dtc-clear-dry-run = [Simulación] Se borrarían DTCs de { $ecu }
dtc-clear-error = Error borrando DTCs: { $error }
dtc-clear-failed = La operación de borrado de DTCs falló
dtc-cleared-success = DTCs borrados correctamente

# Telecoding / Zones
telecoding-title = Telecodificación / Zonas
telecoding-read = Leer Zonas
telecoding-write = Escribir Zonas
telecoding-diff = Comparar Zonas
telecoding-backup = Respaldar Zonas
telecoding-restore = Restaurar Zonas
telecoding-zone-name = Zona
telecoding-zone-value = Valor
telecoding-zone-hex = Hex
telecoding-zone-ascii = ASCII
telecoding-modified = Modificadas: { $count } zona(s)
zones-read-count = { $count } zona(s) leída(s)
zones-read-error = Error leyendo zonas: { $error }
zones-write-error = Error escribiendo zonas: { $error }
zones-write-summary = Escritura zonas: { $total } total, { $succeeded } exitosas, { $failed } fallidas

# Live Parameters
live-title = Parámetros en Vivo
live-start = Iniciar Datos en Vivo
live-stop = Detener Datos en Vivo
live-parameter-name = Parámetro
live-parameter-value = Valor
live-parameter-unit = Unidad
live-parameter-min = Mín
live-parameter-max = Máx
live-polling-rate = Frecuencia sondeo (ms)
live-read-error = Error leyendo datos en vivo: { $error }
live-start-error = Error iniciando vigilancia en vivo: { $error }
live-watch-error = Error en vigilancia en vivo: { $error }

# Actuator Tests
actuator-title = Pruebas de Actuadores
actuator-select = Seleccionar Actuador
actuator-start = Iniciar Prueba
actuator-stop = Detener Prueba
actuator-test-name = Prueba
actuator-test-status = Estado
actuator-test-result = Resultado
actuator-warning = ⚠️ La prueba activará componentes del vehículo. Asegure condiciones seguras.
actuator-dry-run = [Simulación] Se ejecutaría prueba de actuador { $id }
actuator-complete = Prueba de actuador completada. Activado: { $activated }
actuator-error = Prueba de actuador fallida: { $error }

# Service Routines
service-title = Rutinas de Servicio
service-routine-name = Rutina
service-routine-description = Descripción
service-routine-start = Iniciar Rutina
service-routine-stop = Detener Rutina
service-routine-status = Estado
routine-dry-run = [Simulación] Se ejecutaría rutina { $id }
routine-complete = Rutina completada: { $outcome }
routine-error = Rutina fallida: { $error }

# ECU Flashing
flash-title = Flasheo ECU
flash-read = Leer Flash
flash-write = Escribir Flash
flash-verify = Verificar Flash
flash-erase = Borrar Flash
flash-file = Archivo Firmware
flash-progress = Flasheando… { $percent }%
flash-warning = ⚠️ FLASHEO ECU — Operación irreversible. Pérdida de energía dejará la ECU inutilizable.
flash-inspect-error = Error inspeccionando archivo de flash: { $error }
flash-write-dry-run = [Simulación] Se flashearía { $ecu } con { $file }
flash-write-error = Error escribiendo flash: { $error }
flash-complete = Operación de flash completada. Éxito: { $success } — { $message }

# Key Bruteforcer
key-title = Bruteforcer de Llaves
key-start = Iniciar Bruteforce
key-stop = Detener Bruteforce
key-progress = Probando llave { $current } de { $total }…
key-found = Llave encontrada: { $key }
key-not-found = Llave no encontrada en el rango
key-recovery-complete = Recuperación de llave completada. Encontradas: { $found } llave(s)
key-recovery-error = Recuperación de llave fallida: { $error }

# PIN Extractor
pin-title = Extractor PIN
pin-extract = Extraer PIN
pin-challenge = Desafío: { $challenge }
pin-response = Respuesta: { $response }
pin-result = PIN: { $pin }
pin-error = Error extrayendo PIN: { $error }

# CAN Sniffer
can-title = Sniffer CAN
can-start = Iniciar Captura
can-stop = Detener Captura
can-filter = Filtro
can-id = ID CAN
can-data = Datos
can-timestamp = Marca de tiempo
can-direction = Dir

# ECU Reset
reset-title = Reinicio ECU
reset-hard = Reinicio Total
reset-soft = Reinicio Parcial
reset-progress = Reiniciando ECU…
reset-complete = Reinicio ECU completado
reset-dry-run = [Simulación] Se reiniciaría ECU { $ecu } ({ $type })
reset-error = Reinicio ECU fallido: { $error }

# Raw Console
raw-title = Consola Raw
raw-send = Enviar
raw-clear = Limpiar
raw-input-placeholder = Ingrese comando hex (ej. 22F190)
raw-response = Respuesta
raw-timestamp = Hora
raw-error = Comando raw fallido: { $error }