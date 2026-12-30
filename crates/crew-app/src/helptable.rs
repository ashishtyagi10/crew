//! The binding tables the `/keys` overlay lists: the app-wide ones, then one
//! per pane kind that answers to keys of its own. Data only: the rendering,
//! the scrolling and the docs-parity contract live in [`crate::help`].
//!
//! They stopped having a height budget when the overlay learned to scroll, so
//! a new binding is a new row here and nothing else has to give way for it.

/// `(keys, description)` rows shown in the overlay.
pub(crate) const BINDINGS: &[(&str, &str)] = &[
    ("Ctrl+Tab / Ctrl+Shift+Tab", "Next / previous pane in this tab"),
    ("Cmd+] / Cmd+[", "Next / previous pane, skipping minimized ones"),
    ("Cmd+1 … 9", "Jump to pane N"),
    ("Cmd+A / Cmd+.", "Jump to next active / waiting pane"),
    ("Cmd+{ / Cmd+}", "Previous / next tab"),
    ("Cmd+Opt+1 \u{2026} 9", "Jump to tab N"),
    ("Cmd+Shift+M", "Send the focused pane to another tab (/tab move <n>)"),
    (
        "Cmd+\u{2190}\u{2191}\u{2192}\u{2193}",
        "Focus the pane that way on the grid",
    ),
    (
        "Cmd+Shift+\u{2190}\u{2191}\u{2192}\u{2193}",
        "Swap the focused pane with that neighbour",
    ),
    (
        "Cmd+Opt+\u{2190}\u{2192}",
        "Next / previous screen: the grid, then each zoomed pane (inbox, far, \u{2026})",
    ),
    (
        "Cmd+Opt+\u{2191}\u{2193}",
        "Scroll a terminal to the previous / next command you ran in it",
    ),
    ("Cmd+I / Cmd+T", "Focus the input bar / new tab with a shell"),
    ("Cmd+D", "New shell pane in this tab"),
    ("Cmd+F", "Find: in a chat transcript or a terminal's scrollback, or /find in the bar"),
    ("Cmd+P", "Go to file: /view, matching any file under the folder"),
    (
        "Cmd+Shift+E",
        "The Explorer takes the keys: \u{2191}\u{2193} move, \u{2192}/Enter open, \u{2190} up, Esc back",
    ),
    ("Cmd+,", "Settings"),
    ("Cmd+O", "Open agent smith (same as /smith)"),
    (
        "Cmd+;",
        "A command failed: open agent smith with it typed in (not sent) \u{2014} or click its red mark",
    ),
    (
        "Cmd+Shift+C",
        "Copy a command's output: the last, or the one you jumped to (needs OSC 133)",
    ),
    (
        "Cmd+Shift+X",
        "Copy mode on a terminal: hjkl w b e 0 ^ $ g G move, v V Ctrl+v select, y copies, Esc leaves",
    ),
    ("Cmd+G / Cmd+Z", "Toggle the nav / zoom the focused pane, or put it on the grid"),
    ("Cmd+S", "Save the settings form (to type into every terminal, use /broadcast)"),
    (
        "Cmd+= / Cmd+- / Cmd+0 / Cmd+wheel",
        "Font size + / - / reset",
    ),
    ("Cmd+C / Cmd+V", "Copy the selection (or the screen) / paste"),
    (
        "Cmd+E",
        "Label every URL, file and hash on the pane \u{00b7} a letter copies it, its capital opens it",
    ),
    (
        "Cmd+Click",
        "Open URL/file/dir · copy a code block in an agent pane",
    ),
    ("Cmd+N", "Open another crew window \u{2014} a whole second canvas"),
    ("Cmd+W / Cmd+M", "Close pane / maximize the window"),
    ("Cmd+Shift+T", "Reopen the pane you just closed"),
    ("Cmd+K", "Clear focused pane scrollback"),
    (
        "Ctrl+Shift+L",
        "Cycle themes (auto \u{2192} dark \u{2192} light \u{2192} crt \u{2192} glass \u{2192} neon \u{2192} classic \u{2192} purple \u{2192} prism \u{2192} soft)",
    ),
    (
        "Ctrl+Shift+G",
        "Step the canvas gradient (aurora \u{2192} tide \u{2192} \u{2026} \u{2192} the theme's own)",
    ),
    (
        "Ctrl+Shift+F",
        "Focus mode \u{2014} hold notifications, never steal focus (/focus)",
    ),
    ("Shift+PageUp / Shift+PageDown", "Scroll the focused pane"),
    ("Shift+Home / Shift+End", "Scroll to top / bottom"),
    (
        "Alt+key",
        "Meta in a terminal: ESC+key (Mac: Settings \u{2192} Option key is Meta)",
    ),
    (
        "Drag a card's right edge",
        "Scroll it \u{b7} the nav's LOG scrolls with the wheel",
    ),
    (
        "Double / triple / Shift+click",
        "Select the word / the line / up to the click",
    ),
    (
        "On a card's top border",
        "Double-click zooms \u{b7} drag it onto another card to swap them",
    ),
    ("Cmd+/", "These keys"),
    ("/ (in input)", "Command palette"),
    (
        "Tab / \u{2192} (in input)",
        "Accept the ghost text \u{b7} fill the highlighted palette row",
    ),
    (
        "\u{2191} / \u{2193} (in input)",
        "Recall a line you typed before, filtered by what is in the bar",
    ),
    (
        "! * ? ?? (in input)",
        "New pane / broadcast / ask the AI for a command / explain this pane",
    ),
    ("Cmd+Q", "Quit"),
];

/// Keys that mean something specific inside an agent pane. The overlay
/// claimed to list "the bindings" and had none of these — including the two
/// that answer a drafted plan, added in v0.6.46.
pub(crate) const CHAT_BINDINGS: &[(&str, &str)] = &[
    (
        "Enter",
        "Send · answers a pending plan or allows a tool call when the composer is empty",
    ),
    (
        "Esc",
        "Refuse a tool call · discard a pending plan · interrupt a running turn · close",
    ),
    (
        "Shift+Enter / Ctrl+J",
        "Newline instead of sending (so does a \\ just before Enter)",
    ),
    (
        "Ctrl+C",
        "Clear the composer · on an empty one, interrupt the running turn",
    ),
    ("Ctrl+D", "Close the pane (empty composer, nothing running)"),
    (
        "Left / Right / Alt+Left / Alt+Right",
        "Move the caret, a word at a time with Alt (Right at the end takes a suggestion)",
    ),
    ("Home / End / Ctrl+A / Ctrl+E", "The start / end of the line"),
    (
        "Delete / Ctrl+K / Ctrl+U",
        "Delete after the caret · to the line's end · to its start",
    ),
    ("Ctrl+W / Alt+Backspace", "Delete the word before the caret"),
    ("?", "This key reference (on an empty composer)"),
    ("Tab", "Complete the leading @agent or /construct"),
    (
        "Shift+Tab",
        "Approval mode: auto-approve \u{2192} accept edits \u{2192} ask first \u{2192} plan only \u{2192} yolo",
    ),
    ("Ctrl+R", "Reverse-search prompts you've sent"),
    (
        "Ctrl+B",
        "Rewind files and conversation to just before a message you sent (f: fork a new pane there)",
    ),
    ("Cmd+F / Ctrl+F", "Find in the transcript, jump per match"),
    ("Ctrl+Shift+M", "Markdown preview \u{2194} raw source"),
    ("Ctrl+O", "Compact transcript \u{2014} one line per message"),
    (
        "Up / Down",
        "Recall a prompt you already sent · navigate an open popup",
    ),
    (
        "Tab / Right",
        "Take the suggested rest of a prompt you sent before",
    ),
    (
        "@ · # · ! (in composer)",
        "Attach an agent, skill or file · remember a note · run a shell command yourself",
    ),
    (
        "@file:120-180 (in composer)",
        "Attach just those lines, instead of the whole file",
    ),
    (
        "@a+b (in composer)",
        "Fan one task out to both agents, in parallel",
    ),
];
