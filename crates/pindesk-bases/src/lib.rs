//! **Colecciones (bases de datos propias): el nucleo** (PT1). Porte puro,
//! sin dependencias, de `bases/modelo` y `bases/formato` de la app de Android
//! (`pixpin_pro_android`, **commit 8c8e9fea**). Nombres en espanol, como alli.
//!
//! ## Que esta portado
//!
//! | Modulo | De Android | Que es |
//! |---|---|---|
//! | [`modelo`] | `Modelo.kt`, `Vistas.kt` | tipos §2: base, propiedad, opciones, valores, fila, pagina, vistas, plantillas, reglas |
//! | [`servicios`] | `Servicios.kt` | operaciones invertibles, errores, avisos, datos calculados |
//! | [`json`] | `JsonCanonico.kt` | JSON canonico (claves por UTF-16, numeros literales, `resto`) |
//! | [`decimal`], [`fecha`] | `BigDecimal`, `java.time` | lo justo de cada uno para el formato y la validacion |
//! | [`formato`] | `formato/*.kt` | documento de registros §4.3 y codecs `basedatos`, `fila`, `pagina`, `ValoresEnDisco` |
//! | [`orden`] | `OrdenFraccionario.kt` | orden fraccionario §4.4 |
//! | [`ids`] | `IdsAutomaticos.kt` | ID automatico y renumerar por antiguedad (decision 4) |
//! | [`validacion`] | `Validador.kt` | validacion al escribir §3 |
//! | [`conversion`] | `Conversion.kt` | `convertir()` entre tipos §3.1, columna entera, cambio de tipo como lote, `LectorDeTexto` |
//! | [`formateador`] | `Formateador.kt` | formato al mostrar (es-ES y en-US de serie) |
//! | [`aplicador`] | `AplicadorDeOperaciones.kt` | aplicar una operacion en memoria con su inversa |
//! | [`repositorio`] | `RepositorioDeBasesFalso.kt`, `InstantaneaFilas.kt` | doble en memoria (sincrono) y `Muestras` |
//!
//! **El formato en disco es byte a byte el de Android**: `tests/oro_android.rs`
//! lee y reescribe ~340 documentos que escribio el propio codigo Kotlin
//! (muestras, generados y con lineas y claves desconocidas), y
//! `tests/codec.rs` comprueba que `Muestras` escribe lo mismo que alli.
//! Las pruebas de `CodecTest`, `OrdenFraccionarioTest`, `IdsAutomaticosTest`,
//! `ValidacionTest`, `ConversionTest`, `FormateadorTest` y
//! `RepositorioDeBasesFalsoTest` estan portadas con los mismos casos.
//!
//! ## Aproximaciones
//!
//! - Zonas horarias: se valida el nombre (desplazamientos, `UTC`/`GMT`, y
//!   `Area/Lugar` con las areas IANA), sin la base de datos de zonas.
//! - [`decimal::Decimal`]: hasta 38 cifras significativas; un numero mas
//!   largo se trata como ilegible y su linea se conserva cruda (no se pierde).
//! - [`formateador::Regional`]: es-ES y en-US escritos a mano (separadores,
//!   simbolos, patrones de fecha); los demas idiomas llegaran con la interfaz.
//! - El repositorio falso es sincrono y su azar no es el de Kotlin (los ids
//!   nuevos no coinciden con los del movil; no hace falta).
//!
//! ## Que falta (siguientes rondas)
//!
//! - PT2: el almacen de verdad (documentos en el chat, `propiedades` y
//!   `registrosJunta` en `pindesk-proyecto`/`pindesk-sincro`). No se aniade
//!   nada a esos crates hasta que Android lo cierre.
//! - PT3: el motor de consultas (`MotorDeConsultasSencillo`, en curso en
//!   Android) y la instantanea columnar.
//! - PT4: formulas y resumenes. PT5–PT10: la interfaz de colecciones
//!   (tabla, tablero, ficha, filtros, importar…). PT11: lo propio de Windows.

// El modelo copia las clases de Android tal cual (variantes grandes y
// pequenias en el mismo enum); meterlas en cajas complicaria el porte.
#![allow(clippy::large_enum_variant)]

pub mod aplicador;
pub mod conversion;
pub mod decimal;
pub mod fecha;
pub mod formateador;
pub mod formato;
pub mod ids;
pub mod json;
pub mod modelo;
pub mod orden;
pub mod repositorio;
pub mod servicios;
pub mod validacion;
