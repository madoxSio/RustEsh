//! La conversation avec le client : lire un message, y répondre (K.4).

use std::io::{self, BufRead, Write};

use pbc::Program;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vm::{MEMORY_SIZE, Machine};

use crate::SPEC_VERSION;
use crate::message::{ErrorReply, Failure, decode_hex, read_message, send, split_line, unexpected};
use crate::remote::Remote;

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

/// Le contenu de `SESSION` : le programme est chargé, voici son numéro.
#[derive(Serialize)]
struct Session {
    session: String,
    pbc_sha256: String,
    code_len: usize,
}

/// Le contenu de `EXEC` : quel programme lancer, avec quelle mémoire et quel gaz.
#[derive(Deserialize)]
struct Exec {
    session: String,
    mem: Vec<i64>,
    budget: i64,
}

/// L'action tentée par le programme, dans `RESULT`.
#[derive(Serialize)]
struct Act {
    kind: &'static str,
    arg: i64,
    ok: bool,
}

/// Le contenu de `RESULT` : tout ce que l'exécution a donné.
#[derive(Serialize)]
struct RunResult {
    mem: Vec<i64>,
    gas_used: u16,
    fault: Option<String>,
    act: Option<Act>,
    trace: Vec<i64>,
}

/// Sert un client, du premier message jusqu'à la fin de la connexion.
pub fn serve(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    match talk(input, output) {
        Ok(()) | Err(Failure::Gone) => Ok(()),
        Err(Failure::Io(error)) => Err(error),
        Err(Failure::Refused(error)) => send(output, "ERROR", &error),
    }
}

/// La conversation : le bonjour, puis les demandes une par une. S'arrête au premier échec qui
/// ferme la connexion.
fn talk(input: &mut impl BufRead, output: &mut impl Write) -> Result<(), Failure> {
    let ready = open(&read_message(input)?)?;
    send(output, "READY", &ready)?;

    let mut programs = Vec::new();
    loop {
        let line = read_message(input)?;
        match answer(&line, &mut programs, input, output) {
            Err(Failure::Refused(error)) if !error.closes() => send(output, "ERROR", &error)?,
            other => other?,
        }
    }
}

/// Répond à une demande : `SUBMIT` ou `EXEC`.
fn answer(
    line: &str,
    programs: &mut Vec<Program>,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<(), Failure> {
    match split_line(line) {
        Some(("SUBMIT", json)) => {
            let session = submit(json, programs)?;
            send(output, "SESSION", &session)?;
        }
        Some(("EXEC", json)) => {
            let result = run(json, programs, input, output)?;
            send(output, "RESULT", &result)?;
        }
        Some((name, _)) => return Err(Failure::Refused(unexpected(name))),
        None => {
            return Err(Failure::Refused(ErrorReply {
                code: "bad_frame",
                message: "il manque l'espace entre le nom et le contenu",
            }));
        }
    }
    Ok(())
}

/// Traite le premier message : ce doit être un `OPEN` avec la version 1 du protocole.
fn open(line: &str) -> Result<Ready, ErrorReply> {
    let (name, json) = split_line(line).ok_or(ErrorReply {
        code: "bad_frame",
        message: "il manque l'espace entre le nom et le contenu",
    })?;
    if name != "OPEN" {
        return Err(unexpected(name));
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
fn submit(json: &str, programs: &mut Vec<Program>) -> Result<Session, ErrorReply> {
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

/// Traite un `EXEC` : vérifie la demande, puis fait tourner la machine.
fn run(
    json: &str,
    programs: &[Program],
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<RunResult, Failure> {
    let exec: Exec = serde_json::from_str(json).map_err(|_| ErrorReply {
        code: "bad_frame",
        message: "le contenu de EXEC est invalide",
    })?;
    if !valid_session(&exec.session) {
        return Err(Failure::Refused(ErrorReply {
            code: "bad_frame",
            message: "numéro de session mal formé",
        }));
    }
    let program = find_program(&exec.session, programs).ok_or(ErrorReply {
        code: "no_such_session",
        message: "session inconnue",
    })?;
    let memory: [i64; MEMORY_SIZE] = exec.mem.try_into().map_err(|_| ErrorReply {
        code: "bad_memory",
        message: "la mémoire doit avoir 256 valeurs",
    })?;
    let budget = u16::try_from(exec.budget)
        .ok()
        .filter(|&budget| budget > 0)
        .ok_or(ErrorReply {
            code: "bad_budget",
            message: "le budget doit être entre 1 et 65535",
        })?;

    let mut machine = Machine::with_memory(program, budget, memory);
    let mut world = Remote {
        input,
        output,
        failure: None,
    };
    let outcome = machine.run(&mut world);
    if let Some(failure) = world.failure {
        return Err(failure);
    }

    Ok(RunResult {
        mem: machine.memory().to_vec(),
        gas_used: machine.gas_used(),
        fault: outcome.err().map(|fault| fault.to_string()),
        act: machine.act().map(|act| Act {
            kind: act.action.name(),
            arg: act.arg,
            ok: act.ok,
        }),
        trace: machine.trace().to_vec(),
    })
}

/// Vrai si le numéro de session a 1 à 64 caractères, tous permis par K.4.
fn valid_session(session: &str) -> bool {
    (1..=64).contains(&session.len())
        && session
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Le programme de cette session : « 1 » est le premier déposé.
fn find_program<'a>(session: &str, programs: &'a [Program]) -> Option<&'a Program> {
    programs
        .iter()
        .enumerate()
        .find(|(index, _)| (index + 1).to_string() == session)
        .map(|(_, program)| program)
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

    /// PUSHI16 3, PUSHI16 4, ADD, TRACE, HALT.
    const TROIS_PLUS_QUATRE: &str = "SUBMIT \"50424331010000000000000902000302000410f000\"\n";

    /// Dépose 3 + 4, puis envoie un `EXEC` avec ces réglages.
    fn execute(session: &str, cases: usize, budget: i64) -> String {
        let mem = vec!["0"; cases].join(",");
        converse(&format!(
            "OPEN {{\"proto\":1}}\n{TROIS_PLUS_QUATRE}EXEC {{\"session\":\"{session}\",\"mem\":[{mem}],\"budget\":{budget}}}\n"
        ))
    }

    #[test]
    fn exec_recoit_result() {
        let reponse = execute("1", 256, 1000);
        assert!(reponse.ends_with("\"gas_used\":5,\"fault\":null,\"act\":null,\"trace\":[7]}\n"));
    }

    #[test]
    fn exec_rend_la_faute() {
        assert!(execute("1", 256, 3).contains("\"gas_used\":2,\"fault\":\"OutOfGas\""));
    }

    #[test]
    fn exec_refuse_les_mauvaises_demandes() {
        assert!(execute("2", 256, 1000).contains("no_such_session"));
        assert!(execute("a b", 256, 1000).contains("bad_frame"));
        assert!(execute("1", 255, 1000).contains("bad_memory"));
        assert!(execute("1", 256, 0).contains("bad_budget"));
        assert!(execute("1", 256, 65536).contains("bad_budget"));
    }

    /// SENSE 7, ACT 0, TRACE, RAND, TRACE, HALT, lancé avec ces réponses du client.
    fn joue(reponses: &str) -> String {
        let mem = vec!["0"; 256].join(",");
        converse(&format!(
            "OPEN {{\"proto\":1}}\nSUBMIT \"50424331010000000000000860076100f070f000\"\nEXEC {{\"session\":\"1\",\"mem\":[{mem}],\"budget\":1000}}\n{reponses}"
        ))
    }

    #[test]
    fn les_questions_passent_par_le_client() {
        let sortie = joue("SENSED {\"value\":2}\nACTED {\"ok\":true}\nDREW {\"value\":42}\n");
        assert!(
            sortie.contains(
                "\nSENSE {\"k\":7}\nACT {\"kind\":\"MOVE\",\"arg\":2}\nRAND {}\nRESULT {"
            )
        );
        assert!(sortie.ends_with(
            "\"gas_used\":27,\"fault\":null,\"act\":{\"kind\":\"MOVE\",\"arg\":2,\"ok\":true},\"trace\":[1,42]}\n"
        ));
    }

    #[test]
    fn capteur_inconnu_du_client_donne_bad_sensor() {
        let sortie = joue("SENSED {\"fault\":\"BadSensor\"}\n");
        assert!(sortie.contains("\"gas_used\":8,\"fault\":\"BadSensor\""));
    }

    #[test]
    fn mauvaise_reponse_ferme_sans_result() {
        let cas = [
            ("ACTED {\"ok\":true}\n", "unexpected_message"),
            ("SENSED {}\n", "bad_frame"),
            (
                "SENSED {\"value\":1,\"fault\":\"BadSensor\"}\n",
                "bad_frame",
            ),
        ];
        for (reponse, code) in cas {
            let sortie = joue(reponse);
            assert!(sortie.contains(code), "{reponse}");
            assert!(!sortie.contains("RESULT"), "{reponse}");
        }
    }

    #[test]
    fn client_parti_pendant_une_question_ne_recoit_plus_rien() {
        assert!(joue("").ends_with("SENSE {\"k\":7}\n"));
        assert!(joue("SENSED {\"value\":2}\n").ends_with("\"arg\":2}\n"));
    }

    #[test]
    fn nom_inconnu_donne_bad_frame() {
        assert!(converse("BONJOUR {}\n").contains("bad_frame"));
        assert!(converse("OPEN {\"proto\":1}\nBONJOUR {}\n").contains("bad_frame"));
        assert!(joue("BONJOUR {}\n").contains("bad_frame"));
    }

    #[test]
    fn ligne_trop_longue_donne_bad_frame() {
        // La plus longue ligne permise fait 196 678 octets, saut de ligne compris.
        let bonjour = "OPEN {\"proto\":1}";
        let permise = format!("{bonjour}{}\n", " ".repeat(196_677 - bonjour.len()));
        let trop_longue = format!("{bonjour}{}\n", " ".repeat(196_678 - bonjour.len()));
        assert!(converse(&permise).contains("READY"));
        assert!(converse(&trop_longue).contains("bad_frame"));
    }

    #[test]
    fn octets_qui_ne_sont_pas_du_texte_donnent_bad_frame() {
        let mut output = Vec::new();
        serve(&mut [0xFF, 0xFE, b'\n'].as_slice(), &mut output).unwrap();
        assert!(String::from_utf8(output).unwrap().contains("bad_frame"));
    }
}
