// Pruebas de Codigo.gs con dobles de los servicios de Google. Correr: node --test celular/
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function entorno() {
  const filas = [];
  const formatos = [];
  const props = {};
  let uuid = 0;
  let maximo = 1000;
  const hoja = {
    getLastRow: () => filas.length,
    getMaxRows: () => maximo,
    insertRowsAfter: (_, n) => (maximo += n),
    setFrozenRows() {},
    getRange: (fila, col, alto = 1, ancho = 1) => {
      if (fila + alto - 1 > maximo) throw new Error('coordenadas fuera de la hoja');
      return rango(fila, col, alto, ancho);
    },
  };
  const rango = (fila, col, alto, ancho) => ({
      setNumberFormat(f) {
        formatos.push([fila, f]);
        return this;
      },
      setValues(v) {
        v.forEach((r, i) => {
          const destino = (filas[fila - 1 + i] = filas[fila - 1 + i] || []);
          r.forEach((x, j) => (destino[col - 1 + j] = x));
        });
        return this;
      },
      setValue(v) {
        return this.setValues([[v]]);
      },
      getValues: () =>
        Array.from({ length: alto }, (_, i) => filas[fila - 1 + i].slice(col - 1, col - 1 + ancho)),
  });
  const propiedades = {
    getProperty: (k) => props[k] ?? null,
    setProperty: (k, v) => (props[k] = v),
  };
  const ctx = vm.createContext({
    PropertiesService: { getScriptProperties: () => propiedades },
    SpreadsheetApp: {
      getActiveSpreadsheet: () => ({
        getId: () => 'hoja-1',
        getSheetByName: () => (filas.creada ? hoja : null),
        insertSheet: () => ((filas.creada = true), hoja),
      }),
      openById: () => ({
        getSheetByName: () => (filas.creada ? hoja : null),
        insertSheet: () => ((filas.creada = true), hoja),
      }),
      flush() {},
    },
    LockService: { getScriptLock: () => ({ waitLock() {}, releaseLock() {} }) },
    Utilities: {
      getUuid: () => `id-${++uuid}-abcdef`,
      formatDate: () => '2026-12-24',
    },
    ContentService: {
      MimeType: { JSON: 'json' },
      createTextOutput: (texto) => ({ texto, setMimeType() { return this; } }),
    },
    Logger: { log() {} },
    console,
  });
  vm.runInContext(fs.readFileSync(path.join(__dirname, 'Codigo.gs'), 'utf8'), ctx);
  ctx.configurar();
  const enviar = (cuerpo) =>
    JSON.parse(
      ctx.doPost({
        postData: { contents: typeof cuerpo === 'string' ? cuerpo : JSON.stringify(cuerpo) },
      }).texto,
    );
  return { ctx, filas, formatos, props, enviar, kite: props.CLAVE_KITE, cel: props.CLAVE_CELULAR };
}

test('configurar crea dos claves distintas y no las cambia al repetirse', () => {
  const e = entorno();
  assert.match(e.kite, /^kite_/);
  assert.match(e.cel, /^cel_/);
  e.ctx.configurar();
  assert.equal(e.props.CLAVE_KITE, e.kite);
  assert.equal(e.props.CLAVE_CELULAR, e.cel);
});

test('el celular agrega, Kite lee y marca', () => {
  const e = entorno();
  const r = e.enviar({ clave: e.cel, accion: 'agregar', valor: 18000, detalle: ' Almuerzo ' });
  assert.equal(r.ok, true);
  let p = e.enviar({ clave: e.kite, accion: 'pendientes' });
  assert.deepEqual(p.pendientes, [
    { id: r.id, fecha: '2026-12-24', valor: 18000, detalle: 'Almuerzo', origen: 'Atajo' },
  ]);
  const m = e.enviar({
    clave: e.kite,
    accion: 'marcar',
    marcas: [{ id: r.id, estado: 'Importado' }, { id: 'no-existe', estado: 'Descartado' }],
  });
  assert.equal(m.ok, true);
  assert.equal(e.filas[1][5], 'Importado');
  p = e.enviar({ clave: e.kite, accion: 'pendientes' });
  assert.deepEqual(p.pendientes, []);
});

test('la clave del celular no puede leer ni marcar, y sin clave no se hace nada', () => {
  const e = entorno();
  e.enviar({ clave: e.cel, accion: 'agregar', valor: 1000, detalle: 'Tinto' });
  for (const clave of [e.cel, 'otra', '', undefined, null]) {
    assert.equal(e.enviar({ clave, accion: 'pendientes' }).ok, false);
    assert.equal(e.enviar({ clave, accion: 'marcar', marcas: [] }).ok, false);
  }
  for (const clave of ['otra', '', undefined, null]) {
    assert.equal(e.enviar({ clave, accion: 'agregar', valor: 1, detalle: 'x' }).ok, false);
  }
  assert.equal(e.filas.length, 2);
});

test('entiende los montos como los manda el teléfono', () => {
  const e = entorno();
  const casos = [
    [18000, 18000], ['18000', 18000], ['18.000', 18000], ['$ 1.250.000', 1250000],
    ['1,250,000', 1250000], ['18000,50', 18001], [18000.4, 18000],
  ];
  for (const [entra, sale] of casos) assert.equal(e.ctx.leerValor(entra), sale, String(entra));
  for (const malo of [0, -5, '', 'abc', null, undefined, '12abc', Infinity]) {
    assert.equal(e.enviar({ clave: e.cel, accion: 'agregar', valor: malo, detalle: 'x' }).ok, false);
  }
  assert.equal(e.filas.length, 1);
});

test('exige el detalle y lo guarda como texto, nunca como fórmula', () => {
  const e = entorno();
  assert.equal(e.enviar({ clave: e.cel, accion: 'agregar', valor: 1000, detalle: '  ' }).ok, false);
  e.enviar({ clave: e.cel, accion: 'agregar', valor: 1000, detalle: '=1+1' });
  assert.equal(e.filas[1][3], '=1+1');
  assert.ok(e.formatos.some(([fila, f]) => fila === 2 && f === '@'));
});

test('sigue aceptando gastos cuando la hoja se llena', () => {
  const e = entorno();
  for (let i = 0; i < 1005; i++) {
    const r = e.enviar({ clave: e.cel, accion: 'agregar', valor: 1000, detalle: 'Tinto' });
    assert.equal(r.ok, true, `gasto ${i + 1}`);
  }
});

test('un cuerpo dañado o una acción desconocida responden con error', () => {
  const e = entorno();
  assert.equal(e.enviar('{no es json').ok, false);
  assert.equal(e.enviar({ clave: e.kite, accion: 'borrar' }).ok, false);
});
