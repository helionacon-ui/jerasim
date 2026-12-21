# Recuadros «Pruébalo en JeraSim» para los Apuntes

Cada archivo de esta carpeta es el recuadro de **una página** de los Apuntes, con un enlace a
cada ejemplo de JeraSim que sigue ese tema. La ruta dice dónde va:

    docs/guias/<repositorio de la asignatura>/<página del tema>

Por ejemplo, `Electr-nica-Anal-gica/tema-11.html` es el recuadro que se pega al final de
`tema-11.html` del repositorio `Electr-nica-Anal-gica`.

## Cómo se usan

1. Abre la página del tema en el repositorio de la asignatura.
2. Pega el contenido del archivo de aquí justo antes de `</main>` (o al final del contenido).
3. Publica. Cada enlace abre la versión web de JeraSim con ese ejemplo ya cargado:
   `https://helionacon-ui.github.io/jerasim/?ejemplo=NOMBRE`.

El recuadro lleva su estilo dentro (borde azul #1f4fd1), así que no hay que tocar el CSS.

## Cómo se actualizan

Se generan solos a partir de los ejemplos de la app:

    cargo run -p jerasim-engine --example recuadros

Una prueba (`the_boxes_for_the_guides_are_up_to_date`) falla si se añade o se cambia el nombre
de un ejemplo y no se regeneran.
