#!/usr/bin/env python3
"""Arma novedades.json, la ficha que Visión lee para saber si hay una versión nueva.

  python3 herramientas/novedades.py <dueño/repositorio> <version> <instalador.exe> <salida.json> "Cambio 1" "Cambio 2"

Después se firma, en la PC del autor:  minisign -Sm novedades.json -s vision.key -x novedades.json.firma
La clave privada nunca va en el repositorio."""
import hashlib, json, re, sys
from pathlib import Path

repo, version, exe, salida, *cambios = sys.argv[1:]
assert re.fullmatch(r"[\w.-]+/[\w.-]+", repo), "repositorio: dueño/nombre"
assert re.fullmatch(r"\d+\.\d+\.\d+", version), "versión: 1.2.3"
assert cambios and len(cambios) <= 12 and all(len(c) <= 200 for c in cambios), "entre 1 y 12 cambios, de hasta 200 letras"
b = Path(exe).read_bytes()
assert len(b) <= 200 << 20, "el instalador pasa los 200 MB"
f = {"programa": "vision", "version": version, "direccion": f"https://github.com/{repo}/releases/download/v{version}/Vision-instalador.exe",
     "bytes": len(b), "sha256": hashlib.sha256(b).hexdigest(), "cambios": cambios}
Path(salida).write_text(json.dumps(f, ensure_ascii=False), encoding="utf-8")
print(f["sha256"])
