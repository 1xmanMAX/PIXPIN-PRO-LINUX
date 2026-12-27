#!/bin/bash
# Dos PinDesk en dos equipos de mentira (dos espacios de red unidos por un
# cable virtual) que se encuentran SOLOS: el primero crea un grupo con el
# raton, el segundo escribe el codigo, y una captura y una tarea pasan de uno
# a otro. Mide tambien la CPU en reposo con el grupo hecho.
#
# Necesita root (ip netns) y: Xvfb xdotool imagemagick iproute2.
#
# Uso: BIN=target/debug/pindesk apps/pindesk-linux/pruebas/sincronizar_dos_equipos.sh [salida]
set -u
BIN=$(realpath "${BIN:-target/release/pindesk}")
SALIDA=$(realpath -m "${1:-target/prueba-sincro}")
rm -rf "$SALIDA"; mkdir -p "$SALIDA"; cd "$SALIDA"
unset WAYLAND_DISPLAY XDG_DATA_HOME XDG_CONFIG_HOME DBUS_SESSION_BUS_ADDRESS
export XDG_SESSION_TYPE=x11 DISPLAY=:78
fallos=0
mal() { echo "FALLO: $*"; fallos=$((fallos + 1)); }

Xvfb :78 -screen 0 1200x800x24 >/dev/null 2>&1 & XV=$!
fin() {
    en a "$BIN" salir 2>/dev/null; en b "$BIN" salir 2>/dev/null
    kill $XV 2>/dev/null
    ip netns del pda 2>/dev/null; ip netns del pdb 2>/dev/null
}
en() { local e=$1; shift; ip netns exec "pd$e" env HOME="$SALIDA/$e" XDG_RUNTIME_DIR="$SALIDA/$e/run" "$@"; }
trap fin EXIT
ip netns add pda; ip netns add pdb
ip link add va netns pda type veth peer name vb netns pdb
n=1
for e in a b; do
    ip -n pd$e addr add 192.168.77.$n/24 broadcast + dev v$e
    ip -n pd$e link set v$e up; ip -n pd$e link set lo up
    ip -n pd$e route add default dev v$e
    mkdir -p $e/run $e/.local/share/PinDesk/capturas; chmod 700 $e/run
    n=$((n + 1))
done
datos() { echo "$SALIDA/$1/.local/share/PinDesk"; }
convert -size 300x200 xc:'#ff5500' "$(datos a)/capturas/captura-20261201-101500.png"
sleep 1
for e in a b; do en $e "$BIN" --bandeja >$e.txt 2>&1 & done
sleep 2

ventana() { xdotool search --onlyvisible --name "$1" 2>/dev/null | head -1; }
# Espera hasta $2 segundos a que se cumpla $1.
hasta() { local i; for ((i = 0; i < $2 * 5; i++)); do eval "$1" >/dev/null 2>&1 && return 0; sleep 0.2; done; return 1; }

# 1. A crea el grupo con el boton.
en a "$BIN" sincronizar; hasta 'ventana Sincronizar' 5 || mal "no salió la ventana de A"
A=$(ventana Sincronizar); xdotool windowmove $A 0 0; sleep 0.5
import -window root 1-sin-grupo.png
# «Crear un grupo» es el boton de mas abajo.
for y in 388 400 376 412 424 364; do
    xdotool mousemove 90 $y click 1; sleep 0.3
    grep -q '"codigo": *"' "$(datos a)/sincro/identidad.json" && break
done
CODIGO=$(sed -n 's/.*"codigo": *"\([A-Z0-9]*\)".*/\1/p' "$(datos a)/sincro/identidad.json" | head -1)
[ -n "$CODIGO" ] || mal "no se creó el grupo"
sleep 0.5; import -window $A 2-con-grupo.png

# 2. B escribe el codigo y se encuentran sin decir ninguna direccion.
en b "$BIN" sincronizar; sleep 1.5
for v in $(xdotool search --onlyvisible --name Sincronizar); do [ "$v" != "$A" ] && B=$v; done
xdotool windowmove $B 600 0 windowfocus $B; sleep 0.3
xdotool type --window $B "$CODIGO"; xdotool key --window $B Return
inicio=$(date +%s%N)
sleep 0.4; import -window $B 3-buscando.png
hasta 'grep -q "\"codigo\": *\"$CODIGO\"" "$(datos b)/sincro/identidad.json"' 25 || mal "B no encontró a A solo"
echo "encontrarse y unirse: $((($(date +%s%N) - inicio) / 1000000)) ms"
hasta '[ -s "$(datos b)/capturas/captura-20261201-101500.png" ]' 20 || mal "la captura no llegó a B"
echo "con la captura: $((($(date +%s%N) - inicio) / 1000000)) ms"
sleep 2; import -window root 4-juntos.png

# 3. Una tarea apuntada en B llega sola a A.
sleep 3
en b "$BIN" funcion tareas; hasta 'ventana Tareas' 5; T=$(ventana Tareas)
xdotool windowfocus $T; sleep 0.3
xdotool type --window $T "comprar cemento"; xdotool key --window $T Return
inicio=$(date +%s%N)
hasta 'grep -rq "comprar cemento" "$(datos b)/proyectos"' 3 || mal "no se apuntó la tarea en B"
hasta 'grep -rq "comprar cemento" "$(datos a)/proyectos"' 20 || mal "la tarea no llegó sola a A"
echo "la tarea: $((($(date +%s%N) - inicio) / 1000000)) ms"
sleep 1; import -window root 5-tarea.png

# 4. En reposo, con el grupo hecho y las ventanas cerradas, casi nada de CPU.
for v in $T $A $B; do xdotool windowquit $v 2>/dev/null; done
sleep 22
for e in a b; do
    P=$(for p in $(pgrep -x pindesk); do grep -qz "HOME=$SALIDA/$e\$" /proc/$p/environ && echo $p; done | head -1)
    [ -n "$P" ] || { mal "$e se cerró"; continue; }
    antes=$(awk '{print $14+$15}' /proc/$P/stat); sleep 6
    despues=$(awk '{print $14+$15}' /proc/$P/stat)
    echo "reposo $e: $((despues - antes)) ticks en 6 s, $(awk '/VmRSS/ {print int($2/1024)}' /proc/$P/status) MB"
    [ $((despues - antes)) -le 3 ] || mal "$e gasta CPU en reposo"
done
if [ $fallos = 0 ]; then echo "dos equipos: todo bien (fotos en $SALIDA)"; else echo "dos equipos: $fallos fallos"; cat a.txt b.txt; fi
exit $fallos
