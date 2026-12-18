//! P8.5 phase 5a: the helper R for RCraft's own background questions.
//!
//! The user's R is one R. While it runs a long command, a question RCraft
//! asks for itself (help text, a package's manual) would wait behind that
//! command. This is a second, ordinary R session in a Web Worker of its own
//! that answers such questions at once. It knows nothing of the user's
//! objects, so only questions that need none go to it (`Engine::
//! query_background`). It starts the first time it is asked for, in the
//! background.

use std::sync::mpsc::{channel, Receiver, TryRecvError};

use rcraft_rhost::{Session, SessionConfig, SessionError};

use crate::link;

enum State {
    /// Not asked for yet.
    Idle,
    /// Starting in the background; its session comes on the channel.
    Starting(Receiver<Result<Session, SessionError>>),
    Ready(Box<Session>),
    /// It did not start, or it ended: questions wait for the user's R.
    Gone,
}

/// The helper R. See the module's note.
pub struct Helper {
    config: SessionConfig,
    state: State,
}

impl Helper {
    pub fn new(config: SessionConfig) -> Helper {
        Helper {
            config,
            state: State::Idle,
        }
    }

    /// The helper's session once it is up. The first call starts it (in the
    /// background), so until it is ready this gives `None`.
    pub fn session(&mut self) -> Option<&mut Session> {
        if matches!(self.state, State::Idle) {
            let (tx, rx) = channel();
            let config = self.config.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = tx.send(link::start(config, false).await);
            });
            self.state = State::Starting(rx);
        }
        if let State::Starting(rx) = &self.state {
            self.state = match rx.try_recv() {
                Ok(Ok(session)) => State::Ready(Box::new(session)),
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => State::Gone,
                Err(TryRecvError::Empty) => return None,
            };
        }
        if matches!(&self.state, State::Ready(s) if !s.is_running()) {
            self.state = State::Gone;
        }
        match &mut self.state {
            State::Ready(session) => Some(session.as_mut()),
            _ => None,
        }
    }
}
