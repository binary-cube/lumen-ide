#!/usr/bin/env bash
# Deploys the store: builds the storefront, then sends the release to the server.
set -euo pipefail

readonly HOST="${DEPLOY_HOST:-store.example.com}"
release=$(date +%Y%m%d%H%M)

build() {
    npm ci --silent && npm run build
    composer install --no-dev --optimize-autoloader
}

build
rsync -az --delete --exclude-from=.gitignore ./ "deploy@$HOST:/srv/store/$release/"

case "${1:-}" in
    --dry-run) echo "Sent, not switched: $release" ;;
    *) ssh "deploy@$HOST" "ln -sfn /srv/store/$release /srv/store/current" ;;
esac
