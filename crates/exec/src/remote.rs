//! Le monde vu à distance : chaque question de la machine est posée au client (K.6).

use std::io::{BufRead, Write};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use vm::{Action, World};

use crate::message::{ErrorReply, Failure, read_message, send, split_line, unexpected};

/// Un monde qui ne sait rien : il demande tout au client.
pub(crate) struct Remote<'a, R, W> {
    pub(crate) input: &'a mut R,
    pub(crate) output: &'a mut W,
    /// Le premier problème rencontré. Dès qu'il y en a un, on ne pose plus de question.
    pub(crate) failure: Option<Failure>,
}

#[derive(Serialize)]
struct SenseQuestion {
    k: u8,
}

/// La réponse à `SENSE` : une valeur ou une faute, jamais les deux.
#[derive(Deserialize)]
struct Sensed {
    value: Option<i64>,
    fault: Option<String>,
}

#[derive(Serialize)]
struct ActQuestion {
    kind: &'static str,
    arg: i64,
}

#[derive(Deserialize)]
struct Acted {
    ok: bool,
}

#[derive(Serialize)]
struct RandQuestion {}

#[derive(Deserialize)]
struct Drew {
    value: i64,
}

impl<R: BufRead, W: Write> Remote<'_, R, W> {
    /// Pose une question, sauf s'il y a déjà eu un problème. Un échec est retenu.
    fn ask<T: DeserializeOwned>(
        &mut self,
        name: &str,
        question: &impl Serialize,
        expected: &str,
    ) -> Option<T> {
        if self.failure.is_some() {
            return None;
        }
        match self.exchange(name, question, expected) {
            Ok(answer) => Some(answer),
            Err(failure) => {
                self.failure = Some(failure);
                None
            }
        }
    }

    /// Un aller-retour : envoie la question, attend la réponse nommée `expected`.
    fn exchange<T: DeserializeOwned>(
        &mut self,
        name: &str,
        question: &impl Serialize,
        expected: &str,
    ) -> Result<T, Failure> {
        send(self.output, name, question)?;
        let line = read_message(self.input)?;
        let (received, json) = split_line(&line).ok_or(ErrorReply {
            code: "bad_frame",
            message: "il manque l'espace entre le nom et le contenu",
        })?;
        if received != expected {
            return Err(Failure::Refused(unexpected(received)));
        }
        let answer = serde_json::from_str(json).map_err(|_| ErrorReply {
            code: "bad_frame",
            message: "le contenu de la réponse est invalide",
        })?;
        Ok(answer)
    }
}

impl<R: BufRead, W: Write> World for Remote<'_, R, W> {
    fn sense(&mut self, k: u8) -> Option<i64> {
        let answer: Sensed = self.ask("SENSE", &SenseQuestion { k }, "SENSED")?;
        match (answer.value, answer.fault.as_deref()) {
            (Some(value), None) => Some(value),
            (None, Some("BadSensor")) => None,
            _ => {
                self.failure = Some(Failure::Refused(ErrorReply {
                    code: "bad_frame",
                    message: "SENSED attend une valeur ou la faute BadSensor",
                }));
                None
            }
        }
    }

    fn act(&mut self, action: Action, arg: i64) -> bool {
        let question = ActQuestion {
            kind: action.name(),
            arg,
        };
        self.ask("ACT", &question, "ACTED")
            .is_some_and(|answer: Acted| answer.ok)
    }

    fn rand(&mut self) -> i64 {
        self.ask("RAND", &RandQuestion {}, "DREW")
            .map_or(0, |answer: Drew| answer.value)
    }
}
