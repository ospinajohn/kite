# Kite — Roadmap de features

Índice de features planificadas. El MVP (registro/consulta/corrección/resumen) está especificado en
`specs/001-registro-consulta-movimientos/` y su cierre de empaquetado (E6: cargo-dist, MSI, tag v1.0.0)
queda **al final de esta lista**, a decisión del líder.

| # | Feature | Spec | Estado |
| --- | --- | --- | --- |
| 001 | Núcleo de registro y consulta de movimientos (MVP) | `001-registro-consulta-movimientos/` | Implementado (E1–E5); ESC-01..09 validados manualmente (2026-11-21), ESC-10 no aplica; E6 de empaquetado diferido al final |
| 002 | Compromisos recurrentes + recordatorios de pago | `002-compromisos-recurrentes/` | Implementado (modelo, storage, app, UI, notificaciones); pendiente validación manual |
| 003 | Planificación por quincena y dinero libre | `003-planificacion-quincenal/` | Implementado (config, cálculo, comando, UI); pendiente validación manual |
| 005 | Ahorro y metas | `005-ahorro-metas/` | Implementado (migración 004, metas/apartados, planificación, UI); pendiente validación manual y revisiones nativas diferidas |
| 006 | Evaluación del impacto de nuevas deudas | `006-evaluacion-impacto-deudas/` | Implementado (simulador sin persistencia: calendario, escenario por quincena, conflictos con compromisos e impacto en metas; UI desde Planificación); pendiente validación manual |
| 007 | Cierre MVP: empaquetado y release v1.0.0 | tasks E6 de 001 | Diferido al final |
| 008 | Gastos programados con recordatorio (gasto futuro de una sola vez) | `008-gastos-programados/` | Implementado (migración 005, dominio/puerto/storage, comandos, notificación a 3 días y el día, sección en Planificación); no reserva dinero; pendiente validación manual |
| 009 | Tarjetas de crédito (resumen, cuotas, cupo y pago) | `009-tarjetas-credito/` | Implementado (migración 006, tarjetas/consumos/pagos, resumen derivado por período, pago atómico total o parcial, pestaña Tarjetas, resta del libre en la quincena del vencimiento y notificación a 3 días y el día); sin revolving ni mora por decisión C6; pendiente validación manual |
| 010 | Rediseño B: la quincena primero, 4 pestañas | `010-rediseno-b/` | Implementado (línea de la quincena, billetera de tarjetas con migración 007, detalle de tarjeta, registro con tarjeta, Inicio/Movimientos/Pagos/Metas + Ajustes); pendiente validación manual en Tauri |
| 011 | Categorías de movimientos | `011-categorias/` | Implementado (migración 008, registro, edición, Movimientos y Resumen); pendiente verificación independiente de la migración y validación manual |

La feature **004** (gestión de préstamos por cobrar) fue **eliminada** por decisión del líder
(2026-11-21): no forma parte del producto. Los números 005-007 se conservan para no romper las
referencias existentes en specs, migraciones y commits.

## Ideas sin fecha (del contexto original, requieren spec propio)

- Búsqueda por texto del concepto y filtros avanzados
- Exportación y restauración de respaldos
- Sincronización, multi-dispositivo, autenticación
- Implementación del parser con IA (hoy: regex)
