# dicta-me: especificación del MVP

Versión 1.0 · 11 de diciembre de 2026

Este documento es la fuente de verdad del proyecto. Todas las decisiones están tomadas; lo que no aparece aquí se resuelve con la regla de la sección 11.

---

## 1. Visión del producto

dicta-me es una aplicación de escritorio que convierte la voz en texto y lo escribe donde está el cursor, en cualquier programa. El usuario mantiene un atajo de teclado, habla, suelta la tecla y el texto aparece en Word, el navegador, Slack o su editor.

**Problema que resuelve:** escribir a mano es más lento que hablar, y los dictados integrados (Windows, Google Docs) funcionan solo en ciertas apps, dependen de internet o fallan con el español de México.

**Principios:**

- **Funciona en cualquier app**, no solo en una ventana propia.
- **Privado y sin internet:** el audio se procesa en el equipo y nunca se guarda.
- **Cero fricción:** un atajo, sin ventanas que abrir para dictar.

**Usuario objetivo del MVP:** una persona que escribe mucho en español (correos, documentos, mensajes) en una PC con Windows.

---

## 2. Alcance

**Plataformas:** dicta-me es solo para computadoras de escritorio y laptops. Windows 10/11 de 64 bits en el MVP y macOS en la siguiente fase. Android, iPhone, iPad y cualquier otro dispositivo móvil quedan fuera del proyecto.

**Idioma:** el MVP transcribe en español y toda la interfaz está en español.

| Entra en el MVP | Queda fuera del MVP |
| --- | --- |
| Atajo global "mantener para hablar" | Transcripción en tiempo real (mientras se habla) |
| Transcripción local con Whisper en español | Comandos de voz ("borra eso", "nuevo párrafo") |
| Inserción del texto en el cursor de cualquier app | Corrección o reescritura con IA del texto dictado |
| Indicador flotante de estado | Motores de voz en la nube (Deepgram, Azure) |
| Icono en la bandeja del sistema con ajustes | macOS (siguiente fase; el stack ya lo soporta) |
| Historial, modo alternar y diccionario personal | Cuentas, sincronización y pagos |
| Instalador para Windows, sin firma (ADR 0032) | Firma de código y actualización automática |

**El MVP está terminado cuando:**

- [ ] Una frase dictada de 10 segundos aparece correcta en Bloc de notas, con el modelo preciso (ADR 0028).
- [ ] Todo funciona con el Wi-Fi apagado (después de descargar el modelo).
- [ ] En un Windows limpio, instalar la app y hacer el primer dictado toma menos de 3 minutos (ADR 0032).

---

## 3. Requerimientos funcionales

Los once requerimientos son imprescindibles para el MVP.

| ID | Requerimiento | Criterio de aceptación |
| --- | --- | --- |
| RF-01 | Atajo global para dictar | Mantener Ctrl+Alt+Espacio graba; al soltar, transcribe. Funciona con cualquier app en primer plano. |
| RF-02 | Captura de audio | Usa el micrófono predeterminado (o el elegido en ajustes) a 16 kHz mono. |
| RF-03 | Transcripción local en español | Convierte el audio a texto con puntuación y mayúsculas, sin internet. |
| RF-04 | Inserción en el cursor | Pega el texto en la app activa y después restaura lo que había en el portapapeles. |
| RF-05 | Indicador de estado | Una píldora flotante muestra: escuchando, transcribiendo, listo o error. |
| RF-06 | Icono en la bandeja | Menú con: pausar/activar, historial, ajustes y salir. |
| RF-07 | Ajustes | Cambiar atajo, micrófono, modelo (rápido por defecto, o preciso) y modo (mantener o alternar). Se guardan entre sesiones. También se puede abrir dicta-me al iniciar Windows, apagado por defecto (ADR 0031). |
| RF-08 | Descarga del modelo | En el primer arranque descarga el modelo elegido y el modelo del VAD con barra de progreso, y verifica el hash SHA-256 de cada uno. Después ya no necesita internet. |
| RF-09 | Historial | Guarda los últimos 20 textos (nunca el audio) con botón para copiar cada uno. |
| RF-10 | Modo alternar | Opción de pulsar el atajo una vez para empezar y otra para terminar, en lugar de mantenerlo. |
| RF-11 | Diccionario personal | Lista de reemplazos que se aplica al texto antes de pegarlo (por ejemplo, "punto y aparte" → salto de línea, o un nombre propio mal reconocido → el correcto). Sus términos también se pasan a Whisper como prompt inicial. |

**Modelos:**

| Opción en ajustes | Modelo de whisper.cpp | Tamaño aproximado |
| --- | --- | --- |
| Rápido (por defecto) | `ggml-base-q5_1.bin`, multilingüe | 60 MB |
| Preciso | `ggml-small-q5_1.bin`, multilingüe | 190 MB |
| Detección de voz (siempre) | `ggml-silero-v6.2.0.bin`, VAD Silero | 1 MB |

Los modelos de voz se descargan del repositorio oficial de modelos de whisper.cpp en Hugging Face, y el del VAD del repositorio `ggml-org/whisper-vad`. Se guardan en la carpeta `models/` de la carpeta de datos de la app (ADR 0013).

---

## 4. Requerimientos no funcionales

| ID | Atributo | Meta medible |
| --- | --- | --- |
| RNF-01 | Latencia | Texto insertado en 3 s o menos después de soltar la tecla, para 10 s de audio, con el modelo rápido, en una laptop de 4 núcleos sin GPU. |
| RNF-02 | Precisión | Error de palabras (WER) de 17 % o menos en español conversacional con el modelo preciso. Se mide con `dicta-cli wer` y el corpus CHM150, sin contar muletillas, repeticiones ni números en cifras (ADR 0027). |
| RNF-03 | Privacidad | El audio solo vive en memoria; nunca se guarda en disco ni sale del equipo. |
| RNF-04 | Sin conexión | Todo funciona sin internet después de descargar el modelo. La única llamada de red es esa descarga. |
| RNF-05 | Recursos | 1.5 GB de RAM o menos dictando con el modelo preciso; menos de 2 % de CPU en reposo, sobre 4 núcleos. `pnpm --dir apps/desktop e2e:resources` mide la memoria privada y la CPU de la app con sus procesos de WebView2 (ADR 0027). |
| RNF-06 | Plataforma | Windows 10 y 11 de 64 bits, con un procesador que tenga AVX2 (ADR 0029). El núcleo y la app se compilan y prueban también en macOS en cada cambio. No hay versión para móviles. |
| RNF-07 | Instalación | Un instalador de 50 MB o menos (sin el modelo) que no pide permisos de administrador. |
| RNF-08 | Fiabilidad | Si falla el pegado, el texto queda en el historial y en el portapapeles; nunca se pierde un dictado. |
| RNF-09 | Mantenibilidad | Cobertura de pruebas de 70 % o más en `dicta-core`; cambiar de motor de voz no toca la interfaz. |

---

## 5. Experiencia de usuario

dicta-me vive en la bandeja del sistema y solo aparece mientras se dicta. No hay ventana principal: la interfaz es el atajo.

**Flujo de un dictado:**

1. El usuario pone el cursor donde quiere escribir (un correo, un chat, un documento).
2. Mantiene Ctrl+Alt+Espacio. Aparece una píldora flotante abajo al centro del monitor principal, por encima de la barra de tareas, con "Escuchando" y una onda de audio. La píldora no le quita el foco a la app donde se va a pegar.
3. Habla y suelta la tecla. La píldora cambia a "Transcribiendo".
4. El texto se pega en el cursor y la píldora muestra "Listo" durante un segundo antes de ocultarse.
5. Si algo falla (sin micrófono, nada reconocido, pegado fallido), la píldora muestra el error en rojo durante 4 segundos y el texto queda en el historial. Un dictado nuevo reemplaza el error de inmediato (ADR 0019).

Si el dictado no puede arrancar (el atajo está ocupado u otro fallo), la píldora también aparece al abrir la app: muestra el motivo en rojo durante 4 segundos y el icono de la bandeja queda gris con ese motivo (ADR 0019). Si lo que falta es el modelo, se abre el primer arranque en lugar de ese aviso (ADR 0025).

En un procesador sin AVX2, la app abre pero no puede dictar. La píldora avisa `Sin dictado: este procesador no es compatible`, y no se abre el primer arranque (ADR 0029).

**Primer arranque:**

1. Pantalla de bienvenida: elige el modelo (rápido, unos 60 MB, o preciso, unos 190 MB) y empieza la descarga.
2. Prueba de micrófono con medidor de volumen.
3. Dictado de prueba guiado en un cuadro de texto dentro de la app.

- Aparece siempre que falta el modelo: porque no se ha descargado, está incompleto o está dañado.
- La descarga avanza durante los pasos 2 y 3, que se pueden saltar. Si se corta, Reintentar sigue desde donde quedó (ADR 0024).
- Se puede cerrar en cualquier momento. La descarga sigue en segundo plano, la bandeja muestra el porcentaje y la píldora avisa cuando el modelo está listo (ADR 0025).

**Superficies de la interfaz:**

| Superficie | Qué muestra | Cuándo aparece |
| --- | --- | --- |
| Píldora flotante | Estado del dictado y nivel de audio, o un aviso de la app | Mientras se dicta, o unos segundos con un aviso |
| Menú de la bandeja | Pausar, historial, ajustes, salir | Clic en el icono |
| Ventana de primer arranque | Los tres pasos y el avance de la descarga | Al quedarse sin dictado porque falta el modelo, o al abrir dicta-me por segunda vez mientras falte |
| Ventana de ajustes e historial | Pestañas: General (atajo, modo e inicio con Windows), Audio (micrófono), Modelo (rápido o preciso, y su descarga), Diccionario e Historial | Desde el menú, al abrir dicta-me por segunda vez, o si el atajo está ocupado al arrancar o al terminar la descarga |

---

## 6. Arquitectura

El patrón principal es la **arquitectura hexagonal (puertos y adaptadores)**. El núcleo que orquesta el dictado no sabe qué micrófono, qué motor de voz ni qué sistema operativo usa. Pasar de Whisper local a una API en la nube, o de Windows a macOS, es escribir un adaptador nuevo sin tocar el resto.

### 6.1 Componentes

```mermaid
flowchart TB
  subgraph UI["Interfaz: Tauri 2 + React (MVVM)"]
    Pildora["Píldora flotante"]
    Ajustes["Ajustes e historial"]
    Bienvenida["Primer arranque"]
    VM["ViewModels (hooks de React)"]
  end
  Bandeja["Menú de la bandeja (src-tauri)"]
  Comandos["Comandos de ajustes, inicio con Windows, historial, modelos y prueba de micrófono (src-tauri)"]
  subgraph Core["Núcleo: crate dicta-core en Rust, sin dependencias de plataforma"]
    Session["DictationSession + máquina de estados"]
    PAudio["AudioSource"]
    PSTT["Transcriber"]
    PIns["TextInserter"]
    PHot["HotkeyListener"]
    PRepo["SettingsRepository / HistoryRepository"]
    PObs["SessionObserver"]
  end
  subgraph Adapters["Adaptadores: dicta-adapters y src-tauri"]
    AAudio["cpal: micrófono 16 kHz"]
    ASTT["whisper-rs: whisper.cpp local"]
    AIns["Portapapeles con arboard + Ctrl+V con enigo"]
    AHot["tauri-plugin-global-shortcut"]
    ARepo["Archivos JSON en la carpeta de datos"]
    AObs["Emisor de eventos de Tauri (src-tauri)"]
    ADesc["ureq + SHA-256: descarga de modelos"]
  end
  Pildora --> VM
  Ajustes --> VM
  Bienvenida --> VM
  VM -- "comandos de Tauri" --> Comandos
  Comandos -- "leer y guardar" --> PRepo
  Comandos -- "reiniciar" --> Session
  Comandos -- "descargar" --> ADesc
  Comandos -- "probar el micrófono" --> AAudio
  Comandos -- "avance de la descarga (evento model:download)" --> VM
  Bandeja -- "pausar, activar y salir" --> Session
  Bandeja -- "abrir la ventana" --> Ajustes
  Session --> PAudio
  Session --> PSTT
  Session --> PIns
  Session --> PHot
  Session --> PRepo
  Session --> PObs
  AAudio -. implementa .-> PAudio
  ASTT -. implementa .-> PSTT
  AIns -. implementa .-> PIns
  AHot -. implementa .-> PHot
  ARepo -. implementa .-> PRepo
  AObs -. implementa .-> PObs
  AObs -- "eventos de Tauri" --> VM
  AObs -- "estado de la app" --> Bandeja
  AAudio -- "nivel de audio (eventos audio:level y microphone:level)" --> VM
```

`main.rs` (en `src-tauri`) crea cada adaptador y lo inyecta en el núcleo. Las pruebas del núcleo usan adaptadores falsos.

La bandeja vive en `src-tauri`, no en React: llama directo a la sesión para pausar, activar y salir, y el observador le avisa cada cambio de estado. Así funciona aunque la ventana web no haya cargado (ADR 0020).

Los comandos de ajustes también viven en `src-tauri`. Cada uno guarda un cambio y reinicia la sesión para aplicarlo, sin volver a cargar el modelo. Si hay un dictado en curso, espera a que termine (ADR 0022). La lista de micrófonos y el botón Copiar del historial usan los adaptadores sin pasar por la sesión, que no los necesita (ADR 0023).

El inicio con Windows también es un comando de `src-tauri`, con `tauri-plugin-autostart`. El valor vive solo en Windows: no se guarda con los demás ajustes ni reinicia la sesión (ADR 0031).

La descarga de modelos vive en `dicta-adapters`, sin un puerto del núcleo: la sesión no descarga nada. Es la única llamada de red de la app, y `deny.toml` solo deja entrar el cliente HTTP por ese crate. `src-tauri` la corre en su propio hilo, emite el avance como `model:download` y, al terminar, cambia de modelo con el mismo reinicio que los demás ajustes (ADR 0024).

El nivel de audio de la onda no pasa por el núcleo: el adaptador de micrófono lo entrega a un callback, y `src-tauri` lo emite como el evento `audio:level`. Es un número de 0 a 1; el audio nunca sale del adaptador (ADR 0018). La prueba de micrófono del primer arranque mide el nivel igual, pero descarta el audio y usa otro evento, `microphone:level`, para no mover la píldora (ADR 0025).

Si el dictado no puede arrancar, `src-tauri` emite el evento `app:notice` y la píldora muestra el motivo. Si falta el modelo no hay aviso: se abre la ventana de primer arranque (ADR 0025). Como el evento puede salir antes de que la ventana cargue, la píldora también pide el comando `startup_notice` al cargar (ADR 0019). Si el motivo es que otra app usa el atajo, además se abre la ventana de ajustes para elegir otro (ADR 0023).

`dicta-cli` es una segunda raíz de composición, solo para medir: arma la misma `DictationSession` con los adaptadores reales de voz a texto, micrófono y pegado, y un atajo simulado (ADR 0016). Su comando `wer` mide la precisión, y usa solo el adaptador de voz a texto: sin sesión, atajo ni pegado (ADR 0027).

La copia de prueba es la misma app compilada con la feature `e2e`. Un adaptador que lee un WAV fijo ocupa el lugar del micrófono, y todo lo demás es real. Tiene otro identificador, así que usa su propia carpeta de datos y puede abrirse junto a la app normal (ADR 0026).

### 6.2 Máquina de estados de la sesión

```mermaid
stateDiagram-v2
  [*] --> Reposo
  Reposo --> Grabando: atajo presionado (RF-01)
  Reposo --> Error: sin micrófono
  Grabando --> Transcribiendo: atajo soltado o 5 minutos de grabación
  Grabando --> Error: falla el micrófono
  Transcribiendo --> Insertando: texto listo y guardado en historial
  Transcribiendo --> Error: sin voz o falla del modelo
  Insertando --> Reposo: texto pegado
  Insertando --> Error: falla el pegado
  Error --> Reposo: aviso en la píldora; el texto queda en historial
  Reposo --> Pausado: pausar desde la bandeja (RF-06)
  Pausado --> Reposo: activar desde la bandeja
```

La sesión solo acepta el atajo en el estado Reposo, así que nunca graba mientras transcribe. En modo alternar (RF-10), la primera pulsación pasa de Reposo a Grabando y la segunda de Grabando a Transcribiendo.

### 6.3 Patrones de diseño

| Patrón | Dónde se usa | Por qué |
| --- | --- | --- |
| Hexagonal (puertos y adaptadores) | Toda la app | Aísla el núcleo de librerías y del sistema operativo. |
| Máquina de estados (State) | `DictationSession` | Evita estados imposibles, como grabar mientras se transcribe. |
| Strategy | Motor de voz e inserción de texto | Cambiar entre modelo rápido o preciso, o entre pegar y teclear, desde ajustes. |
| MVVM | Interfaz con React | Los componentes solo pintan; la lógica de pantalla vive en hooks que hacen de ViewModels y se prueban sin abrir ventanas. |
| Observer (puerto `SessionObserver`) | Núcleo → interfaz | El núcleo avisa cada cambio de estado y cada entrada nueva del historial por el puerto `SessionObserver`. Su adaptador emite eventos de Tauri, y la píldora y el historial reaccionan sin que el núcleo los conozca. |
| Productor-consumidor | Audio y transcripción | Un hilo graba y envía el audio por un canal; otro transcribe. La interfaz nunca se congela. |
| Inyección de dependencias | `main.rs` (raíz de composición) | Un solo lugar arma las piezas; las pruebas usan adaptadores falsos. |

### 6.4 Puertos del núcleo

Traits de Rust en `dicta-core`. Las firmas son la referencia; los tipos internos pueden afinarse sin cambiar su propósito.

Todos los puertos exigen `Send`, porque los hilos de `DictationSession` son dueños de los adaptadores. Un adaptador que envuelve un recurso que no es `Send`, como `cpal::Stream`, lo abre en su propio hilo y se comunica con él por canales (ADR 0010).

```rust
pub trait AudioSource: Send {
    fn start(&mut self) -> Result<(), CoreError>;
    fn stop(&mut self) -> Result<AudioBuffer, CoreError>; // PCM f32, 16 kHz, mono
}

pub trait Transcriber: Send {
    fn transcribe(
        &self,
        audio: &AudioBuffer,
        language: Language,          // Español en el MVP
        initial_prompt: Option<&str> // términos del diccionario personal (RF-11)
    ) -> Result<Transcript, CoreError>;
}

pub trait TextInserter: Send {
    fn insert(&self, text: &str) -> Result<(), CoreError>;
}

// Contrato: un solo Pressed por pulsación física y un solo Released al soltar.
// El adaptador filtra la autorrepetición del teclado.
pub trait HotkeyListener: Send {
    fn register(
        &mut self,
        hotkey: Hotkey,
        on_event: Box<dyn Fn(HotkeyEvent) + Send + Sync>, // Pressed | Released
    ) -> Result<(), CoreError>;
}

pub trait SettingsRepository: Send {
    // Contrato: si todavía no hay ajustes guardados, devuelve Settings::default().
    fn load(&self) -> Result<Settings, CoreError>;
    fn save(&self, settings: &Settings) -> Result<(), CoreError>;
}

pub trait HistoryRepository: Send {
    fn append(&self, entry: HistoryEntry) -> Result<(), CoreError>; // guarda máximo 20
    fn recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, CoreError>;
}

// Salida hacia la interfaz (patrón Observer). Solo el hilo de control de la sesión
// lo llama, así que los eventos llegan en orden.
pub enum SessionEvent {
    StateChanged(SessionState),
    HistoryAdded(HistoryEntry),
}

pub trait SessionObserver: Send {
    fn notify(&self, event: SessionEvent);
}
```

### 6.5 Estructura del repositorio

```
dicta-me/
  CLAUDE.md              # instrucciones para Claude Code: reglas, comandos y orden de trabajo
  Cargo.toml             # workspace de Rust
  deny.toml              # reglas de cargo-deny (dicta-core sin crates de plataforma)
  about.toml, about.hbs  # licencias de los crates que lleva el instalador (cargo-about)
  .cargo/config.toml     # compilación portable de whisper.cpp y de la app
  crates/
    dicta-core/          # dominio, puertos (traits), DictationSession; sin crates de plataforma
    dicta-adapters/      # cpal, whisper-rs, arboard, enigo, archivos JSON, descarga de modelos
    dicta-cli/           # CLI de medición: bench y dictate (latencia, RNF-01) y wer (precisión, RNF-02)
  apps/
    desktop/             # una sola app de Tauri para Windows y macOS
      src-tauri/         # main.rs: raíz de composición, comandos y eventos de Tauri; bandeja del sistema
      src/               # React + TypeScript: píldora, ajustes, historial, primer arranque
      e2e/               # pruebas de extremo a extremo y medición de recursos (RNF-05)
      scripts/           # licencias de terceros y comprobación del instalador (RNF-07)
  docs/
    especificacion.md    # este documento
    pruebas-manuales.md  # lista manual y sus resultados
    adr/                 # decisiones de arquitectura
  .github/
    workflows/           # CI en Windows y macOS, latencia, e instalador con el borrador de cada versión
    release-template.md  # texto de cada versión en GitHub Releases
```

---

## 7. Stack tecnológico

El núcleo va en Rust y la interfaz en Tauri 2 con React. Todo compila hoy para Windows y después para macOS, sin reescribir el núcleo. Todas las piezas son de código abierto. Se eligió Rust en lugar de Python porque whisper.cpp aprovecha la GPU de las Mac (Metal y Core ML) y Tauri produce instaladores más pequeños, que arrancan más rápido y usan menos memoria. En Windows, la velocidad de transcripción es equivalente en ambos.

| Capa | Tecnología | Por qué |
| --- | --- | --- |
| Núcleo | Rust estable (crate `dicta-core`) | Compila igual para Windows y macOS. Su compilador estricto detecta muchos errores antes de ejecutar. |
| Interfaz | [Tauri 2](https://v2.tauri.app/) + React + TypeScript (Vite) | Un mismo proyecto genera la app para Windows y macOS, con instaladores pequeños. |
| Gestor de paquetes JS | pnpm | Instalaciones rápidas y reproducibles. |
| Voz a texto | [whisper-rs](https://docs.rs/crate/whisper-rs/latest) sobre [whisper.cpp](https://github.com/ggml-org/whisper.cpp) | whisper.cpp corre en Windows y macOS, con aceleración Metal y Core ML en Mac con Apple Silicon. |
| Detección de voz | VAD Silero de whisper.cpp, con el modelo `ggml-silero-v6.2.0.bin` | Recorta silencios y evita texto inventado en las pausas (ADR 0013). |
| Audio | [cpal](https://docs.rs/crate/cpal/latest) | Un solo crate para WASAPI en Windows y Core Audio en macOS. |
| Atajo global | [tauri-plugin-global-shortcut](https://v2.tauri.app/plugin/global-shortcut/) | Plugin oficial de Tauri; distingue presionar y soltar, y funciona en Windows y macOS. |
| Inserción de texto | Portapapeles con arboard + enigo (Ctrl+V o Cmd+V simulado) | Pegar es más rápido y fiable con acentos que teclear letra por letra. arboard es la librería que usa el plugin de portapapeles de Tauri, y deja pegar sin Tauri (ADR 0014). Teclear con enigo queda como método alterno. |
| Inicio con Windows | [tauri-plugin-autostart](https://v2.tauri.app/plugin/autostart/) | Plugin oficial de Tauri. Registra la app sin permisos de administrador, y el desinstalador borra esa entrada (ADR 0031). |
| Ajustes e historial | serde + archivos JSON en la carpeta de datos de la app | No necesita base de datos. |
| Descarga de modelos | [ureq](https://docs.rs/crate/ureq/latest) con el TLS del sistema + sha2 | Cliente HTTP bloqueante y pequeño, como los demás hilos de la app. Retoma descargas cortadas, y el SHA-256 comprueba cada archivo (ADR 0024). |
| Pruebas | cargo test, Vitest, WebdriverIO + tauri-driver | Cubren el núcleo, la interfaz y el flujo de extremo a extremo. Las dos primeras corren en la CI. Las de extremo a extremo corren solo en una PC con Windows, porque necesitan el foco y el teclado de un escritorio real (ADR 0026). |
| Medición de la precisión | Corpus [CHM150](https://huggingface.co/datasets/carlosdanielhernandezmena/chm150_asr) de la UNAM | 1.64 horas de habla espontánea de México, con licencia CC BY-SA 4.0. Se baja a mano y no entra al repositorio (ADR 0027). |
| Calidad | clippy, rustfmt, cargo-deny, ESLint, Prettier, TypeScript estricto | Reglas que se ejecutan antes de cada pull request. |
| Empaquetado | Bundler de Tauri (NSIS en Windows, .dmg en macOS). En Windows va sin firma (ADR 0032); en macOS se firma y se notariza con Apple | Instaladores sin dependencias extra. |
| Licencias de terceros | [cargo-about](https://github.com/EmbarkStudios/cargo-about) y un script propio | Generan en cada versión el archivo de licencias que se instala con la app (ADR 0032). |
| Integración continua | GitHub Actions con jobs en Windows y macOS | Comprueba en cada cambio que la app compila y pasa las pruebas en ambos sistemas. |

Al crear el repositorio se usan las versiones estables más recientes de cada herramienta y se fijan en `Cargo.lock` y `pnpm-lock.yaml`.

El código de dicta-me se publica con licencia MIT.

### 7.1 Compatibilidad con macOS (siguiente fase)

Ninguna pieza del stack bloquea macOS. Solo cambian la tecla de pegado, el instalador y los permisos.

| Pieza | Windows (MVP) | macOS (siguiente fase) |
| --- | --- | --- |
| Núcleo `dicta-core` | El mismo crate | El mismo crate |
| Voz a texto | whisper.cpp en CPU | whisper.cpp con Metal o Core ML en Apple Silicon |
| Audio | cpal con WASAPI | cpal con Core Audio |
| Interfaz | Píldora y bandeja del sistema con Tauri | Píldora y barra de menús con Tauri |
| Atajo global | Plugin global-shortcut | El mismo plugin |
| Inserción de texto | Portapapeles + Ctrl+V | Portapapeles + Cmd+V |
| Instalador | NSIS sin firma | .dmg firmado y notarizado por Apple |

**Requisito de macOS:** el usuario debe conceder permiso de micrófono y de Accesibilidad para que dicta-me pueda simular Cmd+V en otras apps. El primer arranque en macOS guía para dar esos permisos y avisa si faltan.

---

## 8. Desarrollo con Claude Code

Claude Code construye dicta-me por módulos, en el orden de la sección 9. Cada requerimiento tiene un ID (RF-04, RNF-03) que se cita en ramas, commits, pull requests y nombres de pruebas. Las términos utilizados para programar deben ser en idioma inglés (nombre de archivos, funciones, variables, etc). 

**Reglas:**

- `dicta-core` no depende de crates de plataforma (tauri, cpal, enigo, arboard, whisper-rs). cargo-deny lo comprueba en la CI.
- Cada pull request cita los IDs que cubre, incluye pruebas y pasa clippy, cargo test, cargo-deny, ESLint y Vitest.
- Las decisiones de arquitectura nuevas se registran como ADR en `docs/adr/`.
- Cada diagrama Mermaid de este documento se actualiza si la arquitectura cambia.
- Claude Code trabaja en ramas y abre pull requests; una persona revisa y aprueba cada merge a `master`.

---

## 9. Plan de trabajo por módulos

El desarrollo avanza por seis módulos en orden. Un módulo empieza cuando el anterior cumple su criterio de terminado. La puerta de latencia, al terminar M3, confirma que el dictado local es lo bastante rápido antes de construir la interfaz.

```mermaid
flowchart TB
  M1["M1 · Repositorio y CI"]
  M2["M2 · Núcleo"]
  M3["M3 · Adaptadores de Windows"]
  G1{"Puerta de latencia: ≤ 3 s en laptop sin GPU (RNF-01)"}
  M4["M4 · Interfaz"]
  M5["M5 · Pruebas de extremo a extremo"]
  M6["M6 · Despliegue"]
  G2{"MVP listo: criterios de aceptación cumplidos"}
  M1 --> M2 --> M3 --> G1 --> M4 --> M5 --> M6 --> G2
```

| Módulo | Contenido | Requerimientos | Termina cuando |
| --- | --- | --- | --- |
| M1 · Repositorio y CI | Monorepo, workspace de Cargo, proyecto Tauri, `deny.toml`, plantillas de pull request y CI en Windows y macOS | RNF-06 | La CI pasa en Windows y macOS |
| M2 · Núcleo | `dicta-core`: modelos, puertos, `DictationSession` con su máquina de estados, lógica del diccionario personal y adaptadores falsos para pruebas | RF-01 (lógica), RF-10 (lógica), RF-11 (lógica), RNF-09 | Cobertura de 70 % o más en el núcleo, medida con cargo-llvm-cov en la CI |
| M3 · Adaptadores de Windows | cpal, whisper-rs, portapapeles con restauración, enigo, atajo global y archivos JSON; CLI `dicta-cli` que graba, transcribe, pega y mide la latencia | RF-01 a RF-04, RNF-01, RNF-03, RNF-04, RNF-08 | La CLI cumple la puerta de latencia en el workflow `latency (windows-latest)`: mediana de 5 corridas de 3 s o menos |
| M4 · Interfaz | Píldora flotante, menú en la bandeja, ajustes, historial, pestaña del diccionario personal, modo alternar, descarga del modelo y primer arranque | RF-05 a RF-11 | RF-05 a RF-11 se pueden probar a mano en Windows |
| M5 · Pruebas de extremo a extremo | WebdriverIO con tauri-driver, medición de la precisión y de los recursos, y lista manual en Bloc de notas y sin internet | RNF-02, RNF-05 | Pasan los dos primeros criterios de "El MVP está terminado cuando", RNF-02 y RNF-05. El de instalar en menos de 3 minutos queda en M6 (ADR 0028) |
| M6 · Despliegue | Compilación portable, VAD en cada dictado, inicio con Windows, icono propio, instalador NSIS sin firma y publicación en GitHub Releases | RF-03, RF-07, RNF-01, RNF-02, RNF-06, RNF-07 | La versión 0.1.0 está publicada, y en un Windows limpio instalar y hacer el primer dictado toma menos de 3 minutos |

M4 se desarrolla en tres specs de `specs/`:

| Spec | Contenido | Requerimientos |
| --- | --- | --- |
| SPEC 04 | Píldora flotante, menú de la bandeja e instancia única | RF-05, RF-06 |
| SPEC 05 | Ventana de ajustes, historial, diccionario y modo alternar | RF-07 (sin el modelo), RF-09, RF-10, RF-11 |
| SPEC 06 | Descarga de modelos, pestaña Modelo y primer arranque, con prueba de micrófono y dictado de prueba | RF-07 (modelo), RF-08 |

Si al terminar M3 la latencia supera 3 s, se optimiza la configuración de whisper.cpp (hilos, VAD, cuantización) hasta cumplir RNF-01 antes de empezar M4.

---

## 10. Riesgos y mitigaciones

| Riesgo | Mitigación |
| --- | --- |
| La transcripción tarda más de 3 s en laptops modestas | Modelo rápido cuantizado por defecto, VAD para recortar silencios y medición al terminar M3. |
| Whisper inventa texto en silencios o ruido | VAD activado y descartar resultados de baja confianza. |
| El pegado falla en apps que bloquean Ctrl+V o en ventanas de administrador | Método alterno de tecleo simulado con enigo; el texto siempre queda en el historial. |
| SmartScreen o el antivirus marcan el instalador como sospechoso, porque no está firmado | El README y cada versión explican cómo abrirlo, y cada versión publica su SHA-256. Con el Control inteligente de aplicaciones de Windows 11 no se puede instalar (ADR 0032). |
| La computadora no tiene un procesador con AVX2 | La app lo comprueba al abrir y lo explica, en lugar de cerrarse (ADR 0029). |
| El atajo choca con otra app | Atajo configurable y aviso si no se pudo registrar. |
| Nombres propios y tecnicismos mal reconocidos | Diccionario personal (RF-11) y prompt inicial de Whisper con sus términos. |
| macOS pide permisos de micrófono y Accesibilidad que el usuario puede negar | El primer arranque guía para concederlos y detecta si faltan (sección 7.1). |
| Se mezcla código de plataforma en el núcleo | cargo-deny en la CI falla si `dicta-core` depende de crates de plataforma. |

---

## 11. Regla para lo que no está especificado

Si una decisión no está en este documento, se toma la opción más simple que respete los principios (sección 1), el alcance (sección 2) y la arquitectura (sección 6). La decisión se registra como ADR en `docs/adr/`, con un archivo numerado (`0001-titulo-corto.md`) y tres secciones: Contexto, Decisión y Consecuencias.
