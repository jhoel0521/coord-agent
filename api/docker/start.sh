#!/bin/sh
set -eu
umask 077
cd /app

# Las claves se crean una sola vez: si cambian, se cierran las sesiones y se pierden los avisos.
# Se escriben aparte y se renombran para que un corte no deje una clave a medias.
if [ ! -s /data/app_key ]; then
    php -r 'echo "base64:", base64_encode(random_bytes(32));' > /data/app_key.tmp
    mv /data/app_key.tmp /data/app_key
fi
APP_KEY="$(cat /data/app_key)"
export APP_KEY

if [ ! -s /data/vapid.json ]; then
    php -r 'require "vendor/autoload.php"; echo json_encode(Minishlink\WebPush\VAPID::createVapidKeys(), JSON_THROW_ON_ERROR);' > /data/vapid.json.tmp
    mv /data/vapid.json.tmp /data/vapid.json
fi

[ -f "$DB_DATABASE" ] || : > "$DB_DATABASE"

php artisan migrate --force
php artisan config:cache
php artisan route:cache

exec frankenphp run --config /app/docker/Caddyfile --adapter caddyfile
