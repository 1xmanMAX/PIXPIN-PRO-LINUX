# Compilar en tu PC con GitHub Actions (runner propio)

Desde el 8-nov-2026 el repositorio es privado y los minutos de los runners de GitHub se cobran (los de
Windows, el doble). Un **runner propio** —tu PC— es gratis y sin límite: GitHub le manda los trabajos y tu
PC los compila. Todo sigue igual: se lanza «Entrega» desde GitHub (o lo lanza Claude) y el instalador
(`PinDesk-Setup.exe`) y el ZIP aparecen en Releases y, para la restringida, en `1xmanMAX/PINDESK-`
(`PinDesk-Windows-x64-Setup.exe` y `PinDesk-Windows-x64.zip`).

Los trabajos de Windows (`entrega.yml`, `ci.yml` Clippy y Pruebas, `tienda.yml`, `capturas-tienda.yml`)
usan `runs-on: [self-hosted, Windows, X64]`. Los de Linux y Mac siguen en los de GitHub (no se pueden hacer
en un PC con Windows).

## 1. Lo que hay que instalar (una vez)

Abre **PowerShell como administrador** y ejecuta, una línea cada vez:

```powershell
winget install --id Git.Git -e
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --id Microsoft.PowerShell -e
winget install --id GitHub.cli -e
git config --system core.longpaths true
```

- **Git**: para bajar el código.
- **Rustup**: el compilador de Rust (después, en una ventana nueva: `rustup default stable`).
- **Build Tools de Visual Studio** (C++ y el SDK de Windows): el enlazador y el compilador de recursos que
  necesita Rust en Windows. Tarda; son unos 6 GB.
- **PowerShell 7** (`pwsh`): los pasos de la entrega lo usan.
- **GitHub CLI** (`gh`): publica las versiones en Releases.
- **Rutas largas**: algunas carpetas del proyecto son profundas.

Comprueba en una PowerShell **nueva**: `cargo --version`, `pwsh --version`, `gh --version`.

### Si sale «winget is not recognized» o «Permission denied»

- **«Permission denied»** en `git config --system`: PowerShell no está como administrador. Inicio →
  escribir *PowerShell* → clic derecho → **Ejecutar como administrador** (el título dice «Administrador»).
- **«winget is not recognized»**: falta el «Instalador de aplicación». O se instala desde la Microsoft Store
  (`ms-windows-store://pdp/?productid=9NBLGGH4NNS1`) y se repiten los comandos de arriba, o se instala todo
  descargándolo directo, con este bloque en una **PowerShell como administrador** (Git ya estaba):

```powershell
$d="$env:TEMP\pindesk-herr"; New-Item -ItemType Directory $d -Force | Out-Null; Set-Location $d
Invoke-WebRequest https://win.rustup.rs/x86_64 -OutFile rustup-init.exe
.\rustup-init.exe -y
Invoke-WebRequest https://aka.ms/vs/17/release/vs_BuildTools.exe -OutFile vs_BuildTools.exe
Start-Process .\vs_BuildTools.exe -ArgumentList '--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended' -Wait
iex "& { $(irm https://aka.ms/install-powershell.ps1) } -UseMSI -Quiet"
Invoke-WebRequest https://github.com/cli/cli/releases/download/v2.62.0/gh_2.62.0_windows_amd64.msi -OutFile gh.msi
Start-Process msiexec.exe -ArgumentList '/i gh.msi /quiet' -Wait
git config --system core.longpaths true
```

Las Build Tools (~6 GB) tardan 15–30 min sin mostrar nada: esperar a que vuelva el `PS C:\...>`.

## Con Claude Code en tu PC

Si lo haces con Claude Code en el PC (una sesión local, no en la nube), pásale esto:

> Configura este PC como runner propio de GitHub Actions para el repositorio privado
> `1xmanMAX/PIXPIN_PRO_WINDOWS`, siguiendo `docs/compilar-en-tu-pc.md` de ese repositorio:
> 1. Comprueba si están `git`, `cargo` (rustup), las Build Tools de Visual Studio con C++ y el SDK de
>    Windows (`link.exe`, `rc.exe`), `pwsh` (PowerShell 7) y `gh`; instala lo que falte (con `winget` si
>    existe; si no, con las descargas directas de la guía). Lo que pida administrador, dímelo para abrir
>    PowerShell como administrador.
> 2. `rustup default stable` y `git config --system core.longpaths true`.
> 3. Crea `C:\actions-runner`, baja el runner de GitHub Actions para Windows x64 y configúralo con
>    `config.cmd --url https://github.com/1xmanMAX/PIXPIN_PRO_WINDOWS --token <TOKEN>` como servicio
>    (`--runasservice`), con las etiquetas por defecto (`self-hosted, Windows, X64`). El token lo saco yo de
>    GitHub → Settings → Actions → Runners → New self-hosted runner (caduca en una hora): pídemelo.
> 4. Añade `C:\actions-runner\_work` a las exclusiones de Windows Defender (`Add-MpPreference
>    -ExclusionPath`).
> 5. Comprueba que el servicio del runner está en marcha y dime que mire en GitHub que sale «Idle».

Necesitas **unos 20 GB libres** en el disco donde pongas el runner (la carpeta `target` crece hasta ~10 GB).

## 2. Registrar tu PC como runner

1. En GitHub: **PIXPIN_PRO_WINDOWS → Settings → Actions → Runners → New self-hosted runner**.
2. Elige **Windows** y **x64**. GitHub te enseña unos comandos con un **token** que caduca en una hora.
3. En PowerShell (no hace falta administrador):
   ```powershell
   mkdir C:\actions-runner; cd C:\actions-runner
   ```
   y pega los comandos de **Download** (bajan y descomprimen el runner) y el de **Configure**
   (`./config.cmd --url https://github.com/1xmanMAX/PIXPIN_PRO_WINDOWS --token ...`).
4. Al configurar, responde:
   - *runner group*: Intro (Default).
   - *name*: Intro (el nombre del PC) o «pc-de-max».
   - *labels*: Intro (ya lleva `self-hosted, Windows, X64`).
   - *work folder*: Intro (`_work`).
   - **«Would you like to run the runner as service?» → `Y`** (arranca solo con Windows, sin abrir nada).
   - Cuenta del servicio: Intro (NETWORK SERVICE) — o, si al compilar falla por permisos, vuelve a
     configurarlo con tu usuario.
5. En GitHub, en *Runners*, tiene que salir tu PC en verde: **Idle**.

> Si prefieres no tenerlo como servicio: responde `N` y, cuando quieras compilar, abre
> `C:\actions-runner\run.cmd` y déjalo abierto.

## 3. Opcional pero recomendable

- **Excluir la carpeta del antivirus** (compila mucho más rápido): Seguridad de Windows → Protección contra
  virus → Administrar la configuración → Exclusiones → Agregar → Carpeta → `C:\actions-runner\_work`.
- **Que no se duerma el PC mientras compila**: Configuración → Sistema → Energía → «Suspender» en «Nunca»
  enchufado (o al menos más de una hora).

## 4. Cómo se usa

- **Entrega** (el instalador `PinDesk-Setup.exe` y el ZIP): GitHub → Actions → Entrega → Run workflow (en `main` la completa, en
  `restringida` la que se vende), o pídeselo a Claude. La primera vez tarda (~30–60 min en un i3); las
  siguientes, mucho menos, porque `target` se queda en tu disco.
- **CI de Windows** (Clippy y Pruebas): ya no corre en cada push (tendría el PC compilando tras cada
  cambio). Se lanza a mano: Actions → CI → Run workflow. Para que vuelva a correr en cada push, crea la
  variable de repositorio `CI_WINDOWS_EN_PUSH` = `si`.
- **Memoria (14-nov-2026):** en tu PC la entrega compila los seis programas de uno en uno y con dos hilos
  (`cargo build -j 2 -p …`): todos a la vez, con LTO "fat", se comian la memoria y el runner perdia la
  conexion a mitad («The self-hosted runner lost communication»). Tarda un poco mas, pero no se cae. Si aun asi
  pasa, cierra programas pesados mientras compila y mira que el PC no se suspenda.
- **El instalador (16-nov-2026):** después de empaquetar el ZIP, la entrega compila `PinDesk-Setup.exe`
  (`cargo build --release -j 2 -p pindesk-instalador`, también solo y con dos hilos) con
  `PINDESK_CARGA` = la carpeta `PinDesk` recién empaquetada: la mete comprimida dentro del `.exe`. No hace
  falta instalar nada más (ni Inno Setup, ni WiX, ni NSIS): solo cargo y las Build Tools de siempre (`rc.exe`
  pone el icono, el manifiesto y la versión). Comprimir los ~100 MB tarda un minuto o dos. Su SHA-256 sale en
  el resumen del trabajo, junto al del ZIP.
- **Probar el instalador a mano en tu PC** (sin GitHub): compila los programas como arriba, junta los `.exe` y
  `THIRD-PARTY-NOTICES.md` en una carpeta `PinDesk` y
  ```powershell
  $env:PINDESK_CARGA = (Resolve-Path .\PinDesk).Path   # la carpeta, con ruta absoluta
  cargo build --release -j 2 -p pindesk-instalador
  .\target\release\pindesk-instalador.exe            # la ventana; con /S, sin ventana
  ```
  Lo que hace queda en `%TEMP%\PinDesk-instalador.log`. Con `PINDESK_CARGA_NIVEL=1` comprime menos y más
  rápido (para probar).
- **Tu PC tiene que estar encendido** y con internet; si no, el trabajo espera en la cola (hasta 24 h) y
  arranca cuando el PC vuelve.

## 5. Volver a los runners de GitHub

Si un día pagas los minutos: crea la variable de repositorio **`RUNNER_WINDOWS`** con el valor
`"windows-latest"` (con las comillas). Los trabajos de Windows vuelven a los de GitHub sin tocar nada más.

## Seguridad

- Un runner propio **solo en repositorios privados**: en uno público, cualquiera podría mandar un pull
  request que ejecute código en tu PC. Este repositorio es privado: está bien.
- El runner solo hace lo que dicen los workflows de este repositorio; los secretos (`TOKEN_PINDESK`) llegan
  solo al trabajo que los usa.
- La rama `microsoft-store` todavía tiene sus workflows con `windows-latest`; se pondrá al día cuando se
  junte `main` en ella.
