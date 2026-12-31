//! Making a crew pane, and the small questions asked of one: whether it is
//! busy, what it draws, which messages are in view.
//!
//! Split from [`crate::chat`] for the line cap, which the struct's own field
//! documentation had already nearly filled on its own.
use crew_plugin::Plugin;
use crew_render::CellView;

use crate::chat::ChatPane;
use crate::chatlayout::Message;

impl ChatPane {
    pub fn new(plugin: Plugin, channel: String) -> Self {
        ChatPane {
            readouts: crate::readout::Readouts::default(),
            plugin,
            channel,
            messages: Vec::new(),
            input: String::new(),
            connected: false,
            agents: Vec::new(),
            scroll: 0,
            hold: None,
            sel: None,
            awaiting: false,
            active: Vec::new(),
            tokens: 0,
            tok_in: 0,
            tok_out: 0,
            cost_microusd: 0,
            turns: 0,
            token_pulse: std::collections::HashMap::new(),
            agent_stats: std::collections::HashMap::new(),
            ctx: std::collections::HashMap::new(),
            ctx_window: std::collections::HashMap::new(),
            unread: 0,
            pill_pop: crate::chatpop::Pop::default(),
            pulse: crate::chatpulse::Pulse::new(),
            mention: None,
            palette: None,
            histsearch: None,
            find: None,
            keyentry: None,
            oauth: None,
            show_source: false,
            compact_view: false,
            swarm: None,
            checklist: Vec::new(),
            queued: std::collections::VecDeque::new(),
            folded: 0,
            plan_pending: false,
            approval_mode: Default::default(),
            asking: Default::default(),
            restarts: Vec::new(),
            caret_back: 0,
            watch: Default::default(),
            hover_btn: None,
            press_btn: None,
            popup_rise: Default::default(),
            git_branch: None,
            cwd: None,
            pending_recent: None,
            running_tasks: Vec::new(),
            streaming: Vec::new(),
            reveals: Vec::new(),
            tools: crate::chattool::ToolLines::default(),
            thoughts: crate::chatthought::Thoughts::default(),
            pending_reply_usage: None,
            rewind: Default::default(),
            history: crate::chathistory::History::default(),
            warm: crate::chatwarm::WarmLatch::default(),
        }
    }

    /// The one render `View` every transcript path draws with — scroll math,
    /// scrollbar, link hit-tests, the unread pill and the typewriter all read
    /// the same flags, so no two of them can disagree about what is drawn.
    pub(crate) fn view(&self) -> crate::chatmsgs::View<'_> {
        crate::chatmsgs::View {
            source: self.show_source,
            compact: self.compact_view,
            gap_rows: crate::density::level().card_gap_rows(),
            // `visible_messages` chains settled then streaming, so everything
            // from that boundary on is still arriving.
            streaming_from: self.messages.len(),
            reveals: &self.reveals,
            tools: &self.tools.blocks,
            thoughts: &self.thoughts,
            hold: self.hold.as_ref(),
            sel: self.sel.as_ref(),
            cwd: self.cwd.as_deref().map(std::path::Path::new),
        }
    }

    /// Whether the pane is awaiting a reply (busy), for the progress sweep —
    /// either our own send is unanswered, agents are mid-turn, or the broker
    /// still has a task running. That last one is the broker's own word and
    /// the only one that spans a whole turn: smith's routing line cleared
    /// `awaiting` and its idle emptied `active`, so the pane read idle — no
    /// sweep, a follow-up sent in parallel instead of queued — for the seconds
    /// between the routing line and the first token.
    pub fn is_busy(&self) -> bool {
        self.awaiting
            || !self.active.is_empty()
            || self.swarm.is_some()
            || !self.running_tasks.is_empty()
    }

    /// Render the channel as CellView cells: a status header, the agent roster
    /// (when known), role-styled message cards, and the input composer. Tiny
    /// panes (no room for a header) fall back to the plain body.
    pub fn cells(&self, cols: u16, rows: u16) -> Vec<CellView> {
        crate::chatview::cells(self, cols, rows)
    }

    /// Every card the transcript should draw this frame. ONE source, so the
    /// scroll clamp, the scrollbar, the link hit-test and the unread pill can
    /// never disagree about what is on screen — the same reason `View` is
    /// threaded through all four render entry points.
    pub(crate) fn visible_messages(&self) -> Vec<&Message> {
        self.messages.iter().chain(self.streaming.iter()).collect()
    }
}
