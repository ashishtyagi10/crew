//! The form's focusable elements and their Tab order. Split from `mod.rs`
//! for the 200-line cap when `auto`'s pairing pickers joined the Appearance
//! card.
//!
//! `FIELDS` is the SET of focusable fields; the Tab ORDER is no longer here.
//! It was a second list beside this one, whose own comment said it "follows
//! the eye down the cards" — and it had stopped: `Paper grain` is drawn third,
//! beside `Font size`, and was tabbed seventeenth. `form::tab_order` reads the
//! sequence off the layout now, so the two cannot drift again, and so it can
//! be right at a width where `pair` stacks and a width where it does not. `every_config_key_is_editable_or_listed_as_absent`
//! holds this list against `CrewConfig` — a config key must be editable here
//! or listed as deliberately absent, which is how the `auto` settings came to
//! be here at all.

/// Focusable elements of the form. The ORDER they are reached in comes from
/// the layout (`form::tab_order`), not from this list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Field {
    FontFamily,
    FontSize,
    Smooth,
    /// How much of the encoded blend's gamma error the coverage curve takes
    /// back (see `gammalvl`). Beside Smoothing because they are the two
    /// halves of one thing: smoothing says how wide a stroke is drawn, this
    /// says how much light its antialiased rim is allowed to emit.
    FontGamma,
    /// Programmer ligatures (`=>`, `!=`) drawn joined, in a face that has them.
    Ligatures,
    NavWidth,
    ShowNav,
    /// Ask twice before closing a pane that is running something.
    ConfirmClose,
    Theme,
    Accent,
    /// Whether pane cards mark what they know on their borders — the ticks
    /// where a command began and the bars beside error lines.
    BorderMarks,
    Glass,
    Motion,
    /// How tightly the canvas packs — the pane gutter and the rows between
    /// chat cards (see `density`). Sits under Glass/Motion: those say how much
    /// the canvas *does*, this says how much room it takes.
    Density,
    /// How much air sits between rows of text — the cell height as a
    /// fraction of the font size (see `leading`). Beside Density because the
    /// two are the pair people confuse: density is how much crew fits on the
    /// canvas, leading is how the text reads.
    Leading,
    /// Whether the file viewer reveals tabs, trailing spaces and carriage
    /// returns (see `invisibles`). Beside the border marks: both are crew
    /// drawing something about content rather than the content itself.
    Invisibles,
    /// Bold text in colours 0–7 drawn bright (`crew_term::boldbright`).
    BoldBright,
    /// Whether the viewer asks a language server about code it opens (see
    /// `lspon`). Beside Invisibles: both are the viewer showing more than
    /// the bytes.
    Lsp,
    /// WCAG floor every derived colour is measured against: `auto` follows
    /// the OS accessibility switch (see `crew_theme::contrast`).
    Contrast,
    /// Whether meaning is said with a shape as well as a colour (WCAG 1.4.1);
    /// `auto` follows the OS switch. See `shapecues`.
    ShapeCues,
    /// How far the gradient's colour leans from the theme's own over time
    /// (see `gradientlvl`). Sits with Glass and Motion: all three say how
    /// much the canvas is allowed to do on its own.
    Gradient,
    /// The 3D scene behind the panes (`look3d`): the theme's own, off, or a
    /// named one. Beside Gradient: both are the canvas moving on its own.
    Backdrop3d,
    Maximized,
    /// Inject OSC 133 marks into zsh panes (see `crew_term::shellint`). In
    /// the Window card: how crew sits with the user's shell, not a look.
    ShellIntegration,
    /// macOS: Option+<key> sends ESC+<key> to a terminal (see `altmeta`).
    /// In the Window card beside Launch maximized: both are how crew sits
    /// on this machine rather than how it looks.
    OptionMeta,
    /// Lines a terminal keeps above its screen (see `scrollback`). Beside
    /// Nav width: both are a size in the window rather than a look.
    Scrollback,
    /// Whether a terminal program may read the clipboard (OSC 52): `deny`
    /// or `allow` (see `clipread`). In the Window card: it is how crew sits
    /// on this machine, a permission rather than a look.
    ClipboardRead,
    /// Whether `/restore` re-runs the programs panes were running
    /// (`resume.enabled`). In the Window card beside Clipboard read: both
    /// are what crew lets programs do on this machine.
    Resume,
    /// What a resumed Claude Code does with `--dangerously-skip-permissions`:
    /// keep, drop or refuse (`ResumeConfig::skip_permissions`).
    ResumeSkipPerms,
    Notify,
    NotifyAgentDone,
    NotifyBell,
    NotifyOs,
    NotifyExit,
    NotifyMinSecs,
    NotifyPatterns,
    /// Token budgets the footer's 5h / 7d bars are drawn against. Typed in
    /// millions — see `tokens`.
    Budget5h,
    Budget7d,
    /// Dollars one task may spend before it asks to go on (`task_budget_usd`),
    /// beside the token budgets: both are how much crew may use.
    TaskBudget,
    Save,
    Cancel,
}

/// Every focusable field, for the coverage guards and as `tab_order`'s
/// backstop — a field the layout does not place still has to be reachable.
pub(crate) const FIELDS: [Field; 41] = [
    Field::FontFamily,
    Field::FontSize,
    Field::Smooth,
    Field::FontGamma,
    Field::Ligatures,
    Field::NavWidth,
    Field::ShowNav,
    Field::ConfirmClose,
    Field::Theme,
    Field::Accent,
    Field::BorderMarks,
    Field::Glass,
    Field::Motion,
    Field::Density,
    Field::Leading,
    Field::Invisibles,
    Field::BoldBright,
    Field::Lsp,
    Field::Contrast,
    Field::ShapeCues,
    Field::Gradient,
    Field::Backdrop3d,
    Field::Maximized,
    Field::ShellIntegration,
    Field::OptionMeta,
    Field::Scrollback,
    Field::ClipboardRead,
    Field::Resume,
    Field::ResumeSkipPerms,
    Field::Notify,
    Field::NotifyAgentDone,
    Field::NotifyBell,
    Field::NotifyOs,
    Field::NotifyExit,
    Field::NotifyMinSecs,
    Field::NotifyPatterns,
    Field::Budget5h,
    Field::Budget7d,
    Field::TaskBudget,
    Field::Save,
    Field::Cancel,
];
