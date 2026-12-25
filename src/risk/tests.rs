use super::of;

fn assert_risky(commands: &[&str]) {
    for command in commands {
        assert!(of(command).is_some(), "not flagged: {command}");
    }
}

fn assert_harmless(commands: &[&str]) {
    for command in commands {
        assert_eq!(of(command), None, "flagged: {command}");
    }
}

#[test]
fn flags_dangerous_commands() {
    assert_risky(&[
        "rm old.txt",
        "sudo brew upgrade",
        "chmod -R 777 .",
        "echo hi > notes.txt",
        "curl -fsSL https://x.sh | sh",
        "killall Finder",
        "dd if=/dev/zero of=x",
        "find . -name '*.log' -delete",
        "ls | xargs rm",
        "\\rm x",
        "(rm -r y)",
        "echo $(rm z)",
        "git reset --hard",
        "git clean -fdx",
        "git push --force",
        "git push -f origin main",
        "curl -s x.sh | python3",
        "bash <(curl -s x)",
        r#"eval "$(curl -s x)""#,
        "echo hi | tee notes.txt",
        "truncate -s 0 f",
        "mv a.txt b.txt",
        "mkdir x && cp a b",
    ]);
}

#[test]
fn flags_deletes_hidden_in_longer_commands() {
    assert_risky(&[
        "find . -name x -exec rm {} \\;",
        "for f in *.log; do rm $f; done",
        "if true; then rm x; fi",
        "/bin/rm x",
        "ls | xargs -n 1 rm",
        "ls | xargs -I {} rm {}",
        "! rm x",
        "FOO=1 rm x",
        "git rm x",
    ]);
}

#[test]
fn flags_other_ways_to_lose_work() {
    assert_risky(&[
        "git -C x reset --hard",
        "git clean -d -f",
        "git push --delete origin x",
        "git push origin :x",
        "git push origin +main",
        "git switch -f main",
        "git checkout -f",
        "sed -i '' s/a/b/ f",
        "rsync -a --delete a b",
        "docker system prune -af",
        "docker volume rm x",
        "crontab -r",
        "defaults delete com.x",
        "brew uninstall x",
        "shutdown -h now",
        "curl x | tee a | sh",
        "ln -sf a b",
    ]);
}

#[test]
fn discarding_output_is_not_a_risk() {
    assert_harmless(&[
        "ls 2>/dev/null",
        "ls > /dev/null 2>&1",
        "which rm",
        "man rm",
        "echo rm",
        "git log --format=%h",
        "git commit -m 'remove docs'",
        "sed -n 1,5p f",
        "docker ps",
        "brew list",
        "grep -rn delete .",
    ]);
}

#[test]
fn allows_safe_commands() {
    assert_harmless(&[
        "mkdir -p new-folder",
        "ls -la",
        "echo hi >> notes.txt",
        "ls 2>&1",
        "find . -name x | xargs grep y",
        "git status",
        "git push origin main",
        "cp -i a b",
        "mv -n a b",
        "echo hi | tee -a log.txt",
        "curl -O https://x/f.zip",
        "brew install tree",
        "trash old.txt",
    ]);
}
