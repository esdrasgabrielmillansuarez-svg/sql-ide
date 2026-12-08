//! Herramienta de línea de comandos para anclar el registro de auditoría.
//!
//! ```text
//! sqlide-audit keygen
//! sqlide-audit create --log ai-audit.jsonl --key <privada-hex> --out checkpoint.json
//! sqlide-audit verify --log ai-audit.jsonl --checkpoint checkpoint.json --public-key <pública-hex>
//! ```
//!
//! `create` y `verify` no necesitan la app abierta: TI puede archivar el
//! checkpoint y verificar después que el registro no cambió.

use std::collections::HashMap;
use std::path::Path;

use sqlide_ai::{
    generate_signing_key, signing_key_from_hex, signing_key_to_hex, verifying_key_hex,
    AuditCheckpoint, AuditLog,
};

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("keygen") => {
            keygen();
            Ok(())
        }
        Some("create") => create(&parse_flags(&args[1..])?),
        Some("verify") => verify(&parse_flags(&args[1..])?),
        Some("help" | "--help" | "-h") | None => {
            usage();
            Ok(())
        }
        Some(other) => {
            usage();
            Err(format!("comando desconocido: {other}"))
        }
    }
}

fn keygen() {
    let key = generate_signing_key();
    println!("Clave privada (guárdala en el llavero o gestor de secretos):");
    println!("{}", signing_key_to_hex(&key));
    println!();
    println!("Clave pública (distribúyela a TI):");
    println!("{}", verifying_key_hex(&key));
    println!();
    println!("No envíes la clave privada por correo ni la dejes en el historial del shell.");
}

fn create(flags: &HashMap<String, String>) -> Result<(), String> {
    let log_path = required(flags, "log")?;
    let key_hex = required(flags, "key")?;
    let out = required(flags, "out")?;

    let log = AuditLog::new(log_path);
    let snapshot = log.snapshot().map_err(|error| error.to_string())?;
    let key = signing_key_from_hex(key_hex).map_err(|error| error.to_string())?;
    let checkpoint = AuditCheckpoint::create(&snapshot, &key).map_err(|error| error.to_string())?;

    if let Some(parent) = Path::new(out).parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let json = serde_json::to_vec_pretty(&checkpoint).map_err(|error| error.to_string())?;
    std::fs::write(out, json).map_err(|error| error.to_string())?;

    println!("Checkpoint escrito en {out}");
    println!("Entradas ancladas: {}", checkpoint.entries);
    println!("Última huella:     {}", checkpoint.last_hash);
    println!("Clave pública:     {}", checkpoint.public_key);
    println!();
    println!("Archiva este archivo fuera de la máquina. Es el ancla.");
    Ok(())
}

fn verify(flags: &HashMap<String, String>) -> Result<(), String> {
    let log_path = required(flags, "log")?;
    let checkpoint_path = required(flags, "checkpoint")?;

    let raw = std::fs::read_to_string(checkpoint_path).map_err(|error| error.to_string())?;
    let checkpoint: AuditCheckpoint =
        serde_json::from_str(&raw).map_err(|error| format!("checkpoint inválido: {error}"))?;

    match flags.get("public-key") {
        Some(expected) => checkpoint
            .verify_with_key(expected)
            .map_err(|error| error.to_string())?,
        None => {
            eprintln!("aviso: sin --public-key solo se comprueba la firma, no quién la emitió");
            checkpoint.verify().map_err(|error| error.to_string())?;
        }
    }

    let log = AuditLog::new(log_path);
    let snapshot = log.snapshot().map_err(|error| error.to_string())?;
    let anchor = if checkpoint.entries == 0 {
        None
    } else {
        log.hash_at(checkpoint.entries - 1)
            .map_err(|error| error.to_string())?
    };

    checkpoint
        .verify_against(&snapshot, anchor.as_deref())
        .map_err(|error| error.to_string())?;

    println!("OK: el registro conserva el checkpoint.");
    println!("Entradas ancladas: {}", checkpoint.entries);
    println!("Entradas actuales: {}", snapshot.report.total);
    println!("Última huella:     {}", checkpoint.last_hash);
    Ok(())
}

fn parse_flags(args: &[String]) -> Result<HashMap<String, String>, String> {
    let mut flags = HashMap::new();
    let mut index = 0;

    while index < args.len() {
        let name = args[index]
            .strip_prefix("--")
            .ok_or_else(|| format!("se esperaba un --flag y llegó '{}'", args[index]))?;
        let value = args
            .get(index + 1)
            .ok_or_else(|| format!("falta el valor de --{name}"))?;
        flags.insert(name.to_string(), value.clone());
        index += 2;
    }

    Ok(flags)
}

fn required<'a>(flags: &'a HashMap<String, String>, name: &str) -> Result<&'a str, String> {
    flags
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| format!("falta --{name}"))
}

fn usage() {
    eprintln!(
        "Uso:\n  sqlide-audit keygen\n  sqlide-audit create --log <ai-audit.jsonl> --key <privada-hex> --out <checkpoint.json>\n  sqlide-audit verify --log <ai-audit.jsonl> --checkpoint <checkpoint.json> [--public-key <pública-hex>]"
    );
}
