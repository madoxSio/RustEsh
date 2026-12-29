//! La conversation avec le client : lire un message, y répondre (K.4).

use std::io::{self, BufRead, Write};

use pbc::Program;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::SPEC_VERSION;
use crate::message::{decode_hex, split_line};

/// Nombre maximum de programmes déposés par connexion.
const SESSIONS_MAX: usize = 16;
/// Le contenu de `OPEN` : le client dit bonjour.
#[derive(Deserialize)]
struct Open {
    proto: i64,
}

/// Le contenu de `READY` : le serveur se présente.
#[derive(Serialize)]
struct Ready {
    proto: i64,
    spec: &'static str,
    spec_version: &'static str,
    sessions_max: usize,
}

/// Le contenu de `ERROR` : un code de K.8 et une explication.
#[derive(Serialize)]
struct ErrorReply {
    code: &'static str,
    message: &'static str,
}

impl ErrorReply {
    /// Vrai si cette erreur ferme la connexion. Seuls deux refus la laissent ouverte (K.8).
    fn closes(&self) -> bool {
        self.code != "too_many_sessions" && self.code != "no_such_session"
    }
}

/// Le contenu de `SESSION` : le programme est chargé, voici son numéro.
#[derive(Serialize)]
struct Session {
    session: String,
    pbc_sha256: String,
    code_len: usize,
}

/// Sert un client, du premier message jusqu'à la fin de la connexion.
pub fn serve(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    // 1. Le bonjour.
    let Some(line) = read_message(input)? else {
        return Ok(());
    };
    match open(&line) {
        Ok(ready) => send(output, "READY", &ready)?,
        Err(error) => return send(output, "ERROR", &error),
    }

    // 2. Les demandes, une par une, jusqu'au départ du client.
    let mut programs = Vec::new();
    while let Some(line) = read_message(input)? {
        match submit(&line, &mut programs) {
            Ok(session) => send(output, "SESSION", &session)?,
            Err(error) => {
                send(output, "ERROR", &error)?;
                if error.closes() {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

/// Lit une ligne. `None` si le client est parti, même au milieu d'une ligne (K.8).
fn read_message(input: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut line = String::new();
    input.read_line(&mut line)?;
    Ok(line.strip_suffix('\n').map(str::to_string))
}

/// Écrit un message `NOM JSON` sur une ligne, et l'envoie tout de suite.
fn send(output: &mut impl Write, name: &str, content: &impl Serialize) -> io::Result<()> {
    let json = serde_json::to_string(content)?;
    writeln!(output, "{name} {json}")?;
    output.flush()
}

/// Traite le premier message : ce doit être un `OPEN` avec la version 1 du protocole.
fn open(line: &str) -> Result<Ready, ErrorReply> {
    let (name, json) = split_line(line).ok_or(ErrorReply {
        code: "bad_frame",
        message: "il manque l'espace entre le nom et le contenu",
    })?;
    if name != "OPEN" {
        return Err(ErrorReply {
            code: "unexpected_message",
            message: "le premier message doit être OPEN",
        });
    }
    let open: Open = serde_json::from_str(json).map_err(|_| ErrorReply {
        code: "bad_frame",
        message: "le contenu de OPEN est invalide",
    })?;
    if open.proto != 1 {
        return Err(ErrorReply {
            code: "bad_proto",
            message: "seule la version 1 du protocole est gérée",
        });
    }
    Ok(Ready {
        proto: 1,
        spec: "PBC1",
        spec_version: SPEC_VERSION,
        sessions_max: SESSIONS_MAX,
    })
}

/// Traite un `SUBMIT` : traduit l'hexadécimal, charge le programme et le range.
fn submit(line: &str, programs: &mut Vec<Program>) -> Result<Session, ErrorReply> {
    let (name, json) = split_line(line).ok_or(ErrorReply {
        code: "bad_frame",
        message: "il manque l'espace entre le nom et le contenu",
    })?;
    if name != "SUBMIT" {
        return Err(ErrorReply {
            code: "unexpected_message",
            message: "message inattendu à ce moment",
        });
    }
    let bytes = serde_json::from_str::<String>(json)
        .ok()
        .and_then(|text| decode_hex(&text))
        .ok_or(ErrorReply {
            code: "bad_frame",
            message: "SUBMIT attend une chaîne hexadécimale",
        })?;
    if programs.len() >= SESSIONS_MAX {
        return Err(ErrorReply {
            code: "too_many_sessions",
            message: "trop de programmes déposés",
        });
    }
    let program = Program::load(&bytes).map_err(|_| ErrorReply {
        code: "bad_program",
        message: "le fichier .pbc est invalide",
    })?;
    let code_len = program.code().len();
    programs.push(program);
    Ok(Session {
        session: programs.len().to_string(),
        pbc_sha256: sha256_hex(&bytes),
        code_len,
    })
}

/// L'empreinte SHA-256 des octets, en hexadécimal minuscule.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Joue une conversation : ce que le client envoie, puis ce que le serveur répond.
    fn converse(client: &str) -> String {
        let mut output = Vec::new();
        serve(&mut client.as_bytes(), &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn open_recoit_ready() {
        assert_eq!(
            converse("OPEN {\"proto\":1}\n"),
            "READY {\"proto\":1,\"spec\":\"PBC1\",\"spec_version\":\"1.9.0\",\"sessions_max\":16}\n"
        );
    }

    #[test]
    fn mauvaise_version_donne_bad_proto() {
        assert!(converse("OPEN {\"proto\":2}\n").contains("bad_proto"));
    }

    #[test]
    fn contenu_invalide_donne_bad_frame() {
        assert!(converse("OPEN bonjour\n").contains("bad_frame"));
    }

    #[test]
    fn autre_message_que_open_est_refuse() {
        assert!(converse("EXEC {}\n").contains("unexpected_message"));
    }

    #[test]
    fn client_parti_au_milieu_d_une_ligne_ne_recoit_rien() {
        assert_eq!(converse("OPEN {\"pro"), "");
    }

    /// Le plus petit programme : un seul `HALT`.
    const HALT: &str = "SUBMIT \"50424331010000000000000100\"\n";

    #[test]
    fn submit_recoit_session() {
        let reponse = converse(&format!("OPEN {{\"proto\":1}}\n{HALT}"));
        assert!(reponse.contains("SESSION {\"session\":\"1\""));
        assert!(reponse.contains("\"code_len\":1"));
        assert!(
            reponse.contains("7bb7dce4647d701949abde7d472ad77c4928ce9cad93512545289307a73172a7")
        );
    }

    #[test]
    fn programme_invalide_donne_bad_program() {
        let reponse = converse("OPEN {\"proto\":1}\nSUBMIT \"0000\"\n");
        assert!(reponse.contains("bad_program"));
    }

    #[test]
    fn hexadecimal_invalide_donne_bad_frame() {
        let reponse = converse("OPEN {\"proto\":1}\nSUBMIT \"zz\"\n");
        assert!(reponse.contains("bad_frame"));
    }

    #[test]
    fn dix_septieme_programme_refuse_sans_fermer() {
        let reponse = converse(&format!("OPEN {{\"proto\":1}}\n{}", HALT.repeat(18)));
        assert_eq!(reponse.matches("SESSION {").count(), 16);
        assert_eq!(reponse.matches("too_many_sessions").count(), 2);
    }
}
