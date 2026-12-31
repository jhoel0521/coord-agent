#!/bin/sh
# Instala coord en ~/.coord/bin (Linux).
set -eu

VERSION="v0.4.0"
BASE="https://github.com/jhoel0521/coord-agent/releases/download/$VERSION"
ASSET="coord-linux-x86_64"

fail() {
    echo "No se instaló: $1" >&2
    exit 1
}

fetch() {
    curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/$1" "$BASE/$1" ||
        fail "no se pudo descargar $1. Revise su conexión y vuelva a intentarlo."
}

# Todo va en una función: si la descarga de este archivo se corta, no se ejecuta a medias.
main() {
    if [ "$(uname -s)" = "Darwin" ]; then
        fail "todavía no hay una versión de coord para Mac. Puede compilarla con Rust; vea el README."
    fi
    [ "$(uname -s)" = "Linux" ] && [ "$(uname -m)" = "x86_64" ] ||
        fail "este instalador es para Linux x86_64 y esta PC es $(uname -s) $(uname -m). En Windows use install.ps1."
    command -v curl >/dev/null 2>&1 || fail "falta curl. Instálelo y vuelva a intentarlo."
    command -v sha256sum >/dev/null 2>&1 || fail "falta sha256sum. Instálelo y vuelva a intentarlo."

    tmp="$(mktemp -d)"
    new=""
    trap 'rm -rf "$tmp" ${new:+"$new"}' EXIT
    trap 'exit 1' HUP INT TERM

    fetch "$ASSET"
    fetch SHA256SUMS
    expected="$(awk -v name="$ASSET" '$2 == name || $2 == "*" name { print $1 }' "$tmp/SHA256SUMS")"
    actual="$(sha256sum "$tmp/$ASSET" | awk '{ print $1 }')"
    [ -n "$expected" ] && [ "$expected" = "$actual" ] ||
        fail "el archivo descargado no coincide con su suma de comprobación. Vuelva a intentarlo más tarde."

    bin="$HOME/.coord/bin"
    mkdir -p "$bin"
    chmod 700 "$HOME/.coord"
    # Primero al lado y después se renombra: un corte nunca deja un coord a medias.
    new="$bin/.coord.$$"
    cp "$tmp/$ASSET" "$new" && chmod 755 "$new" && mv -f "$new" "$bin/coord" ||
        fail "no se pudo escribir en $bin. Revise el espacio libre y vuelva a intentarlo."
    if ! "$bin/coord" skill install; then
        echo "coord quedó en $bin, pero no se pudo copiar la skill. Corra: $bin/coord skill install" >&2
        exit 1
    fi
    # Solo si estaba activo; sin servicios de usuario no hace nada.
    systemctl --user try-restart coord-monitor.service >/dev/null 2>&1 || true
    echo "Listo: coord quedó en $bin/coord"
}

main
