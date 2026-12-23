#!/bin/sh
# Instala coord en ~/.coord/bin (Linux).
set -eu

VERSION="v0.1.0"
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
    [ "$(uname -s)" = "Linux" ] && [ "$(uname -m)" = "x86_64" ] ||
        fail "este instalador es para Linux de 64 bits. En Windows use install.ps1."
    command -v curl >/dev/null 2>&1 || fail "falta curl. Instálelo y vuelva a intentarlo."
    command -v sha256sum >/dev/null 2>&1 || fail "falta sha256sum. Instálelo y vuelva a intentarlo."

    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT

    fetch "$ASSET"
    fetch SHA256SUMS
    expected="$(awk -v name="$ASSET" '$2 == name || $2 == "*" name { print $1 }' "$tmp/SHA256SUMS")"
    actual="$(sha256sum "$tmp/$ASSET" | awk '{ print $1 }')"
    [ -n "$expected" ] && [ "$expected" = "$actual" ] ||
        fail "el archivo descargado no coincide con su suma de comprobación. Vuelva a intentarlo más tarde."

    bin="$HOME/.coord/bin"
    mkdir -p "$bin"
    chmod 700 "$HOME/.coord"
    chmod 755 "$tmp/$ASSET"
    mv -f "$tmp/$ASSET" "$bin/coord"
    if ! "$bin/coord" skill install; then
        echo "coord quedó en $bin, pero no se pudo copiar la skill. Corra: $bin/coord skill install" >&2
        exit 1
    fi
    echo "Listo: coord quedó en $bin/coord"
}

main
