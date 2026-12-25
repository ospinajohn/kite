# Manual de Kite

La isla superior tiene 4 pestañas — **Inicio**, **Movimientos**, **Pagos** y **Metas** — más **⚙ Ajustes**. Algunas pestañas tienen vistas debajo de la isla (por ejemplo, Lista | Análisis).

1. **Registrar**: «+ Gasto» o «↑ Ingreso» en Inicio, o **Registro rápido (Ctrl+K o Ctrl+Space)** para escribir un movimiento, por ejemplo:
   - `gasté 18 mil en almuerzo`
   - `recibí 1.500.000 de pago quincena`
   Al registrar un gasto eliges la **categoría** y **¿Con qué pagaste?**: efectivo o débito, o una de tus tarjetas. Con tarjeta indicas las cuotas y la cuota del banco, y antes de guardar ves que no resta de esta quincena, en qué resumen cae la primera cuota y el cupo que te queda. Si algo no se puede guardar (por ejemplo, una fecha futura), la app te dice por qué.
2. **Inicio › Resumen**: «¿Te alcanza hasta el 30?». La **línea de la quincena** muestra cuánto te queda cada día: arranca en lo disponible, baja con cada pago agendado y termina en tu libre real. Pasa el mouse por un día para ver el detalle; «Contar programados» suma tus compras programadas; «A dónde va la plata» reparte tus ingresos. Debajo: **Para hoy** (atrasados y lo que vence hoy, con «Pagar»), **Ritmo sugerido** por día y tu meta con «Apartar dinero».
3. **Inicio › Planificar quincena**: «Libre de la quincena» y «Libre real» con su desglose, navegación ‹ Anterior / Hoy / Siguiente › y el **simulador de impacto** de una nueva deuda (escenario sin guardar).
4. **Movimientos**: **Lista** con tus movimientos por fecha, su categoría y filtros; toca uno para ver el detalle, editarlo (monto, concepto, fecha y categoría) o eliminarlo. **Análisis** con los totales del período y el gasto por categoría.
5. **Pagos**: todo lo que sale después, en una página.
   - **Tarjetas de crédito**: billetera de tarjetas apiladas; toca una para traerla al frente y ver su resumen a pagar, lo que llevas y el cupo. Cada tarjeta tiene corte, vencimiento, cupo, color y últimos 4 dígitos opcionales. En el detalle, el resumen a pagar se paga **total** por defecto; «Si pagas menos» muestra antes de confirmar el saldo que pasa al mes siguiente y los intereses. Los consumos se cargan con el valor de la cuota del banco y la app deriva el interés (`cuota × N − monto`). El consumo no descuenta del libre: lo hace el pago del resumen, que resta en la quincena de su vencimiento.
   - **Compromisos** recurrentes (mensual o quincenal; indefinido, fecha fin o N cuotas) con filtros Todos, Recurrentes, Cuotas y Pausados. Al abrir la app, los que vencen hoy generan una notificación de Windows; la pestaña Pagos muestra un badge con los atrasados y los de hoy.
   - **Gastos programados**: compras futuras de una sola vez con aviso 3 días antes y el día. No descuentan del libre hasta que usas «Generar gasto».
6. **Metas**: metas de ahorro con monto objetivo y fecha opcional, apartados (restan del libre estimado sin contar como gasto) y progreso.
   - **Deseos**: anota lo que quieres comprar (precio y nota opcionales), ordénalo con ↑ ↓ y, cuando decidas, conviértelo en meta, prográmalo o descártalo con «Ya no lo quiero».
7. **Gastos del celular**: si conectaste el iPhone, Inicio avisa cuántos hay por revisar. **Revisar** los muestra en una lista: cambia la categoría o el medio de pago si hace falta y guárdalos juntos. Toca el nombre de uno para corregir valor, fecha o cuotas; la ✕ lo descarta. Cómo conectarlo: [guía del iPhone](../celular/GUIA.md).
8. **⚙ Ajustes**: día de corte de la quincena (1–28), conexión con el celular y actualizaciones.

## Interfaz

- Isla flotante con las 4 pestañas, el registro rápido, Ajustes y el cambio de tema claro/oscuro.
- Paleta de Kite: neutros, bloque grafito y un acento azul. Las advertencias se marcan con ícono y texto, no con colores nuevos.
- Animaciones suaves (billetera, línea de la quincena) que se apagan si el sistema pide reducir el movimiento.

## Atajos de teclado

- `Ctrl+K` / `Ctrl+Space` - Abrir el lanzador de registro rápido
- `Enter` - Interpretar el mensaje escrito en el lanzador
- `Esc` - Cerrar el lanzador o cancelar la confirmación
