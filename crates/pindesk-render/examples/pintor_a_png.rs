//! **Muestra del pintor de CPU** (fuera de Windows): formas, degradados,
//! texto con estilos, iconos y recortes en un PNG, para mirarlo a ojo.
//!
//! ```text
//! cargo run -p pindesk-render --example pintor_a_png -- muestra.png
//! ```

#[cfg(windows)]
fn main() {
    eprintln!("esta muestra es la del pintor de CPU: fuera de Windows");
}

#[cfg(not(windows))]
fn main() {
    use pindesk_codec::{FormatoImagen, ImagenRgba, guardar};
    use pindesk_render::icono::material;
    use pindesk_render::letras::Letra;
    use pindesk_render::{Color, EstiloTexto, MotorRender, RectF, Tramo};

    let ruta = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "pintor.png".into());
    let (w, h) = (640u32, 400u32);
    let motor = MotorRender::nuevo().expect("motor");
    let mapa = motor.mapa_de_dibujo(w, h).expect("mapa");
    let gris = Color {
        r: 0.2,
        g: 0.2,
        b: 0.22,
        a: 1.0,
    };
    let inicio = std::time::Instant::now();
    motor
        .dibujar(&mapa, |p| {
            p.limpiar(Color {
                r: 0.97,
                g: 0.97,
                b: 0.98,
                a: 1.0,
            });
            p.rect_degradado(
                RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: w as f32,
                    alto: 56.0,
                },
                (0.0, 0.0),
                (w as f32, 0.0),
                Color::ACENTO,
                Color {
                    r: 0.55,
                    g: 0.3,
                    b: 0.9,
                    a: 1.0,
                },
            );
            p.texto("PinDesk para Linux", 20.0, 12.0, 24.0, Color::BLANCO);
            let texto = "Un parrafo con negrita, cursiva y mono que se parte en renglones \
                         cuando no cabe. Acentos: año, canción, ñandú. 漢字 и кириллица.";
            let tramos = [
                Tramo {
                    inicio: 14,
                    longitud: 7,
                    estilo: EstiloTexto {
                        negrita: true,
                        ..Default::default()
                    },
                },
                Tramo {
                    inicio: 23,
                    longitud: 7,
                    estilo: EstiloTexto {
                        cursiva: true,
                        ..Default::default()
                    },
                },
                Tramo {
                    inicio: 33,
                    longitud: 4,
                    estilo: EstiloTexto {
                        mono: true,
                        ..Default::default()
                    },
                },
            ];
            p.rellenar_redondeado(
                RectF {
                    x: 16.0,
                    y: 72.0,
                    ancho: 300.0,
                    alto: 120.0,
                },
                12.0,
                Color::BLANCO,
            );
            p.trazar_redondeado(
                RectF {
                    x: 16.0,
                    y: 72.0,
                    ancho: 300.0,
                    alto: 120.0,
                },
                12.0,
                1.0,
                Color {
                    a: 0.2,
                    ..Color::NEGRO
                },
            );
            p.parrafo_con_enlaces(
                texto,
                28.0,
                82.0,
                15.0,
                276.0,
                &tramos,
                gris,
                &[(103, 6)],
                Color::ACENTO,
            );
            p.texto_linea(
                "Una linea demasiado larga que se recorta con puntos suspensivos",
                28.0,
                200.0,
                14.0,
                280.0,
                gris,
            );
            p.texto_con_halo(
                "Con halo",
                30.0,
                230.0,
                28.0,
                &Letra::de("Nunito"),
                Color::BLANCO,
                Color::ACENTO,
                4.0,
            );
            p.texto_con_fondo("etiqueta", 200.0, 238.0, 14.0, Color::BLANCO, gris);

            p.circulo_degradado((420.0, 130.0), 60.0, Color::BLANCO, Color::ACENTO);
            p.anillo((420.0, 130.0), 66.0, 3.0, gris);
            p.brillo((560.0, 120.0), 50.0, Color::ACENTO, 0.9);
            p.poligono(&[(500.0, 220.0), (620.0, 220.0), (560.0, 300.0)], gris);
            p.polilinea(
                &[
                    (360.0, 230.0),
                    (400.0, 280.0),
                    (440.0, 240.0),
                    (480.0, 300.0),
                ],
                6.0,
                Color::ACENTO,
            );
            p.marco((360.0, 320.0, 460.0, 370.0), 0.2, 1.0);
            p.marquesina((480.0, 320.0, 620.0, 380.0), 1.0);
            for (i, ic) in [
                material::ADD,
                material::ALARM,
                material::ARROW_BACK,
                material::ATTACH_FILE,
            ]
            .iter()
            .enumerate()
            {
                p.icono(
                    ic,
                    RectF {
                        x: 20.0 + i as f32 * 44.0,
                        y: 300.0,
                        ancho: 36.0,
                        alto: 36.0,
                    },
                    gris,
                );
            }
            p.con_recorte(
                RectF {
                    x: 200.0,
                    y: 300.0,
                    ancho: 60.0,
                    alto: 40.0,
                },
                |p| p.circulo((230.0, 340.0), 40.0, Color::ACENTO),
            );
            p.invertir_colores(
                RectF {
                    x: 270.0,
                    y: 290.0,
                    ancho: 60.0,
                    alto: 90.0,
                },
                10.0,
            );
        })
        .expect("dibujar");
    eprintln!("pintado en {:?}", inicio.elapsed());
    let imagen = ImagenRgba {
        ancho: w,
        alto: h,
        pixeles: mapa.a_rgba(),
    };
    guardar(&imagen, std::path::Path::new(&ruta), FormatoImagen::Png).expect("guardar");
    eprintln!("escrito {ruta}");
}
