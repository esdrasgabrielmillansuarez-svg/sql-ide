//! Prueba de extremo a extremo de la herramienta `sqlide-audit`: firma un
//! registro real, lo verifica y detecta una reescritura.

use std::path::{Path, PathBuf};
use std::process::Command;

use sqlide_ai::{
    generate_signing_key, signing_key_to_hex, verifying_key_hex, AuditEntry, AuditLog,
};

fn temp_dir(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("sqlide-cli-{name}-{}-{nonce}", std::process::id()))
}

fn entry(event: &str) -> AuditEntry {
    AuditEntry {
        timestamp: sqlide_ai::audit::now_rfc3339(),
        connection_id: "pg-local".into(),
        event: event.into(),
        mode: "local".into(),
        destination: "local:http://127.0.0.1:11434".into(),
        payload_hash: "abc".into(),
        redactions: vec![],
        prompt: Some("pregunta".into()),
        sql: None,
        detail: None,
        elapsed_ms: None,
        prev_hash: String::new(),
        entry_hash: String::new(),
    }
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_audit-checkpoint"))
        .args(args)
        .output()
        .expect("no se pudo ejecutar la herramienta")
}

#[test]
fn crear_verificar_y_detectar_reescritura() {
    let dir = temp_dir("e2e");
    let log_path = dir.join("ai-audit.jsonl");
    let checkpoint_path = dir.join("checkpoint.json");
    let log = AuditLog::new(log_path.clone());
    log.append(&entry("preview")).unwrap();
    log.append(&entry("completed")).unwrap();

    let key = generate_signing_key();
    let private = signing_key_to_hex(&key);
    let public = verifying_key_hex(&key);

    let log_arg = log_path.to_string_lossy().to_string();
    let checkpoint_arg = checkpoint_path.to_string_lossy().to_string();

    let created = run(&[
        "create",
        "--log",
        &log_arg,
        "--key",
        &private,
        "--out",
        &checkpoint_arg,
    ]);
    assert!(
        created.status.success(),
        "create falló: {}",
        String::from_utf8_lossy(&created.stderr)
    );
    assert!(checkpoint_path.exists());

    let verified = run(&[
        "verify",
        "--log",
        &log_arg,
        "--checkpoint",
        &checkpoint_arg,
        "--public-key",
        &public,
    ]);
    assert!(
        verified.status.success(),
        "verify falló: {}",
        String::from_utf8_lossy(&verified.stderr)
    );
    assert!(String::from_utf8_lossy(&verified.stdout).contains("OK"));

    let wrong_key = verifying_key_hex(&generate_signing_key());
    let wrong = run(&[
        "verify",
        "--log",
        &log_arg,
        "--checkpoint",
        &checkpoint_arg,
        "--public-key",
        &wrong_key,
    ]);
    assert!(!wrong.status.success());

    rewrite_first_entry(&log_path);
    let tampered = run(&[
        "verify",
        "--log",
        &log_arg,
        "--checkpoint",
        &checkpoint_arg,
        "--public-key",
        &public,
    ]);
    assert!(
        !tampered.status.success(),
        "una reescritura no debería pasar la verificación"
    );

    std::fs::remove_dir_all(&dir).ok();
}

fn rewrite_first_entry(path: &Path) {
    let stored = std::fs::read_to_string(path).unwrap();
    let changed = stored.replacen("\"event\":\"preview\"", "\"event\":\"sent\"", 1);
    std::fs::write(path, changed).unwrap();
}
