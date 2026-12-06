# Feature Specification: Rediseño B — la quincena primero, 4 pestañas

**Feature Branch**: `experimento/ui-ux` (work-units propios)
**Created**: 2026-11-29 · **Closed**: 2026-12-05
**Status**: Implementado y verificado (verificadores independientes por etapa; revisión nativa aprobada en la etapa 4)
**Referencia visual**: canvas «Kite — 3 propuestas UX», propuesta **B** en la paleta real de Kite (artifact privado del líder en claude.ai). Las propuestas A y C quedaron descartadas.
**Bitácora**: `odd/tasks/rediseno-b.md` (pedidos textuales, decisiones, pruebas y commits).

La app pasó de 7 pestañas a 4 y ahora responde primero la pregunta que importa: **«¿me alcanza hasta el fin de la quincena?»**. Inicio muestra el dinero día por día; Pagos junta todo lo que sale después (tarjetas, compromisos, compras programadas); el registro rápido sabe si pagaste con tarjeta.

---

## Qué ves ahora

| Antes | Ahora |
| --- | --- |
| 7 pestañas: Dashboard, Historial, Resumen, Compromisos, Planificación, Metas, Tarjetas | **4 pestañas**: Inicio, Movimientos, Pagos, Metas, más **⚙ Ajustes** |
| Gráfico semanal del gasto del mes, con Semana/Quincena/Mes sin función | **Línea de la quincena**: lo que te queda día por día, termina en el libre real |
| Tarjetas como lista simple | **Billetera** de tarjetas apiladas, animada, con color y últimos 4 dígitos |
| Pagar menos que el resumen: en un modal | **«Si pagás menos»** siempre visible al lado del resumen |
| Una compra con tarjeta solo desde el detalle de la tarjeta | El registro pregunta **«¿Con qué pagaste?»** y pide las cuotas |
| Día de corte dentro de Planificación | Día de corte en **⚙ Ajustes** |

## Pestañas

| Pestaña | Vistas | Qué contiene |
| --- | --- | --- |
| **Inicio** | Resumen · Planificar quincena | «¿Te alcanza hasta el 30?», la línea de la quincena, Para hoy (atrasados y lo que vence hoy, con Pagar), Ritmo sugerido por día y la meta con Apartar dinero. Planificar conserva la navegación entre quincenas y el simulador. |
| **Movimientos** | Lista · Análisis | El Historial (Lista) y el Resumen del período (Análisis). |
| **Pagos** | — | Billetera de tarjetas arriba; compromisos con filtros Todos, Recurrentes, Cuotas y Pausados; carga fija, vencimientos y gastos programados al costado. El detalle de una tarjeta ocupa la página. |
| **Metas** | — | Igual que antes. |
| **⚙ Ajustes** | — | Día de corte de la quincena. |

Todo lo que antes navegaba a una pestaña vieja («Ver todos», «Ver historial», la meta, compromisos) sigue funcionando: abre la pestaña y la vista nuevas.

## Pantallas

### Línea de la quincena (Inicio)

- Arranca en lo disponible hoy (`ingresos − gastos − apartados`), baja en cada pago agendado y **termina exactamente en el libre real**.
- Pasar el mouse o tocar un día muestra cuánto te quedaría y qué pagás ese día.
- Etiqueta pegada a cada escalón, escala ($ 2,5 M · $ 1,25 M · $ 0) y frase arriba que responde sin leer el gráfico.
- **Contar programados**: suma las compras programadas como línea punteada.
- **A dónde va la plata**: una barra con los ingresos repartidos en gastos, apartados, compromisos, tarjetas y libre (azul).
- **Ver como tabla** para lectores de pantalla.
- El cálculo vive en Rust (`planificacion/linea.rs`, comando `get_linea_quincena`) y está cubierto por tests.

### Billetera y detalle de tarjeta (Pagos)

- Tarjetas apiladas en vertical; la elegida baja al frente con animación. Respeta «reducir movimiento».
- La cara de la tarjeta solo la identifica: nombre, chip y últimos 4 dígitos (sin dígitos guardados, una fila enmascarada «•••• ••••» más tenue; nunca números inventados). En la esquina donde una tarjeta real lleva el logo de la red va un sello chico de la cometa de Kite, en lugar de la marca de agua grande. El acabado depende del color: metálico cepillado en dorado y plateado, mate con grano en negro y grafito, brillo suave en el resto. Los colores con brillo (menos porcelana) llevan además un dibujo de líneas finas tipo billete, propio de cada tarjeta: se calcula a partir de su id, así que la misma tarjeta siempre tiene el mismo dibujo, y se desvanece hacia la izquierda para no pasar por el chip ni los dígitos. Los montos y el cupo se muestran una sola vez, en el panel de al lado: el resumen a pagar, el próximo resumen, la barra de cupo con lo usado y lo disponible, y un único botón «Pagar» (ajuste del 2026-12-06 para no repetir la misma cifra tres veces).
- Color de la cara: la paleta de Kite (Grafito, Azul Kite, Porcelana) o el color del plástico real (Negro, Morado, Rojo, Verde, Azul marino, Dorado, Plateado, Naranja, Fucsia), elegido en el formulario. Solo pinta la cara de la tarjeta; el texto cumple AA sobre cada color (feature `odd/tasks/colores-tarjeta.md`, migración 009).
- Cupo sobre el 80%: pastilla invertida «⚠ Cupo casi lleno». La advertencia va por forma, nunca con un color nuevo.
- Detalle: el resumen a pagar como bloque principal con «Pagar total», y **«Si pagás menos»** al lado, a la misma altura, mostrando antes de confirmar el saldo que pasa al mes siguiente y los intereses. Debajo, el resumen abierto (borde punteado), las compras con su avance de cuotas, el historial pagado y el cupo.

### Registro con tarjeta

- Un gasto pregunta **«¿Con qué pagaste?»**: efectivo o débito, o una tarjeta con su color y cupo disponible.
- Con tarjeta pide cuotas y la cuota del banco (con 1 cuota usa el monto) y muestra antes de guardar: no resta de esta quincena, en qué resumen cae la primera cuota y cuándo vence, el interés derivado y el cupo que queda.
- Se guarda con el mismo comando y las mismas reglas que «+ Consumo» del detalle. Efectivo e ingresos siguen igual.
- **Escribiendo** (Registro rápido, Ctrl K): «tenis 420.000 en 3 cuotas con visa» o «gasté 420 mil en tenis con visa en 3 cuotas» abre este mismo registro con la tarjeta, el monto, el concepto y las cuotas ya puestos; solo falta la cuota del banco. La tarjeta se reconoce por su nombre o sus últimos 4 dígitos. Si lo que sigue a «con» no es una tarjeta («cena con amigos»), se lee como antes; si no la reconoce o coinciden varias, abre el registro para elegirla.

## Reglas de diseño acordadas

| Regla | Origen |
| --- | --- |
| Solo la paleta de Kite: neutros, bloque grafito y un acento azul. Sin dorado ni ámbar. Excepción: la cara de una tarjeta puede llevar el color de su plástico real. | Pedido del líder (2026-11-29); excepción elegida por el líder (2026-12-06) |
| Advertencias por forma (ícono, texto, pastilla invertida), no por un tono nuevo. | Guía de color usada en el diseño |
| Columnas que comparten borde superior e inferior por fila; sin secciones desalineadas. | Pedido del líder (2026-11-29) |
| Todo dato del usuario entra con `textContent`; nada con `innerHTML`. | Seguridad |

## Diferencias con el canvas (decididas)

| En el canvas | En la app | Por qué |
| --- | --- | --- |
| Anterior · Hoy · Siguiente arriba de Inicio | En «Planificar quincena» | La línea se calcula desde hoy; otra quincena necesitaría otro cálculo en el backend. |
| Inicio con libre real, desglose y movimientos recientes | No están en Inicio | Ya los muestran la línea, su vista «A dónde va la plata» y Movimientos. |

## Datos

- **Migración 007**: cada tarjeta guarda `ultimos4` (opcional, exactamente 4 dígitos) y `color` (grafito, azul o porcelana; grafito por defecto). Se agrega solo si falta la columna. Las tarjetas existentes quedan en grafito y sin dígitos; no se pierde ningún dato. Probada contra bases reales (base anterior con datos, dos veces seguidas, migración cortada a la mitad).

## Pendiente

- [ ] **Libre de 7 días**: el libre solo descuenta compromisos que vencen en los próximos 7 días; la línea usa los mismos datos. Ampliarlo cambia el «Libre» de toda la app (decisión del líder).
- [ ] Menores: navegar las pestañas con flechas del teclado; nombres largos de vencimientos se parten en Pagos a 1100 px.
- [ ] Validación manual en la app real (Tauri). La verificación se hizo en el navegador con el backend simulado y con tests de Rust.

## Verificación

- `cargo test --workspace` y `cargo clippy --workspace -- -D warnings` en cada etapa.
- Cada etapa probada en el navegador (claro y oscuro, 1440 y 1100 px) con el backend simulado, y revisada por un verificador independiente; los bloqueantes encontrados se corrigieron (Pagos en blanco al volver de un detalle, guardado silencioso con campos ocultos del registro).
- Revisión nativa de Gentle AI: etapa 4 aprobada; etapa 5 escalada con falsos positivos refutados; etapas 2-3 omitidas por el líder.
