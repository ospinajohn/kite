# bandeja-celular — gastos desde el iPhone por una hoja de Google
Objetivo: anotar un gasto con un atajo del iPhone y confirmarlo después en Kite. Rama: `feat/bandeja-celular` (desde `feat/plan-programados`). Entrega: ask-on-risk.
Tests: `cargo test` (backend), `node --test celular/` (Apps Script), navegador con mock de `__TAURI__` (frontend).

## Specs

Fuera de alcance por ahora: leer correos de Bancolombia y avisar de posibles duplicados (etapa 2, con correos reales).

- S1 — Script de Google (`agregar`, `pendientes`, `marcar`): cada gasto queda en la hoja con ID único y estado "Pendiente". La clave del celular (`cel_…`) solo agrega; leer y marcar exige la de Kite (`kite_…`). El texto nunca se interpreta como fórmula.
- S2 — Kite trae los pendientes al abrirse: "¿qué hay pendiente?". Los guarda en su base; el mismo ID nunca entra dos veces.
- S3 — "Nada se registra sin que lo confirmes": confirmar crea el gasto (o el consumo de tarjeta) una sola vez, y marca la fila "Importado". "Si ese aviso falla, el ID evita que se registre dos veces": se reintenta en la siguiente sincronización.
- S4 — Descartar un pendiente no crea ningún gasto y tampoco vuelve a aparecer.
- S5 — Sin internet, Kite abre igual y muestra lo último que trajo.
- S6 — Ajustes › Celular: "un lugar en Ajustes para pegar la URL y la clave". Solo acepta URL de Apps Script; la clave nunca vuelve a la interfaz.
- S7 — Inicio: "Del celular: 1 gasto por revisar"; al abrirlo "ya viene lleno" el formulario. Diseño: 3 opciones en canvas y elige el usuario.
- S8 — Guía: crear la hoja, publicar el script y armar el atajo del iPhone (4 acciones).
- S10 — Revisar juntos: «Revisar» abre una lista con todos los pendientes, categoría sugerida y medio de pago por fila; un solo botón guarda los elegidos. Si uno falla, los demás se guardan y ese queda con su motivo. Tocar un gasto abre el formulario completo.

## Tasks

| ID | Specs | Ruta | Estado | Commit |
|---|---|---|---|---|
| T1 | S1 | inline | hecho (RED: falta Codigo.gs; GREEN: node --test 6/6) | feat(celular) script |
| T2 | S2, S3, S4, S5 | inline | hecho (RED: no existe kite::bandeja; GREEN: test_bandeja 8/8) | feat(bandeja) backend |
| T3 | S6 | inline | hecho (navegador con mock: clave mala, conectar, desconectar) | feat(ajustes) |
| T4 | S8 | inline | hecho (sin probar en un iPhone ni con una cuenta de Google reales) | feat(celular) script |
| T5 | S7 | inline | hecho (navegador con mock: aviso, 1 de 3, doble envío, error de guardado, tarjeta, descartar, sin internet, claro y oscuro) | feat(inicio) |
| T6 | S10 | inline | hecho (navegador con mock) | feat(inicio) lista |

## Log

- L1 (2026-12-24) usuario: "es iphone, pero como llegaria hasta nuestra app entonces ?" y, tras la explicación del recorrido y la propuesta de terminar `feat/plan-programados` y arrancar la bandeja en una rama nueva: "adelante por favor"
- L2 (2026-12-24) base: `v8_real_sube_a_9_sin_tocar_nada_mas` falla desde antes (ver revision-ux L5); el resto pasa.
- L3 (2026-12-24) HTTP: `reqwest` + `rustls` con ring, los mismos que ya trae tauri-plugin-updater (no se compila nada nuevo).
- L4 (2026-12-24) checks: `cargo test --no-fail-fast` 44 binarios, 385 pasan, 1 falla (la de L2). TLS real contra script.google.com con una URL inventada: responde el error esperado.
- L5 (2026-12-24) Risk: item 2 (clave guardada en Kite.db y enviada a Google). Mitigación: la URL solo puede ser de script.google.com, la clave no vuelve a la interfaz y los errores HTTP no incluyen la URL.
- L6 (2026-12-24) usuario, tras ver el canvas (https://claude.ai/artifact/82suGyfsXWCL2teiZy5MUP): "si por la a por favor". Acordado: Inicio queda igual salvo el aviso, que solo aparece si hay gastos; el registro a mano no cambia.
- L7 (2026-12-24) `register_income` no recibe `bandeja_id`: el atajo solo anota gastos.
- L8 (2026-12-24) verificador independiente (riesgo item 2): 1 bloqueante y 4 menores. Corregidos: doble clic en «Guardar y seguir» guardaba el siguiente sin revisar; cerrar el modal mientras guarda daba un error falso; la hoja dejaba de aceptar gastos al llenarse; «empezar de cero» los hacía reaparecer. RED/GREEN en test_bandeja y Codigo.test.js; los dos de interfaz, reproducidos en navegador con guardado de 5 ms y 300 ms.
- L9 (2026-12-24) aceptado sin corregir: si el proceso muere en los milisegundos entre cerrar el pendiente y registrar el gasto, queda «Importado» en la hoja sin movimiento en Kite. La fila sigue en la hoja.
- L10 (2026-12-24) cierre: 44 binarios, 385 pasan, 1 falla (L2); node 7/7. Revisión nativa no corrida: `managed_assets_outdated`, pide `gentle-ai sync` (configuración global, requiere permiso del usuario). Pendiente del usuario: prueba real con Google y iPhone, push/PR.
- L11 (2026-12-25) usuario: "pero seria mejor leeor desde un mesaje porque cuando yo pago ahi si sale el menaje de sms y no un correo". Reemplaza la etapa 2 por correo. Mandó capturas de SMS reales: compra con débito, transferencia a cuenta, transferencia a llave y pago recibido.
- L12 (2026-12-25) S9: acción `sms` en el script (clave del celular): lee valor, detalle y fecha; no guarda el texto; ignora ingresos y códigos. Sin cambios en Kite. Un SMS repetido no se deduplica: dos pasajes iguales en el mismo minuto son reales. RED/GREEN en Codigo.test.js con datos inventados. Sin probar en iPhone: que «Entrada del atajo» lleve el texto completo.
- L13 (2026-12-25) prueba real del usuario: un SMS de compra llegó al iPhone, la automatización lo envió y se guardó. «Entrada de atajo» lleva el texto completo. Falta: la automatización de transferencias, confirmar en Kite y cambiar las dos claves (quedaron expuestas en el chat).
- L14 (2026-12-25) el usuario pidió no repetir la automatización: una sola con la frase `ste $`. Probada por él con una compra y una transferencia de ejemplo: ambas en la hoja con valor, fecha y detalle correctos. Falta: revisarlas en Kite y cambiar las claves.
- L15 (2026-12-25) usuario: "la visual de cuando llega a kite lo que se ponga en la tabla no esta bien porque por jemplo si son 3 toca que darle el proceso compleot". Vio 3 opciones en el canvas, pidió verlas "con la app completa" y eligió la 1 (lista y guardar todos). Reemplaza el recorrido uno por uno («1 de 3», «Guardar y seguir»).
- L16 (2026-12-25) checks de T6 en navegador: categorías sugeridas, tarjeta a 1 cuota, abrir y volver del formulario sin perder lo elegido, guardar uno, descartar y cancelar, doble clic, fallo parcial, desmarcar uno, gasto sin concepto, 9 gastos a 800×560, claro y oscuro, registro a mano igual que antes. Sin cambios en Rust. Risk: item 6 (la interfaz no tiene pruebas automáticas).
