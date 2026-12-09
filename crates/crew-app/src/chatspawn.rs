//! Spawning chat/agent panes and resolving the bundled plugin command paths.
use crate::app::{CrewApp, FALLBACK_SIZE};
use crate::chat::ChatPane;
use crate::pane::{Pane, PaneContent};
use crate::spawn::PLACEHOLDER_RECT;
use crew_plugin::{Plugin, PluginCommand};

impl CrewApp {
    /// Spawn a new chat pane backed by the plugin at `cmd`.
    pub fn spawn_chat_pane(&mut self, cmd: &str) {
        self.spawn_plugin_pane(cmd, &[], (None, None), &[]);
    }

    /// Spawn the `/smith` (alias `/crew`) pane: a chat pane backed by the
    /// multi-agent broker. The broker is `crew` itself re-exec'd with
    /// `--broker-plugin`, so it works wherever Crew is installed without a
    /// separate plugin binary. Shown as "agent smith" so its legend
    /// distinguishes it from chat panes.
    ///
    /// **Guardrail:** `/smith` drives a heavyweight multi-agent broker
    /// subprocess (LLM agents, real spend), and the pane's `"crew"` label is its
    /// routing identity — session restore snapshots it by that name and host
    /// actions address it by it. A second broker would double the running cost
    /// and make label routing ambiguous, so if a crew pane is already open we
    /// focus it (restoring it if minimized, via `reconcile_grid`) instead of
    /// spawning a duplicate.
    pub(crate) fn spawn_crew_pane(&mut self) {
        if let Some(idx) = self
            .panes
            .iter()
            .position(|p| p.label.as_deref() == Some("crew"))
        {
            self.focused = idx;
            self.input.focused = false;
            self.set_status("agent smith pane already open — focusing it");
            return;
        }
        let cmd = Self::crew_broker_cmd();
        // Visible name is "agent smith" (the /smith pane's brand); the routing
        // label stays "crew" — session restore snapshots it by that, and host
        // actions could address it.
        self.spawn_plugin_pane(
            &cmd,
            &["--broker-plugin".to_string()],
            (Some("agent smith".to_string()), Some("crew".to_string())),
            &[],
        );
    }

    /// `/model <slug>` — forward a model change to the open agent smith pane so
    /// every agent switches to `slug` (`default` restores the provider default).
    /// The palette picker (`suggestvalues::options_for`) feeds this, and any freeform
    /// slug works too. With no open pane there's nothing to configure, so it
    /// flashes a hint instead. Forwarded as `/model all <slug>`, which the
    /// broker applies across the whole roster.
    pub(crate) fn set_model_cmd(&mut self, model: &str) {
        let model = model.trim();
        if model.is_empty() {
            self.set_status("usage: /model <slug> — e.g. /model qwen-max (open /smith first)");
            return;
        }
        let Some(idx) = self
            .panes
            .iter()
            .position(|p| p.label.as_deref() == Some("crew"))
        else {
            self.set_status("open /smith first, then pick a model");
            return;
        };
        if let PaneContent::Chat(chat) = &mut self.panes[idx].content {
            // Same app-side bookkeeping as the composer popup's pick
            // (`ChatPane::on_input`) — this is the OTHER surface `modelpick`
            // serves (the input bar's own value picker, `suggestvalues::options_for`),
            // and it bypasses `on_input` entirely by calling `submit_command`
            // directly, so it needs its own note here.
            if model != "default" {
                chat.pending_recent = Some(model.to_string());
            }
            chat.submit_command(format!("/model all {model}"));
            self.focused = idx;
            self.input.focused = false;
            self.set_status(format!("agent smith \u{2192} {model}"));
        }
    }

    /// Shared spawn path for plugin-backed panes (chat and crew). `name` sets
    /// the pane's title-bar label when present; `label` is the routing
    /// identity (host actions, session restore). On failure a status flash
    /// tells the user, rather than silently opening nothing.
    pub(crate) fn spawn_plugin_pane(
        &mut self,
        cmd: &str,
        args: &[String],
        (name, label): (Option<String>, Option<String>),
        extra_env: &[(String, String)],
    ) {
        let grid = self
            .renderer
            .as_ref()
            .map(Self::current_grid)
            .unwrap_or(FALLBACK_SIZE);
        // The spawn → handshake stretch used to be silent; with an LLM broker
        // behind it that reads as a hang. The pane's `Ready` closes the loop
        // with a "connected" line (see `ChatPane::poll`).
        let display = name.as_deref().unwrap_or("chat pane").to_string();
        self.set_status(format!("starting {display}\u{2026}"));
        // The tracked cwd, not the process's: a Dock-launched app runs at `/`,
        // and a broker there can neither find `.crew/specialists.json` (the
        // roster the footer's model segment reads) nor write a session log.
        // Session restore steers `self.cwd` to the saved project before
        // spawning, so a restored /smith pane gets its project back too.
        // The login-shell PATH goes with it (`hydrated_env`, the same hand-
        // down the run panes get): a broker on launchd's PATH cannot find
        // `ant`/`claude`/`codex` and calls a signed-in CLI "not installed".
        // The per-task spend cap rides in as the broker's env, read once here:
        // a settings change applies to panes opened after it.
        let mut env = crate::spawn::hydrated_env();
        env.extend(self.config.broker_env());
        env.extend(extra_env.iter().cloned());
        match Plugin::spawn_with(cmd, args, Some(&self.cwd), &env) {
            Ok(mut plugin) => {
                if let Err(e) = plugin.send(&PluginCommand::Hello { v: 1 }) {
                    eprintln!("spawn_plugin_pane: plugin hello error: {e}");
                    self.set_status_err(format!("{display} handshake failed: {e}"));
                }
                let mut chat = ChatPane::new(plugin, String::new());
                // The approval mode `/approvals default` saved, if one was.
                if let Some(mode) = self
                    .config
                    .approval_default
                    .as_deref()
                    .and_then(crate::chatapprove::parse)
                {
                    chat.start_in(mode);
                }
                self.panes.push(Pane {
                    glide: crate::glide::Glide::default(),
                    content: PaneContent::Chat(chat),
                    grid,
                    rect: PLACEHOLDER_RECT,
                    label,
                    name,
                    dir: None,
                    activity: false,
                    bell: false,
                    hidden: false,
                    attention: None,
                    born_ms: crate::anim::now_ms(),
                    uid: crate::paneaddr::next_uid(),
                    zoom: None,
                    tab: 0,
                });
                self.focus_new_pane();
            }
            Err(e) => {
                eprintln!("spawn_plugin_pane failed: {e:#}");
                self.set_status_err(format!("could not start {display}: {e}"));
            }
        }
    }

    /// Resolve the echo plugin command path.
    pub(crate) fn echo_plugin_cmd() -> String {
        std::env::var("CREW_CHAT_PLUGIN").unwrap_or_else(|_| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("crew-echo-plugin")))
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "crew-echo-plugin".to_string())
        })
    }

    /// Resolve the `/crew` multi-agent broker command. Defaults to **this**
    /// binary (`crew`), which the pane runs with `--broker-plugin` — so `/crew`
    /// works wherever Crew is installed, with no separate binary to ship. Set
    /// `CREW_BROKER_PLUGIN` to use a standalone `crew-broker-plugin` instead.
    pub(crate) fn crew_broker_cmd() -> String {
        std::env::var("CREW_BROKER_PLUGIN").unwrap_or_else(|_| {
            std::env::current_exe()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|_| "crew".to_string())
        })
    }
}

#[cfg(test)]
#[path = "chatspawn_tests.rs"]
mod tests;
