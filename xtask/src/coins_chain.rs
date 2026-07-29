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
    #[arg(long, default_value_t = 4, help = "Number of validators to generate")]
    pub validators: u32,
    #[arg(
        long,
        default_value = "testnet",
        help = "Output directory for the generated manifest"
    )]
    pub out: PathBuf,
    #[arg(
        long,
        default_value_t = 30_000,
        help = "Base P2P port; validator i uses base port plus i"
    )]
    pub base_port: u16,
    #[arg(
        long,
        default_value_t = 8_545,
        help = "Base JSON-RPC port; validator i uses base port plus i"
    )]
    pub base_rpc_port: u16,
    #[arg(long, default_value_t = DEFAULT_BASE_METRICS_PORT, help = "Base Prometheus port; validator i uses base port plus i")]
    pub base_metrics_port: u16,
    #[arg(long, default_value_t = IpAddr::V4(Ipv4Addr::LOCALHOST), help = "IP address on which validators listen")]
    pub bind_ip: IpAddr,
    #[arg(
        long,
        help = "Public IP for a validator; provide one value per validator"
    )]
    pub public_host: Vec<IpAddr>,
    #[arg(long, help = "Directory for validator storage")]
    pub storage_dir: Option<PathBuf>,
    #[arg(
        long,
        help = "Genesis file path, resolved relative to the current directory"
    )]
    pub genesis_path: Option<PathBuf>,
    #[arg(long, help = "Optional indexer endpoint URL")]
    pub indexer_url: Option<String>,
    #[arg(
        long,
        default_value_t = 0,
        help = "Deterministic RNG seed; use a non-default value outside local development"
    )]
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
