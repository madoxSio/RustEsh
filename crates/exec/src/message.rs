//! Lecture des messages en mode texte : une ligne `NOM JSON` par message (K.2).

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
