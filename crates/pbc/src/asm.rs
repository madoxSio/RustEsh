//! Assembleur : traduit un programme écrit en texte lisible en fichier `.pbc`.
//!
//! Syntaxe (une instruction par ligne) :
//!
//! ```text
//! ; un commentaire va jusqu'à la fin de la ligne
//! .const 1000000      ; ajoute une valeur à la table des constantes
//! debut:              ; une étiquette (un nom pour l'adresse qui suit)
//!     JUMPDEST
//!     PUSHI16 -3      ; nombre décimal, ou hexadécimal : 0x1F
//!     JNZ debut       ; un saut vers une étiquette : l'assembleur calcule le déplacement
//!     HALT
//! ```
//!
//! L'assembleur n'exécute rien : c'est un outil de développement, pas la machine.

use std::collections::HashMap;

/// Une erreur d'assemblage, avec le numéro de la ligne fautive (à partir de 1).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("ligne {line} : {message}")]
pub struct AsmError {
    pub line: usize,
    pub message: String,
}

/// Le genre d'opérande qu'attend une instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operand {
    /// Pas d'opérande (1 octet en tout).
    None,
    /// Un entier sur 1 octet, de 0 à 255 (`LOAD k`, `SENSE k`…).
    U8,
    /// Un entier sur 2 octets, de 0 à 65 535 (`CONST k`).
    U16,
    /// Un entier signé sur 2 octets, ou une étiquette (son adresse absolue) : `PUSHI16`.
    I16,
    /// Un déplacement de saut, ou une étiquette (déplacement calculé) : `JMP`, `CALL`…
    Jump,
}

impl Operand {
    /// Taille de l'instruction complète en octets (opcode + opérande).
    fn size(self) -> usize {
        match self {
            Operand::None => 1,
            Operand::U8 => 2,
            Operand::U16 | Operand::I16 | Operand::Jump => 3,
        }
    }
}

/// L'opcode et le genre d'opérande d'un mnémonique (B.3). `None` s'il est inconnu.
fn mnemonic(name: &str) -> Option<(u8, Operand)> {
    let entry = match name.to_ascii_uppercase().as_str() {
        "HALT" => (0x00, Operand::None),
        "CONST" => (0x01, Operand::U16),
        "PUSHI16" => (0x02, Operand::I16),
        "DROP" => (0x03, Operand::None),
        "DUP" => (0x04, Operand::None),
        "SWAP" => (0x05, Operand::None),
        "OVER" => (0x06, Operand::None),
        "ROT" => (0x07, Operand::None),
        "CONSTX" => (0x08, Operand::None),
        "ADD" => (0x10, Operand::None),
        "SUB" => (0x11, Operand::None),
        "MUL" => (0x12, Operand::None),
        "DIV" => (0x13, Operand::None),
        "MOD" => (0x14, Operand::None),
        "NEG" => (0x15, Operand::None),
        "EQ" => (0x20, Operand::None),
        "LT" => (0x21, Operand::None),
        "GT" => (0x22, Operand::None),
        "NOT" => (0x23, Operand::None),
        "AND" => (0x24, Operand::None),
        "OR" => (0x25, Operand::None),
        "XOR" => (0x26, Operand::None),
        "SHL" => (0x27, Operand::None),
        "SHR" => (0x28, Operand::None),
        "BNOT" => (0x29, Operand::None),
        "SAR" => (0x2D, Operand::None),
        "LOADX" => (0x30, Operand::None),
        "STOREX" => (0x31, Operand::None),
        "LOAD" => (0x32, Operand::U8),
        "STORE" => (0x33, Operand::U8),
        "JMP" => (0x40, Operand::Jump),
        "JZ" => (0x41, Operand::Jump),
        "JNZ" => (0x42, Operand::Jump),
        "JUMPDEST" => (0x43, Operand::None),
        "JMPX" => (0x44, Operand::None),
        "CALL" => (0x50, Operand::Jump),
        "RETURN" => (0x51, Operand::None),
        "CALLX" => (0x52, Operand::None),
        "SENSE" => (0x60, Operand::U8),
        "ACT" => (0x61, Operand::U8),
        "RAND" => (0x70, Operand::None),
        "GAS" => (0x71, Operand::None),
        "TRACE" => (0xF0, Operand::None),
        _ => return None,
    };
    Some(entry)
}

/// Une ligne utile du source, après le retrait des commentaires.
enum Line<'a> {
    /// `nom:`
    Label(&'a str),
    /// `.const valeur`
    Const(&'a str),
    /// `MNEMONIQUE [opérande]`
    Instr {
        opcode: u8,
        operand: Operand,
        arg: Option<&'a str>,
    },
}

/// Traduit le texte `source` en octets `.pbc` complets (en-tête, constantes, code).
pub fn assemble(source: &str) -> Result<Vec<u8>, AsmError> {
    // Passe 1 : découper les lignes et noter l'adresse de chaque étiquette.
    let mut lines = Vec::new();
    let mut labels: HashMap<&str, usize> = HashMap::new();
    let mut address = 0usize;
    for (index, raw) in source.lines().enumerate() {
        let number = index + 1;
        let Some(line) = parse_line(raw, number)? else {
            continue;
        };
        match line {
            Line::Label(name) => {
                if labels.insert(name, address).is_some() {
                    return Err(error(
                        number,
                        format!("étiquette « {name} » définie deux fois"),
                    ));
                }
            }
            Line::Instr { operand, .. } => address += operand.size(),
            Line::Const(_) => {}
        }
        lines.push((number, line));
    }

    // Passe 2 : produire les octets, maintenant que toutes les adresses sont connues.
    let mut constants: Vec<i64> = Vec::new();
    let mut code: Vec<u8> = Vec::new();
    for (number, line) in lines {
        match line {
            Line::Label(_) => {}
            Line::Const(text) => constants.push(parse_int(text, number)?),
            Line::Instr {
                opcode,
                operand,
                arg,
            } => {
                code.push(opcode);
                let pc = code.len() - 1;
                emit_operand(&mut code, operand, arg, pc, &labels, number)?;
            }
        }
    }

    build_file(&constants, &code)
}

/// Découpe une ligne. `Ok(None)` pour une ligne vide ou un simple commentaire.
fn parse_line(raw: &str, number: usize) -> Result<Option<Line<'_>>, AsmError> {
    let text = raw.split(';').next().unwrap_or_default().trim();
    if text.is_empty() {
        return Ok(None);
    }
    if let Some(name) = text.strip_suffix(':') {
        let name = name.trim();
        let valid = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
        if !valid {
            return Err(error(
                number,
                format!("nom d'étiquette invalide « {name} »"),
            ));
        }
        return Ok(Some(Line::Label(name)));
    }

    let mut words = text.split_whitespace();
    let head = words.next().unwrap_or_default();
    let arg = words.next();
    if words.next().is_some() {
        return Err(error(number, "trop d'opérandes".to_string()));
    }

    if head.eq_ignore_ascii_case(".const") {
        let value = arg.ok_or_else(|| error(number, ".const attend une valeur".to_string()))?;
        return Ok(Some(Line::Const(value)));
    }

    let (opcode, operand) =
        mnemonic(head).ok_or_else(|| error(number, format!("instruction inconnue « {head} »")))?;
    match (operand, arg) {
        (Operand::None, Some(_)) => Err(error(number, format!("{head} ne prend pas d'opérande"))),
        (Operand::None, None) => Ok(Some(Line::Instr {
            opcode,
            operand,
            arg: None,
        })),
        (_, None) => Err(error(number, format!("{head} attend un opérande"))),
        (_, Some(_)) => Ok(Some(Line::Instr {
            opcode,
            operand,
            arg,
        })),
    }
}

/// Écrit l'opérande de l'instruction située en `pc`, en gros-boutiste.
fn emit_operand(
    code: &mut Vec<u8>,
    operand: Operand,
    arg: Option<&str>,
    pc: usize,
    labels: &HashMap<&str, usize>,
    number: usize,
) -> Result<(), AsmError> {
    let Some(arg) = arg else {
        return Ok(());
    };
    match operand {
        Operand::None => {}
        Operand::U8 => {
            let v = u8::try_from(parse_int(arg, number)?)
                .map_err(|_| error(number, format!("{arg} ne tient pas sur 1 octet (0 à 255)")))?;
            code.push(v);
        }
        Operand::U16 => {
            let v = u16::try_from(parse_int(arg, number)?)
                .map_err(|_| error(number, format!("{arg} ne tient pas dans 0 à 65535")))?;
            code.extend_from_slice(&v.to_be_bytes());
        }
        Operand::I16 => {
            // Une étiquette vaut ici son adresse absolue (utile avant JMPX ou CALLX).
            let value = match labels.get(arg) {
                Some(&address) => i64::try_from(address).unwrap_or(i64::MAX),
                None => parse_int(arg, number)?,
            };
            push_i16(code, value, number)?;
        }
        Operand::Jump => {
            // B.4 : déplacement = cible - (adresse de l'instruction suivante).
            let value = match labels.get(arg) {
                Some(&target) => {
                    let target = i64::try_from(target).unwrap_or(i64::MAX);
                    let next = i64::try_from(pc + Operand::Jump.size()).unwrap_or(i64::MAX);
                    target - next
                }
                None => parse_int(arg, number)?,
            };
            push_i16(code, value, number)?;
        }
    }
    Ok(())
}

/// Écrit `value` sur 2 octets signés, ou une erreur si elle ne tient pas.
fn push_i16(code: &mut Vec<u8>, value: i64, number: usize) -> Result<(), AsmError> {
    let v = i16::try_from(value)
        .map_err(|_| error(number, format!("{value} ne tient pas dans -32768 à 32767")))?;
    code.extend_from_slice(&v.to_be_bytes());
    Ok(())
}

/// Lit un entier décimal (`-12`) ou hexadécimal (`0x1F`, `-0x1F`).
fn parse_int(text: &str, number: usize) -> Result<i64, AsmError> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let parsed = match digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        Some(hex) => i64::from_str_radix(hex, 16),
        None => digits.parse::<i64>(),
    };
    let value = parsed.map_err(|_| {
        error(
            number,
            format!("« {text} » n'est ni un nombre ni une étiquette connue"),
        )
    })?;
    Ok(if negative {
        value.wrapping_neg()
    } else {
        value
    })
}

/// Assemble l'en-tête de l'annexe A, la table des constantes et le code.
fn build_file(constants: &[i64], code: &[u8]) -> Result<Vec<u8>, AsmError> {
    let const_count = u16::try_from(constants.len())
        .ok()
        .filter(|&n| n <= 4095)
        .ok_or_else(|| error(0, "plus de 4095 constantes".to_string()))?;
    let code_len = u32::try_from(code.len())
        .ok()
        .filter(|&n| (1..=65_535).contains(&n))
        .ok_or_else(|| error(0, "le code doit faire de 1 à 65535 octets".to_string()))?;

    let mut bytes = Vec::with_capacity(12 + constants.len() * 8 + code.len());
    bytes.extend_from_slice(b"PBC1");
    bytes.push(1); // version
    bytes.push(0); // flags
    bytes.extend_from_slice(&const_count.to_be_bytes());
    for c in constants {
        bytes.extend_from_slice(&c.to_be_bytes());
    }
    bytes.extend_from_slice(&code_len.to_be_bytes());
    bytes.extend_from_slice(code);
    Ok(bytes)
}

fn error(line: usize, message: String) -> AsmError {
    AsmError { line, message }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Program;

    #[test]
    fn programme_carres_identique_au_corpus() {
        let source = "
            ; Affiche 3 au carré, puis 12 au carré.
                PUSHI16 3
                CALL carre
                TRACE
                PUSHI16 12
                CALL carre
                TRACE
                HALT
            carre:
                JUMPDEST
                DUP
                MUL
                RETURN
        ";
        let bytes = assemble(source).unwrap();
        let program = Program::load(&bytes).unwrap();
        assert_eq!(
            program.code(),
            &[
                0x02, 0x00, 0x03, 0x50, 0x00, 0x09, 0xF0, 0x02, 0x00, 0x0C, 0x50, 0x00, 0x02, 0xF0,
                0x00, 0x43, 0x04, 0x12, 0x51,
            ]
        );
    }

    #[test]
    fn saut_en_arriere_vers_une_etiquette() {
        let bytes = assemble("debut:\n JUMPDEST\n JMP debut").unwrap();
        let program = Program::load(&bytes).unwrap();
        // JMP en 1, instruction suivante en 4, cible 0 : déplacement -4.
        assert_eq!(program.code(), &[0x43, 0x40, 0xFF, 0xFC]);
    }

    #[test]
    fn constantes_et_nombres_hexadecimaux() {
        let bytes = assemble(".const 1000000\n.const -0x10\nCONST 1\nSENSE 0x0D\nHALT").unwrap();
        let program = Program::load(&bytes).unwrap();
        assert_eq!(program.constants(), &[1_000_000, -16]);
        assert_eq!(program.code(), &[0x01, 0x00, 0x01, 0x60, 0x0D, 0x00]);
    }

    #[test]
    fn minuscules_acceptees() {
        let bytes = assemble("pushi16 1\nhalt").unwrap();
        assert_eq!(
            Program::load(&bytes).unwrap().code(),
            &[0x02, 0x00, 0x01, 0x00]
        );
    }

    #[test]
    fn erreurs_avec_numero_de_ligne() {
        let cas = [
            ("HALT\nVOLER", 2),    // instruction inconnue
            ("PUSHI16", 1),        // opérande manquant
            ("HALT 3", 1),         // opérande en trop
            ("PUSHI16 40000", 1),  // ne tient pas sur 2 octets
            ("SENSE 256", 1),      // ne tient pas sur 1 octet
            ("JMP nulle_part", 1), // étiquette inconnue
            ("a:\na:\nHALT", 2),   // étiquette en double
        ];
        for (source, ligne) in cas {
            let erreur = assemble(source).unwrap_err();
            assert_eq!(erreur.line, ligne, "{source}");
        }
    }

    #[test]
    fn programme_vide_refuse() {
        assert!(assemble("; rien\n").is_err());
    }
}
