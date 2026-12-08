//! The server's side of the network: listening for players and logging them in (Java: `ConnectionAcceptor`,
//! `PendingConnection`). The links themselves are `pc_protocol`'s.

pub mod connection_acceptor;
pub mod pending_connection;

pub use connection_acceptor::{AcceptorConfig, ConnectionAcceptor};
pub use pending_connection::{AcceptAll, LoggedIn, LoginCheck, LoginRequest, LoginVerdict, PendingConnection};
