#!/usr/bin/env bash
# Tout ce qui concerne la web app : lint, types, tests unitaires, build, puis Playwright contre le vrai
# backend et un PostgreSQL 18.6 jetable. Le conteneur, le serveur et la base disparaissent à la sortie.
# Les captures restent dans web/e2e-artifacts/ (ignoré par git).
# Usage : web/test.sh [arguments de playwright test]   (Docker requis)
# La CI les sépare : WEB_SKIP_E2E=1 s'arrête après le build (ni Docker ni backend), WEB_SKIP_CHECKS=1
# saute lint, types et tests unitaires mais garde le build, que sert vite preview (par exemple avec
# --shard=1/3).
set -euo pipefail

WEB="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(dirname "$WEB")"
BACKEND="$ROOT/backend"
IMAGE="postgres:18.6"
C="lt-web-test-$$"
SERVER_PID=""

cleanup() {
  [ -n "$SERVER_PID" ] && kill "$SERVER_PID" 2>/dev/null || true
  docker rm -f -v "$C" >/dev/null 2>&1 || true
}
trap cleanup EXIT

cd "$WEB"
[ -d node_modules ] || npm ci

if [ -z "${WEB_SKIP_CHECKS:-}" ]; then
  echo "▶ Lint, types, tests unitaires (Paris et un autre fuseau d'appareil)"
  npm run --silent lint
  npm run --silent typecheck
  TZ=Europe/Paris npm test --silent
  TZ=America/New_York npm test --silent
fi
echo "▶ Build"
npm run --silent build
[ -z "${WEB_SKIP_E2E:-}" ] || exit 0

npx playwright install chromium >/dev/null

echo "▶ PostgreSQL jetable"
docker run -d --rm --name "$C" \
  -e POSTGRES_PASSWORD=test \
  -e TRACKER_OWNER_PASSWORD=owner-test \
  -e TRACKER_APP_PASSWORD=app-test \
  -e TRACKER_ADMIN_PASSWORD=admin-test \
  -v "$ROOT/db/init:/docker-entrypoint-initdb.d:ro" \
  -p 127.0.0.1:0:5432 \
  "$IMAGE" >/dev/null
for _ in $(seq 60); do
  if docker logs "$C" 2>&1 | grep -q 'PostgreSQL init process complete' \
     && docker exec "$C" pg_isready -q -U postgres; then
    ready=1
    break
  fi
  sleep 1
done
if [ -z "${ready:-}" ]; then
  docker logs "$C" >&2
  echo "ÉCHEC : le conteneur n'a pas démarré" >&2
  exit 1
fi
PORT="$(docker port "$C" 5432/tcp | head -1 | sed 's/.*://')"
url() { echo "postgres://$1:$2@127.0.0.1:$PORT/tracker"; }
free_port() { python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])'; }

echo "▶ Le vrai backend : migrate, set-password, create-source, serve"
(cd "$BACKEND" && cargo build --quiet)
BIN="$BACKEND/target/debug/life-tracker"
ARTIFACTS="$WEB/e2e-artifacts"
mkdir -p "$ARTIFACTS"
LOG="$ARTIFACTS/backend.log"

export E2E_USER="moi"
# Mot de passe d'un seul passage : il ne vit que le temps du script.
E2E_PASSWORD="e2e-$(openssl rand -hex 16)"
export E2E_PASSWORD

MIGRATE_DATABASE_URL="$(url tracker_owner owner-test)" "$BIN" migrate >/dev/null
printf '%s\n' "$E2E_PASSWORD" | ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin set-password "$E2E_USER" 2>/dev/null
E2E_IOS_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source ios 2>/dev/null)"
export E2E_IOS_TOKEN
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind ios coffee.cup 2>/dev/null
# Last.fm : un historique, comme l'export Apple (révoquée sur le NAS) ; sans seuil ni libellé, ni carte
# d'état ni journée en attente. La musique en direct arrive par ListenBrainz, comme sur le NAS.
E2E_LASTFM_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source lastfm 2>/dev/null)"
export E2E_LASTFM_TOKEN
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind lastfm lastfm.scrobble 2>/dev/null
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind lastfm lastfm.track_info 2>/dev/null
E2E_LISTENBRAINZ_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source listenbrainz --silence-threshold "6 hours" --label "ListenBrainz" 2>/dev/null)"
export E2E_LISTENBRAINZ_TOKEN
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind listenbrainz listenbrainz.listen 2>/dev/null
E2E_APPLE_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source apple 2>/dev/null)"
export E2E_APPLE_TOKEN
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind apple apple.play_history_row 2>/dev/null
E2E_GARMIN_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source garmin --silence-threshold "12 hours" 2>/dev/null)"
export E2E_GARMIN_TOKEN
for kind in garmin.daily_summary garmin.sleep garmin.activity garmin.activity_track record.cancel; do
  ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind garmin "$kind" 2>/dev/null
done
E2E_YOUTUBE_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source youtube --silence-threshold "3 days" 2>/dev/null)"
export E2E_YOUTUBE_TOKEN
for kind in youtube.watch youtube.video_info record.cancel; do
  ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind youtube "$kind" 2>/dev/null
done
# Twitch : la source de l'extension Firefox, comme sur le NAS (seuil de 3 jours, libellé posé à la création).
E2E_TWITCH_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source twitch --silence-threshold "3 days" --label "Twitch" 2>/dev/null)"
export E2E_TWITCH_TOKEN
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind twitch twitch.watch 2>/dev/null
# Steam : la source du collecteur, comme sur le NAS (seuil de 6 heures, libellé posé à la création).
E2E_STEAM_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source steam --silence-threshold "6 hours" --label "Steam" 2>/dev/null)"
export E2E_STEAM_TOKEN
for kind in steam.playtime steam.achievement; do
  ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind steam "$kind" 2>/dev/null
done
# GitHub : la source du collecteur, comme sur le NAS (seuil de 6 heures, libellé posé à la création).
E2E_GITHUB_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source github --silence-threshold "6 hours" --label "GitHub" 2>/dev/null)"
export E2E_GITHUB_TOKEN
for kind in github.commit github.pull_request github.review github.issue github.comment; do
  ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind github "$kind" 2>/dev/null
done
# Riot (LoL, TFT) et VALORANT (HenrikDev) : les sources des deux collecteurs, comme sur le NAS (seuil de 2 jours, libellés posés à la création).
E2E_RIOT_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source riot --silence-threshold "2 days" --label "Riot Games (LoL, TFT)" 2>/dev/null)"
export E2E_RIOT_TOKEN
for kind in riot.lol_match riot.tft_match; do
  ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind riot "$kind" 2>/dev/null
done
E2E_VALORANT_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source valorant --silence-threshold "2 days" --label "Valorant (HenrikDev)" 2>/dev/null)"
export E2E_VALORANT_TOKEN
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind valorant valorant.match 2>/dev/null
# La position de l'iPhone : la source d'Overland, comme sur le NAS (seuil de 2 jours, libellé posé à la création).
E2E_IPHONE_TOKEN="$(ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin create-source iphone --silence-threshold "2 days" --label "Position (iPhone)" 2>/dev/null)"
export E2E_IPHONE_TOKEN
for kind in overland.location overland.visit; do
  ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin grant-kind iphone "$kind" 2>/dev/null
done
# Les noms affichés de la page d'état, comme sur le NAS.
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin set-label garmin "Garmin Connect" 2>/dev/null
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin set-label ios "Raccourci café" 2>/dev/null
ADMIN_DATABASE_URL="$(url tracker_admin admin-test)" "$BIN" admin set-label youtube "YouTube" 2>/dev/null

API_PORT="$(free_port)"
# Sans DEV_INSECURE_COOKIE : le cookie est Secure, comme en production.
env -u DEV_INSECURE_COOKIE DATABASE_URL="$(url tracker_app app-test)" LISTEN_ADDR="127.0.0.1:$API_PORT" \
  "$BIN" serve >"$LOG" 2>&1 &
SERVER_PID=$!
for _ in $(seq 50); do
  curl -sf "http://127.0.0.1:$API_PORT/health" >/dev/null && up=1 && break
  sleep 0.2
done
[ -n "${up:-}" ] || { cat "$LOG" >&2; echo "ÉCHEC : le backend n'a pas démarré" >&2; exit 1; }

export E2E_API_URL="http://127.0.0.1:$API_PORT"
# Le conteneur jetable : un test de complétude y simule une source muette, rien d'autre.
export E2E_DB_CONTAINER="$C"
export API_TARGET="$E2E_API_URL"
E2E_WEB_PORT="$(free_port)"
export E2E_WEB_PORT

echo "▶ Playwright"
npx playwright test "$@"

echo "▶ Les logs du backend ne contiennent ni mot de passe ni token"
# Sans l'horodatage : « …:48.853Z » ressemble à la latitude des parcours fictifs.
if sed 's/"timestamp":"[^"]*"//' "$LOG" | grep -qF -e "$E2E_PASSWORD" -e "$E2E_IOS_TOKEN" -e "$E2E_LASTFM_TOKEN" -e "$E2E_LISTENBRAINZ_TOKEN" -e "$E2E_APPLE_TOKEN" -e "$E2E_GARMIN_TOKEN" -e "$E2E_YOUTUBE_TOKEN" -e "$E2E_TWITCH_TOKEN" -e "$E2E_STEAM_TOKEN" -e "$E2E_GITHUB_TOKEN" -e "$E2E_IPHONE_TOKEN" -e "$E2E_RIOT_TOKEN" -e "$E2E_VALORANT_TOKEN" -e "Champion Fictif" -e "Agent Fictif" -e "Carte Fictive" -e "depot-fictif" -e "compteur fictif" -e "bogue fictif" -e "JeuFictif" -e "Jeu Fictif" -e "Succès fictif" -e "StreamFictif" -e "streamfictif" -e "Ville Fictive" -e "Chaîne Fictive" -e "vidéo fictive" -e "Fictif-code" -e "etatFictif" -e "48.85" -e "Artiste Fictif" -e "Titre fictif" -e "Réseau fictif" -e "iphone-fictif"; then
  echo "ÉCHEC : secret dans les logs" >&2
  exit 1
fi
grep -q 'login succeeded' "$LOG"

echo "Captures : $ARTIFACTS/screenshots"
