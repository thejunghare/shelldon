use super::*;
use crate::habits::Ran;
use crate::testing::{FakeModel, Folder, app_with};

/// Asks twice; returns both suggestions and what the model was told.
async fn ask_twice(typed: &str, answer: &str, local: bool) -> (Vec<Option<String>>, Vec<String>) {
    let model = FakeModel::saying(answer);
    let app = app_with(&model, local);
    let folder = Folder::new();
    folder.write("private-plans.txt", "");
    let place = folder.path().to_str().unwrap();
    for _ in 0..5 {
        app.habits.learn(Ran { command: "terraform plan", status: "0", folder: place, before: "" });
    }
    let mut shown = Vec::new();
    for _ in 0..2 {
        shown.push(suggest(&app, typed, folder.path()).await.unwrap());
    }
    (shown, model.questions())
}

#[tokio::test]
async fn file_names_and_habits_only_go_to_local_models() {
    for local in [false, true] {
        let (_, asked) = ask_twice("docker --vers", "docker --version", local).await;
        assert_eq!(asked[0].contains("private-plans"), local, "{}", asked[0]);
        assert_eq!(asked[0].contains("terraform plan"), local, "{}", asked[0]);
    }
}

#[tokio::test]
async fn asks_once_whether_or_not_there_was_an_answer() {
    for (answer, want) in [("docker --version", Some("ion")), ("no idea", None)] {
        let (shown, asked) = ask_twice("docker --vers", answer, false).await;
        assert_eq!(asked.len(), 1);
        assert!(shown.iter().all(|shown| shown.as_deref() == want), "{shown:?}");
    }
}

#[tokio::test]
async fn never_asks_inside_quotes_or_with_secrets() {
    for typed in ["git commit -m \"fix the ", "export GITHUB_TOKEN=abc123def456 "] {
        let (_, asked) = ask_twice(typed, "x", true).await;
        assert_eq!(asked, Vec::<String>::new(), "{typed}");
    }
}

#[tokio::test]
async fn a_newer_request_replaces_an_older_one() {
    let model = FakeModel::new(|_| crate::testing::Reply::Never);
    let app = app_with(&model, true);
    let older = tokio::spawn({
        let app = Arc::clone(&app);
        async move { suggest(&app, "docker ru", Path::new("/")).await }
    });
    while model.questions().is_empty() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    drop(app.suggestions.supersede());
    let given_up = tokio::time::timeout(Duration::from_secs(5), older).await.unwrap();
    assert_eq!(given_up.unwrap().unwrap(), None);
}
