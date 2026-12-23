//! **Los nombres de las cosas de las colecciones** (`TextosDeBase.kt` de
//! Android, PT5): cada tipo, operador, calculo, color… con su clave del
//! catalogo (`col-*`, copiadas de `strings_colecciones.xml`).

use fluent_bundle::{FluentArgs, FluentValue};
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::{CodigoDeError, ErrorDeBase};
use pindesk_render::Color;
use pindesk_store::Catalogo;

/// Un texto con sus datos `{ $d1 }`, `{ $d2 }`… (como `%1$s` de Android).
pub(super) fn con(textos: &Catalogo, clave: &str, datos: &[Dato]) -> String {
    let mut args = FluentArgs::new();
    for (i, d) in datos.iter().enumerate() {
        let k = format!("d{}", i + 1);
        match d {
            Dato::N(n) => args.set(k, FluentValue::from(*n)),
            Dato::T(t) => args.set(k, FluentValue::from(t.clone())),
        }
    }
    textos.t_args(clave, &args)
}

/// Un dato de [`con`]: un numero (elige el plural) o un texto.
pub(super) enum Dato {
    N(i64),
    T(String),
}

/// Un plural de Android con `$n` (las claves `col-ia-*`): el numero va como
/// `n` y como `d1`.
pub(super) fn con_n(textos: &Catalogo, clave: &str, n: usize) -> String {
    let mut args = FluentArgs::new();
    args.set("n", FluentValue::from(n as i64));
    args.set("d1", FluentValue::from(n as i64));
    textos.t_args(clave, &args)
}

pub(super) fn n(v: usize) -> Dato {
    Dato::N(v as i64)
}

pub(super) fn t(v: &str) -> Dato {
    Dato::T(v.to_string())
}

pub(super) fn tipo_vista(t: TipoVista) -> &'static str {
    match t {
        TipoVista::Tabla => "col-vista-tabla",
        TipoVista::Tablero => "col-vista-tablero",
        TipoVista::Lista => "col-vista-lista",
        TipoVista::Galeria => "col-vista-galeria",
        TipoVista::Calendario => "col-vista-calendario",
        TipoVista::Cronograma => "col-vista-cronograma",
        TipoVista::Grafico => "col-vista-grafico",
    }
}

pub(super) fn tipo_vista_desc(t: TipoVista) -> &'static str {
    match t {
        TipoVista::Tabla => "col-vista-tabla-desc",
        TipoVista::Tablero => "col-vista-tablero-desc",
        TipoVista::Lista => "col-vista-lista-desc",
        TipoVista::Galeria => "col-vista-galeria-desc",
        TipoVista::Calendario => "col-vista-calendario-desc",
        TipoVista::Cronograma => "col-vista-cronograma-desc",
        TipoVista::Grafico => "col-vista-grafico-desc",
    }
}

/// Lo que pide el tipo de vista al elegirlo (D2 §4.5).
pub(super) fn eleccion_de(t: TipoVista) -> &'static str {
    match t {
        TipoVista::Tablero => "col-columnas-segun",
        TipoVista::Grafico => "col-eje-segun",
        _ => "col-fecha-segun",
    }
}

pub(super) fn tipo_prop(t: TipoProp) -> &'static str {
    match t {
        TipoProp::Titulo => "col-tipo-titulo",
        TipoProp::Texto => "col-tipo-texto",
        TipoProp::Numero => "col-tipo-numero",
        TipoProp::Seleccion => "col-tipo-seleccion",
        TipoProp::Multi => "col-tipo-multi",
        TipoProp::Estado => "col-tipo-estado",
        TipoProp::Fecha => "col-tipo-fecha",
        TipoProp::Persona => "col-tipo-persona",
        TipoProp::Casilla => "col-tipo-casilla",
        TipoProp::Url => "col-tipo-url",
        TipoProp::Correo => "col-tipo-correo",
        TipoProp::Telefono => "col-tipo-telefono",
        TipoProp::Archivos => "col-tipo-archivos",
        TipoProp::Relacion => "col-tipo-relacion",
        TipoProp::Resumen => "col-tipo-resumen",
        TipoProp::Formula => "col-tipo-formula",
        TipoProp::Creado => "col-tipo-creado",
        TipoProp::Editado => "col-tipo-editado",
        TipoProp::CreadoPor => "col-tipo-creado-por",
        TipoProp::EditadoPor => "col-tipo-editado-por",
        TipoProp::Id => "col-tipo-id",
        TipoProp::Boton => "col-tipo-boton",
        TipoProp::Lugar => "col-tipo-lugar",
    }
}

pub(super) fn operador(o: Operador) -> &'static str {
    match o {
        Operador::Es => "col-op-es",
        Operador::NoEs => "col-op-no-es",
        Operador::Contiene => "col-op-contiene",
        Operador::NoContiene => "col-op-no-contiene",
        Operador::Empieza => "col-op-empieza",
        Operador::Termina => "col-op-termina",
        Operador::Vacio => "col-op-vacio",
        Operador::NoVacio => "col-op-no-vacio",
        Operador::Igual => "col-op-igual",
        Operador::Distinto => "col-op-distinto",
        Operador::Mayor => "col-op-mayor",
        Operador::MayorIgual => "col-op-mayor-igual",
        Operador::Menor => "col-op-menor",
        Operador::MenorIgual => "col-op-menor-igual",
        Operador::Entre => "col-op-entre",
        Operador::AlgunaDe => "col-op-alguna-de",
        Operador::NingunaDe => "col-op-ninguna-de",
        Operador::TodasDe => "col-op-todas-de",
        Operador::GrupoEs => "col-op-grupo-es",
        Operador::Antes => "col-op-antes",
        Operador::Despues => "col-op-despues",
        Operador::EnOAntes => "col-op-en-o-antes",
        Operador::EnODespues => "col-op-en-o-despues",
        Operador::Relativa => "col-op-relativa",
        Operador::Marcada => "col-op-marcada",
        Operador::NoMarcada => "col-op-no-marcada",
        Operador::SoyYo => "col-op-soy-yo",
    }
}

/// Las fechas relativas que se ofrecen en el filtro.
pub(super) const RELATIVAS: [RelativaFecha; 14] = [
    RelativaFecha::Hoy,
    RelativaFecha::Ayer,
    RelativaFecha::Manana,
    RelativaFecha::EstaSemana,
    RelativaFecha::SemanaPasada,
    RelativaFecha::SemanaQueViene,
    RelativaFecha::EsteMes,
    RelativaFecha::MesPasado,
    RelativaFecha::MesQueViene,
    RelativaFecha::EsteAnio,
    RelativaFecha::ProximosNDias,
    RelativaFecha::UltimosNDias,
    RelativaFecha::ProximasNSemanas,
    RelativaFecha::UltimasNSemanas,
];

/// «hoy», «los próximos 7 días»…
pub(super) fn relativa(textos: &Catalogo, r: RelativaFecha, cuantos: i32) -> String {
    let clave = match r {
        RelativaFecha::Hoy => "col-rel-hoy",
        RelativaFecha::Ayer => "col-rel-ayer",
        RelativaFecha::Manana => "col-rel-manana",
        RelativaFecha::EstaSemana => "col-rel-esta-semana",
        RelativaFecha::SemanaPasada => "col-rel-semana-pasada",
        RelativaFecha::SemanaQueViene => "col-rel-semana-que-viene",
        RelativaFecha::EsteMes => "col-rel-este-mes",
        RelativaFecha::MesPasado => "col-rel-mes-pasado",
        RelativaFecha::MesQueViene => "col-rel-mes-que-viene",
        RelativaFecha::EsteAnio => "col-rel-este-anio",
        RelativaFecha::ProximosNDias => "col-rel-proximos-dias",
        RelativaFecha::UltimosNDias => "col-rel-ultimos-dias",
        RelativaFecha::ProximasNSemanas => "col-rel-proximas-semanas",
        RelativaFecha::UltimasNSemanas => "col-rel-ultimas-semanas",
    };
    con(textos, clave, &[Dato::N(i64::from(cuantos))])
}

pub(super) fn grupo(g: GrupoEstado) -> &'static str {
    match g {
        GrupoEstado::PorHacer => "col-grupo-por-hacer",
        GrupoEstado::EnCurso => "col-grupo-en-curso",
        GrupoEstado::Hecho => "col-grupo-hecho",
    }
}

pub(super) fn calculo(f: FuncionCalculo) -> &'static str {
    match f {
        FuncionCalculo::Ninguno => "col-calc-ninguno",
        FuncionCalculo::Contar => "col-calc-contar",
        FuncionCalculo::ContarValores => "col-calc-contar-valores",
        FuncionCalculo::ContarVacias => "col-calc-contar-vacias",
        FuncionCalculo::PctVacias => "col-calc-pct-vacias",
        FuncionCalculo::PctNoVacias => "col-calc-pct-no-vacias",
        FuncionCalculo::Distintos => "col-calc-distintos",
        FuncionCalculo::Suma => "col-calc-suma",
        FuncionCalculo::Media => "col-calc-media",
        FuncionCalculo::Mediana => "col-calc-mediana",
        FuncionCalculo::Min => "col-calc-min",
        FuncionCalculo::Max => "col-calc-max",
        FuncionCalculo::Rango => "col-calc-rango",
        FuncionCalculo::Marcadas => "col-calc-marcadas",
        FuncionCalculo::PctMarcadas => "col-calc-pct-marcadas",
        FuncionCalculo::PctGrupoHecho => "col-calc-pct-hecho",
        FuncionCalculo::MasTemprana => "col-calc-mas-temprana",
        FuncionCalculo::MasTardia => "col-calc-mas-tardia",
        FuncionCalculo::TamanoTotal => "col-calc-tamano-total",
    }
}

pub(super) fn color(c: pindesk_bases::modelo::Color) -> &'static str {
    use pindesk_bases::modelo::Color as C;
    match c {
        C::Gris => "col-color-gris",
        C::Azul => "col-color-azul",
        C::Verde => "col-color-verde",
        C::Ambar => "col-color-ambar",
        C::Rojo => "col-color-rojo",
        C::Violeta => "col-color-violeta",
        C::Cian => "col-color-cian",
        C::Rosa => "col-color-rosa",
    }
}

/// **El fondo y la letra de la ficha de una opcion** (`ColoresDeOpcion`),
/// de dia y de noche.
pub(super) fn colores_de_opcion(c: pindesk_bases::modelo::Color, noche: bool) -> (Color, Color) {
    use pindesk_bases::modelo::Color as C;
    let (f, l) = match (c, noche) {
        (C::Gris, false) => (0xE3E7E9, 0x2B3134),
        (C::Azul, false) => (0xD6E6FB, 0x0B3A6E),
        (C::Verde, false) => (0xD3EFD9, 0x124A28),
        (C::Ambar, false) => (0xFFE7B8, 0x5E3B00),
        (C::Rojo, false) => (0xFAD9D7, 0x7E1818),
        (C::Violeta, false) => (0xE6DDF8, 0x452780),
        (C::Cian, false) => (0xCFF0F4, 0x094650),
        (C::Rosa, false) => (0xF9DCEB, 0x731A4C),
        (C::Gris, true) => (0x353D40, 0xE6ECEE),
        (C::Azul, true) => (0x1B3655, 0xD6E7FF),
        (C::Verde, true) => (0x1C4428, 0xD0F5D9),
        (C::Ambar, true) => (0x4F370A, 0xFFE4AD),
        (C::Rojo, true) => (0x55201F, 0xFFDCD8),
        (C::Violeta, true) => (0x392B5C, 0xEBE0FF),
        (C::Cian, true) => (0x14444B, 0xCFF6FA),
        (C::Rosa, true) => (0x52203D, 0xFFDDEF),
    };
    (crate::ui::rgb(f), crate::ui::rgb(l))
}

/// El aviso de un error de escritura (sin el codigo: la persona no lo
/// necesita).
pub(super) fn error(e: &ErrorDeBase) -> &'static str {
    match e.codigo {
        CodigoDeError::UltimaVista => "col-error-ultima-vista",
        CodigoDeError::SinPermiso => "col-error-sin-permiso",
        CodigoDeError::ValorNoValido if e.detalle.as_deref() == Some("opciones") => {
            "col-error-demasiadas-opciones"
        }
        CodigoDeError::ValorNoValido => "col-error-valor",
        _ => "col-error-generico",
    }
}
