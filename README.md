<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="Kite Logo" width="96" height="96" />
  <h1>Kite</h1>
  <p><strong>Gestor de finanzas personales para Windows — simple, rápido y 100% offline.</strong></p>

  <p>
    <a href="https://github.com/ospinajohn/kite/releases/latest">
      <img src="https://img.shields.io/github/v/release/ospinajohn/kite?label=Descarga&color=2563eb&style=for-the-badge" alt="Último Release" />
    </a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0a0a0a?style=for-the-badge&logo=windows" alt="Windows 10/11" />
    <img src="https://img.shields.io/badge/Tauri%20v2-Rust%20%2B%20SQLite-0a0a0a?style=for-the-badge&logo=rust" alt="Tauri v2 + Rust" />
    <img src="https://img.shields.io/badge/100%25-Offline-10b981?style=for-the-badge" alt="100% Offline" />
  </p>
</div>

## Descarga e instalación

Descargá el instalador más reciente desde [**GitHub Releases**](https://github.com/ospinajohn/kite/releases/latest):

| Plataforma | Instalador | Notas |
| --- | --- | --- |
| **Windows 10 / 11 (x64)** | [**`Kite_*_x64-setup.exe`**](https://github.com/ospinajohn/kite/releases/latest) *(Recomendado)* | Instalador rápido con asistente en español y logo oficial |
| **Windows 10 / 11 (x64)** | [**`Kite_*_x64_en-US.msi`**](https://github.com/ospinajohn/kite/releases/latest) | Paquete MSI estándar de Windows |

> **Requisito:** WebView2 (ya viene incluido en Windows 10 y Windows 11).

## Características

- Registro de gastos e ingresos (formulario + mensaje interpretado)
- Historial ordenado por fecha con filtro de rango opcional
- Corrección de movimientos (editar/eliminar con confirmación)
- Resumen de período con totales (Balance registrado)
- **Compromisos recurrentes** (arriendo, suscripciones, cuotas) con recordatorios y notificación de Windows
- **Planificación por quincena**: día de corte configurable, «Libre de la quincena» y «Libre real» (estimados según lo registrado)
- **Ahorro y metas**: metas con monto objetivo, progreso, fecha/ritmo opcional y apartados (tipo propio, no cuentan como gasto/ingreso y restan del libre estimado)
- **Simulador de impacto de nuevas deudas**: escenario «qué pasaría si» (sin guardar) que muestra efecto sobre el libre quincenal/real, conflictos con compromisos e impacto en metas
- **Gastos programados**: compras futuras de una sola vez con recordatorio (notificación 3 días antes y el día), que no descuentan del libre hasta que generás el gasto real con el monto corregido
- **Tarjetas de crédito**: varias tarjetas con día de corte, vencimiento y cupo; consumos en una o N cuotas (con el valor de cuota del banco), resumen mensual por tarjeta, pago del resumen (total o parcial con el costo a la vista) y aviso 3 días antes del vencimiento. El consumo no descuenta del libre: lo hace el pago del resumen, así el mismo dinero no se cuenta dos veces
- **Línea de la quincena**: en Inicio, cuánto te queda día por día hasta el fin de la quincena, con cada pago agendado, y a dónde va la plata de tus ingresos
- **Deseos**: en Metas, una lista de lo que quieres comprar a futuro, ordenada a mano. Cada deseo muestra cuántos días lleva en la lista; el primero, en cuántas quincenas lo tendrías con lo que te sobra. Sale de la lista como meta, como compra programada o descartado («Descartaste deseos por $ … este año»). No descuenta del libre
- **Categorías**: cada gasto guarda su categoría (Alimentación, Transporte, Vivienda y servicios, Ocio, Salud, Otro); Movimientos y su análisis agrupan por ella
- Persistencia local en SQLite (offline, sin servicios externos)
- Un solo usuario, sin autenticación

## Requisitos

- Windows 10/11 (x64 o ARM64)
- WebView2 (incluido en Windows 10/11)

## Instalación

1. Descargar el instalador `.msi` o el ejecutable portable `.exe`
2. Ejecutar e instalar/ejecutar

## Uso

La isla superior tiene 4 pestañas — **Inicio**, **Movimientos**, **Pagos** y **Metas** — más **⚙ Ajustes**. Algunas pestañas tienen vistas debajo de la isla (por ejemplo, Lista | Análisis).

1. **Registrar**: «+ Gasto» o «↑ Ingreso» en Inicio, o **Registro rápido (Ctrl+K o Ctrl+Space)** para escribir un movimiento, por ejemplo:
   - `gasté 18 mil en almuerzo`
   - `recibí 1.500.000 de pago quincena`
   Al registrar un gasto elegís la **categoría** y **¿Con qué pagaste?**: efectivo o débito, o una de tus tarjetas. Con tarjeta indicás las cuotas y la cuota del banco, y antes de guardar ves que no resta de esta quincena, en qué resumen cae la primera cuota y el cupo que te queda. Si algo no se puede guardar (por ejemplo, una fecha futura), la app te dice por qué.
2. **Inicio › Resumen**: «¿Te alcanza hasta el 30?». La **línea de la quincena** muestra cuánto te queda cada día: arranca en lo disponible, baja con cada pago agendado y termina en tu libre real. Pasá el mouse por un día para ver el detalle; «Contar programados» suma tus compras programadas; «A dónde va la plata» reparte tus ingresos. Debajo: **Para hoy** (atrasados y lo que vence hoy, con «Pagar»), **Ritmo sugerido** por día y tu meta con «Apartar dinero».
3. **Inicio › Planificar quincena**: «Libre de la quincena» y «Libre real» con su desglose, navegación ‹ Anterior / Hoy / Siguiente › y el **simulador de impacto** de una nueva deuda (escenario sin guardar).
4. **Movimientos**: **Lista** con tus movimientos por fecha, su categoría y filtros; tocá uno para ver el detalle, editarlo (monto, concepto, fecha y categoría) o eliminarlo. **Análisis** con los totales del período y el gasto por categoría.
5. **Pagos**: todo lo que sale después, en una página.
   - **Tarjetas de crédito**: billetera de tarjetas apiladas; tocá una para traerla al frente y ver su resumen a pagar, lo que llevás y el cupo. Cada tarjeta tiene corte, vencimiento, cupo, color y últimos 4 dígitos opcionales. En el detalle, el resumen a pagar se paga **total** por defecto; «Si pagás menos» muestra antes de confirmar el saldo que pasa al mes siguiente y los intereses. Los consumos se cargan con el valor de la cuota del banco y la app deriva el interés (`cuota × N − monto`). El consumo no descuenta del libre: lo hace el pago del resumen, que resta en la quincena de su vencimiento.
   - **Compromisos** recurrentes (mensual o quincenal; indefinido, fecha fin o N cuotas) con filtros Todos, Recurrentes, Cuotas y Pausados. Al abrir la app, los que vencen hoy generan una notificación de Windows; la pestaña Pagos muestra un badge con los atrasados y los de hoy.
   - **Gastos programados**: compras futuras de una sola vez con aviso 3 días antes y el día. No descuentan del libre hasta que usás «Generar gasto».
6. **Metas**: metas de ahorro con monto objetivo y fecha opcional, apartados (restan del libre estimado sin contar como gasto) y progreso.
   - **Deseos**: anota lo que quieres comprar (precio y nota opcionales), ordénalo con ↑ ↓ y, cuando decidas, conviértelo en meta, prográmalo o descártalo con «Ya no lo quiero».
7. **⚙ Ajustes**: día de corte de la quincena (1–28).

## Interfaz

- Isla flotante con las 4 pestañas, el registro rápido, Ajustes y el cambio de tema claro/oscuro.
- Paleta de Kite: neutros, bloque grafito y un acento azul. Las advertencias se marcan con ícono y texto, no con colores nuevos.
- Animaciones suaves (billetera, línea de la quincena) que se apagan si el sistema pide reducir el movimiento.

## Atajos de teclado

- `Ctrl+K` / `Ctrl+Space` - Abrir el lanzador de registro rápido
- `Enter` - Interpretar el mensaje escrito en el lanzador
- `Esc` - Cerrar el lanzador o cancelar la confirmación

## Datos

Los datos se guardan en `%APPDATA%\Kite\Kite.db` (SQLite).
El archivo es portable - copiarlo respalda toda la información.
Si existe una base `pocketflow.db` de la versión anterior, Kite la copia automáticamente a la nueva ubicación al arrancar (sin modificar la original).

## Desarrollo

```bash
# Clonar repositorio
git clone <repo>

# Compilar en desarrollo
cargo tauri dev

# Compilar release
cargo tauri build --release

# Ejecutar tests
cargo test --workspace

# Ver cobertura
cargo llvm-cov --html --open
```

## Arquitectura

- **Tauri v2** + **Rust** + **Leptos** (WebView2)
- **SQLite** (rusqlite) para persistencia local
- **Regex** para interpretación de mensajes
- Arquitectura Ports & Adapters (Hexagonal)

## Licencia

Proyecto personal - Sin licencia pública
