# ISO 14229 / PSA Codes de Réponse Négative (NRC)

# NRC 0x11
nrc-11 = Service Non Supporté
nrc-11-desc = Le service demandé n'est pas supporté par l'ECU.

# NRC 0x12
nrc-12 = Sous-fonction Non Supportée
nrc-12-desc = La sous-fonction demandée n'est pas supportée par l'ECU.

# NRC 0x13
nrc-13 = Longueur de Message Incorrecte ou Format Invalide
nrc-13-desc = La longueur du message est incorrecte ou le format est invalide.

# NRC 0x14
nrc-14 = Réponse Trop Longue
nrc-14-desc = La réponse dépasse la longueur maximale autorisée.

# NRC 0x21
nrc-21 = Occupé - Répéter la Requête
nrc-21-desc = L'ECU est occupé. Répétez la requête plus tard.

# NRC 0x22
nrc-22 = Conditions Incorrectes
nrc-22-desc = Les conditions pour l'opération demandée ne sont pas remplies (ex. moteur arrêté, mauvais rapport).

# NRC 0x24
nrc-24 = Erreur de Séquence de Requête
nrc-24-desc = La séquence de requête est invalide (ex. étapes préalables manquantes).

# NRC 0x25
nrc-25 = Pas de Réponse du Composant Sous-réseau
nrc-25-desc = Un composant de sous-réseau (gateway/ECU) n'a pas répondu.

# NRC 0x26
nrc-26 = Défaillance Empêchant l'Exécution
nrc-26-desc = Une défaillance interne empêche l'action demandée.

# NRC 0x31
nrc-31 = Requête Hors Plage
nrc-31-desc = Les paramètres de la requête sont hors de la plage valide.

# NRC 0x33
nrc-33 = Accès Sécurité Refusé
nrc-33-desc = Accès sécurité refusé. Clé invalide ou privilèges insuffisants.

# NRC 0x35
nrc-35 = Clé Invalide
nrc-35-desc = La clé de sécurité fournie est invalide.

# NRC 0x36
nrc-36 = Nombre de Tentatives Dépassé
nrc-36-desc = Nombre maximum de tentatives d'accès sécurité dépassé. Attendez avant de réessayer.

# NRC 0x37
nrc-37 = Délai Requis Non Expiré
nrc-37-desc = Le délai requis après échecs n'a pas expiré.

# NRC 0x38
nrc-38 = Transmission Sécurisée Requise
nrc-38-desc = Une transmission sécurisée est requise pour cette opération.

# NRC 0x39
nrc-39 = Transmission Sécurisée Non Autorisée
nrc-39-desc = La transmission sécurisée n'est pas autorisée pour cette opération.

# NRC 0x3A
nrc-3a = Échec Transmission Sécurisée
nrc-3a-desc = Échec de la transmission sécurisée des données.

# NRC 0x3B
nrc-3b = Clé Transmission Sécurisée Indisponible
nrc-3b-desc = La clé de transmission sécurisée n'est pas disponible.

# NRC 0x3C
nrc-3c = Clé Transmission Sécurisée Non Autorisée
nrc-3c-desc = La clé de transmission sécurisée n'est pas autorisée pour cette opération.

# NRC 0x3D
nrc-3d = Clé Transmission Sécurisée Expirée
nrc-3d-desc = La clé de transmission sécurisée a expiré.

# NRC 0x3E
nrc-3e = Dépassement Compteur Transmission Sécurisée
nrc-3e-desc = Le compteur de transmission sécurisée a débordé.

# NRC 0x3F
nrc-3f = Échec Authentification Transmission Sécurisée
nrc-3f-desc = Échec de l'authentification de transmission sécurisée.

# NRC 0x41
nrc-41 = Requête Non Supportée en Session Active
nrc-41-desc = Le service demandé n'est pas supporté dans la session de diagnostic active.

# NRC 0x51
nrc-51 = Type Accès Sécurité Invalide
nrc-51-desc = Le type d'accès sécurité (seed/key) est invalide.

# NRC 0x52
nrc-52 = Accès Sécurité Requis
nrc-52-desc = L'accès sécurité est requis pour cette opération.

# NRC 0x53
nrc-53 = Accès Sécurité Non Autorisé
nrc-53-desc = L'accès sécurité n'est pas autorisé dans l'état actuel.

# NRC 0x54
nrc-54 = Accès Sécurité Verrouillé
nrc-54-desc = L'accès sécurité est verrouillé suite à trop d'échecs.

# NRC 0x71
nrc-71 = Transfert Données Suspendu
nrc-71-desc = Le transfert de données a été suspendu.

# NRC 0x72
nrc-72 = Échec Général Programmation
nrc-72-desc = Échec général de programmation pendant flash/écriture.

# NRC 0x73
nrc-73 = Compteur Séquence Bloc Incorrect
nrc-73-desc = Compteur de séquence de bloc incorrect pendant transfert.

# NRC 0x74
nrc-74 = Requête Reçue Correctement - Réponse en Attente
nrc-74-desc = Requête reçue correctement, réponse en attente (opération longue).

# NRC 0x75
nrc-75 = Requête Reçue Correctement - Réponse en Attente (Étendue)
nrc-75-desc = Requête reçue correctement, réponse étendue en attente.

# NRC 0x76
nrc-76 = Requête Reçue Correctement - Réponse en Attente (Longue)
nrc-76-desc = Requête reçue correctement, réponse longue en attente.

# NRC 0x77
nrc-77 = Sous-fonction Non Supportée en Session Active
nrc-77-desc = La sous-fonction demandée n'est pas supportée en session active.

# NRC 0x78
nrc-78 = Service Non Supporté en Session Active
nrc-78-desc = Le service demandé n'est pas supporté en session active.

# NRC 0x7E
nrc-7e = Régime Trop Élevé
nrc-7e-desc = Régime moteur trop élevé pour l'opération demandée.

# NRC 0x7F
nrc-7f = Régime Trop Bas
nrc-7f-desc = Régime moteur trop bas pour l'opération demandée.

# NRC Generic
nrc-unknown = NRC Inconnu : 0x{ $code:hex-upper }
nrc-unknown-desc = L'ECU a retourné un code de réponse négative non documenté.

# Transport Errors
error-transport-open = Échec ouverture transport : { $error }
error-transport-close = Échec fermeture transport : { $error }
error-transport-read = Erreur lecture transport : { $error }
error-transport-write = Erreur écriture transport : { $error }
error-transport-timeout = Timeout transport après { $timeout }ms
error-transport-disconnected = Transport déconnecté inopinément
error-transport-not-connected = Non connecté à aucun transport
error-transport-invalid-config = Configuration transport invalide : { $error }
error-transport-vci-not-found = Périphérique VCI introuvable. Installez VCIAccess.dll (32-bit).
error-transport-vci-init = Échec initialisation VCI : { $error }
error-transport-serial-port = Erreur port série : { $error }
error-transport-serial-baud = Baud rate invalide : { $baud }
error-transport-elm327-pair = Échec appairage ELM327 : { $error }
error-transport-elm327-connect = Échec connexion ELM327 : { $error }
error-transport-slcan-open = Échec ouverture SLCAN : { $error }
error-transport-ws-connect = Échec connexion WebSocket : { $error }

# Timeout Errors
error-timeout = Opération expirée après { $timeout }ms
error-timeout-read = Timeout lecture
error-timeout-write = Timeout écriture
error-timeout-ecu = L'ECU n'a pas répondu à temps

# Security Errors
error-security-access-denied = Accès sécurité refusé. Clé incorrecte ou verrouillée.
error-security-seed-failed = Échec demande seed à l'ECU
error-security-key-failed = Échec envoi clé à l'ECU
error-security-delay = Délai sécurité actif : attendre { $seconds }s

# Safety Errors
error-safety-confirmation-required = Confirmation sécurité requise. Utilisez --yes ou --i-know-what-i-am-doing.
error-safety-dry-run = Mode simulation : opération non exécutée
error-safety-invalid-confirmation = Confirmation invalide. Attendu : { $expected }

# Protocol Errors
error-protocol-unsupported = Protocole non supporté : { $protocol }
error-protocol-mismatch = Incompatibilité protocole : attendu { $expected }, reçu { $actual }
error-protocol-invalid-frame = Format trame invalide
error-protocol-checksum = Erreur checksum trame

# Database Errors
error-db-load = Échec chargement base de données : { $error }
error-db-ecu-not-found = ECU introuvable en base : { $ecu }
error-db-invalid-config = Configuration ECU invalide : { $error }

# General Errors
error-internal = Erreur interne : { $error }
error-invalid-argument = Argument invalide : { $arg }
error-not-implemented = Non implémenté : { $feature }
error-io = Erreur E/S : { $error }
error-parse = Erreur analyse : { $error }

# ECU/DTC/BSI Errors
ecu-ident-error = Échec lecture identification ECU : { $error }
dtc-clear-all-error = Échec effacement DTCs sur tous les calculateurs : { $error }
dtc-freeze-frame-error = Échec lecture freeze-frame DTC : { $error }
bsi-log-error = Échec lecture journal des défauts BSI : { $error }