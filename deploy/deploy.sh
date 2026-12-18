#!/usr/bin/env bash
# Met à jour le serveur DBB : construit l'image d'une version publiée, puis relance.
# Sur le serveur :  /srv/dbb/deploy.sh v0.3.0
set -euo pipefail

tag="${1:?Usage : deploy.sh <version, par exemple v0.3.0>}"
cd /srv/dbb
release="releases/$(date +%Y%m%d-%H%M%S)-$tag"
git clone --quiet --depth 1 --branch "$tag" https://github.com/ThomasDlv0/dbb-rs.git "$release"
docker build --quiet -f "$release/crates/dbb-server/Dockerfile" -t "dbb-server:$tag" "$release"
# Dossier des fichiers joints, pour l'utilisateur de l'image (voir le Dockerfile).
sudo install -d -m 750 -o 10001 -g 10001 data/files
# La composition suit la version ; l'ancienne est gardée à côté.
if ! cmp -s "$release/deploy/compose.yaml" compose.yaml; then
  cp compose.yaml compose.yaml.precedent
  cp "$release/deploy/compose.yaml" compose.yaml
fi
sed -i "s|^DBB_IMAGE=.*|DBB_IMAGE=dbb-server:$tag|" .env
docker compose config --quiet
docker compose up -d
# On garde les trois dernières versions du code.
ls -1dt releases/*/ | tail -n +4 | xargs -r rm -rf
docker compose ps
