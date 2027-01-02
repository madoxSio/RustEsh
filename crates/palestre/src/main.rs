//! La commande `palestre` : assembler un agent, l'exécuter seul, ou jouer un match.

use std::fs::{File, OpenOptions};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arena::{Config, Match, Outcome};
use clap::{Parser, Subcommand};
use exec::SPEC_VERSION;
use pbc::{Program, assemble};
use vm::{Machine, NoWorld};

#[derive(Parser)]
#[command(name = "palestre", about = "Machine PBC, assembleur et arène locale")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Assemble un fichier texte (.asm) en fichier .pbc.
    Asm {
        /// Le fichier source.
        input: PathBuf,
        /// Le fichier .pbc à écrire.
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Exécute un agent une fois, sans monde, et affiche le résultat.
    Run {
        /// Le programme (.pbc, ou .asm assemblé à la volée).
        agent: PathBuf,
        /// Le budget de gaz.
        #[arg(long, default_value_t = 1000)]
        budget: u16,
    },
    /// Sert un client à travers deux fichiers (annexe K).
    Exec {
        /// Le fichier où le client écrit ses messages.
        #[arg(long = "in")]
        input: PathBuf,
        /// Le fichier où le serveur écrit ses réponses.
        #[arg(long = "out")]
        output: PathBuf,
    },
    /// Joue un match local entre deux agents.
    Match {
        /// L'agent 0 (départ au coin nord-ouest).
        agent0: PathBuf,
        /// L'agent 1 (départ au coin sud-est).
        agent1: PathBuf,
        /// Nombre maximum de tours.
        #[arg(long, default_value_t = 500)]
        turns: i64,
        /// Graine du hasard (même graine = même match).
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Affiche le plateau à chaque tour.
        #[arg(long)]
        show: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Asm { input, output } => cmd_asm(&input, &output),
        Command::Run { agent, budget } => cmd_run(&agent, budget),
        Command::Exec { input, output } => cmd_exec(&input, &output),
        Command::Match {
            agent0,
            agent1,
            turns,
            seed,
            show,
        } => cmd_match(&agent0, &agent1, turns, seed, show),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("erreur : {message}");
            ExitCode::FAILURE
        }
    }
}

/// Lit un agent : assemblé s'il finit par `.asm`, chargé tel quel sinon.
fn load_agent(path: &Path) -> Result<Program, String> {
    let bytes = if path.extension().is_some_and(|e| e == "asm") {
        let source = std::fs::read_to_string(path)
            .map_err(|e| format!("lecture de {} : {e}", path.display()))?;
        assemble(&source).map_err(|e| format!("{} : {e}", path.display()))?
    } else {
        std::fs::read(path).map_err(|e| format!("lecture de {} : {e}", path.display()))?
    };
    Program::load(&bytes).map_err(|fault| format!("{} refusé : {fault}", path.display()))
}

fn cmd_asm(input: &Path, output: &Path) -> Result<(), String> {
    let source = std::fs::read_to_string(input)
        .map_err(|e| format!("lecture de {} : {e}", input.display()))?;
    let bytes = assemble(&source).map_err(|e| format!("{} : {e}", input.display()))?;
    std::fs::write(output, &bytes)
        .map_err(|e| format!("écriture de {} : {e}", output.display()))?;
    println!(
        "{} → {} ({} octets)",
        input.display(),
        output.display(),
        bytes.len()
    );
    Ok(())
}

fn cmd_run(agent: &Path, budget: u16) -> Result<(), String> {
    let program = load_agent(agent)?;
    let mut machine = Machine::new(&program, budget);
    let result = machine.run(&mut NoWorld);
    println!("spec     : {SPEC_VERSION}");
    println!("faute    : {}", fault_text(result.err()));
    println!("gaz      : {} / {budget}", machine.gas_used());
    println!("trace    : {:?}", machine.trace());
    Ok(())
}

fn cmd_exec(input: &Path, output: &Path) -> Result<(), String> {
    // L'ordre compte : l'entrée d'abord, sinon client et serveur s'attendent sans fin (K.0).
    let reader =
        File::open(input).map_err(|e| format!("ouverture de {} : {e}", input.display()))?;
    let mut writer = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(output)
        .map_err(|e| format!("ouverture de {} : {e}", output.display()))?;
    exec::server::serve(&mut BufReader::new(reader), &mut writer)
        .map_err(|e| format!("échange avec le client : {e}"))
}

fn cmd_match(a: &Path, b: &Path, turns: i64, seed: u64, show: bool) -> Result<(), String> {
    let program0 = load_agent(a)?;
    let program1 = load_agent(b)?;
    let config = Config {
        turns_max: turns,
        seed,
        ..Config::default()
    };
    let mut game = Match::new(&config, &program0, &program1);
    println!("Match : A = {}  contre  B = {}", a.display(), b.display());
    println!("{}", game.board().render());

    while !game.is_over() {
        let logs = game.play_turn();
        for log in logs.iter().filter(|l| l.fault.is_some()) {
            println!(
                "tour {:>3} : agent {} faute {}",
                log.turn,
                agent_letter(log.agent),
                fault_text(log.fault)
            );
        }
        if show {
            println!(
                "--- tour {} ---\n{}",
                game.board().turn,
                game.board().render()
            );
        }
    }

    let board = game.board();
    println!("Fin après {} tours.\n{}", board.turn, board.render());
    for agent in &board.agents {
        println!(
            "agent {} : sac = {:>3}, énergie = {:>3}, {}",
            agent_letter(agent.id),
            agent.carried,
            agent.energy,
            if agent.alive { "vivant" } else { "mort" }
        );
    }
    match game.outcome() {
        Outcome::Winner(id) => println!("Vainqueur : agent {}", agent_letter(id)),
        Outcome::Draw => println!("Match nul"),
    }
    Ok(())
}

fn agent_letter(id: u8) -> char {
    char::from(b'A'.saturating_add(id))
}

fn fault_text(fault: Option<pbc::Fault>) -> String {
    fault.map_or_else(|| "aucune".to_string(), |f| f.to_string())
}
