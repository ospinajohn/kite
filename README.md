<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="Logo de Kite" width="88" height="88" />
  <h1>Kite</h1>
  <p><strong>¿Te alcanza hasta el fin de la quincena? Kite te lo dice día por día.</strong></p>
  <p>Finanzas personales para Windows. Gratis, sin cuenta y con tus datos en tu PC.</p>

  <p>
    <a href="https://github.com/ospinajohn/kite/releases/latest">
      <img src="https://img.shields.io/github/v/release/ospinajohn/kite?label=Descargar&color=2563eb&style=for-the-badge" alt="Descargar la última versión" />
    </a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0a0a0a?style=for-the-badge" alt="Windows 10 y 11" />
  </p>

  <a href="docs/video/kite.mp4">
    <img src="docs/video/kite.gif" alt="Demostración: llega el SMS de una compra, el gasto aparece en Kite, se guarda con un clic, se anota otro escribiéndolo y se ve cuánto queda hasta el fin de la quincena" width="900" />
  </a>
  <p><a href="docs/video/kite.mp4">Ver el video en alta calidad (46 s)</a></p>
</div>

## La quincena de un vistazo

Lo que tienes hoy, menos lo que falta por pagar: eso es lo que te queda.

<img src="docs/capturas/inicio.png" alt="Inicio de Kite: lo que tienes hoy, lo que falta por pagar y lo que tendrás al final de la quincena, con una gráfica día a día" width="900" />

## Pagas con el banco y el gasto llega solo a Kite

Con un iPhone y Bancolombia, el SMS de cada compra o transferencia termina en Kite. Tú solo revisas la lista y guardas todo con un clic.

<img src="docs/capturas/celular.png" alt="Lista de gastos del celular con categoría sugerida, medio de pago y un botón para guardarlos todos" width="900" />

1. Pagas y te llega el SMS del banco.
2. Tu iPhone anota el valor, el comercio y la fecha en una hoja de **tu** Google Drive. El PC puede estar apagado.
3. Abres Kite, revisas y guardas. Nada se registra sin que lo confirmes.

Es opcional y no tiene costo. **[Cómo configurarlo, paso a paso →](celular/GUIA.md)**

## Qué más puedes hacer

| | |
|---|---|
| <img src="docs/capturas/pagos.png" alt="Pagos: próximos vencimientos y tarjetas de crédito" /> | <img src="docs/capturas/metas.png" alt="Metas de ahorro con su avance y lista de deseos" /> |
| **Pagos y tarjetas.** Lo que vence hoy, esta semana y este mes, con aviso de Windows. | **Metas y deseos.** Aparta dinero, mira si vas a ritmo y deja enfriar 30 días lo que quieres comprar. |
| <img src="docs/capturas/movimientos.png" alt="Historial de movimientos con filtros y categorías" /> | <img src="docs/capturas/planificar.png" alt="Planificación de la quincena" /> |
| **Movimientos.** Busca, filtra y mira en qué categoría se va la plata. | **Planificar la quincena.** Lo que te queda libre después de pagar todo, también en las próximas quincenas. |

Y con `Ctrl+K` anotas un gasto escribiéndolo: `gasté 18 mil en almuerzo`.

El detalle de cada pantalla está en el **[manual](docs/MANUAL.md)**.

## Instalar

1. Descarga `Kite_…_x64-setup.exe` de la [última versión](https://github.com/ospinajohn/kite/releases/latest).
2. Ábrelo y sigue el asistente en español.
3. Kite te pide tu nombre y el día de corte, y listo.

Las próximas versiones se instalan desde **Ajustes › Actualizaciones**.

## Tus datos

- Se guardan solo en tu PC, en `%APPDATA%\Kite`. No hay cuenta ni servidor de Kite.
- Kite usa internet para buscar actualizaciones y, si conectas el celular, para leer tu hoja de Google. Todo lo demás funciona sin conexión.
- **Copia de seguridad:** cierra Kite y copia todos los archivos `Kite.db*` de esa carpeta, no solo `Kite.db`.

## Para desarrolladores

Tauri v2, Rust y SQLite, con arquitectura hexagonal. La interfaz es un solo archivo HTML con JavaScript.

```bash
git clone https://github.com/ospinajohn/kite.git
cd kite
cargo tauri dev                      # abrir en desarrollo
cargo test                           # pruebas
node --test celular/Codigo.test.js   # pruebas del script de Google
node docs/capturas/capturar.mjs      # rehacer las imágenes de este README
```

## Licencia

Proyecto personal, sin licencia pública.
