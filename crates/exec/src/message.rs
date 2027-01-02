//! Lecture et écriture des messages en mode texte : une ligne `NOM JSON` par message (K.2).

use std::io::{self, BufRead, Read, Write};

use serde::Serialize;

/// Taille maximale d'une ligne du client, saut de ligne compris (K.2).
const LINE_MAX: u64 = 196_678;

/// Tous les noms de message du protocole (K.3).
const NAMES: [&str; 13] = [
    "OPEN", "READY", "SUBMIT", "SESSION", "EXEC", "SENSE", "SENSED", "ACT", "ACTED", "RAND",
    "DREW", "RESULT", "ERROR",
];

/// Le contenu de `ERROR` : un code de K.8 et une explication.
#[derive(Debug, Serialize)]
pub(crate) struct ErrorReply {
    pub(crate) code: &'static str,
    pub(crate) message: &'static str,
}

impl ErrorReply {
    /// Vrai si cette erreur ferme la connexion. Seuls deux refus la laissent ouverte (K.8).
    pub(crate) fn closes(&self) -> bool {
        self.code != "too_many_sessions" && self.code != "no_such_session"
    }
}

/// Pourquoi une demande n'a pas abouti.
#[derive(Debug)]
pub(crate) enum Failure {
    /// Le client est parti : on ferme sans rien dire.
    Gone,
    /// La lecture ou l'écriture a échoué.
    Io(io::Error),
    /// Le client s'est trompé : on lui répond `ERROR`.
    Refused(ErrorReply),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Failure::Io(error)
    }
}

impl From<ErrorReply> for Failure {
    fn from(error: ErrorReply) -> Self {
        Failure::Refused(error)
    }
}

/// Lit une ligne, sans jamais lire plus de `LINE_MAX` octets.
///
/// Un client parti, même au milieu d'une ligne, donne `Failure::Gone` (K.8).
pub(crate) fn read_message(input: &mut impl BufRead) -> Result<String, Failure> {
    let mut bytes = Vec::new();
    input
        .by_ref()
        .take(LINE_MAX)
        .read_until(b'\n', &mut bytes)?;
    if bytes.pop_if(|last| *last == b'\n').is_none() {
        if bytes.len() as u64 == LINE_MAX {
            return Err(Failure::Refused(ErrorReply {
                code: "bad_frame",
                message: "ligne trop longue",
            }));
        }
        return Err(Failure::Gone);
    }
    let line = String::from_utf8(bytes).map_err(|_| ErrorReply {
        code: "bad_frame",
        message: "la ligne n'est pas du texte UTF-8",
    })?;
    Ok(line)
}

/// L'erreur pour un message qui n'a rien à faire là : son nom est inconnu, ou ce n'est pas son
/// tour.
pub(crate) fn unexpected(name: &str) -> ErrorReply {
    if NAMES.contains(&name) {
        ErrorReply {
            code: "unexpected_message",
            message: "ce message n'est pas attendu maintenant",
        }
    } else {
        ErrorReply {
            code: "bad_frame",
            message: "nom de message inconnu",
        }
    }
}

/// Écrit un message `NOM JSON` sur une ligne, et l'envoie tout de suite.
pub(crate) fn send(
    output: &mut impl Write,
    name: &str,
    content: &impl Serialize,
) -> io::Result<()> {
    let json = serde_json::to_string(content)?;
    writeln!(output, "{name} {json}")?;
    output.flush()
}

/// Coupe une ligne en deux : le nom du message, puis sa charge JSON.
///
/// Renvoie `None` s'il n'y a pas d'espace : le message est alors invalide.
pub fn split_line(line: &str) -> Option<(&str, &str)> {
    line.split_once(' ')
}

/// Traduit un texte hexadécimal en octets : « 5042 » donne `[0x50, 0x42]`.
///
/// Renvoie `None` si un caractère n'est pas hexadécimal, ou s'il en manque un.
pub fn decode_hex(text: &str) -> Option<Vec<u8>> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| match pair {
            [a, b] => Some(hex_digit(*a)? * 16 + hex_digit(*b)?),
            _ => None,
        })
        .collect()
}

/// La valeur d'un chiffre hexadécimal, de 0 à 15.
fn hex_digit(c: u8) -> Option<u8> {
    let digit = char::from(c).to_digit(16)?;
    u8::try_from(digit).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coupe_le_nom_et_la_charge() {
        assert_eq!(
            split_line("OPEN {\"proto\":1}"),
            Some(("OPEN", "{\"proto\":1}"))
        );
    }

    #[test]
    fn coupe_seulement_au_premier_espace() {
        assert_eq!(
            split_line("OPEN {\"client\":\"mon client\"}"),
            Some(("OPEN", "{\"client\":\"mon client\"}"))
        );
    }

    #[test]
    fn refuse_une_ligne_sans_espace() {
        assert_eq!(split_line("OPEN"), None);
    }

    #[test]
    fn traduit_l_hexadecimal() {
        assert_eq!(decode_hex("5042fF"), Some(vec![0x50, 0x42, 0xFF]));
        assert_eq!(decode_hex("504"), None);
        assert_eq!(decode_hex("+1"), None);
        assert_eq!(decode_hex("é"), None);
    }
}
