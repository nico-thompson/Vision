# Contributing

[Español](#español)

The easiest ways to help, none of which need code:

- **Try it on your PC and tell us how it went,** above all with an AMD or Intel graphics card, or on Windows 10.
- **Report a sentence it did not understand.** Copy it exactly as you wrote it.
- **Fix a translation.** They have not been reviewed by native speakers.

**Before writing a new feature, open an issue** so we can agree on it. Visión stays simple on purpose.

## Where things are

| To change | Edit |
| --- | --- |
| Words it understands | `motor/entiende/<language>.txt` |
| Ways of asking | `motor/entiende/moldes/<language>.txt`, explained at the top of `motor/src/moldes.rs` |
| Test sentences | `motor/entiende/pruebas/` |
| What it answers | `motor/textos-fuente/<language>.txt`, then `python3 motor/textos-fuente/a_json.py motor/textos-fuente motor/idiomas` |
| Texts in the window | `ventana/textos/<language>.json` and `ventana/idiomas/<language>.js` |

The code and its comments are in Spanish. Pull requests in English are fine.

## Tests

With `wine` installed and a display (or `xvfb-run`):

```bash
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine
xvfb-run -a cargo test --target x86_64-pc-windows-gnu -p vision-motor --lib
```

The larger tests, in `motor/tests/`, create and delete files and registry keys. Run them in a throwaway Wine prefix, one at a time, never on a Windows you care about.

## Rules that are not up for debate

1. Nothing is deleted, closed or changed without being shown and confirmed first.
2. Personal folders never enter an automatic cleanup.
3. Defender, Windows Update and the firewall are not touched.
4. Audio, notes and history do not leave the PC.
5. Numbers shown are measured, not estimated to look good.

---

## Español

Las formas más fáciles de ayudar, sin programar:

- **Probala en tu PC y contá cómo te fue,** sobre todo con placa AMD o Intel, o con Windows 10.
- **Avisá qué frase no entendió.** Copiala tal cual la escribiste.
- **Corregí una traducción.** No las revisó nadie que hable esos idiomas.

**Antes de programar algo nuevo, abrí un reporte** y lo charlamos. Visión es simple a propósito.

El cuadro de arriba dice qué archivo tocar para cada cosa, y las cinco reglas valen siempre: nada se borra, se cierra ni se cambia sin mostrarlo y confirmarlo; las carpetas personales no entran en una limpieza automática; Defender, Windows Update y el firewall no se tocan; el audio, las notas y el historial no salen de la PC; y los números que se muestran son medidos.
