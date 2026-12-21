# JeraSim

Simulador de circuitos para Android (Galaxy A54, Galaxy Tab S9 FE y cualquier ARM64 con
Android 10 o posterior). Al arrancar se elige la interfaz: **Banco de trabajo** (para quien
viene de Multisim) o **Esquema clásico** (para quien viene de LTspice). Las dos hacen lo mismo y
abren los mismos archivos.

## Qué hace hoy (fase 1: digital)

- **Circuito**: puertas, biestables D/JK/T/SR, latch, multiplexores, decodificadores, sumador,
  contador, registro, ROM y RAM, display de 7 segmentos. Simulación en vivo, reloj paso a paso o
  continuo, cronograma, tabla de verdad y cables que se enrutan solos.
- **Máquina de estados**: Moore y Mealy. Diagrama, tabla de estados, simulación de una secuencia,
  conversión entre Moore y Mealy, reducción de estados y diseño completo (códigos binario, Gray o
  uno por estado; biestables D, JK o T; ecuaciones con su mapa; circuito generado).
- **Karnaugh**: de 2 a 6 variables, con indiferencias, suma de productos o producto de sumas,
  desde casillas o desde una expresión, con los grupos explicados uno a uno.
- **Archivos** `.jsim` en la carpeta propia de la app (sin permisos), copia a Descargas/JeraSim,
  «Abrir con JeraSim» desde cualquier gestor de archivos y cable USB.

## Qué falta (fase 2: analógico)

La pestaña «Analógico» todavía no simula. Pendiente: motor tipo SPICE (punto de trabajo,
transitorio, barrido en continua, respuesta en frecuencia), editor de esquemas analógicos,
abrir `.asc` y `.cir`, importar modelos `.lib`/`.sub`, e instrumentos (osciloscopio, Bode).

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
