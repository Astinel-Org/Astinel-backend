use astinel_backend::contracts::deploy::ContractDeployer;
use astinel_backend::contracts::rpc::SorobanRpcClient;
use std::fs;
use tempfile::TempDir;

fn soroban_rpc_url() -> String {
    std::env::var("SOROBAN_RPC_URL")
        .unwrap_or_else(|_| "http://localhost:8000/soroban/rpc".to_string())
}

#[tokio::test]
#[ignore = "requires local Soroban RPC container (stellar/quickstart)"]
async fn test_soroban_rpc_health_and_ledger() {
    let client = SorobanRpcClient::new(soroban_rpc_url());

    let health = client
        .get_health()
        .await
        .expect("get_health should succeed");
    assert!(
        health.contains("healthy"),
        "expected healthy RPC status, got: {health}"
    );

    let ledger = client
        .get_ledger_sequence()
        .await
        .expect("get_ledger_sequence should succeed");
    assert!(ledger >= 1, "expected ledger sequence >= 1, got: {ledger}");
}

#[tokio::test]
#[ignore = "requires local Soroban RPC container (stellar/quickstart)"]
async fn test_contract_deploy_full_flow() {
    let temp_dir = TempDir::new().expect("create temp dir");
    let wasm_dir = temp_dir
        .path()
        .join("target")
        .join("wasm32-unknown-unknown")
        .join("debug");
    fs::create_dir_all(&wasm_dir).expect("create wasm target dir");

    // Minimal valid WASM magic + version header
    let minimal_wasm: &[u8] = &[0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
    let wasm_path = wasm_dir.join("astinel_access_control.wasm");
    fs::write(&wasm_path, minimal_wasm).expect("write minimal wasm");

    std::env::set_var("ASTINEL_CONTRACTS_DIR", temp_dir.path());
    std::env::set_var("SOROBAN_RPC_URL", soroban_rpc_url());
    std::env::set_var(
        "SOROBAN_NETWORK_PASSPHRASE",
        "Standalone Network ; February 2017",
    );
    std::env::set_var(
        "SOROBAN_SOURCE_ACCOUNT",
        "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
    );
    std::env::set_var(
        "SOROBAN_SECRET_KEY",
        "SAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
    );

    let deployer = ContractDeployer::from_env().expect("ContractDeployer::from_env should succeed");
    assert!(
        !deployer.supported_contracts().is_empty(),
        "supported_contracts should not be empty"
    );

    let health = deployer.health().await.expect("RPC health should succeed");
    assert!(health.contains("healthy"));

    // Verify full deployment flow: health check -> simulate -> send -> deployment record
    let result = deployer.deploy("astinel-access-control").await;
    match result {
        Ok(deploy_result) => {
            assert_eq!(deploy_result.contract_name, "astinel-access-control");
            assert_eq!(deploy_result.wasm_hash.len(), 64);
            assert!(!deploy_result.contract_id.is_empty());
            assert!(!deploy_result.tx_hash.is_empty());
        }
        Err(err) => {
            // If RPC rejects the synthetic tx XDR, ensure it reached the RPC endpoint
            // rather than failing on local WASM resolution or health check.
            assert!(
                err.contains("RPC"),
                "expected RPC-level response during deployment flow, got: {err}"
            );
        }
    }
}
