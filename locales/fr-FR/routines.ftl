# Built-in Routines - Names & Safety Warnings

# eco-mode-exit
routine-eco-mode-exit-name = Sortie Mode Eco
routine-eco-mode-exit-desc = Désactive le mode eco définitivement sur BSI (752/652)
routine-eco-mode-exit-warning = ⚠️ Modifie la configuration BSI. Le véhicule peut ne plus respecter les normes d'émissions.
routine-eco-mode-exit-progress = Désactivation mode eco…
routine-eco-mode-exit-complete = Sortie mode eco terminée

# visiopark-calibrate
routine-visiopark-calibrate-name = Calibration Visiopark
routine-visiopark-calibrate-desc = Calibre les caméra d'aide au stationnement (NAC/RCC 764/664)
routine-visiopark-calibrate-warning = ⚠️ Nécessite véhicule sur sol plat avec cible calibration. Suivez les étapes à l'écran précisément.
routine-visiopark-calibrate-progress = Calibration Visiopark étape { $step } sur 5…
routine-visiopark-calibrate-complete = Calibration Visiopark terminée

# Visiopark step messages
routine-visiopark-step-0101 = Étape 1/5 : Positionnez le véhicule face à la cible à 2m
routine-visiopark-step-0102 = Étape 2/5 : Alignez le centre du véhicule avec le centre de la cible
routine-visiopark-step-0103 = Étape 3/5 : Confirmez la cible visible dans toutes les caméras
routine-visiopark-step-02 = Étape 4/5 : Calibration en cours — ne bougez pas le véhicule
routine-visiopark-step-03 = Étape 5/5 : Sauvegarde des données calibration dans l'ECU

# battery-register
routine-battery-register-name = Enregistrement Batterie
routine-battery-register-desc = Enregistre les paramètres nouvelle batterie dans ECU Moteur (6A8/688)
routine-battery-register-warning = ⚠️ Doit correspondre aux specs réelles batterie (type, capacité, technologie). Enregistrement incorrect peut endommager le système électrique.
routine-battery-register-progress = Enregistrement batterie…
routine-battery-register-complete = Enregistrement batterie terminé

# scr-reset-df2b
routine-scr-reset-df2b-name = Reset SCR (DF2B)
routine-scr-reset-df2b-desc = Réinitialise la mémoire défauts SCR (ECU Moteur 6A8/688)
routine-scr-reset-df2b-warning = ⚠️ Uniquement après réparation système SCR. Effacer le défaut sans corriger la cause peut causer non-conformité émissions.
routine-scr-reset-df2b-progress = Réinitialisation SCR (DF2B)…
routine-scr-reset-df2b-complete = Reset SCR (DF2B) terminé

# scr-reset-dd1e
routine-scr-reset-dd1e-name = Reset SCR (DD1E)
routine-scr-reset-dd1e-desc = Réinitialise la mémoire défauts SCR variante DD1E (ECU Moteur 6A8/688)
routine-scr-reset-dd1e-warning = ⚠️ Uniquement après réparation système SCR. Effacer le défaut sans corriger la cause peut causer non-conformité émissions.
routine-scr-reset-dd1e-progress = Réinitialisation SCR (DD1E)…
routine-scr-reset-dd1e-complete = Reset SCR (DD1E) terminé

# stop-start-off
routine-stop-start-off-name = Désactiver Stop-Start
routine-stop-start-off-desc = Désactive le système stop-start définitivement (ECU Moteur 6A8/688)
routine-stop-start-off-warning = ⚠️ Désactive la fonction économie carburant. Peut ne pas respecter normes émissions dans certaines régions.
routine-stop-start-off-progress = Désactivation stop-start…
routine-stop-start-off-complete = Stop-start désactivé

# stop-start-normal
routine-stop-start-normal-name = Restaurer Stop-Start
routine-stop-start-normal-desc = Restaure le système stop-start en fonctionnement normal (ECU Moteur 6A8/688)
routine-stop-start-normal-warning = ⚠️ Réactive le stop-start. Vérifiez que batterie et démarreur sont en bon état.
routine-stop-start-normal-progress = Restauration stop-start…
routine-stop-start-normal-complete = Stop-start restauré

# dpf-regen-request
routine-dpf-regen-request-name = Demande Régénération DPF
routine-dpf-regen-request-desc = Demande régénération forcée DPF (ECU Moteur)
routine-dpf-regen-request-warning = ⚠️ Températures d'échappement élevées pendant régénération. Assurez véhicule en extérieur, loin matériaux inflammables. N'interrompez pas.
routine-dpf-regen-request-progress = Régénération DPF en cours… { $percent }%
routine-dpf-regen-request-complete = Régénération DPF terminée

# steering-angle-cal
routine-steering-angle-cal-name = Calibration Angle Direction
routine-steering-angle-cal-desc = Calibre le capteur angle direction (ECU EPS)
routine-steering-angle-cal-warning = ⚠️ Véhicule doit être sur sol plat, roues droites. Ne touchez pas au volant pendant calibration.
routine-steering-angle-cal-progress = Calibration angle direction…
routine-steering-angle-cal-complete = Calibration angle direction terminée

# throttle-relearn
routine-throttle-relearn-name = Réapprentissage Papillon
routine-throttle-relearn-desc = Effectue adaptation/réapprentissage corps papillon (ECU Moteur)
routine-throttle-relearn-warning = ⚠️ Moteur doit être à température fonctionnement. N'appuyez pas sur accélérateur pendant réapprentissage.
routine-throttle-relearn-progress = Réapprentissage papillon en cours…
routine-throttle-relearn-complete = Réapprentissage papillon terminé

# Generic routine messages
routine-status-pending = En attente
routine-status-running = En cours
routine-status-complete = Terminé
routine-status-failed = Échoué
routine-status-cancelled = Annulé
routine-error-timeout = Routine expirée
routine-error-aborted = Routine avortée par l'ECU
routine-error-preconditions = Préconditions non remplies : { $details }