//! Bandeja del celular: gastos anotados con el atajo del iPhone que esperan en
//! una hoja de Google. Kite los trae, el usuario los confirma o descarta y la
//! hoja queda marcada. El script y la guía viven en `celular/`.

mod cliente;
pub mod domain;
pub mod port;
pub mod service;
pub mod sqlite_impl;

pub use domain::{EstadoPendiente, GastoCelular};
pub use port::{BandejaError, BandejaPort};
pub use service::{con_pendiente, probar_conexion, sincronizar, validar_url};
pub use sqlite_impl::SqliteBandejaStorage;
