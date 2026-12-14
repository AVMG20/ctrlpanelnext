#!/bin/sh
# Prepares /data, migrates and seeds, then runs the queue worker and scheduler next to the server.
set -e

export SERVER_PORT="${PORT:-8000}"
mkdir -p /data/storage/app/servers /data/storage/app/backups /data/storage/framework /data/storage/logs

./ctrlpanel migrate --force
./ctrlpanel db:seed --force

# Restart the worker and scheduler if they ever stop; the server is the container's main process.
(while true; do ./ctrlpanel queue:work || true; sleep 2; done) &
(while true; do ./ctrlpanel schedule:work || true; sleep 2; done) &

exec ./ctrlpanel
