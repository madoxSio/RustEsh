//! Ce que la machine demande au monde extérieur : capteurs, actions, hasard (E.3, E.4, K.6).
//!
//! La machine ne connaît ni la grille ni les autres agents. Elle pose ses questions à un
//! `World`, que l'arène (match local) ou le serveur réseau (annexe K) implémente.

/// Les quatre actions de `ACT k` (E.4), dans l'ordre de leur numéro `k`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// `k = 0` : se déplacer d'une case.
    Move,
    /// `k = 1` : ramasser de la ressource.
    Take,
    /// `k = 2` : déposer de la ressource.
    Drop,
    /// `k = 3` : manger de la ressource pour gagner de l'énergie.
    Eat,
}

impl Action {
    /// L'action numéro `k`, ou `None` si `k` n'est pas dans `0..=3` (ce sera `BadAction`).
    pub fn from_k(k: u8) -> Option<Action> {
        match k {
            0 => Some(Action::Move),
            1 => Some(Action::Take),
            2 => Some(Action::Drop),
            3 => Some(Action::Eat),
            _ => None,
        }
    }

    /// Le nom de l'action tel qu'il circule dans le protocole (K.3).
    pub fn name(self) -> &'static str {
        match self {
            Action::Move => "MOVE",
            Action::Take => "TAKE",
            Action::Drop => "DROP",
            Action::Eat => "EAT",
        }
    }
}

/// L'action tentée pendant un tour, réussie ou non (le champ `act` du `RESULT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActRecord {
    pub action: Action,
    pub arg: i64,
    pub ok: bool,
}

/// Le monde vu par la machine. C'est l'équivalent d'une interface Java.
pub trait World {
    /// Valeur du capteur `k`, ou `None` si ce capteur n'existe pas (la machine lève `BadSensor`).
    fn sense(&mut self, k: u8) -> Option<i64>;

    /// Tente l'action avec son argument. Renvoie `true` si elle a réussi.
    fn act(&mut self, action: Action, arg: i64) -> bool;

    /// Un tirage aléatoire, fourni par le monde (la machine n'a pas de hasard à elle).
    fn rand(&mut self) -> i64;
}

/// Un monde vide : aucun capteur, toute action échoue, le hasard vaut 0.
/// Pratique pour les programmes qui ne parlent pas au monde, et pour les tests.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoWorld;

impl World for NoWorld {
    fn sense(&mut self, _k: u8) -> Option<i64> {
        None
    }

    fn act(&mut self, _action: Action, _arg: i64) -> bool {
        false
    }

    fn rand(&mut self) -> i64 {
        0
    }
}
