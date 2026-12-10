#!/bin/sh
# Instala PinDesk para Linux en la carpeta del usuario, sin sudo:
#
#   ~/.local/bin/pindesk                                   el programa
#   ~/.local/share/applications/pindesk.desktop            el menu y «Abrir con»
#   ~/.local/share/icons/hicolor/scalable/apps/pindesk.svg el icono
#   ~/.config/autostart/pindesk.desktop                    arrancar al entrar
#
# Uso (desde el .tar.gz de la entrega, o desde el repositorio tras
# `cargo build --release -p pindesk-linux`):
#
#   ./instalar.sh                    instala y arranca
#   ./instalar.sh --sin-autoarranque no la abre sola al entrar en la sesion
#   ./instalar.sh --atajo-gnome      ademas pone Ctrl+Alt+X en GNOME (Wayland)
#   ./instalar.sh --desinstalar      lo quita todo (tus capturas se quedan)
set -eu

aqui=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"
datos="${XDG_DATA_HOME:-$HOME/.local/share}"
config="${XDG_CONFIG_HOME:-$HOME/.config}"
apps="$datos/applications"
iconos="$datos/icons/hicolor/scalable/apps"
auto="$config/autostart"

autoarranque=1
atajo_gnome=0
for a in "$@"; do
    case "$a" in
        --sin-autoarranque) autoarranque=0 ;;
        --atajo-gnome) atajo_gnome=1 ;;
        --desinstalar)
            "$bin_dir/pindesk" salir 2>/dev/null || true
            rm -f "$bin_dir/pindesk" "$apps/pindesk.desktop" "$iconos/pindesk.svg" "$auto/pindesk.desktop"
            echo "PinDesk desinstalado. Tus datos siguen en $datos/PinDesk."
            exit 0 ;;
        -h|--help) sed -n '2,18p' "$0"; exit 0 ;;
        *) echo "opcion desconocida: $a" >&2; exit 2 ;;
    esac
done

# El programa: junto al script (entrega) o el del repositorio.
binario=""
for c in "$aqui/pindesk" "$aqui/../../../target/release/pindesk"; do
    if [ -x "$c" ]; then binario="$c"; break; fi
done
if [ -z "$binario" ]; then
    echo "No encuentro el programa. Compílalo con: cargo build --release -p pindesk-linux" >&2
    exit 1
fi
icono=""
for c in "$aqui/pindesk.svg" "$aqui/../../../herramientas/logo/pindesk-logo.svg"; do
    if [ -f "$c" ]; then icono="$c"; break; fi
done

# Lo que se carga al vuelo y no se ve al compilar: avisar si falta.
falta=""
for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb.so.1 libwayland-client.so.0; do
    if ! ldconfig -p 2>/dev/null | grep -q "$lib"; then falta="$falta $lib"; fi
done
if [ -n "$falta" ]; then
    echo "Aviso: faltan bibliotecas del sistema:$falta"
    echo "  Debian/Ubuntu: sudo apt install libxkbcommon-x11-0 libxkbcommon0 libxcb1 libwayland-client0"
    echo "  Fedora:        sudo dnf install libxkbcommon-x11 libxkbcommon libxcb libwayland-client"
    echo "  Arch:          sudo pacman -S libxkbcommon-x11 libxkbcommon libxcb wayland"
fi

mkdir -p "$bin_dir" "$apps" "$iconos"
"$bin_dir/pindesk" salir 2>/dev/null || true
install -m 755 "$binario" "$bin_dir/pindesk.nuevo"
mv -f "$bin_dir/pindesk.nuevo" "$bin_dir/pindesk"
[ -n "$icono" ] && install -m 644 "$icono" "$iconos/pindesk.svg"
sed "s|^Exec=pindesk|Exec=$bin_dir/pindesk|" "$aqui/pindesk.desktop" > "$apps/pindesk.desktop"
if [ "$autoarranque" = 1 ]; then
    mkdir -p "$auto"
    sed -e "s|^Exec=pindesk.*|Exec=$bin_dir/pindesk --bandeja|" -e '/^Actions=/d' -e '/^\[Desktop Action/,$d' \
        "$aqui/pindesk.desktop" > "$auto/pindesk.desktop"
    echo "X-GNOME-Autostart-enabled=true" >> "$auto/pindesk.desktop"
fi
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$datos/icons/hicolor" 2>/dev/null || true

# GNOME no deja a las apps poner atajos globales en Wayland: se pone uno del
# propio GNOME que llama a `pindesk capturar`. Solo si se pide.
if [ "$atajo_gnome" = 1 ]; then
    if command -v gsettings >/dev/null; then
        base=org.gnome.settings-daemon.plugins.media-keys
        ruta=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/pindesk/
        actuales=$(gsettings get $base custom-keybindings)
        case "$actuales" in
            *"$ruta"*) ;;
            "@as []"|"[]") gsettings set $base custom-keybindings "['$ruta']" ;;
            *) gsettings set $base custom-keybindings "$(echo "$actuales" | sed "s|]$|, '$ruta']|")" ;;
        esac
        esquema="$base.custom-keybinding:$ruta"
        gsettings set "$esquema" name "PinDesk: capturar"
        gsettings set "$esquema" command "$bin_dir/pindesk capturar"
        gsettings set "$esquema" binding "<Control><Alt>x"
        echo "Atajo de GNOME: Ctrl+Alt+X → pindesk capturar"
    else
        echo "Aviso: sin gsettings no se puede poner el atajo de GNOME." >&2
    fi
fi

case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) echo "Aviso: $bin_dir no está en tu PATH; añádelo para usar «pindesk» en la terminal." ;;
esac

echo "PinDesk instalado en $bin_dir/pindesk"
if [ "${XDG_SESSION_TYPE:-}" = wayland ] && [ "$atajo_gnome" = 0 ]; then
    echo "Wayland: pon un atajo de teclado en los ajustes de tu escritorio con la orden «pindesk capturar»"
    echo "         (en GNOME lo hace por ti: ./instalar.sh --atajo-gnome)."
fi
# Arranca ya, suelta de la terminal.
if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
    nohup "$bin_dir/pindesk" >/dev/null 2>&1 &
fi
