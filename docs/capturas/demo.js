// Backend de mentira para las capturas del README: perfil y cifras inventados.
// Lo inserta capturar.mjs antes del código de la app; no forma parte de Kite.
(() => {
  // Fecha fija: las capturas salen iguales cualquier día.
  const Real = Date;
  const AHORA = new Real(2026, 11, 25, 10, 0, 0).getTime();
  window.Date = class extends Real {
    constructor(...a) {
      super(...(a.length ? a : [AHORA]));
    }
    static now() {
      return AHORA + performance.now();
    }
  };
  const sello = '2026-12-01T10:00:00-05:00';
  let n = 0;
  const mov = (fecha, concepto, monto_centavos, categoria, tipo = 'gasto') => ({
    id: `m${n++}`, tipo, monto_centavos, concepto, fecha, origen: 'formulario', meta_id: null,
    categoria, creado_en: sello, actualizado_en: sello,
  });
  const movimientos = [
    mov('2026-12-23', 'Almuerzo', 18600, 'restaurantes'),
    mov('2026-12-22', 'Libro de cocina', 52000, 'educacion'),
    mov('2026-12-21', 'Farmacia', 34500, 'salud'),
    mov('2026-12-20', 'Netflix', 26900, 'suscripciones'),
    mov('2026-12-20', 'Viaje a la costa', 100000, null, 'aporte'),
    mov('2026-12-19', 'Cena con amigos', 78000, 'restaurantes'),
    mov('2026-12-18', 'Gasolina', 60000, 'transporte'),
    mov('2026-12-17', 'Mercado de la semana', 142000, 'alimentacion'),
    mov('2026-12-16', 'Pago de la quincena', 2100000, 'ingreso', 'ingreso'),
    mov('2026-12-12', 'Zapatos', 160000, 'ropa'),
    mov('2026-12-09', 'Mercado', 185000, 'alimentacion'),
    mov('2026-12-05', 'Gimnasio', 75000, 'cuidado'),
    mov('2026-12-01', 'Pago de la quincena', 2100000, 'ingreso', 'ingreso'),
  ];
  const enRango = (a) =>
    movimientos.filter((m) => (!a.desde || m.fecha >= a.desde) && (!a.hasta || m.fecha <= a.hasta));
  const compromiso = (id, concepto, monto_centavos, dia, duracion = 'indefinido', cuotas_confirmadas = 0) => ({
    id, concepto, monto_centavos, frecuencia: { mensual: dia }, duracion, estado: 'activo',
    cuotas_confirmadas, creado_en: sello, actualizado_en: sello,
  });
  const plan = compromiso('c1', 'Plan del celular', 45000, 25);
  const internet = compromiso('c2', 'Internet', 80000, 28);
  const arriendo = compromiso('c3', 'Arriendo', 650000, 29);
  const curso = compromiso('c4', 'Curso de inglés', 180000, 10, { cuotas: 6 }, 2);
  const vence = (c, dia, dias) => ({ compromiso: c, periodo_key: '2026-12', fecha: `2026-12-${dia}`, dias });
  const pagos = { 25: ['Plan del celular', 45000], 28: ['Internet', 80000], 29: ['Arriendo', 650000], 30: ['Visa', 93000] };
  let saldo = 1588000;
  const dias = [25, 26, 27, 28, 29, 30, 31].map((d) => {
    const p = pagos[d];
    if (p) saldo -= p[1];
    const fecha = `2026-12-${d}`;
    return {
      fecha, saldoCentavos: saldo, saldoConProgramadosCentavos: saldo,
      eventos: p ? [{ fecha, concepto: p[0], montoCentavos: p[1], tipo: d === 30 ? 'tarjeta' : 'compromiso', atrasado: false }] : [],
    };
  });
  const tarjeta = (id, nombre, ultimos4, color, cupo, usado, abierto, impago) => ({
    id, nombre, ultimos4, color, diaCorte: 15, diaVencimiento: 30, cupoCentavos: cupo,
    cargoFijoMensualCentavos: 0, activa: true, cupoUsadoCentavos: usado,
    cupoDisponibleCentavos: cupo - usado, resumenAbiertoTotalCentavos: abierto,
    resumenCerradoImpagoCentavos: impago, badge: 0,
    proximoCorte: '2027-01-15', proximoVencimiento: '2026-12-30',
  });
  let celular = [
    ['CINE PLAZA', '2026-12-23', 19400],
    ['UBER RIDES', '2026-12-24', 10932],
    ['TIENDA D1', '2026-12-24', 83520],
    ['Transferencia a cuenta *5678', '2026-12-24', 20000],
  ].map((g, i) => ({ id: `g${i}`, detalle: g[0], fecha: g[1], montoCentavos: g[2], origen: 'SMS' }));
  const meta = (id, nombre, objetivo, acumulado_centavos) => ({
    meta: { id, nombre, monto_objetivo_centavos: objetivo, fecha_objetivo: '2027-06-30', estado: 'activa', creado_en: sello, actualizado_en: sello },
    acumulado_centavos, a_ritmo: true,
  });
  const deseo = (id, nombre, precioCentavos, nota, diasEnLista, orden) => ({
    id, nombre, precioCentavos, nota, orden, estado: 'activo', creadoEn: sello, actualizadoEn: sello, cerradoEn: null, diasEnLista,
  });
  const programado = (id, concepto, montoCentavos, fecha) => ({
    id, concepto, montoCentavos, fecha, estado: 'pendiente', estadoVisual: 'pendiente', movimientoId: null, creadoEn: sello, actualizadoEn: sello,
  });

  const respuestas = {
    get_dia_corte: () => 15,
    get_perfil_onboarding: () => ({ onboardingCompletado: true, nombre: 'Ana', diaCorte: 15 }),
    get_bandeja: () => ({ conectada: true, url: '', pendientes: celular.slice() }),
    sincronizar_bandeja: () => ({ conectada: true, url: '', pendientes: celular.slice() }),
    register_expense: (a) => {
      celular = celular.filter((g) => g.id !== a.bandejaId);
      return null;
    },
    get_history: enRango,
    get_summary: (a) => {
      const suma = (f) => enRango(a).filter(f).reduce((s, m) => s + m.monto_centavos, 0);
      const ingresos = suma((m) => m.tipo === 'ingreso');
      const gastos = suma((m) => m.tipo === 'gasto');
      return { ingresos_centavos: ingresos, gastos_centavos: gastos, diferencia_centavos: ingresos - gastos, desde: a.desde || null, hasta: a.hasta || null };
    },
    get_linea_quincena: () => ({
      rango: { desde: '2026-12-16', hasta: '2026-12-31' }, inicioCentavos: 1588000, finCentavos: saldo,
      finConProgramadosCentavos: saldo, ingresosCentavos: 2100000, gastosCentavos: 412000,
      apartadosCentavos: 100000, compromisosCentavos: 775000, tarjetasCentavos: 93000, programadosCentavos: 0, dias,
    }),
    get_planificacion: () => ({
      rango: { desde: '2026-12-16', hasta: '2026-12-31' }, ingresos_centavos: 2100000, gastos_centavos: 412000,
      apartados_periodo_centavos: 100000, atrasados: [],
      pendientes_periodo: [[plan, 25], [internet, 28], [arriendo, 29]].map(([c, d]) => ({
        compromiso_id: c.id, concepto: c.concepto, monto_centavos: c.monto_centavos, fecha: `2026-12-${d}`, periodo_key: '2026-12',
      })),
      resumenesTarjeta: [{ tarjetaId: 't1', tarjetaNombre: 'Visa', periodo: '2026-12', totalCentavos: 93000, fechaVencimiento: '2026-12-30', atrasado: false }],
      libre_quincena_centavos: 813000, libre_real_centavos: 720000,
      programados: [], programados_centavos: 0, libre_con_programados_centavos: 720000,
    }),
    get_vencimientos: () => ({ atrasados: [], hoy: [vence(plan, 25, 0)], proximos: [vence(internet, 28, 3), vence(arriendo, 29, 4)] }),
    list_compromisos: () => [
      { compromiso: plan, proximo: { periodo_key: '2026-12', fecha: '2026-12-25' } },
      { compromiso: internet, proximo: { periodo_key: '2026-12', fecha: '2026-12-28' } },
      { compromiso: arriendo, proximo: { periodo_key: '2026-12', fecha: '2026-12-29' } },
      { compromiso: curso, proximo: { periodo_key: '2027-01', fecha: '2027-01-10' } },
    ],
    get_tarjetas: () => ({
      tarjetas: [
        tarjeta('t1', 'Visa', '4821', 'azul', 3000000, 640000, 128000, 93000),
        tarjeta('t2', 'Mastercard', '7730', 'negro', 2000000, 210000, 70000, 0),
      ],
    }),
    get_gastos_programados: () => ({
      pendientes: [programado('p1', 'Regalo de cumpleaños', 120000, '2027-01-05'), programado('p2', 'Revisión de la moto', 180000, '2027-01-18')],
      atrasados: 0, hoy: 0, proximos: 0, badge: 0, totalPendienteCentavos: 300000,
    }),
    list_metas: () => [meta('a1', 'Viaje a la costa', 3000000, 1200000), meta('a2', 'Fondo de emergencia', 2000000, 650000)],
    list_deseos: () => ({
      deseos: [deseo('d1', 'Audífonos', 320000, 'Para el trabajo', 34, 1), deseo('d2', 'Silla de escritorio', 850000, null, 12, 2)],
      descartadoEsteAnioCentavos: 480000,
    }),
    list_ingresos_recurrentes: () => [],
  };
  window.__TAURI__ = {
    core: { invoke: async (cmd, args) => (respuestas[cmd] ? respuestas[cmd](args || {}) : null) },
  };
})();
