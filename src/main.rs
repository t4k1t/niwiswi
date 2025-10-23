mod cli;
mod gui;
mod ipc;
mod types;

use clap::{Arg, Command};
use std::env;

const DEFAULT_MAX_CHARS: usize = 120;

fn main() {
    let cmd = Command::new("niwiswi")
        .about("Window switcher for niri")
        .arg(
            Arg::new("list")
                .long("list")
                .short('l')
                .help("List windows for dmenu-like tools")
                .action(clap::ArgAction::SetTrue),
        );
    let matches = cmd.clone().get_matches();

    let max_len_conf = match env::var("NIRISWI_MAX_CHARS") {
        Ok(value) => value.parse::<usize>().unwrap(),
        Err(_) => DEFAULT_MAX_CHARS,
    };

    if matches.get_flag("list") {
        cli::list_windows(max_len_conf);
    } else {
        gui::run_gtk_ui();
    }
}
