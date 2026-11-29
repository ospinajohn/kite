# Feature Specification: Tarjetas de crédito

**Feature Branch**: `experimento/ui-ux` (work-units propios)
**Created**: 2026-11-21
**Status**: Aprobado — decisiones C1–C7 acordadas con el líder (C7 con investigación previa)
**Predecessors**: `002-compromisos-recurrentes` (patrón de pago atómico y notificaciones), `003-planificacion-quincenal` (libre de la quincena), `005-ahorro-metas`, `008-gastos-programados` (patrón de recordatorio). Modifica el cálculo del libre de 003 **solo** agregando el vencimiento del resumen (C1, comportamiento pedido).

**Input**: User request: «me gustaria agregar lo de la tarjeta de credito, que propones para esta opcion» (2026-11-21), y las respuestas a la propuesta: «Al pagar el resumen», «Sí, desde la primera versión» (cuotas), «me gustaria que investiguemos mas sobre esto sobre internet para dejarlo con algo que de valor y ayuda al usuairo» (pago parcial), «Varias tarjetas + cupo».

---

## Decisiones de la sesión de clarificación (2026-11-21)

- **C1 — El consumo no resta; resta el pago del resumen.** Un consumo con tarjeta no afecta el «Libre de la quincena» de la quincena en que se compra. Un resumen **cerrado e impago** resta del libre de la quincena donde cae su **vencimiento**, igual que un compromiso pendiente de 003. Cita del líder: «Al pagar el resumen». [APROBADO]
- **C2 — Cuotas desde la primera versión.** Una compra en N cuotas produce N cuotas, una por resumen mensual. [APROBADO]
- **C3 — Pago del resumen: total por defecto, parcial con costo visible.** El botón principal paga el total. Un pago menor es una opción secundaria (nunca precargada) que, antes de confirmar, muestra: cuánto del resumen son intereses/cargos ya pactados, cuánto interés embebido queda en las cuotas pendientes, cuántos meses faltan, y que el saldo impago pasa al resumen siguiente. [APROBADO]
- **C4 — Varias tarjetas con cupo.** Cada tarjeta tiene corte, vencimiento y cupo propios; la app muestra cupo usado y disponible. [APROBADO]
- **C5 — La cuota la carga el usuario.** Al registrar una compra en cuotas se ingresan monto, N cuotas y el **valor de la cuota según el banco**; la app **deriva** el interés real (`cuota × N − monto`) en vez de calcularlo con una tasa. Sin TEA configurable y sin sistema francés. [APROBADO]
- **C6 — El «pago mínimo» no se modela como porcentaje.** Investigación previa: en Colombia el mínimo es la suma de las cuotas diferidas del período más intereses, impuestos y cargos — es decir, **coincide con el total del resumen** en este modelo. La app no muestra un «mínimo» separado ni calcula revolving, mora ni intereses sobre saldo impago; pagar menos **no genera interés nuevo**, solo pospone cuotas ya costeadas. [APROBADO, con evidencia]
- **C7 — Ubicación UI: pestaña propia «Tarjetas».** Además, los resúmenes cerrados impagos aparecen como línea informativa en Planificación junto a los compromisos pendientes. [APROBADO]

### Evidencia que sostiene C3 y C6 (investigación 2026-11-21)

- Contratos colombianos definen el mínimo como la suma de las cuotas de cada utilización pagaderas en el período + intereses, impuestos y cargos (Nu Colombia, Contrato de Crédito; Bancolombia, centro de ayuda). La SFC no impone la composición; fija el techo: IBC consumo 18,89% EA y usura 28,34% EA (Resolución 1707 de 2026). **La regla «1/24 del capital» quedó sin verificar.**
- A 1 cuota no hay interés (RappiCard lo declara; la metodología del IBC de la SFC excluye los consumos a 1 mes).
- Ninguna app de referencia proyecta intereses de revolving (Actual Budget, YNAB, Firefly III, Mobills, Wallet); resuelven el doble conteo con transferencias no categorizadas.
- Mostrar el mínimo como opción empuja a pagarlo (Stewart, *Psychological Science* 2008; Navarro-Martinez et al., *JMR* 2011; Keys & Wang, NBER 22742: 29% paga cerca del mínimo). El recuadro de plazos y costo total en el extracto tuvo efecto nulo (FCA, Research Note 2018); lo que movió el pago fue quitar el mínimo como default. En el Reino Unido, £1.000 al mínimo tardan 18 años 9 meses.

---

## User Scenarios & Testing

### User Story 1 — Configurar mis tarjetas (P1)

Como usuario, quiero registrar mis tarjetas con su día de corte, su día de vencimiento y su cupo, para que la app sepa cuándo cierra cada resumen, cuándo vence y cuánto cupo me queda.

**Acceptance Scenarios**:

1. **Given** la pestaña Tarjetas vacía, **When** creo una tarjeta «Visa» con corte 15, vencimiento 5 y cupo $5.000.000, **Then** aparece listada con su próximo corte y su próximo vencimiento calculados.
2. **Given** una tarjeta existente, **When** la edito (nombre, corte, vencimiento o cupo), **Then** sus resúmenes y vencimientos se recalculan con los nuevos valores.
3. **Given** un corte fuera de 1–28, un vencimiento inválido o un cupo ≤ 0, **When** guardo, **Then** no se guarda y se indica qué dato es inválido.
4. **Given** una tarjeta sin cupo configurado, **When** la veo, **Then** no muestra cupo usado/disponible (el cupo es opcional).

### User Story 2 — Registrar un consumo, en una cuota o diferido (P1)

Como usuario, quiero cargar una compra con tarjeta y decir en cuántas cuotas la diferí y cuánto dice el banco que pago cada mes.

**Acceptance Scenarios**:

1. **Given** una tarjeta con corte el 15, **When** registro una compra de $300.000 el día 10 en 1 cuota, **Then** cae en el resumen del mes en curso y no genera interés.
2. **Given** la misma tarjeta, **When** registro una compra de $1.200.000 el día 20 en 6 cuotas de $230.000, **Then** la primera cuota cae en el resumen del **mes siguiente** y las 6 cuotas se distribuyen en 6 resúmenes consecutivos.
3. **Given** una compra en 6 cuotas de $230.000 sobre $1.200.000, **When** veo el consumo, **Then** la app muestra el interés total derivado ($180.000) y los meses restantes.
4. **Given** un monto ≤ 0, cuotas < 1, una cuota ≤ 0 o un concepto vacío, **When** guardo, **Then** no se guarda nada y se indica el error.
5. **Given** un consumo con cuotas ya pagadas por resúmenes anteriores, **When** intento eliminarlo, **Then** la operación se rechaza y se explica por qué.

### User Story 3 — Ver el resumen de cada tarjeta (P1)

Como usuario, quiero ver el resumen abierto (lo que llevo), el cerrado que todavía no pagué y su fecha de vencimiento, con el total discriminado.

**Acceptance Scenarios**:

1. **Given** consumos cargados en el mes en curso, **When** abro el detalle de la tarjeta, **Then** veo el resumen abierto con la lista de cuotas, el total y la fecha de cierre.
2. **Given** que el corte ya pasó y el resumen no está pagado, **When** veo la tarjeta, **Then** el resumen figura como «cerrado, pendiente de pago» con su fecha de vencimiento y un badge si está vencido.
3. **Given** un resumen pagado, **When** lo veo, **Then** figura como «pagado» con la fecha y el monto del pago.
4. **Given** una tarjeta con cargo fijo mensual configurado, **When** veo un resumen, **Then** el cargo aparece como una línea propia del total.

### User Story 4 — Pagar el resumen sin contar doble (P1)

Como usuario, quiero pagar el resumen y que ese pago sea el gasto real, para que mi libre refleje la plata que sale y no cuente el mismo dinero dos veces.

**Acceptance Scenarios**:

1. **Given** un resumen cerrado de $690.000, **When** lo pago por el total, **Then** se crea un movimiento de gasto de $690.000 en la fecha del pago, visible en Historial y en Resumen, y el resumen queda pagado.
2. **Given** un resumen cerrado, **When** intento pagarlo dos veces, **Then** la segunda operación se rechaza y no se duplica el movimiento.
3. **Given** un resumen cerrado, **When** elijo pagar menos que el total, **Then** veo antes de confirmar el costo (intereses y cargos ya incluidos, interés pendiente y meses restantes) y, al confirmar, se registra el gasto por lo pagado y **el saldo impago pasa al resumen siguiente**.
4. **Given** un pago parcial registrado, **When** miro el resumen siguiente, **Then** incluye el saldo impago anterior como línea propia.
5. **Given** que registro compras con tarjeta, **When** miro mi Historial, **Then** las compras **no** aparecen allí (el Historial es de caja: ingresos, gastos y apartados) y viven en la pestaña Tarjetas; el gasto de caja es únicamente el pago del resumen.

### User Story 5 — Avisos y libre de la quincena (P1)

Como usuario, quiero que la tarjeta no me mienta: el resumen que vence aparece en mi planificación y me avisa antes.

**Acceptance Scenarios**:

1. **Given** un resumen cerrado impago que vence dentro de la quincena en curso, **When** abro Planificación, **Then** su total aparece restado del «Libre de la quincena» como una línea de compromiso pendiente del período.
2. **Given** ese mismo resumen, **When** el vencimiento cae en una quincena futura, **Then** no resta del libre de la quincena en curso.
3. **Given** un resumen que vence en 3 días y otro que vence hoy, **When** la app está abierta, **Then** se emite una notificación de Windows por cada uno, una sola vez por día.
4. **Given** que pago el resumen, **When** vuelvo a Planificación, **Then** deja de restar del libre.
5. **Given** los consumos del mes, **When** miro «Libre de la quincena», **Then** los consumos no cargados en un resumen cerrado no lo alteran.

### User Story 6 — Cupo (P2)

Como usuario, quiero saber cuánto cupo me queda, para no pasarme.

**Acceptance Scenarios**:

1. **Given** una tarjeta con cupo $5.000.000 y $1.200.000 de capital pendiente en cuotas más un saldo impago de $100.000, **When** veo la tarjeta, **Then** el cupo usado es $1.300.000 y el disponible $3.700.000.
2. **Given** una tarjeta sin cupo configurado, **When** veo su detalle, **Then** no se muestra el indicador de cupo.

---

## Requisitos funcionales

- **FR-T01** — Alta/edición de tarjeta: nombre (obligatorio), `dia_corte` 1–28, `dia_vencimiento` 1–28, `cupo_centavos` opcional (> 0), `cargo_fijo_mensual_centavos` opcional (≥ 0), activa. Validación en dominio y CHECKs en base.
- **FR-T02** — Período de resumen: un consumo con fecha ≤ día de corte cae en el resumen del mes de la fecha; con fecha > día de corte, en el del mes siguiente. Clave `YYYY-MM`.
- **FR-T03** — Vencimiento: el primer día `dia_vencimiento` **estrictamente posterior** a la fecha de corte del resumen.
- **FR-T04** — Consumo: tarjeta, concepto, monto > 0 (capital), fecha, `cuotas` ≥ 1 y `cuota_centavos` > 0. Se derivan `interes_total = cuota × N − monto`, el período de cada cuota y los meses restantes. N = 1 ⇒ interés 0.
- **FR-T05** — Resumen derivado por (tarjeta, período): líneas de cuota con su consumo, cargo fijo del período, saldo impago anterior, total; estado `abierto` (período del corte no alcanzado), `cerrado` (corte pasado), `pagado`; vencimiento y días restantes. Un resumen cerrado impago vencido se muestra como vencido.
- **FR-T06** — Pago del resumen: monto > 0, ≤ total; crea **un** movimiento de gasto real con la fecha del pago, deja el resumen como pagado y, si fue parcial, registra el saldo impago que arrastra al resumen siguiente. Operación atómica e idempotente por (tarjeta, período): un segundo pago se rechaza sin crear movimientos.
- **FR-T07** — Doble conteo: los consumos con tarjeta **no son movimientos**. `movements` sigue siendo la caja (ingresos, gastos, apartados) y las compras con tarjeta viven solo en `tarjeta_consumos`, visibles en la pestaña Tarjetas. El único gasto de caja de una tarjeta es el pago del resumen (C1), así el mismo dinero no puede contarse dos veces por diseño.
- **FR-T08** — Planificación: los resúmenes cerrados impagos restan del «Libre de la quincena» de la quincena donde cae su vencimiento, como línea propia; no alteran el cálculo vigente de movimientos, apartados ni compromisos (regresión de 003 exigida).
- **FR-T09** — Recordatorio: notificación cuando el resumen impago vence hoy y cuando faltan exactamente 3 días, una vez por día por resumen, integrada al loop periódico existente sin romper los recordatorios de 002 ni 008.
- **FR-T10** — Cupo: usado = capital pendiente de los consumos no saldados + saldos impagos; disponible = cupo − usado. Sin cupo configurado no se muestra.
- **FR-T11** — Persistencia local: migración `006_tarjetas.sql`, idempotente, `user_version = 6`, compatible con bases 001–005 sin pérdida de datos.

## Fuera de alcance

- Revolving con porcentaje de pago mínimo, intereses sobre saldo impago e intereses de mora (C6: en este modelo el interés ya está en las cuotas y no se recalcula).
- Cálculo de la cuota con una tasa (TEA) o sistema francés: la cuota la declara el banco (C5).
- Avances en efectivo, compras en moneda extranjera, diferidos especiales, promociones sin interés por plazo.
- Conciliación con el banco o descarga de extractos; la app nunca afirma que su total coincide con el del banco.
- Multi-tarjeta en una misma compra (compartir una cuota entre dos tarjetas).
- Edición o eliminación de un pago ya registrado desde la pestaña Tarjetas (se hace desde Historial, 001).
