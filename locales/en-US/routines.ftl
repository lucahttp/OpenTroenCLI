# Built-in Routines - Names & Safety Warnings

# eco-mode-exit
routine-eco-mode-exit-name = Eco Mode Exit
routine-eco-mode-exit-desc = Disables eco mode permanently on BSI (752/652)
routine-eco-mode-exit-warning = ⚠️ This modifies BSI configuration. Vehicle may not comply with emissions regulations.
routine-eco-mode-exit-progress = Exiting eco mode…
routine-eco-mode-exit-complete = Eco mode exit complete

# visiopark-calibrate
routine-visiopark-calibrate-name = Visiopark Calibration
routine-visiopark-calibrate-desc = Calibrates parking assistance cameras (NAC/RCC 764/664)
routine-visiopark-calibrate-warning = ⚠️ Requires vehicle on level ground with calibration target. Follow on-screen steps precisely.
routine-visiopark-calibrate-progress = Visiopark calibration step { $step } of 5…
routine-visiopark-calibrate-complete = Visiopark calibration complete

# Visiopark step messages
routine-visiopark-step-0101 = Step 1/5: Position vehicle facing calibration target at 2m distance
routine-visiopark-step-0102 = Step 2/5: Align vehicle center with target center
routine-visiopark-step-0103 = Step 3/5: Confirm target is fully visible in all cameras
routine-visiopark-step-02 = Step 4/5: Calibration in progress — do not move vehicle
routine-visiopark-step-03 = Step 5/5: Saving calibration data to ECU

# battery-register
routine-battery-register-name = Battery Registration
routine-battery-register-desc = Registers new battery parameters in Engine ECU (6A8/688)
routine-battery-register-warning = ⚠️ Must match actual battery specifications (type, capacity, technology). Incorrect registration may damage electrical system.
routine-battery-register-progress = Registering battery…
routine-battery-register-complete = Battery registration complete

# scr-reset-df2b
routine-scr-reset-df2b-name = SCR Reset (DF2B)
routine-scr-reset-df2b-desc = Resets SCR system fault memory (Engine ECU 6A8/688)
routine-scr-reset-df2b-warning = ⚠️ Only perform after SCR system repair. Clears fault without fixing root cause may cause emissions non-compliance.
routine-scr-reset-df2b-progress = Resetting SCR (DF2B)…
routine-scr-reset-df2b-complete = SCR reset (DF2B) complete

# scr-reset-dd1e
routine-scr-reset-dd1e-name = SCR Reset (DD1E)
routine-scr-reset-dd1e-desc = Resets SCR system fault memory variant DD1E (Engine ECU 6A8/688)
routine-scr-reset-dd1e-warning = ⚠️ Only perform after SCR system repair. Clears fault without fixing root cause may cause emissions non-compliance.
routine-scr-reset-dd1e-progress = Resetting SCR (DD1E)…
routine-scr-reset-dd1e-complete = SCR reset (DD1E) complete

# stop-start-off
routine-stop-start-off-name = Stop-Start Disable
routine-stop-start-off-desc = Disables stop-start system permanently (Engine ECU 6A8/688)
routine-stop-start-off-warning = ⚠️ Disables fuel-saving feature. Vehicle may not comply with emissions regulations in some regions.
routine-stop-start-off-progress = Disabling stop-start…
routine-stop-start-off-complete = Stop-start disabled

# stop-start-normal
routine-stop-start-normal-name = Stop-Start Restore
routine-stop-start-normal-desc = Restores stop-start system to normal operation (Engine ECU 6A8/688)
routine-stop-start-normal-warning = ⚠️ Re-enables stop-start. Ensure battery and starter are in good condition.
routine-stop-start-normal-progress = Restoring stop-start…
routine-stop-start-normal-complete = Stop-start restored

# dpf-regen-request
routine-dpf-regen-request-name = DPF Regeneration Request
routine-dpf-regen-request-desc = Requests forced DPF regeneration (Engine ECU)
routine-dpf-regen-request-warning = ⚠️ High exhaust temperatures during regeneration. Ensure vehicle is outdoors, away from flammable materials. Do not interrupt.
routine-dpf-regen-request-progress = DPF regeneration in progress… { $percent }%
routine-dpf-regen-request-complete = DPF regeneration complete

# steering-angle-cal
routine-steering-angle-cal-name = Steering Angle Calibration
routine-steering-angle-cal-desc = Calibrates steering angle sensor (EPS ECU)
routine-steering-angle-cal-warning = ⚠️ Vehicle must be on level ground with wheels straight. Do not touch steering wheel during calibration.
routine-steering-angle-cal-progress = Calibrating steering angle…
routine-steering-angle-cal-complete = Steering angle calibration complete

# throttle-relearn
routine-throttle-relearn-name = Throttle Body Relearn
routine-throttle-relearn-desc = Performs throttle body adaptation/relearn (Engine ECU)
routine-throttle-relearn-warning = ⚠️ Engine must be at operating temperature. Do not press accelerator during relearn.
routine-throttle-relearn-progress = Throttle relearn in progress…
routine-throttle-relearn-complete = Throttle relearn complete

# Generic routine messages
routine-status-pending = Pending
routine-status-running = Running
routine-status-complete = Complete
routine-status-failed = Failed
routine-status-cancelled = Cancelled
routine-error-timeout = Routine timed out
routine-error-aborted = Routine aborted by ECU
routine-error-preconditions = Preconditions not met: { $details }