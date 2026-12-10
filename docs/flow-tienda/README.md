# El plugin de Flow Launcher en la tienda de plugins

- **Código y releases (público):** `1xmanMAX/PIXPIN_PRO_PLUGIN_FLOWLAUNCHER`. Lleva solo el plugin
  (`pindesk-lanzador`) y lo que usa: `pindesk-lecciones`, `pindesk-frase`, `pindesk-calculadora` y `promax-core`
  (el motor de Calculator PROMAX, MIT). Nada más de PinDesk.
- **Publicar una versión:** `herramientas/publicar-plugin-flow.sh <checkout del repo público>` copia lo de aquí,
  se sube la `Version` de `plugin.json`, commit, y una etiqueta `vX.Y.Z` igual: su `release.yml` compila y publica
  `PinDesk-X.Y.Z.zip` (`plugin.json`, `Images\` y `pindesk-lanzador.exe` en la raíz).
- **Entrar en la tienda (una vez):** un pull request a `Flow-Launcher/Flow.Launcher.PluginsManifest` que añada
  `plugins/PinDesk-8ABF9A87927D461EA54F3F6082337EF2.json` (el de esta carpeta) cuando la release `v1.0.0` ya exista.
  Lo aprueba el equipo de Flow (días a una semana). Después, su CI mira las releases cada 3 horas y actualiza sola.
- **Reglas:** `plugin.json` con ID, ActionKeywords, Name, Description, Author, Version, Language (`Executable`),
  Website, ExecuteFileName (`.exe`) e IcoPath (`.png`); el icono de la tienda por CDN (jsDelivr); publicación con
  GitHub Actions obligatoria; VirusTotal revisa el ZIP; nada de malware, piratería, engaños o suplantación.
