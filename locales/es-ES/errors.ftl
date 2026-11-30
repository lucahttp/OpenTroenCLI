# ISO 14229 / PSA Códigos de Respuesta Negativa (NRC)

# NRC 0x11
nrc-11 = Servicio No Soportado
nrc-11-desc = El servicio solicitado no es soportado por la ECU.

# NRC 0x12
nrc-12 = Sub-función No Soportada
nrc-12-desc = La sub-función solicitada no es soportada por la ECU.

# NRC 0x13
nrc-13 = Longitud de Mensaje Incorrecta o Formato Inválido
nrc-13-desc = La longitud del mensaje es incorrecta o el formato es inválido.

# NRC 0x14
nrc-14 = Respuesta Demasiado Larga
nrc-14-desc = La respuesta excede la longitud máxima permitida.

# NRC 0x21
nrc-21 = Ocupado - Repetir Solicitud
nrc-21-desc = La ECU está ocupada. Repita la solicitud más tarde.

# NRC 0x22
nrc-22 = Condiciones No Correctas
nrc-22-desc = Las condiciones para la operación solicitada no se cumplen (ej. motor apagado, marcha incorrecta).

# NRC 0x24
nrc-24 = Error de Secuencia de Solicitud
nrc-24-desc = La secuencia de solicitud es inválida (ej. faltan pasos previos).

# NRC 0x25
nrc-25 = Sin Respuesta de Componente de Subred
nrc-25-desc = Un componente de subred (gateway/ECU) no respondió.

# NRC 0x26
nrc-26 = Fallo Impide Ejecución de Acción Solicitada
nrc-26-desc = Un fallo interno impide la acción solicitada.

# NRC 0x31
nrc-31 = Solicitud Fuera de Rango
nrc-31-desc = Los parámetros de la solicitud están fuera del rango válido.

# NRC 0x33
nrc-33 = Acceso de Seguridad Denegado
nrc-33-desc = Acceso de seguridad denegado. Clave inválida o privilegios insuficientes.

# NRC 0x35
nrc-35 = Clave Inválida
nrc-35-desc = La clave de seguridad proporcionada es inválida.

# NRC 0x36
nrc-36 = Número de Intentos Excedido
nrc-36-desc = Número máximo de intentos de acceso de seguridad excedido. Espere antes de reintentar.

# NRC 0x37
nrc-37 = Retraso de Tiempo Requerido No Expirado
nrc-37-desc = El retraso de tiempo requerido tras intentos fallidos no ha expirado.

# NRC 0x38
nrc-38 = Transmisión Segura de Datos Requerida
nrc-38-desc = Se requiere transmisión segura de datos para esta operación.

# NRC 0x39
nrc-39 = Transmisión Segura de Datos No Permitida
nrc-39-desc = La transmisión segura de datos no está permitida para esta operación.

# NRC 0x3A
nrc-3a = Fallo en Transmisión Segura de Datos
nrc-3a-desc = Fallo en la transmisión segura de datos.

# NRC 0x3B
nrc-3b = Clave de Transmisión Segura No Disponible
nrc-3b-desc = La clave de transmisión segura no está disponible.

# NRC 0x3C
nrc-3c = Clave de Transmisión Segura No Autorizada
nrc-3c-desc = La clave de transmisión segura no está autorizada para esta operación.

# NRC 0x3D
nrc-3d = Clave de Transmisión Segura Expirada
nrc-3d-desc = La clave de transmisión segura ha expirado.

# NRC 0x3E
nrc-3e = Desbordamiento de Contador de Transmisión Segura
nrc-3e-desc = El contador de transmisión segura ha desbordado.

# NRC 0x3F
nrc-3f = Fallo de Autenticación en Transmisión Segura
nrc-3f-desc = Fallo de autenticación en transmisión segura.

# NRC 0x41
nrc-41 = Solicitud No Soportada en Sesión Actual
nrc-41-desc = El servicio solicitado no es soportado en la sesión de diagnóstico actual.

# NRC 0x51
nrc-51 = Tipo de Acceso de Seguridad Inválido
nrc-51-desc = El tipo de acceso de seguridad (semilla/clave) es inválido.

# NRC 0x52
nrc-52 = Acceso de Seguridad Requerido
nrc-52-desc = Se requiere acceso de seguridad para realizar esta operación.

# NRC 0x53
nrc-53 = Acceso de Seguridad No Permitido
nrc-53-desc = El acceso de seguridad no está permitido en el estado actual.

# NRC 0x54
nrc-54 = Acceso de Seguridad Bloqueado
nrc-54-desc = El acceso de seguridad está bloqueado por demasiados intentos fallidos.

# NRC 0x71
nrc-71 = Transferencia de Datos Suspendida
nrc-71-desc = La transferencia de datos ha sido suspendida.

# NRC 0x72
nrc-72 = Fallo General de Programación
nrc-72-desc = Fallo general de programación durante operación de flasheo/escritura.

# NRC 0x73
nrc-73 = Contador de Secuencia de Bloque Incorrecto
nrc-73-desc = Contador de secuencia de bloque incorrecto durante transferencia de datos.

# NRC 0x74
nrc-74 = Solicitud Recibida Correctamente - Respuesta Pendiente
nrc-74-desc = Solicitud recibida correctamente, respuesta pendiente (operación larga).

# NRC 0x75
nrc-75 = Solicitud Recibida Correctamente - Respuesta Pendiente (Extendido)
nrc-75-desc = Solicitud recibida correctamente, respuesta extendida pendiente.

# NRC 0x76
nrc-76 = Solicitud Recibida Correctamente - Respuesta Pendiente (Larga)
nrc-76-desc = Solicitud recibida correctamente, respuesta larga pendiente.

# NRC 0x77
nrc-77 = Sub-función No Soportada en Sesión Activa
nrc-77-desc = La sub-función solicitada no es soportada en la sesión activa.

# NRC 0x78
nrc-78 = Servicio No Soportado en Sesión Activa
nrc-78-desc = El servicio solicitado no es soportado en la sesión activa.

# NRC 0x7E
nrc-7e = RPM Demasiado Alto
nrc-7e-desc = RPM del motor demasiado alto para la operación solicitada.

# NRC 0x7F
nrc-7f = RPM Demasiado Bajo
nrc-7f-desc = RPM del motor demasiado bajo para la operación solicitada.

# NRC Genérico
nrc-unknown = NRC Desconocido: 0x{ $code:hex-upper }
nrc-unknown-desc = La ECU devolvió un código de respuesta negativa no documentado.

# Transport Errors
error-transport-open = Error abriendo transporte: { $error }
error-transport-close = Error cerrando transporte: { $error }
error-transport-read = Error de lectura en transporte: { $error }
error-transport-write = Error de escritura en transporte: { $error }
error-transport-timeout = Timeout de transporte tras { $timeout }ms
error-transport-disconnected = Transporte desconectado inesperadamente
error-transport-not-connected = No conectado a ningún transporte
error-transport-invalid-config = Configuración de transporte inválida: { $error }
error-transport-vci-not-found = Dispositivo VCI no encontrado. Instale VCIAccess.dll (32-bit).
error-transport-vci-init = Error inicializando VCI: { $error }
error-transport-serial-port = Error puerto serial: { $error }
error-transport-serial-baud = Baud rate inválido: { $baud }
error-transport-elm327-pair = Error emparejando ELM327: { $error }
error-transport-elm327-connect = Error conectando ELM327: { $error }
error-transport-slcan-open = Error abriendo SLCAN: { $error }
error-transport-ws-connect = Error conectando WebSocket: { $error }

# Timeout Errors
error-timeout = Operación excedida tras { $timeout }ms
error-timeout-read = Timeout de lectura
error-timeout-write = Timeout de escritura
error-timeout-ecu = La ECU no respondió a tiempo

# Security Errors
error-security-access-denied = Acceso de seguridad denegado. Clave incorrecta o bloqueada.
error-security-seed-failed = Error solicitando semilla a la ECU
error-security-key-failed = Error enviando clave a la ECU
error-security-delay = Retraso de seguridad activo: espere { $seconds }s

# Safety Errors
error-safety-confirmation-required = Confirmación de seguridad requerida. Use --yes o --i-know-what-i-am-doing.
error-safety-dry-run = Modo simulación: operación no ejecutada
error-safety-invalid-confirmation = Confirmación inválida. Se esperaba: { $expected }

# Protocol Errors
error-protocol-unsupported = Protocolo no soportado: { $protocol }
error-protocol-mismatch = Desajuste de protocolo: esperado { $expected }, recibido { $actual }
error-protocol-invalid-frame = Formato de trama inválido
error-protocol-checksum = Error de checksum en trama

# Database Errors
error-db-load = Error cargando base de datos: { $error }
error-db-ecu-not-found = ECU no encontrada en base de datos: { $ecu }
error-db-invalid-config = Configuración ECU inválida: { $error }

# General Errors
error-internal = Error interno: { $error }
error-invalid-argument = Argumento inválido: { $arg }
error-not-implemented = No implementado: { $feature }
error-io = Error E/S: { $error }
error-parse = Error de análisis: { $error }

# ECU/DTC/BSI Errors
ecu-ident-error = Error al leer la identificación de la ECU: { $error }
dtc-clear-all-error = Error al borrar DTCs en todas las ECUs: { $error }
dtc-freeze-frame-error = Error al leer freeze-frame del DTC: { $error }
bsi-log-error = Error al leer el diario de defectos del BSI: { $error }