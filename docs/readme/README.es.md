<!-- Écrit par scripts/languages.py : on change README.md ou sa traduction, pas ce fichier. -->

<p align="center">
  <img src="../../assets/icon.svg" width="130" alt="Logotipo de DBB: una barra de búsqueda y su panel">
</p>

<h1 align="center">DBB</h1>

<p align="center">
  <strong>Tus comandos, tus soluciones y tus apuntes, a un atajo de teclado.</strong><br>
  Una aplicación de escritorio en diez idiomas, para macOS, Windows y Linux.
</p>

<p align="center">
  <a href="README.de.md"><img src="../../site/images/flag-de.svg" width="20" align="absmiddle" alt=""> Deutsch</a>
  &nbsp;·&nbsp;
  <a href="../../README.md"><img src="../../site/images/flag-en.svg" width="20" align="absmiddle" alt=""> English</a>
  &nbsp;·&nbsp;
  <img src="../../site/images/flag-es.svg" width="20" align="absmiddle" alt=""> <strong>Español</strong>
  &nbsp;·&nbsp;
  <a href="../../README.fr.md"><img src="../../site/images/flag-fr.svg" width="20" align="absmiddle" alt=""> Français</a>
  &nbsp;·&nbsp;
  <a href="README.it.md"><img src="../../site/images/flag-it.svg" width="20" align="absmiddle" alt=""> Italiano</a>
  &nbsp;·&nbsp;
  <a href="README.nl.md"><img src="../../site/images/flag-nl.svg" width="20" align="absmiddle" alt=""> Nederlands</a>
  &nbsp;·&nbsp;
  <a href="README.pl.md"><img src="../../site/images/flag-pl.svg" width="20" align="absmiddle" alt=""> Polski</a>
  &nbsp;·&nbsp;
  <a href="README.pt.md"><img src="../../site/images/flag-pt.svg" width="20" align="absmiddle" alt=""> Português</a>
  &nbsp;·&nbsp;
  <a href="README.ru.md"><img src="../../site/images/flag-ru.svg" width="20" align="absmiddle" alt=""> Русский</a>
  &nbsp;·&nbsp;
  <a href="README.uk.md"><img src="../../site/images/flag-uk.svg" width="20" align="absmiddle" alt=""> Українська</a>
</p>

<p align="center">
  <a href="https://github.com/ThomasDlv0/dbb-rs/releases/latest"><strong>Descargar</strong></a> ·
  <a href="https://thomasdlv0.github.io/dbb-rs/es/">Sitio web</a> ·
  <a href="#dbb-en-imágenes">Demos</a> ·
  <a href="#qué-sabe-hacer-dbb">Funciones</a> ·
  <a href="#atajos-de-teclado">Atajos</a> ·
  <a href="#tus-datos">Tus datos</a> ·
  <a href="#para-desarrolladores">Desarrollar</a>
</p>

DBB guarda lo que siempre acabas buscando otra vez: un comando, un problema y su solución, unos apuntes de clase. Cada uno es una **nota**.

Pulsa <kbd>⌥ Espacio</kbd> (<kbd>Alt+Espacio</kbd> en Windows y Linux): se abre una barra de búsqueda encima de la aplicación en la que estás. Escribe unas letras, aparece la nota, e <kbd>Intro</kbd> copia el comando.

- **Tus notas se quedan contigo.** Están en tu ordenador, y DBB funciona sin internet y sin cuenta.
- **Una IA puede escribirlas contigo**, en línea o directamente en tu ordenador. Puedes escribirle o hablarle. Es opcional.
- **Claude, ChatGPT y otras IA pueden buscar en ellas**, si se lo permites.
- **Tus ordenadores pueden compartir las mismas notas**, con un servidor propio. También es opcional.

## DBB en imágenes

### Encontrar un comando con unas letras

![La barra de búsqueda de DBB: al escribir “cert” aparece la nota “Renew a Let's Encrypt certificate” con su vista previa, y después Intro copia el comando](../demos/en/search.gif)

“cert” encuentra “certificate” y “certbot”. La vista previa muestra la nota, e <kbd>Intro</kbd> copia su primer bloque de código, listo para pegar en el terminal.

### Escribir una nota

![El editor de DBB: una nota nueva del tipo Comando, con su título, un bloque de código, la vista previa en Markdown y el guardado](../demos/en/editor.gif)

<kbd>⌘ N</kbd> abre una nota nueva. Elige su tipo y se coloca una plantilla. Escribes en Markdown, <kbd>⌘ P</kbd> muestra la vista previa y <kbd>⌘ S</kbd> guarda.

### Dejar que la IA complete una nota

![El asistente de IA de DBB: al darle la causa de un error de SSH, añade un apartado a la nota; lo añadido queda resaltado y después se conserva](../demos/en/assistant.gif)

<kbd>⌘ J</kbd> abre la conversación con la IA. Dale un error, unos apuntes sin ordenar o una instrucción: modifica la nota, y lo que ha escrito queda resaltado hasta que lo conservas o lo deshaces.

### Hablar en vez de teclear

![El dictado de DBB: un clic en el micrófono, la frase se escribe mientras hablas y luego va a la IA, que añade una comprobación a la nota](../demos/en/dictation.gif)

Haz clic en el micrófono, habla y envía. El texto se escribe en tu ordenador, y tu voz no sale de él.

### Ajustar DBB a tu manera

![Los ajustes de DBB: el tipo “Course note” pasa a ser “Study sheet”, y la búsqueda muestra el nuevo nombre](../demos/en/settings.gif)

Cambia el nombre de los tipos de notas: aquí, “Course note” pasa a ser “Study sheet”, y la búsqueda lo sigue. En macOS 26 y posteriores también se puede ajustar el cristal de las ventanas, esmerilado o transparente.

<sub>Las demos usan la interfaz real de la aplicación, en inglés y con notas de ejemplo. La escritura está acelerada, y las respuestas de la IA son ejemplos. El dictado va a su velocidad real, con una voz sintética.</sub>

## Instalar DBB

Descarga el archivo para tu sistema desde la [última versión](https://github.com/ThomasDlv0/dbb-rs/releases/latest):

| Sistema | Archivo |
| --- | --- |
| **Mac**, con chip de Apple o Intel (macOS 11 o posterior) | `DBB_…_universal.dmg`: ábrelo y arrastra DBB a Aplicaciones |
| **Windows** | `DBB_…_x64-setup.exe`: ejecútalo |
| **Linux** | `DBB_…_amd64.AppImage`: hazlo ejecutable y ábrelo |

Para Debian y Ubuntu también hay un `.deb`. El AppImage es la mejor opción: con él, las actualizaciones automáticas son más sencillas.

### La primera vez que lo abres

Tu sistema desconfiará, porque DBB no está firmado por un editor reconocido: para eso hace falta una cuenta de Apple de pago y un certificado para Windows. Solo lo haces una vez:

- **Mac**: cierra el mensaje, abre Ajustes del Sistema → Privacidad y seguridad y haz clic en “Abrir igualmente”, abajo del todo. O bien, en el Terminal: `xattr -dr com.apple.quarantine /Applications/DBB.app`.
- **Windows**: haz clic en “Más información” y después en “Ejecutar de todas formas”.

[La guía de instalación](https://thomasdlv0.github.io/dbb-rs/es/install.html) explica cada paso, sistema por sistema.

### Actualizaciones

DBB busca una nueva versión al iniciarse y después cada 6 horas. Cuando hay una, aparece un **punto naranja** en su icono, en la barra de menús en Mac y en el área de notificación en los demás sistemas. Haz clic en el icono y después en “Instalar la actualización…”: DBB la descarga, la instala y se reinicia.

Cada versión está firmada: la aplicación rechaza un archivo que no haya publicado el proyecto.

## Tus primeros pasos

1. Abre la barra de búsqueda con <kbd>⌥ Espacio</kbd> o <kbd>Alt+Espacio</kbd>.
2. Escribe lo que quieras anotar, por ejemplo “vaciar la caché DNS”. Aún no hay nada parecido, así que <kbd>Intro</kbd> crea una nota con ese título.
3. Elige el tipo “Comando” y escribe el tuyo en el bloque de código que ya está ahí.
4. Guarda con <kbd>⌘ S</kbd> o <kbd>Ctrl+S</kbd>. La barra de búsqueda vuelve.
5. La próxima vez, escribe “dns” y pulsa <kbd>Intro</kbd>: tu comando está copiado.

## Qué sabe hacer DBB

### Encontrar

- **Búsqueda instantánea** en los títulos, los contenidos y las etiquetas, sin importar las tildes ni las mayúsculas. `#docker` solo muestra las notas que tienen esa etiqueta.
- **Una búsqueda que perdona.** Basta una errata, una pregunta entera o media palabra: “ngnix” encuentra Nginx, y “cómo vaciar el dns” encuentra “Vaciar la caché DNS”. Todo ocurre en tu ordenador, sin IA y gratis.
- **Primero, tus últimas notas.** Antes de que escribas nada, la barra propone las que has mirado últimamente.
- **Una barra que se abre tal como la dejaste**: la misma búsqueda, la misma nota seleccionada.
- **Favoritos.** La estrella de una nota la añade a tus favoritos, y la estrella de la barra solo muestra tus favoritos.
- **Varios comandos en una nota.** <kbd>Intro</kbd> copia el primero, <kbd>⌘ 2</kbd> o <kbd>Ctrl+2</kbd> el segundo, y así hasta el 9.
- **Un botón “Terminal”** en cada comando. Escribe el comando en tu terminal sin ejecutarlo: lo revisas y pulsas <kbd>Intro</kbd>. En Mac es Terminal, o iTerm si está abierto; en Windows, PowerShell; en Linux, se abre el terminal y el comando queda listo para pegar.
- **Colores útiles**: el comando, sus opciones y sus rutas se distinguen, y los errores de un mensaje destacan.

### Escribir

- **Tres tipos de notas**, cada uno con su plantilla: problema → solución, apuntes de clase y comando. En Ajustes → Notas cambias su nombre, su color y su plantilla, y los arrastras para cambiar su orden. Una nota nueva empieza con el primero.
- **Markdown con vista previa**: títulos, listas, negrita, bloques de código.
- **Archivos adjuntos**, que DBB llama fuentes: PDF, imágenes, Word, PowerPoint o cualquier otra cosa. Suéltalos sobre la nota, pega una captura de pantalla o haz clic en “Adjuntar”. Un clic muestra su vista previa: imágenes, PDF, archivos de texto, documentos de Word y PowerPoint. Un programa nunca se ejecuta, solo se muestra en su carpeta.
- **Un borrador automático.** Si tu ordenador se apaga mientras escribes, tu nota vuelve tal como la dejaste.
- **Una papelera.** Una nota eliminada se queda allí 30 días, con sus archivos adjuntos, en Ajustes → Notas.
- **Exportar e importar**, en Ajustes → Notas. La exportación reúne todas tus notas en un archivo ZIP, con un archivo Markdown por nota y sus archivos adjuntos. La importación lo vuelve a leer, en este ordenador o en otro, sin crear duplicados.

### Recibir ayuda de una IA

En el editor, <kbd>⌘ J</kbd> o <kbd>Ctrl+J</kbd> abre una conversación junto a tu nota. Puedes:

- pegar apuntes sin ordenar, un mensaje de error o la salida de un comando, y dejar que la IA haga una nota con ello;
- pedir un cambio, como “añade la causa” o “más corta”;
- hacer una pregunta, sin tocar la nota;
- adjuntar imágenes, PDF o archivos de texto, según lo que el modelo pueda leer.

Lo que escribe la IA queda resaltado: lo conservas o lo deshaces con un clic. Y si pides una nota que ya tienes, te lo dice y te propone abrirla.

Elige tu IA en Ajustes → Asistente de IA:

| IA | Lo que necesitas |
| --- | --- |
| Claude | una [clave de API de Anthropic](https://platform.claude.com/settings/keys) |
| ChatGPT | una [clave de API de OpenAI](https://platform.openai.com/api-keys) |
| Gemini | una [clave de API de Google](https://aistudio.google.com/api-keys) |
| Mistral | una [clave de API de Mistral](https://console.mistral.ai/api-keys) |
| DeepSeek | una [clave de API de DeepSeek](https://platform.deepseek.com/api_keys) |
| Kimi | una [clave de API de Kimi](https://platform.kimi.ai/console/api-keys) |
| **Un modelo en tu ordenador** | [Ollama](https://ollama.com) y un modelo, por ejemplo con `ollama pull gemma4`. Es gratis, y nada pasa por internet |

Una clave de API se paga según el uso, aparte de las suscripciones de Claude o ChatGPT. DBB muestra el precio estimado de un mensaje y después el precio real debajo de cada respuesta.

### Dictar tus mensajes

En la conversación con la IA, un micrófono escribe lo que dices mientras hablas. Todo ocurre en tu ordenador: tu voz no sale de él, y es gratis.

Actívalo en Ajustes → Asistente de IA → Dictado. DBB descarga un modelo de 485 MB, una sola vez. Eliges el idioma que hablas, entre los diez, y nada sale hasta que envías el mensaje.

Si tu ordenador no puede seguirte, todo el texto llega cuando dejas de hablar. Hace falta un Mac con chip de Apple, o un procesador Intel o AMD con AVX2, presente en la mayoría desde 2013. El modelo es [Nemotron](https://huggingface.co/nvidia/nemotron-labs-unified-asr-0.6b), de NVIDIA, y el motor, [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp).

### Abrir tus notas a otras IA

Claude, ChatGPT y otras apps de IA pueden buscar, leer y escribir tus notas. Les pides “¿qué había apuntado sobre el certificado del servidor?” o “haz una nota con lo que acabamos de arreglar”, con tu suscripción de siempre y sin clave de API.

En Ajustes → Asistente de IA, en “Tus notas en otras IA”, haz clic en tu app:

| App | Lo que te queda por hacer |
| --- | --- |
| Claude, la app de escritorio | confirmar la instalación en Claude |
| ChatGPT, la app de escritorio | cerrarla y volver a abrirla. También se añade para Codex |
| LM Studio y VS Code | confirmar en la app |
| Otra, como Cursor o Jan | pegar en sus ajustes de MCP lo que DBB acaba de copiar |

Con Claude Code, en Mac: `claude mcp add --scope user dbb -- /Applications/DBB.app/Contents/MacOS/dbb --mcp`.

La app habla directamente con DBB en tu ordenador, aunque DBB no esté abierto. Después, una IA en línea envía a su proveedor las notas que ha leído, como el resto de la conversación. Un modelo de LM Studio no envía nada. Ninguna puede eliminar una nota, y cuando una de ellas modifica una nota, la versión anterior se queda 30 días en la papelera.

Las versiones web y móviles de estas IA no ven tus notas: no tienen acceso a tu ordenador.

### Adaptarlo a tu gusto

- **El atajo** se cambia en Ajustes → General, o desde el icono de DBB. Puedes grabar la combinación que quieras.
- **El aspecto** se ajusta en Ajustes → Apariencia:

  | Sistema | Lo que puedes ajustar |
  | --- | --- |
  | macOS 26 y posteriores | el verdadero Liquid Glass, esmerilado o transparente, y su tinte |
  | macOS más antiguos | un cristal esmerilado, activado o no |
  | Windows | la transparencia de las ventanas, del 0 al 100 %, y el desenfoque |
  | Linux | la transparencia de las ventanas, del 0 al 100 % |

- **El tema**, claro u oscuro, sigue a tu sistema.
- **El idioma** también, y hay diez: alemán, español, francés, inglés, italiano, neerlandés, polaco, portugués, ruso y ucraniano. Puedes elegir otro en Ajustes → General. Tus notas nunca se traducen, y la IA responde en el idioma en que le escribes. Las traducciones están escritas con una IA: si una frase suena mal, [avísanos](https://github.com/ThomasDlv0/dbb-rs/issues).
- **El icono de DBB**, en la barra de menús o en el área de notificación, abre la búsqueda, una nota nueva o los ajustes, y permite abrir DBB al iniciar sesión.

## Atajos de teclado

<kbd>⌘</kbd> en Mac, <kbd>Ctrl</kbd> en Windows y Linux. Toda la aplicación se maneja con el teclado.

**En la barra de búsqueda**

| Teclas | Acción |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | elegir una nota |
| <kbd>Intro</kbd> | copiar el comando, o abrir la nota si no tiene ninguno |
| <kbd>⌘/Ctrl</kbd> + <kbd>2</kbd> a <kbd>9</kbd> | copiar otro comando de la nota: el segundo, el tercero… |
| <kbd>⌘/Ctrl</kbd> + <kbd>Intro</kbd> | editar la nota |
| <kbd>⌘/Ctrl</kbd> + <kbd>N</kbd> | nueva nota, con lo que has escrito como título si nada coincide |
| <kbd>⌘/Ctrl</kbd> + <kbd>D</kbd> | añadir la nota a tus favoritos, o quitarla |
| <kbd>⌘/Ctrl</kbd> + <kbd>F</kbd> | mostrar tus favoritos, o todas las notas |
| <kbd>⌘/Ctrl</kbd> + <kbd>,</kbd> | abrir los ajustes |
| <kbd>Esc</kbd> | borrar la búsqueda, luego salir de los favoritos, luego cerrar |

**En el editor**

| Teclas | Acción |
| --- | --- |
| <kbd>⌘/Ctrl</kbd> + <kbd>S</kbd> | guardar |
| <kbd>⌘/Ctrl</kbd> + <kbd>Intro</kbd> | guardar y cerrar |
| <kbd>⌘/Ctrl</kbd> + <kbd>P</kbd> | pasar de la escritura a la vista previa |
| <kbd>⌘/Ctrl</kbd> + <kbd>J</kbd> | abrir o cerrar la conversación con la IA |
| <kbd>⌘/Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> | dictar un mensaje a la IA, o terminar el dictado |
| <kbd>Intro</kbd>, en la conversación | enviar el mensaje (<kbd>Mayús</kbd> + <kbd>Intro</kbd> para una nueva línea) |
| <kbd>Esc</kbd> | terminar el dictado o detener la IA, luego cerrar la conversación, luego la nota |

## Sincronizar tus ordenadores

Si tienes varios ordenadores, un pequeño servidor propio puede darles las mismas notas.

1. **Instala el servidor** siguiendo [su guía](https://thomasdlv0.github.io/dbb-rs/server.html) (en inglés): Docker, PostgreSQL, HTTPS y copias de seguridad. Nadie puede registrarse por su cuenta: las cuentas las creas tú.
2. **Conecta cada ordenador** en Ajustes → Sincronización, con la dirección del servidor, tu usuario y tu contraseña.

El resto es automático:

- Lo que cambias se envía en unos segundos. Lo que viene de tus otros ordenadores llega al iniciar, al abrir la barra de búsqueda y cada 5 minutos.
- Las notas, los favoritos y los archivos adjuntos se sincronizan, hasta 30 MB por archivo. Tus ajustes y las últimas notas que has mirado se quedan en cada ordenador.
- Si una nota cambia en dos ordenadores a la vez, los dos cambios se combinan. Cuando afectan a las mismas líneas, se queda el más reciente, y el otro se guarda en una nota aparte, “(otra versión)”.
- Sin conexión, DBB funciona como siempre y se pone al día después.

Acuérdate de mantener tu servidor actualizado: los archivos adjuntos necesitan la versión 0.4.8, y los favoritos la 0.5.2.

## Tus datos

Tus notas están en un solo archivo, `dbb.sqlite3` (una base de datos SQLite). Los archivos adjuntos están al lado, en la carpeta `sources`, con sus nombres reales.

| Sistema | Carpeta |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.thomasdlv0.dbb/` |
| Windows | `%APPDATA%\io.github.thomasdlv0.dbb\` |
| Linux | `~/.local/share/io.github.thomasdlv0.dbb/` |

Tus claves de API y tu conexión al servidor están en el llavero de tu sistema, nunca en ese archivo. **No está cifrado: no pongas contraseñas ni claves de API en tus notas.**

Esto es todo lo que DBB envía por internet:

| Cuándo | Qué | A quién |
| --- | --- | --- |
| busca una actualización | nada de tus notas | GitHub |
| escribes a una IA en línea | la nota abierta, tus tipos de notas, la conversación y los archivos que le adjuntas. Para una nota nueva, también extractos de las 5 notas más parecidas, para ver si ya existe | la IA que has elegido |
| activas el dictado | nada de tus notas, ni tu voz: DBB descarga su modelo, una sola vez | Hugging Face |
| una IA que has conectado lee tus notas | nada por parte de DBB: es la app de esa IA la que envía las notas que ha leído | el proveedor de esa app |
| inicias sesión en un servidor DBB | tus notas, tus favoritos y tus archivos adjuntos | tu servidor |

DBB no envía ninguna estadística de uso.

## Si algo falla

- **macOS pide acceso al llavero después de una actualización.** Elige “Permitir siempre”. DBB no tiene certificado de Apple, así que macOS ve cada versión como una aplicación nueva.
- **macOS vuelve a pedir el micrófono después de una actualización.** Es por el mismo motivo: autorízalo de nuevo.
- **macOS pregunta si DBB puede controlar Terminal.** Es para el botón “Terminal”, solo la primera vez.
- **El atajo no responde en Linux.** Con Wayland, algunos escritorios bloquean los atajos de las aplicaciones. En los ajustes de tu escritorio, crea un atajo que ejecute `dbb`: si la aplicación ya está abierta, muestra la barra de búsqueda. `dbb --new` abre una nota nueva, y `dbb --settings`, los ajustes.
- **No hay desenfoque en Linux.** Depende del escritorio (GNOME, KDE…): una aplicación no puede activarlo por sí sola.
- **El desenfoque no se ve en Windows.** Comprueba “Efectos de transparencia” en Configuración → Personalización → Colores. Windows también lo desactiva con el ahorro de batería y cuando la ventana no está en primer plano.
- **Claude o ChatGPT no ve tus notas.** Cierra la app y vuelve a abrirla. Si has movido DBB desde entonces, haz clic otra vez en el botón de esa app en Ajustes → Asistente de IA.
- **Ollama no responde.** Comprueba que está en marcha. Si funciona en otro ordenador de tu red, indica su dirección en Ajustes → Asistente de IA.

## Para desarrolladores

Cómo compilar, probar y publicar DBB se explica [en el README en inglés](../../README.md#for-developers).

## Licencia

DBB es de código abierto, con la [licencia MIT](../../LICENSE). Puedes usar, modificar y compartir su código, incluso en un producto de pago, siempre que conserves el aviso de copyright y el texto de la licencia.

Dos cosas quedan fuera: los logotipos de los proveedores de IA, que pertenecen a sus marcas ([detalles](../../apps/desktop/src/logos.rs)), y la tipografía del sitio web, [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), con la [SIL Open Font License](../../site/fonts/OFL.txt).
