# Las tres ramas principales (7-nov-2026)

Como Android (su `docs/ramas.md`): «mantén 3 versiones: una que lo tenga todo completo, otra para la tienda y otra
con las funciones restringidas. Que sean como 3 ramas principales». En Windows la de la tienda es la de la Microsoft
Store. (Antes eran dos, del 1-nov: `main` y `microsoft-store`; la tercera es la del relanzamiento, con el servidor y
las cuentas de Android: [licencias.md](licencias.md).)

| Rama | Edición (`edicion.txt`) | Qué es | Qué sale de ella |
|---|---|---|---|
| **`main`** | `completa` | **El código general, con todo abierto.** Aquí entra **todo lo nuevo**. | El ZIP `v<versión>-prueba` (`entrega.yml` sobre `main`; con «estable», `v<versión>`) |
| **`restringida`** | `restringida` | `main` con `edicion.txt` = `restringida`: el **catálogo del servidor** decide qué se ve (de fábrica, desde la revisión 3: visores, tareas y cuenta). Es la del relanzamiento, con cuentas, Pro y las funciones que se abren semana a semana. **Es la que se vende.** | El ZIP `v<versión>-restringida` (`entrega.yml` sobre `restringida`), y en el repositorio público `1xmanMAX/PINDESK-` como `PinDesk-Windows-x64-Setup.exe` (el instalador, el que enlaza la web) y `PinDesk-Windows-x64.zip` (etiqueta `windows-v<versión>`) |
| **`microsoft-store`** | `completa` | `main` **más** lo que pide la Store y nada más: el paquete MSIX y su manifiesto, la tarea de inicio del paquete en vez del registro, sin actualizarse sola, los permisos (capabilities) y lo que la certificación obligue a cambiar. | El `.msix` que se sube a Partner Center (`tienda.yml`, Releases `v<versión>-store`) |

## Cómo se diferencian

- **La edición** está en `edicion.txt` (raíz del repositorio, una palabra) y llega al programa al compilar
  (`crates/pindesk-cuenta/build.rs` → `pindesk_cuenta::edicion()`), como `app/edicion.txt` → `BuildConfig.EDICION`
  en Android. En la completa todo se ve y se usa y el catálogo no manda (no hay «Qué incluye Pro» ni la hoja
  «Función Pro»). La cuenta de Google y el asistente con cupo siguen funcionando si la compilación trae el servidor.
- `restringida` **solo cambia ese fichero**. `main` no lo vuelve a tocar, así que juntar `main` en `restringida`
  nunca choca.
- `microsoft-store` no se actualiza sola: `pindesk_cuenta::ACTUALIZARSE_SOLA` (`crates/pindesk-cuenta/src/config.rs`)
  es `true` en `main` y esa rama lo pone a `false` (la Store actualiza ella y no deja instalar por fuera). Tampoco
  vende nada por fuera de la tienda: es la completa.

## Reglas

1. **Todo se desarrolla en `main`** (o en ramas que se unen a `main`). Nunca se programa una función nueva
   directamente en `restringida` ni en `microsoft-store`.
2. **`main` fluye hacia las otras dos, nunca al revés**: `git checkout restringida && git merge main` y
   `git checkout microsoft-store && git merge main`. Ni `restringida` ni `microsoft-store` se juntan nunca en `main`.
3. En `microsoft-store` solo cambia **lo mínimo** que exige la Store, en ficheros propios cuando se pueda (`tienda/`,
   el manifiesto, un módulo `tienda.rs`), para que unir `main` no choque. Un cambio que solo es de la restringida, en
   `restringida` (casi nunca hace falta: lo decide el catálogo desde el panel).
4. Si una restricción de la Store obliga a quitar o cambiar algo, se quita **solo en `microsoft-store`**; en `main`
   sigue como está.
5. La versión (`[workspace.package] version` de `Cargo.toml`) sube en `main` y las otras la heredan al juntar.
6. Los agentes de los otros aparatos (Android, Mac, iPad) siguen leyendo `main`: la sincronización y los formatos son
   los mismos en las tres ramas.

## Crear `restringida` (una vez)

Desde un `main` al día:

```sh
git checkout main && git pull
git checkout -b restringida
printf 'restringida\n' > edicion.txt
git commit -am "restringida: la edicion restringida (edicion.txt), el catalogo decide"
git push -u origin restringida
```

Y para publicar su entrega: Actions → Entrega → Run workflow → rama `restringida`, con «Publicar» marcado.

## Las releases públicas y actualizarse sola: `1xmanMAX/PINDESK-` (7-nov-2026)

Como Android v0.179.0 (su `docs/ramas.md` y `cuenta/Actualizar.kt`):

- En `1xmanMAX/PINDESK-` van **solo las versiones publicadas de la edición restringida** (`v<versión>`, con
  `PinDesk-Windows-x64.zip`; las de Android, en el mismo repositorio, con su APK). Las de prueba siguen en este
  repositorio (`v<versión>-prueba` y `v<versión>-restringida`).
- **Las apps se actualizan solas desde las releases** (`pindesk_licencia::version::de_github`, usado por
  `crates/pindesk-cuenta/src/actualizacion.rs`) cuando el servidor de PinDesk no dice una versión para Windows (o
  no hay servidor):
  - la **restringida** mira las releases publicadas de `PINDESK-` (sin borrador, prerelease ni sufijo en la
    etiqueta) por `https://api.github.com/repos/1xmanMAX/PINDESK-/releases`;
  - la **completa** mira, como Android, las `v<versión>-prueba` de su propio repositorio (`PIXPIN_PRO_WINDOWS`).
    **Este repositorio es privado**: sin token, GitHub contesta 404 a la API y a las descargas, así que en la
    práctica la completa no se actualiza sola desde GitHub (no hay versión, no sale ningún aviso ni error; queda una
    línea en el registro). Si algún día se publica, o con la versión del servidor (panel → Versión → Windows),
    funciona sin cambiar nada.
  - Solo se ofrece una release con su ZIP y la **huella SHA-256 que calcula GitHub** (`digest`, `sha256:…`); se baja,
    se comprueba la huella y se instala con el mismo `Instalar.cmd` de siempre; desde 0.24, si la release trae
    `PinDesk-Windows-x64-Setup.exe` con su huella, ese, con `/S` ([distribucion.md](distribucion.md)). Las releases de Android (sin ZIP de
    Windows) se saltan aunque tengan números más altos. «[obligatoria]» en las notas la hace obligatoria.
  - Se mira al arrancar y cada 6 horas, también sin servidor. En `microsoft-store`, nunca (`ACTUALIZARSE_SOLA`).
- **Publicar**: Actions → Entrega → rama `restringida` → «Publicar» (y «obligatoria» si hace falta). Necesita el
  secreto **`TOKEN_PINDESK`**, el mismo nombre y el mismo token que en Android: un token *fine-grained* con acceso
  solo a `PINDESK-` y *Contents: Read and write*. Vale también el nombre de antes, `PINDESK_PUBLICO_TOKEN`
  ([distribucion.md](distribucion.md)).
- **Etiquetas en `PINDESK-`**: Windows publica `windows-v<versión>` y Android `v<versión>`, así no comparten
  release. Android salta las etiquetas con guion, y Windows quita el `windows-` antes de comparar.

## Los flujos de la Store también están en `main`

GitHub solo deja lanzar a mano (`workflow_dispatch`) un flujo que exista en la rama por defecto. Por eso
`.github/workflows/tienda.yml` y `capturas-tienda.yml` están también en `main`, pero se lanzan con
`ref: microsoft-store`: compilan y empaquetan lo de esa rama. En `main` no cambian nada de la app. `entrega.yml` se
lanza sobre `main` o `restringida` (se elige la rama en «Run workflow») y mira `edicion.txt` para saber cuál es.
