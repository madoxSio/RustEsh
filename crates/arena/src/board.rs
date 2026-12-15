//! Le plateau : la grille, les ressources, les murs et les agents (annexe E).
//!
//! `TurnView` est la vue du plateau pendant le tour d'UN agent : c'est elle qui
//! implémente `World`, donc qui répond aux `SENSE` et `ACT` de cet agent.

use vm::{Action, MEMORY_SIZE, World};

/// Les quatre directions de `MOVE`, dans l'ordre de la spec (E.4) : nord, est, sud, ouest.
const DIRECTIONS: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Ce que `TAKE` ramasse au plus en une fois (E.4).
const TAKE_MAX: i64 = 5;

/// L'état d'un agent : sa position, son énergie, son sac et sa mémoire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub id: u8,
    pub x: i64,
    pub y: i64,
    pub energy: i64,
    pub carried: i64,
    pub alive: bool,
    /// La mémoire de la machine, gardée d'un tour à l'autre (B.1).
    pub memory: [i64; MEMORY_SIZE],
}

/// Le plateau complet. `Clone` sert à prendre l'instantané du début de tour (E.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    pub width: i64,
    pub height: i64,
    /// Une case par position, rangées ligne par ligne : index = y * width + x.
    pub walls: Vec<bool>,
    pub resources: Vec<i64>,
    pub agents: Vec<Agent>,
    /// Le tour en cours (à partir de 1).
    pub turn: i64,
    pub turns_max: i64,
    pub eat_rate: i64,
}

impl Board {
    /// L'index de la case (x, y) dans `walls` et `resources`, ou `None` hors de la grille.
    pub fn cell(&self, x: i64, y: i64) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        usize::try_from(y * self.width + x).ok()
    }

    /// La quantité de ressource en (x, y), 0 hors de la grille.
    pub fn resource_at(&self, x: i64, y: i64) -> i64 {
        self.cell(x, y)
            .and_then(|i| self.resources.get(i).copied())
            .unwrap_or(0)
    }

    /// Vrai si (x, y) est hors de la grille ou murée : on ne peut pas y aller.
    pub fn blocked(&self, x: i64, y: i64) -> bool {
        match self.cell(x, y) {
            Some(i) => self.walls.get(i).copied().unwrap_or(true),
            None => true,
        }
    }

    /// Vrai si un agent vivant occupe (x, y).
    pub fn occupied(&self, x: i64, y: i64) -> bool {
        self.agents.iter().any(|a| a.alive && a.x == x && a.y == y)
    }

    /// Ajoute `amount` (positif ou négatif) à la ressource de la case (x, y).
    fn add_resource(&mut self, x: i64, y: i64, amount: i64) {
        if let Some(r) = self.cell(x, y).and_then(|i| self.resources.get_mut(i)) {
            *r = r.saturating_add(amount);
        }
    }

    /// Le nombre d'agents encore en vie.
    pub fn alive_count(&self) -> usize {
        self.agents.iter().filter(|a| a.alive).count()
    }

    /// Applique la fin du tour d'un agent (E.2, étapes 5 et 6) : il perd 1 d'énergie,
    /// et s'il tombe à 0 il meurt en déposant son sac sur sa case.
    pub fn end_of_turn(&mut self, index: usize) {
        let Some(agent) = self.agents.get_mut(index) else {
            return;
        };
        agent.energy = agent.energy.saturating_sub(1);
        if agent.energy <= 0 {
            agent.alive = false;
            let (x, y, carried) = (agent.x, agent.y, agent.carried);
            agent.carried = 0;
            self.add_resource(x, y, carried);
        }
    }

    /// Le plateau en texte : `#` mur, `.` vide, chiffre = ressource (9 si plus), `A`/`B` = agents.
    pub fn render(&self) -> String {
        let mut text = String::new();
        for y in 0..self.height {
            for x in 0..self.width {
                let agent = self.agents.iter().find(|a| a.alive && a.x == x && a.y == y);
                let c = match agent {
                    Some(a) => char::from(b'A'.saturating_add(a.id)),
                    None if self.blocked(x, y) => '#',
                    None => match self.resource_at(x, y) {
                        0 => '.',
                        r => char::from_digit(u32::try_from(r.min(9)).unwrap_or(9), 10)
                            .unwrap_or('9'),
                    },
                };
                text.push(c);
                text.push(' ');
            }
            text.push('\n');
        }
        text
    }
}

/// Le plateau vu par l'agent numéro `me`, pendant son tour.
pub struct TurnView<'b> {
    pub board: &'b mut Board,
    pub me: usize,
    /// Le générateur de hasard de la partie, partagé par tous les agents.
    pub rng: &'b mut Rng,
}

impl TurnView<'_> {
    fn me(&self) -> Option<&Agent> {
        self.board.agents.get(self.me)
    }

    /// L'autre agent (la partie en compte deux).
    fn other(&self) -> Option<&Agent> {
        self.board
            .agents
            .iter()
            .enumerate()
            .find(|(i, _)| *i != self.me)
            .map(|(_, a)| a)
    }

    /// Un masque de 4 bits (nord, est, sud, ouest) : bit à 1 si `test` est vrai pour ce voisin.
    fn mask(&self, test: impl Fn(&Board, i64, i64) -> bool) -> i64 {
        let Some(me) = self.me() else {
            return 0;
        };
        let mut mask = 0;
        for (bit, (dx, dy)) in DIRECTIONS.iter().enumerate() {
            if test(self.board, me.x + dx, me.y + dy) {
                mask |= 1 << bit;
            }
        }
        mask
    }

    fn try_move(&mut self, direction: i64) -> bool {
        let Some(&(dx, dy)) = usize::try_from(direction)
            .ok()
            .and_then(|d| DIRECTIONS.get(d))
        else {
            return false; // direction invalide : un simple échec (E.4)
        };
        let Some(me) = self.me() else {
            return false;
        };
        let (x, y) = (me.x + dx, me.y + dy);
        if self.board.blocked(x, y) || self.board.occupied(x, y) {
            return false;
        }
        if let Some(me) = self.board.agents.get_mut(self.me) {
            me.x = x;
            me.y = y;
            me.energy = me.energy.saturating_sub(1);
        }
        true
    }

    fn take(&mut self) -> bool {
        let Some(me) = self.me() else {
            return false;
        };
        let (x, y) = (me.x, me.y);
        let amount = self.board.resource_at(x, y).min(TAKE_MAX);
        self.board.add_resource(x, y, -amount);
        if let Some(me) = self.board.agents.get_mut(self.me) {
            me.carried = me.carried.saturating_add(amount);
        }
        true
    }

    fn drop_resource(&mut self, arg: i64) -> bool {
        if arg < 0 {
            return false;
        }
        let Some(me) = self.board.agents.get_mut(self.me) else {
            return false;
        };
        let amount = arg.min(me.carried);
        me.carried -= amount;
        let (x, y) = (me.x, me.y);
        self.board.add_resource(x, y, amount);
        true
    }

    fn eat(&mut self, arg: i64) -> bool {
        if arg < 0 {
            return false;
        }
        let eat_rate = self.board.eat_rate;
        let Some(me) = self.board.agents.get_mut(self.me) else {
            return false;
        };
        let k = arg.min(me.carried);
        me.carried -= k;
        me.energy = me.energy.saturating_add(eat_rate.saturating_mul(k));
        true
    }
}

impl World for TurnView<'_> {
    /// Les capteurs de E.3.
    fn sense(&mut self, k: u8) -> Option<i64> {
        let me = self.me()?;
        let value = match k {
            0 => me.x,
            1 => me.y,
            2 => me.energy,
            3 => me.carried,
            4 => self.board.resource_at(me.x, me.y),
            5 => self.board.turn,
            6 => i64::from(me.id),
            7 => match self.other() {
                Some(o) if o.alive => (me.x - o.x).abs() + (me.y - o.y).abs(),
                _ => -1,
            },
            8 => self.mask(|b, x, y| b.blocked(x, y)),
            9 => self.mask(|b, x, y| b.resource_at(x, y) > 0),
            10 => self.board.width - 1,
            11 => self.board.height - 1,
            12 => self.board.turns_max,
            13 => self.mask(|b, x, y| b.occupied(x, y)),
            _ => return None,
        };
        Some(value)
    }

    /// Les actions de E.4.
    fn act(&mut self, action: Action, arg: i64) -> bool {
        match action {
            Action::Move => self.try_move(arg),
            Action::Take => self.take(),
            Action::Drop => self.drop_resource(arg),
            Action::Eat => self.eat(arg),
        }
    }

    fn rand(&mut self) -> i64 {
        self.rng.next_value()
    }
}

/// Un petit générateur de hasard déterministe (xorshift64) : même graine, même partie.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Une graine nulle bloquerait xorshift sur 0 : on la remplace.
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    pub fn next_value(&mut self) -> i64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state as i64
    }
}
