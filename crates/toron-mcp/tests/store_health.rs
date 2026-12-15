//! Step 0 of the architecture proposal: a serve says which store it owns.
//!
//! `GET /health` answers with the store id minted for the serve's data root
//! and the root itself, so a client or a second serve can tell "the same
//! store" from "another store on the same port" instead of guessing.

use toron_mcp::server::{HealthProbe, probe_health};

async fn isolated_router(dir: &std::path::Path) -> anyhow::Result<axum::Router> {
    let keys = toron_core::keys::generate();
    let key_path = dir.join("op.ncryptsec");
    toron_core::keys::write_encrypted_key(
        &key_path,
        &keys,
        "test-pass",
        toron_core::keys::TEST_LOG_N,
    )?;
    toron_mcp::router_with_isolated(dir.to_path_buf(), key_path, "test-pass").await
}

async fn serve(router: axum::Router) -> (String, tokio::task::JoinHandle<()>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let h = tokio::spawn(async move {
        axum::serve(l, router).await.unwrap();
    });
    (addr, h)
}

#[tokio::test]
async fn health_reports_the_store_id_of_its_data_root() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (addr, server) = serve(isolated_router(dir.path()).await?).await;
    let first = probe_health(&addr).await;
    let HealthProbe::Toron {
        store_id,
        data_root,
    } = first.clone()
    else {
        panic!("expected a toron health answer, got {first:?}");
    };
    let on_disk = toron_core::store_id::read_store_id(std::path::Path::new(&data_root))?;
    assert_eq!(on_disk.as_deref(), Some(store_id.as_str()));
    assert_eq!(probe_health(&addr).await, first, "the id is stable");
    server.abort();
    Ok(())
}

#[tokio::test]
async fn two_stores_report_different_ids() -> anyhow::Result<()> {
    let a = tempfile::tempdir()?;
    let b = tempfile::tempdir()?;
    let (addr_a, sa) = serve(isolated_router(a.path()).await?).await;
    let (addr_b, sb) = serve(isolated_router(b.path()).await?).await;
    let (HealthProbe::Toron { store_id: ia, .. }, HealthProbe::Toron { store_id: ib, .. }) =
        (probe_health(&addr_a).await, probe_health(&addr_b).await)
    else {
        panic!("both serves answer health");
    };
    assert_ne!(ia, ib);
    sa.abort();
    sb.abort();
    Ok(())
}
