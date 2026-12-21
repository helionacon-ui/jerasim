# JeraSim

Simulador de circuitos para Android (Galaxy A54, Galaxy Tab S9 FE y cualquier ARM64 con
Android 10 o posterior). Al arrancar se elige la interfaz: **Banco de trabajo** (para quien
viene de Multisim) o **Esquema clásico** (para quien viene de LTspice). Las dos hacen lo mismo y
abren los mismos archivos.

## Qué hace

- **Circuito**: puertas, biestables D/JK/T/SR, latch, multiplexores, decodificadores, sumador,
  contador, registro, ROM y RAM, display de 7 segmentos. Simulación en vivo, reloj paso a paso o
  continuo, cronograma, tabla de verdad y cables que se enrutan solos.
- **Máquina de estados**: Moore y Mealy. Diagrama, tabla, simulación de una secuencia, conversión
  entre ambas, reducción de estados y diseño completo hasta el circuito.
- **Karnaugh**: de 2 a 6 variables, con indiferencias y los grupos explicados uno a uno.
- **Analógico**: esquemas con R, C, L, fuentes (continua, senoidal, pulsos, corriente), diodos,
  transistores bipolares y MOSFET, y operacionales. Punto de trabajo, transitorio, respuesta en
  frecuencia (Bode) y barrido en continua. También como lista de conexiones escrita
  (`R1 ent sal 1k`, `.tran 20m`).
- **Archivos** `.jsim` en la carpeta propia de la app (sin permisos), copia a Descargas/JeraSim,
  «Abrir con JeraSim» y cable USB.

## Qué no hace

No abre archivos `.asc` ni de Multisim, no trae bibliotecas de componentes comerciales ni lee
`.lib`/`.subckt`, y los modelos son los sencillos de clase. El motor es propio (análisis nodal
modificado con Newton), no un SPICE completo. El manual lo detalla en su último capítulo.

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
