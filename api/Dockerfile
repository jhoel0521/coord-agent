# Producción: no compila. Descarga el programa que publicó el flujo «servidor» que se lanza a mano (etiqueta `api-v*`).
# Para construir desde el código, `Dockerfile.local`; la etapa final es la misma en los dos.
FROM debian:trixie-slim AS base
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl tzdata \
    && rm -rf /var/lib/apt/lists/*

FROM base AS descarga
# Al publicar una versión se cambian estas dos líneas; el flujo muestra la suma.
ARG COORD_API_VERSION=0.2.0
ARG COORD_API_SHA256=1121e0144de23e9158362e7af45dcbf178da0fbb1238feafb13bff1fd2193b20
RUN set -eu; \
    [ "$(dpkg --print-architecture)" = amd64 ] || { echo "Solo se publica para x86_64. Use Dockerfile.local." >&2; exit 1; }; \
    curl -fsSL --retry 3 -o /coord-api \
        "https://github.com/jhoel0521/coord-agent/releases/download/api-v${COORD_API_VERSION}/coord-api-linux-x86_64"; \
    echo "${COORD_API_SHA256}  /coord-api" | sha256sum -c -; \
    chmod 755 /coord-api

FROM base
COPY --from=descarga /coord-api /usr/local/bin/coord-api
COPY docker/start.sh /app/start.sh
# El volumen nuevo hereda este dueño (uid 33).
RUN mkdir -p /data && chown www-data:www-data /data
# DB_CONNECTION hace falta: sin ella el framework busca PostgreSQL.
# El apagado cabe en el `stop_grace_period` de los compose; la espera de conexiones
# inactivas supera los 2 minutos de Caddy, para que no reuse una ya cerrada.
# Con una PC llena al tope, devolver la memoria al momento y abrir 3 conexiones la baja a la mitad.
ENV APP_ENV=production \
    APP_DEBUG=false \
    APP_BASE_PATH=/app \
    LOG_CHANNEL=stderr \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8080 \
    SERVER_MAX_CONNECTIONS=256 \
    SERVER_SHUTDOWN_TIMEOUT=8 \
    SERVER_IDLE_TIMEOUT=150 \
    MIMALLOC_PURGE_DELAY=0 \
    DB_CONNECTION=sqlite \
    DB_MAX_CONNECTIONS=3 \
    DB_DATABASE=/data/database.sqlite \
    COORD_VAPID_PATH=/data/vapid.json
WORKDIR /app
USER www-data
EXPOSE 8080
ENTRYPOINT ["sh", "/app/start.sh"]
