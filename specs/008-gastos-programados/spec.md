# Feature Specification: Gastos programados con recordatorio

**Feature Branch**: `experimento/ui-ux` (work-units propios)
**Created**: 2026-11-21
**Status**: Aprobado — decisiones C1–C5 acordadas con el líder; C6 derivada de C2
**Predecessors**: `002-compromisos-recurrentes` (recurrencia y notificaciones), `003-planificacion-quincenal` (libre de la quincena / libre real), `005-ahorro-metas` (apartados). Ninguna se modifica: esta feature **no** toca el cálculo del libre.

**Input**: User request: «Hola me gustaria agregar lo de programar un gasto porque puede que la proxima quincena quiera comrpar algo o algo parecido, y seria interesante tener recordatorio o notivifacion relacionado a eso» (2026-11-21).

---

## Decisiones de la sesión de clarificación (2026-11-21)

- **C1 — Gasto programado = gasto de una sola vez con fecha futura.** No es recurrente (la recurrencia es 002 Compromisos) ni es un apartado (005). Se registra con concepto, monto y fecha. [APROBADO]
- **C2 — No reserva dinero.** Mientras está pendiente **no** resta del «Libre de la quincena» ni del «Libre real»; solo se lista y avisa. Cita del líder: «quiero que sea como que avise, pero el dia que llegue yo pueda hacer de generar el gasto para descontar porque puede ser que lo programe pero al final no lo haga realidad por x razon». [APROBADO]
- **C3 — Confirmar genera el gasto real con monto editable.** Al confirmar se propone el monto programado, el usuario lo puede corregir y recién entonces se crea el movimiento de gasto (mismo espíritu que «Registrar pago» de 002). [APROBADO]
- **C4 — Recordatorio el día y 3 días antes.** Notificación de Windows en ambos momentos más badge en la sección. [APROBADO]
- **C5 — Ubicación UI: sección dentro de la pestaña Planificación.** [APROBADO]
- **C6 — Programado vencido sin confirmar.** Queda como «atrasado» (visible en la lista y en el badge) sin efecto alguno sobre los números; el usuario puede confirmarlo tarde o descartarlo. [DERIVADO de C2]

---

## User Scenarios & Testing

### User Story 1 — Programar un gasto futuro y verlo en Planificación (P1)

Como usuario, quiero anotar «la próxima quincena quiero comprar X» con monto y fecha, para no olvidarme y verlo junto a mi planificación.

**Acceptance Scenarios**:

1. **Given** la pestaña Planificación abierta, **When** abro la sección «Gastos programados» y creo uno con concepto «Auriculares», monto $80.000 y fecha del 30/11, **Then** aparece en la lista ordenado por fecha con su estado («próximo», «hoy» o «atrasado»).
2. **Given** un gasto programado pendiente con fecha dentro de la quincena en curso, **When** miro «Libre de la quincena» y «Libre real», **Then** esos valores **no cambian** por su existencia, y la sección lo declara explícitamente («no descuenta del libre hasta que lo generes»).
3. **Given** un concepto vacío, un monto ≤ 0 o una fecha inválida, **When** intento guardar, **Then** no se guarda nada y se indica qué dato falta o es inválido.
4. **Given** un gasto programado pendiente, **When** lo edito (concepto, monto o fecha), **Then** la lista refleja los nuevos valores y el estado se recalcula.
5. **Given** que cierro y reabro la app, **When** vuelvo a Planificación, **Then** el gasto programado sigue ahí (persistencia local SQLite).

### User Story 2 — Recibir el recordatorio (P1)

Como usuario, quiero que la app me avise 3 días antes y el mismo día, para decidir con tiempo si lo hago o no.

**Acceptance Scenarios**:

1. **Given** un gasto programado pendiente cuya fecha es hoy, **When** la app está abierta, **Then** se emite una notificación de Windows que nombra el concepto y el monto, una sola vez en el día.
2. **Given** un gasto programado pendiente que vence en 3 días, **When** la app está abierta, **Then** se emite una notificación anticipada («en 3 días»), una sola vez en el día.
3. **Given** un gasto programado que vence en 10 días, **When** la app está abierta, **Then** no se emite notificación (solo aparece en la lista).
4. **Given** que la notificación ya se emitió hoy, **When** transcurre otro ciclo de chequeo, **Then** no se repite hasta el día siguiente.
5. **Given** compromisos con vencimiento hoy (002), **When** convive con gastos programados, **Then** las notificaciones de compromisos siguen funcionando igual que antes.

### User Story 3 — Generar el gasto el día que corresponde (P1)

Como usuario, quiero que el día señalado pueda convertir el programado en un gasto real, corrigiendo el monto, porque el precio final puede haber cambiado o decidí no hacerlo.

**Acceptance Scenarios**:

1. **Given** un gasto programado pendiente (hoy o atrasado), **When** elijo «Generar gasto», **Then** veo el monto programado precargado y editable, y una fecha de movimiento (por defecto hoy, editable).
2. **Given** el formulario de confirmación con monto > 0, **When** confirmo, **Then** se crea un movimiento de gasto real visible en Historial y en el Resumen, y el programado pasa a «confirmado».
3. **Given** un gasto programado ya confirmado, **When** intento confirmarlo otra vez, **Then** la operación se rechaza y no se duplica el movimiento.
4. **Given** un monto ≤ 0 en la confirmación, **When** confirmo, **Then** no se crea nada y se indica el error.

### User Story 4 — Descartar un programado que no se concretó (P2)

Como usuario, quiero poder descartar un gasto programado sin borrar historial, porque puedo haber cambiado de idea.

**Acceptance Scenarios**:

1. **Given** un gasto programado pendiente, **When** lo descarto, **Then** sale de la lista de pendientes, deja de contar en el badge y deja de notificar, y no se crea ningún movimiento.
2. **Given** un gasto programado descartado, **When** vuelvo a abrir la app, **Then** no reaparece como pendiente ni genera notificaciones.

---

## Requisitos funcionales

- **FR-G01** — Alta de gasto programado: concepto (obligatorio, no vacío), monto en centavos (> 0) y fecha (válida). Validación en dominio y en base (CHECKs).
- **FR-G02** — Sin efecto en los cálculos: un gasto programado pendiente o descartado no altera «Libre de la quincena», «Libre real», totales del Resumen ni apartados de metas (C2).
- **FR-G03** — Confirmar crea exactamente un `Movement::Gasto` con concepto, monto editable (> 0) y fecha; el programado pasa a `confirmado` guardando la referencia al movimiento, y una segunda confirmación se rechaza sin efectos.
- **FR-G04** — Recordatorio: notificación cuando la fecha es hoy y cuando faltan 3 días, una vez por día y por gasto, integrada al chequeo periódico existente de 002.
- **FR-G05** — Estado visual derivado: `atrasado` (fecha < hoy), `hoy`, `proximo` (falta ≤ 3 días), `pendiente` (resto). Badge de la sección = atrasados + hoy.
- **FR-G06** — Descartar: el gasto pasa a `descartado`, sale de la lista de pendientes, del badge y de los recordatorios; no crea movimientos.
- **FR-G07** — Sección en Planificación con lista ordenada por fecha ascendente, etiqueta explícita de que no descuenta del libre, y total pendiente informativo (suma de montos pendientes, marcado como informativo).
- **FR-G08** — Persistencia local en SQLite con migración `005_gastos_programados.sql`, idempotente, `user_version = 5`, compatible con bases 001–004 existentes (sin pérdida de datos).

## Fuera de alcance

- Recurrencia de cualquier tipo (es 002), incluidos «programados por cuotas».
- Reservar/apartar dinero para un programado o descontarlo del libre antes de confirmarlo (C2).
- Editar o eliminar el movimiento creado desde la sección (se hace desde Historial, 001).
- Recordatorios por correo, push externo o sonido; no hay scheduler fuera de la app.
- Cambiar la ventana de 7 días de los compromisos (002): el programado usa su propia ventana de 3 días.
- Historial completo de programados confirmados/descartados como pantalla propia (se muestra el estado en la lista).
