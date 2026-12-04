//! Uptime (docs/ux/screen-time.md "What is counted"): when the machine booted (`/proc/stat`'s `btime`) and when the
//! session began (when this daemon process started: `/proc/self/stat`'s start time, in the kernel's USER_HZ of 100
//! ticks a second, after boot). Read once at enable; the views draw the running time from them. Neither is use.

/// The epoch ms of the boot, from the text of `/proc/stat`.
pub fn boot_ms(stat: &str) -> Option<i64> {
    stat.lines()
        .find_map(|l| l.strip_prefix("btime "))
        .and_then(|s| s.trim().parse::<i64>().ok())
        .map(|s| s * 1000)
}

/// The epoch ms the process started, from the text of `/proc/<pid>/stat` and the boot's epoch ms.
pub fn process_ms(stat: &str, boot_ms: i64) -> Option<i64> {
    // The command name (field 2) may hold spaces and brackets: the fields after it follow the last ')'.
    let rest = &stat[stat.rfind(')')? + 1..];
    // Field 22 (starttime) is the 20th after the name.
    let ticks: i64 = rest.split_whitespace().nth(19)?.parse().ok()?;
    Some(boot_ms + ticks * 10)
}

/// The machine's and the session's start, as the system tells them (absent where `/proc` does not).
pub fn read() -> (Option<i64>, Option<i64>) {
    let boot = std::fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|s| boot_ms(&s));
    let session = boot.and_then(|b| {
        std::fs::read_to_string("/proc/self/stat")
            .ok()
            .and_then(|s| process_ms(&s, b))
    });
    (boot, session)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_and_process_start_are_read_from_proc() {
        assert_eq!(
            boot_ms("cpu  1 2 3\nbtime 1794557712\nprocesses 9\n"),
            Some(1_794_557_712_000)
        );
        let stat = "4242 (kurashid (main)) S 1 4242 4242 0 -1 4194560 100 0 0 0 5 3 0 0 20 0 8 0 123456 1000 50";
        assert_eq!(process_ms(stat, 1_000_000), Some(1_000_000 + 1_234_560));
        let (boot, session) = read();
        assert!(boot.is_some() && session >= boot, "this machine's /proc");
    }
}
