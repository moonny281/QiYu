use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread;

use ime_crypto::MasterKey;

use crate::engine::{CoreEngine, EngineOutput, InputMode};

enum ActorCommand {
    ProcessKey {
        ch: char,
        unix_secs: i64,
        reply: Sender<EngineOutput>,
    },
    Backspace {
        unix_secs: i64,
        reply: Sender<EngineOutput>,
    },
    SelectCandidate {
        index: usize,
        unix_secs: i64,
        reply: Sender<EngineOutput>,
    },
    DeleteCandidate {
        index: usize,
        reply: Sender<EngineOutput>,
    },
    SetMode {
        mode: InputMode,
        reply: Sender<EngineOutput>,
    },
    SetIncognito {
        enabled: bool,
        reply: Sender<EngineOutput>,
    },
    Reset {
        reply: Sender<EngineOutput>,
    },
    ImportDict {
        source: PathBuf,
        name: String,
        reply: Sender<Result<u32, String>>,
    },
    Flush {
        reply: Sender<Result<(), String>>,
    },
    Shutdown,
}

/// Thread-safe handle communicating with the single dedicated IME Actor thread.
pub struct EngineActorHandle {
    tx: Sender<ActorCommand>,
}

impl EngineActorHandle {
    pub fn spawn(
        dict_dir: PathBuf,
        user_db_path: Option<PathBuf>,
        dek: Option<MasterKey>,
    ) -> Self {
        let (tx, rx) = mpsc::channel::<ActorCommand>();
        let _ = thread::Builder::new()
            .name("qiyu-ime-actor".to_string())
            .spawn(move || {
                let mut engine = CoreEngine::new(dict_dir, user_db_path, dek);
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        ActorCommand::ProcessKey { ch, unix_secs, reply } => {
                            let _ = reply.send(engine.process_key(ch, unix_secs));
                        }
                        ActorCommand::Backspace { unix_secs, reply } => {
                            let _ = reply.send(engine.backspace(unix_secs));
                        }
                        ActorCommand::SelectCandidate { index, unix_secs, reply } => {
                            let _ = reply.send(engine.select_candidate(index, unix_secs));
                        }
                        ActorCommand::DeleteCandidate { index, reply } => {
                            let _ = reply.send(engine.delete_candidate(index));
                        }
                        ActorCommand::SetMode { mode, reply } => {
                            let _ = reply.send(engine.set_mode(mode));
                        }
                        ActorCommand::SetIncognito { enabled, reply } => {
                            let _ = reply.send(engine.set_incognito(enabled));
                        }
                        ActorCommand::Reset { reply } => {
                            let _ = reply.send(engine.reset_composition());
                        }
                        ActorCommand::ImportDict { source, name, reply } => {
                            let _ = reply.send(engine.import_dictionary(&source, &name));
                        }
                        ActorCommand::Flush { reply } => {
                            let _ = reply.send(engine.flush_habits());
                        }
                        ActorCommand::Shutdown => break,
                    }
                }
            });
        Self { tx }
    }

    pub fn process_key(&self, ch: char, unix_secs: i64) -> Option<EngineOutput> {
        let (rtx, rrx) = mpsc::channel();
        self.tx.send(ActorCommand::ProcessKey { ch, unix_secs, reply: rtx }).ok()?;
        rrx.recv().ok()
    }

    pub fn backspace(&self, unix_secs: i64) -> Option<EngineOutput> {
        let (rtx, rrx) = mpsc::channel();
        self.tx.send(ActorCommand::Backspace { unix_secs, reply: rtx }).ok()?;
        rrx.recv().ok()
    }

    pub fn select_candidate(&self, index: usize, unix_secs: i64) -> Option<EngineOutput> {
        let (rtx, rrx) = mpsc::channel();
        self.tx.send(ActorCommand::SelectCandidate { index, unix_secs, reply: rtx }).ok()?;
        rrx.recv().ok()
    }

    pub fn delete_candidate(&self, index: usize) -> Option<EngineOutput> {
        let (rtx, rrx) = mpsc::channel();
        self.tx.send(ActorCommand::DeleteCandidate { index, reply: rtx }).ok()?;
        rrx.recv().ok()
    }

    pub fn set_mode(&self, mode: InputMode) -> Option<EngineOutput> {
        let (rtx, rrx) = mpsc::channel();
        self.tx.send(ActorCommand::SetMode { mode, reply: rtx }).ok()?;
        rrx.recv().ok()
    }

    pub fn set_incognito(&self, enabled: bool) -> Option<EngineOutput> {
        let (rtx, rrx) = mpsc::channel();
        self.tx.send(ActorCommand::SetIncognito { enabled, reply: rtx }).ok()?;
        rrx.recv().ok()
    }

    pub fn reset(&self) -> Option<EngineOutput> {
        let (rtx, rrx) = mpsc::channel();
        self.tx.send(ActorCommand::Reset { reply: rtx }).ok()?;
        rrx.recv().ok()
    }

    pub fn import_dictionary(&self, source: PathBuf, name: String) -> Result<u32, String> {
        let (rtx, rrx) = mpsc::channel();
        self.tx
            .send(ActorCommand::ImportDict { source, name, reply: rtx })
            .map_err(|_| "actor disconnected".to_string())?;
        rrx.recv().map_err(|_| "actor dropped reply".to_string())?
    }

    pub fn flush(&self) -> Result<(), String> {
        let (rtx, rrx) = mpsc::channel();
        self.tx
            .send(ActorCommand::Flush { reply: rtx })
            .map_err(|_| "actor disconnected".to_string())?;
        rrx.recv().map_err(|_| "actor dropped reply".to_string())?
    }
}

impl Drop for EngineActorHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(ActorCommand::Shutdown);
    }
}
