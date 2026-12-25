use super::*;
use crate::testing::{FakeModel, app_with};

const SCREEN: &str = "% ls\nREADME.md\n\
    % git psuh origin main\n\
    git: 'psuh' is not a git command. See 'git --help'.\n\n\
    The most similar command is\n\tpush\n\
    % why\n";
const RAW: &str = "SUMMARY: You typed psuh instead of push.\n\
    FIX: git push origin main :: Push with the right spelling\n\
    TIP: Run git config --global help.autocorrect 10 to fix typos.";

/// The diagnosis, and what the model was told.
async fn ask(fields: [&str; 4], raw: &str) -> (Diagnosis, String) {
    let model = FakeModel::saying(raw);
    let app = app_with(&model, true);
    let payload = fields.join(&FIELD.to_string());
    let diagnosis = why(&app, &payload, Path::new("/tmp"), 60).await.unwrap();
    (diagnosis, model.questions().remove(0))
}

#[tokio::test]
async fn answer_and_fix_for_the_prompt() {
    let (found, asked) = ask(["1", "git psuh origin main", "screen", SCREEN], RAW).await;
    assert_eq!(found.fix.as_deref(), Some("git push origin main"));
    assert!(found.text.contains("You typed psuh instead of push."));
    assert!(found.text.contains("git push origin main   Push with the right spelling"));
    assert!(found.to_string().ends_with("\x1egit push origin main"));
    assert!(asked.contains("1, error") && asked.contains("\tpush"));
    assert!(!asked.contains("README") && !asked.contains("% why")); // only the failed command's output
}

#[tokio::test]
async fn risky_fix_is_not_put_on_the_prompt() {
    let raw = "SUMMARY: The folder is in the way.\nFIX: rm -r build :: Delete the old build";
    let (found, _) = ask(["1", "mkdir build", "none", ""], raw).await;
    assert_eq!(found.fix, None);
    assert!(found.text.contains("rm -r build")); // still shown, to copy by hand
}

#[tokio::test]
async fn secrets_in_output_are_redacted() {
    let output = "error: bad token ghp_abcdefghijklmnopqrstuvwxyz123456";
    let (_, asked) = ask(["?", "deploy", "pipe", output], RAW).await;
    assert!(asked.contains("error: bad token") && !asked.contains("ghp_abc"), "{asked}");
}

#[tokio::test]
async fn needs_a_command() {
    let app = app_with(&FakeModel::saying(RAW), true);
    assert!(why(&app, "0", Path::new("/tmp"), 80).await.is_err());
}
