use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;
use common::{tree, TempDir};

/// The toolchain of a build, in `sysroot/bin`. AT stands for the directory of the test, whose files `says` and `rival` change what `cargo` does.
const CARGO: &str = r#"#!/bin/sh
set -eu
if [ "$*" = -vV ]; then printf 'cargo 1.0.0\nrelease: %s\n' "$(cat AT/cargo 2> /dev/null || echo 1.0.0)"; exit; fi
env | sort > AT/environment; pwd > AT/directory
clone=$HOME/clone
[ "$*" = "build --quiet --release --locked --manifest-path $clone/Cargo.toml -p kit-store" ]
mkdir -p "$CARGO_TARGET_DIR/release"
[ ! -e AT/rival ] || echo rival > "$(cat AT/rival)"
says=$KIT_STORE_VERSION; [ ! -e AT/says ] || says=$(cat AT/says)
printf '#!/bin/sh\necho %s\n# %s\n' "$says" "$(git -C "$clone" rev-parse HEAD)" > "$CARGO_TARGET_DIR/release/kit-store"
chmod 755 "$CARGO_TARGET_DIR/release/kit-store"
"#;
const RUSTC: &str = r#"#!/bin/sh
case "$*" in
'--print sysroot') echo AT/sysroot ;;
-vV) printf 'rustc 1.0.0\nbinary: rustc\nhost: here\nrelease: 1.0.0\n'; [ -e AT/nameless ] || echo 'commit-hash: 0123abcd' ;;
*) exit 1 ;;
esac
"#;

struct World {
    dir: TempDir,
}

impl World {
    /// `main` has three commits on its first-parent line. The last one merges a branch of two.
    fn new() -> Self {
        let world = World {
            dir: TempDir::new(),
        };
        for dir in ["bin", "sysroot/bin"] {
            fs::create_dir_all(world.at(dir)).unwrap();
        }
        let place = world.dir.path().to_str().unwrap();
        for (name, text) in [
            ("bin/rustc", RUSTC),
            ("sysroot/bin/rustc", RUSTC),
            ("sysroot/bin/cargo", CARGO),
        ] {
            let file = world.at(name);
            fs::write(
                &file,
                text.replace("AT/", &format!("'{}'/", place.replace('\'', "'\\''"))),
            )
            .unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        world.git(".", &["init", "-q", "-b", "main", "work"]);
        let pin = world.at("work/rust-toolchain.toml");
        fs::write(pin, "[toolchain]\nchannel = \"1.0.0\"\n").unwrap();
        world.git("work", &["add", "."]);
        for why in ["one", "two"] {
            world.commit(why);
        }
        world.merge("change");
        world
    }

    fn merge(&self, name: &str) {
        self.git("work", &["checkout", "-q", "-b", name]);
        for why in ["three", "four"] {
            self.commit(why);
        }
        self.git("work", &["checkout", "-q", "main"]);
        self.git("work", &["merge", "-q", "--no-ff", "-m", "merge", name]);
    }

    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn git(&self, dir: &str, words: &[&str]) -> String {
        let mut git = Command::new("git");
        git.current_dir(self.at(dir)).env_clear();
        git.env("PATH", std::env::var_os("PATH").unwrap());
        git.env("GIT_CONFIG_GLOBAL", "/dev/null");
        git.env("GIT_CONFIG_NOSYSTEM", "1");
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]);
        let out = git.args(words).output().unwrap();
        assert!(out.status.success(), "git {words:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, why: &str) {
        self.git("work", &["commit", "-q", "--allow-empty", "-m", why]);
    }

    fn build(&self, source: &str, words: &[&str], more: &[(&str, &str)]) -> Output {
        let path = std::env::var("PATH").unwrap();
        let path = format!("{}:{path}", self.at("bin").display());
        let mut build = Command::new("sh");
        build.arg(tree().join("kit-store/build.sh"));
        build.current_dir(self.dir.path());
        build.arg("out/program").args(words);
        build.env("PATH", path);
        build.env("KIT_STORE_SOURCE", self.at(source));
        for (name, _) in std::env::vars_os() {
            // A failure prints what the build got, and a proxy can have a password in its name.
            if name.to_string_lossy().to_lowercase().ends_with("_proxy") {
                build.env_remove(name);
            }
        }
        build.envs(more.iter().copied()).output().unwrap()
    }

    fn built(&self, words: &[&str], more: &[(&str, &str)]) -> String {
        let out = self.build("work", words, more);
        assert!(out.status.success(), "{out:?}");
        let program = self.at("out/program");
        let run = Command::new(&program).output().unwrap();
        let version = String::from_utf8(run.stdout).unwrap().trim().to_owned();
        let text = fs::read_to_string(&program).unwrap();
        let commit = text.lines().last().unwrap().trim_start_matches("# ");
        let sum = Command::new("sha256sum").arg(&program).output().unwrap();
        let sum = String::from_utf8(sum.stdout).unwrap();
        let sum = sum.split(' ').next().unwrap();
        let said = String::from_utf8(out.stdout).unwrap();
        assert_eq!(said, format!("{version} {commit} {sum}\n"));
        let asked = self.git("work", &["rev-parse", words.first().unwrap_or(&"main")]);
        assert_eq!(commit, asked);
        fs::remove_file(&program).unwrap();
        version
    }

    fn refuses(&self, out: &Output, why: &str) {
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && said.contains(why), "{out:?}");
        assert_eq!(fs::read_dir(self.at("out")).unwrap().count(), 0);
    }
}

#[test]
fn each_merge_raises_the_version_by_one() {
    let world = World::new();
    assert_eq!(world.built(&[], &[]), "0.3.3");
    let two = world.git("work", &["rev-parse", "main~1"]);
    assert_eq!(world.built(&[&two], &[]), "0.3.2");
    world.merge("again");
    assert_eq!(world.built(&[], &[]), "0.3.4");
}

#[test]
fn a_build_leaves_the_file_that_it_meets() {
    let world = World::new();
    let program = world.at("out/program");
    fs::write(world.at("rival"), program.to_str().unwrap()).unwrap();
    for why in ["File exists", "stands already"] {
        let out = world.build("work", &[], &[]);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && said.contains(why), "{out:?}");
        assert_eq!(fs::read_to_string(&program).unwrap(), "rival\n");
        assert_eq!(fs::read_dir(world.at("out")).unwrap().count(), 1);
    }
}

#[test]
fn a_commit_beside_the_line_of_main_is_not_built() {
    let world = World::new();
    let side = world.git("work", &["rev-parse", "change"]);
    let out = world.build("work", &[&side], &[]);
    world.refuses(&out, "is not on the first-parent line of main");
}

#[test]
fn a_repository_without_its_whole_history_builds_nothing() {
    let world = World::new();
    let part = ["clone", "-q", "--no-local", "--depth", "1", "work", "part"];
    world.git(".", &part);
    let out = world.build("part", &[], &[]);
    world.refuses(&out, "lacks a part of its history");
}

#[test]
fn a_program_with_another_version_is_not_written() {
    let world = World::new();
    fs::write(world.at("says"), "0.3.100").unwrap();
    let out = world.build("work", &[], &[]);
    world.refuses(&out, "says 0.3.100 where 0.3.3 was set");
}

#[test]
fn the_repository_of_a_caller_changes_no_version() {
    let world = World::new();
    world.git(".", &["init", "-q", "other"]);
    let other = world.at("other/.git");
    let other = other.to_str().unwrap();
    let hooks = world.at("hooks");
    fs::create_dir(&hooks).unwrap();
    let moves = hooks.join("post-checkout");
    fs::write(&moves, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&moves, fs::Permissions::from_mode(0o755)).unwrap();
    let config = world.at("config");
    let text = format!("[core]\n\thooksPath = {}\n", hooks.display());
    fs::write(&config, text).unwrap();
    let attributes = world.at("home/git");
    fs::create_dir_all(&attributes).unwrap();
    let text = "*.toml working-tree-encoding=UTF-16LE-BOM\n";
    fs::write(attributes.join("attributes"), text).unwrap();
    let home = world.at("home");
    let caller = [
        ("XDG_CONFIG_HOME", home.to_str().unwrap()),
        ("GIT_TEMPLATE_DIR", other),
        ("GIT_DIR", other),
        ("GIT_COMMON_DIR", other),
        ("GIT_INDEX_FILE", "index"),
        ("GIT_CONFIG_GLOBAL", config.to_str().unwrap()),
        ("CDPATH", "."),
        ("CARGO_BUILD_TARGET", "none"),
    ];
    assert_eq!(world.built(&[], &caller), "0.3.3");
}

#[test]
fn a_build_by_cargo_alone_is_later_than_the_last_edit() {
    let program = Path::new(env!("CARGO_BIN_EXE_kit-store"));
    let out = Command::new(program).arg("version").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let version = option_env!("KIT_STORE_VERSION").unwrap_or("0.3.100");
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), version);
}

/// Two machines make one sum only where nothing of the caller reaches the compiler, and where the program names no place of the build.
#[test]
fn a_build_sees_nothing_of_its_caller() {
    let world = World::new();
    let caller = [
        ("HOME", "relative"),
        ("CARGO_HOME", "../../cache"),
        ("CARGO_BUILD_RUSTC", "/bin/false"),
        ("RUSTC", "/bin/false"),
        ("RUSTUP_TOOLCHAIN", "none"),
        ("RUSTFLAGS", "--cfg caller"),
        ("CFLAGS", "-g"),
        ("CFLAGS_aarch64-unknown-linux-gnu", "-g"),
        ("work", "the name of a word of the script"),
    ];
    let program = world.at("out/program");
    let seen = |more: &[(&str, &str)]| {
        world.built(&[], more);
        assert!(!program.exists());
        let text = fs::read_to_string(world.at("environment")).unwrap();
        let work = text.lines().find_map(|l| l.strip_prefix("HOME=")).unwrap();
        text.replace(work, "WORK")
    };
    let text = seen(&caller);
    assert_eq!(text, seen(&[]));
    let work = "WORK";
    let root = world.at("sysroot");
    let root = root.display();
    let flags = format!(
        "--remap-path-prefix={root}/lib/rustlib/src/rust=/rustc/0123abcd\x1f--remap-path-prefix={work}=/build"
    );
    for (name, value) in [
        ("HOME", work.to_string()),
        ("TMPDIR", work.to_string()),
        ("CARGO_HOME", format!("{work}/cargo")),
        ("CARGO_ENCODED_RUSTFLAGS", flags),
        ("KIT_STORE_VERSION", "0.3.3".into()),
        ("RUSTC", format!("{root}/bin/rustc")),
    ] {
        let line = format!("{name}={value}");
        assert!(text.lines().any(|l| l == line), "{line}: {text}");
    }
    let directory = fs::read_to_string(world.at("directory")).unwrap();
    assert_eq!(directory, "/\n");
}

#[test]
fn another_toolchain_than_the_one_of_the_commit_is_refused() {
    let world = World::new();
    fs::write(world.at("nameless"), "").unwrap();
    let out = world.build("work", &[], &[]);
    world.refuses(&out, "rustc names no commit of its own");
    fs::write(world.at("cargo"), "0.9.0").unwrap();
    let out = world.build("work", &[], &[]);
    world.refuses(&out, "names the toolchain 1.0.0, and cargo is 0.9.0");
    fs::remove_file(world.at("sysroot/bin/cargo")).unwrap();
    let out = world.build("work", &[], &[]);
    world.refuses(&out, "has no cargo");
    let pin = world.at("work/rust-toolchain.toml");
    fs::write(pin, "[toolchain]\nchannel = \"1.0.1\"\n").unwrap();
    world.git("work", &["commit", "-q", "-a", "-m", "pin"]);
    let out = world.build("work", &[], &[]);
    world.refuses(&out, "names the toolchain 1.0.1, and rustc is 1.0.0");
}

/// The crates can come through a proxy alone. `Cargo.lock` has the sum of each, so the way of a crate changes no byte.
#[test]
fn the_way_to_the_crates_is_the_one_of_the_caller() {
    let world = World::new();
    world.built(&[], &[("https_proxy", "http://a b:1"), ("NO_PROXY", "")]);
    let text = fs::read_to_string(world.at("environment")).unwrap();
    for line in ["https_proxy=http://a b:1", "NO_PROXY="] {
        assert!(text.lines().any(|l| l == line), "{line}: {text}");
    }
}

#[test]
fn a_build_that_cannot_name_the_settings_of_its_caller_stops() {
    let world = World::new();
    let awk = world.at("bin/awk");
    fs::write(&awk, "#!/bin/sh\nexit 127\n").unwrap();
    fs::set_permissions(&awk, fs::Permissions::from_mode(0o755)).unwrap();
    let out = world.build("work", &[], &[]);
    world.refuses(&out, "awk does not name the settings");
}

#[test]
fn a_third_word_is_refused() {
    let world = World::new();
    let out = world.build("work", &["main", "again"], &[]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && said.contains("the only words"));
    assert!(!world.at("out").exists());
}
