# Cómo funciona por dentro · How it works inside

```mermaid
flowchart LR
  T[Texto<br/>typed] --> E
  V[Voz<br/>spoken] --> O[oido.rs<br/>voz a texto] --> E
  E[entender.rs + moldes.rs<br/>qué se pidió] --> C[charla.rs<br/>el hilo]
  B[Botones<br/>buttons] --> M
  C --> M[Motor::pedir<br/>lista cerrada]
  M --> P[preparar<br/>se muestra]
  P --> S{¿Sí?}
  S -- pase de un uso --> H[Se hace y se anota]
  H -. si hace falta .-> A[Ayudante con permiso<br/>de administrador]
```

**English.** Text, speech and buttons all end in one door, `Motor::pedir`, which only knows a closed list of orders. Orders that change something come in two steps: `preparar_…` returns what would happen and a pass; `confirmar` spends that pass, once. The window never touches the PC by itself.

**Español.** Lo escrito, lo hablado y los botones entran por una sola puerta, `Motor::pedir`, que conoce una lista cerrada de órdenes. Lo que cambia algo va en dos pasos: `preparar_…` devuelve qué pasaría y un pase; `confirmar` gasta ese pase, una sola vez. La ventana nunca toca la PC por su cuenta.

## Las piezas · The parts

| Archivo | Qué hace · What it does |
| --- | --- |
| `motor/src/motor.rs` | La puerta única · The single door |
| `motor/src/entender.rs`, `moldes.rs` | De una frase a un pedido, con errores de tipeo · From a sentence to an order, typos included |
| `motor/src/contexto.rs` | “Esta canción”, “lo que estoy viendo” · “This song”, “what I'm watching” |
| `motor/src/oido.rs`, `atento.rs`, `llamado.rs` | Voz a texto, y la espera de “Hola Visión” · Speech to text, and the wait for “Hola Visión” |
| `motor/src/limpieza.rs`, `rutas.rs`, `intocables.rs` | Qué se puede limpiar y qué nunca · What may be cleaned, and what never |
| `motor/src/ayudante.rs`, `canal.rs` | El ayudante con permiso y su canal privado · The elevated helper and its private channel |
| `motor/src/autentica.rs` | La firma de las versiones · Release signatures |
| `motor/src/grabar/` | La pantalla a MP4, con Media Foundation · Screen to MP4, with Media Foundation |
| `ventana/src/gema.rs` | La gema, en OpenGL · The gem, in OpenGL |
| `ventana/ui/app.slint` | La ventana · The window |

La red que espera “Hola Visión” (`motor/datos/llamado.bin`, 266 KB) es propia y se entrenó con voces artificiales.
The network that waits for “Hola Visión” (`motor/datos/llamado.bin`, 266 KB) is our own, trained on synthetic voices.
