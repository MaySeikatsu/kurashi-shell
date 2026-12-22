//! `stand_in <dir>`: a private system bus at `<dir>/bus` with a polkitd of our own, and a helper at `<dir>/helper`, to see a
//! frontend's dialog without the machine's polkit. Each line on stdin is a request with that message ("right" is the
//! password); how it ended is a line on stdout.

#[path = "../tests/stand_in/mod.rs"]
mod stand_in;

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("usage: stand_in <dir>"));
    stand_in::helper(&dir.join("helper"));
    let bus = stand_in::Bus::start(&dir.join("bus")).expect("dbus-daemon");
    let (polkitd, agents) = stand_in::polkitd(&bus);
    let agent = agents.recv().expect("an agent");
    println!("agent {}", agent.0);
    let me = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(&dir).unwrap());
    for message in std::io::stdin().lines().map_while(Result::ok) {
        match stand_in::ask(&polkitd, &agent, &message, &[me, 0]) {
            Ok(()) => println!("granted"),
            Err(error) => println!("{error}"),
        }
    }
}
