# Application metadata
app-name = psadiag
app-description = Outil de diagnostic natif Rust pour PSA/Lexia3/Diagbox
app-version = { $version }

# CLI/UI Navigation
nav-file = Fichier
nav-diagnostics = Diagnostics
nav-settings = Paramètres
nav-about = À propos
nav-help = Aide

# Transport names
transport-sim = Simulateur
transport-vci = VCI (Lexia3/PP2000/Diagbox)
transport-serial = Arduino Série
transport-elm327 = ELM327 Bluetooth
transport-slcan = SLCAN
transport-ws = WebSocket

# Status labels
status-connected = Connecté
status-disconnected = Déconnecté
status-scanning = Analyse en cours…
status-idle = Inactif
status-cancelled = Annulé

# Safety prompts
safety-confirm-title = Confirmer l'action
safety-confirm-message = Êtes-vous sûr de vouloir { $action } ?
safety-confirm-yes = Oui
safety-confirm-no = Non
safety-dry-run-notice = Mode simulation : aucune modification ne sera écrite
safety-flash-warning = ⚠️ FLASHAGE ECU — Peut rendre l'ECU inutilisable. Tapez "I KNOW WHAT I AM DOING" pour confirmer.
safety-write-warning = ⚠️ OPÉRATION D'ÉCRITURE — Va modifier les données du véhicule. Confirmez avec --yes.
safety-confirm-required = Confirmation de sécurité requise. Utilisez --yes ou --i-know-what-i-am-doing.
flash-confirm-required = Confirmation de flashage requise — Tapez "I KNOW WHAT I AM DOING" pour confirmer.

# Common actions
action-connect = Connecter
action-disconnect = Déconnecter
action-scan = Scanner
action-read = Lire
action-write = Écrire
action-clear = Effacer
action-backup = Sauvegarder
action-restore = Restaurer
action-flash = Flasher
action-reset = Réinitialiser
action-cancel = Annuler
action-close = Fermer
action-save = Enregistrer
action-load = Charger

# Generic labels
label-ecu = ECU
label-vin = VIN
label-opr = OPR
label-dam = DAM
label-dtc = DTC
label-zone = Zone
label-parameter = Paramètre
label-actuator = Actionneur
label-routine = Routine
label-service = Service
label-flash = Flash
label-key = Clé
label-pin = PIN
label-can = CAN
label-sniffer = Sniffer
label-raw = Console Brute

# System Doctor
doctor-title = Diagnostic Système
doctor-version = Version : { $version }
doctor-awroot = AWRoot : { $path }
doctor-devices-found = { $count } périphérique(s) trouvé(s)
doctor-simulator = Simulateur PSA intégré disponible
doctor-bridge-check = Vérification Pont VCI
doctor-no-adapter = Aucun adaptateur matériel trouvé. Connectez un périphérique VCI ou utilisez le simulateur.
doctor-complete = Diagnostic système terminé