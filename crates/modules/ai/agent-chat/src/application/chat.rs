//! A session with its agent as a model (the component rule): how the agent stands (being
//! started, missing, running with its process, failed, taken to a terminal), the session's
//! id once it's open, the conversation and what went wrong last.
//!
//! Starting the agent is its effect (`acp-start`: found, then started; one that falls is a
//! failure said). What's sent to the process — a prompt, a stop, a permission's answer — is
//! decided in the model and handed to the process by its effects; what the agent says is
//! taken in at the poll ([`ChatMessage::Heard`]), from the process's own threads.

use std::path::PathBuf;
use std::sync::Arc;

use acp::Conversation;
use acp::{AgentLink, AgentStarter, Event, Start};
use agents::Launch;
use i18n::t;
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

/// The pool the agent is started on.
const POOL: &str = "acp-start";

/// What the tab is opened with.
#[derive(Debug, Clone)]
pub struct ChatStart {
    pub agent: &'static str,
    pub session: Option<String>,
    pub folder: PathBuf,
    pub title: String,
}

/// How the agent stands.
#[derive(Default)]
pub enum Phase {
    /// Not asked yet (the first paint starts it).
    #[default]
    Idle,
    Starting,
    /// Its adapter isn't installed: how it would be.
    Missing(Option<Launch>),
    Running(Box<dyn AgentLink>),
    Failed(String),
    /// Taken to a terminal: the tab closes.
    Moved,
}

/// What starting it came to.
pub enum Started {
    Agent(Box<dyn AgentLink>),
    Missing(Option<Launch>),
    Failed(String),
}

/// What's handed to the process.
enum Out {
    Prompt(String),
    Cancel,
    Answer(serde_json::Value, String),
}

/// The model's state.
#[derive(Default)]
pub struct Chat {
    pub phase: Tracked<Phase>,
    /// The session's id, once it's open.
    pub session: Tracked<Option<String>>,
    pub conversation: Tracked<Conversation>,
    /// What went wrong last (said on the status line).
    pub problem: Tracked<Option<String>>,
    asked: Option<Begin>,
    out: Vec<Out>,
    starts: u64,
}

/// The agent to start: for which tab, by which provider, waking whom as it speaks.
pub struct Begin {
    pub start: ChatStart,
    /// How agents are started (the module's infrastructure).
    pub starter: Arc<dyn AgentStarter>,
    pub agent: Arc<dyn agents::AgentProvider>,
    pub wake: kernel::Wake,
}

/// What changes it.
pub enum ChatMessage {
    Begin(Begin),
    Started(Started),
    /// What the agent said since, taken in.
    Heard,
    /// What's written, sent (while the session is open and no turn runs).
    Send(String),
    /// The process took it: shown as the user's message.
    Typed(String),
    /// The turn going on, stopped.
    Stop,
    /// The permission asked for, answered with choice `i`.
    Choose(usize),
    /// Taken to a terminal.
    Moved,
    /// Looked for again when shown next (its adapter being installed).
    Again,
    /// A made-up conversation (snapshots).
    #[cfg(feature = "snapshot")]
    Sample(Box<dyn FnOnce(&mut Conversation) + Send>),
    /// The conversation changed as a test says.
    #[cfg(test)]
    Converse(Box<dyn FnOnce(&mut Conversation) + Send>),
}

impl Chat {
    /// The agent's process, while it runs.
    pub fn process(&self) -> Option<&dyn AgentLink> {
        match self.phase.get() {
            Phase::Running(process) => Some(process.as_ref()),
            _ => None,
        }
    }

    /// A message can be sent now.
    pub fn ready(&self) -> bool {
        self.process().is_some() && self.session.get().is_some()
    }

    /// What the agent said since, taken in.
    fn heard(&mut self, write: &mut Write) {
        let Some(process) = self.process() else { return };
        let events = process.events();
        if events.is_empty() {
            return;
        }
        let errors = events.iter().any(|e| matches!(e, Event::Exited)).then(|| process.errors());
        for event in events {
            match event {
                Event::Ready { session } => self.session.set(write, Some(session)),
                Event::Update(update) => self.conversation.update(write, |c| {
                    c.update(&update);
                }),
                Event::Ask { id, params } => {
                    self.conversation.update(write, |c| c.ask(id, &params))
                }
                Event::TurnEnded(_) => self.conversation.update(write, Conversation::ended),
                Event::Failed(why) => self.problem.set(write, Some(why)),
                Event::NotResumed => self.problem.set(write, Some(t("chat.not_resumed"))),
                Event::Exited => {
                    let last = errors.as_ref().and_then(|e| e.last().cloned());
                    self.phase.set(write, Phase::Failed(last.unwrap_or_else(|| t("chat.ended"))));
                    self.conversation.update(write, Conversation::ended);
                    break;
                }
            }
        }
    }
}

impl Model for Chat {
    type Message = ChatMessage;
    const NAME: &'static str = "agent-chat";

    fn apply(&mut self, message: ChatMessage, write: &mut Write) {
        match message {
            ChatMessage::Begin(begin) => {
                self.asked = Some(begin);
                self.phase.set(write, Phase::Starting);
            }
            ChatMessage::Started(started) => self.phase.set(
                write,
                match started {
                    Started::Agent(process) => Phase::Running(process),
                    Started::Missing(install) => Phase::Missing(install),
                    Started::Failed(why) => Phase::Failed(why),
                },
            ),
            ChatMessage::Heard => self.heard(write),
            ChatMessage::Send(text) => {
                if self.process().is_some() && !text.is_empty() && !self.conversation.get().running
                {
                    self.out.push(Out::Prompt(text));
                }
            }
            ChatMessage::Typed(text) => self.conversation.update(write, |c| c.typed(&text)),
            ChatMessage::Stop => {
                if self.process().is_some() && self.conversation.get().running {
                    self.out.push(Out::Cancel);
                }
            }
            ChatMessage::Choose(i) => {
                let Some(permission) = &self.conversation.get().permission else { return };
                let Some(choice) = permission.choices.get(i).map(|c| c.id.clone()) else { return };
                let mut answered = None;
                self.conversation.update(write, |c| answered = c.answered());
                if let Some(id) = answered {
                    self.out.push(Out::Answer(id, choice));
                }
            }
            ChatMessage::Moved => self.phase.set(write, Phase::Moved),
            ChatMessage::Again => self.phase.set(write, Phase::Idle),
            #[cfg(test)]
            ChatMessage::Converse(change) => self.conversation.update(write, |c| change(c)),
            #[cfg(feature = "snapshot")]
            ChatMessage::Sample(make) => {
                self.session.set(write, Some("sample".into()));
                self.conversation.update(write, |c| make(c));
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ChatMessage>) {
        let out = std::mem::take(&mut self.out);
        if let Some(process) = self.process() {
            for out in out {
                match out {
                    // Shown only once the process took it.
                    Out::Prompt(text) => {
                        if process.prompt(&text) {
                            run.send(ChatMessage::Typed(text));
                        }
                    }
                    Out::Cancel => process.cancel(),
                    Out::Answer(id, choice) => process.answer(&id, Some(&choice)),
                }
            }
        }
        let Some(Begin { start, starter, agent, wake }) = self.asked.take() else { return };
        self.starts += 1;
        let job = move || {
            ChatMessage::Started(match agent.acp(&start.folder) {
                None => Started::Missing(agent.acp_install()),
                Some(launch) => {
                    let cwd = start.folder.to_string_lossy();
                    let resume = start.session.as_deref();
                    match starter.start(Start { launch: &launch, cwd: &cwd, resume, wake }) {
                        Ok(process) => Started::Agent(process),
                        Err(why) => Started::Failed(why.to_string()),
                    }
                }
            })
        };
        let gave = ChatMessage::Started(Started::Failed(t("chat.ended")));
        run.start_or(Work::on(POOL), ("start", self.starts), (job, gave));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/chat.rs"]
mod tests;
