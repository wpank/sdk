use clap::Args;
use nunchi_coins_chain::testnet::{
    generate_local_testnet, LocalTestnetConfig, LocalTestnetManifest,
};
use std::{
    net::{IpAddr, Ipv4Addr},
    path::{Path, PathBuf},
};

const DEFAULT_BASE_METRICS_PORT: u16 = 9_090;

#[derive(Debug, Args)]
pub struct Generate {
    /// Number of validators to generate configs for. Must be greater than zero.
    #[arg(long, default_value_t = 4)]
    pub validators: u32,
    /// Output directory for the generated testnet configuration files.
    #[arg(long, default_value = "testnet")]
    pub out: PathBuf,
    /// Base P2P port. Validator `i` uses `base_port + i`. Must leave enough
    /// room for all validators without wrapping `u16`.
    #[arg(long, default_value_t = 30_000)]
    pub base_port: u16,
    /// Base JSON-RPC port. Validator `i` uses `base_rpc_port + i`. Must leave
    /// enough room for all validators without wrapping `u16`.
    #[arg(long, default_value_t = 8_545)]
    pub base_rpc_port: u16,
    /// Base Prometheus metrics port. Validator `i` uses
    /// `base_metrics_port + i`. Must leave enough room for all validators
    /// without wrapping `u16`.
    #[arg(long, default_value_t = DEFAULT_BASE_METRICS_PORT)]
    pub base_metrics_port: u16,
    /// IP address that each validator binds to for listening.
    #[arg(long, default_value_t = IpAddr::V4(Ipv4Addr::LOCALHOST))]
    pub bind_ip: IpAddr,
    /// Public IP addresses advertised to peers. If non-empty, must contain
    /// exactly `validators` entries (one per validator). When omitted,
    /// `bind_ip` is used for all validators.
    #[arg(long)]
    pub public_host: Vec<IpAddr>,
    /// Optional directory for validator storage. When `None`, the default
    /// storage location is used.
    #[arg(long)]
    pub storage_dir: Option<PathBuf>,
    /// Optional path to an existing genesis file. Relative paths are resolved
    /// against the current working directory, not relative to `out`.
    #[arg(long)]
    pub genesis_path: Option<PathBuf>,
    /// Optional URL for the indexer service that validators should connect to.
    #[arg(long)]
    pub indexer_url: Option<String>,
    /// Seed for deterministic key and DKG generation. **Do not use the default
    /// (`0`) in production.**
    #[arg(long, default_value_t = 0)]
    pub seed: u64,
}

impl Generate {
    pub fn local(
        validators: u32,
        out: PathBuf,
        base_port: u16,
        base_rpc_port: u16,
        base_metrics_port: u16,
        seed: u64,
    ) -> Self {
        Self {
            validators,
            out,
            base_port,
            base_rpc_port,
            base_metrics_port,
            bind_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
            public_host: Vec::new(),
            storage_dir: None,
            genesis_path: None,
            indexer_url: None,
            seed,
        }
    }

    pub fn run(self) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let manifest_path = manifest_path(&self.out);
        let genesis_path = normalize_path(self.genesis_path)?;
        let mut manifest = generate_local_testnet(LocalTestnetConfig {
            validators: self.validators,
            base_port: self.base_port,
            base_rpc_port: self.base_rpc_port,
            base_metrics_port: self.base_metrics_port,
            base_data_dir: self.out,
            bind_ip: self.bind_ip,
            public_ips: (!self.public_host.is_empty()).then_some(self.public_host),
            storage_dir: self.storage_dir,
            genesis_path,
            indexer_url: self.indexer_url,
            seed: self.seed,
        })?;
        manifest.executable_path = coins_chain_executable();
        manifest.write(&manifest_path)?;
        Ok(manifest_path)
    }
}

pub fn manifest_path(dir: &Path) -> PathBuf {
    dir.join(LocalTestnetManifest::FILE_NAME)
}

fn coins_chain_executable() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("coins-chain-node")))
        .unwrap_or_else(|| PathBuf::from("coins-chain-node"))
}

fn normalize_path(path: Option<PathBuf>) -> Result<Option<PathBuf>, std::io::Error> {
    path.map(|path| {
        if path.is_absolute() {
            Ok(path)
        } else {
            Ok(std::env::current_dir()?.join(path))
        }
    })
    .transpose()
}
