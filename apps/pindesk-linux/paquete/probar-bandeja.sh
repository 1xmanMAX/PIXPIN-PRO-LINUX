# Prueba de la bandeja de PinDesk con un vigia de mentira (examples/vigia_bandeja.rs).
# Uso: dbus-run-session -- bash probar-bandeja.sh  (tras compilar pindesk y el ejemplo en release)
RAIZ=$(cd "$(dirname "$0")/../../.." && pwd); OBJ=${CARGO_TARGET_DIR:-$RAIZ/target}
cd "$(mktemp -d)" || exit 1
mkdir -p bin; printf '#!/bin/sh\necho "$@" > %s/xdg-open.txt\n' "$PWD" > bin/xdg-open; chmod +x bin/xdg-open
export DISPLAY=:79 HOME=$PWD/home2 XDG_RUNTIME_DIR=$PWD/run XDG_DATA_HOME=$PWD/home2/.local/share
rm -rf home2 xdg-open.txt; mkdir -p home2; mkdir -p -m 700 run
Xvfb :79 -screen 0 1280x800x24 >/dev/null 2>&1 & XP=$!; sleep 1; openbox >/dev/null 2>&1 & WMP=$!
V=${V:-$OBJ/release/examples/vigia_bandeja}
$V > vigia.log 2>&1 & VP=$!; sleep 0.5
B=${B:-$OBJ/release/pindesk}; PATH=$PWD/bin:$PATH $B --bandeja >ban.log 2>&1 & AP=$!; sleep 1.5
OK=0; MAL=0
comprobar() { if eval "$2"; then echo "OK   $1"; OK=$((OK+1)); else echo "FALLA $1"; MAL=$((MAL+1)); fi; }
esperar() { for i in $(seq 1 40); do eval "$1" && return 0; sleep 0.1; done; return 1; }
pins() { xdotool search --name 'PinDesk.*pin$' 2>/dev/null | wc -l; }
sels() { xdotool search --name 'PinDesk.*captura$' 2>/dev/null | wc -l; }
SVC=$(grep ITEM vigia.log | head -1 | awk '{print $3}')
comprobar "el icono se registra en la bandeja" "[ -n '$SVC' ]"
comprobar "tooltip con el atajo" "gdbus call --session --dest $SVC --object-path /StatusNotifierItem --method org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierItem ToolTip | grep -q 'Capturar: Ctrl+Alt+X'"
MENU=$(gdbus call --session --dest $SVC --object-path /MenuBar --method com.canonical.dbusmenu.GetLayout -- 0 -1 '@as []')
echo "$MENU" | grep -o "'label': <'[^']*'>" 
id_de() { echo "$MENU" | grep -oP "\(\K[0-9]+(?=, \{[^}]*'label': <'$1)" | head -1; }
clic() { gdbus call --session --dest $SVC --object-path /MenuBar --method com.canonical.dbusmenu.Event -- "$1" clicked '<"">' 0 >/dev/null; }
gdbus call --session --dest $SVC --object-path /StatusNotifierItem --method org.kde.StatusNotifierItem.Activate -- 10 10 >/dev/null
comprobar "clic en el icono abre el panel" "esperar '[ \$(xdotool search --name \"PinDesk.*panel\$\" | wc -l) = 1 ]'"
xdotool key Escape; sleep 0.5
clic $(id_de Capturar); comprobar "menu: Capturar" "esperar '[ \$(sels) = 1 ]'"; xdotool key Escape; sleep 0.5
echo -n x | xclip -selection clipboard -i
clic $(id_de Copiar); sleep 1.5; comprobar "menu: Copiar la pantalla entera" "timeout 3 xclip -selection clipboard -t TARGETS -o | grep -q image/png"
clic $(id_de Pinear); comprobar "menu: Pinear el portapapeles" "esperar '[ \$(pins) = 1 ]'"
W=$(xdotool search --name 'PinDesk.*pin$'|head -1); comprobar "  con la pantalla copiada (1024x640, cabe al 80%)" "xdotool getwindowgeometry $W | grep -q 'Geometry: 1024x640'"
xdotool key Escape; sleep 0.4
clic $(id_de "Abrir PinDesk"); comprobar "menu: Abrir PinDesk" "esperar '[ \$(xdotool search --name \"^PinDesk\$\" | wc -l) = 1 ]'"
clic $(id_de "Abrir la galer"); comprobar "menu: Abrir la galeria" "esperar '[ \$(xdotool search --name \"PinDesk.*galer\" | wc -l) = 1 ]'"
clic $(id_de Salir); sleep 1; comprobar "menu: Salir" "! kill -0 $AP 2>/dev/null"
echo "BANDEJA: $OK bien, $MAL mal"
kill $VP $WMP $XP 2>/dev/null; cat ban.log
