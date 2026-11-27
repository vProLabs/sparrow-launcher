//! Live check that the built-in Microsoft client ID is accepted by the device
//! code endpoint. This does not sign in and never prints or stores a token; it
//! only proves the OAuth client is usable out of the box.
//!
//! Run with `cargo run --example auth_probe`.

use sparrow_launcher::services::authentication::{start_device_code, MsAuthConfig};

fn main() {
    let cfg = MsAuthConfig::from_configured(None);
    match start_device_code(&cfg) {
        Ok(response) => println!(
            "OK: device code issued (expires_in={}s, interval={}s, verification_uri={})",
            response.expires_in, response.interval, response.verification_uri
        ),
        Err(e) => {
            eprintln!("FAILED: {e}");
            std::process::exit(1);
        }
    }
}
