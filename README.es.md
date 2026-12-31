<div align="center">

<img src="docs/img/banner-es.png" alt="Visión, el asistente para tu PC con Windows" width="100%">

**Hablale a tu PC. Te contesta, te muestra lo que va a hacer y recién entonces lo hace.**

[![Última versión](https://img.shields.io/github/v/release/nico-thompson/Vision?label=versi%C3%B3n&color=8ec9f0)](https://github.com/nico-thompson/Vision/releases/latest)
[![Licencia: GPL v3](https://img.shields.io/badge/licencia-GPL--3.0-e8a33d)](LICENSE)
![Windows 10 y 11 de 64 bits](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-3a3f47)
![Hecho en Rust](https://img.shields.io/badge/hecho%20en-Rust-3a3f47)

[**Descargar**](https://github.com/nico-thompson/Vision/releases/latest) · [Qué le podés pedir](#qué-le-podés-pedir) · [Privacidad](#privacidad) · [Compilarlo](#compilarlo) · [**English**](README.md)

</div>

<br>

<div align="center"><img src="docs/img/demo-es.gif" alt="Alguien escribe “¿cómo está mi PC?” y Visión contesta con datos en vivo" width="860"></div>

<br>

Visión es un asistente para Windows. Le escribís o le hablás como hablás siempre, y abre programas, pone música, graba la pantalla, te explica por qué la PC anda lenta y limpia lo que vos elijas. Es **un solo proceso**, funciona **sin cuenta** y te entiende **en tu propia PC**.

## Qué le podés pedir

| Vos decís | Visión |
| --- | --- |
| *“¿Por qué está lenta la PC?”* | Mira datos reales y te da hasta tres causas, cada una con su arreglo |
| *“Abrí Discord”* · *“entrá a YouTube”* | Encuentra el programa o la página, y si hay dos parecidos te pregunta |
| *“Poné De Música Ligera”* | Lo abre en tu navegador |
| *“Grabá la pantalla”* | Graba en MP4, con sonido, hasta que le digas que frene |
| *“Limpiá la PC”* | Te lista cada cosa con su tamaño y espera tu sí |
| *“Cerralo”* · *“el segundo”* | Sigue el hilo de la charla |
| *“Cuando diga wsp me refiero a WhatsApp”* | Lo recuerda, en tu PC, hasta que le pidas olvidarlo |
| *“No cierres Discord”* | Lo deja como está, y te lo dice |

No hay un modelo de lenguaje atrás. Unas 4.100 formas de pedir en seis idiomas, más un poco de tolerancia a los errores de tipeo, convierten lo que decís en una acción de una lista cerrada. No puede ejecutar un comando inventado.

## Más de cerca

<table>
<tr>
<td width="50%"><img src="docs/img/es-pc.png" alt="Los datos de la PC en vivo"></td>
<td width="50%"><img src="docs/img/es-limpieza.png" alt="La limpieza, con cada cosa a la vista antes de borrar"></td>
</tr>
<tr>
<td><b>Tu PC, en vivo.</b> Procesador, memoria, placa de video, discos e internet, y un botón que libera la memoria que nadie usa y muestra el antes y el después medidos.</td>
<td><b>Una limpieza que se entiende.</b> Qué es, dónde está y cuánto pesa. Lo dudoso va aparte y sin tildar.</td>
</tr>
<tr>
<td><img src="docs/img/es-programas.png" alt="La pantalla de programas"></td>
<td><img src="docs/img/es-modos.png" alt="La pantalla de modos"></td>
</tr>
<tr>
<td><b>Programas.</b> Qué consume más, qué se abre con Windows, qué se puede actualizar, y desinstalar viendo qué quedó.</td>
<td><b>Modos y rutinas.</b> Juego, trabajo y noche, a tu gusto.</td>
</tr>
</table>

<sub>Pantallas sacadas en una máquina de prueba, con programas de ejemplo.</sub>

**También trae:** mapa del disco y buscador de duplicados, biblioteca de juegos con copia de las partidas, notas, frases propias (*“cuando diga a jugar, abrí Steam”*), un medidor flotante, arreglos rápidos de sonido e internet, tema claro y oscuro, y tres tamaños de letra.

**Órdenes por voz.** Apretá <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>A</kbd> o, si lo prendés, decí “Hola Visión”. La voz se reconoce en tu PC, con un modelo que se baja una sola vez (466 MB) y solo si lo querés.

**Idiomas.** Español, inglés, portugués, francés, italiano y alemán. Todavía no revisó las traducciones nadie que hable esos idiomas: si ves algo raro, avisá.

## Lo que no hace

- **Borrar o cerrar algo sin mostrártelo antes.** Los archivos grandes y los duplicados van a la Papelera. Los temporales se borran para siempre, después de tu sí.
- **Tocar tus archivos personales por su cuenta.** Documentos, Descargas, Escritorio, Imágenes, Videos, Música y OneDrive nunca entran en una limpieza.
- **Apagar Defender, Windows Update o el firewall,** ni barrer el registro para “optimizarlo”.
- **Prometer más FPS.** Muestra lo que midió y, si no sabe algo, lo dice.

Arranca en **modo simulación**: muestra lo que haría y no cambia nada hasta que lo apagues.

## Privacidad

Sin cuenta, sin seguimiento y sin publicidad. Tus ajustes, notas e historial quedan en `%LOCALAPPDATA%\Vision`. Visión sale a internet para ver si acá hay una versión nueva, para bajar el reconocedor de voz si se lo pedís, y cuando le pedís algo que necesita internet. [La lista completa es corta.](PRIVACY.md#español)

## Instalarlo

1. Bajá `Vision-instalador.exe` de la [última versión](https://github.com/nico-thompson/Vision/releases/latest).
2. Abrilo. **Lo más probable es que Windows diga “Windows protegió su PC”.** Visión todavía no tiene firma de Windows, así que Windows no la reconoce. Para seguir: *Más información* y después *Ejecutar de todas formas*.
3. Si preferís comprobarlo antes, compará el archivo con el SHA-256 de la página de la versión:
   ```powershell
   Get-FileHash .\Vision-instalador.exe
   ```

Pide Windows 10 u 11 de 64 bits. Procesador Intel o AMD, y placa de video NVIDIA, AMD o Intel. Para sacarlo, *Aplicaciones instaladas* de Windows.

## Cómo viene

Visión es joven, y por algo el número está por debajo de 1.0. La mayoría de las pruebas se hacen en un Windows emulado (Wine); el resto, en una PC real con Windows 11 y placa NVIDIA.

| Visto andar en una PC real | Todavía sin confirmar en una PC real |
| --- | --- |
| La ventana y su gema en 3D, en un solo proceso | Placas AMD e Intel |
| Liberar memoria | “Hola Visión” con una voz real, en una llamada o en un juego |
| Abrir páginas | Grabar en menor resolución con un juego abierto |
| Grabar la pantalla a 60 cuadros | Windows 10 |

En esa PC, la 0.4.3 usó unos 190 MB con la ventana abierta. Si algo falla en la tuya, [contalo](https://github.com/nico-thompson/Vision/issues/new/choose): es lo que más ayuda al proyecto.

## Compilarlo

Visión se compila desde Linux.

```bash
sudo apt install mingw-w64 nsis
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu -p vision-ventana
ventana/instalador/arma.sh target/x86_64-pc-windows-gnu/release/vision.exe Vision-instalador.exe voz
```

| Carpeta | Qué hay |
| --- | --- |
| [`motor/`](motor) | El motor: todo lo que mira o cambia la PC, y lo que entiende los pedidos |
| [`ventana/`](ventana) | La ventana, dibujada con Slint y OpenGL, y el instalador |
| [`color/`](color) | Las cuentas por punto del grabador de pantalla |
| [`voz/`](voz) | Las bibliotecas que reconocen la voz |

[Cómo funciona por dentro](docs/COMO-FUNCIONA.md) · [Colaborar](CONTRIBUTING.md#español) · [Seguridad](SECURITY.md#español) · [Cambios](CHANGELOG.md)

## Créditos

Hecho por **Nico Thompson**. [GPL-3.0](LICENSE).

[![Hecho con Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg)](https://slint.dev)

La ventana está hecha con [Slint](https://slint.dev). La voz usa [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), [ONNX Runtime](https://github.com/microsoft/onnxruntime) y [Silero VAD](https://github.com/snakers4/silero-vad), con modelos de NVIDIA. La letra es [Geist](https://github.com/vercel/geist-font). [Todas las licencias.](THIRD_PARTY.md)
