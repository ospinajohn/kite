//! Lista de deseos (feature deseos): lo que el usuario quiere comprar a
//! futuro, ordenado a mano, con tres salidas: meta, compra programada o
//! descartar.

pub mod domain;
pub mod port;
pub mod service;
pub mod sqlite_impl;

pub use domain::{Deseo, DeseoError, Direccion, EstadoDeseo, SalidaDeseo};
pub use port::{DeseosError, DeseosPort};
pub use service::{
    alta_deseo, cerrar_deseo, editar_deseo, eliminar_deseo, listar_deseos, mover_deseo, DeseoVista,
    DeseosResponse,
};
pub use sqlite_impl::SqliteDeseosStorage;
