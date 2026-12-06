use crate::models::{MovementOrigin, MovementType};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum ParserError {
    #[error("Patrón no reconocido")]
    Unrecognized,
    #[error("Monto inválido: {0}")]
    InvalidAmount(String),
    #[error("Fecha inválida: {0}")]
    InvalidDate(String),
    #[error("Error interno: {0}")]
    Internal(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedProposal {
    pub tipo: MovementType,
    pub monto_centavos: i64,
    pub concepto: String,
    pub fecha: NaiveDate,
    pub confidence: f32,
    pub origen: MovementOrigin,
    /// Cuotas escritas («en 3 cuotas»); solo con tarjeta.
    #[serde(default)]
    pub cuotas: Option<u32>,
    /// Lo escrito después de «con» («con visa»), si parece una tarjeta.
    #[serde(default)]
    pub tarjeta_texto: Option<String>,
    /// La tarjeta activa reconocida a partir de `tarjeta_texto`.
    #[serde(default)]
    pub tarjeta_id: Option<uuid::Uuid>,
}

impl ParsedProposal {
    pub fn new(
        tipo: MovementType,
        monto_centavos: i64,
        concepto: String,
        fecha: NaiveDate,
    ) -> Self {
        Self {
            tipo,
            monto_centavos,
            concepto,
            fecha,
            confidence: 1.0,
            origen: MovementOrigin::Mensaje,
            cuotas: None,
            tarjeta_texto: None,
            tarjeta_id: None,
        }
    }
}

pub trait ParserPort: Send + Sync {
    fn parse(&self, text: &str) -> Result<Option<ParsedProposal>, ParserError>;
    /// Lee el texto sin buscar una tarjeta: se usa cuando lo que sigue a
    /// «con» no es ninguna tarjeta («cena con amigos»).
    fn parse_sin_tarjeta(&self, text: &str) -> Result<Option<ParsedProposal>, ParserError> {
        self.parse(text)
    }
    fn supported_patterns(&self) -> Vec<&'static str> {
        vec![]
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    use crate::models::MovementType;
    use chrono::Local;

    pub fn test_parser_port<P: ParserPort>(parser: &P) {
        let today = Local::now().date_naive();

        let r = parser.parse("gasté 18 mil en almuerzo").expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.tipo, MovementType::Gasto);
        assert_eq!(p.monto_centavos, 18_000);
        assert_eq!(p.concepto, "almuerzo");
        assert_eq!(p.fecha, today);
        assert_eq!(p.confidence, 1.0);

        let r = parser
            .parse("gasté 12.000 en transporte")
            .expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.monto_centavos, 12_000);
        assert_eq!(p.concepto, "transporte");

        let r = parser
            .parse("recibí 1.500.000 de pago quincena")
            .expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.tipo, MovementType::Ingreso);
        assert_eq!(p.monto_centavos, 1_500_000);
        assert_eq!(p.concepto, "pago quincena");

        let r = parser.parse("le presté 50 mil a carlos").expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.tipo, MovementType::Gasto);
        assert_eq!(p.monto_centavos, 50_000);
        assert_eq!(p.concepto, "carlos");

        let r = parser.parse("compré algo").expect("parse ok");
        assert!(r.is_none());

        let r = parser.parse("hola mundo").expect("parse ok");
        assert!(r.is_none());

        let r = parser.parse("gasté 100 en café").expect("parse ok");
        assert!(r.is_some());
        assert_eq!(r.unwrap().confidence, 1.0);
    }

    pub fn test_parser_edge_cases<P: ParserPort>(parser: &P) {
        assert_eq!(
            parser
                .parse("gasté 1k en café")
                .unwrap()
                .unwrap()
                .monto_centavos,
            1_000
        );
        assert_eq!(
            parser
                .parse("gasté 2 M en casa")
                .unwrap()
                .unwrap()
                .monto_centavos,
            2_000_000
        );
        assert_eq!(
            parser
                .parse("gasté 1 millón en algo")
                .unwrap()
                .unwrap()
                .monto_centavos,
            1_000_000
        );

        assert_eq!(
            parser
                .parse("gasté 1.200 en algo")
                .unwrap()
                .unwrap()
                .monto_centavos,
            1_200
        );
        assert_eq!(
            parser
                .parse("gasté 1,200 en algo")
                .unwrap()
                .unwrap()
                .monto_centavos,
            1_200
        );
        assert_eq!(
            parser
                .parse("gasté 1_200 en algo")
                .unwrap()
                .unwrap()
                .monto_centavos,
            1_200
        );

        assert!(parser.parse("GASTÉ 100 EN CAFÉ").unwrap().is_some());
        assert!(parser.parse("Gasté 100 en café").unwrap().is_some());

        assert!(parser.parse("  gasté 100 en café  ").unwrap().is_some());

        // ESC-09: "ayer" → hoy (v1 usa fecha actual)
        let today = Local::now().date_naive();
        let r = parser
            .parse("gasté ayer 18 mil en almuerzo")
            .expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.tipo, MovementType::Gasto);
        assert_eq!(p.monto_centavos, 18_000);
        assert_eq!(p.concepto, "almuerzo");
        assert_eq!(p.fecha, today); // v1: "ayer" se trata como hoy

        let r = parser
            .parse("recibí ayer 1.500.000 de pago quincena")
            .expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.tipo, MovementType::Ingreso);
        assert_eq!(p.monto_centavos, 1_500_000);
        assert_eq!(p.concepto, "pago quincena");
        assert_eq!(p.fecha, today);

        let r = parser
            .parse("le presté ayer 50 mil a carlos")
            .expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.tipo, MovementType::Gasto);
        assert_eq!(p.monto_centavos, 50_000);
        assert_eq!(p.concepto, "carlos");
        assert_eq!(p.fecha, today);

        // Casos adicionales: plural "millones" y magnitudes sin espacio
        let r = parser
            .parse("gasté 4 millones en celulares")
            .expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.monto_centavos, 4_000_000);
        assert_eq!(p.concepto, "celulares");

        let r = parser
            .parse("gasté 4millones en celulares")
            .expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.monto_centavos, 4_000_000);

        let r = parser.parse("gasté 18mil en almuerzo").expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.monto_centavos, 18_000);

        let r = parser.parse("gasté 5k en café").expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.monto_centavos, 5_000);

        let r = parser.parse("gasté 3M en casa").expect("parse ok");
        assert!(r.is_some());
        let p = r.unwrap();
        assert_eq!(p.monto_centavos, 3_000_000);
    }
}
