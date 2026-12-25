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

// Mensajes con la forma real de los de Bancolombia y datos inventados.
const SMS = {
  debito:
    'Bancolombia: Compraste $19.400,00 en CINE EJEMPLO PLAZA con tu T.Deb *1234, el 23/12/2026 a las 18:34. Si tienes dudas, encuentranos aqui: 6040000000 o 018000000000. Estamos cerca.',
  asterisco:
    'Bancolombia: Compraste $10.932,00 en DLO APP*RIDES con tu T.Deb *1234, el 24/12/2026 a las 18:39. Si tienes dudas, encuentranos aqui: 6040000000 o 018000000000. Estamos cerca.',
  credito: 'Bancolombia: Compraste $1.250.000,00 en ALMACEN con tu T.Cred *9876, el 24/12/2026 a las 10:00.',
  cuenta:
    'Bancolombia: Transferiste $20,000.00 desde tu cuenta *1234 a la cuenta *3000005678 el 24/12/26 a las 12:08. ¿Dudas? Llamanos al 018000000000. Estamos cerca.',
  llave:
    'Bancolombia: ANA, transferiste $35,000.00 a la llave 3000005678 desde tu cuenta *1234 a LUIS EJEMPLO PRUEBA el 24/12/26 a las 13:13. Con Bre-b es de una y gratis. Dudas al 018000000000',
  recibido:
    'Bancolombia: Recibiste un pago PROVEEDOR de EMPRESA S.A.S por $200,000.00 en tu cuenta de Ahorros el 24/12/2026 a las 16:34. Si tienes dudas, llamanos al 018000000000. A tu lado siempre.',
};

test('lee las compras y transferencias de los SMS de Bancolombia', () => {
  const casos = [
    [SMS.debito, 19400, 'CINE EJEMPLO PLAZA', '2026-12-23'],
    [SMS.asterisco, 10932, 'DLO APP*RIDES', '2026-12-24'],
    [SMS.credito, 1250000, 'ALMACEN (T.Cred *9876)', '2026-12-24'],
    [SMS.cuenta, 20000, 'Transferencia a cuenta *5678', '2026-12-24'],
    [SMS.llave, 35000, 'Transferencia a LUIS EJEMPLO PRUEBA', '2026-12-24'],
    [SMS.cuenta.replace('$20,000.00', '$7,500.00'), 7500, 'Transferencia a cuenta *5678', '2026-12-24'],
    [SMS.debito.replace(/ /g, '\n'), 19400, 'CINE EJEMPLO PLAZA', '2026-12-23'],
  ];
  for (const [texto, valor, detalle, fecha] of casos) {
    const e = entorno();
    const r = e.enviar({ clave: e.cel, accion: 'sms', texto });
    assert.equal(r.ok, true, texto);
    assert.deepEqual(e.enviar({ clave: e.kite, accion: 'pendientes' }).pendientes, [
      { id: r.id, fecha, valor, detalle, origen: 'SMS' },
    ]);
  }
});

test('un gasto con redacción desconocida entra para revisarlo, sin números largos', () => {
  const e = entorno();
  const texto = 'Bancolombia: Pagaste $45,300.00 a ENERGIA desde tu cuenta 12345678901 el 24/12/26.';
  assert.equal(e.enviar({ clave: e.cel, accion: 'sms', texto }).ok, true);
  const [p] = e.enviar({ clave: e.kite, accion: 'pendientes' }).pendientes;
  assert.equal(p.valor, 45300);
  assert.match(p.detalle, /^Pagaste .* a ENERGIA/);
  assert.doesNotMatch(p.detalle, /\d{7}/);
});

test('no guarda dinero recibido, códigos ni mensajes ajenos', () => {
  const e = entorno();
  for (const texto of [
    SMS.recibido,
    'Bancolombia: Tu codigo es 123456. No lo compartas.',
    'Otro banco: Compraste $10.000,00 en TIENDA',
    'Bancolombia: Compraste algo sin monto',
    '',
    undefined,
  ]) {
    assert.equal(e.enviar({ clave: e.cel, accion: 'sms', texto }).ok, false, String(texto));
  }
  assert.equal(e.enviar({ clave: 'otra', accion: 'sms', texto: SMS.debito }).ok, false);
  assert.equal(e.filas.length, 1);
});
