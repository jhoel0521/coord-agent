#!/bin/sh
set -eu
umask 077
cd /app
# Todo sale por la salida de error.
exec >&2

# Las claves se crean una sola vez: si cambian, se cierran las sesiones y se pierden los avisos.
if [ ! -s /data/app_key ] || [ ! -s "$COORD_VAPID_PATH" ]; then
    coord-api coord:keys
fi
if [ ! -s /data/app_key ] || [ ! -s "$COORD_VAPID_PATH" ]; then
    echo "coord: faltan las claves en /data" >&2
    exit 1
fi
APP_KEY="$(cat /data/app_key)"
export APP_KEY

[ -f "$DB_DATABASE" ] || : > "$DB_DATABASE"

coord-api migrate --force

# `exec`: el servidor queda como proceso 1 y recibe la señal de apagado.
exec coord-api
