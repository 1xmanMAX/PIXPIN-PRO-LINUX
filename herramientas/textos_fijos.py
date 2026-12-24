#!/usr/bin/env python3
"""Textos escritos en el codigo, en espanol en los catorce idiomas (Android 0.249, `TextosFijosTest`).

Uso (desde la raiz del repositorio; solo la biblioteca estandar de Python 3):

    python3 herramientas/textos_fijos.py              # falla si aparece un texto fijo nuevo
    python3 herramientas/textos_fijos.py lista        # todos los que hay, con su linea
    python3 herramientas/textos_fijos.py cuenta       # cuantos quedan por archivo
    python3 herramientas/textos_fijos.py apuntar      # rehace la lista de pendientes con lo que hay
    python3 herramientas/textos_fijos.py prueba       # las pruebas del propio barrido

`idiomas.py` mira que cada clave este en cada idioma; lo que no ve es lo que ni siquiera pasa
por el catalogo: un `p.texto("Sincronizar", …)` sale en espanol aunque Windows este en aleman.
Este barrido lee las fuentes de la interfaz (`apps/pindesk/src` y los crates de la interfaz,
[`FUENTES`]) como lo haria a mano un `grep`, con un lector de Rust de verdad (comentarios,
cadenas crudas y caracteres sueltos):

- cuenta como texto un literal con una palabra de dos letras o mas con alguna minuscula, y que
  ademas parezca una frase: dos palabras, una mayuscula al principio o letras del espanol
  (`¿¡«»…` y acentos), quitando las plantillas (`{nombre}`, `{}`) y lo que no se traduce
  ([`NO_SE_TRADUCEN`]); las claves del catalogo (`sinc-titulo`), rutas y nombres de Windows
  no cuentan;
- no cuenta lo que no ve quien usa la app: las pruebas (`#[cfg(test)]`), los registros
  (`tracing::info!`, `debug!`…), los `assert!`/`panic!`/`expect(…)`, el `.context(…)` de un
  error y los atributos (`#[…]`).

Lo que aun queda esta en `herramientas/textos-fijos-pendientes.txt` (archivo, tabulador y texto,
uno por linea): **uno nuevo que no este ahi hace fallar el barrido** (va al catalogo, en los
catorce idiomas: `docs/idiomas.md`), y las pantallas ya arregladas ([`ARREGLADAS`]) no pueden
tener ninguno. Tras arreglar una pantalla, `apuntar` rehace la lista. Corre en la CI (`ci.yml`,
trabajo `textos`).
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
PENDIENTES = RAIZ / "herramientas" / "textos-fijos-pendientes.txt"

# Lo que pinta la interfaz: la app y los crates de pantallas.
FUENTES = [
    RAIZ / "apps" / "pindesk" / "src",
    RAIZ / "crates" / "pindesk-ui" / "src",
]

# Lo que se escribe igual en todos los idiomas: nombres propios y siglas.
NO_SE_TRADUCEN = [
    "PinDesk", "PixPin", "Windows", "Android", "Google", "Microsoft", "QR", "Wi-Fi", "WiFi", "PDF",
    "OK", "IA", "AI", "URL", "USB", "Bluetooth", "OneDrive", "Dropbox", "iCloud", "Vosk", "Whisper", "Silero",
    "Smart Turn", "Soniox", "Anki", "Anki2", "Excel", "Word", "PowerPoint", "Revit", "AutoCAD", "Excalidraw",
    "Calendar", "Gmail", "Notion", "GitHub", "Telegram", "WhatsApp", "Flow", "Markdown",
    # Las teclas, como las rotula Windows en el teclado.
    "Ctrl", "Alt", "Shift", "Mayús", "Esc", "Enter", "Intro", "Supr", "Tab", "Ág", "AvPág", "RePág", "Inicio",
    "Fin", "Espacio", "Win",
    # La marca de Windows de lo que llega de internet (`Zone.Identifier`).
    "ZoneId",
]

# Las pantallas de la auditoria que ya no tienen ni un texto escrito en el codigo (un nombre que acaba en `/` es
# la carpeta entera): Sincronizar con sus hilos y Copias, la Cuenta, la llamada, el panel del Horario, la barra
# comun y la pildora del agente.
ARREGLADAS = {
    "apps/pindesk/src/sincronizar.rs",
    "apps/pindesk/src/sincronizar/",
    "apps/pindesk/src/ajustes_cuenta.rs",
    "apps/pindesk/src/llamada.rs",
    "apps/pindesk/src/horario/panel.rs",
    "apps/pindesk/src/horario/asignaturas.rs",
    "apps/pindesk/src/cabecera.rs",
    "apps/pindesk/src/agente_global/pildora.rs",
    "crates/pindesk-ui/src/lo_que_hay_debajo.rs",
}


def arreglada(archivo: str) -> bool:
    return any(archivo == a or (a.endswith("/") and archivo.startswith(a)) for a in ARREGLADAS)

# Macros y metodos cuyos textos no ve quien usa la app.
MACROS_INTERNAS = {
    "trace", "debug", "info", "warn", "error", "log", "event", "span",
    "assert", "assert_eq", "assert_ne", "debug_assert", "debug_assert_eq", "debug_assert_ne",
    "panic", "unreachable", "todo", "unimplemented", "bail", "anyhow", "ensure", "eprintln",
    "println", "include_str", "include_bytes", "env", "concat", "debug_span", "info_span",
}
METODOS_INTERNOS = {
    "expect", "context", "with_context", "expect_err", "join", "env", "var", "var_os", "contains", "starts_with",
    "ends_with", "strip_prefix", "strip_suffix", "find", "split", "replace",
}
# Funciones de la app cuyo texto es un nombre para los registros.
FUNCIONES_INTERNAS = {"con_recursos", "name"}

PLANTILLA = re.compile(r"\{[^{}]*\}")
PALABRA = re.compile(r"[^\W\d_]{2,}")
CLAVE = re.compile(r"^-?[a-z][a-z0-9]*(?:[-_.][a-z0-9]+)+$")
ESPANOL = re.compile(r"[¿¡«»…áéíóúñÁÉÍÓÚÑü]")
TECNICO = re.compile(
    r"^(?:[a-z0-9_.\-/\\:*?%]+|[A-Za-z0-9_]+(?:::[A-Za-z0-9_]+)+|[\w.\-]+\.[a-z0-9]{1,5}|"
    r"https?://\S+|[A-Z0-9_]+|#[0-9a-fA-F]{3,8})$"
)


# Las familias de letra (DirectWrite las pide por su nombre).
LETRAS = re.compile(r"^(?:Segoe|Cascadia|Consolas|Arial|Calibri|Cambria|Times New Roman|Courier New|Georgia|Verdana|Tahoma)\b")


def es_texto(crudo: str) -> bool:
    """Si un literal es una frase para quien usa la app."""
    if LETRAS.match(crudo) or re.fullmatch(r"[A-Z][a-z]+(?:[A-Z][a-z0-9]*)+", crudo):
        return False
    # Lo de la maquina: nombres de archivo con plantilla, HTML, CSS, MIME, datos de trazados SVG.
    sin = PLANTILLA.sub("x", crudo.replace("{{", "").replace("}}", ""))
    if TECNICO.match(sin) or crudo.lstrip().startswith(("<", "@media", ".", "data:", ":root")) or "{{" in crudo:
        return False
    if re.match(r"^[Mm]\s?-?[0-9]", crudo) or (";" in crudo and "=" in crudo):
        return False
    t = crudo.replace("\\n", " ").replace("\\t", " ").replace("\\u{a0}", " ")
    t = t.replace("{{", "").replace("}}", "")
    t = PLANTILLA.sub(" ", t)
    for p in NO_SE_TRADUCEN:
        t = re.sub(r"(?<![\w-])" + re.escape(p) + r"(?![\w-])", " ", t)
    t = t.strip()
    if not t or CLAVE.match(t) or TECNICO.match(t):
        return False
    palabras = PALABRA.findall(t)
    if not palabras or not any(any(c.islower() for c in w) for w in palabras):
        return False
    # Nombres de Windows, clases y tipos: una palabra en CamelCase sin espacios.
    if " " not in t and re.fullmatch(r"[A-Z][a-z]+(?:[A-Z][a-z0-9]*)+", t):
        return False
    if ESPANOL.search(t):
        return True
    if len(palabras) >= 2 and " " in t:
        return True
    return t[0].isupper() and len(palabras) == 1 and len(t) >= 3


class Lector:
    """Un lector de Rust minimo: da los literales de cadena con su linea, saltando comentarios,
    caracteres sueltos, las pruebas, los atributos y lo que va dentro de las macros y metodos
    internos."""

    def __init__(self, fuente: str):
        self.s = fuente
        self.n = len(fuente)
        self.i = 0
        self.linea = 1

    def _avanzar(self, k: int) -> str:
        trozo = self.s[self.i:self.i + k]
        self.linea += trozo.count("\n")
        self.i += k
        return trozo

    def literales(self) -> list[tuple[int, str]]:
        r: list[tuple[int, str]] = []
        # Pila de parentesis: True si lo de dentro es interno.
        pila: list[bool] = []
        # Lo de un `#[cfg(test)]` hasta que cierre su llave.
        en_pruebas_hasta: int | None = None
        llaves = 0
        pendiente_pruebas = False
        ultimo_ident = ""
        antes_punto = False
        s = self.s
        while self.i < self.n:
            c = s[self.i]
            if s.startswith("//", self.i):
                fin = s.find("\n", self.i)
                self._avanzar((fin if fin >= 0 else self.n) - self.i)
                continue
            if s.startswith("/*", self.i):
                prof, j = 1, self.i + 2
                while j < self.n and prof:
                    if s.startswith("/*", j):
                        prof, j = prof + 1, j + 2
                    elif s.startswith("*/", j):
                        prof, j = prof - 1, j + 2
                    else:
                        j += 1
                self._avanzar(j - self.i)
                continue
            if s.startswith("#[", self.i) or s.startswith("#![", self.i):
                inicio = self.i
                j = s.index("[", self.i) + 1
                prof = 1
                while j < self.n and prof:
                    if s[j] == "[":
                        prof += 1
                    elif s[j] == "]":
                        prof -= 1
                    elif s[j] == '"':
                        j += 1
                        while j < self.n and s[j] != '"':
                            j += 2 if s[j] == "\\" else 1
                    j += 1
                atributo = s[inicio:j]
                if re.search(r"cfg\(\s*test\s*\)", atributo) or re.search(r"cfg\(all\(test", atributo):
                    pendiente_pruebas = True
                self._avanzar(j - self.i)
                continue
            m = re.match(r"(b?r)(#*)\"", s[self.i:self.i + 40])
            if m and (self.i == 0 or not (s[self.i - 1].isalnum() or s[self.i - 1] == "_")):
                cierre = '"' + m.group(2)
                ini = self.i + len(m.group(0))
                fin = s.find(cierre, ini)
                fin = self.n if fin < 0 else fin
                linea = self.linea
                contenido = s[ini:fin]
                self._avanzar(fin + len(cierre) - self.i)
                if not m.group(1).startswith("b"):
                    self._apuntar(r, linea, contenido, pila, en_pruebas_hasta)
                continue
            if c == '"' or (c == "b" and s.startswith('b"', self.i)):
                ini = self.i + (2 if c == "b" else 1)
                j = ini
                while j < self.n and s[j] != '"':
                    j += 2 if s[j] == "\\" else 1
                linea = self.linea
                contenido = s[ini:j]
                self._avanzar(j + 1 - self.i)
                if c != "b":
                    self._apuntar(r, linea, contenido, pila, en_pruebas_hasta)
                continue
            if c == "'":
                # Un caracter suelto ('a', '\n', '\u{1F600}') o una vida ('a).
                m = re.match(r"'(?:\\u\{[0-9a-fA-F]+\}|\\.|[^\\'])'", s[self.i:self.i + 12])
                if m:
                    self._avanzar(len(m.group(0)))
                    continue
                self._avanzar(1)
                continue
            if c.isalpha() or c == "_":
                m = re.match(r"[A-Za-z_][A-Za-z0-9_]*", s[self.i:])
                palabra = m.group(0)
                self._avanzar(len(palabra))
                antes_punto_ahora = antes_punto
                antes_punto = False
                ultimo_ident = ("." if antes_punto_ahora else "") + palabra
                if palabra == "mod" or palabra == "fn" or palabra == "impl":
                    pass
                continue
            if c == "!" and s.startswith("!(", self.i) or c == "!" and s.startswith("![", self.i) or (
                c == "!" and s.startswith("!{", self.i)
            ):
                interno = ultimo_ident.lstrip(".") in MACROS_INTERNAS
                self._avanzar(1)
                abre = s[self.i]
                self._avanzar(1)
                pila.append(interno or (bool(pila) and pila[-1]))
                if abre == "{":
                    llaves += 1
                ultimo_ident = ""
                continue
            if c == "(" or c == "[":
                interno = (ultimo_ident.startswith(".") and ultimo_ident[1:] in METODOS_INTERNOS) or (
                    ultimo_ident in FUNCIONES_INTERNAS
                )
                pila.append(interno or (bool(pila) and pila[-1]))
                ultimo_ident = ""
                self._avanzar(1)
                continue
            if c == ")" or c == "]":
                if pila:
                    pila.pop()
                ultimo_ident = ""
                self._avanzar(1)
                continue
            if c == "{":
                llaves += 1
                if pendiente_pruebas and en_pruebas_hasta is None:
                    en_pruebas_hasta = llaves
                pendiente_pruebas = False
                ultimo_ident = ""
                self._avanzar(1)
                continue
            if c == "}":
                if en_pruebas_hasta is not None and llaves == en_pruebas_hasta:
                    en_pruebas_hasta = None
                llaves -= 1
                ultimo_ident = ""
                self._avanzar(1)
                continue
            if c == ";":
                # `#[cfg(test)] use …;` o `#[cfg(test)] const …;`: el atributo acaba aqui.
                if en_pruebas_hasta is None:
                    pendiente_pruebas = False
                ultimo_ident = ""
                self._avanzar(1)
                continue
            if c == ".":
                antes_punto = True
                self._avanzar(1)
                continue
            if not c.isspace():
                ultimo_ident = ""
                antes_punto = False
            self._avanzar(1)
        return r

    @staticmethod
    def _apuntar(r, linea, contenido, pila, en_pruebas_hasta):
        if en_pruebas_hasta is not None or (pila and pila[-1]):
            return
        # Las continuaciones de linea (`\` al final) se juntan como en Rust.
        contenido = re.sub(r"\\\n\s*", "", contenido)
        if es_texto(contenido):
            r.append((linea, contenido.replace("\n", "\\n").replace("\t", "\\t")))


MOD_DE_PRUEBAS = re.compile(r"#\[cfg\((?:all\()?test[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;")


def de_pruebas(archivos: list[Path]) -> set[Path]:
    """Los archivos que son modulos de pruebas (`#[cfg(test)] mod pruebas;` en su padre) y lo que cuelga de ellos."""
    raices: set[Path] = set()
    for f in archivos:
        texto = f.read_text(encoding="utf-8")
        hijos = f.parent if f.name in ("main.rs", "lib.rs", "mod.rs") else f.parent / f.stem
        for m in MOD_DE_PRUEBAS.finditer(texto):
            raices.add(hijos / f"{m.group(1)}.rs")
            raices.add(hijos / m.group(1))
    return {f for f in archivos if f in raices or any(r in f.parents for r in raices)}


# Lo que no es de la interfaz aunque viva con ella: los textos de ejemplo y los bancos de pruebas del asistente.
NO_ES_INTERFAZ = re.compile(r"(?:^|/)(?:muestras|corpus|banco)(?:_[a-z_]+)?\.rs$")


def barrer() -> list[tuple[str, int, str]]:
    hallazgos: list[tuple[str, int, str]] = []
    for base in FUENTES:
        archivos = sorted(base.rglob("*.rs"))
        fuera = de_pruebas(archivos)
        for f in archivos:
            nombre = f.relative_to(RAIZ).as_posix()
            if f in fuera or NO_ES_INTERFAZ.search(nombre):
                continue
            for linea, texto in Lector(f.read_text(encoding="utf-8")).literales():
                hallazgos.append((nombre, linea, texto))
    return hallazgos


def pendientes() -> set[str]:
    if not PENDIENTES.is_file():
        return set()
    return {
        l for l in PENDIENTES.read_text(encoding="utf-8").splitlines() if l.strip() and not l.startswith("#")
    }


def comprobar() -> int:
    todo = barrer()
    ya = pendientes()
    mal = [h for h in todo if arreglada(h[0])]
    nuevos = [h for h in todo if f"{h[0]}\t{h[2]}" not in ya and not arreglada(h[0])]
    codigo = 0
    if mal:
        codigo = 1
        print("Textos escritos en el codigo en las pantallas arregladas (van al catalogo, en los catorce idiomas):")
        for a, l, t in mal:
            print(f"  {a}:{l}: «{t}»")
    if nuevos:
        codigo = 1
        print(
            "Textos nuevos escritos en el codigo: pasalos al catalogo (los catorce idiomas, docs/idiomas.md), o si "
            "de verdad no se traducen, a NO_SE_TRADUCEN de herramientas/textos_fijos.py:"
        )
        for a, l, t in nuevos:
            print(f"  {a}:{l}: «{t}»")
    if codigo == 0:
        sobran = len(ya - {f"{h[0]}\t{h[2]}" for h in todo})
        print(f"Sin textos fijos nuevos ({len(todo)} pendientes de antes" + (f"; {sobran} ya arreglados en la lista" if sobran else "") + ").")
    return codigo


def apuntar() -> None:
    lineas = sorted({f"{a}\t{t}" for a, _, t in barrer() if not arreglada(a)})
    PENDIENTES.write_text(
        "# Textos escritos en el codigo que aun no pasan por el catalogo (archivo, tabulador, texto).\n"
        "# Ver herramientas/textos_fijos.py; se rehace con `python3 herramientas/textos_fijos.py apuntar`.\n"
        + "\n".join(lineas)
        + "\n",
        encoding="utf-8",
    )
    print(f"{len(lineas)} textos pendientes apuntados en {PENDIENTES.relative_to(RAIZ)}")


def pruebas() -> int:
    casos_si = ["Sincronizar", "Al día con {}", "No se pudo con ninguno.", "Ronda {ronda} de {rondas} · ", "¿Seguir?"]
    casos_no = [
        "{}:{:02}", "{h}:00", "«{oido}»", "PinDesk", "192.168.1.20:47474", "ABCDE-23456", "sinc-titulo",
        "Segoe UI", "PinDeskOverlay", "ajustes.toml", "https://pindesk.app", "#ffaa00", "%APPDATA%", "", " · ",
        "std::io", "A",
    ]
    fallos = [c for c in casos_si if not es_texto(c)] + [c for c in casos_no if es_texto(c)]
    # El lector: comentarios, pruebas, registros y crudas.
    fuente = '''
// "Comentado no cuenta"
/* "Ni esto" */
fn f() {
    p.texto("Hola mundo", 1.0);
    let c = '"';
    tracing::info!("Esto es un registro con {x}", x = 1);
    let e = algo.context("No se pudo abrir")?;
    let r = r#"Una cruda con "comillas""#;
    let t = format!("Ronda {} de {}", 1, 2);
}
#[cfg(test)]
mod pruebas {
    fn g() { p.texto("En las pruebas no", 1.0); }
}
fn h() { p.texto("Después de las pruebas", 1.0); }
'''
    vistos = [t for _, t in Lector(fuente).literales()]
    esperados = ["Hola mundo", 'Una cruda con "comillas"', "Ronda {} de {}", "Después de las pruebas"]
    if vistos != esperados:
        fallos.append(f"lector: {vistos!r} != {esperados!r}")
    if len(barrer()) < 10:
        fallos.append("el barrido no encuentra casi nada")
    for f in fallos:
        print(f"FALLA: {f!r}")
    print("pruebas del barrido: " + ("bien" if not fallos else f"{len(fallos)} fallos"))
    return 1 if fallos else 0


def main(argv: list[str]) -> int:
    orden = argv[1] if len(argv) > 1 else "comprobar"
    if orden == "comprobar":
        return pruebas() or comprobar()
    if orden == "prueba":
        return pruebas()
    if orden == "apuntar":
        apuntar()
        return 0
    if orden == "lista":
        for a, l, t in barrer():
            print(f"{a}:{l}: «{t}»")
        return 0
    if orden == "cuenta":
        cuenta: dict[str, int] = {}
        for a, _, _ in barrer():
            cuenta[a] = cuenta.get(a, 0) + 1
        for a, n in sorted(cuenta.items(), key=lambda x: -x[1]):
            print(f"{n:5}  {a}")
        print(f"{sum(cuenta.values()):5}  en total")
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
