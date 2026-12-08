use regex::Regex;
use serde::{Deserialize, Serialize};

/// Resumen de una regla de redacción aplicada. No guarda el valor original:
/// el registro de auditoría puede decir «2 correos eliminados» sin conservarlos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Redaction {
    pub kind: String,
    pub count: usize,
}

struct Rule {
    kind: &'static str,
    pattern: Regex,
    replacement: &'static str,
}

/// Reglas deliberadamente conservadoras: correos, teléfonos, tarjetas y
/// documentos. No se redactan nombres de tablas ni palabras del esquema.
fn rules() -> Vec<Rule> {
    vec![
        Rule {
            kind: "email",
            pattern: Regex::new(r"(?i)[A-Z0-9._%+\-]+@[A-Z0-9.\-]+\.[A-Z]{2,}").unwrap(),
            replacement: "<email>",
        },
        Rule {
            kind: "documento",
            pattern: Regex::new(r"\b\d{3}-\d{2}-\d{4}\b").unwrap(),
            replacement: "<documento>",
        },
        Rule {
            kind: "tarjeta",
            pattern: Regex::new(r"\b(?:\d[ -]?){13,19}\b").unwrap(),
            replacement: "<tarjeta>",
        },
        Rule {
            kind: "telefono",
            pattern: Regex::new(r"\+?\d[\d\s().\-]{7,}\d").unwrap(),
            replacement: "<telefono>",
        },
    ]
}

/// Elimina patrones PII del texto y devuelve el texto limpio junto con el
/// resumen de lo aplicado. Las reglas se aplican en orden; una tarjeta se
/// detecta antes que un teléfono para no partirla en trozos.
pub fn redact(text: &str) -> (String, Vec<Redaction>) {
    let mut cleaned = text.to_string();
    let mut applied = Vec::new();

    for rule in rules() {
        let count = rule.pattern.find_iter(&cleaned).count();
        if count > 0 {
            cleaned = rule
                .pattern
                .replace_all(&cleaned, rule.replacement)
                .into_owned();
            applied.push(Redaction {
                kind: rule.kind.to_string(),
                count,
            });
        }
    }

    (cleaned, applied)
}

/// Combina dos listas de redacciones sin repetir tipo.
pub fn merge_redactions(mut left: Vec<Redaction>, right: Vec<Redaction>) -> Vec<Redaction> {
    for item in right {
        if let Some(existing) = left.iter_mut().find(|entry| entry.kind == item.kind) {
            existing.count += item.count;
        } else {
            left.push(item);
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elimina_correos_y_telefonos_y_cuenta() {
        let (text, applied) =
            redact("Escribe a ana@example.com o llama al +34 612 345 678, gracias.");
        assert!(!text.contains("ana@example.com"));
        assert!(!text.contains("612 345 678"));
        assert!(text.contains("<email>"));
        assert!(text.contains("<telefono>"));

        let email = applied.iter().find(|r| r.kind == "email").unwrap();
        assert_eq!(email.count, 1);
    }

    #[test]
    fn no_toca_nombres_de_tablas_ni_tipos() {
        let schema = "public.ventas(id uuid, total numeric(10,2), creado_en timestamp)";
        let (text, applied) = redact(schema);
        assert_eq!(text, schema);
        assert!(applied.is_empty());
    }

    #[test]
    fn detecta_tarjeta_antes_que_telefono() {
        let (text, applied) = redact("tarjeta 4111 1111 1111 1111");
        assert!(text.contains("<tarjeta>"));
        assert!(!text.contains("4111"));
        assert!(applied.iter().any(|r| r.kind == "tarjeta"));
    }

    #[test]
    fn merge_suma_conteos_del_mismo_tipo() {
        let merged = merge_redactions(
            vec![Redaction {
                kind: "email".into(),
                count: 1,
            }],
            vec![
                Redaction {
                    kind: "email".into(),
                    count: 2,
                },
                Redaction {
                    kind: "telefono".into(),
                    count: 1,
                },
            ],
        );
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].count, 3);
    }
}
