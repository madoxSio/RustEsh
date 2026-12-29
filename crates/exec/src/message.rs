//! Lecture et écriture des messages en mode texte : une ligne `NOM JSON` par message (K.2).

use std::io::{self, BufRead, Write};

use serde::Serialize;

/// Le contenu de `ERROR` : un code de K.8 et une explication.
#[derive(Debug, Serialize)]
pub(crate) struct ErrorReply {
    pub(crate) code: &'static str,
    pub(crate) message: &'static str,
}

impl ErrorReply {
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

/// Lit une ligne. `None` si le client est parti, même au milieu d'une ligne (K.8).
pub(crate) fn read_message(input: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut line = String::new();
    input.read_line(&mut line)?;
    Ok(line.strip_suffix('\n').map(str::to_string))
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
