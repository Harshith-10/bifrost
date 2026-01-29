use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use iroh::endpoint::Connection;
use iroh::{Endpoint, EndpointId};
use std::path::PathBuf;
use std::str::FromStr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Connect to a remote Bifrost node
    Connect {
        #[arg(long)]
        node_id: String,

        #[arg(long)]
        token: String,
    },
    /// Setup SSH configuration for seamless usage
    Setup {
        #[arg(long)]
        node_id: String,

        #[arg(long)]
        token: String,

        #[arg(long)]
        name: String,

        #[arg(long)]
        user: Option<String>,
    },
}

const ALPN: &[u8] = b"bifrost-ssh/1";

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    match args.command {
        Commands::Connect { node_id, token } => {
            connect(node_id, token).await?;
        }
        Commands::Setup {
            node_id,
            token,
            name,
            user,
        } => {
            setup(node_id, token, name, user).await?;
        }
    }

    Ok(())
}

async fn connect(node_id_str: String, token: String) -> Result<()> {
    let node_id = EndpointId::from_str(&node_id_str).context("Invalid Node ID")?;

    // 1. Initialize Client Endpoint (Ephemeral)
    let endpoint = Endpoint::bind().await?;

    // 2. Connect to Server
    let conn: Connection = endpoint.connect(node_id, ALPN).await?;
    let (mut send, mut recv) = conn.open_bi().await?;

    // 3. Authenticate
    send.write_all(token.as_bytes()).await?;

    // 4. Pipe IO
    let mut stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();

    let t1 = async {
        let _ = tokio::io::copy(&mut stdin, &mut send).await;
        let _ = send.finish();
    };
    let t2 = async {
        let _ = tokio::io::copy(&mut recv, &mut stdout).await;
    };

    tokio::select! {
        _ = t1 => {},
        _ = t2 => {},
    }

    Ok(())
}

async fn setup(
    node_id: String,
    token: String,
    name: String,
    remote_user: Option<String>,
) -> Result<()> {
    let home_dir = dirs::home_dir().context("Could not find home directory")?;
    let ssh_dir = home_dir.join(".ssh");
    let config_path = ssh_dir.join("config");

    if !ssh_dir.exists() {
        tokio::fs::create_dir_all(&ssh_dir)
            .await
            .context("Failed to create .ssh directory")?;
    }

    let current_exe = std::env::current_exe().context("Failed to get current executable path")?;
    let current_exe_str = current_exe
        .to_str()
        .context("Path to executable contains invalid UTF-8")?;

    // On Windows, paths might need escaping or specific handling in ssh config,
    // but typically standard forward slashes or quoted backslashes work.
    // However, OpenSSH on Windows often handles typical paths.
    // Use proper quoting to be safe if path has spaces.
    let proxy_command = format!(
        "\"{}\" connect --node-id {} --token {}",
        current_exe_str.replace("\\", "/"), // Normalize slashes for SSH config compatibility
        node_id,
        token
    );

    let user_line = if let Some(u) = remote_user {
        format!("    User {}\n", u)
    } else {
        String::new()
    };

    let entry = format!(
        "\nHost {}\n{}    ProxyCommand {}\n",
        name, user_line, proxy_command
    );

    {
        use tokio::io::AsyncWriteExt;
        let mut file = tokio::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&config_path)
            .await
            .context("Failed to open SSH config file")?;

        file.write_all(entry.as_bytes())
            .await
            .context("Failed to write to SSH config file")?;
    }

    println!("Successfully added configuration for '{}'", name);
    println!("You can now use:");
    println!("  ssh {}", name);
    println!("  scp local_file {}:/remote/path", name);

    Ok(())
}
