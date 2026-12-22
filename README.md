# JeraSim

Simulador de circuitos para Android (Galaxy A54, Galaxy Tab S9 FE y cualquier ARM64 con
Android 10 o posterior). Al arrancar se elige la interfaz: **Banco de trabajo** (para quien
viene de Multisim) o **Esquema clásico** (para quien viene de LTspice). Las dos hacen lo mismo y
abren los mismos archivos.

## Qué hace

- **Circuito**: puertas, biestables D/JK/T/SR, latch, multiplexores, decodificadores, sumador,
  contador, registro, ROM y RAM, display de 7 segmentos. Simulación en vivo, reloj paso a paso o
  continuo, cronograma con cursor, tabla de verdad y cables que se enrutan solos. Buses de 2 a
  16 bits (número, visor, sumador, comparador, multiplexor, registro, contador con carga) y
  bloques propios: un circuito guardado como pieza para usarlo dentro de otros. Generador de
  palabras y analizador lógico.
- **Máquina de estados**: Moore y Mealy. Diagrama, tabla, simulación de una secuencia, conversión
  entre ambas, reducción de estados y diseño completo hasta el circuito.
- **Karnaugh**: de 2 a 6 variables, con indiferencias y los grupos explicados uno a uno; «Montar
  circuito» lleva la función mínima a la pestaña Circuito ya montada.
- **Analógico**: esquemas con R, C, L, potenciómetro, interruptor, transformador, fuentes
  (continua, senoidal, pulsos, triangular, corriente, controladas), diodos y Zener, bipolares,
  MOSFET y operacionales, con una biblioteca de modelos (1N4148, 2N2222, BC547, TL081…). Punto
  de trabajo, transitorio con paso variable, Bode y barrido. Gráficas con cursor conjunto,
  cursores A/B, medidas y espectro. Sondas de tensión, diferencial y amperímetro.
- **Automatización**: lógica de control industrial, con dos vistas que se ejecutan en vivo
  (ciclo de scan, entradas conmutables): **escalera** (contactos NA/NC, bobinas, Set/Reset,
  temporizadores TON/TOF y contadores) y **GRAFCET** (etapas, transiciones con receptividad y
  temporización, acciones y lazos). Ejemplos de arranque de motores, estrella-triángulo y GRAFCET.
- **Micro**: un **PIC16F84A** en ensamblador sobre una **placa virtual** (interruptores en las
  entradas, LEDs en las salidas). Ensamblador del juego de instrucciones habitual con org/equ/cblock,
  CPU con W/STATUS/bancos/FSR, pila, TMR0 con preescalado, interrupción TMR0/RB0 y EEPROM de datos;
  registros en vivo y línea actual resaltada. Ejemplos de parpadeo, puertos y TMR0.
- **Instrumentos** como aparatos: generador de funciones, multímetro (V, A y ohmios, continua y
  alterna), osciloscopio de dos canales con disparo, modo XY y modo en vivo, analizador de Bode y vatímetro
  con factor de potencia.
- **Biblioteca propia**: modelos y elementos tuyos (`.model` y `.subckt`), escritos, traídos de un
  archivo `.lib` o guardados desde una pieza; valen para todos los proyectos.
- **Trifásica**: fuente de tres fases y neutro, con ejemplos de estrella equilibrada y de potencia.
- **Motor**: operacional real (offset, polarización, slew rate), temperatura, capacidades internas de diodos y transistores, fuentes controladas por
  corriente y análisis paramétrico (varias curvas, una por valor).
- **Listas de conexiones** al estilo SPICE (`.model`, `.subckt`, `.param`, `.step`, `.temp`, `K`,
  `E`, `F`, `G`, `H`, `X`), y apertura
  de esquemas `.asc` (convertidos a lista), listas `.cir` y modelos `.lib`.
- **Digital dentro del analógico**: puertas, inversor con histéresis, biestable D, contador de
  4 bits, conversores A/D y D/A y temporizador 555 en la misma hoja que resistencias y
  condensadores; y tus propios bloques digitales como una pieza más.
- **Ejemplos por asignatura** (57): siguen los temas de los Apuntes de Análisis de circuitos,
  Electrotecnia, Fundamentos de electrónica industrial, Electrónica analógica, Diseño y simulación
  electrónica, Electrónica digital y Regulación automática, con enlace a la guía de cada tema.
  Y al revés: `…/jerasim/?ejemplo=NOMBRE` abre un ejemplo en la versión web, y `docs/guias` tiene
  el recuadro «Pruébalo en JeraSim» de cada tema, listo para pegar en los Apuntes.
- **Ejercicios que se corrigen solos**: seis problemas de Análisis de circuitos y electrónica, con
  valores distintos cada vez; escribes tus resultados y la app los marca.
- **Para estudiar**: equivalente Thévenin y Norton, diagrama de fasores, potencia de cada pieza,
  distorsión armónica, pasos del cálculo del método de nudos, notas de texto en la hoja, y exportar
  la pantalla como imagen (PNG) y las curvas como datos (CSV).
- **Edición**: buscador de piezas, espejo, deshacer/rehacer, selección múltiple (tocando o con recuadro), mover en grupo,
  copiar, pegar y duplicar, y etiquetas de nudo.
- **Archivos** `.jsim` en la carpeta propia de la app (sin permisos), copia a Descargas/JeraSim,
  «Abrir con JeraSim» y cable USB.

## Qué no hace

Los `.asc` no se redibujan (pasan a lista) y solo con símbolos básicos; no abre archivos de
Multisim; los modelos son los sencillos de clase, así que de un `.model` de fabricante solo se
usan los parámetros que esos modelos tienen. Los bloques digitales que se llevan a la hoja analógica son de hasta 8 entradas y 8
salidas de un bit; los buses
digitales van de 2 a 16 bits. El manual lo detalla en su último capítulo.

## Manual

[JeraSim - Manual de uso (PDF)](docs/manual/JeraSim%20-%20Manual%20de%20uso.pdf). Se regenera con `python3 docs/manual/make_manual.py`; cada función nueva de la app se añade al manual en el mismo cambio.

## Versión web

<https://helionacon-ui.github.io/jerasim/> (la publica `.github/workflows/web.yml`; necesita Settings > Pages > Source: GitHub Actions). Usa la misma contraseña rotativa que JeraMath.

## Descargar

Cada cambio en `main` compila el APK en GitHub Actions y lo deja en
[Releases · ultima](../../releases/tag/ultima). En el móvil o la tablet, descarga el archivo que
acaba en `-android-aarch64.apk`.

## Desarrollo

    cargo test
    cargo run -p jerasim --bin jerasim-preview -- --device tab

Licencia: MIT o Apache-2.0.
