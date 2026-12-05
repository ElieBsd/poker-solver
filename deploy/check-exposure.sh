#!/usr/bin/env bash
# Contrôle d'exposition (Linux, sur le VPS). Affiche OK et sort avec 0 si tout est bon.
# À refaire après chaque changement de configuration. Ne couvre pas : scan depuis l'extérieur
# et essai hors tailnet (voir docs/deploiement.md, étape 4).
set -uo pipefail
fail=0
bad() { echo "ÉCHEC : $*" >&2; fail=1; }

# Chaque sonde échoue fermée : un outil absent ou en échec est un échec, jamais un « OK ».

# 1. Le port 8080 n'écoute que sur la boucle locale.
if ! listening=$(ss -ltnH 2>&1); then
  bad "ss a échoué ou est absent : $listening"
else
  while read -r _ _ _ addr _; do
    case "$addr" in
      127.0.0.1:8080|'[::1]:8080') ;;
      *:8080) bad "port 8080 à l'écoute sur $addr" ;;
    esac
  done <<< "$listening"
fi

# 2. Aucune publication Docker sur toutes les interfaces (conteneurs du projet compose « poker-solver »).
if ! published=$(docker ps --filter label=com.docker.compose.project=poker-solver --format '{{.Names}} {{.Ports}}' 2>&1); then
  bad "docker ps a échoué ou est absent : $published"
elif echo "$published" | grep -E '0\.0\.0\.0|:::|\[::\]' >&2; then
  bad "conteneur publié sur toutes les interfaces (lignes ci-dessus)"
fi

# 3. Funnel inactif.
if ! out=$(tailscale funnel status 2>&1); then
  bad "tailscale funnel status a échoué : $out"
elif echo "$out" | grep -qiE 'Funnel on|\(Funnel'; then
  bad "Funnel actif : $out"
fi

[ "$fail" -eq 0 ] && echo OK
exit "$fail"
