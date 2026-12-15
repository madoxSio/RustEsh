//! Le déroulement d'un match : les tours (E.2) et la fin de partie (E.5).

use pbc::{Fault, Program};
use vm::{MEMORY_SIZE, Machine};

use crate::board::{Agent, Board, Rng, TurnView};

/// Les réglages d'une partie. La spec ne fixe que `turns_max` (500), `eat_rate` (10) et le
/// budget de gaz (1000) ; la grille et l'énergie de départ sont un choix à nous (ADR).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub width: i64,
    pub height: i64,
    pub turns_max: i64,
    pub gas_budget: u16,
    pub eat_rate: i64,
    pub energy_start: i64,
    pub seed: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            width: 8,
            height: 8,
            turns_max: 500,
            gas_budget: 1000,
            eat_rate: 10,
            energy_start: 100,
            seed: 42,
        }
    }
}

/// Ce qui s'est passé pendant le tour d'un agent, pour l'affichage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnLog {
    pub turn: i64,
    pub agent: u8,
    pub gas_used: u16,
    pub fault: Option<Fault>,
    pub trace: Vec<i64>,
}

/// L'issue de la partie (E.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// L'agent de cet identifiant gagne.
    Winner(u8),
    /// Match nul.
    Draw,
}

/// Une partie entre deux programmes.
pub struct Match<'p> {
    programs: [&'p Program; 2],
    gas_budget: u16,
    board: Board,
    rng: Rng,
}

impl<'p> Match<'p> {
    /// Prépare le plateau : l'agent 0 au coin nord-ouest, l'agent 1 au coin sud-est, et des
    /// ressources réparties selon un motif fixe (même config, même plateau).
    pub fn new(config: &Config, agent0: &'p Program, agent1: &'p Program) -> Self {
        let cells = usize::try_from(config.width * config.height).unwrap_or(0);
        let mut resources = vec![0; cells];
        for y in 0..config.height {
            for x in 0..config.width {
                let index = usize::try_from(y * config.width + x).ok();
                if (x * 3 + y * 5) % 7 == 2
                    && let Some(r) = index.and_then(|i| resources.get_mut(i))
                {
                    *r = 10;
                }
            }
        }
        let agent = |id: u8, x: i64, y: i64| Agent {
            id,
            x,
            y,
            energy: config.energy_start,
            carried: 0,
            alive: true,
            memory: [0; MEMORY_SIZE],
        };
        let board = Board {
            width: config.width,
            height: config.height,
            walls: vec![false; cells],
            resources,
            agents: vec![
                agent(0, 0, 0),
                agent(1, config.width - 1, config.height - 1),
            ],
            turn: 0,
            turns_max: config.turns_max,
            eat_rate: config.eat_rate,
        };
        Self {
            programs: [agent0, agent1],
            gas_budget: config.gas_budget,
            board,
            rng: Rng::new(config.seed),
        }
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    /// Vrai quand la partie est terminée (E.5) : `turns_max` atteint, ou au plus un survivant.
    pub fn is_over(&self) -> bool {
        self.board.turn >= self.board.turns_max || self.board.alive_count() <= 1
    }

    /// Joue un tour complet : chaque agent vivant, dans l'ordre de son identifiant (E.2).
    pub fn play_turn(&mut self) -> Vec<TurnLog> {
        self.board.turn += 1;
        let mut logs = Vec::new();
        for (index, program) in self.programs.into_iter().enumerate() {
            let Some(agent) = self.board.agents.get(index) else {
                continue;
            };
            if !agent.alive {
                continue;
            }
            let (id, memory) = (agent.id, agent.memory);

            // 1. Instantané de l'agent et du monde.
            let snapshot = self.board.clone();

            // 2. et 3. Machine neuve (pile vide, pc = 0, plein de gaz) avec la mémoire de
            // l'agent, puis exécution jusqu'à HALT ou une faute.
            let mut machine = Machine::with_memory(program, self.gas_budget, memory);
            let mut view = TurnView {
                board: &mut self.board,
                me: index,
                rng: &mut self.rng,
            };
            let result = machine.run(&mut view);

            match result {
                Ok(()) => {
                    if let Some(agent) = self.board.agents.get_mut(index) {
                        agent.memory = *machine.memory();
                    }
                }
                // 4. Faute : on restaure l'instantané (la mémoire de l'agent comprise).
                Err(_) => self.board = snapshot,
            }

            // 5. et 6. Perte d'énergie du tour, et mort éventuelle.
            self.board.end_of_turn(index);

            logs.push(TurnLog {
                turn: self.board.turn,
                agent: id,
                gas_used: machine.gas_used(),
                fault: result.err(),
                trace: machine.trace().to_vec(),
            });
        }
        logs
    }

    /// Le résultat selon E.5 : le plus grand `carried`, puis la plus grande `energy`, sinon nul.
    pub fn outcome(&self) -> Outcome {
        let mut agents = self.board.agents.iter();
        let (Some(a), Some(b)) = (agents.next(), agents.next()) else {
            return Outcome::Draw;
        };
        let key = |x: &Agent| (x.carried, x.energy);
        match key(a).cmp(&key(b)) {
            std::cmp::Ordering::Greater => Outcome::Winner(a.id),
            std::cmp::Ordering::Less => Outcome::Winner(b.id),
            std::cmp::Ordering::Equal => Outcome::Draw,
        }
    }

    /// Joue la partie jusqu'au bout et renvoie son issue.
    pub fn play(&mut self) -> Outcome {
        while !self.is_over() {
            self.play_turn();
        }
        self.outcome()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbc::assemble;

    fn agent(source: &str) -> Program {
        Program::load(&assemble(source).unwrap()).unwrap()
    }

    const IDLER: &str = include_str!("../../../agents/idler.asm");
    const RECOLTEUR: &str = include_str!("../../../agents/recolteur.asm");

    #[test]
    fn deux_idlers_font_match_nul() {
        let idler = agent(IDLER);
        let mut partie = Match::new(&Config::default(), &idler, &idler);
        assert_eq!(partie.play(), Outcome::Draw);
        // Personne ne mange : les deux meurent au tour 100 (100 d'énergie, -1 par tour).
        assert_eq!(partie.board().turn, 100);
        assert_eq!(partie.board().alive_count(), 0);
    }

    #[test]
    fn le_recolteur_bat_l_idler() {
        let idler = agent(IDLER);
        let recolteur = agent(RECOLTEUR);
        let mut partie = Match::new(&Config::default(), &recolteur, &idler);
        assert_eq!(partie.play(), Outcome::Winner(0));
        assert!(partie.board().agents.first().unwrap().carried > 0);
    }

    #[test]
    fn meme_graine_meme_partie() {
        let idler = agent(IDLER);
        let recolteur = agent(RECOLTEUR);
        let mut a = Match::new(&Config::default(), &recolteur, &idler);
        let mut b = Match::new(&Config::default(), &recolteur, &idler);
        a.play();
        b.play();
        assert_eq!(a.board(), b.board());
    }

    #[test]
    fn move_deplace_l_agent_et_coute_de_l_energie() {
        // MOVE vers l'est (1), depuis (0, 0).
        let bouge = agent("PUSHI16 1\nACT 0\nHALT");
        let idler = agent(IDLER);
        let mut partie = Match::new(&Config::default(), &bouge, &idler);
        let logs = partie.play_turn();
        let moi = partie.board().agents.first().unwrap();
        assert_eq!((moi.x, moi.y), (1, 0));
        assert_eq!(moi.energy, 100 - 1 - 1); // le déplacement + le tour
        assert_eq!(logs.first().unwrap().fault, None);
    }

    #[test]
    fn move_hors_grille_echoue_sans_faute() {
        // MOVE vers le nord depuis (0, 0) : bord de la grille. ACT empile 0, que l'on trace.
        let bouge = agent("PUSHI16 0\nACT 0\nTRACE\nHALT");
        let idler = agent(IDLER);
        let mut partie = Match::new(&Config::default(), &bouge, &idler);
        let logs = partie.play_turn();
        assert_eq!(logs.first().unwrap().trace, vec![0]);
        assert_eq!(partie.board().agents.first().unwrap().x, 0);
    }

    #[test]
    fn une_faute_annule_le_tour_mais_pas_la_perte_d_energie() {
        // Écrit 7 en mémoire et bouge, puis divise par zéro : tout doit être annulé.
        let fautif =
            agent("PUSHI16 7\nSTORE 0\nPUSHI16 1\nACT 0\nDROP\nPUSHI16 1\nPUSHI16 0\nDIV\nHALT");
        let idler = agent(IDLER);
        let mut partie = Match::new(&Config::default(), &fautif, &idler);
        let logs = partie.play_turn();
        assert_eq!(logs.first().unwrap().fault, Some(Fault::DivByZero));
        let moi = partie.board().agents.first().unwrap();
        assert_eq!((moi.x, moi.y), (0, 0)); // le déplacement est annulé
        assert_eq!(moi.memory.first(), Some(&0)); // l'écriture en mémoire aussi
        assert_eq!(moi.energy, 99); // mais le tour coûte quand même 1
    }

    #[test]
    fn la_memoire_persiste_d_un_tour_a_l_autre() {
        // Chaque tour : mem[0] += 1.
        let compteur = agent("LOAD 0\nPUSHI16 1\nADD\nSTORE 0\nHALT");
        let idler = agent(IDLER);
        let mut partie = Match::new(&Config::default(), &compteur, &idler);
        for _ in 0..3 {
            partie.play_turn();
        }
        assert_eq!(
            partie.board().agents.first().unwrap().memory.first(),
            Some(&3)
        );
    }

    #[test]
    fn capteurs_de_position_et_d_identite() {
        // SENSE 0 (x), SENSE 1 (y), SENSE 6 (id), SENSE 10 (x_max), SENSE 8 (masque des bords).
        let source =
            "SENSE 0\nTRACE\nSENSE 1\nTRACE\nSENSE 6\nTRACE\nSENSE 10\nTRACE\nSENSE 8\nTRACE\nHALT";
        let p = agent(source);
        let mut partie = Match::new(&Config::default(), &p, &p);
        let logs = partie.play_turn();
        assert_eq!(logs.first().unwrap().trace, vec![0, 0, 0, 7, 0b1001]); // coin nord-ouest
        assert_eq!(logs.get(1).unwrap().trace, vec![7, 7, 1, 7, 0b0110]); // coin sud-est
    }
}
