# Sincronizar en Linux

PinDesk para Linux se sincroniza con el iPhone, el iPad, Android, Windows, el Mac y otro Linux:
el mismo protocolo (`crates/pindesk-sincro`), el mismo código de grupo y los mismos ficheros.
Todo va directo de un aparato a otro por la red local, cifrado.

## Cómo se usa

1. En la barra de abajo de los chats, **Sincronizar** (o `pindesk sincronizar`).
2. Si ya usas PinDesk en otro aparato, escribe su código y pulsa **Unirme**; también vale pegar su
   enlace. Si es el primero, **Crear un grupo**, y en los demás escanea el QR o escribe el código.
3. Después va solo: al aparecer otro aparato, a los pocos segundos de cambiar algo, y cada diez
   minutos. Una tarea apuntada o tachada sale en menos de un segundo.

PinDesk sigue sincronizando con las ventanas cerradas, desde la bandeja. `pindesk sincronizar-ya`
(y «Sincronizar ahora» en el icono de la bandeja) lanza una vuelta sin abrir nada.

## Si no se encuentran

- Los dos en la misma Wi-Fi, y PinDesk abierto en el otro.
- Con cortafuegos hay que dejar entrar `47474/tcp`, `47475/udp` y `5353/udp`. Con ufw:
  `sudo ufw allow 47474/tcp && sudo ufw allow 47475/udp && sudo ufw allow 5353/udp`.
- Algunas Wi-Fi (de hotel, de invitados) no dejan que los aparatos se vean entre sí. Si solo filtran
  la búsqueda, escribe la dirección del otro («192.168.1.20») en su campo.

## Cómo está hecho

`apps/pindesk-linux/src/sincro/`:

| Pieza | Qué hace |
|---|---|
| `mod.rs` | El `Servicio`: vive lo que la app, escucha, y decide cuándo sincronizar. Sin grupo no abre puertos ni se despierta |
| `cerca.rs` | Encontrarse: mDNS (`_pindesk._tcp` y el de antes, `_pixpin._tcp`) y la baliza UDP firmada, a la vez |
| `hablar.rs` | Una vuelta, llamando o atendiendo. Si el otro corta, reconecta y sigue; lo que corta dos veces se aparta |
| `reloj.rs` | Cuándo toca (la misma lógica pura de Windows y el Mac) |
| `grupo.rs`, `red.rs`, `galeria.rs` | El grupo y las direcciones; las conexiones y la sonda; las capturas que viajan |
| `ventana.rs` | La ventana |

Las tareas van primero, luego los mensajes y al final los archivos: lo que llega se ve sin esperar al
resto. Un archivo que otro aparato manda suelto queda en «Enviados».

**Pruebas**: `cargo test -p pindesk-linux sincro` (dos y tres equipos en un proceso) y
`pruebas/sincronizar_dos_equipos.sh` (dos equipos en una red virtual que se encuentran solos).

## Lo que aún no hace

- Elegir qué chats pasan («¿Qué sincronizar?»): van los elegidos la última vez o, la primera, todos.
- Mandar un archivo suelto desde Linux a otro aparato (recibirlo, sí), y ser la cámara remota.
