//! **Adonde va lo apuntado en la caja de Tareas** (1-nov-2026), lo puro.
//!
//! Desde el 8-dic-2026 (Android `6e5fa0ff`, el usuario: «quitar el
//! desplegable; se añade a la tarjeta que estoy viendo») no hay desplegable:
//! el destino es la columna del tablero en la que se esta (la del ultimo clic
//! o la del foco del teclado) o la del «＋» de su encabezado, con
//! [`de_la_lista`]. Lo de antes (1-nov-2026):
//!
//! El usuario: «en las listas de tareas quiero ver tambien mis asignaturas y
//! poder añadirles tareas; ahora no puedo». Antes el libro solo ofrecia las
//! asignaturas y, sin ninguna, decia que no habia; las demas listas solo se
//! alcanzaban abriendo la ventana desde el chat. Ahora el desplegable es el
//! de **todas** las listas: el Inbox (lo de siempre, sin elegir nada), las
//! asignaturas del horario (con su lista, aunque aun no exista: se crea al
//! apuntar) y detras las demas listas de todos los chats. Y cada lista tiene
//! ademas su «＋» en el encabezado, que la deja elegida.

#![forbid(unsafe_code)]

use pindesk_ia::acciones::normalizar;

use super::Lista;

/// Lo que se puede elegir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destino {
    /// El Inbox de «Mensajes guardados» (sin elegir nada).
    Inbox,
    /// La lista de la asignatura de ese nombre.
    Asignatura(String),
    /// Una lista cualquiera, por su clave (`Lista::clave`).
    Lista(String),
}

/// Si dos nombres son el mismo, sin mirar mayusculas, tildes ni espacios.
pub(super) fn mismo(a: &str, b: &str) -> bool {
    normalizar(a.trim()) == normalizar(b.trim())
}

/// **El «＋» del encabezado de la lista `l`**: lo que queda elegido en la
/// caja. La de una asignatura, como su asignatura (asi lo apuntado sigue a
/// su enlace aunque la lista se renombre); las demas, como esa lista.
pub fn de_la_lista(l: &Lista, asignaturas: &[String]) -> Destino {
    if l.chat == crate::horario::asignaturas::NOMBRE_CHAT
        && let Some(n) = asignaturas.iter().find(|n| mismo(n, &l.titulo))
    {
        return Destino::Asignatura(n.clone());
    }
    if super::es_inbox(l) {
        return Destino::Inbox;
    }
    Destino::Lista(l.clave())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::tareas::filas_de;

    fn lista(chat: &str, titulo: &str, guardados: bool) -> Lista {
        Lista {
            proyecto: chat.to_lowercase(),
            chat: chat.into(),
            guardados,
            codigo: format!("m-{}", titulo.to_lowercase()),
            titulo: titulo.into(),
            cuando: 1,
            filas: filas_de(""),
            aparato: None,
            asignatura: None,
            uid: None,
        }
    }

    fn muestra() -> Vec<Lista> {
        let mut geo = lista("Asignaturas", "Geometría", false);
        geo.asignatura = Some(0x0A84FF);
        vec![
            lista("Mensajes guardados", "Inbox", true),
            geo,
            lista("Asignaturas", "Física", false),
            lista("Casa", "Compra", false),
        ]
    }

    #[test]
    fn el_mas_de_una_lista_elige_su_asignatura_o_esa_lista() {
        let ls = muestra();
        let asig = vec!["geometria".to_string(), "Física".to_string()];
        assert_eq!(
            de_la_lista(&ls[1], &asig),
            Destino::Asignatura("geometria".into())
        );
        assert_eq!(de_la_lista(&ls[0], &asig), Destino::Inbox);
        assert_eq!(
            de_la_lista(&ls[3], &asig),
            Destino::Lista("casa/m-compra".into())
        );
        // Caso negativo: una lista del chat «Asignaturas» que ya no es de
        // ninguna asignatura es una lista mas.
        assert_eq!(
            de_la_lista(&ls[2], &["Geometría".to_string()]),
            Destino::Lista("asignaturas/m-física".into())
        );
        // Los nombres se comparan sin tildes ni mayusculas.
        assert!(mismo(" Geometría", "geometria"));
        assert!(!mismo("Física", "Química"));
    }
}
