#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Builds docs/manual/JeraSim - Manual de uso.pdf. Needs reportlab and the DejaVu fonts.
The pictures in docs/manual/img are the app itself (jerasim-preview with JERASIM_SKIN,
JERASIM_EXAMPLE and JERASIM_SUB). Run from the repository root: python3 docs/manual/make_manual.py
Whenever a part, a page or a button is added to the app, add it here in the same change."""
import os
from reportlab.lib.pagesizes import A4
from reportlab.lib.units import mm
from reportlab.lib import colors
from reportlab.lib.styles import ParagraphStyle
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.platypus import BaseDocTemplate, PageTemplate, Frame, Paragraph, Spacer, PageBreak, Table, TableStyle, Image, KeepTogether, NextPageTemplate
from reportlab.platypus.tableofcontents import TableOfContents

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
FONTS = "/usr/share/fonts/truetype/dejavu/"
for name, file in [("Sans", "DejaVuSans.ttf"), ("Sans-Bold", "DejaVuSans-Bold.ttf"), ("Sans-Oblique", "DejaVuSans-Oblique.ttf"), ("Mono", "DejaVuSansMono.ttf")]:
    pdfmetrics.registerFont(TTFont(name, FONTS + file))
pdfmetrics.registerFontFamily("Sans", normal="Sans", bold="Sans-Bold", italic="Sans-Oblique", boldItalic="Sans-Bold")

BLUE, DEEP = colors.HexColor("#1f4fd1"), colors.HexColor("#1638a0")
TINT, RULE = colors.HexColor("#eef2fb"), colors.HexColor("#c9d3ec")
INK, DIM = colors.HexColor("#1c2333"), colors.HexColor("#5b6478")

body = ParagraphStyle("body", fontName="Sans", fontSize=9.8, leading=14, textColor=INK, spaceAfter=5)
small = ParagraphStyle("small", parent=body, fontSize=8.4, leading=11.4, textColor=DIM)
h1 = ParagraphStyle("h1", fontName="Sans-Bold", fontSize=19, leading=23, textColor=BLUE, spaceAfter=9)
h2 = ParagraphStyle("h2", fontName="Sans-Bold", fontSize=12.5, leading=16, textColor=DEEP, spaceBefore=10, spaceAfter=5, keepWithNext=1)
cell = ParagraphStyle("cell", parent=body, fontSize=8.8, leading=11.8, spaceAfter=0)
head_cell = ParagraphStyle("head_cell", fontName="Sans-Bold", fontSize=8.8, leading=11, textColor=colors.white)
step = ParagraphStyle("step", parent=body, leftIndent=16, bulletIndent=0, spaceAfter=3)
note = ParagraphStyle("note", parent=body, backColor=TINT, borderColor=RULE, borderWidth=0.6, borderPadding=6, spaceBefore=6, spaceAfter=10)
toc1 = ParagraphStyle("toc1", fontName="Sans-Bold", fontSize=10.5, leading=18, textColor=INK)
toc2 = ParagraphStyle("toc2", fontName="Sans", fontSize=9.2, leading=13.5, leftIndent=14, textColor=DIM)
W = A4[0] - 36 * mm
story = []


def P(t, s=body):
    story.append(Paragraph(t, s))


def H1(t):
    story.append(PageBreak())
    P(t, h1)


def H2(t):
    P(t, h2)


def steps(items):
    for i, t in enumerate(items, 1):
        story.append(Paragraph(t, step, bulletText=f"{i}."))
    story.append(Spacer(1, 4))


def table(rows, widths):
    data = [[Paragraph(c, head_cell) for c in rows[0]]] + [[Paragraph(c, cell) for c in r] for r in rows[1:]]
    t = Table(data, colWidths=[w * W for w in widths], repeatRows=1)
    t.setStyle(TableStyle([("BACKGROUND", (0, 0), (-1, 0), BLUE), ("ROWBACKGROUNDS", (0, 1), (-1, -1), [colors.white, TINT]), ("GRID", (0, 0), (-1, -1), 0.4, RULE),
                           ("VALIGN", (0, 0), (-1, -1), "TOP"), ("TOPPADDING", (0, 0), (-1, -1), 4), ("BOTTOMPADDING", (0, 0), (-1, -1), 4)]))
    story.append(t)
    story.append(Spacer(1, 8))


def pic(name, caption, width=1.0):
    path = os.path.join(HERE, "img", name + ".png")
    from reportlab.lib.utils import ImageReader
    iw, ih = ImageReader(path).getSize()
    w = W * width
    img = Image(path, width=w, height=w * ih / iw)
    t = Table([[img]], colWidths=[w + 4])
    t.setStyle(TableStyle([("BOX", (0, 0), (-1, -1), 0.6, RULE), ("LEFTPADDING", (0, 0), (-1, -1), 2), ("RIGHTPADDING", (0, 0), (-1, -1), 2), ("TOPPADDING", (0, 0), (-1, -1), 2), ("BOTTOMPADDING", (0, 0), (-1, -1), 2)]))
    story.append(KeepTogether([t, Paragraph(caption, small), Spacer(1, 6)]))


class Doc(BaseDocTemplate):
    def afterFlowable(self, f):
        if isinstance(f, Paragraph) and f.style.name in ("h1", "h2"):
            self.notify("TOCEntry", (0 if f.style.name == "h1" else 1, f.getPlainText(), self.page))


def cover(c, doc):
    w, h = A4
    c.setFillColor(BLUE)
    c.rect(0, 0, w, h, fill=1, stroke=0)
    c.drawImage(os.path.join(ROOT, "assets", "icon-1024.png"), w / 2 - 55 * mm, h - 150 * mm, 110 * mm, 110 * mm)
    c.setFillColor(colors.white)
    c.setFont("Sans-Bold", 40)
    c.drawCentredString(w / 2, h - 175 * mm, "JeraSim")
    c.setFont("Sans", 15)
    c.drawCentredString(w / 2, h - 187 * mm, "Manual de uso")
    c.setFont("Sans", 10.5)
    c.drawCentredString(w / 2, h - 200 * mm, "Circuitos lógicos · Karnaugh · Analógica · Automatización · PIC16F84A")
    c.drawCentredString(w / 2, 22 * mm, "Versión 2.2 · con automatización y microcontrolador")


def page(c, doc):
    w, h = A4
    c.setStrokeColor(RULE)
    c.line(18 * mm, h - 14 * mm, w - 18 * mm, h - 14 * mm)
    c.setFont("Sans", 8)
    c.setFillColor(DIM)
    c.drawString(18 * mm, h - 11.5 * mm, "JeraSim · Manual de uso")
    c.drawRightString(w - 18 * mm, 10 * mm, str(doc.page))


# ---------------------------------------------------------------- contents
story += [NextPageTemplate("page"), PageBreak()]
P("Contenido", ParagraphStyle("toc_title", parent=h1))
toc = TableOfContents()
toc.levelStyles = [toc1, toc2]
story.append(toc)

H1("1. Empezar")
H2("Instalar")
steps(["En el móvil o la tablet abre <b>github.com/helionacon-ui/jerasim</b>, entra en <b>Releases</b> y luego en <b>ultima</b>.",
       "Descarga el archivo que acaba en <b>-android-aarch64.apk</b> y ábrelo.",
       "Si Android pregunta, permite instalar desde el navegador. Las versiones nuevas se instalan encima sin perder tus proyectos."])
H2("Versión web (iPhone, iPad, PC)")
P("La misma app funciona en el navegador, sin instalar nada: <b>helionacon-ui.github.io/jerasim</b>. Pide la misma contraseña que JeraMath y los Apuntes; si ya la metiste en cualquiera de ellos en ese navegador, entra directamente. En iPhone y iPad se puede añadir a la pantalla de inicio desde Compartir.")
H2("Elegir la interfaz")
P("Al arrancar, JeraSim pregunta con qué interfaz quieres trabajar. Las dos hacen lo mismo y abren los mismos archivos; solo cambia el aspecto y dónde están las cosas.")
pic("elegir", "La primera pantalla. Marca «Recordar mi elección» para que no vuelva a preguntar.", 0.8)
table([["Interfaz", "Para quien viene de", "Cómo es"],
       ["Banco de trabajo", "Multisim", "Hoja blanca con puntos, componentes por familias a la izquierda (en tablet), cables rojos que pasan a verde cuando valen 1."],
       ["Esquema clásico", "LTspice", "Una sola barra arriba, hoja gris con rejilla, dibujo en azul oscuro y cables que pasan a rojo cuando valen 1."]], [0.2, 0.2, 0.6])
P("Para cambiar de interfaz más tarde pulsa el botón <b>Interfaz</b> de la barra superior.")
H2("Las seis pestañas")
table([["Pestaña", "Para qué"],
       ["Circuito", "Montar y simular circuitos con puertas, biestables, bloques y memorias."],
       ["Máquina de estados", "Dibujar un autómata de Moore o de Mealy, simularlo y diseñarlo hasta el circuito."],
       ["Karnaugh", "Simplificar funciones de 2 a 6 variables, con los grupos explicados."],
       ["Analógico", "Dibujar circuitos con resistencias, condensadores, fuentes, diodos, transistores y operacionales, y simularlos."],
       ["Automatización", "Montar y ejecutar lógica de control: diagrama de contactos (escalera) y GRAFCET."],
       ["Micro", "Un PIC16F84A en ensamblador sobre una placa virtual (interruptores y LEDs)."]], [0.25, 0.75])
P("En el móvil la barra se compacta: <b>Nuevo, Abrir, Guardar, Guardar como</b> y <b>Ejemplos</b> están dentro del botón <b>Archivo</b>.")
pic("movil", "La misma app en un móvil (Galaxy A54).", 0.3)

H1("2. Circuito")
pic("circuito", "Un contador síncrono de 2 bits con biestables T en la interfaz Banco de trabajo.")
H2("Montar un circuito")
steps(["Pulsa un componente de la lista (en móvil, antes <b>+ Componente</b>): aparece en el centro de la hoja.",
       "Arrástralo a su sitio. Se coloca solo sobre la rejilla.",
       "Para unir dos piezas toca una <b>salida</b> (punto a la derecha de la pieza) y después una <b>entrada</b> (punto a la izquierda). También puedes arrastrar de una a otra.",
       "Para quitar un cable toca la entrada a la que llega.",
       "Toca una pieza para seleccionarla: abajo salen su nombre y sus opciones (número de entradas de una puerta, periodo de un reloj, contenido de una memoria) y el botón <b>Borrar</b>."])
P("<b>Los cables se trazan solos.</b> Van en tramos horizontales y verticales rodeando las piezas, salen por la derecha de la salida y entran por la izquierda de la entrada. Los que vienen de la misma salida comparten camino y se separan en un punto gordo (un nudo); los de salidas distintas pueden cruzarse, pero nunca van uno encima de otro. Un cruce sin punto no es una conexión.", note)
P("Con dos dedos se acerca y aleja la hoja; arrastrando el fondo se mueve. <b>Encajar</b> lo centra todo.")
H2("Simular")
table([["Botón", "Qué hace"],
       ["(tocar un interruptor)", "Lo cambia entre 0 y 1. El circuito responde al instante."],
       ["Paso", "Avanza medio periodo de reloj: dos pasos son un ciclo completo. Los biestables cambian en el flanco de subida."],
       ["Reloj", "Deja correr el reloj a la velocidad del deslizador (pasos por segundo). Vuelve a pulsar para parar."],
       ["Reiniciar", "Pone a 0 biestables, contadores y registros, devuelve las RAM a su contenido inicial y borra el cronograma."],
       ["Cronograma", "Muestra u oculta las señales en el tiempo: relojes, interruptores, LED, números y visores. Un bus se dibuja como una banda con su valor escrito. Pasa el dedo por encima: una línea vertical lee todas las señales en ese instante."],
       ["Guardar como bloque", "Convierte el circuito en una pieza para usar dentro de otros (apartado «Tus propios bloques»)."],
       ["Tabla de verdad", "Prueba todas las combinaciones de los interruptores y apunta cada LED. Solo para circuitos sin biestables ni reloj. Desde ella, un botón lleva cada salida a Karnaugh."]], [0.27, 0.73])
P("Si aparece el aviso <b>«No se estabiliza»</b> hay un lazo de puertas que oscila (por ejemplo, un número impar de inversores en anillo).")
H2("Componentes")
table([["Familia", "Piezas", "Notas"],
       ["Entradas y salidas", "Interruptor, Reloj, Constante 0, Constante 1, LED, Display de 7 segmentos", "El display recibe un número de 4 bits (8, 4, 2, 1) y lo muestra en hexadecimal."],
       ["Puertas", "NOT, Buffer, AND, OR, NAND, NOR, XOR, XNOR", "De 2 a 8 entradas (botones − y + al seleccionarla). Una entrada sin cable no cuenta."],
       ["Biestables", "D, JK, T, SR y Latch D", "Activos por flanco de subida, con salidas Q y Q'. El latch es transparente mientras EN vale 1."],
       ["Bloques", "Multiplexor 2:1 y 4:1, Decodificador 2:4 y 3:8, Sumador de 4 bits, Contador de 4 bits, Registro de 4 bits, Registro de desplazamiento, Contador arriba/abajo", "El contador tiene EN (si no se conecta, cuenta siempre) y CLR síncrono. El registro de desplazamiento mete el bit de entrada en cada flanco. El contador arriba/abajo sube con UP a 1 (o sin cable) y baja con UP a 0."],
       ["Buses", "Número, Visor, Unir bits, Separar bits, Sumador, Comparador, Multiplexor, Registro y Contador con carga, de 4 u 8 bits", "Ver el apartado «Buses»."],
       ["Mis bloques", "Los circuitos que has guardado como bloque", "Aparece cuando hay al menos uno."],
       ["Memorias", "ROM 4×4 y 16×8, RAM 4×4 y 16×4", "Ver el apartado siguiente."]], [0.2, 0.42, 0.38])
H2("Buses")
pic("buses", "Un acumulador: en cada flanco el registro guarda lo que tenía más 3. Los cables gruesos son buses de 4 bits; abajo, el cronograma con los valores.", 0.85)
P("Un <b>bus</b> es un cable grueso que lleva un número entero (de 2 a 16 bits) en lugar de un solo bit. Así un sumador de 8 bits son tres cables y no veinticuatro.")
table([["Pieza", "Qué hace"],
       ["Número", "Una entrada con un número. Selecciónala y escribe el valor en decimal, o cámbialo con los botones − y +."],
       ["Visor", "Enseña el valor del bus en hexadecimal y en decimal."],
       ["Unir bits / Separar bits", "Pasan de cables sueltos a bus y al revés. El primer terminal es el bit de más peso."],
       ["Sumador", "S = A + B + Cin, con acarreo de salida Cout."],
       ["Comparador", "Tres salidas de un bit: A mayor, A igual y A menor que B."],
       ["Multiplexor", "Deja pasar el bus A (S = 0) o el B (S = 1)."],
       ["Registro", "Guarda D en el flanco de subida si EN vale 1 (o no tiene cable)."],
       ["Contador con carga", "En cada flanco, por este orden de prioridad: CLR lo pone a 0, LOAD carga D, y si EN vale 1 cuenta hacia arriba (UP a 1 o sin cable) o hacia abajo (UP a 0)."]], [0.27, 0.73])
P("Las piezas de bus se colocan de 4 u 8 bits. Al seleccionar una, <b>Bits − +</b> la deja en cualquier ancho de 2 a 16; los cables que ya no casan de ancho se quitan solos.")
P("Solo se pueden unir terminales del mismo ancho: si intentas llevar un bus de 4 bits a una entrada de 1 bit, la app no hace el cable y te dice los dos anchos. Para pasar de uno a otro usa «Unir bits» o «Separar bits».", note)
H2("Tus propios bloques")
pic("bloques", "Un sumador de 2 bits hecho con dos bloques «Sumador completo», en la interfaz Esquema clásico.", 0.85)
steps(["Monta el circuito y pon nombre a sus interruptores (serán las <b>entradas</b> del bloque) y a sus LED y visores (serán las <b>salidas</b>). Guarda el proyecto con el nombre que quieras para el bloque.",
       "Pulsa <b>Guardar como bloque</b>. Un aviso dice cuántas entradas y salidas tiene.",
       "En Componentes aparece la familia <b>Mis bloques</b>. Añádelo las veces que quieras: es una caja con los nombres de sus terminales.",
       "Borra o cambia el circuito de la hoja y monta el nuevo con tus bloques. Cada bloque que pones lleva su copia del circuito, así que cambiar luego el original no cambia los que ya están puestos."])
P("En «Mis bloques», <b>Gestionar</b> deja abrir el circuito de un bloque en la hoja (para verlo o retocarlo y volver a guardarlo) o borrarlo de la lista.")
P("Un bloque puede tener biestables y reloj dentro (cada copia recuerda su estado) y puede llevar otros bloques dentro, hasta seis niveles. Los bloques se guardan con el proyecto .jsim.", note)
H2("Generador de palabras y analizador lógico")
pic("analizador", "El generador saca 1, 2, 4, 8, 4, 2 y vuelta a empezar; el analizador dibuja cada bit en el cronograma.", 0.85)
P("Están en la familia <b>Instrumentos</b> de la pestaña Circuito.")
steps(["<b>Generador de palabras</b>: en cada flanco de subida de CLK saca la palabra siguiente por su bus W. «Editar contenido» deja escribir hasta 16 palabras y «Palabras» dice cuántas se usan antes de volver a la primera. Sirve para dar a un circuito una secuencia de entradas de prueba.",
       "<b>Analizador lógico</b>: tiene 8 canales de un bit. Cada canal con cable sale como una línea del cronograma, con el nombre del analizador y su número (L0, L1…). Para ver un bus, pásalo antes por «Separar bits»."])
H2("Memorias")
pic("memoria", "Una ROM con la tabla de cuadrados: la dirección 3 da 9 en el display.", 0.8)
steps(["<b>ROM</b>: selecciónala y pulsa <b>Editar contenido</b>. Escribe una palabra por dirección; al lado se ve en binario.",
       "<b>RAM</b>: lee siempre la dirección A por las salidas DO. Escribe el dato DI en el flanco de subida de CLK si WE vale 1.",
       "En «Editar contenido» de una RAM, la columna <b>Ahora</b> enseña lo que guarda en este momento de la simulación."])

H1("3. Máquina de estados")
P("Sirve para los ejercicios de autómatas de Moore y de Mealy: del enunciado al diagrama, la tabla, la simulación y el circuito. Arriba se elige <b>Moore</b> o <b>Mealy</b> y se escriben los nombres de las entradas y de las salidas, separados por espacios.")
pic("estados", "El detector de la secuencia 101 como máquina de Mealy. Cada flecha lleva entrada/salida.")
H2("Dibujar el diagrama")
steps(["<b>+ Estado</b> añade un círculo. Arrástralo donde quieras.",
       "Tócalo para cambiar su nombre. En Moore, también su salida (un dígito por cada salida).",
       "<b>Nueva transición desde aquí</b> y después toca el estado de destino (el mismo estado para un lazo).",
       "Toca la etiqueta de una flecha para escribir su entrada y, en Mealy, su salida. Un guion <b>-</b> vale por 0 y por 1.",
       "<b>Inicial</b> marca el estado de arranque (lleva una flecha que entra desde la izquierda)."])
P("Pulsar <b>Moore</b> o <b>Mealy</b> con una máquina ya dibujada la <b>convierte</b> al otro tipo. <b>Reducir estados</b> une los estados equivalentes.", note)
H2("Tabla")
pic("tabla", "La tabla de estados y la comprobación de que no falta ninguna transición.", 0.85)
H2("Simular")
P("Escribe la secuencia de entrada, un valor por flanco de reloj. Con dos entradas, cada paso son dos dígitos (10 01 11).")
pic("simular", "Cada fila es un flanco: estado, entrada, salida y estado siguiente.", 0.85)
P("En <b>Moore</b> la salida de cada fila es la del estado en que está la máquina antes del flanco; en <b>Mealy</b>, la de la transición. Por eso el detector de Moore da el 1 un flanco más tarde que el de Mealy.")
H2("Diseño")
pic("diseno", "Códigos, ecuaciones de los biestables y el mapa de Karnaugh de cada una.")
steps(["Elige los <b>códigos</b>: binario, Gray o uno por estado.",
       "Elige los <b>biestables</b>: D, JK o T.",
       "Se calculan las ecuaciones de cada entrada de biestable y de cada salida, ya simplificadas, cada una con su mapa y sus grupos. Los códigos que no usa ningún estado se aprovechan como indiferencias (X).",
       "<b>Generar el circuito y simularlo</b> monta el circuito en la pestaña Circuito. Mueve el interruptor de entrada y pulsa <b>Paso</b> dos veces por cada flanco."])
pic("clasico", "El circuito generado para el detector de Mealy, en la interfaz Esquema clásico.", 0.85)

H1("4. Karnaugh")
pic("karnaugh", "El segmento «a» de un display BCD, con indiferencias en las combinaciones 10 a 15.", 0.85)
steps(["Elige el número de variables (de 2 a 6) y, si quieres, sus nombres. Con 5 y 6 variables salen 2 y 4 mapas, uno por cada valor de las primeras variables.",
       "Toca cada casilla para cambiarla: 0, 1, X (indiferente). El número pequeño es el minterm.",
       "O escribe la función y pulsa <b>Rellenar el mapa</b>.",
       "Debajo aparecen la función mínima, la forma canónica y los grupos uno a uno, con su color, sus casillas y el término que da cada uno.",
       "<b>Agrupar ceros</b> da el producto de sumas en vez de la suma de productos."])
pic("kmap_circuito", "«Montar circuito» con la función del mapa anterior: B'D' + C + BD + A, con sus inversores, sus puertas y el LED.", 0.85)
P("<b>Montar circuito</b>, junto a la función, la lleva a la pestaña Circuito ya montada en dos niveles: un interruptor por variable, un inversor por cada variable negada, una puerta por grupo y otra que los une. Con «Agrupar ceros» monta el producto de sumas. «Tabla de verdad» en esa pestaña comprueba que da lo mismo que el mapa, y «Deshacer» devuelve lo que había.")
table([["Operación", "Se escribe", "Ejemplo"],
       ["Negación", "A'   o   !A", "A'B"],
       ["Producto (AND)", "AB   o   A·B   o   A*B", "AB'C"],
       ["Suma (OR)", "A + B", "A + BC"],
       ["O exclusiva (XOR)", "A ^ B", "C(A ^ D)"],
       ["Paréntesis", "( )", "(A + B)'"]], [0.3, 0.4, 0.3])
P("Los nombres son una letra, con dígitos si hace falta: <b>Q1Q0'</b> son dos variables, Q1 y Q0.", small)

H1("5. Analógico")
P("Para circuitos con resistencias, condensadores, bobinas, fuentes, diodos, transistores y amplificadores operacionales. Tiene dos formas de trabajar: el <b>Esquema</b>, dibujando, y la <b>Lista de conexiones</b>, escribiendo.")
pic("an_amp", "Un amplificador en emisor común: 10 mV de entrada (azul) y la salida amplificada e invertida (naranja).")
H2("Dibujar el esquema")
steps(["Pulsa una pieza de la lista (en móvil, antes <b>+ Componente</b>) y arrástrala a su sitio. Cada una muestra su símbolo con el nombre debajo.",
       "Si no la encuentras, escribe parte de su nombre en <b>Buscar pieza</b>, arriba de la lista: «555», «zener», «sonda»… (también en la pestaña Circuito).",
       "Tócala para seleccionarla: abajo se cambian su nombre y sus valores, se gira con <b>Girar</b>, se le da la vuelta con <b>Espejo</b> (izquierda por derecha) y se borra.",
       "Para unir, toca un terminal y luego otro (o arrastra de uno a otro). Los cables se trazan solos; un punto gordo es una unión.",
       "Para quitar los cables de un terminal, tócalo dos veces. <b>Quitar cables</b> quita todos los de la pieza.",
       "Pon siempre una <b>Tierra</b> unida al circuito: es el punto de 0 V. Sin ella no se puede simular.",
       "Pon una <b>Sonda de tensión</b> en cada punto que quieras medir y dale nombre (ent, sal). Sin sondas se miden todos los nudos."])
P("Los valores se escriben como en clase: <b>4.7k</b>, <b>100n</b>, <b>2.2u</b>, <b>10m</b>, <b>1Meg</b>. Cuidado: <b>m</b> es mili y <b>M</b> o <b>Meg</b> es mega.", note)
H2("Varias piezas a la vez")
steps(["Activa <b>Seleccionar varios</b> (abajo a la izquierda).",
       "Toca las piezas que quieras, o arrastra el dedo por la hoja para rodearlas con un recuadro.",
       "Arrastra una de ellas y se mueven todas, con sus cables.",
       "Abajo aparecen <b>Copiar</b>, <b>Duplicar</b>, <b>Quitar cables</b> y <b>Borrar</b> para el grupo. Lo copiado se pega con <b>Pegar</b>, también en otro proyecto.",
       "Vuelve a tocar <b>Seleccionar varios</b> para seguir trabajando pieza a pieza (con él activo, arrastrar la hoja no la mueve)."])
P("Funciona igual en la pestaña Circuito. Una <b>Etiqueta de nudo</b> da nombre a un punto: todas las etiquetas con el mismo nombre son el mismo nudo, sin cable entre ellas (por ejemplo «vcc» en varios sitios).", note)
H2("Piezas")
table([["Familia", "Piezas", "Valores"],
       ["Básicos", "Tierra, Etiqueta de nudo, Resistencia, Condensador, Bobina, Potenciómetro, Interruptor, Transformador", "Potenciómetro: resistencia total y posición del cursor en %. Interruptor: botón «Abrir / cerrar». Transformador: inductancia de cada devanado (la relación de tensiones es la raíz de su cociente) y acoplamiento."],
       ["Fuentes", "Tensión continua, Senoidal, Pulsos, Triangular, Corriente", "Senoidal y triangular: amplitud, frecuencia y continua. Pulsos: nivel bajo, nivel alto, periodo, ancho y flancos. Con ellas se hace de generador de funciones."],
       ["Fuentes controladas", "De tensión y de corriente, controladas por tensión o por corriente", "Los terminales de la izquierda miden; los de la derecha entregan. En las controladas por corriente, la corriente que se mide es la que pasa de c+ a c− (se ponen en serie, como un amperímetro)."],
       ["Diodos", "Diodo, Zener, LED", "Is, n y tensión de ruptura (Vz en el Zener)."],
       ["Transistores y amplificadores", "NPN, PNP, MOSFET de canal N y P, Amplificador operacional", "Bipolar: beta, Is y beta inversa. MOSFET: Kp, Vt y lambda. Operacional: ganancia, saturación y producto ganancia por ancho de banda (GBW)."],
       ["Medida", "Sonda de tensión, Sonda diferencial, Amperímetro", "La sonda mide respecto a tierra; la diferencial, entre sus dos terminales (+ y −). El amperímetro va en serie."]], [0.2, 0.34, 0.46])
H2("Instrumentos")
pic("an_osciloscopio", "El banco del laboratorio: un generador con onda cuadrada, un filtro RC y el osciloscopio con la entrada (A) y la salida (B).", 0.9)
P("Además de las sondas hay cinco <b>aparatos</b> (familia «Instrumentos»). Se colocan y se cablean como cualquier pieza, y enseñan su lectura en su propia pantalla al simular.")
table([["Aparato", "Cómo se conecta", "Qué da"],
       ["Generador de funciones", "Terminales + y −, como una fuente.", "Seno, cuadrada o triangular (botones al seleccionarlo), con amplitud, frecuencia, continua y, en la cuadrada, ciclo de trabajo."],
       ["Multímetro", "En paralelo para tensión; en serie para corriente; él solo sobre la red (sin fuentes) para ohmios.", "Un número en su pantalla. Modos: V continua, V alterna, A continua, A alterna y Ohmios."],
       ["Osciloscopio", "Canales A y B, cada uno a un punto; miden respecto a tierra.", "Su pantalla, con «Ver pantalla»."],
       ["Analizador de Bode", "«ent» a la entrada del circuito y «sal» a la salida.", "En el análisis de Frecuencia, la curva salida/entrada en dB y en grados, valga lo que valga la fuente."],
       ["Vatímetro", "I+ e I− en serie con la carga; V+ y V− en paralelo con ella.", "Potencia media en vatios y, encima, la potencia aparente S y el factor de potencia."]], [0.2, 0.38, 0.42])
H2("El osciloscopio")
steps(["Une A (y B si quieres) a los puntos que quieres ver, selecciona el osciloscopio y pulsa <b>Ver pantalla</b>.",
       "Pulsa <b>Simular en el tiempo</b> en su ventana (hace un análisis Transitorio con el tiempo «hasta» de la barra).",
       "<b>Tiempo/div</b>, <b>A</b> y <b>B</b> son los mandos: − y + los mueven en pasos 1, 2, 5, 10; «auto» ajusta la escala a la señal. La pantalla tiene 10 divisiones de ancho y 8 de alto, con el cero en la línea central.",
       "<b>Disparo</b>: la imagen empieza donde el canal A cruza el nivel elegido, subiendo o bajando (el triángulo de la izquierda marca el nivel). Con «no» empieza en el instante cero.",
       "<b>XY</b>: el canal A mueve el punto en horizontal y el B en vertical (figuras de Lissajous, curvas características).",
       "<b>En vivo</b>: con este botón marcado, la app vuelve a simular sola cada vez que cambias algo del circuito (un valor, un interruptor, la forma del generador, el mando de un potenciómetro) y la pantalla lo sigue. Al seleccionar un potenciómetro aparece su mando deslizante."])
P("Bajo la pantalla, cada canal dice su escala, el valor pico a pico, la media y la frecuencia. La ventana se puede mover y cerrar; la gráfica normal sigue debajo con sus cursores.", note)
H2("Multímetro y vatímetro")
pic("an_vatimetro", "230 V eficaces sobre 100 Ω en serie con una bobina de 100 Ω de reactancia: 264,5 W, 374 VA y factor de potencia 0,707. El multímetro, en V alterna, mide la bobina.", 0.9)
P("En <b>Punto de trabajo</b> leen el valor de continua. En <b>Transitorio</b> leen la <b>segunda mitad</b> de lo simulado, para dejar pasar el arranque, y en periodos enteros si la señal se repite: «continua» es la media y «alterna» el valor eficaz de lo que queda al quitarla. Simula por tanto varios periodos (en el ejemplo, 200 ms para 50 Hz). En Frecuencia y Barrido no dan lectura.")
P("El modo <b>Ohmios</b> inyecta 1 mA y mide la tensión que aparece: úsalo con el circuito sin fuentes, como un óhmetro de verdad. En una red con diodos o transistores el resultado depende de esa corriente de prueba.", note)
H2("Pasos del cálculo")
pic("an_pasos", "El método de nudos escrito: una ecuación por nudo, la de la fuente y la solución.", 0.9)
P("En el resultado de <b>Punto de trabajo</b>, el botón <b>Pasos del cálculo</b> escribe el sistema de ecuaciones que resuelve la app, para compararlo con el tuyo: una línea por nudo (suma de conductancias propias por su tensión, menos las compartidas por las de los nudos vecinos, igual a la corriente que entra), una línea por cada fuente de tensión y la solución. Las conductancias van en mS y las corrientes en mA.")
P("Solo se escriben para circuitos de resistencias y fuentes de continua (también las controladas), de hasta 8 incógnitas. Pon nombre a los nudos con sondas o etiquetas para que las ecuaciones se lean bien.", note)
H2("Trifásica")
pic("an_trifasica", "Tres fases de 230 V sobre una estrella equilibrada de 100 Ω: 398 V entre líneas y ninguna corriente por el neutro.", 0.9)
P("La <b>Fuente trifásica</b> (familia Fuentes) da las fases R, S y T, cada una un tercio de periodo después de la anterior, y el neutro N. Se le pone la tensión de fase eficaz (230 V) y la frecuencia. Entre dos fases hay raíz de 3 veces más: mídelo con un multímetro en V alterna. Un vatímetro en una fase da la potencia de esa fase; en una carga equilibrada, la total es el triple.")
P("La fuente senoidal tiene además un parámetro <b>Fase</b> en grados, para desfasar una fuente respecto a otra. Las cargas en triángulo se montan uniendo las resistencias de fase a fase.", note)
H2("Thévenin y Norton")
pic("an_thevenin", "Un puente visto desde sus dos puntos medios: 4,167 V detrás de 1,417 kΩ, o 2,941 mA con esa resistencia en paralelo.", 0.9)
steps(["Pon una <b>sonda diferencial</b> entre los dos puntos desde los que quieres ver el circuito.",
       "Selecciónala y pulsa <b>Thévenin</b>.",
       "La ventana da los tres pasos: la tensión en vacío (Vth), la resistencia (Rth, que la app halla inyectando 1 mA y viendo cuánto cambia la tensión) y la corriente de Norton (In = Vth / Rth)."])
P("Es en continua. La sonda no carga el circuito: si quieres el equivalente que ve una carga, quita la carga antes. En un circuito con diodos o transistores el resultado vale solo alrededor de su punto de trabajo, y la ventana lo avisa.", note)
H2("Potencias")
P("El resultado de <b>Punto de trabajo</b> incluye la potencia de cada resistencia y diodo (lo que disipa) y de cada fuente de tensión (lo que entrega): P(R1), P(V1)… La suma de lo que entregan las fuentes es la suma de lo que se disipa.")
H2("Fasores")
pic("an_fasores", "Un RLC serie a 100 Hz: la salida es casi cero y adelanta 90° a la fuente.", 0.9)
P("En el análisis de <b>Frecuencia</b>, el botón <b>Fasores</b> dibuja cada señal como una flecha, con su módulo y su ángulo respecto a la fuente (que vale 1 con ángulo 0°), y la escribe también en forma binómica. Arrastra el dedo por el Bode para cambiar de frecuencia: las flechas giran y cambian de largo.")
H2("Texto en la hoja")
P("La pieza <b>Texto</b> (familia Básicos) es una nota: selecciónala y escribe en su casilla. No tiene terminales ni cambia el circuito. Sirve para poner el enunciado, un título o el resultado esperado junto al esquema.")
P("También la hay en la pestaña Circuito, en «Entradas y salidas».")
H2("Opciones: temperatura y paramétrico")
pic("an_parametrico", "El mismo filtro RC con tres condensadores (100 n, 220 n y 470 n): una curva por valor.", 0.85)
P("El botón <b>Opciones</b> de la barra (lleva un punto cuando hay algo puesto) tiene dos cosas:")
steps(["<b>Temperatura (°C)</b>. Los modelos están dados a 27 °C. Al cambiarla cambian la tensión térmica y la corriente de saturación de diodos y bipolares (un diodo cae unos 2 mV menos por grado) y la movilidad y el umbral de los MOSFET.",
       "<b>Paramétrico</b>. Escribe el nombre de una pieza (R1, C1, V1…) y los valores a probar separados por espacios. Al simular se repite el análisis con cada valor del primer parámetro de esa pieza y todas las curvas salen juntas, con el valor entre corchetes. Hasta 12 valores. Bórralo para volver al análisis normal."])
P("<b>Operacional real.</b> El amplificador operacional tiene tres parámetros más: tensión de <b>offset</b> (aparece a la salida multiplicada por la ganancia del montaje), <b>corriente de polarización</b> (la que entra por cada entrada: con resistencias grandes desplaza la salida) y <b>slew rate</b> (lo más rápido que puede cambiar la salida, en V/s: 0,5 V/µs son 500k). Valen 0 en el ideal; los modelos LM741, TL081, LM358 y NE5532 los traen con valores típicos.", note)
P("En la tabla de <b>Medidas</b> de un transitorio hay una columna <b>Distorsión</b>: la distorsión armónica total de cada señal periódica (armónicos 2 a 20 sobre el fundamental).", note)
P("<b>Capacidades internas.</b> Diodos, bipolares y MOSFET tienen ahora sus capacidades (de unión, Cbe y Cbc, Cgs y Cgd). Valen 0 si no las pones; al elegir un modelo de la biblioteca se rellenan con valores aproximados. Son las que hacen caer la ganancia de un amplificador a alta frecuencia. Se tratan como condensadores de valor fijo.", note)
H2("Digital dentro del analógico")
pic("an_555", "Un 555 como oscilador: la salida (azul) y el condensador (naranja), que sube y baja entre 1/3 y 2/3 de la alimentación.", 0.9)
P("La familia <b>«Digital (mixto)»</b> son piezas digitales que se ponen en la hoja analógica y se cablean con resistencias, condensadores y fuentes. Leen la tensión de sus entradas como 0 o 1 y sacan 0 V o la «Tensión del 1» (5 V si no la cambias).")
table([["Pieza", "Terminales", "Qué hace"],
       ["Puertas NOT, AND, OR, NAND, NOR, XOR", "A, B y la salida Y", "La entrada vale 1 por encima de la mitad de la tensión del 1."],
       ["Inversor con histéresis", "A y la salida Y", "Baja la salida cuando la entrada pasa de 2/3 y la sube cuando baja de 1/3. Con una R y un C hace un oscilador."],
       ["Biestable D", "D, CLK, Q y Q'", "Guarda D en el flanco de subida del reloj. Empieza en 0."],
       ["Biestable JK", "J, K, CLK, Q y Q'", "En el flanco de subida: J pone a 1, K pone a 0, los dos a 1 cambian el estado."],
       ["Comparador (salida digital)", "+, − y la salida Y", "Da 1 mientras la entrada + está por encima de la −."],
       ["Conversor A/D de 4 bits", "ENT y D0 a D3", "Los bits dicen cuántos dieciseisavos del fondo de escala vale la entrada (D0 es el de menos peso). No espera a un reloj: sigue a la entrada."],
       ["Conversor D/A de 4 bits", "D0 a D3 y SAL", "La salida vale tantos dieciseisavos del fondo de escala como diga el número de entrada."],
       ["Contador de 4 bits", "CLK, RST, Q0 a Q3", "Cuenta los flancos de subida; RST a 1 lo pone a 0 al momento."],
       ["Temporizador 555", "VCC, GND, TRIG, THR, DIS, OUT, CTRL", "TRIG por debajo de 1/3 de VCC: salida a VCC. THR por encima de 2/3: salida a GND y DIS a GND. Lleva dentro su divisor de tres resistencias de 5 k; CTRL es el punto de 2/3."]], [0.27, 0.25, 0.48])
pic("an_escalera", "De digital a analógico: un contador y una red R-2R dan una escalera de 5/16 V por flanco.", 0.9)
H2("Tus bloques digitales en la hoja analógica")
pic("an_bloque", "Un bloque «Divisor por 4» (dos biestables T, hecho en la pestaña Circuito) movido por una fuente de pulsos; un filtro RC redondea su salida.", 0.9)
steps(["En la pestaña <b>Circuito</b>, monta el circuito digital y pulsa <b>Guardar como bloque</b> (sus interruptores son las entradas y sus LED las salidas).",
       "En la pestaña <b>Analógico</b>, la lista de componentes tiene arriba <b>Mis bloques digitales</b>: tócalo para ponerlo en la hoja. Es una caja con los nombres de sus terminales.",
       "Cabléalo como cualquier pieza. Lee cada entrada como 0 o 1 (por encima de la mitad de la «Tensión del 1») y saca 0 V o esa tensión."])
P("Admite hasta 8 entradas y 8 salidas de un bit, puede tener biestables dentro (un interruptor llamado CLK hace de reloj) y lleva su copia del circuito, como en la parte digital. Los relojes que haya <b>dentro</b> del bloque no corren: el reloj tiene que entrar por un terminal.", note)
P("<b>Cómo se simulan.</b> Cada pieza digital mira sus entradas al final de cada paso de cálculo y cambia su salida para el siguiente: ese paso es su retardo. Cuando una va a cambiar, el paso se parte (hasta 64 veces) para acertar el instante, así que los tiempos de un 555 o de un oscilador salen bien con los 1000 puntos de siempre. La salida tiene 10 Ω de resistencia.", note)
P("En <b>Punto de trabajo</b> las piezas digitales se dejan responder unas a otras hasta que nada cambia (un oscilador no tiene punto de reposo: se queda en uno de sus dos estados). En <b>Barrido</b> recuerdan su estado de un punto al siguiente, así que la histéresis se ve al subir. En <b>Frecuencia</b> su salida es una constante: no amplifican la señal pequeña.")
H2("Biblioteca de modelos")
P("Al seleccionar un diodo, un transistor o un operacional aparece el botón <b>Modelo</b>, que rellena sus valores con los de un componente real:")
table([["Tipo", "Modelos"],
       ["Diodos", "1N4148, 1N4007, 1N5819 (Schottky), 1N4733 (Zener 5,1 V), 1N4742 (Zener 12 V), LED rojo, LED azul"],
       ["Bipolares", "2N2222, 2N3904, BC547, BD139 (NPN); 2N3906, BC557 (PNP)"],
       ["MOSFET", "2N7000, BS170, IRF540 (canal N); BS250, IRF9540 (canal P)"],
       ["Operacionales", "Ideal, LM741, TL081, LM358, NE5532"]], [0.2, 0.8])
P("Son valores aproximados de hoja de datos para los modelos sencillos de la app: sirven para ejercicios de clase, no sustituyen al modelo del fabricante. En la lista de conexiones se usan por su nombre: <b>Q1 c b e 2N2222</b>, <b>D1 a k 1N4148</b>, <b>X1 ent+ ent− sal TL081</b>.", note)
H2("Mi biblioteca: modelos y elementos propios")
pic("an_biblioteca", "La biblioteca con un modelo de Zener y un elemento «PASOBAJO», ya puesto en la hoja como una caja con sus tres terminales.", 0.9)
P("Además de la biblioteca que trae la app, tienes la tuya. Se guarda en el dispositivo y vale para todos los proyectos. Está arriba de la lista de componentes, en <b>Mi biblioteca</b>.")
steps(["<b>Traer una biblioteca</b>: abre un archivo .lib, .sub o .mod (con «Abrir», «Abrir con JeraSim» o desde Descargas). Sus modelos y sus subcircuitos se añaden a tu biblioteca.",
       "<b>Escribirla</b>: pulsa <b>Editar…</b>. Un modelo es una línea <font face='Courier'>.model NOMBRE TIPO(parámetros)</font>; un elemento es un bloque de <font face='Courier'>.subckt NOMBRE terminales</font> a <font face='Courier'>.ends</font>, con las mismas líneas que una lista de conexiones. «Añadir un ejemplo» escribe uno de cada para copiar.",
       "<b>Guardar una pieza como modelo</b>: selecciona un diodo, un transistor o un operacional, ajusta sus valores y, en el menú <b>Modelo</b>, pulsa «Guardar esta pieza en mi biblioteca».",
       "<b>Usar un modelo tuyo</b>: en el menú Modelo de una pieza, los tuyos salen los primeros.",
       "<b>Usar un elemento tuyo</b>: tócalo en «Mi biblioteca». Aparece como una caja con los nombres de sus terminales (la primera mitad a la izquierda, el resto a la derecha) y se cablea como cualquier pieza.",
       "<b>Exportar</b> (en la ventana de la biblioteca) la guarda como archivo .lib."])
P("Cada elemento que pones en la hoja lleva su texto dentro, así que el proyecto se abre en cualquier dispositivo aunque no tenga tu biblioteca; por lo mismo, cambiar después la biblioteca no cambia los que ya están puestos. Un elemento puede usar tus modelos y otros elementos de su mismo archivo. Admite hasta 16 terminales.", note)
H2("Los cuatro análisis")
table([["Análisis", "Qué calcula", "Qué se ve"],
       ["Punto de trabajo", "Tensiones y corrientes en continua (condensadores abiertos, bobinas en corto).", "La lista de tensiones y corrientes, y el valor junto a cada sonda."],
       ["Transitorio", "La evolución en el tiempo desde 0 hasta el tiempo que indiques.", "Las tensiones de las sondas y las corrientes de los amperímetros frente al tiempo."],
       ["Frecuencia", "La respuesta a una senoide pequeña entre dos frecuencias. La entrada es la fuente senoidal o de pulsos (si no hay, la primera fuente).", "Diagrama de Bode: módulo en dB y fase en grados."],
       ["Barrido", "El punto de trabajo para cada valor de una fuente, entre dos valores.", "Cada tensión frente al valor de la fuente (curvas de transferencia, característica de un diodo)."]], [0.2, 0.42, 0.38])
P("Pulsa <b>Simular</b>. El paso de tiempo se acorta solo donde la señal cambia deprisa.")
H2("Leer las gráficas")
steps(["<b>Arrastra el dedo</b> por una gráfica: una línea recorre todas las gráficas a la vez (módulo y fase en el Bode) y cada una muestra sus valores en ese punto. La línea se queda donde la sueltes.",
       "<b>Toca</b> para fijar el cursor A; toca otra vez para el B. Arriba se leen A, B, su diferencia y, en el tiempo, la frecuencia 1/(B − A).",
       "<b>Medidas</b> abre una tabla con mínimo, máximo, pico a pico, media, valor eficaz y frecuencia de cada señal, y sus valores en A y en B.",
       "<b>Espectro</b> (en el transitorio) cambia la gráfica por la amplitud de cada armónico. Para que salga limpio, simula un número entero de periodos."])
pic("an_bode", "El Bode de un filtro RC con el cursor en 31,6 Hz: módulo y fase se leen a la vez.", 0.85)
pic("an_medidas", "Transformador, rectificador y filtro: la sonda diferencial «sec» mide el secundario; abajo, medidas y cursores.", 0.85)
pic("an_op", "El punto de trabajo de un divisor de tensión, en el móvil.", 0.3)
H2("Lista de conexiones")
P("El mismo circuito, escrito: una línea por componente con su nombre, sus nudos y su valor. La primera letra del nombre dice qué es. El nudo <b>0</b> es tierra.")
pic("an_lista", "Un filtro RC escrito como lista y su respuesta al escalón.", 0.85)
table([["Línea", "Significado"],
       ["R1 ent sal 1k", "Resistencia de 1 kΩ entre los nudos ent y sal. Igual con C (condensador) y L (bobina)."],
       ["V1 ent 0 5", "Fuente de 5 V. También SIN(continua amplitud frecuencia) y PULSE(v1 v2 retardo subida bajada ancho periodo). Con «AC 1» es la entrada del análisis en frecuencia."],
       ["I1 0 a 1m", "Fuente de corriente de 1 mA que entra en el nudo a."],
       ["E1 s 0 a b 10", "Fuente de tensión entre s y 0 que vale 10 veces la tensión entre a y b. Con G, fuente de corriente (el valor es la transconductancia)."],
       ["K1 L1 L2 0.99", "Acopla dos bobinas: forman un transformador."],
       ["X1 a b MIFILTRO", "Usa un subcircuito, definido entre «.subckt MIFILTRO ent sal» y «.ends». También un operacional de la biblioteca: X1 ent+ ent− sal TL081."],
       ["D1 a k MOD", "Diodo de ánodo a y cátodo k, con el modelo MOD (opcional)."],
       ["Q1 c b e MOD", "Transistor bipolar: colector, base, emisor y modelo."],
       ["M1 d g s MOD", "MOSFET: drenador, puerta, fuente y modelo."],
       ["F1 s 0 V1 5", "Fuente de corriente que vale 5 veces la corriente de la fuente de tensión V1. Con H, fuente de tensión (el valor son ohmios). Para medir una corriente cualquiera, pon en su camino una fuente de 0 V."],
       [".model MOD NPN(BF=100 IS=1e-14)", "Un modelo. Tipos: D, NPN, PNP, NMOS, PMOS. Parámetros: IS, N, BV, CJO, BF, BR, CJE, CJC, KP, VTO, LAMBDA, CGS, CGD. Los demás se ignoran."],
       [".param R=1k C={1/(6.28*R*1k)}", "Parámetros. Se usan entre llaves en cualquier valor: R1 a b {R}, R2 b 0 {2*R}. Admiten + − * / y paréntesis."],
       [".step param R list 1k 2k 5k", "Paramétrico: repite el análisis con cada valor del parámetro R (hasta 12) y lo dibuja todo junto."],
       [".temp 85", "Temperatura en °C (27 si no se dice)."],
       [".op   .tran 20m   .ac dec 20 1 100k   .dc V1 0 5 0.1", "El análisis: uno por lista. Sin ninguno se calcula el punto de trabajo."],
       ["* texto", "Comentario. Una línea que empieza por + continúa la anterior."]], [0.4, 0.6])

H1("6. Automatización (escalera y GRAFCET)")
P("La pestaña <b>Automatización</b> monta y ejecuta lógica de control industrial de dos maneras: <b>diagrama de contactos</b> (escalera) y <b>GRAFCET</b>. Se elige una u otra arriba; las <b>Entradas</b> (sensores y pulsadores) se conmutan con un toque y los contactos, bobinas y etapas se encienden en vivo.")
P("<b>Marcha</b> deja correr el programa (los temporizadores avanzan con el reloj real, y <b>Velocidad</b> los acelera o frena); <b>Paso</b> hace un ciclo de scan; <b>Reiniciar</b> vuelve al estado inicial. En escalera el dibujo se recalcula siempre, así que mover una entrada se ve al momento aunque no esté en marcha.")
H2("Escalera: contactos, bobinas, temporizadores y contadores")
pic("lad_escalera", "Arranque estrella-triángulo: el paralelo (m+K1) en serie con el paro NC !p mantiene K1; un temporizador TON pasa de estrella (Y) a triángulo (D).", 0.95)
P("Cada peldaño es una condición que acciona una salida. Un <b>contacto NA</b> se escribe con el nombre de la señal (S1) y un <b>contacto NC</b> negándolo (!S1); la serie es · (o pegados) y el paralelo +. La salida puede ser una <b>bobina</b> (la señal copia el peldaño), <b>Set/Reset</b> (enclavamiento), un <b>temporizador</b> TON/TOF o un <b>contador</b> CTU.", note)
H2("GRAFCET: etapas, transiciones y acciones")
pic("lad_grafcet", "Un ciclo de tres etapas: la inicial (doble marco), las acciones A y B a la derecha y las receptividades m, a y b en las transiciones.", 0.7)
P("Las <b>etapas</b> (la inicial con doble marco) llevan acciones que activan salidas mientras están activas. Una <b>transición</b> se franquea cuando todas sus etapas de arriba están activas y su <b>receptividad</b> es cierta. La receptividad usa las entradas y Xn (etapa n activa); con <b>t</b> se añade una temporización desde que la etapa se activó.")
H2("Editar")
P("<b>Editar</b> activa la edición. En <b>escalera</b> el lienzo se vuelve un editor de arrastre, como un programa PLC: arriba hay una <b>paleta</b> con un contacto <b>NA</b> (abierto) y uno <b>NC</b> (cerrado) y una zona <b>«Soltar aquí: borrar»</b>. Con «+ Peldaño» (abajo) añades un peldaño; luego <b>arrastras</b> un contacto de la paleta al peldaño: si lo sueltas sobre un contacto que ya está, queda <b>en paralelo</b> con él; si lo sueltas en el hueco entre contactos, queda <b>en serie</b>. Un contacto colocado se <b>arrastra</b> para moverlo (o a «borrar» para quitarlo) y se <b>toca</b> para seleccionarlo: abajo aparece su nombre (la señal: m, p, K1…) y NA/NC. La <b>salida</b> (bobina, Set/Reset, temporizador o contador) se elige tocando la bobina de la derecha. En <b>GRAFCET</b> el lienzo es igual de interactivo, como el de máquinas de estado: «+ Etapa» o doble clic crea una etapa, la arrastras para moverla, la tocas para seleccionarla, y con «Transición…» y luego otra etapa las unes; «Borrar» quita lo seleccionado. Al seleccionar algo se editan sus propiedades (inicial y acciones de una etapa; receptividad y tiempo de una transición). Los ejemplos de <b>Automatización industrial</b> están en Ejemplos: arranque directo con enclavamiento, inversión de giro, estrella-triángulo, cinta con contador y varios GRAFCET.", note)

H1("7. Micro (PIC16F84A)")
P("La pestaña <b>Micro</b> es un PIC16F84A sobre una <b>placa virtual</b>: escribes el programa en ensamblador, lo <b>ensamblas</b> y lo ejecutas con <b>Marcha</b> o <b>Paso</b>. Las patillas configuradas como salida (TRIS=0) son LEDs y las de entrada (TRIS=1) son interruptores que puedes pulsar.")
pic("pic", "El programa a la izquierda; a la derecha los registros y el listado con la línea actual resaltada; abajo la placa con PORTA y PORTB.", 0.95)
P("A la derecha ves en vivo <b>W</b>, los indicadores <b>C/DC/Z</b> del STATUS, el <b>banco</b>, <b>PC</b>, <b>TMR0</b>, <b>FSR</b> y la <b>pila</b>; la línea que se va a ejecutar queda resaltada. <b>Velocidad</b> regula cuántas instrucciones corre por segundo.", note)
P("Entiende el juego de instrucciones habitual (movlw, movwf, movf, addwf, subwf, las lógicas, incf/decf, rlf/rrf, swapf, bcf/bsf, btfsc/btfss, goto, call, return, retlw…), las directivas org, equ y cblock, y los nombres de registros y bits (STATUS, RP0, PORTB, TRISB, OPTION_REG, TMR0…). Tiene TMR0 con preescalado, una interrupción de TMR0/RB0 con retfie y una EEPROM de datos básica.")
P("Los ejemplos de <b>Sistemas basados en microprocesador</b> están en Ejemplos: parpadeo de un LED, copiar PORTA a PORTB, contador binario y contar con TMR0.", note)

H1("8. Archivos")
P("Los proyectos se guardan con extensión <b>.jsim</b>. Un proyecto lleva todo a la vez: el circuito lógico, la máquina de estados, el mapa, el esquema analógico y la lista de conexiones.")
table([["Quiero…", "Cómo"],
       ["Guardar", "<b>Guardar</b>. La primera vez pide un nombre. Un punto junto al nombre avisa de cambios sin guardar."],
       ["Abrir uno mío", "<b>Abrir</b>: lista los proyectos de la carpeta de JeraSim, el más reciente primero."],
       ["Pasarlo a otro sitio", "<b>Guardar como</b> y <b>Guardar y copiar a Descargas</b>: queda en Descargas/JeraSim, visible desde cualquier gestor de archivos."],
       ["Abrir uno que me han pasado", "Tócalo en el gestor de archivos o en el correo y elige <b>Abrir con JeraSim</b> (o Compartir). También aparece en <b>Abrir</b> si está en Descargas/JeraSim."],
       ["Abrir un esquema .asc de LTspice", "<b>Abrir con JeraSim</b> (o desde Descargas/JeraSim). Se convierte a lista de conexiones en la pestaña Analógico; no se redibuja el esquema. Entiende resistencias, condensadores, bobinas, fuentes, diodos y transistores."],
       ["Abrir una lista .cir o .net", "Igual: se abre en la Lista de conexiones."],
       ["Añadir modelos .lib, .sub o .mod", "Igual: su texto se añade al final de la lista, y desde ahí se usan sus .model y .subckt."],
       ["Deshacer un cambio", "Botones <b>Deshacer</b> y <b>Rehacer</b> de la barra superior (hasta 100 pasos), en todas las pestañas. <b>Duplicar</b> copia la pieza seleccionada."],
       ["Copiarlos por cable USB", "Carpeta Android/data/io.github.helionacon.jerasim/files/JeraSim de la tablet."]], [0.3, 0.7])
P("<b>En la versión web</b> no hay carpeta: <b>Guardar</b> descarga el archivo .jsim y <b>Abrir</b> deja elegir uno del dispositivo. Al abrirla empieza siempre de cero: solo se conserva lo que descargas con Guardar. Si cierras o recargas la página con cambios sin guardar, el navegador te avisa antes.")
P("La app no pide ningún permiso de almacenamiento. Lo que tengas en pantalla se conserva aunque cierres la app sin guardar, y si abres otro proyecto con cambios pendientes, pregunta antes. Cada guardado se escribe entero o no se escribe: un corte a medias no estropea el archivo. Se abren bien los archivos venidos de Windows.", note)

H2("Sacar imágenes y datos")
steps(["<b>Exportar imagen</b> (barra de arriba; en el móvil, dentro de Archivo) guarda lo que hay en pantalla como PNG: el esquema, las gráficas, un mapa de Karnaugh… Prepara la pantalla como la quieras antes de pulsarlo.",
       "<b>Exportar datos</b> (junto a las gráficas) guarda los números de todas las curvas en un archivo .csv, con punto y coma entre columnas y coma decimal, para abrirlo en una hoja de cálculo.",
       "En Android van a Descargas/JeraSim; en la versión web se descargan; llevan el nombre del proyecto y un número."])
H1("9. Ejemplos por asignatura")
P("Los ejemplos siguen los temas de los Apuntes. En <b>Ejemplos</b> salen agrupados por asignatura y tema; junto a cada tema, <b>Guía</b> abre su página (pide la contraseña de los Apuntes). Todos se simulan tal cual se abren, y sus resultados están comprobados con el cálculo a mano.")
import re as _re
_src = open(os.path.join(ROOT, "crates", "engine", "src", "lib.rs"), encoding="utf-8").read()
_src = _src[_src.index("const GUIDES"):]
_rows = _re.findall(r'\("([^"]+)", "([^"]+)", "([^"]+)", "([^"]+)", "([^"]+)"\)', _src[:_src.index("];")])
_subjects = []
for _name, _subject, _repo, _page, _topic in _rows:
    if _subject not in [x[0] for x in _subjects]:
        _subjects.append((_subject, _repo))
for _subject, _repo in _subjects:
    H2(_subject)
    P(f'Guía: <font color="#1f4fd1">https://helionacon-ui.github.io/{_repo}/</font> · repositorio: <font color="#1f4fd1">https://github.com/helionacon-ui/{_repo}</font>', small)
    table([["Tema", "Ejemplo"]] + [[t, n] for n, sub, r, pg, t in _rows if sub == _subject], [0.5, 0.5])
P("<b>Desde los Apuntes.</b> Un enlace a la versión web con el nombre del ejemplo lo abre ya cargado: <font face=\"Courier\">https://helionacon-ui.github.io/jerasim/?ejemplo=Temporizador 555 astable</font> (vale con el principio del nombre). La carpeta docs/guias del repositorio tiene, para cada tema de los Apuntes, un recuadro «Pruébalo en JeraSim» listo para pegar con los enlaces a sus ejemplos.", note)
P("En el diálogo el nombre completo de cada ejemplo dice además qué enseña (por ejemplo «Amplificador no inversor (ganancia 11)»).", small)

H1("10. Ejercicios que se corrigen solos")
pic("ejercicio", "El Thévenin de un puente: dos respuestas marcadas para revisar y la solución a la vista.", 0.85)
steps(["Pulsa <b>Ejercicios</b> (barra de arriba; en el móvil, dentro de Archivo) y elige uno. Se abre su circuito, cada vez con valores distintos, y una ventana con el enunciado.",
       "Calcula a mano y escribe cada resultado en su casilla, como se escribe el valor de una pieza: 4.7k, 2.5m, 330u…",
       "<b>Comprobar</b> marca cada respuesta: «Bien» o «Revisa». Se da por buena con un 2 % de margen.",
       "<b>Ver solución</b> enseña los resultados. Con «Simular» y «Pasos del cálculo» ves además cómo salen.",
       "<b>Otros valores</b> te pone el mismo ejercicio con números nuevos, las veces que quieras."])
P("De <b>Análisis de circuitos</b> y electrónica: divisor de tensión, divisor de corriente, resistencia equivalente, método de nudos, Thévenin de un puente y LED con su resistencia. De <b>Fundamentos de electrónica industrial</b>: regulador con Zener. De <b>Electrónica analógica</b>: el punto de trabajo de un amplificador en emisor común. De <b>Electrónica digital</b>: «Simplificación por Karnaugh» (sale un mapa y cuentas los grupos de la suma de productos y del producto de sumas; mientras lo resuelves la página oculta la solución, y «Ver solución» la muestra) y «Contador de módulo» (dices qué valor marca el contador tras unos flancos de reloj). Las respuestas las calcula el simulador con lo que hay en la hoja, así que la corrección cambia con cada versión. La ventana se puede mover y plegar.", note)
H1("11. Lo que todavía no hace")
P("Para que no haya sorpresas, esto es lo que <b>no</b> hace esta versión:")
for t in ["Los .asc se convierten a lista de conexiones, no a esquema dibujado, y solo con los símbolos básicos (sin operacionales ni símbolos propios). El conversor está probado con archivos escritos a mano siguiendo el formato, no con una colección de esquemas reales: si uno falla, dímelo. No abre archivos de Multisim (.ms14).",
          "Los modelos son los sencillos de clase: diodo exponencial con ruptura, bipolar de Ebers-Moll, MOSFET cuadrático y operacional con ganancia, saturación y un polo. De un .model de fabricante solo se usan los parámetros que esos modelos tienen; capacidades internas, tiempos de conmutación y temperatura se ignoran. Un .subckt funciona si por dentro usa las piezas admitidas.",
          "Un elemento de tu biblioteca se dibuja como una caja con sus terminales: no se le puede dibujar un símbolo propio. Una biblioteca de fabricante solo sirve si sus subcircuitos usan las piezas y los parámetros que la app admite.",
          "Las capacidades internas son de valor fijo (no cambian con la tensión) y no hay tiempos de almacenamiento ni efectos de segunda orden. No hay líneas de transmisión ni análisis de ruido. De .step solo se admite la forma «param NOMBRE list …»; en las expresiones entre llaves no hay funciones (sqrt, exp…).",
          "La mezcla de digital y analógico se hace con las piezas de «Digital (mixto)» de la hoja analógica. Un circuito de la pestaña Circuito se lleva a la hoja analógica guardándolo como bloque (hasta 8 entradas y 8 salidas de un bit; los buses no pasan); al revés no se puede. Las piezas digitales mixtas no tienen retardos ni corrientes de fabricante, y no existen en las listas de conexiones.",
          "Los buses van de 2 a 16 bits. Retocar un bloque crea una versión nueva: los que ya están puestos no cambian, y no se pasan de un proyecto a otro.",
          "El osciloscopio tiene dos canales referidos a tierra (para una tensión entre dos puntos, usa la sonda diferencial). «En vivo» repite la simulación entera a cada cambio: no es un tiempo que corre sin parar, y en circuitos grandes puede ir lento. No hay tiristores, triacs, relés ni reguladores integrados."]:
    story.append(Paragraph(t, step, bulletText="•"))

doc = Doc(os.path.join(HERE, "JeraSim - Manual de uso.pdf"), pagesize=A4, leftMargin=18 * mm, rightMargin=18 * mm, topMargin=20 * mm, bottomMargin=17 * mm, title="JeraSim - Manual de uso", author="JeraSim")
frame = Frame(doc.leftMargin, doc.bottomMargin, doc.width, doc.height, id="f")
doc.addPageTemplates([PageTemplate("cover", [frame], onPage=cover), PageTemplate("page", [frame], onPage=page)])
doc.multiBuild(story)
print(doc.filename)
