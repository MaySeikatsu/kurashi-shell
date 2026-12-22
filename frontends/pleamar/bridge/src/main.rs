//! One program, two uses. `kurashi-pleamar [settings [page]]` prepares a home of its own for pleamar and becomes it;
//! `kurashi-pleamar bridge` is started by the scene's logic and carries lines between it and the daemon.

mod bridge;
mod conf;
mod diff;
mod icons;
mod polkit;
mod start;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let end = match words.as_slice() {
        ["bridge"] => match std::env::var("KURASHI_PLEAMAR_RUN") {
            Ok(dir) => bridge::run(&dir),
            Err(_) => Err("bridge: started by the scene only".into()),
        },
        ["check"] => start::check(),
        ["settings", rest @ ..] => start::run("settings", rest.first().copied()),
        [] => start::run("shell", None),
        _ => Err("usage: kurashi-pleamar [settings [page] | check]".into()),
    };
    if let Err(why) = end {
        eprintln!("kurashi-pleamar: {why}");
        std::process::exit(1);
    }
}
