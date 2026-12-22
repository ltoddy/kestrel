use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const BINARY_NAME: &str = "kestrel";
const BUNDLE_NAME: &str = "Kestrel";
const INFO_PLIST: &str = include_str!("Info.plist");

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<String>>();

    match args.as_slice() {
        [command] if command.as_str() == "install" => install(),
        _ => print_usage(),
    }
}

fn print_usage() {
    eprintln!("usage: cargo xtask install");
}

struct Dirs {
    root: PathBuf,
    applications: PathBuf,
    _temp: TempDir,
    cargo_binary: PathBuf,
    installed_bundle: PathBuf,
    staged_bundle: PathBuf,
}

impl Dirs {
    fn new() -> Self {
        let home = std::env::home_dir().expect("HOME environment variable must be set");

        let cargo_home =
            std::env::var_os("CARGO_HOME").map(PathBuf::from).unwrap_or(home.join(".cargo"));

        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask manifest directory must have a parent")
            .to_path_buf();

        let applications = home.join("Applications");
        let cargo_bin = cargo_home.join("bin");
        let temp = TempDir::new();

        let cargo_binary = cargo_bin.join(BINARY_NAME);
        let bundle_dir = format!("{BUNDLE_NAME}.app");
        let installed_bundle = applications.join(&bundle_dir);
        let staged_bundle = temp.path().join(&bundle_dir);

        Self { root, applications, _temp: temp, cargo_binary, installed_bundle, staged_bundle }
    }

    fn root(&self) -> &Path {
        &self.root
    }

    fn applications(&self) -> &Path {
        &self.applications
    }

    fn cargo_binary(&self) -> &Path {
        &self.cargo_binary
    }

    fn installed_bundle(&self) -> &Path {
        &self.installed_bundle
    }

    fn staged_bundle(&self) -> &Path {
        &self.staged_bundle
    }
}

fn install() {
    let dirs = Dirs::new();

    let mut cargo = Command::new("cargo");
    cargo.arg("install").arg("--path").arg(dirs.root()).args(["--bin", BINARY_NAME]);
    run_command(&mut cargo, "cargo install");

    let staged_bundle = dirs.staged_bundle();
    let contents_dir = staged_bundle.join("Contents");
    let macos_dir = contents_dir.join("MacOS");
    fs::create_dir_all(&macos_dir).expect("failed to create app bundle MacOS directory");

    let binary_destination = macos_dir.join(BINARY_NAME);
    fs::copy(dirs.cargo_binary(), &binary_destination)
        .expect("failed to copy binary into app bundle");

    let plist_path = contents_dir.join("Info.plist");
    fs::write(&plist_path, INFO_PLIST).expect("failed to write Info.plist");

    let mut codesign = Command::new("codesign");
    codesign.args(["--force", "--sign", "-"]).arg(staged_bundle);
    run_command(&mut codesign, "codesign");

    fs::create_dir_all(dirs.applications()).expect("failed to create install directory");

    let mut ditto = Command::new("ditto");
    ditto.arg(staged_bundle).arg(dirs.installed_bundle());
    run_command(&mut ditto, "ditto");

    println!("Installed {}", dirs.installed_bundle().display());
}

fn run_command(command: &mut Command, label: impl AsRef<str>) {
    let label = label.as_ref();
    let status = command.status().expect("failed to spawn command");
    assert!(status.success(), "command `{label}` failed with status {status}");
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        let base = std::env::temp_dir();
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock is before the UNIX epoch")
            .as_nanos();

        for suffix in 0..10_000u32 {
            let path = base.join(format!("kestrel-xtask-{pid}-{nanos}-{suffix}"));
            match fs::create_dir(&path) {
                Ok(()) => return Self { path },
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {},
                Err(error) => {
                    panic!("failed to create temporary directory `{}`: {error}", path.display())
                },
            }
        }

        panic!("failed to create unique temporary directory under `{}`", base.display());
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
