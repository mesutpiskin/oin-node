use std::io::{self, Read};
#[tokio::main]
async fn main() {
    if run().await.is_err() {
        eprintln!("secure session rejected");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Trusted parent supplies one grant over anonymous stdin, never argv/env/files.
    let mut data = Vec::new();
    io::stdin().take(16385).read_to_end(&mut data)?;
    if data.len() > 16384 {
        return Err("grant too large".into());
    }
    let grant: local_secure_session::Grant = serde_json::from_slice(&data)?;
    for post in [false, true] {
        let response = local_secure_session::call(&grant, post).await?;
        println!("{}", response.status().as_u16());
        if !response.status().is_success() {
            return Err("request rejected".into());
        }
    }
    Ok(())
}
