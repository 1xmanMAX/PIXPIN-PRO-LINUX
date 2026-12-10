"""PixAgent de verdad (su create_app, su WebSocket, sus herramientas) con un modelo
de mentira, para probar el cliente de PinDesk sin clave de API (docs/integraciones.md, 7.1).

Uso: python herramientas/pixagent_de_prueba.py <repo de PixAgent> <carpeta temporal> <puerto>
y luego: PIXAGENT_PRUEBA=127.0.0.1:<puerto> cargo test -p pindesk-pixagent con_el_pixagent -- --ignored
"""
import os
import sys
from types import SimpleNamespace as NS

repo, tmp, puerto = sys.argv[1], sys.argv[2], int(sys.argv[3])
os.environ["PIXAGENT_HOME"] = os.path.join(tmp, "home")
os.environ["PIXAGENT_WORKSPACE"] = os.path.join(tmp, "ws")
sys.path.insert(0, repo)

from pixagent.config import load_settings  # noqa: E402
from pixagent.web.server import create_app  # noqa: E402


def tu(id_, name, inp):
    return NS(type="tool_use", id=id_, name=name, input=inp,
              model_dump=lambda **k: {"type": "tool_use", "id": id_, "name": name, "input": inp})


def txt(t):
    return NS(type="text", text=t, model_dump=lambda **k: {"type": "text", "text": t})


class FakeLLM:
    def __init__(self):
        self.paso = 0

    def turn(self, messages, tools, emit):
        self.paso += 1
        if self.paso == 1:
            content = [txt("Voy."),
                       tu("t1", "write_file", {"path": "outputs/resultado.md",
                                               "content": "# Hecho por PixAgent para PinDesk\n"}),
                       tu("t2", "run_shell", {"command": "echo hola"})]
            stop = "tool_use"
        else:
            content = [txt("Listo: outputs/resultado.md")]
            stop = "end_turn"
        for b in content:
            if b.type == "text":
                emit({"type": "text_delta", "text": b.text})
        return NS(content=content, stop_reason=stop,
                  usage=NS(input_tokens=10, output_tokens=5, cache_read_input_tokens=0))


s = load_settings()
s.enable_web = False
s.permission_mode = "auto"
app = create_app(s, llm_factory=lambda st: FakeLLM())

import uvicorn  # noqa: E402

uvicorn.run(app, host="127.0.0.1", port=puerto, log_level="warning")
