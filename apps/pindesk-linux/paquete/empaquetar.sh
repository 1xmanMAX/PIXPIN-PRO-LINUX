#!/bin/sh
# La entrega de PinDesk para Linux, en `target/entrega-linux/`:
#
#   pindesk-linux-<version>-<arquitectura>.tar.gz  binario + instalar.sh (sin sudo)
#   pindesk_<version>_<arquitectura>.deb           Debian, Ubuntu, Mint, Pop!_OS...
#                                                  (si esta cargo-deb; la CI lo pone)
#
# Uso: apps/pindesk-linux/paquete/empaquetar.sh   (desde cualquier carpeta)
set -eu
aqui=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
raiz=$(CDPATH= cd -- "$aqui/../../.." && pwd)
cd "$raiz"

cargo build --release --locked -p pindesk-linux
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arq=$(uname -m)
salida="$raiz/target/entrega-linux"
nombre="pindesk-linux-$version-$arq"
rm -rf "${salida:?}/$nombre"
mkdir -p "$salida/$nombre"
cp target/release/pindesk "$salida/$nombre/"
cp "$aqui/pindesk.desktop" "$aqui/instalar.sh" "$salida/$nombre/"
cp herramientas/logo/pindesk-logo.svg "$salida/$nombre/pindesk.svg"
cat > "$salida/$nombre/LEEME.txt" <<TXT
PinDesk $version para Linux

Instalar (sin sudo, en tu carpeta):   ./instalar.sh
En GNOME con Wayland, con atajo:      ./instalar.sh --atajo-gnome
Quitar:                               ./instalar.sh --desinstalar
Ayuda de la orden:                    pindesk --help
TXT
tar -C "$salida" -czf "$salida/$nombre.tar.gz" "$nombre"
echo "$salida/$nombre.tar.gz"

if cargo deb --version >/dev/null 2>&1; then
    cargo deb -p pindesk-linux --no-build --output "$salida/"
else
    echo "(sin cargo-deb no sale el .deb; la CI de Linux lo saca)"
fi
