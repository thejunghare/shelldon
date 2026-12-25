//! What exit statuses mean.

/// An exit status in words. Anything but a number means the output was piped in.
pub(super) fn meaning(status: &str) -> String {
    let Ok(code) = status.parse::<u32>() else {
        return "unknown (output was piped in)".to_owned();
    };
    match code {
        0 => "0, success".to_owned(),
        126 => "126, found but not executable".to_owned(),
        127 => "127, command not found".to_owned(),
        129.. => format!("{code}, killed by signal {} ({})", code - 128, signal(code - 128)),
        _ => format!("{code}, error"),
    }
}

fn signal(number: u32) -> &'static str {
    match number {
        1 => "SIGHUP",
        2 => "SIGINT, stopped with Ctrl+C",
        6 => "SIGABRT",
        9 => "SIGKILL",
        11 => "SIGSEGV, crashed",
        13 => "SIGPIPE",
        15 => "SIGTERM",
        _ => "signal",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_in_words() {
        assert_eq!(meaning("1"), "1, error");
        assert!(meaning("127").contains("not found"));
        assert!(meaning("130").contains("Ctrl+C"));
        assert!(meaning("?").contains("piped"));
    }
}
