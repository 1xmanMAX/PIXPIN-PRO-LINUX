"""Genera los planos de prueba de ue-cad con ezdxf (MIT): python3 -I generar.py <carpeta> [--100k].

Son planos propios (una planta con ejes, muros, columnas con atributo, cotas, textos, MTEXT con formato, sombreados,
spline, elipse y una presentación con ventana), en R12, R2000 (ANSI_1252, con «ñ», «°» y «Ø»), R2018 (UTF-8), R2018
binario y R2000 con finales de línea CRLF. Con --100k, además, uno de 100 000 entidades para medir el rendimiento.
"""
import os, random, sys
import ezdxf

def planta(ver):
    doc = ezdxf.new(ver, setup=True)
    doc.header['$INSUNITS'] = 6
    for n, c in [('MUROS', 7), ('EJES', 1), ('COTAS', 3), ('TEXTOS', 2), ('ACERO', 5)]:
        doc.layers.add(n, color=c)
    msp = doc.modelspace()
    for i in range(3):
        msp.add_line((i * 5, -1), (i * 5, 9), dxfattribs={'layer': 'EJES'})
    poly = msp.add_polyline2d if ver == 'R12' else msp.add_lwpolyline
    poly([(0, 0), (10, 0), (10, 8), (0, 8)], close=True, dxfattribs={'layer': 'MUROS'})
    b = doc.blocks.new('COLUMNA_30x30')
    (b.add_polyline2d if ver == 'R12' else b.add_lwpolyline)([(-.15, -.15), (.15, -.15), (.15, .15), (-.15, .15)], close=True)
    b.add_attdef('ID', (0.2, 0.2), dxfattribs={'height': 0.15})
    for i, (x, y) in enumerate([(0, 0), (5, 0), (10, 0), (0, 8), (5, 8), (10, 8)]):
        ins = msp.add_blockref('COLUMNA_30x30', (x, y), dxfattribs={'layer': 'MUROS'})
        ins.add_auto_attribs({'ID': f'C-{i + 1}'})
    d = msp.add_linear_dim(base=(0, -2), p1=(0, 0), p2=(5, 0), dimstyle='EZDXF', dxfattribs={'layer': 'COTAS'})
    d.render()
    msp.add_text('PLANTA TIPICA', height=0.4, dxfattribs={'layer': 'TEXTOS'}).set_placement((0, 10))
    msp.add_text('V-101 25x50', height=0.25, dxfattribs={'layer': 'TEXTOS'}).set_placement((1, 4.2))
    if ver != 'R12':
        msp.add_text('Señal 30° Ø12', height=0.25, dxfattribs={'layer': 'TEXTOS'}).set_placement((1, 5))
        msp.add_mtext(r'\fArial|b1;VIGA V-101\P{\C1;25x50} f' + "'" + 'c=210', dxfattribs={'layer': 'TEXTOS', 'char_height': 0.25}).set_location((11, 6))
        h = msp.add_hatch(color=3, dxfattribs={'layer': 'MUROS'})
        h.set_pattern_fill('ANSI31', scale=0.5)
        h.paths.add_polyline_path([(1, 1), (4, 1), (4, 3), (1, 3)], is_closed=True)
        msp.add_spline([(0, 12), (2, 14), (4, 11), (6, 13), (8, 12)], dxfattribs={'layer': 'ACERO'})
        msp.add_ellipse((7, 4), major_axis=(1.5, 0), ratio=0.5)
        lay = doc.layouts.new('A3-ESTRUCTURAS')
        lay.page_setup(size=(420, 297), margins=(10, 10, 10, 10), units='mm')
        lay.add_viewport(center=(200, 148), size=(380, 260), view_center_point=(5, 4), view_height=14)
        lay.add_text('LAMINA E-01', height=5).set_placement((330, 20))
    msp.add_circle((5, 4), 0.5, dxfattribs={'layer': 'ACERO'})
    msp.add_arc((5, 4), 1, 0, 90)
    return doc

def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    planta('R12').saveas(os.path.join(out, 'planta-r12.dxf'))
    planta('R2000').saveas(os.path.join(out, 'planta-r2000.dxf'), encoding='cp1252')
    planta('R2018').saveas(os.path.join(out, 'planta-r2018.dxf'))
    planta('R2018').saveas(os.path.join(out, 'planta-r2018-bin.dxf'), fmt='bin')
    p = os.path.join(out, 'planta-crlf.dxf')
    planta('R2000').saveas(p, encoding='cp1252')
    b = open(p, 'rb').read().replace(b'\r\n', b'\n').replace(b'\n', b'\r\n')
    open(p, 'wb').write(b)
    if '--100k' in sys.argv:
        doc = ezdxf.new('R2018')
        msp = doc.modelspace()
        random.seed(1)
        for n, c in [('L1', 1), ('L2', 3), ('L3', 5), ('L4', 2)]:
            doc.layers.add(n, color=c)
        for i in range(100000):
            x, y = random.uniform(0, 1000), random.uniform(0, 1000)
            k = i % 4
            a = {'layer': 'L%d' % (k + 1)}
            if k == 0:
                msp.add_line((x, y), (x + random.uniform(-5, 5), y + random.uniform(-5, 5)), dxfattribs=a)
            elif k == 1:
                msp.add_circle((x, y), random.uniform(.1, 2), dxfattribs=a)
            elif k == 2:
                msp.add_lwpolyline([(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)], close=True, dxfattribs=a)
            else:
                msp.add_text(f'T{i}', height=0.5, dxfattribs=a).set_placement((x, y))
        doc.saveas(os.path.join(out, 'stress-100k.dxf'))

main()
