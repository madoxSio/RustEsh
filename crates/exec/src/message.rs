//! Lecture des messages en mode texte : une ligne `NOM JSON` par message (K.2).

/// Coupe une ligne en deux : le nom du message, puis sa charge JSON.
///
/// Renvoie `None` s'il n'y a pas d'espace : le message est alors invalide.
pub fn split_line(line: &str) -> Option<(&str, &str)> {
    line.split_once(' ')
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
}
