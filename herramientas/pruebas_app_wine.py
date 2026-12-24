#!/usr/bin/env python3
"""Las pruebas de la app de Windows (`apps/pindesk`), en Linux y con wine.

    python3 herramientas/pruebas_app_wine.py                  # compila y las corre todas
    python3 herramientas/pruebas_app_wine.py panel_dibujo::   # solo las que lo llevan en el nombre
    python3 herramientas/pruebas_app_wine.py --sin-compilar   # con el .exe de la ultima vez

Hace falta mingw-w64, `rustup target add x86_64-pc-windows-gnu` y wine de 64
bits. Respeta `CARGO_TARGET_DIR`.

Wine no tiene todo lo de Windows: lo que falla por eso esta en
`pruebas-app-wine-conocidos.txt`, cada prueba con su causa. Sale con error si
falla (o se cuelga) una que NO esta en la lista. Una que falla se repite a
solas: si entonces pasa era la maquina cargada (las que miden tiempos) y se
dice, pero no cuenta como fallo.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
DESTINO = "x86_64-pc-windows-gnu"
CONOCIDOS = Path(__file__).with_name("pruebas-app-wine-conocidos.txt")
# Los nombres van en la linea de ordenes, que en Windows tiene tope.
POR_TANDA = 120
RESULTADO = re.compile(r"^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED|ignored)", re.M)


def leer_conocidos():
    """`prueba | causa` por linea; `#` y las vacias no cuentan."""
    v = {}
    for linea in CONOCIDOS.read_text(encoding="utf-8").splitlines():
        if linea.strip() and not linea.startswith("#"):
            nombre, _, causa = linea.partition("|")
            if not causa.strip():
                sys.exit(f"{CONOCIDOS.name}: «{nombre.strip()}» no dice su causa")
            v[nombre.strip()] = causa.strip()
    return v


def compilar(hilos):
    orden = ["cargo", "test", "--no-run", "-p", "pindesk", "--target", DESTINO]
    orden += ["--message-format=json-render-diagnostics"]
    if hilos:
        orden += ["-j", str(hilos)]
    r = subprocess.run(orden, cwd=RAIZ, stdout=subprocess.PIPE, text=True)
    if r.returncode:
        sys.exit("no compila")
    exes, dll = {}, None
    for linea in r.stdout.splitlines():
        m = json.loads(linea)
        if m.get("executable") and m.get("profile", {}).get("test"):
            exes[m["target"]["name"]] = m["executable"]
        if m.get("reason") == "build-script-executed" and "webview2-com-sys" in m["package_id"]:
            dll = str(Path(m["out_dir"]) / "x64" / "WebView2Loader.dll")
    return {"exes": exes, "dll": dll}


class Wine:
    """Un wine con su propia carpeta de usuario, para no pisarse con otro."""

    def __init__(self, base, n):
        self.prefijo = base / f"wine-{n}"
        self.programa = next(
            (p for p in ("/usr/lib/wine/wine64", shutil.which("wine64"), shutil.which("wine")) if p and os.path.exists(p)),
            None,
        ) or sys.exit("no hay wine")
        # Sin LC_ALL en UTF-8, wine no crea ficheros con tildes. Y nada mas
        # del entorno: las claves y los proxys de fuera cambian lo que se prueba.
        self.entorno = {
            "HOME": str(base),
            "PATH": "/usr/bin:/bin",
            "WINEPREFIX": str(self.prefijo),
            "WINEDEBUG": "-all",
            "LC_ALL": "C.UTF-8",
            "WINEDLLOVERRIDES": "winemenubuilder.exe,mscoree,mshtml=d",
        }

    def preparar(self):
        subprocess.run([self.programa, "wineboot", "-i"], env=self.entorno, timeout=300,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def cerrar(self):
        subprocess.run(["wineserver", "-k"], env=self.entorno,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def correr(self, exe, args, limite):
        """Lo que escribio, y si acabo a tiempo. A un fichero y no por una
        tuberia: un proceso hijo que se quede la mantendria abierta."""
        with tempfile.TemporaryFile() as f:
            p = subprocess.Popen([self.programa, str(exe), *args], env=self.entorno,
                                 cwd=self.prefijo.parent, stdin=subprocess.DEVNULL,
                                 stdout=f, stderr=subprocess.STDOUT)
            try:
                p.wait(limite)
                a_tiempo = True
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
                a_tiempo = False
            f.seek(0)
            return f.read().decode("utf-8", "replace").replace("\r\n", "\n"), a_tiempo


def mensajes(salida):
    """El mensaje de cada prueba que fallo."""
    v = {}
    for m in re.finditer(r"^---- (\S+) stdout ----\n(.*?)(?=^---- |^failures:\n|\Z)", salida, re.M | re.S):
        v[m[1]] = m[2].strip()
    return v


def tanda(wine, exe, nombres, hilos, limite):
    """`{prueba: (como, mensaje)}`: ok, ignored, falla, cuelga o cargada."""
    salida, _ = wine.correr(exe, ["--exact", f"--test-threads={hilos}", *nombres], limite)
    como = {n: (r, "") for n, r in RESULTADO.findall(salida) if r != "FAILED"}
    # Lo que fallo y lo que no llego a decir nada (se colgo, o el proceso se
    # cayo y se lo llevo por delante), de una en una.
    for n in nombres:
        if n in como:
            continue
        s, a_tiempo = wine.correr(exe, ["--exact", n], 90)
        r = dict(RESULTADO.findall(s)).get(n)
        if r == "ok":
            como[n] = ("cargada", "")
        elif not a_tiempo:
            como[n] = ("cuelga", s[-1500:])
        else:
            como[n] = ("falla", mensajes(s).get(n) or f"el proceso se cayo:\n{s[-1500:]}")
    return como


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("filtros", nargs="*", help="trozos del nombre; sin ninguno, todas")
    a.add_argument("--sin-compilar", action="store_true")
    a.add_argument("-j", type=int, help="hilos de cargo")
    a.add_argument("--procesos", type=int, default=2, help="cuantos wine a la vez")
    a.add_argument("--limite", type=int, default=420, help="segundos por tanda")
    a.add_argument("--registro", type=Path, help="donde dejar todos los mensajes")
    o = a.parse_args()

    conocidos = leer_conocidos()
    apunte = Path(os.environ.get("CARGO_TARGET_DIR", RAIZ / "target")) / "pruebas-app-wine.json"
    if o.sin_compilar:
        hecho = json.loads(apunte.read_text())
    else:
        hecho = compilar(o.j)
        apunte.write_text(json.dumps(hecho))

    fuera = {}
    with tempfile.TemporaryDirectory(prefix="pindesk-wine-", ignore_cleanup_errors=True) as t:
        base = Path(t)
        wines = [Wine(base, n) for n in range(max(1, o.procesos))]
        try:
            for w in wines:
                w.preparar()
            if hecho["dll"]:
                shutil.copy(hecho["dll"], base)
            trabajo = []
            for binario, exe in sorted(hecho["exes"].items()):
                copia = shutil.copy(exe, base / f"{binario}.exe")
                lista, bien = wines[0].correr(copia, ["--list"], 120)
                todas = re.findall(r"^(\S+): test$", lista, re.M)
                if not bien or not re.search(r"^\d+ tests?, ", lista, re.M):
                    sys.exit(f"{binario} no arranca con wine:\n{lista[-2000:]}")
                nombres = [n for n in todas if not o.filtros or any(f in n for f in o.filtros)]
                trabajo += [(binario, copia, nombres[i:i + POR_TANDA]) for i in range(0, len(nombres), POR_TANDA)]
            hilos = max(1, (os.cpu_count() or 2) // len(wines))

            def uno(n):
                while trabajo:
                    try:
                        binario, exe, nombres = trabajo.pop(0)
                    except IndexError:
                        break
                    r = tanda(wines[n], exe, nombres, hilos, o.limite)
                    # Las de `tests/`, con el nombre de su fichero delante.
                    delante = "" if binario == "pindesk" else f"{binario}/"
                    fuera.update({delante + k: v for k, v in r.items()})
                    print(f"  {len(fuera)} hechas", file=sys.stderr, flush=True)

            with ThreadPoolExecutor(len(wines)) as p:
                list(p.map(uno, range(len(wines))))
        finally:
            for w in wines:
                w.cerrar()

    de = lambda *q: sorted(n for n, (c, _) in fuera.items() if c in q)
    malas = de("falla", "cuelga")
    if o.registro:
        o.registro.write_text("".join(f"=== {n} ({fuera[n][0]})\n{fuera[n][1]}\n\n" for n in malas), encoding="utf-8")
    nuevas = [n for n in malas if n not in conocidos]
    for n in nuevas:
        print(f"\nNUEVO ({fuera[n][0]}): {n}\n{fuera[n][1]}")
    for n in de("cargada"):
        print(f"a solas pasa (maquina cargada, o estado compartido con otra prueba): {n}")
    for n in sorted(set(conocidos) & set(de("ok", "cargada"))):
        print(f"ya pasa, quitala de {CONOCIDOS.name}: {n}")
    if not o.filtros:
        for n in sorted(set(conocidos) - set(fuera)):
            print(f"ya no existe, quitala de {CONOCIDOS.name}: {n}")
    print(f"\n{len(de('ok', 'cargada'))} pasan, {len(malas) - len(nuevas)} fallan por wine (sabidas), "
          f"{len(nuevas)} fallos nuevos, {len(de('ignored'))} ignoradas")
    return 1 if nuevas else 0


if __name__ == "__main__":
    sys.exit(main())
