//! **Varios guardados dentro de la misma vuelta** (dic-2026): el segundo
//! sustituia al primero en lo pendiente, y si la vuelta escribia encima sin
//! haber visto el primero, ese trazo se perdia. A mano los casos con nombre,
//! y al azar todos los demas, para lienzo y para croquis.

use std::collections::BTreeMap;

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Clase {
    Lienzo,
    Croquis,
}

const CLASES: [Clase; 2] = [Clase::Lienzo, Clase::Croquis];

/// El mayor de los `pc<n>`, como los daba el PC hasta dic-2026.
fn ultimo_numero<'a>(ids: impl Iterator<Item = &'a str>) -> u64 {
    ids.filter_map(|i| u64::from_str_radix(i.strip_prefix("pc")?, 16).ok())
        .max()
        .unwrap_or(0)
}

/// Una cosa dibujada: su `id`, y `marca`, que dice cual es aunque el `id`
/// cambie.
fn cosa(id: &str, marca: &str, valor: i64) -> Value {
    json!({"id": id, "type": "rectangle", "marca": marca, "valor": valor, "version": valor + 1,
           "versionNonce": 1, "updated": 1, "puntos": []})
}

struct Fichero {
    c: Caso,
    clase: Clase,
    ruta: PathBuf,
    vuelta: Option<DiscoPc>,
}

/// Quien lo tiene abierto: lo que leyo (o escribio) y lo que lleva dibujado.
#[derive(Clone)]
struct Ventana {
    sello: Option<Sello>,
    leido: String,
    mio: Value,
}

fn lista(clase: Clase) -> &'static str {
    match clase {
        Clase::Lienzo => "elements",
        Clase::Croquis => "trazos",
    }
}

fn cosas(v: &Value, clase: Clase) -> Vec<Value> {
    v[lista(clase)].as_array().cloned().unwrap_or_default()
}

/// Lo que se ve: de cada marca, su valor. Falla si alguna sale dos veces.
fn a_la_vista(v: &Value, clase: Clase) -> BTreeMap<String, i64> {
    let mut m = BTreeMap::new();
    for f in cosas(v, clase).iter().filter(|f| f["isDeleted"] != true) {
        let marca = f["marca"].as_str().unwrap().to_string();
        let otra = m.insert(marca.clone(), f["valor"].as_i64().unwrap());
        assert!(otra.is_none(), "{marca} sale dos veces: {v}");
    }
    m
}

impl Fichero {
    fn nuevo(etiqueta: &str, clase: Clase, marcas: &[&str]) -> Fichero {
        let c = caso(&format!("{etiqueta}-{clase:?}"), vec![]);
        let ruta = match clase {
            Clase::Lienzo => c.ruta.clone(),
            Clase::Croquis => en_croquis(&c, "cr"),
        };
        let f = Fichero {
            c,
            clase,
            ruta,
            vuelta: None,
        };
        let l: Vec<Value> = marcas.iter().map(|m| cosa(m, m, 0)).collect();
        f.escribe(&json!({lista(clase): l, "delFuturo": 1}));
        f
    }

    /// Lo que escribe la vuelta.
    fn escribe(&self, v: &Value) {
        let b = match self.clase {
            Clase::Lienzo => v.to_string().into_bytes(),
            Clase::Croquis => croquis::a_gz(&v.to_string()).unwrap(),
        };
        std::fs::write(&self.ruta, b).unwrap();
    }

    fn texto(&self) -> String {
        texto_del_disco(&self.ruta, &std::fs::read(&self.ruta).unwrap()).unwrap()
    }

    fn valor(&self) -> Value {
        serde_json::from_str(&self.texto()).unwrap()
    }

    fn se_ve(&self) -> Vec<String> {
        a_la_vista(&self.valor(), self.clase).into_keys().collect()
    }

    fn empieza_la_vuelta(&mut self) {
        let d = DiscoPc::nuevo(&self.c.raiz);
        // El hilo que repasa puede tener el turno un instante.
        while !protocolo::ocupar(&d) {
            std::thread::yield_now();
        }
        self.vuelta = Some(d);
    }

    fn acaba_la_vuelta(&mut self) {
        if let Some(d) = self.vuelta.take() {
            protocolo::soltar(&d);
        }
    }

    /// Hasta que no espere nada de este fichero (las otras pruebas del mismo
    /// proceso tienen los suyos).
    fn repasado(&self) {
        let t = std::time::Instant::now();
        while pendientes::de(&self.c.raiz, &self.ruta).is_some() {
            assert!(t.elapsed() < Duration::from_secs(20), "no se repasa");
            repasar();
        }
    }

    fn abre(&self) -> Ventana {
        // Los lienzos, sin sello: aqui se escriben varios en el mismo tic y del
        // mismo largo, y se compara el texto.
        let sello = sello_de(&self.ruta).filter(|_| self.clase == Clase::Croquis);
        let leido = self.texto();
        Ventana {
            sello,
            mio: serde_json::from_str(&leido).unwrap(),
            leido,
        }
    }

    /// Guarda y sigue sobre lo que quedo, como los visores.
    fn guarda(&self, v: &mut Ventana) -> Guardado {
        let g = guardar(
            Some(&self.c.raiz),
            &self.ruta,
            &Antes {
                sello: v.sello,
                texto: &|| Some(v.leido.clone()),
            },
            &v.mio.to_string(),
        )
        .unwrap();
        *v = self.abre();
        g
    }

    /// Lo que la vuelta escribiria: lo de aqui como lo leyo, con lo del otro.
    fn juntado(&self, base: &str, aqui: &str, alli: &Value) -> Value {
        let c = &Criterio::default();
        let j = |t: &str| Json::analizar(t).unwrap();
        let junto = croquis::juntar_archivo(
            &self.ruta.to_string_lossy(),
            Some(&j(base)),
            &j(aqui),
            &j(&alli.to_string()),
            c,
            &mut Cuenta::default(),
        );
        serde_json::from_str(&junto.unwrap().a_texto()).unwrap()
    }
}

impl Ventana {
    fn pone(&mut self, clase: Clase, marca: &str) {
        // Los numeros, como los daba el editor: el siguiente al mayor que ve.
        let id = match clase {
            Clase::Lienzo => {
                let l = cosas(&self.mio, clase);
                let n = ultimo_numero(l.iter().filter_map(|f| f["id"].as_str()));
                format!("pc{:x}", n + 1)
            }
            Clase::Croquis => croquis::nuevo_id(),
        };
        if !self.mio[lista(clase)].is_array() {
            self.mio[lista(clase)] = json!([]);
        }
        let l = self.mio[lista(clase)].as_array_mut().unwrap();
        l.push(cosa(&id, marca, 0));
    }

    fn quita(&mut self, clase: Clase, marca: &str) {
        let l = self.mio[lista(clase)].as_array_mut().unwrap();
        match clase {
            // Como el editor: una lapida.
            Clase::Lienzo => {
                for f in l.iter_mut().filter(|f| f["marca"] == marca) {
                    f["isDeleted"] = true.into();
                    f["version"] = (f["version"].as_i64().unwrap() + 1).into();
                }
            }
            Clase::Croquis => l.retain(|f| f["marca"] != marca),
        }
    }

    fn cambia(&mut self, clase: Clase, marca: &str, valor: i64) {
        let l = self.mio[lista(clase)].as_array_mut().unwrap();
        for f in l.iter_mut().filter(|f| f["marca"] == marca) {
            f["valor"] = valor.into();
            f["version"] = (valor + 1).into();
        }
    }
}

/// Dos y tres guardados, y la vuelta que leyo el lienzo antes del primero,
/// entre medias o despues: siempre quedan todos, y lo que llego.
#[test]
fn todos_los_guardados_de_una_vuelta_sobreviven_leyera_ella_el_que_leyera() {
    for clase in CLASES {
        for cuantos in [2, 3] {
            for leido in 0..=cuantos {
                let mut f = Fichero::nuevo("todos", clase, &["A", "B"]);
                let base = f.texto();
                f.empieza_la_vuelta();
                let mut leidos = vec![f.texto()];
                let mut v = f.abre();
                for n in 0..cuantos {
                    v.pone(clase, &format!("mio{n}"));
                    f.guarda(&mut v);
                    leidos.push(f.texto());
                }
                let mut alli: Value = serde_json::from_str(&base).unwrap();
                alli[lista(clase)]
                    .as_array_mut()
                    .unwrap()
                    .push(cosa("M", "del-movil", 0));
                f.escribe(&f.juntado(&base, &leidos[leido], &alli));
                f.acaba_la_vuelta();
                f.repasado();
                let mut toca: Vec<String> = (0..cuantos).map(|n| format!("mio{n}")).collect();
                toca.extend(["A", "B", "del-movil"].map(String::from));
                toca.sort();
                assert_eq!(f.se_ve(), toca, "{clase:?} {cuantos} {leido}");
            }
        }
    }
}

/// Lo que se puso, cambio y borro en guardados seguidos acaba como se dejo.
#[test]
fn borrar_y_cambiar_en_guardados_seguidos_acaba_como_se_dejo() {
    for clase in CLASES {
        for leido in 0..=3 {
            let mut f = Fichero::nuevo("cruzados", clase, &["A", "B", "C"]);
            let base = f.texto();
            f.empieza_la_vuelta();
            let mut leidos = vec![f.texto()];
            let mut v = f.abre();
            v.pone(clase, "fugaz");
            v.cambia(clase, "A", 1);
            f.guarda(&mut v);
            leidos.push(f.texto());
            v.quita(clase, "fugaz");
            v.cambia(clase, "A", 2);
            f.guarda(&mut v);
            leidos.push(f.texto());
            v.quita(clase, "B");
            f.guarda(&mut v);
            leidos.push(f.texto());
            // El movil borro C y cambio B, que aqui se borro: vuelve.
            let mut alli: Value = serde_json::from_str(&base).unwrap();
            let l = alli[lista(clase)].as_array_mut().unwrap();
            l.retain(|x| x["marca"] != "C");
            f.escribe(&f.juntado(&base, &leidos[leido], &alli));
            f.acaba_la_vuelta();
            f.repasado();
            let v = a_la_vista(&f.valor(), clase);
            assert_eq!(v, BTreeMap::from([("A".into(), 2)]), "{clase:?} {leido}");
        }
    }
}

/// PinDesk se cierra con dos guardados por repasar: al abrirlo, se repasan.
#[test]
fn cerrar_a_mitad_no_pierde_los_guardados_por_repasar() {
    for clase in CLASES {
        let mut f = Fichero::nuevo("cierre", clase, &["A"]);
        f.empieza_la_vuelta();
        let mut v = f.abre();
        v.pone(clase, "uno");
        f.guarda(&mut v);
        v.pone(clase, "dos");
        f.guarda(&mut v);
        let sin_ver = json!({lista(clase): [cosa("A", "A", 0), cosa("M", "del-movil", 0)]});
        f.escribe(&sin_ver);
        olvidar_la_sesion(&f.c.raiz);
        f.acaba_la_vuelta();
        assert_eq!(f.se_ve(), ["A", "del-movil"]);
        assert!(recuperar(&f.c.raiz, |_| {}) >= 1);
        f.repasado();
        assert_eq!(f.se_ve(), ["A", "del-movil", "dos", "uno"], "{clase:?}");
        // Y no queda nada apuntado para la vez siguiente.
        let quedan = f.c.raiz.join("sincro/por-repasar");
        assert_eq!(std::fs::read_dir(quedan).unwrap().count(), 0);
        olvidar_la_sesion(&f.c.raiz);
        assert!(pendientes::de(&f.c.raiz, &f.ruta).is_none());
    }
}

/// Se cerro entre apuntarlo y ponerlo en su sitio, y el fichero era nuevo.
#[test]
fn cerrar_antes_de_poner_un_lienzo_nuevo_lo_pone_al_volver() {
    let mut f = Fichero::nuevo("nuevo", Clase::Lienzo, &[]);
    std::fs::remove_file(&f.ruta).unwrap();
    f.empieza_la_vuelta();
    let mio = json!({"elements": [cosa("pc1", "uno", 0)]}).to_string();
    let nada = Antes {
        sello: None,
        texto: &|| None,
    };
    guardar(Some(&f.c.raiz), &f.ruta, &nada, &mio).unwrap();
    std::fs::rename(&f.ruta, temporal(&f.ruta)).unwrap();
    olvidar_la_sesion(&f.c.raiz);
    f.acaba_la_vuelta();
    recuperar(&f.c.raiz, |_| {});
    f.repasado();
    assert_eq!(f.se_ve(), ["uno"]);
    // Y uno que estaba y se borro con su mensaje no vuelve.
    f.empieza_la_vuelta();
    let mut v = f.abre();
    v.pone(Clase::Lienzo, "dos");
    f.guarda(&mut v);
    std::fs::remove_file(&f.ruta).unwrap();
    f.acaba_la_vuelta();
    f.repasado();
    assert!(!f.ruta.exists());
}

/// Dos ventanas con el mismo lienzo, y la vuelta que trae una figura con el
/// numero de una de ellas: las tres quedan, tambien al seguir dibujando.
#[test]
fn dos_ventanas_y_el_mismo_numero_en_lo_que_llega() {
    let clase = Clase::Lienzo;
    let mut f = Fichero::nuevo("ventanas", clase, &["A"]);
    f.empieza_la_vuelta();
    let (mut una, mut otra) = (f.abre(), f.abre());
    una.pone(clase, "una");
    f.guarda(&mut una);
    otra.pone(clase, "otra");
    assert_eq!(f.guarda(&mut otra), Guardado::Junto);
    // Otro PC llamo `pc1` a la suya.
    f.escribe(&json!({"elements": [cosa("A", "A", 0), cosa("pc1", "de-otro-pc", 0)]}));
    // `una` sigue con la suya en memoria con el numero de antes.
    una.cambia(clase, "una", 7);
    f.guarda(&mut una);
    let toca = BTreeMap::from([("A", 0), ("de-otro-pc", 0), ("otra", 0), ("una", 7)])
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    assert_eq!(a_la_vista(&f.valor(), clase), toca);
    f.acaba_la_vuelta();
    f.repasado();
    assert_eq!(a_la_vista(&f.valor(), clase), toca);
}

/// Dos ventanas y un lienzo que se estropea: la copia lleva lo de las dos.
#[test]
fn lo_de_las_dos_ventanas_va_a_la_copia_si_el_disco_se_estropea() {
    let clase = Clase::Lienzo;
    let mut f = Fichero::nuevo("rota", clase, &["A"]);
    f.empieza_la_vuelta();
    let (mut una, otra) = (f.abre(), f.abre());
    una.pone(clase, "una");
    f.guarda(&mut una);
    std::fs::write(&f.ruta, "{ roto").unwrap();
    let mut mio = otra.clone();
    mio.pone(clase, "otra");
    let antes = Antes {
        sello: otra.sello,
        texto: &|| Some(otra.leido.clone()),
    };
    let g = guardar(Some(&f.c.raiz), &f.ruta, &antes, &mio.mio.to_string()).unwrap();
    let Guardado::Aparte(copia) = g else {
        panic!("{g:?}")
    };
    f.acaba_la_vuelta();
    f.repasado();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(copia).unwrap()).unwrap();
    let toca = ["A", "otra", "una"].map(|m| (m.to_string(), 0));
    assert_eq!(a_la_vista(&v, clase), BTreeMap::from(toca));
    assert_eq!(std::fs::read_to_string(&f.ruta).unwrap(), "{ roto");
}

// ------------------------------------------------------------ al azar

struct Azar(u64);

impl Azar {
    fn hasta(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// **Guiones al azar**: dos ventanas y un movil dibujan, cambian y borran cada
/// uno lo suyo; las vueltas leen y escriben en cualquier momento, y PinDesk se
/// cierra cuando quiere. Al final, cada cosa como la dejo su dueno.
#[test]
fn guiones_al_azar_acaban_con_todo_como_lo_dejo_cada_uno() {
    let guiones = std::env::var("PINDESK_GUIONES")
        .ok()
        .and_then(|g| g.parse().ok())
        .unwrap_or(40);
    let desde = std::env::var("PINDESK_GUION")
        .ok()
        .and_then(|g| g.parse().ok())
        .unwrap_or(1);
    for clase in CLASES {
        for semilla in desde..desde + guiones {
            un_guion(clase, semilla);
        }
    }
}

fn un_guion(clase: Clase, semilla: u64) {
    let mut z = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut f = Fichero::nuevo("azar", clase, &["0:a", "0:b", "1:c", "1:d", "2:e", "2:f"]);
    // Lo acordado con el movil, y lo que tiene el.
    let mut acordado = f.texto();
    let mut movil = f.valor();
    let mut ventanas = [f.abre(), f.abre()];
    // Lo que cada cosa vale para su dueno (el primero de su marca), guardado.
    let mut toca = a_la_vista(&f.valor(), clase);
    // Lo que la vuelta leyo de aqui, si ya lo leyo.
    let mut leido: Option<String> = None;
    let mut n = 0;
    let mut diario: Vec<String> = Vec::new();
    let vistas = |v: &Value, quien: usize| -> Vec<(String, i64)> {
        a_la_vista(v, clase)
            .into_iter()
            .filter(|(m, _)| m.starts_with(&format!("{quien}:")))
            .collect()
    };
    for _ in 0..30 {
        match z.hasta(10) {
            // Una ventana dibuja, cambia o borra algo suyo, y guarda.
            0..=4 => {
                let quien = z.hasta(2);
                let v = &mut ventanas[quien];
                if z.hasta(3) == 0 {
                    *v = f.abre();
                }
                let mut despues = toca.clone();
                let leido = a_la_vista(&serde_json::from_str(&v.leido).unwrap(), clase);
                for _ in 0..=z.hasta(2) {
                    n += 1;
                    let suyas = vistas(&v.mio, quien);
                    let una = (!suyas.is_empty()).then(|| suyas[z.hasta(suyas.len())].clone());
                    match (z.hasta(3), una) {
                        (1, Some((m, _))) => {
                            v.cambia(clase, &m, n);
                            despues.insert(m, n);
                        }
                        // Borrar una que se ve como era antes (la vuelta la
                        // piso) es otra cosa: se queda la cambiada.
                        (2, Some((m, _))) if leido.get(&m) == toca.get(&m) => {
                            v.quita(clase, &m);
                            despues.remove(&m);
                        }
                        _ => {
                            let m = format!("{quien}:n{n}");
                            v.pone(clase, &m);
                            despues.insert(m, 0);
                        }
                    }
                }
                f.guarda(v);
                toca = despues;
                diario.push(format!("ventana {quien} guarda: {toca:?}"));
            }
            // El movil, lo suyo; no con la vuelta a medias.
            5 if f.vuelta.is_none() => {
                n += 1;
                let mut v = Ventana {
                    sello: None,
                    leido: String::new(),
                    mio: movil.clone(),
                };
                let suyas = vistas(&v.mio, 2);
                match z.hasta(3) {
                    1 if !suyas.is_empty() => {
                        let m = suyas[z.hasta(suyas.len())].0.clone();
                        v.cambia(clase, &m, n);
                        toca.insert(m, n);
                    }
                    2 if !suyas.is_empty() => {
                        let m = suyas[z.hasta(suyas.len())].0.clone();
                        v.quita(clase, &m);
                        toca.remove(&m);
                    }
                    _ => {
                        let id = croquis::nuevo_id();
                        let m = format!("2:n{n}");
                        let l = v.mio[lista(clase)].as_array_mut();
                        match l {
                            Some(l) => l.push(cosa(&id, &m, 0)),
                            None => v.mio[lista(clase)] = json!([cosa(&id, &m, 0)]),
                        }
                        toca.insert(m, 0);
                    }
                }
                movil = v.mio;
                diario.push(format!("movil: {toca:?}"));
            }
            6 | 7 => match (&f.vuelta, leido.take()) {
                (None, _) => {
                    f.empieza_la_vuelta();
                    diario.push("empieza la vuelta".into());
                }
                (Some(_), None) => {
                    leido = Some(f.texto());
                    diario.push("la vuelta lee".into());
                }
                (Some(_), Some(aqui)) => {
                    let junto = f.juntado(&acordado, &aqui, &movil);
                    f.escribe(&junto);
                    acordado = junto.to_string();
                    movil = junto;
                    f.acaba_la_vuelta();
                    diario.push("la vuelta escribe y acaba".into());
                }
            },
            8 => {
                repasar();
            }
            // Se cierra: lo que hay es lo del disco.
            _ if z.hasta(3) == 0 => {
                olvidar_la_sesion(&f.c.raiz);
                f.acaba_la_vuelta();
                leido = None;
                recuperar(&f.c.raiz, |_| {});
                ventanas = [f.abre(), f.abre()];
                diario.push("se cierra y se abre".into());
            }
            _ => {}
        }
    }
    f.acaba_la_vuelta();
    f.repasado();
    let junto = f.juntado(&acordado, &f.texto(), &movil);
    assert_eq!(
        a_la_vista(&junto, clase),
        toca,
        "{clase:?}, guion {semilla}:\n{}",
        diario.join("\n")
    );
}

/// Quien relee a media vuelta ve lo suyo aunque ella lo tapara.
#[test]
fn releer_a_media_vuelta_no_ensena_que_falta_lo_recien_dibujado() {
    for clase in CLASES {
        let mut f = Fichero::nuevo("releer", clase, &["A"]);
        f.empieza_la_vuelta();
        let mut v = f.abre();
        v.pone(clase, "mio");
        f.guarda(&mut v);
        f.escribe(&json!({lista(clase): [cosa("A", "A", 0), cosa("M", "del-movil", 0)]}));
        let t = con_lo_que_espera(&f.c.raiz, &f.ruta, f.texto());
        let ve: Vec<String> = a_la_vista(&serde_json::from_str(&t).unwrap(), clase)
            .into_keys()
            .collect();
        assert_eq!(ve, ["A", "del-movil", "mio"]);
        f.acaba_la_vuelta();
    }
}

/// Lo apuntado en el disco dice donde escribir: solo dentro de los datos, y
/// lo que no se entiende se aparta sin parar nada.
#[test]
fn un_apunte_estropeado_o_que_apunta_fuera_no_escribe_nada() {
    let f = Fichero::nuevo("apuntes", Clase::Lienzo, &["A"]);
    let d = f.c.raiz.join("sincro/por-repasar");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("a.json"), "{ a medias").unwrap();
    let fuera = json!({"ruta": "../fuera.excalidraw", "base": null, "puesto": "{}", "vistas": {}});
    std::fs::write(d.join("b.json"), fuera.to_string()).unwrap();
    recuperar(&f.c.raiz, |_| {});
    assert!(pendientes::de(&f.c.raiz, &f.ruta).is_none());
    for a in ["a", "b"] {
        assert!(d.join(format!("{a}.roto")).is_file());
    }
}

/// Dos escrituras en el mismo tic del reloj del disco y del mismo largo dan el
/// mismo sello: en un croquis se mira ademas el texto.
#[test]
fn un_croquis_con_el_mismo_sello_y_otro_texto_no_se_pisa() {
    let clase = Clase::Croquis;
    let f = Fichero::nuevo("sello", clase, &["A"]);
    let mut v = f.abre();
    f.escribe(&json!({"trazos": [cosa("A", "A", 0), cosa("M", "del-movil", 0)], "delFuturo": 1}));
    // Como si coincidiera.
    v.sello = sello_de(&f.ruta);
    v.pone(clase, "mio");
    assert_eq!(f.guarda(&mut v), Guardado::Junto);
    assert_eq!(f.se_ve(), ["A", "del-movil", "mio"]);
}
