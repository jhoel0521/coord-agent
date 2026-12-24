//! No hay procesos de fondo: lo vencido se limpia al atender cualquier pedido.
use laravel::http::{Next, Request, Response, middleware};

use crate::coord::leases;

#[middleware]
pub async fn sweep_leases(request: Request, next: Next) -> laravel::Result<Response> {
    leases::sweep().await?;

    Ok(next.run(request).await)
}
