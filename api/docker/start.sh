#!/bin/sh
set -eu
umask 077
cd /app
# Todo sale por la salida de error.
exec >&2

# Al pasar de PHP a Rust queda una copia de todo, hecha una sola vez y antes de tocar nada.
if [ ! -e /data/.rust ]; then
    if [ -s "$DB_DATABASE" ]; then
        rm -rf /data/antes-de-rust.tmp
        mkdir /data/antes-de-rust.tmp
        for archivo in "$DB_DATABASE" "$DB_DATABASE-wal" /data/app_key "$COORD_VAPID_PATH"; do
            [ ! -f "$archivo" ] || cp -p "$archivo" /data/antes-de-rust.tmp/
        done
        mv /data/antes-de-rust.tmp /data/antes-de-rust
        echo "coord: copia de la base en /data/antes-de-rust"
    fi
    : > /data/.rust
fi

# Lo mismo antes de que la 0.4.0 agregue el historial de los chats. No se reemplaza nunca.
if [ ! -e /data/.chats ]; then
    if [ -s "$DB_DATABASE" ]; then
        rm -rf /data/antes-de-los-chats.tmp
        mkdir /data/antes-de-los-chats.tmp
        for archivo in "$DB_DATABASE" "$DB_DATABASE-wal"; do
            [ ! -f "$archivo" ] || cp -p "$archivo" /data/antes-de-los-chats.tmp/
        done
        rm -rf /data/antes-de-los-chats
        mv /data/antes-de-los-chats.tmp /data/antes-de-los-chats
        echo "coord: copia de la base en /data/antes-de-los-chats"
    fi
    : > /data/.chats
fi

# Con cada programa nuevo, y antes de que cambie las tablas, queda una copia. Se guarda solo la última.
programa="$(sha256sum "$(command -v coord-api)" | cut -c1-16)"
if [ "$(cat /data/.programa 2>/dev/null || true)" != "$programa" ]; then
    if [ -s "$DB_DATABASE" ]; then
        rm -rf /data/copia-previa.tmp
        mkdir /data/copia-previa.tmp
        for archivo in "$DB_DATABASE" "$DB_DATABASE-wal"; do
            [ ! -f "$archivo" ] || cp -p "$archivo" /data/copia-previa.tmp/
        done
        rm -rf /data/copia-previa
        mv /data/copia-previa.tmp /data/copia-previa
        echo "coord: copia de la base en /data/copia-previa"
    fi
    echo "$programa" > /data/.programa
fi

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
