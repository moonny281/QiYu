use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread;

use ime_crypto::MasterKey;

use crate::engine::{CoreEngine, EngineOutput};

type Job = Box<dyn FnOnce(&mut CoreEngine) + Send + 'static>;

enum ActorCommand {
    Run(Job),
    Shutdown,
}

/// Thread-safe handle communicating with the single dedicated IME Actor thread.
/// A panic inside a job is contained: the composition is reset and the actor keeps running.
pub struct EngineActorHandle {
    tx: Sender<ActorCommand>,
}

impl EngineActorHandle {
    pub fn spawn(dict_dir: PathBuf, user_db_path: Option<PathBuf>, dek: Option<MasterKey>) -> Self {
        let (tx, rx) = mpsc::channel::<ActorCommand>();
        let _ = thread::Builder::new()
            .name("qiyu-ime-actor".to_string())
            .spawn(move || {
                let mut engine = CoreEngine::new(dict_dir, user_db_path, dek);
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        ActorCommand::Run(job) => {
                            if catch_unwind(AssertUnwindSafe(|| job(&mut engine))).is_err() {
                                let _ = engine.reset_composition();
                            }
                        }
                        ActorCommand::Shutdown => {
                            let _ = engine.flush_habits();
                            break;
                        }
                    }
                }
            });
        Self { tx }
    }

    /// Run a closure on the actor thread and wait for its result.
    pub fn call<R, F>(&self, f: F) -> Option<R>
    where
        R: Send + 'static,
        F: FnOnce(&mut CoreEngine) -> R + Send + 'static,
    {
        let (rtx, rrx) = mpsc::channel();
        let job: Job = Box::new(move |e| {
            let _ = rtx.send(f(e));
        });
        self.tx.send(ActorCommand::Run(job)).ok()?;
        rrx.recv().ok()
    }

    pub fn out<F>(&self, f: F) -> Option<EngineOutput>
    where
        F: FnOnce(&mut CoreEngine) -> EngineOutput + Send + 'static,
    {
        self.call(f)
    }
}

impl Drop for EngineActorHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(ActorCommand::Shutdown);
    }
}
