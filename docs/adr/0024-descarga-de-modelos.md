# 0024. Descarga de los modelos

- Estado: Aceptada
- Fecha: 2026-12-24
- Requerimientos: RF-08, RNF-03, RNF-04

## Contexto

La especificación pide descargar el modelo en el primer arranque y verificar su SHA-256 (RF-08). También pide que esa sea la única llamada de red de la app (RNF-04). No dice:

- Con qué librería se descarga, ni en qué parte de la arquitectura vive la red.
- Qué pasa si la descarga se corta, si la persona la cancela o si el archivo llega dañado.
- Cuánto se espera a una red que no responde.
- Cuándo empieza a usarse el modelo descargado, y qué pasa si después se daña.

El modelo rápido mide 60 MB y el preciso 190 MB. Con una conexión doméstica son varios minutos, así que un corte a la mitad es un caso normal.

## Decisión

**Dónde vive** (`crates/dicta-adapters/src/download.rs`):

- `download` es una función de `dicta-adapters`, sin un puerto nuevo en el núcleo. La sesión no descarga nada, igual que no lista micrófonos (ADR 0023).
- `deny.toml` solo deja entrar `ureq` por `dicta-adapters`. Así la única llamada de red queda en un solo lugar, y `cargo deny check` lo comprueba.
- `models.rs` tiene el catálogo: nombre, URL, tamaño y SHA-256 de cada archivo. Una prueba comprueba que coincide con la tabla «Modelos» del README.

**Librería:**

- `ureq` 3, sin las features por defecto y con `native-tls-no-default`. Es bloqueante, como los demás hilos de la app.
- Usa el TLS y los certificados del sistema: Schannel en Windows y Security.framework en macOS. Así acepta también los certificados que instala una empresa.
- `sha2` calcula el SHA-256.

**Archivo a medias:**

- Los bytes van a `{name}.part`, dentro de `models/`. El archivo se renombra a `{name}` solo después de comprobar su SHA-256 completo.
- Si ya hay un `.part`, la petición lleva `Range: bytes={tamaño}-`:

| Situación | Qué hace |
| --- | --- |
| Responde `206` | Sigue escribiendo al final |
| Responde `200` | Empieza de cero |
| El `.part` ya mide lo esperado | No usa la red: solo verifica |
| El `.part` mide más de lo esperado | Empieza de cero |
| El SHA-256 no coincide | Borra el `.part` y devuelve `Checksum` |
| Red caída, respuesta de error o cancelación | Conserva el `.part` |

- Nunca se escriben más bytes de los esperados, aunque el servidor mande más.
- No se guarda aparte qué descarga quedó a medias: lo dicen los archivos `.part`.

**Límites de tiempo:**

- 15 s para resolver el nombre del servidor, 15 s para conectar y 20 s sin recibir datos.
- No hay límite para la descarga completa.
- La cancelación se revisa después de cada lectura. Con la red colgada tarda como máximo 20 s, y entonces el resultado es `Cancelled`, no un error de red.

**En la app** (`apps/desktop/src-tauri/src/downloads.rs`):

- La descarga corre en el hilo `dicta-descarga` y su estado vive en Rust: `idle`, `downloading`, `applying` o `failed`. Cerrar las ventanas no la detiene.
- Solo hay una a la vez. Después de cancelar, el estado pasa a `idle` cuando el hilo termina, así que dos hilos nunca escriben el mismo `.part`.
- El evento `model:download` lleva el estado a las ventanas, hasta 10 veces por segundo. La bandeja muestra el porcentaje.
- El modelo se guarda en los ajustes al terminar, no al empezar. Mientras tanto se dicta con el actual. El cambio usa el mismo reinicio que los demás ajustes, que espera a un dictado en curso (ADR 0022).
- `settings:changed` avisa a las ventanas de que hay ajustes nuevos. No lleva datos: cada una los vuelve a leer del disco.
- Con todas las ventanas cerradas, la píldora avisa el resultado con `modelReady` o `downloadFailed`. Con una abierta, ya lo dice la barra.
- «Salir» no espera la descarga: el `.part` queda en disco.

**Modelo dañado:** cuenta como faltante.

| Comprobación | Cuándo | Si falla |
| --- | --- | --- |
| Tamaño del modelo de voz y del VAD | Al cargar el modelo | Cuenta como faltante |
| SHA-256 del VAD | Al cargar el modelo | Se borra y cuenta como faltante |
| SHA-256 del modelo de voz | Si whisper.cpp no lo pudo cargar | Se borra y cuenta como faltante |
| Tamaño y SHA-256 del modelo de voz | Al cambiar de modelo, antes de guardar | `set_model` devuelve `modelMissing` y el actual sigue funcionando |

- El VAD se comprueba siempre porque whisper.cpp no lo abre hasta el primer dictado. Mide menos de 1 MB.

**Privacidad:** la petición no lleva datos de la persona ni del equipo. Solo van las cabeceras que pone `ureq` y, al retomar, `Range`.

Se descartan:

- `reqwest`. Suma muchas más dependencias, entre ellas un runtime asíncrono, para bajar dos archivos.
- `tauri-plugin-http`. Pondría la red en la interfaz.
- Un puerto `ModelDownloader` en `dicta-core`. El núcleo no lo usaría.
- Calcular el SHA-256 mientras se descarga. Al retomar habría que leer de todos modos lo que ya está en disco.
- Reintentos automáticos. La persona decide con un botón.
- Calcular el SHA-256 del modelo de voz en cada arranque. Con el preciso, retrasaría la app cada vez.
- Fijar una revisión del repositorio de Hugging Face en las URL. El SHA-256 ya detecta cualquier cambio.

## Consecuencias

- Un archivo con su nombre final siempre pasó la verificación al descargarse. Si se daña después, o si alguien lo copia a mano, hay que comprobarlo aparte: `is_installed` mira solo el tamaño, y `verify` calcula el SHA-256.
- Si Hugging Face cambia un archivo, la descarga falla y hace falta una versión nueva de la app. El README conserva los pasos manuales.
- Una descarga cancelada puede dejar hasta 190 MB en un `.part`. Se aprovecha si la persona vuelve a elegir ese modelo.
- No se lee el proxy configurado en Windows. `ureq` sí respeta las variables de entorno `HTTPS_PROXY` y `NO_PROXY`.
- Comprobar el modelo rápido tarda cerca de 1 s en una compilación de desarrollo, y el preciso cerca de 4 s.
- Un modelo recién descargado se comprueba dos veces: al terminar la descarga y antes de guardarlo en los ajustes. Se acepta para no tener dos caminos que cambien de modelo.
- No hay forma de borrar un modelo desde la app: los dos pueden quedar en disco.
- Las pruebas usan un servidor HTTP local con `TcpListener`. La que baja el VAD de Hugging Face, y luego lo retoma desde la mitad, lleva `#[ignore]` porque necesita internet.
