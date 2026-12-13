//! How the proxy resolves names and opens connections, behind traits so
//! tests use a fake network and never reach the real one.

use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;

use tokio::net::TcpStream;

pub type NetFuture<'a, T> = Pin<Box<dyn Future<Output = io::Result<T>> + Send + 'a>>;

/// Resolves a host name the proxy has already allowed.
pub trait Resolver: Send + Sync {
    fn resolve<'a>(&'a self, host: &'a str, port: u16) -> NetFuture<'a, Vec<IpAddr>>;
}

/// Opens a connection to an address the proxy has already checked.
pub trait Dialer: Send + Sync {
    fn connect(&self, address: SocketAddr) -> NetFuture<'_, TcpStream>;
}

/// The system's resolver and plain TCP connections.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemNet;

impl Resolver for SystemNet {
    fn resolve<'a>(&'a self, host: &'a str, port: u16) -> NetFuture<'a, Vec<IpAddr>> {
        Box::pin(async move {
            Ok(tokio::net::lookup_host((host, port))
                .await?
                .map(|address| address.ip())
                .collect())
        })
    }
}

impl Dialer for SystemNet {
    fn connect(&self, address: SocketAddr) -> NetFuture<'_, TcpStream> {
        Box::pin(TcpStream::connect(address))
    }
}
