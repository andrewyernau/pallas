# Manual de Pallas

## Primeros pasos

Pallas lleva un torneo de ajedrez desde la inscripción hasta el informe para la federación. Todo se hace desde los menús de arriba, y lo que no se puede hacer en ese momento aparece en gris.

Un torneo sigue siempre el mismo camino. Lo creas, añades a los jugadores, cierras la inscripción y lo empiezas. Después, en cada ronda, la emparejas, la publicas, apuntas los resultados y la cierras. Tras la última ronda ya tienes la clasificación final.

No hace falta guardar. Cada cambio queda al momento en tu equipo, y Pallas funciona sin conexión a internet. Al abrir el programa ves la lista de tus torneos. Haz doble clic en uno para abrirlo, y usa "Cerrar torneo" en el menú Archivo para volver a la lista.

El idioma se cambia en el menú Ver, entre Español y English. Los listados se exportan en el idioma que estés usando.

## Crear un torneo

Elige "Nuevo torneo..." en el menú Archivo. Solo es obligatorio el nombre, porque lo demás ya tiene valores habituales. Puedes cambiarlos después con "Datos del torneo..." mientras la inscripción esté abierta, pero no una vez empezado.

El sistema decide quién juega contra quién. "Suizo FIDE (holandés)" es el habitual en un abierto, "Liga a una vuelta" enfrenta a todos contra todos una vez y "Liga a doble vuelta" dos veces. En una liga el número de rondas depende de los jugadores, así que lo calcula Pallas.

"Ritmo" decide qué Elo se usa, el clásico, el rápido o el relámpago. Si un jugador no tiene Elo rápido o relámpago se usa el clásico.

"Byes por jugador" es cuántos byes de medio punto puede pedir cada uno. "Aceleración Baku" da puntos virtuales a la mitad más fuerte en las primeras rondas de un suizo, para que se enfrenten antes entre ellos. Es útil cuando hay muchos jugadores para pocas rondas.

Los desempates se aplican en el orden de la lista. Selecciona uno para subirlo o quitarlo, y añade otros con la lista de abajo. Los de Buchholz no sirven para una liga.

Marca "Válido para Elo FIDE" si el torneo va a ser valedero. Entonces Pallas pide el ID FIDE y la federación de todos los jugadores antes de cerrar la inscripción.

## Añadir jugadores

Elige "Añadir jugador..." en el menú Jugadores, o pulsa la tecla Insertar. Escribe los datos y pulsa Intro, y el formulario queda listo para el siguiente. Solo son obligatorios los apellidos. Si un jugador no tiene Elo, déjalo vacío.

Mientras escribes los apellidos, Pallas te ofrece a los jugadores de tus otros torneos y a los de la lista de la FIDE si la has importado. Haz clic en uno en vez de escribir sus datos.

Para corregir a un jugador, haz doble clic en su fila. El Elo y el título solo cambian mientras la inscripción está abierta, y lo demás se puede corregir en cualquier momento. "Quitar jugador..." es para quien se inscribió por error.

También se puede añadir a un jugador con un suizo ya empezado. Las rondas ya emparejadas le cuentan como no jugadas, y los números de los jugadores se vuelven a repartir. Una liga no admite inscripciones tardías.

## La lista de Elo de la FIDE

Descarga la lista combinada en texto de ratings.fide.com/download_lists.phtml. El archivo se llama players_list.zip y no hace falta descomprimirlo. Después elige "Importar la lista de Elo de la FIDE..." en el menú Archivo.

La FIDE publica una lista nueva cada mes. Al importarla, los jugadores que tenías guardados con su ID FIDE reciben sus datos nuevos, también en los torneos con la inscripción abierta. Los torneos ya empezados conservan el Elo que tenían.

## Empezar el torneo

"Cerrar inscripción" comprueba que no falte nada y da un número a cada jugador, del Elo más alto al más bajo. Si tienes que cambiar algo, "Reabrir inscripción" vuelve atrás.

"Empezar torneo..." empareja la primera ronda. En un suizo pregunta con qué color juega el número 1. Debe decidirse por sorteo, y Pallas puede hacerlo por ti con "Sortear".

En una liga pregunta cómo repartir los números, porque de ellos depende todo el calendario. Lo habitual es sortearlos, pero también pueden seguir el orden de Elo.

## Emparejar una ronda

"Emparejar la ronda siguiente" hace el emparejamiento y lo muestra. Es solo un borrador y todavía no debería verlo nadie más. Si algo está mal puedes volver atrás con "Deshacer emparejamiento".

Antes de publicar una ronda de un suizo puedes cambiarla a mano. "Intercambiar jugadores..." pone a cada uno en el sitio del otro, y "Cambiar los colores de la mesa" da la vuelta a la mesa seleccionada. Pallas te avisa si el cambio incumple una norma básica, como jugar dos veces contra el mismo rival. Cámbialo solo con un buen motivo, porque el emparejamiento calculado es el que piden las normas.

Cuando esté bien, elige "Publicar emparejamiento...". Desde ese momento ya no se puede deshacer. Para imprimirlo, usa "Exportar esta lista a PDF..." en el menú Archivo.

A veces ningún emparejamiento cumple las normas, algo que puede pasar con pocos jugadores y muchas rondas. Pallas te lo dice, y ofrece emparejar a los que van seguidos en la clasificación para que los coloques tú.

## Ausencias y retiradas

Selecciona al jugador en la lista y usa el menú Jugadores. "Bye de medio punto en la próxima ronda" da medio punto a quien lo haya pedido, y "Ausente en la próxima ronda" no da ninguno. "Juega la próxima ronda" anula los dos. Hay que apuntarlos antes de emparejar la ronda.

"Retirar del torneo" es para quien ya no va a jugar más. Si fue un error, o el jugador vuelve, usa "Reincorporar al torneo".

En una liga no hay byes. Cuando alguien se retira, sus rivales ganan sin jugar las partidas que quedan. Si se fue antes de completar la mitad de sus partidas, los resultados siguen en el cuadro pero no dan puntos a nadie.

## Resultados

Con la ronda publicada, selecciona una mesa y pulsa 1 si ganan blancas, 5 si son tablas o 0 si ganan negras. La selección pasa a la mesa siguiente, así que puedes apuntar todos los resultados sin el ratón. Las flechas mueven la selección.

Cuando alguien no se presenta, usa el menú Ronda, que tiene una opción para blancas, otra para negras y otra por si no viene ninguno. Esas partidas no cuentan para el Elo.

Con todos los resultados puestos, elige "Cerrar ronda". Después todavía puedes corregir un resultado. Pallas pide confirmación, y la corrección cambia la clasificación pero no las rondas ya emparejadas.

## Clasificación y listados

En el menú Ver están la lista de jugadores, la última ronda, la clasificación, la variación de Elo y, en una liga, el cuadro de resultados. Las teclas Re Pág y Av Pág pasan de una ronda a otra.

Dos jugadores comparten puesto cuando siguen empatados después de todos los desempates. Las bases de tu torneo dicen qué hacer en ese caso.

La variación de Elo es una estimación de lo que calculará la FIDE para cada jugador con las partidas de este torneo. La FIDE redondea la suma de todos los torneos del mes.

"Exportar esta lista a PDF..." guarda lo que hay en pantalla, listo para imprimir. "Exportar todo a Excel..." guarda todos los listados en un libro, con una hoja para cada uno.

## El informe para la FIDE

Abre "Datos para el informe FIDE..." en el menú Torneo y escribe la ciudad, la federación del torneo, los árbitros y la fecha de cada ronda. Después elige "Exportar el torneo a TRF..." en el menú Archivo. Ese es el archivo que las federaciones envían a la FIDE. Si el torneo está marcado como válido para Elo FIDE y falta algo, Pallas te dice qué es. Puedes completarlo y volver a exportar el archivo.

El sexo y la fecha de nacimiento de los jugadores también forman parte del informe. Se pueden completar con el torneo empezado, y al importar la lista de la FIDE se rellenan el sexo y el año de nacimiento.

La FIDE todavía no ha homologado Pallas, así que consulta con tu federación antes de usarlo en un torneo valedero.

## Otros programas y copias de seguridad

"Importar un torneo TRF..." abre el archivo de un torneo hecho con otro programa. Si no ha terminado, puedes seguirlo en Pallas. Cuando el archivo tiene algo que Pallas no admite, como equipos, te explica el motivo y no importa nada.

Todos tus torneos y jugadores están en un solo archivo llamado pallas.db. En Windows está en %APPDATA%\Pallas\data, en Linux en ~/.local/share/pallas y en macOS en ~/Library/Application Support/Pallas. Cierra el programa y copia ese archivo para hacer una copia de seguridad.
