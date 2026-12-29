# Distribución: código privado, descargas públicas (7-nov-2026)

El código de PinDesk (Windows, Android, Mac, iPad) pasa a ser **privado y
cerrado** (`LICENSE`: licencia propietaria). Lo público vive en otro
repositorio, **1xmanMAX/PINDESK-**, que solo tiene:

- la guía de la app (qué hace y cómo se usa), los planes Gratis/Pro, la
  política de privacidad y los términos;
- las **Releases** con los instaladores: para Windows, **un solo `.exe`**
  (`PinDesk-Windows-x64-Setup.exe`, desde el 16-nov-2026) y, al lado, el ZIP de antes.

La web enlaza ahí:

| Para | Enlace |
|---|---|
| Descarga directa de Windows (siempre la última) | `https://github.com/1xmanMAX/PINDESK-/releases/latest/download/PinDesk-Windows-x64-Setup.exe` |
| El ZIP de antes (lo siguen bajando para actualizarse las apps de antes de 0.24; la web ya no lo enlaza) | `https://github.com/1xmanMAX/PINDESK-/releases/latest/download/PinDesk-Windows-x64.zip` |
| Página de la última versión | `https://github.com/1xmanMAX/PINDESK-/releases/latest` |
| Política de privacidad (la app y las tiendas) | `https://mairumax.me/pindesk-privacidad.html` (la de la web, como en Android `49589b28`; en inglés aún no está publicada). El texto de `docs/privacidad.md` queda como copia en el repositorio |

## Cómo llega una versión al repositorio público

`entrega.yml` (Actions → Entrega → Run workflow, eligiendo la rama, con
«Publicar») compila y publica la versión en las Releases de este repositorio
privado: `v<versión>-prueba` desde `main` (la completa) y
`v<versión>-restringida` desde `restringida` ([ramas.md](ramas.md)), cada una con
su ZIP y su `PinDesk-Setup.exe`. **Solo la restringida**, que es la que se vende,
va además a `1xmanMAX/PINDESK-` con los nombres fijos
`PinDesk-Windows-x64-Setup.exe` y `PinDesk-Windows-x64.zip` (etiqueta
`windows-v<versión>`; si ya existe, reemplaza los archivos), si existe el secreto **`TOKEN_PINDESK`** (el mismo
nombre que usa Android en su `prueba.yml`, para que haya **un solo token**; vale
también el nombre de antes, `PINDESK_PUBLICO_TOKEN`, si `TOKEN_PINDESK` no
está). Sin ninguno, ese paso se salta y nada falla. El resumen del trabajo deja
el SHA-256 de los dos y la `url`, el `sha256` y el tamaño **del ZIP** para el
panel del servidor: el panel lo leen todas las versiones, y las de antes de 0.24
solo saben instalar un ZIP (una `url` que acaba en `.exe` solo la entienden las
nuevas).

## El instalador: `PinDesk-Setup.exe` (16-nov-2026)

El dueño: «quiero que las personas descarguen solo un instalador, ¿por qué un
ZIP?». El ZIP obligaba a descomprimir (y abrir `Instalar.cmd` desde dentro del
ZIP fallaba). Ahora se descarga **un `.exe`**, se abre y se pulsa **Instalar**.

- **Qué es**: `apps/pindesk-instalador`, en Rust, sin Inno Setup, WiX ni NSIS (el
  PC del dueño compila como runner propio y no tiene por qué tenerlos). Lleva
  dentro, comprimida (DEFLATE en Rust puro, `flate2`/`miniz_oxide`), la misma
  carpeta del ZIP: la lee al compilar de `PINDESK_CARGA` (`entrega.yml` le pasa
  la carpeta `PinDesk`; su `Instalar.cmd` no va). Sin `PINDESK_CARGA` (la CI,
  Clippy) compila igual y al abrirlo dice que no trae los archivos.
- **Qué hace**, lo mismo que `Instalar.cmd` y en los mismos sitios: instala para
  el usuario, **sin administrador** (manifiesto `asInvoker`), en
  `%LOCALAPPDATA%\Programs\PinDesk`; cierra PinDesk (primero le pide «Salir»
  para que guarde lo suyo y, si a los 10 s sigue, la cierra a la fuerza con sus
  ayudantes y los de PixPin Max); saca los ficheros al lado (`.pindesk-nuevo`) y
  solo los pone en su sitio si salieron enteros; quita `lector_project.dll` y
  los ayudantes `pixpin-*`; deja `pixpin-mcp.exe` solo si la configuración de
  Claude lo nombra; migra PixPin Max (su arranque `PixPinMax` pasa a `PinDesk`
  en `HKCU\...\Run`, sus `.exe` se quitan salvo en una copia portable, su acceso
  «PixPin Max» se cambia); crea «PinDesk» (y «PinDesk Plantillas») en el menú
  Inicio y, si se marca, en el escritorio.
- **Desinstalar**: se copia a la carpeta como `PinDesk-Setup.exe` y se apunta en
  **Configuración → Aplicaciones** (`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PinDesk`:
  nombre, versión, editor, icono, tamaño, `UninstallString` =
  `"…\PinDesk-Setup.exe" --desinstalar`). Desinstalar quita los programas, los
  accesos, esa clave, el arranque y lo que la app escribe en `HKCU` (abrir con,
  `pindesk:`, sus tipos de imagen, vídeo y audio). **Los datos se quedan**
  (`%APPDATA%\PinDesk`, `%LOCALAPPDATA%\PinDesk`) salvo que se marque «Borrar
  también mis datos». Una instalación hecha con el ZIP no sale en
  Configuración hasta la primera vez que se instala (o actualiza) con el `.exe`.
- **La ventana**: pintada con Direct2D y DirectWrite como el resto de PinDesk, de
  día o de noche según Windows: el logo, «Instalar PinDesk <versión>», la
  casilla del escritorio, «Instalar», la barra de avance y «Abrir PinDesk» al
  final; si algo falla, el motivo en claro y «Reintentar». En los catorce
  idiomas (las claves `instalador-*` del catálogo de la app), el de Windows.
- **Sin ventana**: `PinDesk-Setup.exe /S` (lo usa el actualizador; al acabar
  abre PinDesk, como `Instalar.cmd`). Con `/ESCRITORIO` crea también el acceso
  del escritorio y con `/NOABRIR` no abre PinDesk. `--desinstalar /S` desinstala
  sin ventana (`--borrar-datos` para los datos). Lo que pasa queda en
  `%TEMP%\PinDesk-instalador.log`.
- **El icono y los detalles** (Propiedades → Detalles: PinDesk, versión, editor)
  van en el `.exe` (`VERSIONINFO`, build.rs).
- **SmartScreen**: el `.exe` no va firmado, así que la primera vez Windows puede
  decir «Windows protegió su PC» (**Más información → Ejecutar de todas
  formas**), igual que con el ZIP. Firmarlo con un certificado de firma de
  código lo quitaría con el tiempo.
- **Actualizarse sola** (`pindesk_licencia::version`, `pindesk_cuenta::actualizacion`):
  desde 0.24, si la release trae `PinDesk-Windows-x64-Setup.exe` con su huella,
  la app baja ese, comprueba su SHA-256 igual que el ZIP y lo ejecuta con `/S`
  cuando PinDesk se cierra; si no, el ZIP de siempre. **El ZIP se sigue
  publicando**: las apps de antes (0.23 y anteriores) solo saben actualizarse
  con él.

### La web

La web pública es el repositorio `1xmanMAX/PINDESK-` (su `README.md`, `en/README.md`, la wiki y
`docs/instalar.md`). Lo que hay que cambiar ahí (no se cambia desde este repositorio):

| Fichero | Qué cambiar |
|---|---|
| `README.md` (líneas 6 y 44) | El botón y la fila de Windows: `…/latest/download/PinDesk-Windows-x64.zip` → `…/latest/download/PinDesk-Windows-x64-Setup.exe`; «Descargar PinDesk para Windows (ZIP)» → «Descargar PinDesk para Windows» |
| `en/README.md` (líneas 6 y 34) | Lo mismo en inglés: «Download PinDesk for Windows (ZIP)» → «Download PinDesk for Windows» |
| `wiki/Plataformas.md` (línea 55) | «Descarga el ZIP» → «Descarga el instalador: [PinDesk-Windows-x64-Setup.exe](https://github.com/1xmanMAX/PINDESK-/releases/latest/download/PinDesk-Windows-x64-Setup.exe)», y los pasos de descomprimir → «ábrelo y pulsa Instalar» |
| `docs/instalar.md` (líneas 19–27 y 70) | Los pasos: 1. Descarga `PinDesk-Windows-x64-Setup.exe`. 2. Ábrelo (si sale SmartScreen: Más información → Ejecutar de todas formas). 3. Pulsa **Instalar** y después **Abrir PinDesk**. Quitar «Extraer todo» y el aviso de abrir `Instalar.cmd` desde dentro del ZIP. Desinstalar (líneas 81–86): Configuración → Aplicaciones → PinDesk → Desinstalar, en vez de borrar la carpeta y los accesos a mano |

**De ahí se actualizan solas las apps** (7-nov-2026, como Android v0.179.0,
[licencias.md](licencias.md) y [ramas.md](ramas.md)): sin versión del servidor,
la restringida mira las releases publicadas de `1xmanMAX/PINDESK-` y ofrece la
más nueva que traiga `PinDesk-Windows-x64-Setup.exe` (desde 0.24) o
`PinDesk-Windows-x64.zip` con su huella SHA-256 (la que calcula GitHub). Marcar **«obligatoria»** al lanzar la entrega pone
`[obligatoria]` en las notas y la app la pide como obligatoria.

## Lo que hace el dueño (una vez)

1. **Crear el repositorio público** `1xmanMAX/PINDESK-` (vacío, público).
2. **Poner privados** los repositorios de código: en cada uno, Settings →
   General → Danger Zone → Change repository visibility → Private.
   - `PIXPIN_PRO_WINDOWS`, `PIXPIN_PRO_ANDROID`, `PIXPIN_PRO_MAC`,
     `PIXPIN_PRO_iPAD`, `CAD-pixpin-`.
   - `PIXPIN_PRO_PLUGIN_FLOWLAUNCHER`: el catálogo de Flow Launcher descarga
     el plugin desde las Releases de su repositorio; si se pone privado, el
     plugin deja de instalarse desde Flow. O se deja público, o sus
     versiones se publican también en `1xmanMAX/PINDESK-` y se cambia la URL en
     el catálogo de Flow.
3. **Crear el token** para publicar: GitHub → Settings → Developer settings →
   Fine-grained tokens → Generate new token. Repository access: *Only select
   repositories* → `1xmanMAX/PINDESK-`. Permissions → Repository → **Contents:
   Read and write**. Caducidad: la más larga que permita (y apuntar cuándo
   renovarlo).
4. **Guardarlo como secreto** en `PIXPIN_PRO_WINDOWS` (y luego en los de
   Android/Mac/iPad cuando publiquen ahí): Settings → Secrets and variables →
   Actions → New repository secret → nombre **`TOKEN_PINDESK`** (el mismo
   token y el mismo nombre que en `PIXPIN_PRO_ANDROID`; si ya estaba como
   `PINDESK_PUBLICO_TOKEN`, sigue valiendo).
5. **Cambiar la URL de privacidad** en Partner Center (Microsoft Store) y en
   Google Play Console a la del repositorio público (tabla de arriba): la
   antigua (`PIXPIN_PRO_WINDOWS/blob/main/docs/privacidad.md`) deja de verse
   al poner el repositorio privado.

## A tener en cuenta

- **Minutos de Actions.** En repositorios privados, el plan gratis de GitHub da
  2000 minutos al mes, y los minutos de Windows cuentan doble (los de macOS,
  diez veces). Una entrega de Windows tarda unos 30–40 min → ~70 minutos
  facturables; la CI de cada push también gasta. Conviene lanzar la CI pesada
  solo en `main` o a mano, o pasar a GitHub Pro / Team.
- **Lo ya publicado con MIT** sigue siendo MIT para quien lo copió antes del
  cambio; la licencia propietaria rige desde ahora.
- **Releases antiguas** de este repositorio dejan de ser públicas al ponerlo
  privado: todos los enlaces viejos (`PIXPIN_PRO_WINDOWS/releases/...`) dejan
  de funcionar para otros.
