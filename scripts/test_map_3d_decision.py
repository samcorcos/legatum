#!/usr/bin/env python3
"""Tests for tools/ci/map_3d_decision.py, its place in ci.yml, and the list of harmless paths it trusts."""
import fnmatch
import os
import pathlib
import posixpath
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools" / "ci"))
import map_3d_decision as decision  # noqa: E402

# Where the site build and the 3D map tests start. Whatever these files name is followed.
STARTS = ("scripts/build-web.sh", "scripts/build-wasm.sh", "scripts/build-map-web.sh", "app/index.html", "app/package.json",
          "app/vite.config.ts", "app/tsconfig.json",
          "infra/relay/package.json", "infra/relay/wrangler.jsonc")
START_FOLDERS = ("app/src/", "app/e2e-hosted/", "app/hosted/", "app/public/", "assets/tabletop/", "infra/relay/src/")
CRATES = {"legatum-wasm": "scripts/build-wasm.sh", "legatum-map-web": "scripts/build-map-web.sh"}
TEXT = (".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs", ".json", ".jsonc", ".css", ".html", ".sh", ".py", ".toml")
# What an import may leave out, and the TypeScript file that a JavaScript name may stand for.
ENDINGS = ("",) + tuple(start + end for start in ("", "/index") for end in (".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs", ".json"))
TYPESCRIPT = {".js": (".ts", ".tsx"), ".jsx": (".tsx",), ".mjs": (".mts",), ".cjs": (".cts",)}
# Everything between one quote and the next, so an apostrophe earlier on the line can't hide a path.
QUOTED = re.compile(r"""(?=["'`]([^"'`\n]+)["'`])|url\(([^"')]+)\)""")
GLOB = re.compile(r"import\.meta\.glob(?:<[^(]*>)?\(\s*(\[[^\]]*\]|[^,)]+)")
EMBED = re.compile(r"\binclude(?:_\w+)?!\s*[(\[{]([^;]{0,400})|#\[path\s*=([^\]]+)")
# Named, but not read by the site build or the 3D tests: the unit tests' settings, and a comment.
NOT_READ = {("app/vite.config.ts", "src/test/setupOffline.ts"), ("app/vite.config.ts", "src/test/setupWasm.ts"),
            ("app/src/missions/plan.ts", "turns.wasm.test.ts")}


def names_in(name, text):
    """The paths a file names: (path, whether it is a glob)."""
    if name.endswith(".rs"):
        if name.endswith("/build.rs"):
            return {(m[1], False) for m in re.finditer(r'"([^"\n]+)"', text)}
        found = set()
        for a, b in EMBED.findall(text):
            paths = re.findall(r'"([^"\n]+)"', a or b)
            if not paths:
                raise ValueError(f"{name} embeds a file without naming it: {(a or b)[:60]}")
            found |= {(p, False) for p in paths}
        return found
    found = {(a or b, False) for a, b in QUOTED.findall(text)}
    if name.endswith((".ts", ".tsx")):
        for patterns in GLOB.findall(text):
            found |= {(a, True) for a, _ in QUOTED.findall(patterns)}
    if name.endswith((".sh", ".toml")):
        code = "\n".join(line for line in text.split("\n") if not line.lstrip().startswith("#"))
        found |= {(word, False) for word in re.split(r"[\s\"'=;(){}]+", code)}
    return found


def listed_inputs(files, starts, read, seen=()):
    """Follow what each start names, and return (reader, listed path) for every harmless path reached."""
    files = set(files)
    folders = {str(parent) for name in files for parent in pathlib.PurePosixPath(name).parents} - {"."}
    seen, todo, bad = set(seen), list(starts), set()
    while todo:
        name = todo.pop()
        if name in seen:
            continue
        seen.add(name)
        if not name.endswith(TEXT + (".rs",)):
            continue
        bases = [posixpath.dirname(name), "", "app"]
        if name.startswith("crates/"):
            bases.append("/".join(name.split("/")[:2]))
        for path, glob in names_in(name, read(name)):
            if (name, path) in NOT_READ:
                continue
            if name.endswith((".ts", ".tsx", ".js", ".mjs")) and re.match(r"\.\.?/", path) and "${" in path:
                path, glob = re.sub(r"\$\{[^}]*\}?", "*", path), True
            for base in bases:
                full = posixpath.normpath(posixpath.join(base, path.lstrip("/")))
                if glob and "*" in path:
                    hits = fnmatch.filter(files, re.sub(r"\*\*/|\{[^}]*\}", "*", full))
                else:
                    full = re.split(r"[*?#]|\$\{", full)[0].rstrip("/")
                    stem, end = posixpath.splitext(full)
                    wanted = [full + end for end in ENDINGS] + [stem + ts for ts in TYPESCRIPT.get(end, ())]
                    hits = [f for f in wanted if f in files]
                    # A whole folder: does the list take new notes or Python files there?
                    if full in folders and any(decision.harmless(f"{full}/x{end}") for end in (".md", ".py")):
                        bad.add((name, full + "/"))
                for hit in hits:
                    if decision.harmless(hit):
                        bad.add((name, hit))
                    else:
                        todo.append(hit)
    return bad, seen


def tracked():
    return subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT, text=True).split("\0")[:-1]


def rust_inputs():
    """Every file of the crates in the two WASM packages, and what they embed, without their own tests."""
    found = set()
    for crate, script in CRATES.items():
        out = subprocess.check_output([sys.executable, "scripts/wasm-cache-key.py", "--crate", crate, "--profile-args=x",
                                       "--script", script, "--list-files"], cwd=ROOT, text=True)
        found |= set(out.splitlines())
    return {f for f in found if not re.match(r"crates/[^/]+/(tests|examples)/.+\.rs$", f)}


class HarmlessListTest(unittest.TestCase):
    """The list must never hold a file the site or its 3D tests are built from."""

    @classmethod
    def setUpClass(cls):
        cls.files = tracked()
        cls.rust = rust_inputs()
        starts = cls.rust | {f for f in cls.files if f in STARTS or f.startswith(START_FOLDERS) and not decision.harmless(f)
                             and not f.startswith("app/src/test/")}
        cls.bad, cls.seen = listed_inputs(cls.files, starts, cls.read)

    @staticmethod
    def read(name):
        return (ROOT / name).read_text("utf-8", "replace")

    def assertNoticed(self, name, line, added=()):
        """The search reaches this file, and adding this line to it is reported."""
        self.assertIn(name, self.seen)
        text = self.read(name) + "\n" + line + "\n"
        bad, _ = listed_inputs(self.files + list(added), [name], lambda f: text if f == name else self.read(f), self.seen - {name})
        self.assertEqual({reader for reader, _ in bad}, {name})

    def test_no_input_is_listed(self):
        self.assertLessEqual(set(STARTS), set(self.files))
        self.assertEqual([f for f in self.rust if decision.harmless(f)], [])
        self.assertEqual(self.bad, set(), "The site or its 3D tests read these: take them off HARMLESS")
        # The search reaches what it should: helpers of helpers, the relay, the headers, an embedded file.
        for name in ("app/src/App.tsx", "app/src/test/fixtureState.ts", "app/e2e/turnActions.ts", "infra/relay/src/index.ts",
                     "app/hosted/_headers", "tools/release/check-dist-refs.mjs", "crates/render/src/lib.rs", "app/src/map/cityScale.json"):
            self.assertIn(name, self.seen)

    def test_reading_a_listed_file_is_noticed(self):
        for name, line in {
            "app/src/App.tsx": "import x from '../e2e/sidebarAssertions';",
            "app/src/icons.ts": "const x = import.meta.glob('./test/piece*.ts');",
            "app/src/lobby.ts": "const x = () => import('./test/pieceFixture');",
            "app/index.html": '<script src="/src/test/pieceFixture.ts"></script>',
            "app/e2e-hosted/mapSurface.spec.ts": "import { x } from '../src/test/pieceFixture';",
            "app/e2e/turnActions.ts": "import { x } from './sidebarAssertions';",
            "app/e2e/fixtures.ts": "readFileSync('../docs/learnings.md');",
            "app/vite.config.ts": "import x from '../tools/art/../../README.md';",
            "infra/relay/src/index.ts": "import x from '../../../docs/learnings.md';",
            "scripts/build-web.sh": "cp ../README.md dist/",
            "scripts/build-map-web.sh": "cp -R docs app/public/docs",
            "tools/release/check-dist-refs.mjs": "import '../ops/../../README.md';",
            "crates/render/src/lib.rs": 'const X: &str = include_str!("../../../README.md");',
            "crates/ai/src/lib.rs": 'const X: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md"));',
            "crates/core/src/lib.rs": '#[path = "../../sim/src/main.rs"] mod x;',
            "crates/core/build.rs": 'fn x() { fs::read("../../README.md"); }',
        }.items():
            with self.subTest(name):
                self.assertNoticed(name, line)

    def test_every_way_to_name_a_file_is_followed(self):
        for line in (
            "import '../src/test/pieceFixture.js';", "import '../src/test/pieceFixture.ts';",
            "export * from '../src/test/pieceFixture';", "const x = require('../src/test/pieceFixture');",
            "const x = await import(`../src/test/pieceFixture`);", "const x = await import(`../src/test/${name}Fixture.ts`);",
            "new Worker(new URL('../src/test/pieceFixture.ts', import.meta.url));",
            '/// <reference path="../src/test/pieceFixture.ts" />', "const a = \"it's\"; import '../src/test/pieceFixture';",
            "import '../src/test/view.jsx';", "import '../src/test/folder';", "import '../src/test/folder/index.js';",
        ):
            with self.subTest(line):
                self.assertNoticed("app/e2e-hosted/mapSurface.spec.ts", line, ["app/src/test/view.tsx", "app/src/test/folder/index.ts"])

    def test_no_file_that_changes_how_others_are_read_is_listed(self):
        folders = ("docs", "plans", ".claude", "tools/art/tabletop", "tools/sim", "tools/ops", "tools/gates", "crates/sim/src",
                   "crates/sim/tests", "crates/ai/tests", "crates/ai/examples", "app/src", "app/src/test", "app/e2e", "app/e2e/tour")
        names = ("package.json", "tsconfig.json", "tsconfig.app.json", ".npmrc", ".gitattributes", ".babelrc", ".env",
                 "Cargo.toml", ".cargo/config.toml", "node_modules/x/index.ts", "node_modules/x/x.test.ts", "node_modules/x/README.md",
                 "x.js", "x.mjs", "x.css", "x.json", "x.sh")
        self.assertEqual([f"{a}/{b}" for a in folders for b in names if decision.harmless(f"{a}/{b}")], [])
        for name in ("build.rs", "crates/ai/build.rs", "crates/sim/build.rs", "app/vite.config.ts", "app/playwright.config.ts",
                     "app/e2e-hosted/playwright.config.ts", "scripts/conftest.py", "scripts/sitecustomize.py", "scripts/__init__.py"):
            self.assertFalse(decision.harmless(name), name)

    def test_a_listed_crate_in_a_wasm_package_is_noticed(self):
        self.assertTrue(decision.harmless("crates/sim/src/main.rs"))
        for name in ("ai", "client", "core", "map-web", "render", "wasm"):
            self.assertIn(f"crates/{name}/src/lib.rs", self.rust)
            self.assertFalse(decision.harmless(f"crates/{name}/src/lib.rs"))

    def test_what_decides_the_result_is_not_listed(self):
        for name in (".github/workflows/ci.yml", "tools/ci/map_3d_decision.py", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml",
                     ".nvmrc", "app/package.json", "app/package-lock.json", "infra/relay/package-lock.json", "app/hosted/_headers",
                     "app/e2e-hosted/mapSurface.spec.ts", "app/e2e/saves/x.gz", "app/src/test/fixtures/x.json", "assets/tabletop/x",
                     "crates/sim/Cargo.toml", "crates/ai/tests/fixtures/x.gz", "tools/sim/fixtures/x.json", "docs", "new/file"):
            self.assertFalse(decision.harmless(name), name)


class DecideTest(unittest.TestCase):
    """Real merges in a small repository."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(folder.name)
        self.git("init", "-q", "-b", "master")
        for name in ("docs/a.md", "docs/b.md", "app/src/a.ts", "app/src/a.test.ts"):
            self.write(name, "one\ntwo\nthree\n")
        self.commit()

    def git(self, *args):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", *args],
                       check=True, capture_output=True)

    def write(self, name, text):
        pathlib.Path(name).parent.mkdir(parents=True, exist_ok=True)
        pathlib.Path(name).write_text(text)

    def commit(self):
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", "x")

    def merged(self, change, event="pull_request"):
        self.git("checkout", "-q", "-b", "change")
        change()
        self.commit()
        self.git("checkout", "-q", "master")
        self.git("merge", "-q", "--no-ff", "-m", "merge", "change")
        return decision.decide(event)[0]

    def test_only_listed_files_skips(self):
        self.assertEqual(self.merged(lambda: (self.write("docs/a.md", "x"), self.write("app/src/new.test.ts", "x"))), "skip")

    def test_one_byte_in_the_site_runs(self):
        self.assertEqual(self.merged(lambda: (self.write("docs/a.md", "x"), self.write("app/src/a.ts", "one\ntwo\nthreE\n"))), "run")

    def test_a_name_that_only_looks_listed_runs(self):
        self.assertEqual(self.merged(lambda: self.write("app/src/a.ts\ndocs/a.md", "x")), "run")

    def test_no_change_runs(self):
        self.assertEqual(self.merged(lambda: None), "run")

    def test_deleted_file_runs(self):
        self.assertEqual(self.merged(lambda: os.remove("docs/a.md")), "run")

    def test_rename_runs_in_either_direction(self):
        self.assertEqual(self.merged(lambda: os.rename("app/src/a.ts", "docs/c.md")), "run")

    def test_rename_out_of_a_listed_path_runs(self):
        self.assertEqual(self.merged(lambda: os.rename("docs/a.md", "app/src/c.ts")), "run")

    def test_symlink_runs(self):
        self.assertEqual(self.merged(lambda: os.symlink("a.md", "docs/link.md")), "run")

    def test_file_turned_into_a_symlink_runs(self):
        self.assertEqual(self.merged(lambda: (os.remove("docs/a.md"), os.symlink("b.md", "docs/a.md"))), "run")

    def test_submodule_runs(self):
        head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
        self.git("checkout", "-q", "-b", "change")
        self.git("update-index", "--add", "--cacheinfo", f"160000,{head},docs/module")
        self.git("commit", "-q", "-m", "x")
        self.git("checkout", "-q", "master")
        self.git("merge", "-q", "--no-ff", "-m", "merge", "change")
        self.assertEqual(decision.decide("pull_request")[0], "run")

    def test_other_events_run(self):
        self.assertEqual(self.merged(lambda: self.write("docs/a.md", "x"), "push"), "run")
        for event in ("merge_group", "", None):
            self.assertEqual(decision.decide(event)[0], "run")

    def test_commit_that_is_not_a_merge_runs(self):
        self.write("docs/a.md", "x")
        self.commit()
        self.assertEqual(decision.decide("pull_request")[0], "run")

    def test_errors_and_cut_off_lists_run(self):
        self.assertEqual(self.merged(lambda: self.write("docs/a.md", "x")), "skip")
        good = subprocess.check_output(["git", "diff", "--raw", "-z", "--no-abbrev", "HEAD^1", "HEAD"], text=True)
        for answer in (good[:-1], good.split("\0")[0] + "\0", "nonsense\0docs/a.md\0", OSError(), subprocess.CalledProcessError(128, "git")):
            with self.subTest(answer), mock.patch.object(decision, "git", side_effect=["a b", answer]):
                self.assertEqual(decision.decide("pull_request")[0], "run")
        os.chdir("/")
        self.assertEqual(decision.decide("pull_request")[0], "run")

    def test_output_and_summary(self):
        self.merged(lambda: self.write("docs/a.md", "x"))
        with mock.patch.dict(os.environ, GITHUB_EVENT_NAME="pull_request", GITHUB_OUTPUT="out", GITHUB_STEP_SUMMARY="summary"), \
                mock.patch("builtins.print"):
            decision.main()
        self.assertEqual(pathlib.Path("out").read_text(), "decision=skip\n")
        self.assertIn("**skipped**, because nothing", pathlib.Path("summary").read_text())


class WorkflowTest(unittest.TestCase):
    def setUp(self):
        self.ci = (ROOT / ".github/workflows/ci.yml").read_text()

    def test_map_3d_is_skipped_only_on_that_word(self):
        job = self.ci.split("\n  map-3d:\n")[1]
        self.assertIn("if: needs.changes.outputs.code == 'true' && needs.changes.outputs.map-3d-tests != 'skip'\n", job)

    def test_ci_ok_accepts_a_skipped_map_3d_only_with_a_reason(self):
        job = self.ci.split("\n  ci-ok:\n")[1]
        script = "\n".join(line[10:] for line in job.split("        run: |\n")[1].split("\n"))
        for passes, result, code, answer, others in (
            (True, "success", "true", "run", "success"), (True, "skipped", "true", "skip", "success"),
            (True, "skipped", "false", "", "skipped"), (False, "skipped", "true", "run", "success"),
            (False, "skipped", "true", "", "success"), (False, "skipped", "", "", "success"),
            (False, "skipped", "", "skip", "success"), (False, "failure", "true", "run", "success"),
            (False, "cancelled", "true", "run", "success"), (False, "skipped", "true", "skip", "failure"),
            (False, "skipped", "true", "skip", "cancelled"), (False, "", "", "", "success"),
        ):
            text = script.replace("${{ toJSON(needs) }}", "{}").replace("${{ toJSON(needs.*.result) }}", f'["{others}", "{result}"]')
            self.assertNotIn("${{", text)
            with self.subTest(result=result, code=code, answer=answer, others=others):
                done = subprocess.run(["bash", "-e", "-c", text], capture_output=True,
                                      env={**os.environ, "MAP_3D": result, "CODE": code, "DECISION": answer})
                self.assertEqual(done.returncode == 0, passes, done)


if __name__ == "__main__":
    unittest.main()
