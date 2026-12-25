// Genera las imágenes del README con datos inventados: node docs/capturas/capturar.mjs
// Usa el Chrome instalado; en otra ruta, defínela en CHROME.
import { execFile } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { promisify } from 'node:util';

const aqui = dirname(fileURLToPath(import.meta.url));
const chrome = process.env.CHROME || 'C:/Program Files/Google/Chrome/Application/chrome.exe';
const app = readFileSync(join(aqui, '../../src-tauri/dist/index.html'), 'utf8');
const demo = readFileSync(join(aqui, 'demo.js'), 'utf8');

// Lo que se hace en la app antes de cada foto.
const vistas = {
  inicio: '',
  celular: "$('btn-celular-revisar').click();",
  movimientos: "switchTab('historial');",
  planificar: "switchTab('planificacion');",
  pagos: "switchTab('pagos');",
  metas: "switchTab('metas');",
};

const tmp = mkdtempSync(join(tmpdir(), 'kite-capturas-'));
try {
  await Promise.all(
    Object.entries(vistas).map(async ([nombre, accion]) => {
      const pagina = join(tmp, `${nombre}.html`);
      const final = `<style>*{transition:none!important;animation:none!important}:focus-visible{outline:none!important}</style><script>setTimeout(()=>{${accion}},1000)</script></body>`;
      const corte = app.lastIndexOf('</body>');
      writeFileSync(
        pagina,
        app.slice(0, corte).replace('<head>', () => `<head><script>${demo}</script>`) + final + app.slice(corte + 7),
      );
      await promisify(execFile)(chrome, [
        '--headless=new', '--disable-gpu', '--force-prefers-reduced-motion', '--hide-scrollbars', '--window-size=1120,740',
        '--force-device-scale-factor=1.5', '--virtual-time-budget=8000',
        `--user-data-dir=${join(tmp, `perfil-${nombre}`)}`,
        `--screenshot=${join(aqui, `${nombre}.png`)}`,
        pathToFileURL(pagina).href,
      ]);
    }),
  );
} finally {
  rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
}
