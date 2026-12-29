//! **La nube de puntos en la tarjeta** ([`crate::nube`]). Dos pasadas: los
//! puntos (su color y lo lejos que estan) y, a la ventana, el relieve, que
//! oscurece los que quedan detras de sus vecinos (lo de Potree y
//! CloudCompare, «eye dome lighting»). El sombreador es el del iPhone; aqui
//! cada punto se abre en un cuadradito con el de geometria, porque Direct3D
//! los pinta de un pixel.
//!
//! Este modulo habla con Direct3D: cada `unsafe` lleva su `// SAFETY:`.

use std::ffi::c_void;

use windows::Win32::Graphics::Direct3D::{
    D3D_PRIMITIVE_TOPOLOGY_POINTLIST, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::gpu::{Gpu, compilar_de, elemento};
use crate::gpu3d::{Tres, Vista3d, falta};
use crate::nube::{Aspecto, NubeDePuntos};
use crate::trozos3d::Diag3d;

/// Los puntos de cada bufer (64 MB): lo que toda tarjeta admite.
const POR_BUFER: usize = 4_000_000;

const SOMBREADORES: &str = r#"
cbuffer Vista3d : register(b1) {
    row_major float4x4 mvp;
    float4 luz;
    float4 ojo;
    float4 corte;
    float4 sec_min;
    float4 sec_max;
    uint elegido;
    float claro;
    float2 pantalla;
};
cbuffer Nube : register(b2) {
    float4 caja;     // z abajo, z arriba, pixeles de un punto a distancia 1, el mayor
    float2 paso;     // un pixel
    float relieve;
    uint modo;
};

struct P {
    float4 pos : SV_Position;
    nointerpolation float3 c : COLOR;
    nointerpolation float lejos : LEJOS;
    nointerpolation float tam : TAMANO;
    float2 q : ESQUINA;
};

// De azul a rojo, con todos los tonos igual de legibles (Turbo, de Google).
float3 arco(float t) {
    t = saturate(t);
    float4 v = float4(1.0, t, t * t, t * t * t);
    float2 w = v.zw * v.z;
    return saturate(float3(
        dot(v, float4(0.13572138, 4.61539260, -42.66032258, 132.13108234)) + dot(w, float2(-152.94239396, 59.28637943)),
        dot(v, float4(0.09140261, 2.19418839, 4.84296658, -14.18503333)) + dot(w, float2(4.27729857, 2.82956604)),
        dot(v, float4(0.10667330, 12.64194608, -60.58204836, 110.36276771)) + dot(w, float2(-89.90310912, 27.34824973))));
}

// Las clases de la ASPRS: suelo, vegetacion, edificios, agua...
static const float3 CLASES[19] = {
    float3(0.60, 0.60, 0.60), float3(0.70, 0.70, 0.70), float3(0.66, 0.47, 0.30), float3(0.62, 0.80, 0.40),
    float3(0.36, 0.68, 0.30), float3(0.13, 0.50, 0.22), float3(0.93, 0.52, 0.28), float3(0.90, 0.20, 0.25),
    float3(0.95, 0.85, 0.35), float3(0.25, 0.55, 0.92), float3(0.55, 0.40, 0.65), float3(0.45, 0.47, 0.52),
    float3(0.80, 0.80, 0.55), float3(0.95, 0.75, 0.20), float3(0.98, 0.60, 0.15), float3(0.60, 0.30, 0.75),
    float3(0.85, 0.45, 0.75), float3(0.40, 0.75, 0.80), float3(1.00, 0.10, 0.10)
};

P vs_nube(float3 p : POS, float4 color : COLOR, uint2 at : ATRIBUTOS) {
    P o;
    o.pos = mul(float4(p, 1), mvp);
    o.lejos = o.pos.w;
    o.q = float2(0, 0);
    o.tam = clamp(caja.z / max(o.lejos, 1e-6), 1.5, caja.w);
    float3 c = color.rgb;
    if (modo == 1) c = arco((p.z - caja.x) / max(caja.y - caja.x, 1e-6));
    else if (modo == 2) { float i = 0.08 + 0.92 * float(at.x) / 255.0; c = float3(i, i, i); }
    else if (modo == 3) c = CLASES[min(at.y, 18u)];
    o.c = c;
    // Lo cortado y lo de detras del ojo, fuera de la pantalla.
    bool fuera = o.pos.w <= 0.0 || (corte.x > 0.5 && (any(p < sec_min.xyz) || any(p > sec_max.xyz)));
    if (fuera) { o.pos = float4(2, 2, 2, 1); o.tam = 0; }
    return o;
}

[maxvertexcount(4)]
void gs_nube(point P e[1], inout TriangleStream<P> s) {
    P o = e[0];
    if (o.tam <= 0.0) return;
    float4 c = o.pos;
    float2 d = o.tam / pantalla * c.w;
    // Fuera de la pantalla no se abre.
    if (any(abs(c.xy) > c.w + d)) return;
    [unroll] for (uint k = 0; k < 4; k++) {
        o.q = float2((k & 1) ? 1.0 : -1.0, (k & 2) ? 1.0 : -1.0);
        o.pos = float4(c.xy + o.q * d, c.zw);
        s.Append(o);
    }
}

struct Sale { float4 color : SV_Target0; float lejos : SV_Target1; };

Sale ps_nube(P i) {
    if (i.tam > 3.0 && dot(i.q, i.q) > 1.0) discard;
    Sale s;
    s.color = float4(i.c, 1);
    s.lejos = i.lejos;
    return s;
}

Texture2D<float4> t_color : register(t0);
Texture2D<float> t_lejos : register(t1);

float4 vs_relieve(uint i : SV_VertexID) : SV_Position {
    float2 c = float2((i << 1) & 2, i & 2);
    return float4(c * float2(2, -2) + float2(-1, 1), 0, 1);
}

float4 ps_relieve(float4 pos : SV_Position) : SV_Target {
    int2 a = int2(pos.xy);
    int2 tope = int2(pantalla) - 1;
    float4 c = t_color.Load(int3(a, 0));
    float z = t_lejos.Load(int3(a, 0));
    if (z <= 0.0 || relieve <= 0.0) return float4(c.rgb, 1);
    static const int2 VECINOS[8] = { int2(2, 0), int2(1, 1), int2(0, 2), int2(-1, 1),
                                     int2(-2, 0), int2(-1, -1), int2(0, -2), int2(1, -1) };
    float suma = 0.0, l = log2(z);
    [unroll] for (uint k = 0; k < 8; k++) {
        float n = t_lejos.Load(int3(clamp(a + VECINOS[k], int2(0, 0), tope), 0));
        if (n > 0.0) suma += max(0.0, l - log2(n));
    }
    return float4(c.rgb * exp(-suma / 8.0 * relieve), 1);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Uniformes {
    caja: [f32; 4],
    paso: [f32; 2],
    relieve: f32,
    modo: u32,
}

/// Un trozo de la nube: el sitio y el color, la intensidad y la clase.
struct Trozo {
    puntos: ID3D11Buffer,
    atributos: ID3D11Buffer,
    cuantos: u32,
}

/// La nube en la tarjeta.
pub struct NubeGpu {
    pub(crate) nube: NubeDePuntos,
    trozos: Vec<Trozo>,
    total: u32,
    espacio: f32,
    como: std::cell::Cell<(Aspecto, u32)>,
}

impl NubeGpu {
    pub fn total(&self) -> u32 {
        self.total
    }

    /// Como se ve y cuantos puntos se pintan en el fotograma que viene.
    pub fn poner(&self, a: Aspecto, cuantos: u32) {
        self.como.set((a, cuantos.clamp(1, self.total.max(1))));
    }
}

/// Los sombreadores y los lienzos de las dos pasadas.
pub(crate) struct Pasadas {
    vs: ID3D11VertexShader,
    gs: ID3D11GeometryShader,
    ps: ID3D11PixelShader,
    vs_relieve: ID3D11VertexShader,
    ps_relieve: ID3D11PixelShader,
    il: ID3D11InputLayout,
    cb: ID3D11Buffer,
    lienzos: Option<Lienzos>,
}

struct Lienzos {
    color: (ID3D11RenderTargetView, ID3D11ShaderResourceView),
    lejos: (ID3D11RenderTargetView, ID3D11ShaderResourceView),
    profundidad: ID3D11DepthStencilView,
}

impl Pasadas {
    pub(crate) fn soltar_lienzos(&mut self) {
        self.lienzos = None;
    }
}

impl Gpu {
    /// Sube los puntos, por trozos.
    pub(crate) fn subir_nube(&self, n: &NubeDePuntos) -> windows::core::Result<NubeGpu> {
        let nube = &n.0;
        let mut trozos = Vec::new();
        for desde in (0..nube.puntos.len()).step_by(POR_BUFER) {
            let r = desde..(desde + POR_BUFER).min(nube.puntos.len());
            let mut v = Vec::with_capacity(r.len() * 16);
            for (p, c) in nube.puntos[r.clone()].iter().zip(&nube.colores[r.clone()]) {
                for x in p {
                    v.extend_from_slice(&x.to_le_bytes());
                }
                v.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            let a: Vec<u8> = nube.intensidad[r.clone()]
                .iter()
                .zip(&nube.clases[r.clone()])
                .flat_map(|(i, c)| [*i, *c])
                .collect();
            trozos.push(Trozo {
                puntos: self
                    .buffer(&v, D3D11_BIND_VERTEX_BUFFER, 0)?
                    .ok_or_else(falta)?,
                atributos: self
                    .buffer(&a, D3D11_BIND_VERTEX_BUFFER, 0)?
                    .ok_or_else(falta)?,
                cuantos: r.len() as u32,
            });
        }
        let total = nube.puntos.len() as u32;
        Ok(NubeGpu {
            nube: n.clone(),
            trozos,
            total,
            espacio: crate::nube::espacio(nube.caja, total as usize),
            como: std::cell::Cell::new((Aspecto::default(), total)),
        })
    }

    fn pasadas_de_nube(&self) -> windows::core::Result<Pasadas> {
        let d = &self.dispositivo;
        let vs = compilar_de(SOMBREADORES, s!("vs_nube"), s!("vs_5_0"))?;
        let gs = compilar_de(SOMBREADORES, s!("gs_nube"), s!("gs_5_0"))?;
        let ps = compilar_de(SOMBREADORES, s!("ps_nube"), s!("ps_5_0"))?;
        let vr = compilar_de(SOMBREADORES, s!("vs_relieve"), s!("vs_5_0"))?;
        let pr = compilar_de(SOMBREADORES, s!("ps_relieve"), s!("ps_5_0"))?;
        let (mut a, mut b, mut c, mut e, mut f) = (None, None, None, None, None);
        let (mut il, mut cb) = (None, None);
        let mut atributos = elemento(s!("ATRIBUTOS"), DXGI_FORMAT_R8G8_UINT, 0, false);
        atributos.InputSlot = 1;
        // SAFETY: llamadas sobre el dispositivo propio; descripciones locales.
        unsafe {
            d.CreateVertexShader(&vs, None, Some(&mut a))?;
            d.CreateGeometryShader(&gs, None, Some(&mut b))?;
            d.CreatePixelShader(&ps, None, Some(&mut c))?;
            d.CreateVertexShader(&vr, None, Some(&mut e))?;
            d.CreatePixelShader(&pr, None, Some(&mut f))?;
            d.CreateInputLayout(
                &[
                    elemento(s!("POS"), DXGI_FORMAT_R32G32B32_FLOAT, 0, false),
                    elemento(s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM, 12, false),
                    atributos,
                ],
                &vs,
                Some(&mut il),
            )?;
            d.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of::<Uniformes>() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut cb),
            )?;
        }
        Ok(Pasadas {
            vs: a.ok_or_else(falta)?,
            gs: b.ok_or_else(falta)?,
            ps: c.ok_or_else(falta)?,
            vs_relieve: e.ok_or_else(falta)?,
            ps_relieve: f.ok_or_else(falta)?,
            il: il.ok_or_else(falta)?,
            cb: cb.ok_or_else(falta)?,
            lienzos: None,
        })
    }

    fn lienzos_de_nube(&self) -> windows::core::Result<Lienzos> {
        let (w, h) = (self.ancho, self.alto);
        let lienzo = |f: DXGI_FORMAT| -> windows::core::Result<_> {
            let bind = D3D11_BIND_FLAG(D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0);
            let t = self.textura(f, 1, bind, w, h)?;
            let mut v = None;
            // SAFETY: textura propia con BIND_SHADER_RESOURCE.
            unsafe {
                self.dispositivo
                    .CreateShaderResourceView(&t, None, Some(&mut v))?
            };
            Ok((self.vista_destino(&t)?, v.ok_or_else(falta)?))
        };
        let p = self.textura(DXGI_FORMAT_D32_FLOAT, 1, D3D11_BIND_DEPTH_STENCIL, w, h)?;
        Ok(Lienzos {
            color: lienzo(DXGI_FORMAT_B8G8R8A8_UNORM)?,
            lejos: lienzo(DXGI_FORMAT_R32_FLOAT)?,
            profundidad: self.vista_profundidad(&p)?,
        })
    }

    /// Los sombreadores y los lienzos, la primera vez y si cambio el tamano.
    pub(crate) fn preparar_nube(&mut self) -> windows::core::Result<()> {
        if self.tres.as_ref().is_some_and(|t| t.nube.is_none()) {
            let p = self.pasadas_de_nube()?;
            if let Some(t) = &mut self.tres {
                t.nube = Some(p);
            }
        }
        let faltan = |t: &Tres| t.nube.as_ref().is_some_and(|p| p.lienzos.is_none());
        if self.tres.as_ref().is_some_and(faltan) {
            let l = self.lienzos_de_nube()?;
            if let Some(p) = self.tres.as_mut().and_then(|t| t.nube.as_mut()) {
                p.lienzos = Some(l);
            }
        }
        Ok(())
    }

    /// **Pinta la nube** en `rtv`, que queda con el fondo y sus puntos.
    ///
    /// # Safety
    /// `rtv` es el destino de este dispositivo y este hilo.
    pub(crate) unsafe fn dibujar_nube(
        &self,
        t: &Tres,
        n: &NubeGpu,
        v: &Vista3d,
        fondo: &[f32; 4],
        rtv: &ID3D11RenderTargetView,
        diag: &mut Diag3d,
    ) {
        let Some(p) = &t.nube else { return };
        let Some(l) = &p.lienzos else { return };
        let (aspecto, pintados) = n.como.get();
        // Con menos puntos, mas grandes: que no se abran huecos.
        let menos = (n.total as f32 / pintados.max(1) as f32).sqrt();
        // El radio de los puntos de un modelo son 4,5 por la escala.
        let e = v.corte[2] / 4.5;
        let c = n.nube.0.caja;
        let u = Uniformes {
            caja: [
                c[2],
                c[5],
                v.arista[0] * n.espacio * menos * 1.6 * aspecto.tamano as f32,
                14.0 * e,
            ],
            paso: [1.0 / self.ancho as f32, 1.0 / self.alto as f32],
            relieve: if aspecto.relieve { 5.0 } else { 0.0 },
            modo: aspecto.color as u32,
        };
        let ctx = &self.contexto;
        // SAFETY: lo dice la funcion; recursos propios, y todo lo que se pone
        // aqui se quita antes de salir.
        unsafe {
            ctx.UpdateSubresource(&t.cb, 0, None, v as *const Vista3d as *const c_void, 0, 0);
            ctx.UpdateSubresource(
                &p.cb,
                0,
                None,
                &u as *const Uniformes as *const c_void,
                0,
                0,
            );
            let cbs = [Some(t.cb.clone()), Some(p.cb.clone())];
            ctx.VSSetConstantBuffers(1, Some(&cbs));
            ctx.GSSetConstantBuffers(1, Some(&cbs));
            ctx.PSSetConstantBuffers(1, Some(&cbs));
            // 1. Los puntos.
            ctx.ClearRenderTargetView(&l.color.0, fondo);
            ctx.ClearRenderTargetView(&l.lejos.0, &[0.0; 4]);
            ctx.ClearDepthStencilView(&l.profundidad, D3D11_CLEAR_DEPTH.0, 1.0, 0);
            ctx.OMSetRenderTargets(
                Some(&[Some(l.color.0.clone()), Some(l.lejos.0.clone())]),
                &l.profundidad,
            );
            ctx.RSSetViewports(Some(&[self.ventana_entera()]));
            ctx.RSSetState(&t.raster_id);
            ctx.OMSetBlendState(None, None, 0xffff_ffff);
            ctx.OMSetDepthStencilState(&t.prof, 0);
            ctx.IASetInputLayout(&p.il);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_POINTLIST);
            ctx.VSSetShader(&p.vs, None);
            ctx.GSSetShader(&p.gs, None);
            ctx.PSSetShader(&p.ps, None);
            let mut faltan = pintados;
            for z in &n.trozos {
                let k = z.cuantos.min(faltan);
                if k == 0 {
                    break;
                }
                let bufers = [Some(z.puntos.clone()), Some(z.atributos.clone())];
                ctx.IASetVertexBuffers(
                    0,
                    2,
                    Some(bufers.as_ptr()),
                    Some([16u32, 2].as_ptr()),
                    Some([0u32, 0].as_ptr()),
                );
                ctx.Draw(k, 0);
                diag.dibujos += 1;
                diag.indices += u64::from(k);
                faltan -= k;
            }
            ctx.GSSetShader(None, None);
            // 2. El relieve, a la ventana.
            ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            ctx.OMSetDepthStencilState(None, 0);
            ctx.RSSetState(None);
            ctx.IASetInputLayout(None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&p.vs_relieve, None);
            ctx.PSSetShader(&p.ps_relieve, None);
            ctx.PSSetShaderResources(0, Some(&[Some(l.color.1.clone()), Some(l.lejos.1.clone())]));
            ctx.Draw(3, 0);
            ctx.PSSetShaderResources(0, Some(&[None, None]));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_sombreadores_de_la_nube_compilan() {
        for (punto, perfil) in [
            (s!("vs_nube"), s!("vs_5_0")),
            (s!("gs_nube"), s!("gs_5_0")),
            (s!("ps_nube"), s!("ps_5_0")),
            (s!("vs_relieve"), s!("vs_5_0")),
            (s!("ps_relieve"), s!("ps_5_0")),
        ] {
            assert!(compilar_de(SOMBREADORES, punto, perfil).is_ok());
        }
    }

    /// **La nube pintada de verdad**, sin ensenar ventana: con sus puntos en
    /// su sitio, cada color y el relieve. Con `PINDESK_MUESTRAS` deja los PNG;
    /// con `PINDESK_NUBE`, los de ese fichero.
    #[test]
    #[ignore = "necesita GPU"]
    fn la_nube_se_pinta() {
        use crate::nube::ColorDeNube;
        use crate::orbita::Orbita;
        let ruta = std::env::var_os("PINDESK_NUBE").map(std::path::PathBuf::from);
        let m = match &ruta {
            Some(r) => crate::nube::leer(r, 3_000_000).unwrap(),
            None => {
                // Un terreno con lomas.
                let mut t = String::new();
                for i in 0..200 {
                    for j in 0..200 {
                        let (x, y) = (f64::from(i) * 0.1, f64::from(j) * 0.1);
                        let z = (x * 0.6).sin() * (y * 0.5).cos() * 2.0;
                        t.push_str(&format!("{x} {y} {z} {} {} 90\n", i % 256, j % 256));
                    }
                }
                crate::nube::modelo(
                    lector_nubes::leer_bytes(t.as_bytes(), "xyz", 1_000_000).unwrap(),
                )
            }
        };
        let (w, h) = (900, 600);
        let mut gpu = Gpu::para_medir(w, h).unwrap();
        let g = gpu.subir_3d(&m).unwrap();
        let c = m.caja;
        let radio = f64::from((c[3] - c[0]).hypot(c[4] - c[1]).hypot(c[5] - c[2])) / 2.0;
        let o = Orbita::encuadrar(c, w, h);
        let v = crate::ventana3d::vista_3d(&o, (w, h), radio, None, None, None, false, 1.0);
        let fondo = [0.13, 0.15, 0.19, 1.0];
        let mut fotos = Vec::new();
        let nube = g.nube().unwrap();
        for (nombre, color, relieve) in [
            ("color", ColorDeNube::Foto, true),
            ("altura", ColorDeNube::Altura, true),
            ("altura-lisa", ColorDeNube::Altura, false),
        ] {
            let a = Aspecto {
                color,
                tamano: 1.0,
                relieve,
            };
            nube.poner(a, nube.total());
            gpu.dibujar_3d(fondo, Some((&g, v)), true, &[]).unwrap();
            let (_, _, px) = gpu.leer_destino().unwrap();
            if let Some(d) = std::env::var_os("PINDESK_MUESTRAS") {
                let f = std::fs::File::create(
                    std::path::Path::new(&d).join(format!("nube-{nombre}.png")),
                )
                .unwrap();
                let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
                e.set_color(png::ColorType::Rgba);
                e.write_header().unwrap().write_image_data(&px).unwrap();
            }
            fotos.push(px);
        }
        let de_fondo = &fotos[0][0..4];
        let pintados = |p: &[u8]| p.chunks_exact(4).filter(|x| *x != de_fondo).count();
        if ruta.is_some() {
            return;
        }
        assert!(
            pintados(&fotos[0]) > (w * h / 10) as usize,
            "se ven los puntos"
        );
        assert!(fotos[0] != fotos[1] && fotos[1] != fotos[2]);
        let luz = |p: &[u8]| p.iter().map(|x| u64::from(*x)).sum::<u64>();
        assert!(luz(&fotos[1]) < luz(&fotos[2]), "el relieve oscurece");
        // Y se toca uno donde se ve.
        let centro = gpu.elegir(&g, &v, w as i32 / 2, h as i32 / 2).unwrap();
        assert!(centro.is_some());
    }
}
