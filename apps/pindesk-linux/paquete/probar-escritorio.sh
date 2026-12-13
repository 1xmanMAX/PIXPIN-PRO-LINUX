#!/bin/bash
# Prueba de punta a punta de PinDesk para Linux en un X virtual.
# Uso: cargo build --release -p pindesk-linux --example vigia_bandeja && dbus-run-session -- bash probar-escritorio.sh
# Necesita Xvfb, openbox, xdotool, xclip e ImageMagick.
RAIZ=$(cd "$(dirname "$0")/../../.." && pwd); OBJ=${CARGO_TARGET_DIR:-$RAIZ/target}
D=${D:-$(mktemp -d)}
B=${B:-$OBJ/release/pindesk}
export DISPLAY=:78 HOME=$D/home XDG_RUNTIME_DIR=$D/run XDG_DATA_HOME=$D/home/.local/share
rm -rf $D/home $D/run $D/*.png.out $D/xdg-open.txt; mkdir -p $D/bin; printf '#!/bin/sh\necho "$@" > %s/xdg-open.txt\n' $D > $D/bin/xdg-open; chmod +x $D/bin/xdg-open; mkdir -p $HOME $XDG_RUNTIME_DIR; chmod 700 $XDG_RUNTIME_DIR
OK=0; MAL=0
bien() { echo "OK   $1"; OK=$((OK+1)); }
mal()  { echo "FALLA $1"; MAL=$((MAL+1)); }
comprobar() { if eval "$2"; then bien "$1"; else mal "$1"; fi; }
pins() { xdotool search --name 'PinDesk.*pin$' 2>/dev/null | wc -l; }
sels() { xdotool search --name 'PinDesk.*captura$' 2>/dev/null | wc -l; }
galeria() { ls $XDG_DATA_HOME/PinDesk/capturas/*.png 2>/dev/null | wc -l; }
imagenes() { ls $HOME/Pictures/PinDesk/*.png 2>/dev/null | wc -l; }
portapapeles_tipo() { timeout 3 xclip -selection clipboard -t TARGETS -o 2>/dev/null | tr '\n' ' '; }
esperar() { for i in $(seq 1 40); do eval "$1" && return 0; sleep 0.1; done; return 1; }

Xvfb :78 -screen 0 1280x800x24 >/dev/null 2>&1 & XP=$!
sleep 1
openbox >/dev/null 2>&1 & WMP=$!
sleep 1
convert -size 1280x800 gradient:'#2b5876-#4e4376' $D/fondo.png; display -window root $D/fondo.png 2>/dev/null &
convert -size 300x200 xc:'#e03030' -fill white -draw "circle 150,100 150,40" $D/rojo.png
sleep 1

echo "== Orden de linea"
comprobar "--help" "$B --help | grep -q 'pindesk capturar'"
comprobar "--version" "$B --version | grep -q '^pindesk '"
$B nada-de-esto >/dev/null 2>&1; comprobar "orden desconocida sale con 2" "[ $? = 2 ]"
comprobar "salir sin app corriendo no arranca nada" "timeout 5 $B salir"

echo "== Arranque e instancia unica"
PATH=$D/bin:$PATH $B --bandeja > $D/app.log 2>&1 & AP=$!
sleep 1.5
comprobar "la app sigue viva" "kill -0 $AP"
comprobar "segunda vez no abre otra" "$B --bandeja 2>&1 | grep -q 'ya esta en marcha'"

echo "== Pinear un fichero"
$B pinear $D/rojo.png
comprobar "aparece un pin" "esperar '[ \$(pins) = 1 ]'"
W=$(xdotool search --name 'PinDesk.*pin$' | head -1)
comprobar "el pin mide lo que la imagen" "xdotool getwindowgeometry $W | grep -q 'Geometry: 300x200'"
eval $(xdotool getwindowgeometry --shell $W)
CX=$((X+150)); CY=$((Y+100))
xdotool mousemove $CX $CY; sleep 0.3
xdotool click 4; sleep 0.5
comprobar "la rueda lo agranda (330x220)" "esperar 'xdotool getwindowgeometry $W | grep -q \"Geometry: 330x220\"'"
xdotool key 1; sleep 0.5
comprobar "la tecla 1 lo deja a tamano real" "esperar 'xdotool getwindowgeometry $W | grep -q \"Geometry: 300x200\"'"
xdotool key ctrl+c; sleep 0.5
comprobar "Ctrl+C copia la imagen" "portapapeles_tipo | grep -q image/png"
xdotool key ctrl+s; sleep 0.8
comprobar "Ctrl+S guarda en Imagenes (~/Pictures/PinDesk) y en la galeria" "esperar '[ \$(imagenes) = 1 ] && [ \$(galeria) = 1 ]'"
import -window root $D/a-pin.png
xdotool key Escape; sleep 0.5
comprobar "Esc cierra el pin" "esperar '[ \$(pins) = 0 ]'"
$B pinear $D/rojo.png; esperar '[ $(pins) = 1 ]'
xdotool mousemove $CX $CY click --repeat 2 --delay 120 1; sleep 0.5
comprobar "doble clic cierra el pin" "esperar '[ \$(pins) = 0 ]'"
$B pinear $D/no-existe.png; sleep 0.5
comprobar "una ruta que no existe no abre nada" "[ \$(pins) = 0 ] && kill -0 $AP"

echo "== Pinear el portapapeles"
xclip -selection clipboard -t image/png -i $D/rojo.png & sleep 0.5
$B pinear-portapapeles
comprobar "pin desde el portapapeles" "esperar '[ \$(pins) = 1 ]'"
W=$(xdotool search --name 'PinDesk.*pin$' | head -1)
comprobar "con el tamano de la imagen copiada" "xdotool getwindowgeometry $W | grep -q 'Geometry: 300x200'"
xdotool key Escape
esperar '[ $(pins) = 0 ]'

echo "== Copiar la pantalla"
echo -n x | xclip -selection clipboard -i
$B copiar-pantalla; sleep 1.5
comprobar "copiar-pantalla deja una imagen" "portapapeles_tipo | grep -q image/png"
timeout 3 xclip -selection clipboard -t image/png -o > $D/pantalla.png.out 2>/dev/null
comprobar "de 1280x800" "identify $D/pantalla.png.out 2>/dev/null | grep -q 1280x800"

echo "== Capturar una zona"
xdotool mousemove 640 400
$B capturar
comprobar "se abre la seleccion" "esperar '[ \$(sels) = 1 ]'"
sleep 0.5
xdotool mousemove 100 100; sleep 0.2; xdotool mousedown 1; sleep 0.2; xdotool mousemove 200 150; sleep 0.2; xdotool mousemove 300 250; sleep 0.3
import -window root $D/b-seleccion.png
xdotool mouseup 1; sleep 0.3
echo -n x | xclip -selection clipboard -i
xdotool key Return; sleep 0.8
comprobar "Intro copia la zona y cierra" "[ \$(sels) = 0 ] && portapapeles_tipo | grep -q image/png"
timeout 3 xclip -selection clipboard -t image/png -o > $D/zona.png.out 2>/dev/null
comprobar "la zona mide 200x150" "identify $D/zona.png.out | grep -q 200x150"

$B capturar; esperar '[ $(sels) = 1 ]'; sleep 0.5
xdotool mousemove 400 300; sleep 0.2; xdotool mousedown 1; sleep 0.2; xdotool mousemove 500 380; sleep 0.2; xdotool mousemove 520 400; sleep 0.2; xdotool mouseup 1; sleep 0.3
xdotool key ctrl+p; sleep 0.8
comprobar "Ctrl+P pinea la zona" "[ \$(sels) = 0 ] && esperar '[ \$(pins) = 1 ]'"
W=$(xdotool search --name 'PinDesk.*pin$' | head -1)
comprobar "el pin queda donde estaba la zona (400,300 120x100)" "xdotool getwindowgeometry $W | grep -q 'Position: 400,300' && xdotool getwindowgeometry $W | grep -q 'Geometry: 120x100'"
xdotool mousemove 460 350 key Escape; esperar '[ $(pins) = 0 ]'

$B capturar; esperar '[ $(sels) = 1 ]'; sleep 0.5
xdotool mousemove 50 50; sleep 0.2; xdotool mousedown 1; sleep 0.2; xdotool mousemove 120 120; sleep 0.2; xdotool mousemove 150 150; sleep 0.2; xdotool mouseup 1; sleep 0.3
G0=$(galeria); I0=$(imagenes)
xdotool key ctrl+s; sleep 0.8
comprobar "Ctrl+S guarda la zona en Imagenes y en la galeria" "[ \$(sels) = 0 ] && esperar '[ \$(galeria) = \$((G0+1)) ] && [ \$(imagenes) = \$((I0+1)) ]'"

$B capturar; esperar '[ $(sels) = 1 ]'; sleep 0.5
xdotool key Escape; sleep 0.5
comprobar "Esc cancela la captura" "[ \$(sels) = 0 ] && [ \$(pins) = 0 ]"

$B capturar; esperar '[ $(sels) = 1 ]'; sleep 0.5
xdotool mousemove 600 300 click 3; sleep 0.5
comprobar "clic derecho sin zona cancela" "[ \$(sels) = 0 ]"

$B capturar; esperar '[ $(sels) = 1 ]'; sleep 0.5
xdotool mousemove 640 400; sleep 0.2; xdotool key c; sleep 0.5
comprobar "C copia el color del pixel (#rrggbb)" "timeout 3 xclip -selection clipboard -o | grep -qiE '^#[0-9a-f]{6}$'"
[ $(sels) = 1 ] && xdotool key Escape

$B capturar; $B capturar; sleep 1
comprobar "dos capturas seguidas abren una sola seleccion" "[ \$(sels) = 1 ]"
xdotool key Escape; sleep 0.4

echo "== Arrastrar y varios pines"
$B pinear $D/rojo.png; esperar '[ $(pins) = 1 ]'; sleep 0.3
W=$(xdotool search --name 'PinDesk.*pin$' | head -1)
eval $(xdotool getwindowgeometry --shell $W); X0=$X; Y0=$Y
xdotool mousemove $((X+150)) $((Y+100)); sleep 0.2; xdotool mousedown 1; sleep 0.2
for i in $(seq 1 20); do xdotool mousemove_relative 5 3; sleep 0.03; done; sleep 0.3; xdotool mouseup 1; sleep 0.5
eval $(xdotool getwindowgeometry --shell $W)
comprobar "arrastrar mueve el pin (~100,60)" "[ \$((X-X0)) -ge 85 ] && [ \$((Y-Y0)) -ge 50 ]"
xdotool mousemove $((X+150)) $((Y+100)); sleep 0.2; xdotool click 1; sleep 0.3
eval $(xdotool getwindowgeometry --shell $W)
comprobar "un clic sin mover no lo mueve" "[ \$((X-X0)) -ge 85 ] && [ \$(pins) = 1 ]"
$B pinear $D/rojo.png $D/rojo.png; sleep 1
comprobar "varios pines a la vez (3)" "esperar '[ \$(pins) = 3 ]'"
import -window root $D/c-varios-pines.png
$B capturar; esperar '[ $(sels) = 1 ]'; sleep 0.5
import -window root $D/d-captura-con-pines.png
xdotool key Escape; sleep 0.4
for w in $(xdotool search --name 'PinDesk.*pin$'); do xdotool windowactivate --sync $w 2>/dev/null; xdotool key --window $w Escape; xdotool key Escape; sleep 0.3; done
comprobar "se cierran todos" "esperar '[ \$(pins) = 0 ]'"

echo "== Menu del clic derecho"
menus() { xdotool search --name 'PinDesk.*men' 2>/dev/null | wc -l; }
fila() { # $1 = numero de fila (0..5): centro en la pantalla
  local M=$(xdotool search --name 'PinDesk.*men' | head -1); eval $(xdotool getwindowgeometry --shell $M)
  local extra=0; [ $1 -ge 2 ] && extra=9; [ $1 -ge 5 ] && extra=18
  echo "$((X+40)) $((Y+6+28*$1+14+extra))"; }
$B pinear $D/rojo.png; esperar '[ $(pins) = 1 ]'; sleep 0.3
W=$(xdotool search --name 'PinDesk.*pin$' | head -1); eval $(xdotool getwindowgeometry --shell $W); PX=$X; PY=$Y
xdotool mousemove $((PX+100)) $((PY+80)); sleep 0.2; xdotool click 3; sleep 0.5
comprobar "clic derecho abre el menu" "esperar '[ \$(menus) = 1 ]'"
M=$(xdotool search --name 'PinDesk.*men' | head -1)
comprobar "  junto al raton" "xdotool getwindowgeometry $M | grep -q \"Position: $((PX+100)),$((PY+80))\""
xdotool mousemove $(fila 0); sleep 0.3
import -window root $D/e-menu-del-pin.png
echo -n x | xclip -selection clipboard -i
xdotool click 1; sleep 0.6
comprobar "Copiar copia el pin y cierra el menu" "[ \$(menus) = 0 ] && timeout 3 xclip -selection clipboard -t TARGETS -o | grep -q image/png"
G0=$(galeria)
xdotool mousemove $((PX+100)) $((PY+80)) click 3; esperar '[ $(menus) = 1 ]'; sleep 0.3
xdotool mousemove $(fila 1); sleep 0.2; xdotool click 1; sleep 0.8
comprobar "Guardar en Imagenes y en la galeria" "esperar '[ \$(galeria) = \$((G0+1)) ]'"
xdotool mousemove $((PX+100)) $((PY+80)) click 3; esperar '[ $(menus) = 1 ]'; sleep 0.3
xdotool mousemove $(fila 3); sleep 0.2; xdotool click 1; sleep 0.6
comprobar "Acercar (330x220)" "esperar 'xdotool getwindowgeometry $W | grep -q \"Geometry: 330x220\"'"
xdotool mousemove $((PX+100)) $((PY+80)) click 3; esperar '[ $(menus) = 1 ]'; sleep 0.3
xdotool mousemove $(fila 2); sleep 0.2; xdotool click 1; sleep 0.6
comprobar "Tamano real (300x200)" "esperar 'xdotool getwindowgeometry $W | grep -q \"Geometry: 300x200\"'"
xdotool mousemove $((PX+100)) $((PY+80)) click 3; esperar '[ $(menus) = 1 ]'; sleep 0.3
xdotool mousemove $(fila 4); sleep 0.2; xdotool click 1; sleep 0.6
comprobar "Alejar (273x182)" "esperar 'xdotool getwindowgeometry $W | grep -q \"Geometry: 273x182\"'"
xdotool mousemove $((PX+100)) $((PY+80)) click 3; esperar '[ $(menus) = 1 ]'; sleep 0.3
xdotool key Escape; sleep 0.4
comprobar "Esc cierra el menu y deja el pin" "[ \$(menus) = 0 ] && [ \$(pins) = 1 ]"
xdotool mousemove $((PX+100)) $((PY+80)) click 3; esperar '[ $(menus) = 1 ]'; sleep 0.3
xdotool mousemove 1200 50 click 1; sleep 0.5
comprobar "clic fuera cierra el menu" "[ \$(menus) = 0 ] && [ \$(pins) = 1 ]"
xdotool mousemove $((PX+100)) $((PY+80)) click 3; esperar '[ $(menus) = 1 ]'; sleep 0.3
xdotool key Up Return; sleep 0.6
comprobar "teclado: flecha arriba e Intro = Cerrar el pin" "[ \$(menus) = 0 ] && esperar '[ \$(pins) = 0 ]'"

echo "== Galeria"
mkdir -p $D/bin; printf '#!/bin/sh\necho "$@" > %s/xdg-open.txt\n' $D > $D/bin/xdg-open; chmod +x $D/bin/xdg-open

echo "== Atajo de X11 (Ctrl+Alt+X)"
xdotool key ctrl+alt+x; sleep 1
comprobar "el atajo abre la captura" "esperar '[ \$(sels) = 1 ]'"
xdotool key Escape; sleep 0.4

echo "== Interfaz: galeria, panel y chats"
ventanas() { xdotool search --name "$1" 2>/dev/null | wc -l; }
fotos_en_chats() { cat $XDG_DATA_HOME/PinDesk/proyectos/*/guardados.jsonl 2>/dev/null | grep -c '"IMAGEN"'; }
$B carpeta; sleep 0.8
comprobar "carpeta abre la carpeta de capturas" "grep -q PinDesk/capturas $D/xdg-open.txt"
$B galeria
comprobar "galeria abre la ventana de la galeria" "esperar '[ \$(ventanas \"PinDesk.*galer\") = 1 ]'"
$B galeria; sleep 0.5
comprobar "  una sola aunque se pida dos veces" "[ \$(ventanas 'PinDesk.*galer') = 1 ]"
G=$(xdotool search --name 'PinDesk.*galer' | head -1); eval $(xdotool getwindowgeometry --shell $G)
sleep 0.5; import -window root $D/f-galeria.png
xdotool mousemove $((X+118)) $((Y+190)); sleep 0.3; xdotool click 1; sleep 0.6
comprobar "  clic en una captura la pinea" "esperar '[ \$(pins) = 1 ]'"
F0=$(fotos_en_chats)
xdotool mousemove $((X+118)) $((Y+190)); sleep 0.3; xdotool click 3; sleep 0.6
comprobar "  clic derecho la manda al chat" "[ \$(fotos_en_chats) = \$((F0+1)) ]"
xdotool mousemove $((X+300)) $((Y+20)) click 1; sleep 0.3; xdotool key Escape; sleep 0.5
comprobar "  Esc cierra la galeria (y solo ella: el pin sigue)" "[ \$(ventanas 'PinDesk.*galer') = 0 ] && [ \$(pins) = 1 ]"

$B ocultar-pines; sleep 0.5
comprobar "ocultar-pines los oculta" "[ \$(xdotool search --onlyvisible --name 'PinDesk.*pin$' | wc -l) = 0 ] && [ \$(pins) = 1 ]"
$B ocultar-pines; sleep 0.5
comprobar "  otra vez los vuelve a ensenar" "[ \$(xdotool search --onlyvisible --name 'PinDesk.*pin$' | wc -l) = 1 ]"
$B cerrar-pines; sleep 0.5
comprobar "cerrar-pines los cierra todos" "[ \$(pins) = 0 ]"

xdotool mousemove 1200 700; $B panel
comprobar "panel abre el panel de la bandeja" "esperar '[ \$(ventanas \"PinDesk.*panel\$\") = 1 ]'"
sleep 0.5; import -window root $D/g-panel.png
P=$(xdotool search --name 'PinDesk.*panel$' | head -1)
xdotool key Escape; sleep 0.5
comprobar "  Esc lo cierra" "[ \$(ventanas 'PinDesk.*panel\$') = 0 ]"
$B panel; esperar '[ $(ventanas "PinDesk.*panel$") = 1 ]'; sleep 0.4
rm -f $D/xdg-open.txt
xdotool type carpeta; sleep 0.2; xdotool key Return; sleep 0.8
comprobar "  buscar «carpeta» e Intro abre la carpeta y lo cierra" "grep -q PinDesk/capturas $D/xdg-open.txt && [ \$(ventanas 'PinDesk.*panel\$') = 0 ]"
$B panel; esperar '[ $(ventanas "PinDesk.*panel$") = 1 ]'; sleep 0.4
$B galeria; sleep 0.8
comprobar "  si el foco se va a otra ventana, se cierra" "[ \$(ventanas 'PinDesk.*panel\$') = 0 ] && [ \$(ventanas 'PinDesk.*galer') = 1 ]"
G=$(xdotool search --name 'PinDesk.*galer' | head -1); eval $(xdotool getwindowgeometry --shell $G)
xdotool mousemove $((X+300)) $((Y+20)) click 1; sleep 0.3; xdotool key Escape; sleep 0.5
$B panel; esperar '[ $(ventanas "PinDesk.*panel$") = 1 ]'; sleep 0.4
xdotool key Return
comprobar "  Intro captura" "esperar '[ \$(sels) = 1 ]'"
xdotool key Escape; sleep 0.4

$B
comprobar "pindesk a secas (el lanzador del menu) abre la ventana de chats" "esperar '[ \$(ventanas \"^PinDesk\$\") = 1 ]'"
$B abrir; sleep 0.5
comprobar "  y abrir la trae al frente sin abrir otra" "[ \$(ventanas '^PinDesk\$') = 1 ]"
comprobar "  con «Mensajes guardados» creado" "grep -q 'Mensajes guardados' $XDG_DATA_HOME/PinDesk/proyectos/indice.json"
sleep 0.6
xdotool type "hola desde linux"; xdotool key Return; sleep 0.6
comprobar "  escribir e Intro guarda la nota en el chat" "grep -h 'hola desde linux' $XDG_DATA_HOME/PinDesk/proyectos/*/guardados.jsonl | grep -q '\"NOTA\"'"
xdotool key ctrl+n; xdotool type "Obra nueva"; xdotool key Return; sleep 0.6
comprobar "  Ctrl+N crea un chat" "grep -q 'Obra nueva' $XDG_DATA_HOME/PinDesk/proyectos/indice.json"
xdotool type "primera nota"; xdotool key Return; sleep 0.6
comprobar "  y su nota va a su propio chat" "[ \$(grep -l 'primera nota' $XDG_DATA_HOME/PinDesk/proyectos/*/guardados.jsonl | wc -l) = 1 ] && ! grep -l 'primera nota' \$(grep -l 'hola desde linux' $XDG_DATA_HOME/PinDesk/proyectos/*/guardados.jsonl)"
xclip -selection clipboard -t image/png -i $D/rojo.png; sleep 0.3
F0=$(fotos_en_chats)
xdotool key ctrl+v; sleep 0.8
comprobar "  Ctrl+V pega la imagen copiada en el chat" "[ \$(fotos_en_chats) = \$((F0+1)) ]"
sleep 0.5; import -window root $D/h-chats.png
# Ctrl+W, como en cualquier ventana de GNOME o KDE (sin --window: xdotool
# mandaria el soltar a una ventana que ya no existe).
xdotool key ctrl+w; sleep 0.5
comprobar "  Ctrl+W la cierra y la app sigue" "[ \$(ventanas '^PinDesk\$') = 0 ] && kill -0 $AP"

F0=$(fotos_en_chats)
$B capturar
comprobar "captura de nuevo tras cerrar la ventana de chats" "esperar '[ \$(sels) = 1 ]'"; sleep 0.5
xdotool mousemove 60 60; sleep 0.2; xdotool mousedown 1; sleep 0.2; xdotool mousemove 120 110; sleep 0.2; xdotool mousemove 160 140; sleep 0.2; xdotool mouseup 1; sleep 0.3
xdotool key ctrl+m; sleep 0.6
comprobar "  Ctrl+M abre la lista de chats" "[ \$(sels) = 1 ]"
xdotool type "guard"; sleep 0.2; xdotool key Return; sleep 0.8
comprobar "  buscar «guard» e Intro la manda a Mensajes guardados" "[ \$(sels) = 0 ] && [ \$(fotos_en_chats) = \$((F0+1)) ]"

$B capturar-en 1; sleep 0.4
comprobar "capturar-en 1 no captura enseguida" "[ \$(sels) = 0 ]"
comprobar "  pero si al segundo" "esperar '[ \$(sels) = 1 ]'"
xdotool key Escape; sleep 0.4

echo "== Bandeja temporal"
en_bandeja() { grep -o '"id"' $XDG_DATA_HOME/PinDesk/bandeja/bandeja.json 2>/dev/null | wc -l; }
comprobar "cada captura entra sola en la bandeja temporal" "[ \$(en_bandeja) -ge 3 ]"
$B bandeja-temporal
comprobar "bandeja-temporal abre su ventana" "esperar '[ \$(ventanas \"PinDesk.*bandeja\$\") = 1 ]'"
$B bandeja-temporal; sleep 0.5
comprobar "  una sola aunque se pida dos veces" "[ \$(ventanas 'PinDesk.*bandeja\$') = 1 ]"
sleep 0.5; import -window root $D/i-bandeja.png
BT=$(xdotool search --name 'PinDesk.*bandeja$' | head -1); xdotool windowactivate --sync $BT 2>/dev/null; xdotool key Escape; sleep 0.5
comprobar "  Esc la cierra" "[ \$(ventanas 'PinDesk.*bandeja\$') = 0 ]"
xdotool key ctrl+alt+b
comprobar "  Ctrl+Alt+B la abre" "esperar '[ \$(ventanas \"PinDesk.*bandeja\$\") = 1 ]'"
BT=$(xdotool search --name 'PinDesk.*bandeja$' | head -1); xdotool windowactivate --sync $BT 2>/dev/null; xdotool key Escape; sleep 0.4

echo "== Salir"
$B salir; sleep 1
comprobar "salir cierra la app" "! kill -0 $AP 2>/dev/null"
comprobar "el enchufe queda libre (vuelve a arrancar)" "($B --bandeja >/dev/null 2>&1 & P=\$!; sleep 1; kill -0 \$P && $B salir && sleep 0.5 && ! kill -0 \$P)"

echo "== Registro de la app"; cat $D/app.log
echo "RESULTADO: $OK bien, $MAL mal"
kill $WMP $XP 2>/dev/null
