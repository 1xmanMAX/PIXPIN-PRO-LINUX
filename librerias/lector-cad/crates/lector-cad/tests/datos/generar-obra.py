"""Genera `obra.dwg`, el plano de prueba de Planos (DWG R2000, propio, pequeño).

Se dibuja con ezdxf (DXF R2000) y se pasa a DWG con `dwgwrite` de LibreDWG (ninguno de los dos va con Universal
Editor: solo hacen falta para volver a generar el archivo, que se sube ya hecho):

    python3 -m venv /tmp/ve && /tmp/ve/bin/pip install ezdxf
    /tmp/ve/bin/python generar.py && dwgwrite -y -o obra.dwg obra.dxf && rm obra.dxf

Tiene lo que más se usa en un plano de obra: capas con color (índice y verdadero), tipo de línea, grosor, una capa
apagada, una congelada y una bloqueada (dwgwrite no guarda estas dos marcas); textos con tildes y eñes, un MTEXT de dos líneas, polilíneas con
arcos y anchos, círculo, arco, elipse, spline, sombreado sólido y con patrón, un bloque con atributos insertado dos
veces, una directriz y una presentación «A3» con su ventana.
"""
import ezdxf
from ezdxf.enums import TextEntityAlignment

doc = ezdxf.new("R2000", setup=True)
doc.header["$INSUNITS"] = 6  # metros
doc.header["$MEASUREMENT"] = 1
# dwgwrite deja el alto del MTEXT en 0: con $TEXTSIZE = alto del MTEXT, la copia DXF lo escribe con el alto pensado
doc.header["$TEXTSIZE"] = 0.18
L = doc.layers
L.add("MUROS", color=7, lineweight=50)
L.add("EJES", color=1, linetype="DASHED")
L.add("TEXTOS", color=3)
L.add("COTAS", color=4)
L.add("MOBILIARIO", color=30)
L.get("MOBILIARIO").rgb = (210, 120, 40)
L.add("APAGADA", color=5).off()
L.add("CONGELADA", color=6).freeze()
L.add("BLOQUEADA", color=8).lock()
doc.styles.add("ARIAL", font="arial.ttf")
msp = doc.modelspace()

# muros: una polilínea cerrada con un arco y otra con ancho
msp.add_lwpolyline([(0, 0), (10, 0, 0, 0, 0.5), (10, 6), (0, 6)], format="xyseb", close=True, dxfattribs={"layer": "MUROS"})
msp.add_lwpolyline([(0, 3), (4, 3)], dxfattribs={"layer": "MUROS", "const_width": 0.15})
msp.add_line((5, -1), (5, 7), dxfattribs={"layer": "EJES"})
msp.add_line((-1, 3), (11, 3), dxfattribs={"layer": "EJES"})
msp.add_circle((7.5, 4.5), 0.6, dxfattribs={"layer": "MOBILIARIO"})
msp.add_arc((2, 3), 1.0, 0, 90, dxfattribs={"layer": "MUROS"})
msp.add_ellipse((7.5, 1.5), major_axis=(1.2, 0), ratio=0.5, dxfattribs={"layer": "MOBILIARIO"})
msp.add_open_spline([(1, 1), (2, 2.2), (3, 0.8), (4, 1.6)], dxfattribs={"layer": "MOBILIARIO"})
msp.add_point((5, 3), dxfattribs={"layer": "EJES"})
msp.add_solid([(9, 5), (9.5, 5), (9, 5.5), (9.5, 5.5)], dxfattribs={"layer": "MOBILIARIO", "color": 2})
msp.add_line((0, 7), (3, 7), dxfattribs={"layer": "APAGADA"})
msp.add_line((0, 7.5), (3, 7.5), dxfattribs={"layer": "CONGELADA"})
msp.add_line((0, 8), (3, 8), dxfattribs={"layer": "BLOQUEADA"})

# textos
msp.add_text("SALA-COMEDOR", height=0.3, dxfattribs={"layer": "TEXTOS", "style": "ARIAL"}).set_placement((1, 4.5))
msp.add_text("Baño · NPT +0,15 m · Ø 2\"", height=0.2, dxfattribs={"layer": "TEXTOS"}).set_placement((6, 3.5), align=TextEntityAlignment.MIDDLE_CENTER)
msp.add_mtext("Nota: verificar en obra\\Pcotas y niveles", dxfattribs={"layer": "TEXTOS", "char_height": 0.18, "width": 6.0, "insert": (0.5, -1.0)})

# sombreados
h = msp.add_hatch(color=8, dxfattribs={"layer": "MUROS"})
h.paths.add_polyline_path([(8, 0.2), (9.8, 0.2), (9.8, 1.0), (8, 1.0)], is_closed=True)
h2 = msp.add_hatch(dxfattribs={"layer": "MOBILIARIO"})
h2.set_pattern_fill("ANSI31", scale=0.05)
h2.paths.add_polyline_path([(6, 4), (7, 4), (7, 5), (6, 5)], is_closed=True)

# un bloque con atributos, insertado dos veces
b = doc.blocks.new("PUERTA", base_point=(0, 0))
b.add_line((0, 0), (0.9, 0))
b.add_arc((0, 0), 0.9, 0, 90)
b.add_attdef("CODIGO", (0.1, 0.3), dxfattribs={"height": 0.12})
for i, (x, y) in enumerate([(3, 0), (6, 6)]):
    ins = msp.add_blockref("PUERTA", (x, y), dxfattribs={"layer": "MUROS", "rotation": 0 if i == 0 else 180})
    ins.add_auto_attribs({"CODIGO": f"P-0{i + 1}"})

# una directriz (las cotas no: dwgwrite no enlaza su bloque)
msp.add_leader([(7.5, 4.5), (8.5, 5.5), (9.2, 5.5)], dxfattribs={"layer": "COTAS"})

# presentación A3 con una ventana que mira la planta (y la capa EJES inutilizada en ella)
lay = doc.layouts.new("A3")
lay.page_setup(size=(420, 297), margins=(10, 10, 10, 10), units="mm")
vp = lay.add_viewport(center=(200, 150), size=(300, 200), view_center_point=(5, 3), view_height=10)
vp.frozen_layers = ["EJES"]
lay.add_text("PLANTA · ESC. 1/50", height=5).set_placement((60, 30))

doc.saveas("obra.dxf")
