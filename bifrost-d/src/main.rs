use anyhow::{Context, Result};
use clap::Parser;
use iroh::{
    Endpoint, SecretKey,
    endpoint::Connection,
    protocol::{AcceptError, ProtocolHandler, Router},
};
use std::path::PathBuf;
use std::str::FromStr;
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    #[arg(long, default_value = "bifrost-key")]
    key_path: PathBuf,

    #[arg(long)]
    token: String,
}

async fn load_or_create_key(path: &PathBuf) -> Result<SecretKey> {
    if path.exists() {
        let contents = fs::read_to_string(path)
            .await
            .context("Failed to read key file")?;
        // Try parsing from hex
        let bytes = hex::decode(contents.trim()).context("Failed to decode key hex")?;
        let key = SecretKey::try_from(bytes.as_slice()).map_err(|e| anyhow::anyhow!(e))?;
        // Note: try_from bytes usually works for SecretKey if it impls TryFrom<[u8]> or similar
        // iroh::SecretKey might implement TryFrom<[u8; 32]> or similar.
        // If not, we might need another way.
        Ok(key)
    } else {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .await
                .context("Failed to create key directory")?;
        }
        let key = SecretKey::generate(&mut rand::rng());
        let bytes = key.to_bytes();
        fs::write(path, hex::encode(bytes))
            .await
            .context("Failed to write key file")?;
        Ok(key)
    }
}

const ALPN: &[u8] = b"bifrost-ssh/1";

#[derive(Clone, Debug)]
struct BifrostHandler {
    token: String,
}

impl ProtocolHandler for BifrostHandler {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let (mut send, mut recv) = match connection.accept_bi().await {
            Ok(res) => res,
            Err(e) => {
                eprintln!("Failed to accept bi-stream: {}", e);
                return Ok(());
            }
        };

        let mut buf = vec![0u8; self.token.len()];
        if let Err(_) = recv.read_exact(&mut buf).await {
            return Ok(());
        }

        let received_token = match String::from_utf8(buf) {
            Ok(s) => s,
            Err(_) => return Ok(()),
        };

        if received_token != self.token {
            return Ok(());
        }

        let mut ssh_stream = match TcpStream::connect("127.0.0.1:22").await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Failed to connect to local SSH: {}", e);
                return Ok(());
            }
        };

        let (mut ssh_read, mut ssh_write) = ssh_stream.split();
        let t1 = async {
            let _ = tokio::io::copy(&mut recv, &mut ssh_write).await;
            let _ = ssh_write.shutdown().await;
        };
        let t2 = async {
            let _ = tokio::io::copy(&mut ssh_read, &mut send).await;
            let _ = send.finish();
        };

        tokio::select! {
            _ = t1 => {},
            _ = t2 => {},
        };

        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let secret_key = load_or_create_key(&args.key_path).await?;

    let endpoint = Endpoint::builder().secret_key(secret_key).bind().await?;

    println!("Bifrost Server Started");
    println!("Node ID: {}", endpoint.id());
    println!("Listening for connections...");

    let handler = BifrostHandler {
        token: args.token.clone(),
    };

    let router = Router::builder(endpoint).accept(ALPN, handler).spawn();

    tokio::signal::ctrl_c().await?;

    router.shutdown().await?;

    Ok(())
}
