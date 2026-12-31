#!/bin/bash
# arma.sh <vision.exe> <instalador.exe> [carpeta voz] : arma el instalador. Pide makensis (paquete nsis).
# Lo de la carpeta "voz" se instala al lado de vision.exe y se desinstala archivo por archivo, por su nombre.
set -e
L=$(mktemp -d); X=()
if [ -n "$3" ]; then
  V3=$(realpath "$3"); X=(-DVOZ="$L")
  { echo '  SetOutPath "$INSTDIR\voz"'; for f in "$V3"/*; do [ -f "$f" ] && echo "  File \"$f\""; done; echo '  SetOutPath "$INSTDIR"'; } > "$L/voz-poner.nsh"
  { for f in "$V3"/*; do [ -f "$f" ] && echo "  Delete \"\$INSTDIR\\voz\\$(basename "$f")\""; done; echo '  RMDir "$INSTDIR\voz"'; } > "$L/voz-sacar.nsh"
  sed -i '1s/^/\xef\xbb\xbf/' "$L"/voz-*.nsh
fi
E1=$(realpath "$1"); S1=$(realpath -m "$2"); cd "$(dirname "$0")"; V=$(sed -n 's/^version = "\(.*\)"/\1/p' ../../Cargo.toml | head -1)
python3 -c "import sys
s=open('LEEME-instalada.txt',encoding='utf-8').read(); open(sys.argv[1],'w',encoding='utf-8-sig',newline='\r\n').write(s)" "$L/LEEME.txt"
LC_ALL=C.UTF-8 makensis -V3 "${X[@]}" -DVERSION=$V -DEXE="$E1" -DLEEME="$L/LEEME.txt" -DSALIDA="$S1" vision.nsi
