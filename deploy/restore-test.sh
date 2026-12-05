#!/usr/bin/env bash
# Restaure la réplique Litestream dans un fichier temporaire, contrôle son intégrité et compare
# le nombre de mains avec la production. Sort avec un code non nul à la moindre différence.
# À lancer depuis le VPS (ou n'importe où avec Docker Compose) ; utilise le .env de ce dossier.
# COMPOSE : commande compose (défaut « docker compose »).
set -euo pipefail
cd "$(dirname "$0")"
read -r -a COMPOSE <<< "${COMPOSE:-docker compose}"
tmp=$(mktemp -d)
# Le conteneur litestream tourne en root et écrit des fichiers root dans $tmp (mode 700, accessible à root
# seulement) : le nettoyage passe donc par le conteneur, puis le dossier vide est supprimé.
cleanup() {
  "${COMPOSE[@]}" run --rm --no-deps -T -v "$tmp:/restore" --entrypoint sh litestream -c 'rm -rf /restore/* /restore/.[!.]*' >/dev/null 2>&1 || true
  rmdir "$tmp" 2>/dev/null || true
}
trap cleanup EXIT

run() { "${COMPOSE[@]}" run --rm --no-deps -T -v "$tmp:/restore" --entrypoint "$1" litestream "${@:2}"; }

run litestream restore -config /etc/litestream.yml -o /restore/restored.db /data/app.db

integrity=$(run sqlite3 /restore/restored.db "PRAGMA integrity_check")
echo "integrity_check: $integrity"
[ "$integrity" = "ok" ] || { echo "ÉCHEC : intégrité" >&2; exit 1; }

restored=$(run sqlite3 -readonly /restore/restored.db "SELECT count(*) FROM hands")
prod=$(run sqlite3 -readonly /data/app.db "SELECT count(*) FROM hands")
echo "hands: $restored = $prod"
[ "$restored" = "$prod" ] || { echo "ÉCHEC : le nombre de mains diffère (réessayer après quelques secondes si une main vient d'être saisie)" >&2; exit 1; }
echo OK
