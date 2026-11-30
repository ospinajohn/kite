# Feature: Rediseño B — línea de la quincena y navegación en 4 pestañas

Diseño de referencia: canvas «Kite — 3 propuestas UX» (artifact privado del usuario), tableros B2*. Implementar en el stack real (`src-tauri/dist/index.html`, CSS/JS inline), mapeando a componentes existentes sin copiar el HTML de los tableros.
Rama: `experimento/ui-ux`. Entrega por etapas (una entrega por etapa). Tests: `cargo test --workspace` (backend); la UI no tiene runner automatizado (verificación manual en la app).

## Specs

- S1: «esta nueva version de la tabla me parece genial. Perfecta implementemos, tienes claro de los liesos que se va inplementar ?» — alcance elegido: «Por etapas (Recomendado)»: «Primero solo la gráfica interactiva en el Dashboard actual (Día a día + A dónde va la plata). Después, en entregas separadas: Pagos con billetera, detalle de tarjeta, registro con tarjeta y la fusión de pestañas.» (2026-11-29)
- S2 (etapa 1, tablero `B2Grafica`): la gráfica del Dashboard muestra cuánta plata queda día por día hasta el fin de la quincena: arranca en el disponible de hoy, cada escalón es un pago agendado ese día y el último valor es el libre de la quincena. Comportamiento aprobado por el usuario:
  - frase arriba que responde sin leer la gráfica, p. ej. «Te alcanza: después de 4 pagos, el 30 te quedan $ 1.250.000»;
  - al pasar el mouse o tocar un día, línea vertical y panel «Sábado 22 nov · te quedarían $ 1.580.000 · Seguro moto − $ 156.000»;
  - etiqueta pegada a cada escalón (nombre y monto) y escala ($ 2 M, $ 1 M, $ 0);
  - «Contar la silla»: los gastos programados no generados se suman o se sacan como línea punteada y la frase se actualiza;
  - vista «A dónde va la plata»: una barra con los ingresos de la quincena partida en Gastos, Apartados, Compromisos, Tarjetas y Libre (azul); el programado contado aparece rayado;
  - «Ver como tabla» en ambas vistas.
- S3: colores solo de la paleta de Kite: «el color dorado lo podemos cambiar por otro ? es que no me cuadra» (2026-11-29). Advertencias por forma (ícono, texto), no por un tono nuevo.
- S4: alineación y simetría: «hay seccion que no son cimetricas o no estan bien alineadas» (2026-11-29); columnas que comparten borde superior e inferior por fila.
- S5 (etapa 2, tablero `B2Pagos`): Pagos con billetera de tarjetas apiladas, animada, con panel de la tarjeta seleccionada.
- S6 (etapa 3, tablero `B2Tarjeta`): detalle de tarjeta con resumen cerrado como bloque principal y «Si pagás menos» visible.
- S7 (etapa 4, tablero `B2Registro`): el registro pregunta «¿Con qué pagaste?» y con tarjeta pide cuotas y valor de cuota.
- S8 (etapa 5): fusión de pestañas en Inicio, Movimientos, Pagos y Metas, con ⚙ Ajustes.
- S9 (etapa 2): «Sí, con migración (Recomendado)»: «Dos campos opcionales nuevos en la tarjeta (últimos 4 y color entre Grafito, Azul Kite y Porcelana), editables en el formulario. Las tarjetas existentes quedan con Grafito y sin dígitos hasta que las edites. Requiere migración de la base.» (2026-11-29)

## Tasks

- T1 [S1-S4] Etapa 1: gráfica interactiva del Dashboard (Día a día + A dónde va la plata + tabla), con datos reales. Ruta: inline (sin disparador de writer: una sola unidad). RED: `test_linea_quincena` no compilaba sin `linea_quincena`; GREEN: 8/8 + 6 probes del verificador. Risk: item 6 (UI sin runner). Verificador independiente: S1-S3 cumplen, S4 medido a 1440 px; sin bloqueantes. Hecho.
- T2 [S3-S5, S9] Etapa 2: Pagos con billetera (en la pestaña Tarjetas actual hasta la fusión de la etapa 5), con últimos 4 dígitos y color por tarjeta (migración). Pendiente.
- T3 [S3,S4,S6] Etapa 3: detalle de tarjeta. Pendiente.
- T4 [S3,S7] Etapa 4: registro con tarjeta. Pendiente.
- T5 [S3,S4,S8] Etapa 5: fusión de pestañas. Pendiente.

## Log

- L1 (2026-11-29): «esta nueva version de la tabla me parece genial. Perfecta implementemos, tienes claro de los liesos que se va inplementar ?» → elección «Por etapas (Recomendado)».
- L2: T1 arranca con un explorador de solo lectura que mapea `get_planificacion` y el gráfico actual del Dashboard (más de 5 búsquedas encadenadas).
- L3 (T1, diseño): la serie se calcula en Rust (`planificacion/linea.rs`, función pura `linea_quincena`) para que la cubra `cargo test`; la UI no tiene runner. Regla: arranca en `ingresos − gastos − apartados`, cada pago resta en su fecha, lo vencido antes del primer día resta el primer día, y termina exactamente en `libre_real_centavos`. Los programados pendientes solo bajan la serie alternativa. Comando nuevo `get_linea_quincena`; `get_planificacion` comparte el helper `plan_con_tarjetas` sin cambiar su contrato.
- L4 (T1, límite conocido): el libre de Kite solo descuenta compromisos que vencen en los próximos 7 días (`vencimientos_recordar`, service.rs:214-216). La línea usa los mismos datos, así que no muestra escalones de compromisos que vencen más adelante en la quincena. Ampliar ese horizonte cambiaría el «Libre» de toda la app: decisión de producto pendiente del usuario.
- L5 (T1, UI): bloque de ancho completo arriba del Dashboard; se quitó la tarjeta del gráfico semanal y su código muerto (renderCurva, modo barras/curva, tooltips). Columnas del Dashboard con bordes inferiores alineados. Arreglo colateral: «Atrasados anteriores» leía `plan.atrasados_centavos` (inexistente) y siempre mostraba $0; ahora suma atrasados + resúmenes atrasados.
- L6 (T1, verificación manual): copia de `index.html` con `window.__TAURI__` simulado en el navegador (scratch, fuera del repo). Comprobado: línea 2.020.000 → 1.250.000; hover del 22 → «Domingo 22 nov · $ 1.130.000 · Seguro moto» con programados; titular con y sin programados; vista reparto (tramos y detalle); tabla; tema claro y oscuro; 1440 y 1100 px; etiquetas sin solaparse; columnas alineadas (1173 = 1173 px); error del backend → mensaje y recuperación; «Atrasados anteriores» − $ 170.000.
- L7 (T1, verificación independiente): `cargo test --workspace` sin fallos; `cargo clippy --workspace -- -D warnings` limpio (`--all-targets` falla solo en archivos previos ajenos al cambio). Sin bloqueantes. Correcciones aplicadas de sus avisos: escala con todo en cero (`$ 1`) → techo por defecto de `niceMax`; marca intermedia exacta («$ 1,25 M», `dlCompacto`); etiquetas no se acomodan con el Dashboard oculto y se reacomodan al cambiar el ancho. Se sumaron sus 6 probes como `tests/test_linea_quincena_probes.rs`. Pendiente de confirmar con el usuario: «Ver como tabla» muestra la tabla día a día también en la vista de reparto.
- L8 (2026-11-29): «me parece que esta perfecto, continuemos». Etapa 2: «Sí, con migración (Recomendado)» (S9).
