# Textos de la interfaz de Wusel Engine (es): catálogo en español. Mismas claves en
# todos los archivos (pruebas de tr.rs). Los textos del propio juego salen de
# tu instalación; estas son solo nuestras palabras.

## Menú principal

menu-back = Atrás
menu-start = Iniciar
menu-host-game = Crear partida
menu-friends = Amigos
menu-replays = Repeticiones
menu-choose-map = Elige un mapa
menu-choose-map-host = Elige un mapa para crear la partida
menu-loading = Cargando…
maps-mod = Mod { $title }: { $name }
maps-random = Mapa aleatorio, { $players } jugadores, { $size }x{ $size } ({ $key })
maps-resume = Reanudar partida guardada: { $name }

## Multijugador: unirse y crear partida

mp-join-help = Elige una partida abierta, introduce un código de sala, crea una o juega una clasificatoria
mp-join-help-vanilla = Elige una partida abierta, introduce un código de sala o crea una
mp-open-games = Partidas abiertas
mp-unreachable = No se puede acceder al servicio de juego
mp-looking = Buscando partidas…
mp-no-games = No hay partidas abiertas ahora — crea una
mp-room-friends = solo amigos
mp-room-mods = mods
mp-room-version = versión { $version }
mp-room-code = Código de sala:
mp-join = Unirse
mp-joining = Uniéndose a la partida…
mp-joined = Te has unido — esperando a que el anfitrión empiece
mp-pick-game = Elige una partida de la lista o introduce un código de 6 caracteres
mp-other-version = Esa partida usa Wusel Engine { $version } (tú tienes { $mine })
mp-host-public = Crear: pública
mp-host-friends = Crear: amigos
mp-host-private = Crear: privada
mp-host-public-help = Las partidas creadas aparecen en la lista: cualquiera puede unirse
mp-host-friends-help = Las partidas creadas aparecen solo para tus amigos: se unen sin código
mp-host-private-help = Las partidas creadas son privadas: los jugadores se unen con el código
mp-wait-public = Esperando jugadores — la partida está en la lista pública
mp-wait-friends = Esperando jugadores — tus amigos ven la partida en su lista
mp-wait-code = Esperando jugadores — dales el código de sala
mp-connecting = Conectando…
mp-could-not-start = No se pudo iniciar: { $error }
mp-kicked = Expulsado: { $reason }
mp-ranked = Clasificatoria 1v1
mp-leave-queue = Salir de la cola
mp-ranked-looking = Clasificatoria 1v1: buscando oponente…
mp-ranked-waiting = Clasificatoria 1v1: buscando oponente… ({ $count } en la cola)
mp-ranked-found = Clasificatoria 1v1: oponente encontrado, empezando…
mp-ranked-leaving = Saliendo de la cola clasificatoria…
mp-leave = Salir
mp-start-game = Iniciar partida

## Sala

lobby-title-code = { $map } — código de sala { $code }
lobby-title-opening = { $map } — abriendo sala…
lobby-open = — libre —
lobby-open-host = — libre — (clic: ordenador)
lobby-set-by-map = , fijado por el mapa
lobby-team = Equipo { $team }
lobby-resources = Recursos iniciales: { $amount }
lobby-res-few = pocos
lobby-res-medium = medios
lobby-res-many = muchos
lobby-archon-on = Pueblos compartidos: sí (clic)
lobby-archon-off = Pueblos compartidos: no (clic)
lobby-coop-campaign = Campaña cooperativa: un pueblo juntos
lobby-difficulty = Dificultad: { $level }
lobby-diff-easy = fácil
lobby-diff-hard = difícil
lobby-missing-files = A { $name } le faltan los archivos de { $game }
split-off = Pantalla: un jugador
split-n = Pantalla dividida: { $n } jugadores
split-shared = Jugadores: un pueblo juntos
split-own = Jugadores: pueblos propios

## Amigos

friends-title = Amigos
friends-help = Tus amigos: únete a sus partidas, responde solicitudes y añade amigos por nombre o código de amigo
friends-your-code = Tu código de amigo: { $code }
friends-loading = Cargando tus amigos…
friends-none = Aún no tienes amigos — añade uno abajo
friends-row-incoming = { $name } quiere ser tu amigo
friends-row-outgoing = { $name } — solicitud enviada
friends-in-game = en una partida: { $map } ({ $players }/{ $max })
friends-playing-game = jugando a Wusel Engine
friends-playing-other = jugando a { $game }
friends-online = conectado
friends-offline = desconectado
friends-add-label = Añadir un amigo (nombre o código de amigo):
friends-add = Añadir amigo
friends-accept = Aceptar
friends-decline = Rechazar
friends-withdraw = Retirar
friends-remove = Quitar
friends-join = Unirse
friends-type-name = Escribe antes un nombre o un código de amigo
friends-working = Un momento…

## Repeticiones

replays-title = Repeticiones
replays-help = Tus partidas recientes. Elige una y mírala (el doble clic también funciona)
replays-none = Aún no hay repeticiones: cada partida que juegas se graba
replays-watch = Ver
replay-status = Repetición · { $map } · { $time } / { $length } · { $state }
replay-paused = en pausa
replay-ended = terminada
replay-back = −30 s
replay-forward = +30 s
replay-slower = Más lento
replay-faster = Más rápido
replay-pause = Pausa
replay-play = Reproducir
replay-again = Otra vez

## En la partida

chat-say = Decir: { $line }
game-paused = Pausa — P para continuar
game-saved = Partida guardada: { $name }
game-save-failed = Error al guardar: { $error }
game-load-network = No se puede cargar en una partida en red
game-load-failed = Error al cargar: { $error }
net-waiting-seats = Partida guardada: esperando a los jugadores ({ $back }/{ $all } de vuelta, código { $code }) — P para empezar ya
net-paused-by = Partida en pausa por el jugador { $player } — P para continuar
net-player = jugador { $player }
net-waiting-for = Esperando a { $players } — se continúa sin ellos en { $seconds } s
net-host-lost = Se perdió la conexión con el anfitrión — reconectando…
net-disconnected = Desconectado: { $reason }

## Faltan los datos del juego

nodata-title = Wusel Engine: no se encuentran los datos del juego
nodata-body =
    Wusel Engine juega a The Settlers IV con los archivos de tu propia instalación
    (Edición History o Edición Gold). Copia la carpeta del juego en uno de estos sitios:
nodata-env = una carpeta indicada en la variable de entorno WUSEL_DATA
nodata-folders =
    (hacen falta las carpetas Gfx, Map, Snd, GameData, Config, Txt, Script y Menu
    y el archivo S4_Main.exe).
nodata-all-files =
    Las carpetas fuera de Android/data necesitan «Acceso a todos los archivos»:
    toca para permitirlo y vuelve aquí.
nodata-tap-again = Toca para buscar de nuevo.
nodata-tap-allow = Toca para permitir «Acceso a todos los archivos» si hace falta, o para buscar de nuevo.
nodata-exe-title = Wusel Engine: falta S4_Main.exe
nodata-exe-found = Los datos del juego se encontraron en
nodata-exe-body =
    pero el archivo S4_Main.exe de tu instalación no está ahí.
    Wusel Engine lee de él los nombres de los textos y botones del juego
    (no se ejecuta). Cópialo desde la carpeta del juego (Edición Gold: Exe/S4_Main.exe)
    a esa carpeta.




## Menús de un jugador (spmenu.rs)

sp-player = Jugador
sp-ai-player = Jugador IA
sp-ai-slot = (IA) { $name }
sp-default-game-name = Partida de jugador
sp-cloud-save = { $title } (en línea)
sp-no-slots = Este mapa no tiene plazas de jugador
sp-map-missing = No se encuentra { $map }.map
sp-file-missing = No se encuentra { $file }
sp-on = Sí
sp-off = No
sp-opt-language = Idioma
sp-opt-autosave = Autoguardado
sp-minutes = { $count } min
sp-continue = Haz clic para continuar
sp-continue-next = Haz clic para continuar con la siguiente misión



## Fin de la partida (game_flow.rs)

flow-tutorial = Tutorial { $n }
flow-stat-time = Tiempo de juego
flow-stat-buildings = Edificios
flow-stat-settlers = Colonos
flow-stat-soldiers = Soldados
flow-stat-kills = Unidades enemigas derrotadas

## Paneles del juego (ui/)

ui-back = Atrás
ui-save-default-name = Partida { $time }
ui-autosave-off = Autoguardado: no
ui-autosave-every = Autoguardado: cada { $count } min
ui-health = Salud: { $percent } %
ui-shots-mana = Disparos (maná): { $count }
ui-ammo = Munición: { $count ->
    [one] 1 disparo
   *[other] { $count } disparos
}
ui-ammo-pickup-on = { $caption }: sí
ui-ammo-pickup-off = { $caption }: no
ui-request-ammo = Pedir munición
ui-foundation-cart = Carro de cimientos
ui-manakopter = Manacóptero
ui-kopter-flying = volando
ui-kopter-landed = aterrizado
ui-kopter-hovering = suspendido
ui-kopter-passengers = Pasajeros: { $count }/{ $max }
ui-kopter-state = Estado: { $state }
ui-kopter-fly = Clic derecho: volar allí
ui-shaman-mana = Maná: { $mana } ({ $count } × { $pool })
ui-cast-enslave = Esclavizar
ui-cast-rot = Pudrir cultivos
ui-cast-teleport = Teletransportar mercancías
ui-spec-saboteur = Saboteador
ui-spec-pioneer = Pionero
ui-spec-thief = Ladrón
ui-spec-geologist = Geólogo
ui-spec-gardener = Jardinero
ui-spec-dark-gardener = Jardinero oscuro
ui-spec-specialist = Especialista
ui-spec-on-the-way = en camino
ui-spec-working = trabajando
ui-spec-carrying = llevando { $good } a casa
ui-spec-unloading = descargando
ui-spec-idle = inactivo
ui-spec-line = { $name }: { $state }
ui-spec-line-disguised = { $name }: { $state } (disfrazado)
ui-no-vehicle = Ningún vehículo en construcción
ui-export = { $good } (exportar)
ui-trade-click-dest = Haz clic en el destino del mapa
ui-trade-no-dest = Sin destino
ui-trade-none = Ninguno
ui-trade-pick = Elegir en el mapa
ui-dark-swordsmen = Espadachines
ui-dark-bowmen = Arqueros
ui-dark-shamans = Chamanes
ui-dark-gardeners = Jardineros
ui-dark-farmers = Granjeros

# replay viewer: views, playing on; spectators; achievements
replay-view = Vista
replay-view-all = mapa entero
replay-play-on = Seguir jugando
resume-title = Seguir desde aquí: ¿quién juega cada asentamiento?
resume-me = tú
resume-ai = ordenador
resume-open = jugador en línea (entra con el código)
resume-idle = nadie
resume-start = Jugar
resume-host = Alojar en línea
resume-cancel = Volver
watch-status = Mirando · { $map } · { $time } · { $view }
watch-ended = la partida ha terminado
mp-watch = Mirar
mp-watching = Entrando como espectador…
achievement-unlocked = Logro: { $name }
mp-join-help-lan = Elige una partida de tu red, escribe la dirección del anfitrión (nombre o IP, opcionalmente :puerto) o crea una
mp-pick-game-lan = Elige una partida de la lista o escribe la dirección del anfitrión
mp-address = Dirección del anfitrión:
lobby-title-address = { $map } — los demás se unen con { $address }
mp-wait-address = Esperando jugadores — encuentran tu partida en la red o se unen con tu dirección
whatsnew-title = Novedades de Wusel Engine { $version }
whatsnew-version = Versión { $version }:
whatsnew-more = … y más en las notas de la versión
whatsnew-no-notes = Pequeñas correcciones y mejoras.
whatsnew-ok = Aceptar
update-ready-title = Actualización lista
update-ready = Se ha descargado la versión { $version }. Se instalará la próxima vez que inicies el juego, o ahora mismo.
update-restart = Reiniciar ahora
update-later = Más tarde

## Engine settings and presets (options.rs, settings_ui.rs)
optcat-general = General
optcat-general-desc = Ajustes de este ordenador: idioma, pantalla, sonido, mandos, actualizaciones e informes de fallos. Los perfiles no los cambian.
optcat-display = Pantalla
optcat-display-desc = La ventana del juego.
optcat-interface = Interfaz
optcat-interface-desc = Menús y controles en pantalla.
optcat-gameplay = Jugabilidad
optcat-gameplay-desc = Cambios en las reglas del juego. En una partida en red se aplican los ajustes del anfitrión.
optcat-multiplayer = Multijugador
optcat-multiplayer-desc = Jugar juntos: pantalla dividida, pueblos compartidos y misiones de campaña en red.
optcat-advanced = Avanzado
optcat-advanced-desc = Herramientas para pruebas y para buscar problemas.
opt-language = Idioma
opt-language-desc = El idioma de los menús y de los textos del juego. Los textos del juego vienen de tu instalación, que debe tener ese idioma.
opt-fullscreen = Pantalla completa
opt-fullscreen-desc = Jugar en pantalla completa o en una ventana.
opt-fx-volume = Efectos de sonido
opt-fx-volume-desc = El volumen de los efectos de sonido.
opt-music-volume = Música
opt-music-volume-desc = El volumen de la música.
opt-controller = Mandos
opt-controller-desc = Los mandos de Xbox, PlayStation y Steam Deck funcionan como un ratón: el stick izquierdo mueve el puntero, A y B hacen clic, los botones superiores hacen zoom. Desactívalo si un mando molesta.
opt-auto-updates = Actualizaciones automáticas
opt-auto-updates-desc = Descargar e instalar las nuevas versiones por sí solo al iniciar. Desactivado: actualizas tú a mano.
opt-show-changelog = Novedades tras una actualización
opt-show-changelog-desc = Tras una actualización, mostrar una vez lo que ha cambiado en la nueva versión.
opt-crash-reports = Informes de fallos
opt-crash-reports-desc = Si el juego se cierra por un fallo, se envía un breve informe para poder corregir el error. Sin datos personales: solo la versión, el sistema operativo, la tarjeta gráfica, estos ajustes y en qué parte del programa falló.
opt-resizable-window = Ventana redimensionable
opt-resizable-window-desc = La ventana puede tener cualquier tamaño mientras juegas. El original mantiene el tamaño con el que empezó.
opt-fullscreen-key = Tecla de pantalla completa
opt-fullscreen-key-desc = F11 (o el botón Back de un mando) cambia en cualquier momento entre pantalla completa y ventana.
opt-hd-graphics = Gráficos HD
opt-hd-graphics-desc = Dibuja los colonos, edificios y objetos del paisaje con el paquete de gráficos HD de tu instalación (Plugins/HDPatch). «Todo» usa también sus imágenes grandes al acercar la vista. Se aplica en la próxima partida.
opt-hd-graphics-off = No
opt-hd-graphics-small = Imágenes pequeñas
opt-hd-graphics-full = Todo
opt-hd-ground = Suelo HD
opt-hd-ground-desc = Dibuja el suelo con las texturas del paquete de gráficos HD de tu instalación, el doble de finas que las originales. «Como el mapa» conserva el verde y las montañas del mapa. Las demás muestran el verde más oscuro de los mapas del CD de misiones, con lava o con nieve en las montañas.
opt-hd-ground-off = Original
opt-hd-ground-map = Como el mapa
opt-hd-ground-lava = Verde oscuro con lava
opt-hd-ground-snow = Verde oscuro con nieve
opt-touch-buttons = Botones táctiles
opt-touch-buttons-desc = En pantallas táctiles, dos botones arriba a la derecha del juego: «1:1» restablece el zoom, «Scroll»/«Select» elige si un dedo mueve el mapa o dibuja un recuadro de selección.
opt-replays = Repeticiones
opt-replays-desc = Grabar cada partida, con un botón Repeticiones en el menú principal para volver a verlas (pausa, más rápido, más lento, saltos). Se guardan las 40 más recientes.
opt-repeat-build = Colocar edificios seguidos
opt-repeat-build-desc = Tras colocar una obra, el edificio sigue elegido para colocar el siguiente enseguida. «Con Mayús»: solo mientras se mantiene Mayús. Clic derecho o Esc termina la colocación.
opt-repeat-build-shift = Con Mayús
opt-repeat-build-always = Siempre
opt-map-search = Búsqueda en la lista de mapas
opt-map-search-desc = En las listas de mapas, escribe el comienzo del nombre de un mapa para saltar a él; las flechas, Re Pág/Av Pág, Inicio y Fin recorren la lista.
opt-transport-plus = Transporte+
opt-transport-plus-desc = Los porteadores aceptan cada transporte pendiente, en lugar de solo uno por mercancía cada segundo. Corrige los atascos de mercancías del original, sobre todo del carbón, en asentamientos grandes. Se aplica a partir de la próxima partida que empieces.
opt-settler-limit = Límite de colonos
opt-settler-limit-desc = Cuántos colonos puede tener un jugador antes de que las viviendas dejen de liberar nuevos. El original permite 2500 (con más de cuatro jugadores, 10000 entre todos). Se aplica a partir de la próxima partida que empieces.
opt-settler-limit-original = Original
opt-settler-limit-double = Doble
opt-settler-limit-quadruple = Cuádruple
opt-big-selection = Selecciones grandes
opt-big-selection-desc = Las órdenes llegan hasta 2500 unidades seleccionadas en lugar de 100. Se aplica a partir de la próxima partida que empieces.
opt-game-speed = Velocidad del juego
opt-game-speed-desc = En un jugador, + y − cambian la velocidad del juego (de 1× a 4×).
game-speed = Velocidad { $speed }×
opt-split-screen = Pantalla dividida
opt-split-screen-desc = La configuración de partida ofrece de 2 a 4 jugadores en una pantalla, cada uno con su vista y su mando, con pueblos propios o juntos en uno.
opt-shared-tribes = Pueblos compartidos
opt-shared-tribes-desc = Al crear una partida en red, la sala ofrece «Pueblos compartidos»: varios jugadores pueden jugar juntos un mismo pueblo.
opt-coop-campaign = Campaña cooperativa
opt-coop-campaign-desc = Al crear una partida en red, la lista de mapas ofrece también las misiones de campaña: todos los jugadores se unen a tu pueblo contra los jugadores del ordenador de la misión.
opt-frame-log = Registro de fotogramas
opt-frame-log-desc = Escribe cada 10 segundos la tasa y los tiempos de fotograma en el registro, para averiguar por qué una partida va a saltos. Se aplica en el próximo inicio.
opt-frame-log-off = No
opt-frame-log-auto = Móviles y tabletas
opt-frame-log-on = Sí
opt-hd-memory = Memoria para gráficos HD
opt-hd-memory-desc = Cuánta memoria de la tarjeta gráfica pueden usar los gráficos HD. Cuando se llena, se descartan las imágenes que no se ven desde hace tiempo. Se aplica en la próxima partida.
opt-hd-memory-auto = Automática
opt-hd-memory-128 = 128 MB
opt-hd-memory-256 = 256 MB
opt-hd-memory-512 = 512 MB
opt-hd-memory-1024 = 1 GB
opt-debug-build-key = Tecla de construcción de prueba
opt-debug-build-key-desc = En una partida, B elige el siguiente tipo de edificio y un clic en el mapa coloca su obra. Una herramienta de pruebas, no forma parte del juego original.
opt-scope-rule-tag = (común)
opt-scope-rule = Igual para todos los jugadores: en una partida en red se aplica el ajuste del anfitrión a todos y no se puede cambiar hasta que termine la partida.
opt-scope-local = Solo para ti: en una partida en red cada jugador conserva su propio ajuste.
preset-vanilla = Vanilla
preset-vanilla-desc = El motor se comporta lo más parecido posible al juego original. No se activa nada que el original no pudiera hacer.
preset-vanilla-plus = Vanilla+
preset-vanilla-plus-desc = Se siente como el original, con mejoras y correcciones evidentes: ventana redimensionable libremente, tecla de pantalla completa, botones táctiles, Transporte+ contra los atascos de mercancías, colocar edificios seguidos con Mayús, búsqueda en la lista de mapas y velocidad del juego en un jugador.
preset-recommended = Recomendado
preset-recommended-desc = Va un poco más allá que Vanilla+: repeticiones, selecciones grandes, pantalla dividida, pueblos compartidos y campañas cooperativas. Nada que cambie cómo se juega el propio juego.
preset-custom-desc = Tu propio perfil, creado a partir de { $base }. Cambia sus opciones abajo; cada cambio se guarda al momento.
preset-copy-name = { $name } (copia)
settings-title = Ajustes del motor
settings-open = Ajustes del motor…
settings-preset = Perfil
settings-preset-launcher = { $name } (elegido por el lanzador)
settings-copy = Copiar
settings-rename = Renombrar
settings-delete = Borrar
settings-delete-really = ¿Borrar de verdad?
settings-ok = OK
settings-cancel = Cancelar
settings-search = Buscar
settings-search-hint = Escribe para buscar en los ajustes
settings-general-note = Fuera de los perfiles: valen para todos los perfiles.
settings-no-hits = Ningún ajuste coincide con la búsqueda.
settings-keys = Clic o Intro: cambiar · clic derecho o ←: atrás · Esc: salir
settings-forced-vanilla = El lanzador ha iniciado el juego original: se aplica el perfil Vanilla y no se puede cambiar aquí.
settings-host-rules = Esta partida en red usa el ajuste del anfitrión para esta opción.
settings-save-failed = No se pudo guardar el perfil: { $error }
settings-copied = Tu copia «{ $name }» es ahora el perfil activo.
settings-preset-chosen = Perfil: { $name }
settings-builtin-fixed = Los perfiles integrados no se pueden renombrar ni borrar: copia uno primero.
settings-delete-confirm = Pulsa Borrar otra vez para borrar «{ $name }».
settings-deleted = «{ $name }» borrado; { $base } está activo.
first-title = Bienvenido
first-intro = Antes de jugar: lo que el juego puede hacer por Internet. Todo está activado; desactiva lo que no quieras.
first-auto-updates = Cuando sale una nueva versión, el juego la descarga e instala por sí solo, así siempre tienes las últimas correcciones.
first-show-changelog = Tras una actualización, el juego muestra una breve lista de novedades.
first-crash-reports = Si el juego falla, envía un breve informe para poder corregir el error. Sin datos personales: solo la versión del juego, tu sistema, tu tarjeta gráfica, tus ajustes y dónde falló.
first-continue = Continuar
first-later = Puedes cambiarlo cuando quieras en Opciones → Ajustes del motor.
ai-computer = Ordenador
ai-with-level = {$name} ({$level})
ai-level-easy = fácil
ai-level-normal = normal
ai-level-hard = difícil
ai-cheats = hace trampas
tribe-romans = Romanos
tribe-vikings = Vikingos
tribe-mayans = Mayas
tribe-dark = Pueblo Oscuro
tribe-trojans = Troyanos
