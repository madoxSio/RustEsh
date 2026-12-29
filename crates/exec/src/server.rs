//! La conversation avec le client : lire un message, y répondre (K.4).

use std::io::{self, BufRead, Write};

use serde::{Deserialize, Serialize};

use crate::SPEC_VERSION;
use crate::message::split_line;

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

/// Sert un client, du premier message jusqu'à la fin de la connexion.
pub fn serve(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let Some(line) = read_message(input)? else {
        return Ok(());
    };
    match open(&line) {
        Ok(ready) => send(output, "READY", &ready),
        Err(error) => send(output, "ERROR", &error),
    }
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
        sessions_max: 16,
    })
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
}
