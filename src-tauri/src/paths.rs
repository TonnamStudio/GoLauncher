use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct LauncherPaths {
    pub root: PathBuf,
    pub db_file: PathBuf,
    pub shared_assets: PathBuf,
    pub shared_libraries: PathBuf,
    pub shared_versions: PathBuf,
    pub shared_runtimes: PathBuf,
    pub cache_downloads: PathBuf,
    pub profiles_dir: PathBuf,
}

impl LauncherPaths {
    pub fn init() -> anyhow::Result<Self> {
        let base = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("GoLauncher");

        let paths = Self {
            db_file: base.join("go_launcher.db"),
            shared_assets: base.join("shared").join("assets"),
            shared_libraries: base.join("shared").join("libraries"),
            shared_versions: base.join("shared").join("versions"),
            shared_runtimes: base.join("shared").join("runtimes"),
            cache_downloads: base.join("cache").join("downloads"),
            profiles_dir: base.join("profiles"),
            root: base,
        };

        for dir in [
            &paths.root,
            &paths.shared_assets,
            &paths.shared_libraries,
            &paths.shared_versions,
            &paths.shared_runtimes,
            &paths.cache_downloads,
            &paths.profiles_dir,
        ] {
            fs::create_dir_all(dir)?;
        }

        Ok(paths)
    }

    pub fn profile_dir(&self, slug: &str) -> PathBuf {
        self.profiles_dir.join(slug)
    }

    pub fn ensure_profile_dirs(&self, slug: &str) -> anyhow::Result<PathBuf> {
        let p = self.profile_dir(slug);
        for sub in ["mods", "config", "resourcepacks", "shaderpacks", "saves", "natives"] {
            fs::create_dir_all(p.join(sub))?;
        }
        Ok(p)
    }
}
