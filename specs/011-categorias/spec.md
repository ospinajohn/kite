# Feature Specification: Categorías de movimientos

**Feature Branch**: `experimento/ui-ux` (work-units propios)
**Created**: 2026-12-05
**Status**: Implementado y verificado (verificador independiente sin bloqueantes; migración probada sobre la base real)
**Bitácora**: `odd/tasks/categorias.md`.

Cada gasto guarda su categoría. Antes el selector «Categoría» del registro era decorativo: el backend no tenía categorías y no se guardaba nada. Ahora la categoría se guarda, se puede editar, se ve en Movimientos y Resumen agrupa por ella.

---

## Qué ves ahora

| Dónde | Qué cambia |
| --- | --- |
| **Registro rápido** | Un gasto con efectivo o débito guarda la categoría elegida. Se sugiere sola mientras escribís el concepto («bus» → Transporte, con las mismas palabras que Análisis; Alimentación si no reconoce ninguna) y deja de cambiar cuando la elegís a mano. Un ingreso se guarda como «Ingreso» sin preguntar, también cuando se registra escribiendo. Con tarjeta no se pide (es una compra de la tarjeta, no un movimiento). |
| **Movimientos › Lista** | Cada movimiento muestra su categoría como etiqueta; el detalle también. |
| **Editar un gasto** | Selector para cambiar o quitar la categoría. Ingresos y apartados no lo muestran. |
| **Movimientos › Análisis** | Agrupa por categoría. Un movimiento viejo sin categoría se deduce del concepto con **los mismos nombres** («Uber» cae en Transporte); los apartados tienen su propio grupo. |

## Categorías

Lista fija, guardada como clave estable (la pantalla muestra el nombre):

| Clave | Nombre | Para |
| --- | --- | --- |
| `alimentacion` | Alimentación | gastos |
| `transporte` | Transporte | gastos |
| `vivienda` | Vivienda y servicios | gastos |
| `ocio` | Ocio | gastos |
| `salud` | Salud | gastos |
| `otro` | Otro | gastos |
| `ingreso` | Ingreso | ingresos |

Reglas: un gasto no puede ser «ingreso», un ingreso solo puede ser «ingreso» y un apartado no lleva categoría.

## Datos

- **Migración 008**: columna `movements.categoria` opcional con la lista anterior. Se agrega solo si falta; `user_version = 8`. Los movimientos existentes quedan sin categoría; no se pierde ningún dato.
- Comandos `register_expense`, `register_income` y `edit_movement` aceptan `categoria` opcional. Editar sin categoría la conserva; vacía la borra.

## Arreglos incluidos

- El registro y la edición **avisan cuando no se guarda** (por ejemplo, fecha futura). Antes respondían OK aunque no se hubiera guardado nada.

## Pendiente

- [x] Verificador independiente de la migración 008 contra bases reales (sus pruebas quedan en `test_migration_008_probes`).
- [ ] Los movimientos automáticos (pago de compromisos, gastos programados, pago de resúmenes de tarjeta) quedan sin categoría en esta entrega.
- [ ] Fallo previo ajeno: el test `sin_tarjetas_el_plan_es_identico_con_y_sin_puerto` (feature 009) depende de la fecha y falla los primeros días del mes.
