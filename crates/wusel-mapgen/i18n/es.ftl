# Texts of the map generator: its settings, their choices and its presets.
# `gen-<id>` with - for _, `gen-<id>-help`, `gen-<id>-<choice>`. Names stay short
# (tests/texts.rs). Every language has the same keys on the same lines.

# Map

gen-size = Tamaño del mapa
gen-size-help = Puntos de izquierda a derecha, y normalmente los mismos de arriba abajo.
gen-height = Alto del mapa
gen-height-help = Filas de arriba abajo; con 0, el mapa es tan alto como ancho.
gen-style = Forma de la tierra
gen-style-help = Cómo se ve la tierra desde arriba.
gen-style-continent = Un continente en el mar
gen-style-islands = Una isla para cada jugador
gen-style-shared-islands = Islas para dos o para un equipo
gen-style-lakes = Tierra con lagos
gen-style-rivers = Tierra entre ríos anchos
gen-style-inland-sea = Tierra alrededor de un mar
gen-style-pangaea = Una gran tierra, largas montañas
gen-style-valleys = Valles entre montañas
gen-style-archipelago = Muchas islas de todos los tamaños
gen-style-fjords = Tierra con ensenadas profundas
gen-style-plateau = Mesetas a varios niveles
gen-style-original = Como un mapa del propio juego
gen-style-world = Un mundo del propio juego
gen-world-size = Tamaño del mundo
gen-world-size-help = 1 es pequeño y rápido, 3 es el de todas las misiones de The Settlers I, 8 es el más grande. La semilla también puede ser las 16 cifras (del 1 al 8) de un mundo que conozcas.
gen-theme = Paisaje
gen-theme-help = Qué clima tiene el mapa y qué crece en él.
gen-theme-summer = Verano
gen-theme-desert = Desierto
gen-theme-greenland = Tierra verde
gen-theme-wasteland = Páramo
gen-theme-winter = Mundo invernal
gen-theme-temperate = Templado
gen-theme-north = Norte frío: nieve y abetos
gen-theme-south = Sur cálido: desiertos y palmeras
gen-theme-wet = Húmedo: pantanos y ríos
gen-border = Borde del mapa
gen-border-help = Qué hay en el borde del mapa.
gen-border-open = Ninguno: el mapa da la vuelta
gen-border-sea = Mar
gen-border-mountains = Montañas que nadie puede cruzar
gen-edge = Mar en el borde
gen-edge-help = Lo ancho que es el mar que rodea el mapa.

# Players

gen-players = Jugadores
gen-players-help = Cuántos pueden jugar en este mapa.
gen-teams = Equipos
gen-teams-help = Cuántos equipos hay; con 0, cada uno juega por su cuenta.
gen-team-layout = Inicio de equipos
gen-team-layout-help = Dónde empiezan los jugadores de un equipo.
gen-team-layout-together = Uno junto a otro
gen-team-layout-opposite = Muy separados
gen-team-layout-mixed = Al azar
gen-team-layout-west-east = Oeste contra este
gen-layout = Inicio de jugadores
gen-layout-help = Cómo se reparten los inicios por el mapa.
gen-layout-spread = Repartidos por el mapa
gen-layout-ring = En círculo
gen-layout-line = En línea
gen-layout-free = Al azar
gen-distance = Espacio entre inicios
gen-distance-help = Lo lejos que empiezan unos de otros, en porcentaje de la mayor distancia posible.
gen-start-area = Terreno libre inicial
gen-start-area-help = Cuántos pasos de terreno libre hay alrededor de cada inicio.
gen-symmetry = Simetría
gen-symmetry-help = Hace exactamente iguales partes del mapa.
gen-symmetry-none = Ninguna
gen-symmetry-auto = Según los jugadores
gen-symmetry-copies = Inicios iguales
gen-symmetry-diagonal = Una diagonal
gen-symmetry-antidiagonal = La otra diagonal
gen-symmetry-both-diagonals = Ambas diagonales
gen-symmetry-half-turn = Media vuelta
gen-symmetry-left-right = Izquierda y derecha
gen-symmetry-up-down = Arriba y abajo
gen-symmetry-four-mirrors = Ambos sentidos
gen-symmetry-repeat-across = Dos veces, lado a lado
gen-symmetry-repeat-down = Dos veces, arriba y abajo
gen-symmetry-repeat-both = Cuatro partes iguales
gen-symmetry-eight = Ocho partes
gen-symmetry-third-turns = Tercios de vuelta
gen-symmetry-sixth-turns = Sextos de vuelta
gen-tiles-across = Copias a lo ancho
gen-tiles-across-help = Cuántas veces está el terreno terminado en el mapa de izquierda a derecha. Todas las copias son exactamente iguales, cada una con sus propios jugadores; si el terreno tiene borde, las unen puentes de tierra o el mar.
gen-tiles-down = Copias a lo alto
gen-tiles-down-help = Cuántas veces está el terreno terminado en el mapa de arriba abajo.
gen-tiles-mirrored = Alternas en espejo
gen-tiles-mirrored-help = Una de cada dos copias es una imagen reflejada: así se encuentran lados iguales.
gen-start-goods = Mercancías iniciales
gen-start-goods-help = Con qué mercancías y colonos empiezan todos.
gen-start-goods-default = Habitual
gen-start-goods-minimal = Mínimo
gen-start-goods-minimal-plus = Mínimo+
gen-start-goods-few = Poco
gen-start-goods-medium = Medio
gen-start-goods-many = Mucho

# Land

gen-water = Cantidad de agua
gen-water-help = Cuánta parte del mapa es agua; 50 es lo habitual para la forma de la tierra.
gen-coast = Costas recortadas
gen-coast-help = De costas lisas a costas muy recortadas.
gen-scale = Tamaño de las bahías
gen-scale-help = Lo grandes que son las bahías, los lagos y otras formas de la tierra.
gen-islands = Islas pequeñas
gen-islands-help = Cuántas islas pequeñas hay en las que no empieza nadie.
gen-island-size = Tamaño de los islotes
gen-island-size-help = Lo grandes que son las islas pequeñas.
gen-lakes = Lagos
gen-lakes-help = Cuántos lagos hay en la tierra.
gen-rivers = Ríos
gen-rivers-help = Cuántos ríos hay.
gen-fords = Vados
gen-fords-help = Con qué frecuencia se pueden cruzar los ríos.
gen-connected = Unidos por tierra
gen-connected-help = Qué inicios están unidos por tierra.
gen-connected-auto = Según la forma de la tierra
gen-connected-yes = Todos los inicios
gen-connected-teams = Solo los equipos
gen-connected-no = Agua entre todos los inicios
gen-frontier = Entre vecinos
gen-frontier-help = Qué hay entre dos vecinos.
gen-frontier-open = Nada
gen-frontier-mountains = Montañas
gen-frontier-water = Agua
gen-passes = Pasos
gen-passes-help = Cuántos caminos llevan de un vecino a otro.
gen-pass-width = Ancho de los pasos
gen-pass-width-help = Lo anchos que son los caminos entre vecinos.
gen-middle = Centro del mapa
gen-middle-help = Qué hay en el centro del mapa. La colina guarda oro, armas y montañas llenas; la rodea un pantano con un paso para cada jugador.
gen-middle-nothing = Nada especial
gen-middle-mountain = Una montaña con todo mineral
gen-middle-gold = Una montaña llena de oro
gen-middle-lake = Un lago
gen-middle-treasure = Un tesoro
gen-middle-hill = Una colina por la que luchar

# Mountains

gen-mountains = Cantidad de montañas
gen-mountains-help = Cuántas montañas hay; 50 es lo habitual para la forma de la tierra.
gen-mountain-size = Tamaño de montañas
gen-mountain-size-help = De muchas montañas pequeñas a unas pocas grandes.
gen-ridges = Cordilleras
gen-ridges-help = De montañas redondas a largas cordilleras.
gen-mountain-height = Altura de montañas
gen-mountain-height-help = Lo altas que son las montañas.
gen-hills = Colinas
gen-hills-help = Lo ondulado que es el campo abierto.
gen-start-flat = Terreno llano inicial
gen-start-flat-help = Lo llana que es la tierra alrededor de los inicios.
gen-snow = Nieve en las montañas
gen-snow-help = Cuánta nieve hay en las montañas.

# Ground

gen-desert = Desiertos
gen-desert-help = Cuánto desierto hay.
gen-swamp = Pantanos
gen-swamp-help = Cuánto pantano hay.
gen-mud = Barro
gen-mud-help = Cuánto barro hay.
gen-dry-grass = Hierba seca
gen-dry-grass-help = Cuánta hierba está seca.
gen-dark = Tierra oscura
gen-dark-help = Cuánta tierra del Pueblo Oscuro hay, lejos de los inicios.
gen-lava = Lava
gen-lava-help = Cuánta lava hay en las montañas.
gen-variety = Variedad de prados
gen-variety-help = Cuánto cambian los prados de un lugar a otro.

# Nature

gen-forest = Cantidad de árboles
gen-forest-help = Cuántos árboles hay.
gen-forest-clump = Bosques densos
gen-forest-clump-help = De árboles sueltos a bosques densos.
gen-trees = Tipos de árboles
gen-trees-help = Qué árboles crecen en el mapa.
gen-trees-auto = Según el paisaje
gen-trees-mixed = De todo tipo
gen-trees-broad = Árboles de hoja ancha
gen-trees-firs = Abetos
gen-trees-palms = Palmeras
gen-stone = Piedra
gen-stone-help = Cuánta piedra hay para extraer.
gen-fish = Peces
gen-fish-help = Cuántos peces hay en el agua.
gen-animals = Animales salvajes
gen-animals-help = Cuánta caza hay para los cazadores.
gen-decoration = Arbustos y flores
gen-decoration-help = Cuántos arbustos, flores, piedrecitas y cosas así hay.

# Ores

gen-coal = Carbón
gen-coal-help = La parte de carbón, comparada con los otros minerales.
gen-iron = Hierro
gen-iron-help = La parte de hierro, comparada con los otros minerales.
gen-gold = Oro
gen-gold-help = La parte de oro, comparada con los otros minerales.
gen-granite = Granito
gen-granite-help = La parte de granito, comparada con los minerales.
gen-sulfur = Azufre
gen-sulfur-help = La parte de azufre, comparada con los otros minerales.
gen-gems = Gemas
gen-gems-help = La parte de gemas, comparada con los minerales.
gen-ore-cover = Mineral en montañas
gen-ore-cover-help = Qué parte de las montañas tiene mineral, en porcentaje.
gen-richness = Yacimientos ricos
gen-richness-help = Cuánto mineral hay en un mismo lugar.
gen-vein-size = Tamaño de las vetas
gen-vein-size-help = De muchas vetas pequeñas a unas pocas grandes.
gen-near-start = Riqueza en el inicio
gen-near-start-help = De riquezas en el centro disputado a riquezas cerca de los inicios.

# Extras

gen-start-kit = Lo básico al empezar
gen-start-kit-help = Da a cada inicio una montaña, bosque, piedras y agua cerca.
gen-harbours = Sitios para puertos
gen-harbours-help = Para cuántos puertos tiene sitio cada inicio junto al mar.
gen-treasures = Tesoros
gen-treasures-help = Cuántos montones de mercancías se pueden encontrar, primero en islas pequeñas.

# Fairness

gen-balance = Inicios injustos
gen-balance-help = Qué se hace con los inicios injustos.
gen-balance-off = Nada
gen-balance-report = Solo contar
gen-balance-repair = Igualar los inicios
gen-fairness = Diferencia permitida
gen-fairness-help = La mayor diferencia que puede quedar entre dos inicios, en porcentaje.

# Presets

gen-preset-west-east = Oeste contra este
gen-preset-west-east-help = Dos equipos de cuatro, en espejo: mucha tierra y mucho de todo.
gen-preset-balanced = Equilibrado
gen-preset-balanced-help = Un continente para cuatro, con todo lo necesario.
gen-preset-duel = Duelo
gen-preset-duel-help = Dos jugadores en un mapa pequeño y exactamente simétrico.
gen-preset-teams = Cuatro parejas
gen-preset-teams-help = Los amigos juntos, montañas entre los equipos.
gen-preset-two-teams = Dos equipos, un río
gen-preset-two-teams-help = Dos bandos, con un río ancho y tres pasos entre ellos.
gen-preset-peaceful = Construir en paz
gen-preset-peaceful-help = Una tierra grande y amable con mucho de todo.
gen-preset-scarce = Escasez
gen-preset-scarce-help = Poca madera, piedra y mineral: cada árbol cuenta.
gen-preset-sea-trade = Comercio marítimo
gen-preset-sea-trade-help = Una isla para cada uno, más islas por ocupar y puertos por todas partes.
gen-preset-gold-rush = Fiebre del oro
gen-preset-gold-rush-help = Una montaña llena de oro en el centro y casi nada en otros sitios.
gen-preset-king-of-the-hill = El rey de la colina
gen-preset-king-of-the-hill-help = Oro, armas y montañas llenas en una colina en el centro, con un paso para cada jugador.
gen-preset-twelve = Doce jugadores
gen-preset-twelve-help = Un continente enorme para una noche larga.
gen-preset-valleys = Valles de montaña
gen-preset-valleys-help = Valles estrechos, montañas ricas y mucha nieve.
gen-preset-shared-islands = Vecinos de isla
gen-preset-shared-islands-help = Dos comparten isla; los demás están al otro lado del mar.
gen-preset-fjords = Fiordos
gen-preset-fjords-help = Ensenadas profundas, abetos y peces.
gen-preset-lake-land = Tierra de lagos
gen-preset-lake-land-help = Ni rastro del mar, pero un lago detrás de cada bosque.
gen-preset-desert = Desierto
gen-preset-desert-help = Arena, palmeras y unos pocos lugares verdes.
gen-preset-fortress = Tras las montañas
gen-preset-fortress-help = Montañas sin ningún paso: nadie se encuentra pronto.
gen-preset-original = Como el original
gen-preset-original-help = Como los mapas que venían con el juego.

# Bocetos

gen-sketch-no-land = No hay tierra para nadie. Dibuja un poco.
gen-sketch-too-few = Hay sitio para { $room } de { $players } jugadores. Dibuja más tierra o elige menos jugadores.
gen-sketch-in-water = El jugador { $n } empieza en el agua y recibirá un sitio en tierra.
gen-sketch-narrow = El jugador { $n } tiene poco sitio: más tierra ayudaría.
gen-sketch-too-close = Los jugadores { $a } y { $b } empiezan muy cerca uno del otro.
