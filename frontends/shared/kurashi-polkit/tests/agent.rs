//! The agent against a stand-in for polkitd on a private bus, and a stand-in for the helper.

mod stand_in;

use std::{sync::mpsc, time::Duration};

use kurashi_polkit::{Agent, Event};
use stand_in::Bus;

#[test]
fn a_wrong_answer_asks_again_and_the_right_one_grants() {
    let dir = std::env::temp_dir().join(format!("kurashi-polkit-agent-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let Some(bus) = Bus::start(&dir.join("bus")) else {
        eprintln!("no dbus-daemon: skipped");
        return;
    };
    let socket = dir.join("helper");
    stand_in::helper(&socket);
    let (polkitd, agents) = stand_in::polkitd(&bus);

    let (tell, events) = mpsc::channel();
    let started = Agent::start_on(Some(bus.1.as_str()), socket, "en_US.UTF-8", move |e| {
        let _ = tell.send(e);
    });
    let agent = match started {
        Ok(agent) => agent,
        Err(error) if std::env::var_os("XDG_SESSION_ID").is_none() => {
            eprintln!("no session: skipped ({error})");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let to = agents.recv_timeout(Duration::from_secs(5)).unwrap();

    let asked = std::thread::spawn(move || {
        let ask = || stand_in::ask(&polkitd, &to, "Do it?", &[0]);
        (ask(), ask())
    });
    let next = || events.recv_timeout(Duration::from_secs(5)).unwrap();
    match next() {
        Event::Asked(request) => {
            assert_eq!(request.users, ["root"]);
            assert_eq!(request.message, "Do it?");
        }
        other => panic!("{other:?}"),
    }
    let prompt = Event::Prompt {
        text: "Password: ".into(),
        echo: false,
    };
    assert_eq!(next(), prompt);
    agent.answer("wrong".into());
    assert_eq!(next(), Event::Failed);
    assert_eq!(next(), prompt);
    agent.answer("right".into());
    assert_eq!(next(), Event::Over);
    // The second request is cancelled.
    assert!(matches!(next(), Event::Asked(_)));
    assert_eq!(next(), prompt);
    agent.cancel();
    assert_eq!(next(), Event::Over);
    let (first, second) = asked.join().unwrap();
    first.unwrap();
    let refused = second.unwrap_err().to_string();
    assert!(refused.contains("Cancelled"), "{refused}");
    std::fs::remove_dir_all(dir).unwrap();
}
