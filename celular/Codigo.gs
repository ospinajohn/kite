/**
 * Bandeja de gastos de Kite.
 *
 * El atajo del iPhone agrega gastos a esta hoja y Kite los recoge al abrirse.
 * Instalación paso a paso: GUIA.md.
 *
 * Claves (Propiedades del script):
 *   CLAVE_CELULAR  cel_…   solo puede agregar gastos (a mano o desde un SMS).
 *   CLAVE_KITE     kite_…  puede leer los pendientes y marcarlos.
 */
const NOMBRE_HOJA = 'Gastos';
const COLUMNAS = ['ID', 'Fecha', 'Valor', 'Detalle', 'Origen', 'Estado'];
const COL_ESTADO = 6;
const PENDIENTE = 'Pendiente';
const ESTADOS_FINALES = ['Importado', 'Descartado'];
const ZONA = 'America/Bogota';
const VALOR_MAXIMO = 1000000000;
const LARGO_DETALLE = 200;
const MAX_PENDIENTES = 200;

/** Ejecutar una vez desde el editor: crea la hoja y las dos claves. */
function configurar() {
  const props = PropertiesService.getScriptProperties();
  props.setProperty('HOJA_ID', SpreadsheetApp.getActiveSpreadsheet().getId());
  crearClave(props, 'CLAVE_KITE', 'kite_');
  crearClave(props, 'CLAVE_CELULAR', 'cel_');
  obtenerHoja();
  Logger.log('Clave para Kite: ' + props.getProperty('CLAVE_KITE'));
  Logger.log('Clave para el celular: ' + props.getProperty('CLAVE_CELULAR'));
}

function crearClave(props, nombre, prefijo) {
  if (props.getProperty(nombre)) return;
  const azar = (Utilities.getUuid() + Utilities.getUuid()).replace(/-/g, '');
  props.setProperty(nombre, prefijo + azar);
}

function doGet() {
  return responder({ ok: true, mensaje: 'La bandeja de Kite está publicada.' });
}

function doPost(e) {
  try {
    const datos = JSON.parse(e.postData.contents);
    return responder(atender(datos));
  } catch (error) {
    console.error(error);
    return responder({ ok: false, error: 'No se pudo leer el envío.' });
  }
}

function atender(datos) {
  const props = PropertiesService.getScriptProperties();
  const esKite = coincide(datos.clave, props.getProperty('CLAVE_KITE'));
  const esCelular = coincide(datos.clave, props.getProperty('CLAVE_CELULAR'));
  if (!esKite && !esCelular) return { ok: false, error: 'Clave incorrecta.' };

  if (datos.accion === 'agregar') return conCandado(() => agregar(datos));
  if (datos.accion === 'sms') return conCandado(() => agregarSms(datos.texto));
  if (!esKite) return { ok: false, error: 'Esta clave solo puede agregar gastos.' };
  if (datos.accion === 'pendientes') return conCandado(listarPendientes);
  if (datos.accion === 'marcar') return conCandado(() => marcar(datos.marcas));
  return { ok: false, error: 'Acción desconocida.' };
}

function coincide(recibida, guardada) {
  return typeof recibida === 'string' && !!guardada && recibida.trim() === guardada;
}

function agregar(datos) {
  const valor = leerValor(datos.valor);
  if (!valor) return { ok: false, error: 'El valor no es válido.' };
  const detalle = String(datos.detalle == null ? '' : datos.detalle).trim().slice(0, LARGO_DETALLE);
  if (!detalle) return { ok: false, error: 'Falta el detalle.' };
  const hoy = Utilities.formatDate(new Date(), ZONA, 'yyyy-MM-dd');
  return guardar(hoy, valor, detalle, 'Atajo');
}

function agregarSms(texto) {
  const gasto = leerSms(texto);
  if (!gasto) return { ok: false, error: 'Este mensaje no es un gasto de Bancolombia.' };
  const hoy = Utilities.formatDate(new Date(), ZONA, 'yyyy-MM-dd');
  return guardar(gasto.fecha || hoy, gasto.valor, gasto.detalle.slice(0, LARGO_DETALLE), 'SMS');
}

/**
 * { valor, detalle, fecha } de un SMS de gasto de Bancolombia, o null. El texto
 * completo no se guarda. Un gasto con redacción desconocida entra igual, con
 * el mensaje como detalle, para corregirlo al revisar.
 */
function leerSms(crudo) {
  const texto = String(crudo == null ? '' : crudo).replace(/\s+/g, ' ').trim();
  const gasto = /^Bancolombia: .*?\b(compraste|transferiste|pagaste|retiraste)\b.*?\$ ?(\d[\d.,]*)/i.exec(texto);
  const valor = gasto ? leerMontoBanco(gasto[2]) : 0;
  if (!valor) return null;

  const f = /\b(\d{2})\/(\d{2})\/(\d{4}|\d{2})\b/.exec(texto);
  const fecha = f ? (f[3].length === 2 ? '20' + f[3] : f[3]) + '-' + f[2] + '-' + f[1] : '';

  const compra = /\$ ?[\d.,]+ en (.+?) con tu (T\.\w+) (\*\d+)/i.exec(texto);
  const persona = /desde tu cuenta \*?\d+ a (?!la cuenta)(.+?) el \d/i.exec(texto);
  const cuenta = /a la cuenta \*?\d*(\d{4}) el \d/i.exec(texto);
  let detalle;
  if (compra) {
    // Con crédito se deja a la vista la tarjeta: en Kite no resta de hoy.
    const esDebito = /^T\.Deb/i.test(compra[2]);
    detalle = compra[1] + (esDebito ? '' : ' (' + compra[2] + ' ' + compra[3] + ')');
  } else if (persona) detalle = 'Transferencia a ' + persona[1];
  else if (cuenta) detalle = 'Transferencia a cuenta *' + cuenta[1];
  else detalle = texto.replace(/^Bancolombia: /i, '').replace(/\d{3,}(\d{4})/g, '*$1');
  return { valor: valor, detalle: detalle, fecha: fecha };
}

/** El banco escribe "$19.400,00" en compras y "$20,000.00" en transferencias. */
function leerMontoBanco(texto) {
  const entero = texto.replace(/[.,]+$/, '').replace(/[.,]\d{1,2}$/, '');
  const valor = Number(entero.replace(/[.,]/g, ''));
  return valor > 0 && valor <= VALOR_MAXIMO ? valor : 0;
}

function guardar(fecha, valor, detalle, origen) {
  const hoja = obtenerHoja();
  // Una hoja nueva trae 1000 filas y no crece sola al escribir por rango.
  if (hoja.getLastRow() >= hoja.getMaxRows()) hoja.insertRowsAfter(hoja.getMaxRows(), 500);
  const id = Utilities.getUuid();
  // Formato de texto antes de escribir: Sheets no convierte la fecha ni
  // ejecuta como fórmula un detalle que empiece por «=».
  hoja
    .getRange(hoja.getLastRow() + 1, 1, 1, COLUMNAS.length)
    .setNumberFormat('@')
    .setValues([[id, fecha, String(valor), detalle, origen, PENDIENTE]]);
  return { ok: true, id: id, mensaje: 'Guardado: ' + detalle };
}

/** Pesos enteros, o 0 si no se entiende. Acepta 18000, "18.000" y "$ 18.000". */
function leerValor(crudo) {
  let texto = String(crudo == null ? '' : crudo).replace(/[$\s]/g, '');
  if (/^\d{1,3}([.,]\d{3})+$/.test(texto)) texto = texto.replace(/[.,]/g, '');
  else texto = texto.replace(',', '.');
  if (!/^\d+(\.\d+)?$/.test(texto)) return 0;
  const valor = Math.round(Number(texto));
  return valor > 0 && valor <= VALOR_MAXIMO ? valor : 0;
}

function listarPendientes() {
  const pendientes = leerFilas()
    .filter((f) => f[5] === PENDIENTE)
    .slice(0, MAX_PENDIENTES)
    .map((f) => ({
      id: String(f[0]),
      fecha: String(f[1]),
      valor: leerValor(f[2]),
      detalle: String(f[3]),
      origen: String(f[4]),
    }));
  return { ok: true, pendientes: pendientes };
}

/** marcas: [{ id, estado: 'Importado' | 'Descartado' }]. Un ID ausente se ignora. */
function marcar(marcas) {
  const estados = {};
  (Array.isArray(marcas) ? marcas : []).forEach((m) => {
    if (m && ESTADOS_FINALES.indexOf(m.estado) !== -1) estados[m.id] = m.estado;
  });
  const hoja = obtenerHoja();
  leerFilas().forEach((f, i) => {
    const estado = estados[f[0]];
    if (estado) hoja.getRange(i + 2, COL_ESTADO).setValue(estado);
  });
  return { ok: true };
}

function leerFilas() {
  const hoja = obtenerHoja();
  const total = hoja.getLastRow() - 1;
  return total > 0 ? hoja.getRange(2, 1, total, COLUMNAS.length).getValues() : [];
}

function obtenerHoja() {
  const id = PropertiesService.getScriptProperties().getProperty('HOJA_ID');
  const libro = SpreadsheetApp.openById(id);
  const existente = libro.getSheetByName(NOMBRE_HOJA);
  if (existente) return existente;
  const hoja = libro.insertSheet(NOMBRE_HOJA);
  hoja.getRange(1, 1, 1, COLUMNAS.length).setValues([COLUMNAS]);
  hoja.setFrozenRows(1);
  return hoja;
}

function conCandado(accion) {
  const candado = LockService.getScriptLock();
  candado.waitLock(20000);
  try {
    const resultado = accion();
    SpreadsheetApp.flush();
    return resultado;
  } finally {
    candado.releaseLock();
  }
}

function responder(objeto) {
  return ContentService.createTextOutput(JSON.stringify(objeto)).setMimeType(
    ContentService.MimeType.JSON,
  );
}
