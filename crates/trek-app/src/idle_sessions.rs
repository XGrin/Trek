//! Idle threads give their agent's memory back. A vendor CLI (Claude Code, Codex, an ACP agent)
//! is a process of 120 to 250 MB with its MCP servers; ten threads kept ten of them alive long
//! after their turns ended. Once a thread's session has been quiet for `IDLE_SESSION`, and
//! nothing in it waits on that process, Trek ends it (`Workspace::reap_idle_sessions`); the next
//! message, or the user starting to type one, starts it again on the same agent session
//! (`--resume`, `thread/resume`, `session/load`), so the conversation carries on as if it had
//! never gone. Nothing on screen changes: the transcript, the model, effort and access, and the
//! slash commands all stay, and the notes a session says as it starts aren't said twice.
//!
//! What keeps a session (`keep`): a turn running, anything the agent left running in the
//! background (a shell, a monitor, one of its own sub-agents), a question or approval waiting on
//! the user, Trek's own sub-agents working for it (their reports wake it), messages held for it,
//! and an agent that couldn't open its conversation again (`trek_agents::Reopens`). An MCP call
//! is always made inside a turn, or by background work: either keeps it too.

use std::time::{Duration, Instant};

/// How long a thread's session may be quiet before its agent process is ended: the one knob.
pub const IDLE_SESSION: Duration = Duration::from_secs(90);

/// How often Trek looks for sessions that have been quiet `IDLE_SESSION`: one goes at most this
/// much later.
pub const REAP_EVERY: Duration = Duration::from_secs(10);

/// What a thread's session is doing, as far as ending it goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Quiet {
    /// It has a session at all.
    pub session: bool,
    /// A turn is running.
    pub turn: bool,
    /// The agent has work running in the background (`AgentEvent::Background`).
    pub background: bool,
    /// One of the agent's own sub-agents is still at work (`AgentEvent::Task`, not done).
    pub sub_agents: bool,
    /// A question, plan or approval waits on the user.
    pub asking: bool,
    /// Trek's own sub-agents or threads work for it, or their reports are on their way.
    pub delegated: bool,
    /// Messages wait to go to it (behind git work, or a checkpoint).
    pub held: bool,
    /// Its agent can open the conversation again (`trek_agents::Reopens`).
    pub reopens: bool,
    /// When it last sent or was sent anything.
    pub last_active: Option<Instant>,
}

/// Why a session is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    NoSession,
    Turn,
    Background,
    SubAgents,
    Asking,
    Delegated,
    Held,
    /// The agent couldn't open the conversation again (`trek_agents::Reopens`).
    CantReopen,
    /// Not quiet for `IDLE_SESSION` yet.
    Recent,
}

/// Why the session `q` describes stays, at `now`; `None`: it can go.
pub fn keep(q: &Quiet, now: Instant) -> Option<Keep> {
    let why = if !q.session {
        Keep::NoSession
    } else if q.turn {
        Keep::Turn
    } else if q.background {
        Keep::Background
    } else if q.sub_agents {
        Keep::SubAgents
    } else if q.asking {
        Keep::Asking
    } else if q.delegated {
        Keep::Delegated
    } else if q.held {
        Keep::Held
    } else if !q.reopens {
        Keep::CantReopen
    } else if q
        .last_active
        .is_some_and(|at| now.saturating_duration_since(at) < IDLE_SESSION)
    {
        Keep::Recent
    } else {
        return None;
    };
    Some(why)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle(now: Instant) -> Quiet {
        Quiet {
            session: true,
            reopens: true,
            last_active: Some(now - IDLE_SESSION),
            ..Quiet::default()
        }
    }

    #[test]
    fn a_quiet_session_goes_once_idle_long_enough() {
        let now = Instant::now() + Duration::from_secs(3600);
        assert_eq!(keep(&idle(now), now), None);
        let recent = Quiet {
            last_active: Some(now - IDLE_SESSION + Duration::from_secs(1)),
            ..idle(now)
        };
        assert_eq!(keep(&recent, now), Some(Keep::Recent));
        // Never used since it started counts as quiet from the start.
        let never = Quiet {
            last_active: None,
            ..idle(now)
        };
        assert_eq!(keep(&never, now), None);
    }

    #[test]
    fn whatever_waits_on_the_process_keeps_it() {
        let now = Instant::now() + Duration::from_secs(3600);
        let cases: [(fn(&mut Quiet), Keep); 8] = [
            (|q| q.session = false, Keep::NoSession),
            (|q| q.turn = true, Keep::Turn),
            (|q| q.background = true, Keep::Background),
            (|q| q.sub_agents = true, Keep::SubAgents),
            (|q| q.asking = true, Keep::Asking),
            (|q| q.delegated = true, Keep::Delegated),
            (|q| q.held = true, Keep::Held),
            (|q| q.reopens = false, Keep::CantReopen),
        ];
        for (set, why) in cases {
            let mut q = idle(now);
            set(&mut q);
            // However long it has been quiet.
            q.last_active = Some(now - Duration::from_secs(3000));
            assert_eq!(keep(&q, now), Some(why), "{q:?}");
        }
    }

    #[test]
    fn one_knob() {
        assert_eq!(IDLE_SESSION, Duration::from_secs(90));
        assert!(REAP_EVERY < IDLE_SESSION / 4);
    }
}
