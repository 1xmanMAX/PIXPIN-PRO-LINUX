#!/bin/bash
# Prueba de punta a punta de PinDesk para Linux en un X11 virtual (Xvfb):
# arranca la app, pinea una imagen, elige una zona con el raton y la
# guarda, la copia (y se comprueba lo copiado con xclip), copia el color,
# saca un pin de una zona y mide la CPU en reposo. Deja las fotos de cada
# paso en la carpeta de salida para mirarlas.
#
# Necesita: Xvfb xdotool xclip imagemagick dbus (paquetes de Debian/Ubuntu:
# xvfb xdotool xclip imagemagick dbus libxkbcommon-x11-0).
#
# Uso: BIN=target/release/pindesk apps/pindesk-linux/pruebas/punta_a_punta.sh [salida]
set -u
BIN=$(realpath "${BIN:-target/release/pindesk}")
SALIDA=$(realpath -m "${1:-target/prueba-linux}")
rm -rf "$SALIDA"; mkdir -p "$SALIDA"; cd "$SALIDA"
export HOME=$SALIDA/home XDG_RUNTIME_DIR=$SALIDA/run XDG_SESSION_TYPE=x11
unset WAYLAND_DISPLAY XDG_DATA_HOME XDG_CONFIG_HOME
mkdir -p "$HOME" "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
fallos=0
mal() { echo "FALLO: $*"; fallos=$((fallos + 1)); }

Xvfb :77 -screen 0 1280x800x24 >/dev/null 2>&1 & XV=$!
trap 'kill $XV 2>/dev/null' EXIT
sleep 1; export DISPLAY=:77
convert -size 1280x800 gradient:'#2a6-#036' fondo.png
convert -size 300x200 xc:'#ff5500' pin.png
"$BIN" pinear fondo.png 2>/dev/null & sleep 0.1   # sin app: la arranca con la orden
sleep 2
"$BIN" pinear pin.png; sleep 1
"$BIN" --version >/dev/null || mal "--version"

# 1. Elegir una zona y guardarla (Ctrl+S).
"$BIN" capturar; sleep 1.5
xdotool mousemove 200 300 mousedown 1 mousemove 400 400 mousemove 700 520 mouseup 1; sleep 0.5
import -window root 1-zona.png
xdotool key ctrl+s; sleep 1
n=$(ls home/.local/share/PinDesk/capturas/captura-*.png 2>/dev/null | wc -l)
[ "$n" = 1 ] || mal "la galeria tiene $n capturas en vez de 1"
g=$(ls home/.local/share/PinDesk/capturas/captura-*.png 2>/dev/null | head -1)
[ -n "$g" ] && [ "$(identify -format %wx%h "$g")" = 500x220 ] || mal "la captura guardada no mide 500x220"

# 2. Con el atajo (Ctrl+Alt+X), copiar una zona con Intro.
xdotool key ctrl+alt+x; sleep 1.5
xdotool mousemove 10 10 mousedown 1 mousemove 110 60 mouseup 1; sleep 0.3
xdotool key Return; sleep 0.8
xclip -selection clipboard -t image/png -o > copiado.png 2>/dev/null
[ "$(identify -format %wx%h copiado.png 2>/dev/null)" = 100x50 ] || mal "lo copiado no es una imagen de 100x50"

# 3. El color bajo el raton (C).
"$BIN" capturar; sleep 1.5; xdotool mousemove 640 310; sleep 0.3
import -window root 2-lupa.png
xdotool key c; sleep 0.5
color=$(xclip -selection clipboard -o 2>/dev/null)
[[ "$color" =~ ^#[0-9A-F]{6}$ ]] || mal "el color copiado es «$color»"

# 4. Pinear una zona (Ctrl+P): el pin nace donde estaba la zona.
"$BIN" capturar; sleep 1.5
xdotool mousemove 100 100 mousedown 1 mousemove 300 250 mouseup 1; sleep 0.3
xdotool key ctrl+p; sleep 1
import -window root 3-pin.png
for w in $(xdotool search --name PinDesk 2>/dev/null); do xdotool getwindowname "$w"; xdotool getwindowgeometry "$w"; done > ventanas.txt
grep -q "Position: 100,100" ventanas.txt || mal "no hay un pin en 100,100"

# 5. Pantalla entera al portapapeles.
"$BIN" copiar-pantalla; sleep 1.5
[ "$(xclip -selection clipboard -t image/png -o 2>/dev/null | identify -format %wx%h - 2>/dev/null)" = 1280x800 ] \
    || mal "copiar-pantalla no dejo la pantalla en el portapapeles"

# 6. En reposo no gasta CPU.
PID=$(pgrep -x pindesk | head -1)
sleep 2
antes=$(awk '{print $14+$15}' /proc/$PID/stat)
sleep 5
despues=$(awk '{print $14+$15}' /proc/$PID/stat)
rss=$(awk '/VmRSS/ {print $2}' /proc/$PID/status)
echo "reposo: $((despues - antes)) ticks de CPU en 5 s, $((rss / 1024)) MB de RAM con 3 pines"
[ $((despues - antes)) -le 1 ] || mal "en reposo gasta CPU ($((despues - antes)) ticks en 5 s)"

"$BIN" salir; sleep 1
pgrep -x pindesk >/dev/null && mal "«pindesk salir» no la cerro"
[ -e "$XDG_RUNTIME_DIR/pindesk.sock" ] && mal "quedo el enchufe de la instancia"

if [ $fallos = 0 ]; then echo "punta a punta: todo bien (fotos en $SALIDA)"; else echo "punta a punta: $fallos fallos"; fi
exit $fallos
