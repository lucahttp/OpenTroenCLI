# Diagnostic workflow headings & labels

# Global Scan
global-scan-title = Analyse Globale
global-scan-description = Scanner tous les ECU du véhicule
global-scan-start = Démarrer l'analyse globale
global-scan-progress = Analyse { $current } sur { $total } ECU…
global-scan-complete = Analyse globale terminée. { $count } ECU(s) trouvé(s).
global-scan-error = Échec analyse globale : { $error }
scan-complete = Analyse terminée. { $count } ECU trouvé(s).
scan-error = Échec de l'analyse : { $error }

# Vehicle Info
vehicle-info-title = Informations Véhicule
vehicle-info-vin = VIN
vehicle-info-opr = OPR
vehicle-info-dam = DAM
vehicle-info-ecu-family = Famille ECU
vehicle-info-ecu-supplier = Fournisseur ECU
vehicle-info-protocol = Protocole

# Connection
connect-error = Échec de la connexion : { $error }
connect-success = Connecté à { $name } ({ $kind }) — Firmware : { $firmware }

# VIN
vin-title = Opérations VIN
vin-read = Lire VIN
vin-write = Écrire VIN
vin-current = VIN actuel : { $vin }
vin-new-placeholder = Saisir nouveau VIN (17 caractères)

# OPR/DAM
opr-dam-title = OPR / DAM
opr-read = Lire OPR
opr-write = Écrire OPR
dam-read = Lire DAM
dam-write = Écrire DAM

# Identification
identification-title = Identification ECU
identification-read = Lire Identification
identification-ecu-name = Nom ECU
identification-part-number = Numéro de Pièce
identification-software-version = Version Logiciel
identification-hardware-version = Version Matériel

# DTC Read/Clear/Snapshot
dtc-title = Codes Défaut (DTC)
dtc-read = Lire DTC
dtc-clear = Effacer DTC
dtc-snapshot = Capture DTC
dtc-count = { $count } DTC trouvé(s)
dtc-status-present = Présent
dtc-status-history = Historique
dtc-status-permanent = Permanent
dtc-none = Aucun DTC stocké
dtc-read-error = Échec lecture DTC : { $error }
dtc-clear-dry-run = [Simulation] Effacerait les DTC de { $ecu }
dtc-clear-error = Échec effacement DTC : { $error }
dtc-clear-failed = L'opération d'effacement des DTC a échoué
dtc-cleared-success = DTC effacés avec succès

# Telecoding / Zones
telecoding-title = Téléconfiguration / Zones
telecoding-read = Lire Zones
telecoding-write = Écrire Zones
telecoding-diff = Différencier Zones
telecoding-backup = Sauvegarder Zones
telecoding-restore = Restaurer Zones
telecoding-zone-name = Zone
telecoding-zone-value = Valeur
telecoding-zone-hex = Hex
telecoding-zone-ascii = ASCII
telecoding-modified = Modifiées : { $count } zone(s)
zones-read-count = { $count } zone(s) lue(s)
zones-read-error = Échec lecture zones : { $error }
zones-write-error = Échec écriture zones : { $error }
zones-write-summary = Écriture zones : { $total } total, { $succeeded } réussies, { $failed } échouées

# Live Parameters
live-title = Paramètres Temps Réel
live-start = Démarrer Données Temps Réel
live-stop = Arrêter Données Temps Réel
live-parameter-name = Paramètre
live-parameter-value = Valeur
live-parameter-unit = Unité
live-parameter-min = Min
live-parameter-max = Max
live-polling-rate = Fréquence sondage (ms)
live-read-error = Échec lecture données temps réel : { $error }
live-start-error = Échec démarrage surveillance temps réel : { $error }
live-watch-error = Erreur surveillance temps réel : { $error }

# Actuator Tests
actuator-title = Tests Actionneurs
actuator-select = Sélectionner Actionneur
actuator-start = Démarrer Test
actuator-stop = Arrêter Test
actuator-test-name = Test
actuator-test-status = État
actuator-test-result = Résultat
actuator-warning = ⚠️ Le test activera des composants du véhicule. Assurez conditions de sécurité.
actuator-dry-run = [Simulation] Exécuterait le test actionneur { $id }
actuator-complete = Test actionneur terminé. Activé : { $activated }
actuator-error = Test actionneur échoué : { $error }

# Service Routines
service-title = Routines Service
service-routine-name = Routine
service-routine-description = Description
service-routine-start = Démarrer Routine
service-routine-stop = Arrêter Routine
service-routine-status = État
routine-dry-run = [Simulation] Exécuterait la routine { $id }
routine-complete = Routine terminée : { $outcome }
routine-error = Routine échouée : { $error }

# ECU Flashing
flash-title = Flashage ECU
flash-read = Lire Flash
flash-write = Écrire Flash
flash-verify = Vérifier Flash
flash-erase = Effacer Flash
flash-file = Fichier Firmware
flash-progress = Flashage… { $percent }%
flash-warning = ⚠️ FLASHAGE ECU — Opération irréversible. Perte d'alimentation = ECU briquée.
flash-inspect-error = Échec inspection fichier flash : { $error }
flash-write-dry-run = [Simulation] Flasherait { $ecu } avec { $file }
flash-write-error = Échec écriture flash : { $error }
flash-complete = Opération flash terminée. Succès : { $success } — { $message }

# Key Bruteforcer
key-title = Bruteforce Clé
key-start = Démarrer Bruteforce
key-stop = Arrêter Bruteforce
key-progress = Test clé { $current } sur { $total }…
key-found = Clé trouvée : { $key }
key-not-found = Clé non trouvée dans l'intervalle
key-recovery-complete = Récupération clé terminée. Trouvé : { $found } clé(s)
key-recovery-error = Récupération clé échouée : { $error }

# PIN Extractor
pin-title = Extracteur PIN
pin-extract = Extraire PIN
pin-challenge = Défi : { $challenge }
pin-response = Réponse : { $response }
pin-result = PIN : { $pin }
pin-error = Échec extraction PIN : { $error }

# CAN Sniffer
can-title = Sniffer CAN
can-start = Démarrer Capture
can-stop = Arrêter Capture
can-filter = Filtre
can-id = ID CAN
can-data = Données
can-timestamp = Horodatage
can-direction = Dir

# ECU Reset
reset-title = Réinitialisation ECU
reset-hard = Réinitialisation Complète
reset-soft = Réinitialisation Partielle
reset-progress = Réinitialisation ECU…
reset-complete = Réinitialisation ECU terminée
reset-dry-run = [Simulation] Réinitialiserait ECU { $ecu } ({ $type })
reset-error = Réinitialisation ECU échouée : { $error }

# Raw Console
raw-title = Console Brute
raw-send = Envoyer
raw-clear = Effacer
raw-input-placeholder = Saisir commande hex (ex. 22F190)
raw-response = Réponse
raw-timestamp = Heure
raw-error = Commande brute échouée : { $error }