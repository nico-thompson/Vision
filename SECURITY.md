# Security

[Español](#español)

**Found a hole?** Please do not open a public issue. Use [*Report a vulnerability*](https://github.com/nico-thompson/Vision/security/advisories/new): only the author sees it. Tell us the version, what you did and what happened. Fixes go into the newest version only.

## How it is protected

Nothing here depends on the code being hidden.

- **A closed list of actions.** Every order, typed, spoken or clicked, ends in the same list. Visión never runs text as a command.
- **One-use passes.** Anything that deletes, closes or changes something is prepared, shown and confirmed. The confirmation can be used once, for that action only.
- **Administrator rights only when needed.** A separate helper knows a short list of tasks, checks everything again and talks to the window over a private channel where each side verifies the other.
- **No following links.** Deleting folders or registry keys never leaves the place being cleaned through a shortcut or a junction.
- **Signed updates.** A new version is accepted only if its description carries Visión's signature, it is newer than yours, it comes from GitHub, and its size and SHA-256 match. It asks before installing.

## What it cannot do

No program can promise to be unbreakable. Malware that already has administrator rights can tamper with Visión as with anything else, and turning off Windows' User Account Control removes one of the barriers. The installer does not carry a Windows code-signing certificate yet.

---

## Español

**¿Encontraste una falla?** No abras un reporte público. Usá [*Report a vulnerability*](https://github.com/nico-thompson/Vision/security/advisories/new): la ve solo el autor. Contá la versión, qué hiciste y qué pasó. Los arreglos van en la versión más nueva.

Cómo está protegida, sin que nada dependa de esconder el código:

- **Lista cerrada de acciones.** Lo escrito, lo hablado y los botones terminan en la misma lista. Visión nunca ejecuta un texto como si fuera un comando.
- **Pases de un solo uso.** Lo que borra, cierra o cambia algo se prepara, se muestra y se confirma. La confirmación sirve una vez y para esa acción.
- **Permiso de administrador solo cuando hace falta.** Un ayudante aparte sabe pocas tareas, revisa todo de nuevo y habla con la ventana por un canal privado donde cada uno comprueba al otro.
- **No sigue enlaces.** Al borrar carpetas o claves del registro, nunca se sale del lugar que se está limpiando.
- **Actualizaciones firmadas.** Una versión se acepta solo si lleva la firma de Visión, es más nueva, viene de GitHub y coinciden su tamaño y su SHA-256. Pregunta antes de instalar.

Ningún programa puede prometer que es inviolable: un virus con permiso de administrador puede con cualquiera, y sin el control de cuentas de Windows se pierde una barrera. El instalador todavía no lleva firma de Windows.
