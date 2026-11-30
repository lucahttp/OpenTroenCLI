# Built-in Routines - Names & Safety Warnings

# eco-mode-exit
routine-eco-mode-exit-name = Salida Modo Eco
routine-eco-mode-exit-desc = Desactiva modo eco permanentemente en BSI (752/652)
routine-eco-mode-exit-warning = ⚠️ Modifica configuración BSI. El vehículo puede no cumplir regulaciones de emisiones.
routine-eco-mode-exit-progress = Desactivando modo eco…
routine-eco-mode-exit-complete = Salida modo eco completada

# visiopark-calibrate
routine-visiopark-calibrate-name = Calibración Visiopark
routine-visiopark-calibrate-desc = Calibra cámaras de asistencia de estacionamiento (NAC/RCC 764/664)
routine-visiopark-calibrate-warning = ⚠️ Requiere vehículo en suelo nivelado con objetivo de calibración. Siga los pasos en pantalla exactamente.
routine-visiopark-calibrate-progress = Calibración Visiopark paso { $step } de 5…
routine-visiopark-calibrate-complete = Calibración Visiopark completada

# Visiopark step messages
routine-visiopark-step-0101 = Paso 1/5: Posicione vehículo frente al objetivo a 2m de distancia
routine-visiopark-step-0102 = Paso 2/5: Alinee centro del vehículo con centro del objetivo
routine-visiopark-step-0103 = Paso 3/5: Confirme objetivo visible en todas las cámaras
routine-visiopark-step-02 = Paso 4/5: Calibración en progreso — no mueva el vehículo
routine-visiopark-step-03 = Paso 5/5: Guardando datos de calibración en ECU

# battery-register
routine-battery-register-name = Registro Batería
routine-battery-register-desc = Registra parámetros de batería nueva en ECU Motor (6A8/688)
routine-battery-register-warning = ⚠️ Debe coincidir con especificaciones reales de batería (tipo, capacidad, tecnología). Registro incorrecto puede dañar sistema eléctrico.
routine-battery-register-progress = Registrando batería…
routine-battery-register-complete = Registro batería completado

# scr-reset-df2b
routine-scr-reset-df2b-name = Reset SCR (DF2B)
routine-scr-reset-df2b-desc = Resetea memoria de fallos SCR (ECU Motor 6A8/688)
routine-scr-reset-df2b-warning = ⚠️ Solo realice tras reparar sistema SCR. Borrar fallo sin reparar causa puede incumplir normativa emisiones.
routine-scr-reset-df2b-progress = Reseteando SCR (DF2B)…
routine-scr-reset-df2b-complete = Reset SCR (DF2B) completado

# scr-reset-dd1e
routine-scr-reset-dd1e-name = Reset SCR (DD1E)
routine-scr-reset-dd1e-desc = Resetea memoria de fallos SCR variante DD1E (ECU Motor 6A8/688)
routine-scr-reset-dd1e-warning = ⚠️ Solo realice tras reparar sistema SCR. Borrar fallo sin reparar causa puede incumplir normativa emisiones.
routine-scr-reset-dd1e-progress = Reseteando SCR (DD1E)…
routine-scr-reset-dd1e-complete = Reset SCR (DD1E) completado

# stop-start-off
routine-stop-start-off-name = Desactivar Stop-Start
routine-stop-start-off-desc = Desactiva sistema stop-start permanentemente (ECU Motor 6A8/688)
routine-stop-start-off-warning = ⚠️ Desactiva función de ahorro de combustible. Puede incumplir normativa emisiones en algunas regiones.
routine-stop-start-off-progress = Desactivando stop-start…
routine-stop-start-off-complete = Stop-start desactivado

# stop-start-normal
routine-stop-start-normal-name = Restaurar Stop-Start
routine-stop-start-normal-desc = Restaura sistema stop-start a operación normal (ECU Motor 6A8/688)
routine-stop-start-normal-warning = ⚠️ Reactiva stop-start. Asegúrese que batería y motor de arranque están en buen estado.
routine-stop-start-normal-progress = Restaurando stop-start…
routine-stop-start-normal-complete = Stop-start restaurado

# dpf-regen-request
routine-dpf-regen-request-name = Solicitud Regeneración DPF
routine-dpf-regen-request-desc = Solicita regeneración forzada DPF (ECU Motor)
routine-dpf-regen-request-warning = ⚠️ Altas temperaturas de escape durante regeneración. Asegure vehículo en exterior, lejos de materiales inflamables. No interrumpa.
routine-dpf-regen-request-progress = Regeneración DPF en progreso… { $percent }%
routine-dpf-regen-request-complete = Regeneración DPF completada

# steering-angle-cal
routine-steering-angle-cal-name = Calibración Ángulo Dirección
routine-steering-angle-cal-desc = Calibra sensor ángulo dirección (ECU EPS)
routine-steering-angle-cal-warning = ⚠️ Vehículo debe estar en suelo nivelado con ruedas rectas. No toque volante durante calibración.
routine-steering-angle-cal-progress = Calibrando ángulo dirección…
routine-steering-angle-cal-complete = Calibración ángulo dirección completada

# throttle-relearn
routine-throttle-relearn-name = Reaprendizaje Mariposa
routine-throttle-relearn-desc = Realiza adaptación/reaprendizaje cuerpo mariposa (ECU Motor)
routine-throttle-relearn-warning = ⚠️ Motor debe estar a temperatura operación. No presione acelerador durante reaprendizaje.
routine-throttle-relearn-progress = Reaprendizaje mariposa en progreso…
routine-throttle-relearn-complete = Reaprendizaje mariposa completado

# Generic routine messages
routine-status-pending = Pendiente
routine-status-running = Ejecutando
routine-status-complete = Completado
routine-status-failed = Fallido
routine-status-cancelled = Cancelado
routine-error-timeout = Rutina excedida por tiempo
routine-error-aborted = Rutina abortada por ECU
routine-error-preconditions = Precondiciones no cumplidas: { $details }