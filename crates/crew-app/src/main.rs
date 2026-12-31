//! `crew` — the GUI, and every console mode that must answer before it.
//!
//! **GUI subsystem** (Windows): a console-subsystem binary is handed a console
//! window by the OS before `main` runs, so every Start-menu launch flashed a
//! black window. Declaring the GUI subsystem means one is never created. The
//! console modes below get their stdio back through [`wincon::attach_to_parent`]
//! — see that module for what the choice costs.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod a11y;
mod a11ytree;
mod accentink;
mod activitylog;
#[cfg(test)]
#[path = "aicaps_tests.rs"]
mod aicaps_tests;
mod altmeta;
mod altscroll;
mod anim;
mod app;
mod appearanceguard;
mod applog;
mod applyconfig;
mod apppane;
mod appregister;
mod appsubmit;
mod askaddr;
mod askbar;
mod askcast;
mod askclient;
mod askpump;
mod askrender;
mod askroute;
mod askwait;
mod attention;
mod autopilot;
mod autopilotact;
mod autopilotallow;
mod autopilotask;
mod autopilotawake;
mod autopilotback;
mod autopilotbadge;
mod autopilotcli;
mod autopilotcmd;
mod autopilotdialog;
mod autopilotgrammar;
mod autopilotlog;
mod autopilotmenu;
mod autopilotpath;
mod autopilotprompt;
mod autopilotrecord;
mod autopilots;
mod autopilotsafe;
#[cfg(test)]
mod autopilottestkit;
mod autopilottick;
mod autopilotturn;
mod autoupdate;
#[cfg(test)]
#[path = "badgeshot_tests.rs"]
mod badgeshot_tests;
mod balancewrap;
#[cfg(test)]
#[path = "bareusage_tests.rs"]
mod bareusage_tests;
mod bellring;
mod blocked;
mod blocks;
mod bordermarks;
mod borderseat;
mod boxdraw;
mod btnpress;
mod channel;
mod charrain;
#[cfg(test)]
#[path = "chartshot_tests.rs"]
mod chartshot_tests;
mod chatlane;
mod chattrunk;
mod chordglyph;
mod codefield;
mod commentread;
mod execcli;
mod execevent;
mod execrun;
mod execwords;
mod hueapart;
mod keyink;

mod chat;
mod chataction;
mod chatapprove;
mod chatbody;
mod chatbutton;
mod chatchecklist;
mod chatchecklistdraw;
mod chatcodeline;
mod chatcodeword;
mod chatcompact;
mod chatcomplete;
mod chatctrl;
mod chatcursor;
mod chatdrain;
mod chatempty;
mod chatevents;
mod chatexport;
mod chatfield;
mod chatfind;
mod chatfinding;
mod chatflash;
mod chatflow;
mod chatfold;
mod chatfont;
mod chatfork;
mod chatforkapp;
mod chatghost;
mod chatglide;
mod chathdr;
mod chathdrsegs;
mod chatheading;
mod chathidden;
mod chathistory;
mod chathistsearch;
mod chathold;
mod chathue;
mod chathunks;
mod chatimage;
mod chatink;
mod chatinput;
mod chatkeys;
mod chatkeystore;
mod chatlaid;
mod chatlay;
mod chatlayout;
mod chatlead;
mod chatliveness;
mod chatmd;
mod chatmdcells;
mod chatmention;
mod chatmotion;
mod chatnofix;
mod chatphase;
mod chatproof;
mod chatproofcmd;
mod chatreceipt;
mod chatreceiptcells;
mod chatreceipthead;
mod chatreceiptparse;
mod chatreceiptreach;
mod chatreceiptstrip;
mod chatrepro;
#[cfg(test)]
#[path = "chatshot_tests.rs"]
mod chatshot_tests;
mod chatslash;
mod chatspan;
mod chatstrip;
mod chatstrong;
#[cfg(test)]
#[path = "chatswarmshot_tests.rs"]
mod chatswarmshot_tests;
#[cfg(test)]
#[path = "chatswarmwhyshot_tests.rs"]
mod chatswarmwhyshot_tests;
#[cfg(test)]
#[path = "chatturnbarshot_tests.rs"]
mod chatturnbarshot_tests;
mod completefuzzy;
mod composeinput;
mod configenv;
#[cfg(test)]
#[path = "errwording_tests.rs"]
mod errwording_tests;
mod fencebadge;
mod gaugebars;
mod helpmark;
#[cfg(test)]
#[path = "helpsection_tests.rs"]
mod helpsection_tests;
mod hintscan;
mod histhits;
mod mentionexpand;
mod oserr;
mod otherkeys;
mod popupband;
#[cfg(test)]
#[path = "quotestyle_tests.rs"]
mod quotestyle_tests;
mod resumecompile;
mod resumeconf;
mod resumeflags;
mod resumeoverlay;
mod resumepath;
mod resumerule;
mod resumeshipped;
mod resumetrust;
mod resumewords;
mod scrollback;
mod segment;
mod shellback;
mod shellmarks;
mod signoutpick;
mod spendask;

mod canvas;
mod cardcomet;
mod cardmarks;
mod cardpaint;
#[cfg(test)]
#[path = "cardshot_tests.rs"]
mod cardshot_tests;
#[cfg(test)]
#[path = "chatbusy_tests.rs"]
mod chatbusy_tests;
mod chatcard;
mod chatmsgs;
mod chatpalette;
mod chatpicpaint;
mod chatplace;
mod chatplanbtn;
mod chatplanclick;
mod chatpop;
mod chatpopup;
mod chatprobe;
mod chatprog;
mod chatprogspring;
mod chatpulse;
mod chatqueue;
mod chatqueuedraw;
#[cfg(test)]
#[path = "chatreplayshot_tests.rs"]
mod chatreplayshot_tests;
mod chatreveal;
mod chatrevealpane;
mod chatrevive;
mod chatrewind;
mod chatrewindcard;
mod chatrewindhear;
mod chatrewindmarks;
mod chatroster;
mod chatscroll;
mod chatsel;
mod chatselend;
mod chatselpane;
mod chatsend;
mod chatsettle;
mod chatspawn;
mod chatstate;
mod chatsteer;
mod chatsub;
#[cfg(test)]
#[path = "chatsubshot_tests.rs"]
mod chatsubshot_tests;
mod chatsummary;
mod chatswarm;
mod chatswarmcell;
mod chatswarmcost;
mod chatswarmfit;
mod chatswarmgeom;
mod chatswarmlog;
mod chatswarmplan;
mod chatswarmrec;
mod chatswarmrows;
mod chatswarmspan;
mod chatswarmview;
mod chatswarmwhy;
mod chattail;
mod chattheme;
mod chatthought;
mod chatthoughtfold;
mod chatthoughtseat;
mod chatthoughtview;
mod chattime;
mod chattool;
mod chattoolargs;
mod chattoolblock;
mod chattoolfold;
mod chattoolkind;
mod chattoolline;
mod chattoolstrip;
mod chattoolview;
mod chattoolwindow;
mod chattranscript;
mod chatturnbar;
mod chatturnsteps;
mod chattype;
mod chatusage;
mod chatview;
mod chatvoice;
mod chatwarm;
mod chatwatch;
mod chatwidth;
mod chords;
pub mod chrome;
mod clickopen;
mod clipboard;
mod clipread;
mod clock;
mod cmdcheck;
mod cmddefs;
mod cmdexit;
mod cmdhead;
mod cmdheader;
mod cmdjump;
mod cmdkeys;
mod cmdlabel;
mod cmdmenu;
mod cmdnote;
mod cmdrecents;
mod cmdrow;
mod cmdspan;
#[cfg(test)]
#[path = "composercards_tests.rs"]
mod composercards_tests;
#[cfg(test)]
#[path = "composershot_tests.rs"]
mod composershot_tests;
pub mod config;
mod configdefault;
mod confirm;
mod copyact;
mod copyguard;
mod copymode;
mod copymodedraw;
mod copymodekeys;
mod copymotion;
mod copyout;
mod copytext;
mod copywords;
mod costbars;
mod crashlog;
#[cfg(test)]
#[path = "crispshot_tests.rs"]
mod crispshot_tests;
mod ctrlchord;
mod ctrlpane;
mod ctxlimit;
mod cursorblink;
mod cursortrail;
mod cwd;
mod cwdshow;
mod daemon;
mod dashlayout;
mod dashpane;
mod density;
mod detach;
mod diffjob;
mod diffrefine;
mod diskdraw;
mod diskhint;
mod diskpane;
mod diskscan;
mod disktile;
mod diskwalk;
mod dispatch;
mod dispatchargs;
mod dispatchlook;
mod dispatchnav;
mod dispatchspace;
mod dispatchtodo;
mod dispatchtype;
mod dockicon;
#[cfg(test)]
#[path = "docrevealshot_tests.rs"]
mod docrevealshot_tests;
#[cfg(test)]
#[path = "docshot_tests.rs"]
mod docshot_tests;
#[cfg(test)]
#[path = "docthemeshot_tests.rs"]
mod docthemeshot_tests;
mod docwin;
mod dragscroll;
mod dump;
mod ease;
#[cfg(test)]
#[path = "edgeshot_tests.rs"]
mod edgeshot_tests;
mod editpane;
mod envexpand;
mod envlock;
mod errscan;
mod events;
mod exereplace;
mod failctx;
mod failhint;
mod failmark;
mod failredact;
mod faraction;
mod farpane;
#[cfg(test)]
#[path = "farshot_tests.rs"]
mod farshot_tests;
mod filedrop;
mod fileindex;
mod findback;
mod findhl;
mod findsnip;
mod fixwithsmith;
mod focusmode;
mod foldrows;
mod fontcmd;
mod fontfamily;
#[cfg(test)]
#[path = "fontpool_tests.rs"]
mod fontpool_tests;
mod fontrotate;
mod fonttick;
#[cfg(test)]
#[path = "formshot_tests.rs"]
mod formshot_tests;
mod framegeo;
mod gammalvl;
mod gauges;
mod ghissues;
mod ghost;
mod git;
mod gitbadge;
mod gitfiles;
mod gitfleet;
mod glide;
mod glyphlang;
mod glyphmark;
mod glyphs;
mod goaldocs;
#[cfg(test)]
#[path = "goalshot_tests.rs"]
mod goalshot_tests;
mod gradientcmd;
mod gradientlvl;
pub(crate) mod grid;
mod gridmark;
mod gridrows;
mod gridsel;
mod gridwiden;
mod handler;
mod help;
mod helphere;
mod helpinbox;
mod helpkeys;
mod helplayout;
mod helppanes;
mod helpscrim;
#[cfg(test)]
#[path = "helpshot_tests.rs"]
mod helpshot_tests;
mod helptable;
mod hintact;
mod hintlegend;
mod hints;
mod hintslot;
mod history;
mod histsearch;
mod hit;
mod host;
mod imedraw;
mod imepreedit;
pub(crate) mod imgcache;
mod inputbar;
mod inputbar_render;
mod inputink;
mod inputkeys;
mod inputlegend;
#[cfg(test)]
#[path = "inputshot_tests.rs"]
mod inputshot_tests;
mod invisibles;
mod ipc;
mod ipc_cards;
mod ipc_reply;
mod ipc_types;
#[cfg(windows)]
mod ipc_win;
mod ipcconn;
mod ipcwire;
mod keychord;
mod keyenc;
mod keyentry;
mod keyhint;
mod keykitty;
mod keyroute;
mod keys;
mod kittyfocus;
mod kittyheld;
mod kittykey;
mod kittyreport;
mod kittytable;
mod laidspan;
mod lastout;
mod layout;
mod leading;
mod ledgercli;
mod linecap;
mod linkclick;
mod linkhl;
mod linkhover;
mod load;
mod look3d;
mod lookcmd;
mod md;
#[cfg(test)]
mod mdcardcells_tests;
#[cfg(test)]
mod mdcardshot_tests;
#[cfg(test)]
#[path = "mdshot_tests.rs"]
mod mdshot_tests;
#[cfg(test)]
#[path = "navbarshot_tests.rs"]
mod navbarshot_tests;
#[cfg(test)]
#[path = "panecardhit_tests.rs"]
mod panecardhit_tests;
#[cfg(test)]
#[path = "panecardshot_tests.rs"]
mod panecardshot_tests;
#[cfg(test)]
#[path = "paneeditshot_tests.rs"]
mod paneeditshot_tests;
#[cfg(test)]
#[path = "shotfont_tests.rs"]
mod shotfont_tests;
mod statuscli;
mod termfind;
mod termfindkeys;
mod termfindview;
mod termpane;
mod todoauto;
mod todoautorun;
mod todocli;
mod todoentry;
mod todorun;
mod todoruncmd;
mod todorunsmith;

mod askednote;
mod barpopup;
#[cfg(test)]
#[path = "barpopupshot_tests.rs"]
mod barpopupshot_tests;
#[cfg(test)]
#[path = "cardchartshot_tests.rs"]
mod cardchartshot_tests;
mod cardchrome;
#[cfg(test)]
#[path = "chatselshot_tests.rs"]
mod chatselshot_tests;
#[cfg(all(test, unix))]
#[path = "copymodeshot_tests.rs"]
mod copymodeshot_tests;
#[cfg(test)]
#[path = "cornershot_tests.rs"]
mod cornershot_tests;
#[cfg(test)]
#[path = "crtglassshot_tests.rs"]
mod crtglassshot_tests;
mod explorer;
mod explorerdraw;
mod explorerfind;
mod explorergit;
mod explorerhit;
mod explorerkeys;
mod explorerpick;
mod explorerpin;
mod explorerreveal;
mod explorerroots;
mod fargone;
mod farrecent;
#[cfg(test)]
#[path = "frameshot_tests.rs"]
mod frameshot_tests;
#[cfg(test)]
#[path = "glassaudit_tests.rs"]
mod glassaudit_tests;
#[cfg(test)]
#[path = "glasssurveyshot_tests.rs"]
mod glasssurveyshot_tests;
#[cfg(test)]
#[path = "glassworkshot_tests.rs"]
mod glassworkshot_tests;
mod hoverlift;
#[cfg(test)]
#[path = "lspshot_tests.rs"]
mod lspshot_tests;
mod mentionrange;
mod menuink;
#[cfg(test)]
#[path = "menushot_tests.rs"]
mod menushot_tests;
mod menuwash;
mod metertrack;
mod middlepaste;
mod minpreview;
#[cfg(test)]
#[path = "minshot_tests.rs"]
mod minshot_tests;
mod minstrip;
mod modelfetch;
mod modelpick;
mod modelroute;
mod modelsignin;
mod modernring;
mod motion;
mod mousepixel;
mod mousereport;
mod mouseroute;
mod navbar;
mod navcard;
mod navcardlist;
#[cfg(test)]
#[path = "navcontrast_tests.rs"]
mod navcontrast_tests;
mod navcut;
mod navdrive;
mod navfar;
mod navfarrow;
mod navglance;
mod navicons;
mod naviconsmore;
mod navinbox;
mod navinboxhit;
mod navlayout;
mod navlistkeys;
mod navlistscroll;
mod navlog;
mod navlogscroll;
mod navmode;
mod navopen;
mod navpanecard;
mod navpanecardink;
mod navpanel;
mod navpanememo;
mod navpanemotion;
mod navpanenter;
mod navrail;
mod navrailbar;
mod navrailfoot;
mod navrailrow;
#[cfg(test)]
#[path = "navrailshot_tests.rs"]
mod navrailshot_tests;
mod navrelief;
mod navreliefactive;
mod navreliefscene;
mod navresize;
mod navsection;
mod navsectionhit;
mod navsectionlayout;
mod navserving;
mod navshown;
mod navslot;
mod navtext;
mod navtip;
mod navtipdraw;
mod navwaiting;
mod navwaitrow;
mod navweather;
mod navweathercard;
mod navweathercurve;
mod navweatherfetch;
mod navweatherplace;
mod net;
mod nettwin;
mod notify;
mod oauth;
mod occlusion;
mod openurl;
mod openview;
mod oscontrast;
mod osnotify;
mod palette;
mod pane;
mod paneaddr;
mod panebtn;
mod panebusy;
mod panecard;
#[cfg(test)]
#[path = "panecard_budget_tests.rs"]
mod panecard_budget_tests;
mod panecardglow;
mod panecardink;
#[cfg(test)]
#[path = "panechartshot_tests.rs"]
mod panechartshot_tests;
mod panecli;
mod panecli_events;
mod panecli_out;
mod panecli_req;
mod panecli_run;
mod panedir;
mod panedo;
mod panedrag;
mod paneentry;
mod paneenv;
mod paneeventkind;
mod paneevents;
mod panefit;
mod panefont;
mod panegist;
mod paneglance;
mod panegutter;
mod panehome;
mod panehost;
mod panehover;
mod panekeys;
mod panelabel;
mod panelcard;
mod panelist;
mod panellevel;
#[cfg(test)]
#[path = "panelshot_tests.rs"]
mod panelshot_tests;
mod panemanage;
mod paneopen;
mod paneops;
mod panepics;
mod panerecord;
mod paneresumecards;
mod panerun;
mod panes_roster;
mod panescenes;
mod panescroll;
mod panesel;
mod panespawn;
mod panestate;
mod panestatuscards;
mod paneview;
mod panewait;
mod panewatch;
mod panewatchcmd;
mod panezoom;
mod pastesafe;
#[cfg(test)]
#[path = "pastewords_tests.rs"]
mod pastewords_tests;
mod pathcomplete;
mod pathexpand;
mod pathhl;
mod pathmenu;
mod pathtree;
#[cfg(test)]
#[path = "pickshot_tests.rs"]
mod pickshot_tests;
mod plot;
mod pointer;
mod pointerhide;
mod pointerlight;
mod poll;
mod popupchrome;
mod popupclick;
mod popupplace;
mod popuprise;
#[cfg(test)]
#[path = "popupshot_tests.rs"]
mod popupshot_tests;
#[cfg(test)]
#[path = "popupsweep_tests.rs"]
mod popupsweep_tests;
mod promptclick;
#[cfg(test)]
#[path = "readselshot_tests.rs"]
mod readselshot_tests;
#[cfg(test)]
#[path = "reliefshot_tests.rs"]
mod reliefshot_tests;
#[cfg(test)]
#[path = "ringfocus_tests.rs"]
mod ringfocus_tests;
mod secureinput;
#[cfg(test)]
#[path = "stage3dshot_tests.rs"]
mod stage3dshot_tests;
#[cfg(test)]
#[path = "tabshot_tests.rs"]
mod tabshot_tests;
#[cfg(test)]
#[path = "termfindshot_tests.rs"]
mod termfindshot_tests;
#[cfg(test)]
mod testpane;
// Only a Windows PowerShell pane starts oh-my-posh (a Mac zsh brings its own
// prompt); the tests run everywhere.
mod claudesessionfile;
mod closeguard;
mod focuspush;
mod hookagent;
mod hookclaude;
mod hookcli;
mod hookowner;
mod inboxclick;
mod inboxglance;
mod inboxsmith;
mod inboxwin;
mod inboxwinkeys;
mod navinboxcard;
#[cfg(any(windows, test))]
mod posh;
mod procname;
#[cfg(test)]
#[path = "proofshot_tests.rs"]
mod proofshot_tests;
mod quit;
mod rainink;
#[cfg(test)]
#[path = "reachshot_tests.rs"]
mod reachshot_tests;
mod readout;
mod reducemotion;
mod relay;
mod reliefbutton;
mod relieffield;
mod reliefpill;
mod reliefsplit;
mod reliefwell;
mod reminders;
mod render;
mod reopen;
#[cfg(test)]
#[path = "repairshot_tests.rs"]
mod repairshot_tests;
mod restart;
mod restartcard;
mod restartnote;
#[cfg(test)]
#[path = "restartshot_tests.rs"]
mod restartshot_tests;
mod restartsnap;
#[cfg(test)]
#[path = "reviewshot_tests.rs"]
mod reviewshot_tests;
mod route;
mod runclock;
mod runpane;
mod schemepush;
mod scroll;
mod scrollboost;
mod scrollglide;
mod scrollpx;
mod scrollstate;
mod search;
mod searchall;
mod select;
mod selfupdate;
mod selrun;
mod session;
mod sessionfile;
mod sessionrestore;
mod sessionresume;
mod sessionresumeopen;
mod sessionresumepick;
mod sessionsave;
mod sessiontried;
mod settingspane;
mod settingspreview;
mod shapecues;
mod shellargs;
mod shellprobe;
mod shiftclick;
mod shiftscroll;
mod shimmer;
#[cfg(test)]
#[path = "shotdraw_tests.rs"]
mod shotdraw_tests;
#[cfg(test)]
#[path = "shotgpu_tests.rs"]
mod shotgpu_tests;
#[cfg(test)]
#[path = "sidebarshot_tests.rs"]
mod sidebarshot_tests;
mod skillchange;
mod skillcli;
mod skilldiff;
mod skillfiles;
mod skillhooks;
mod skillhookstate;
mod skilljson;
mod skillsetup;
mod skillstub;
mod skilltarget;
mod smoothlvl;
mod spark;
mod spawn;
mod spawndata;
mod spawninbox;
mod spawnpanes;
mod spawnswarm;
mod spotlight;
mod spring;
pub mod stats;
mod statspane;
mod statsread;
mod status;
mod statusnotify;
mod suggest;
mod suggestvalues;
mod summaryfit;
mod summarymeter;
mod summarypulse;
mod summaryroute;
mod swarm;
mod swarmpane;
#[cfg(test)]
#[path = "swarmshot_tests.rs"]
mod swarmshot_tests;
mod swatch;
mod swatchfit;
#[cfg(test)]
mod sweepshot_tests;
mod sysclip;
mod sysdials;
mod tabcard;
mod tabcmd;
mod tabentry;
mod tablines;
mod tabnav;
mod tabrestore;
mod tabs;
mod tabsapp;
mod termimg;
#[cfg(test)]
#[path = "termshot_tests.rs"]
mod termshot_tests;
#[cfg(test)]
#[path = "termsixelshot_tests.rs"]
mod termsixelshot_tests;
mod termwrite;
mod testtally;
mod themefade;
mod themepeek;
mod themereport;
#[cfg(test)]
mod themeshot_tests;
mod titlebar;
mod toast;
mod toastalert;
mod toastcard;
mod toastexit;
#[cfg(test)]
mod toastnarrowshot_tests;
#[cfg(test)]
mod toastrow_tests;
#[cfg(test)]
#[path = "toastshot_tests.rs"]
mod toastshot_tests;
mod toosmall;
#[cfg(test)]
#[path = "transientshot_tests.rs"]
mod transientshot_tests;
mod wheelfwd;

mod inbox;
mod inkframe;
#[cfg(test)]
#[path = "inkpage_tests.rs"]
mod inkpage_tests;
#[cfg(test)]
mod integrshot_tests;
mod integrview;
mod lspon;
mod lspview;
mod todopane;
#[cfg(test)]
#[path = "todoshot_tests.rs"]
mod todoshot_tests;
mod toggles;
#[cfg(test)]
#[path = "toolshot_tests.rs"]
mod toolshot_tests;
mod toolsrow;
mod toolstally;
mod toolsview;
#[cfg(test)]
#[path = "toolwindowshot_tests.rs"]
mod toolwindowshot_tests;
mod tubesheer;
mod tui;
mod turndone;
mod unread;
mod update;
mod updatecard;
mod updatedl;
mod updatefetch;
mod usageaxis;
mod usagelayout;
mod usageledger;
mod usagepane;
mod verbs;
mod viewedit;
mod viewmouse;
mod viewpane;
mod viewrecent;
#[cfg(test)]
#[path = "viewshot_tests.rs"]
mod viewshot_tests;
mod voice;
mod washgate;
mod washphase;
#[cfg(test)]
#[path = "watchshot_tests.rs"]
mod watchshot_tests;
mod watchview;
mod welcome;
mod welcomeart;
mod welcomecard;
mod welcomenews;
#[cfg(test)]
#[path = "welcomeshot_tests.rs"]
mod welcomeshot_tests;
mod welcometext;
mod wincon;
mod windowblur;
mod windowtitle;
mod winresize;
// Windows program lookup (pwsh, oh-my-posh); the tests run everywhere.
#[cfg(any(windows, test))]
mod winexe;
// Windows keys: Alt is crew's key (docs/plan/window-keys.md). The key press
// (`keychord`) and the labels (`chordglyph`) both read its table.
mod winkeys;
mod winnav;
mod wording;
mod wrapidx;

/// What a bare `crew <args>` invocation wants before any GUI exists.
///
/// Nothing handled `--version`, so it fell through every check and LAUNCHED
/// THE WINDOW — the one thing a person typing `--version` in a terminal
/// definitely does not want, and the natural way to ask which build you are
/// on. `--help` was equally absent while the binary quietly grew half a dozen
/// CLI modes.
///
/// `--help` is honoured only as the FIRST argument, so `crew ask --help`
/// still belongs to the `ask` subcommand rather than being intercepted here.
#[derive(PartialEq, Debug)]
enum CliIntent {
    Version,
    Help,
}

fn cli_intent(args: &[String]) -> Option<CliIntent> {
    if args.iter().any(|a| a == "--version" || a == "-V") {
        return Some(CliIntent::Version);
    }
    match args.first().map(String::as_str) {
        Some("--help" | "-h") => Some(CliIntent::Help),
        _ => None,
    }
}

/// The CLI modes this binary answers, for `--help`.
const CLI_HELP: &str = "\
crew — a multi-pane terminal with agents

usage:
  crew                     open the app (detached from this shell)
  crew --no-detach         open it attached to this shell
  crew ask <agent> <task>  ask a RUNNING crew, print the reply
  crew panes               list a running crew's panes
  crew pane VERB           drive a pane: ls, send, keys, capture, run, wait, events,
                           status, resume, focus, label, close (crew pane --help)
  crew exec \"<prompt>\"  one headless run: answer on stdout (--yes allows edits)
  crew todo                the /todo list: list, add, done, undone (crew todo help)
  crew status STATE [MSG]  tell this terminal what its program is doing (OSC 7501)
  crew skill show          print the guide crew gives agents in its panes
  crew skill setup         install that guide as a Claude Code skill, with crew's hooks
                           (--agent codex: as a Codex skill)
  crew daemon run          run the resident daemon (crew daemon status to check)
  crew ledger              print what crew did (--limit N)
  crew install-app         add the OS app-menu entry (--remove deletes it)
  crew --list-fonts        print every monospace family the picker offers
  crew --self-update       replace this binary with the latest release
  crew --version           print the version
";

fn main() -> anyhow::Result<()> {
    // First line of the program: a panic before this point would be invisible.
    // A detached crew has stderr on /dev/null and a panic exits through the
    // normal path (so the OS files no crash report) — without this hook the
    // window just disappears and leaves nothing to diagnose.
    crashlog::install();
    // Windows: crew is a GUI-subsystem binary so a Start-menu launch never
    // flashes a console, which also means a terminal launch starts with no
    // stdio at all. Reattach to the launching shell's console before anything
    // below prints. Skipped for the detached GUI child — it is detached from
    // that terminal on purpose, and it never prints. Handles the shell already
    // set up (pipes, redirects, the broker's JSON-line stdio) are left alone;
    // see `wincon`.
    if !detach::is_detached_child() {
        wincon::attach_to_parent();
    }
    // Answered before anything else: these must never reach the GUI launch.
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli_intent(&args) {
        Some(CliIntent::Version) => {
            println!("crew {}", appregister::VERSION);
            return Ok(());
        }
        Some(CliIntent::Help) => {
            print!("{CLI_HELP}");
            return Ok(());
        }
        None => {}
    }
    // When the `/crew` pane spawns this binary as its multi-agent broker (a
    // re-exec of `crew` with this flag), run the JSON-line broker loop and exit
    // before any GUI initialization. This means `/crew` works wherever `crew`
    // is installed, with no separate plugin binary to ship.
    if std::env::args().skip(1).any(|a| a == "--broker-plugin") {
        return crew_plugin::run_broker_stdio();
    }
    // `/update` re-execs this binary with `--self-update` inside a terminal pane:
    // download the latest release over ourselves, show a progress bar, and exit.
    if std::env::args().skip(1).any(|a| a == "--self-update") {
        return selfupdate::run();
    }
    // `--list-fonts`: print every monospace family the font picker offers
    // (faces flagged monospaced + name-matched coding fonts), then exit — the
    // quick way to check a newly installed font is visible to Crew.
    if std::env::args().skip(1).any(|a| a == "--list-fonts") {
        for name in crew_render::list_monospace_families() {
            println!("{name}");
        }
        return Ok(());
    }
    // Inter-pane ask client subcommands (`crew ask …` / `crew panes`): connect
    // to a RUNNING crew's IPC socket, print the reply, exit. Placed before the
    // detach re-launch — a client must never spawn a GUI, it talks to the one
    // already up. All routing lives in askclient so main stays a thin launcher.
    if let Some(code) = askclient::dispatch_cli() {
        std::process::exit(code);
    }
    // `crew daemon …` — the resident. Placed with the other client subcommands,
    // before the detach re-launch and any GUI init: `daemon run` is a headless
    // foreground process that must never open a window, and `daemon status`
    // must answer on a box with no display at all.
    if let Some(code) = daemon::cli::dispatch_cli() {
        std::process::exit(code);
    }
    // `crew ledger` — read back the action ledger. A trail nobody can read is not an audit
    // trail, so the reader is a first-class subcommand rather than "cat this JSONL".
    if let Some(code) = ledgercli::dispatch_cli() {
        std::process::exit(code);
    }
    // `crew exec "<prompt>"` — one headless agent run (answer on stdout, exit code).
    if let Some(code) = execcli::dispatch_cli() {
        std::process::exit(code);
    }
    // `crew install-app` — create/refresh the OS app-menu entry (Spotlight /
    // Start menu / .desktop); `--remove` deletes it. Also run automatically
    // by install.sh and silently on GUI startup.
    if std::env::args().skip(1).any(|a| a == "install-app") {
        return if std::env::args().skip(1).any(|a| a == "--remove") {
            appregister::remove_current()
        } else {
            appregister::register_current(true)
        };
    }
    // Detached launch is the default: re-launch in a new session (detached from
    // this terminal) and exit the parent, so closing the launching shell doesn't
    // SIGHUP the GUI. `--no-detach` / `--foreground` keeps crew attached. The
    // re-launched child sets CREW_DETACHED, so it falls through to the GUI.
    if detach::should_detach() && !detach::is_detached_child() {
        return detach::relaunch_detached();
    }
    // Only the GUI path forks/reads a login shell to seed PATH and provider
    // keys — CLI modes above (broker/self-update/list-fonts/install-app/detach
    // re-exec) return before this line, so they never pay for a shell they
    // don't use. One probe covers both PATH (`cmdcheck::effective_path`) and
    // provider-key discovery (`shellprobe::provider_now`/`openrouter_key`).
    shellprobe::init_probe();
    // An in-place update leaves the superseded binary beside the new one:
    // Windows cannot delete an image while it is running, so the update that
    // installed *this* build could not clean up after itself. Best effort, and
    // silent — a failure just means it is still in use.
    if let Ok(exe) = std::env::current_exe() {
        exereplace::sweep_leftovers(&exe);
    }
    handler::run()
}

#[cfg(test)]
mod cli_intent_tests {
    use super::{cli_intent, CliIntent};

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    /// The bug this exists for: `--version` used to match nothing and fall
    /// through to launching the window.
    #[test]
    fn version_is_answered_not_launched() {
        assert_eq!(cli_intent(&args(&["--version"])), Some(CliIntent::Version));
        assert_eq!(cli_intent(&args(&["-V"])), Some(CliIntent::Version));
        // Anywhere in the line — nobody should have to remember the position.
        assert_eq!(
            cli_intent(&args(&["--no-detach", "--version"])),
            Some(CliIntent::Version)
        );
    }

    #[test]
    fn help_is_answered_when_it_leads() {
        assert_eq!(cli_intent(&args(&["--help"])), Some(CliIntent::Help));
        assert_eq!(cli_intent(&args(&["-h"])), Some(CliIntent::Help));
    }

    /// …but a subcommand owns its own `--help`. `crew ask --help` is a
    /// question about `ask`, and intercepting it here would answer the wrong
    /// one.
    #[test]
    fn a_subcommand_keeps_its_own_help() {
        assert_eq!(cli_intent(&args(&["ask", "--help"])), None);
        assert_eq!(cli_intent(&args(&["panes", "-h"])), None);
    }

    /// Everything else falls through to the launcher, as before.
    #[test]
    fn ordinary_invocations_still_launch() {
        assert_eq!(cli_intent(&args(&[])), None);
        assert_eq!(cli_intent(&args(&["--no-detach"])), None);
        assert_eq!(cli_intent(&args(&["install-app"])), None);
    }
}

#[cfg(test)]
mod inboxlive_tests;
#[cfg(test)]
mod inboxmailshot_tests;
#[cfg(test)]
mod inboxquartershot_tests;
#[cfg(test)]
mod inboxreadshot_tests;
#[cfg(test)]
mod inboxrows_tests;
#[cfg(test)]
mod inboxshot_tests;
#[cfg(test)]
mod inboxsplitshot_tests;
#[cfg(test)]
mod indicpixel_tests;
#[cfg(test)]
mod indicshot_tests;
#[cfg(test)]
mod ligshot_tests;
#[cfg(test)]
mod markcells_tests;
