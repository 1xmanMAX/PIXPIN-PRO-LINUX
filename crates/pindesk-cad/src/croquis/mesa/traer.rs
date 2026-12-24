//! **Lo que se trae de fuera a la mesa**: una imagen para calcar encima
//! (`ponerImagen` del movil) o un modelo BIM a
//! escala (`ponerModelo`). El fichero ya esta en su sitio, donde lo busca
//! la sincronizacion; aqui solo se pone en el espacio.

use super::*;

/// Lo que ocupa de la vista lo recien puesto.
const PARTE_DE_LA_VISTA: f64 = 0.45;

impl Mesa {
    /// En el plano de trabajo, en medio de la vista y derecha en el (el movil
    /// la pone de cara; aqui hay planos para calcar a escala). Queda elegida.
    /// `proporcion`: su alto entre su ancho.
    pub fn poner_imagen(&mut self, ruta: &str, proporcion: f64, m: &Mirada) -> bool {
        let medio = Pt {
            x: m.ancho as f64 / 2.0,
            y: m.alto as f64 / 2.0,
        };
        let (centro, normal) = self
            .en_el_plano(medio, m, None)
            .unwrap_or((self.nivel, self.plano.ejes().2));
        let (u, v) = self.ejes_en(normal);
        let ancho = m.por_pixel(centro) * m.ancho as f64 * PARTE_DE_LA_VISTA;
        let x = por(u, ancho / 2.0);
        let y = por(v, ancho / 2.0 * proporcion.clamp(0.05, 20.0));
        let q = [
            mas(menos(centro, x), y),
            mas(mas(centro, x), y),
            menos(mas(centro, x), y),
            menos(menos(centro, x), y),
        ];
        let mut o = Objeto::nuevo();
        let id = nuevo_id();
        o.poner("id", Json::cadena(id.clone()));
        o.poner("ruta", Json::cadena(ruta));
        o.poner(
            "esquinas",
            Json::Lista(q.map(|p| punto_json(limpio(p))).to_vec()),
        );
        self.traido("imagenes", o, id)
    }

    /// Con la base en el suelo y donde se mira, a escala: un metro suyo, uno
    /// del croquis. El mismo otra vez no se apila: se ensena y se elige el que
    /// ya estaba (`false`).
    pub fn poner_modelo(
        &mut self,
        ruta: &str,
        nombre: &str,
        caja: [f64; 6],
        triangulos: usize,
        m: &Mirada,
    ) -> bool {
        let ya =
            self.c.modelos.iter().find(|x| {
                x.nombre == nombre && x.triangulos == triangulos as i64 && x.caja == caja
            });
        if let Some((id, oculto)) = ya.map(|x| (x.id.clone(), x.oculto)) {
            self.cancelar();
            self.herramienta = Herramienta::Elegir;
            self.elegidos = [id].into();
            if oculto {
                self.en_lo_elegido(&["modelos"], |_, o| {
                    o.quitar("oculto");
                });
            }
            return false;
        }
        let o3 = mas(de_v(m.orbita.objetivo), de_v(m.origen));
        let eje = |x: f64, y: f64, z: f64| punto_json(p3(x * METRO, y * METRO, z * METRO));
        let mut o = Objeto::nuevo();
        let id = nuevo_id();
        o.poner("id", Json::cadena(id.clone()));
        o.poner("ruta", Json::cadena(ruta));
        o.poner("nombre", Json::cadena(nombre));
        o.poner("origen", punto_json(limpio(p3(o3.x, o3.y, 0.0))));
        o.poner("ejeX", eje(1.0, 0.0, 0.0));
        o.poner("ejeY", eje(0.0, 1.0, 0.0));
        o.poner("ejeZ", eje(0.0, 0.0, 1.0));
        let centro = p3(
            (caja[0] + caja[3]) / 2.0,
            (caja[1] + caja[4]) / 2.0,
            caja[2],
        );
        o.poner("centro", punto_json(centro));
        o.poner("caja", Json::Lista(caja.map(numero).to_vec()));
        o.poner("triangulos", Json::numero(triangulos as i64));
        if let Some(g) = self.capa().map(str::to_string) {
            o.poner("grupo", Json::cadena(g));
        }
        self.traido("modelos", o, id)
    }

    /// El modelo que hay bajo el raton, por su caja: el mas cercano.
    pub(super) fn modelo_en(&self, p: Pt, m: &Mirada) -> Option<String> {
        let r = m.rayo(p);
        let a_la_vista = self.c.modelos.iter().filter(|x| !x.oculto);
        a_la_vista
            .filter_map(|x| Some((x.corte_de_la_caja(&r)?, &x.id)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id.clone())
    }

    /// Lo anade y lo deja elegido, para colocarlo.
    fn traido(&mut self, lista: &str, o: Objeto, id: String) -> bool {
        self.cancelar();
        let c = self.doc.anadir(lista, o);
        let hecho = self.anotar(c.into_iter().collect());
        self.herramienta = Herramienta::Elegir;
        self.elegidos = [id].into();
        hecho
    }
}
