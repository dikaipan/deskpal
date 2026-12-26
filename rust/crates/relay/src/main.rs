//! `deskpal-relay`: menjalankan relay dan mengelola daftar perangkat.
#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

use link_proto::relay::{Code, ID_LEN, LAPTOP_CODE, PHONE_CODE};
use relay::{Limits, store};

const USAGE: &str = "deskpal-relay
  serve  --listen <ip:port> --cert <chain.pem> --key <key.pem> --devices <berkas>
  enroll --devices <berkas> --address <host:port> --cert <chain.pem> [--name <nama HP>]
  revoke --devices <berkas> --id <id perangkat>";

fn options(args: &[String]) -> Option<HashMap<&str, &str>> {
    let mut found = HashMap::new();
    for pair in args.chunks(2) {
        let [name, value] = pair else { return None };
        found.insert(name.strip_prefix("--")?, value.as_str());
    }
    Some(found)
}

fn run(args: &[String]) -> io::Result<()> {
    let usage = || io::Error::new(io::ErrorKind::InvalidInput, USAGE);
    let (command, rest) = args.split_first().ok_or_else(usage)?;
    let options = options(rest).ok_or_else(usage)?;
    let get = |name: &str| options.get(name).copied().ok_or_else(usage);
    let devices = PathBuf::from(get("devices")?);
    match command.as_str() {
        "serve" => {
            let listen: SocketAddr = get("listen")?.parse().map_err(|_| usage())?;
            let tls = relay::tls_config(get("cert")?.as_ref(), get("key")?.as_ref())?;
            tokio::runtime::Runtime::new()?.block_on(async {
                let server = relay::start(listen, tls, devices, Limits::default()).await?;
                eprintln!("relay mendengarkan di {}", server.address);
                server.wait().await;
                Ok(())
            })
        }
        "enroll" => {
            // Alamat relay seperti yang dilihat HP dan laptop dari internet.
            let (host, port) = get("address")?.rsplit_once(':').ok_or_else(usage)?;
            let port: u16 = port.parse().map_err(|_| usage())?;
            let pin = relay::certificate_pin(get("cert")?.as_ref())?;
            let code = |device, key| Code {
                host: host.to_owned(),
                port,
                device,
                key,
                pin,
            };
            // Diperiksa sebelum mendaftar agar alamat yang salah tidak meninggalkan baris.
            let probe = code([0; ID_LEN], [0; 32]).format(PHONE_CODE);
            if Code::parse(PHONE_CODE, &probe).is_none() {
                return Err(usage());
            }
            let enrolled = store::enroll(&devices, options.get("name").unwrap_or(&"HP"))?;
            println!("id perangkat: {}", store::to_hex(&enrolled.device));
            println!("\nKode HP (tempel di aplikasi HP):");
            println!(
                "{}",
                code(enrolled.device, enrolled.host_key).format(PHONE_CODE)
            );
            println!("\nKode laptop (tempel di kotak alamat client):");
            println!(
                "{}",
                code(enrolled.device, enrolled.dial_key).format(LAPTOP_CODE)
            );
            println!("\nKode hanya ditampilkan sekali dan bersifat rahasia.");
            Ok(())
        }
        "revoke" => {
            let id = store::from_hex::<ID_LEN>(get("id")?).ok_or_else(usage)?;
            if store::revoke(&devices, &id)? {
                println!("akses dicabut");
                Ok(())
            } else {
                Err(io::Error::other("id tidak terdaftar"))
            }
        }
        _ => Err(usage()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
