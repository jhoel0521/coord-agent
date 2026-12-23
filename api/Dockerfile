FROM dunglas/frankenphp:1.14.2-php8.4.29-bookworm AS base
# Sin bcmath, web-push lanza un aviso que Laravel convierte en error.
RUN install-php-extensions bcmath

FROM base AS build
RUN install-php-extensions zip
COPY --from=composer:2.11.4 /usr/bin/composer /usr/local/bin/composer
ENV COMPOSER_ALLOW_SUPERUSER=1
WORKDIR /app
COPY composer.json composer.lock ./
RUN composer install --no-dev --no-interaction --no-progress --prefer-dist --no-scripts --no-autoloader
COPY . .
RUN mkdir -p bootstrap/cache && composer dump-autoload --no-dev --optimize --no-interaction

FROM base
RUN cp "$PHP_INI_DIR/php.ini-production" "$PHP_INI_DIR/php.ini"
COPY docker/php.ini "$PHP_INI_DIR/conf.d/zz-coord.ini"
WORKDIR /app
COPY --from=build /app /app
# El volumen nuevo hereda este dueño.
RUN rm -rf /data/caddy && mkdir -p /data storage/framework/cache/data storage/framework/sessions storage/framework/views storage/logs bootstrap/cache \
    && chown -R www-data:www-data /data storage bootstrap/cache
# Los archivos de Caddy van a /tmp: /data es de la aplicación.
ENV XDG_CONFIG_HOME=/tmp/caddy/config \
    XDG_DATA_HOME=/tmp/caddy/data \
    APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    DB_DATABASE=/data/database.sqlite \
    COORD_VAPID_PATH=/data/vapid.json
USER www-data
EXPOSE 8080
ENTRYPOINT ["sh", "/app/docker/start.sh"]
