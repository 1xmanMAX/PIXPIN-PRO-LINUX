#!/bin/sh
# Copia el plugin de Flow Launcher y lo que usa al checkout del repositorio
# publico 1xmanMAX/PIXPIN_PRO_PLUGIN_FLOWLAUNCHER (docs/flow-tienda/README.md).
# Uso: herramientas/publicar-plugin-flow.sh <ruta del checkout publico>
set -eu
DEST="${1:?ruta del checkout del repositorio publico del plugin}"
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
rm -rf "$DEST/pindesk-lanzador" "$DEST/crates"
mkdir -p "$DEST/crates"
cp -r "$RAIZ/apps/pindesk-lanzador" "$DEST/pindesk-lanzador"
for c in pindesk-lecciones pindesk-frase pindesk-calculadora promax-core; do
  cp -r "$RAIZ/crates/$c" "$DEST/crates/$c"
done
find "$DEST/pindesk-lanzador" "$DEST/crates" -name target -type d -prune -exec rm -rf {} +
sed -i 's#path = "../../crates/#path = "../crates/#' "$DEST/pindesk-lanzador/Cargo.toml"
echo "Copiado. Sube la Version de $DEST/pindesk-lanzador/plugin/plugin.json, haz commit y la etiqueta vX.Y.Z."
