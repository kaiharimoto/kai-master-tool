//! The trainer itself (`tools/mapper-train/mapper_train`), taken into the app as it is built and never by hand: laid out under
//! the app's own folder, in one named by what it holds, for the person's Python to run.

use std::path::{Path, PathBuf};

use neue_core::sync::sha256;

/// Every file of the package, by its name, in their names' order.
macro_rules! package {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../../../tools/mapper-train/mapper_train/", $name)))),*]
    };
}

/// The package's files: a test holds the list to the folder.
pub const PACKAGE: &[(&str, &str)] =
    package!["__init__.py", "export.py", "hardware.py", "model.py", "pbt.py", "schema.py", "selftest.py", "train.py",];

/// `install(home)`: the package laid out under `home`, a file that is not as the app has it written again; the folder it runs
/// from.
///
/// # Errors
///
/// A file could not be written.
pub fn install(home: &Path) -> Result<PathBuf, String> {
    let whole: Vec<String> = PACKAGE.iter().map(|(name, text)| format!("{name}\n{text}")).collect();
    let dir = home.join(&sha256::hex(whole.join("\n").as_bytes())[..12]);
    let package = dir.join("mapper_train");
    let wrong = |why: std::io::Error| format!("The trainer could not be laid out: {why}");
    std::fs::create_dir_all(&package).map_err(wrong)?;
    for (name, text) in PACKAGE {
        let file = package.join(name);
        if std::fs::read(&file).ok().as_deref() != Some(text.as_bytes()) {
            std::fs::write(&file, text).map_err(wrong)?;
        }
    }
    Ok(dir)
}
