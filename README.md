# Gemini Wallbox Zeitplan-Steuerung

Eine schlanke Webanwendung, mit der du deine **go-eCharger Gemini** Wallbox im lokalen Heimnetz nach Zeitplan und situativ steuern kannst – ohne Cloud-Abhängigkeit direkt über die **lokale HTTP API v2**.

## Was das Projekt kann

- **Ladelimits nach Zeitplan steuern**: Regelt automatisch **Ladestrom (`amp`, 6–32 A)**, **Phasenmodus (`psm`: Auto / 1- / 3-phasig)**, **Ladefreigabe (`frc`: Neutral / Sperren / Erzwingen)** und das **kWh-Ladelimit (`dwo`)**.
- **Flexibles Ebenen-Modell**: Kombiniert ein **Standardprofil** als Basis mit priorisierten **Wochenplänen** (Mo–So, inkl. Über-Mitternacht-Fenster) und zeitlich begrenzten **Einmal-Terminen**. Jede Regel überschreibt nur die Parameter, die sie selbst definiert.
- **Visuelle Wochenplan-Timeline**: Zeigt alle wöchentlichen Zeitfenster auf einen Blick (Mo–So, 00:00–24:00) inklusive aktueller Uhrzeit-Linie.
- **Smart Sync & Manuelle Steuerung**: Synchronisiert beim Start, nach Verbindungsabbrüchen und bei jedem Zeitplanwechsel zuverlässig, respektiert aber manuelle Änderungen (über Web-UI oder go-e App) bis zum nächsten Wechsel. Abweichungen werden auf dem Dashboard angezeigt; optional lässt sich die Automatik pausieren.
- **Live-Dashboard in Echtzeit (SSE)**: Zeigt Fahrzeugstatus, aktuelle Ladeleistung (kW), Phasenwerte, geladene Sitzungs-kWh (mit Fortschrittsbalken bei aktivem `dwo`-Limit), Temperaturen und Gesamtenergie.
- **Schalt-Protokoll & Benachrichtigungen**: Filterbarer Verlauf aller Schaltungen und Ereignisse sowie Benachrichtigungen per **Webhook** (Generisch, Discord, Slack), **ntfy** und **Telegram**.
- **Optionaler Zugriffsschutz**: Im Heimnetz direkt ohne Login nutzbar oder per Passwort/PIN (`WALLBOX_AUTH_PASSWORD` bzw. in den Einstellungen) absicherbar.

## Tech-Stack

- **Backend**: Rust (Axum, Tokio, SQLx + SQLite)
- **Frontend**: Vue 3, TypeScript, Tailwind CSS v4 (Dark/Light-Mode)
- **Deployment**: Einzelner Docker-Container (`Dockerfile` & `docker-compose.yml`)

## Schnellstart (Docker)

1. In der **go-e App** unter **Internet → Erweitert** die **Lokale HTTP API v2** aktivieren.
2. Container bauen und starten:
   ```bash
   docker compose up -d --build
   ```
3. Im Browser `http://localhost:8080` öffnen und unter **Einstellungen** die lokale IP-Adresse deiner Wallbox eintragen.

## Lizenz

Dieses Projekt steht unter der **Mozilla Public License 2.0 (MPL-2.0)** – siehe [LICENSE](LICENSE).
