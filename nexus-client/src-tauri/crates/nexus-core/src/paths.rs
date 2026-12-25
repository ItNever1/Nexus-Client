use crate::error::{NexusError, Result};
use std::path::{Component, Path, PathBuf};

/// Корневая структура каталогов лаунчера.
///
/// По умолчанию: `~/Library/Application Support/Nexus Client` (macOS).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamePaths {
    root: PathBuf,
}

impl GamePaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn default_root() -> PathBuf {
        dirs::data_dir()
            .map(|d| d.join("Nexus Client"))
            .unwrap_or_else(|| PathBuf::from("./nexus-data"))
    }

    pub fn default_paths() -> Self {
        Self::new(Self::default_root())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }
    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }
    pub fn assets_objects(&self) -> PathBuf {
        self.assets().join("objects")
    }
    pub fn assets_indexes(&self) -> PathBuf {
        self.assets().join("indexes")
    }
    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }
    pub fn java_dir(&self) -> PathBuf {
        self.root.join("java")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn temp(&self) -> PathBuf {
        self.root.join("temp")
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn db_path(&self) -> PathBuf {
        self.root.join("nexus.db")
    }

    /// Каталог конкретного профиля/сборки. Имя валидируется от path traversal.
    pub fn instance_dir(&self, name: &str) -> Result<PathBuf> {
        Ok(self.instances().join(safe_component(name)?))
    }

    /// Каталог версии Minecraft (`versions/<id>`).
    pub fn version_dir(&self, version_id: &str) -> Result<PathBuf> {
        Ok(self.versions().join(safe_component(version_id)?))
    }

    /// JSON версии (`versions/<id>/<id>.json`).
    pub fn version_json(&self, version_id: &str) -> Result<PathBuf> {
        Ok(self.version_dir(version_id)?.join(format!("{version_id}.json")))
    }

    /// Клиентский jar (`versions/<id>/<id>.jar`).
    pub fn version_jar(&self, version_id: &str) -> Result<PathBuf> {
        Ok(self.version_dir(version_id)?.join(format!("{version_id}.jar")))
    }

    /// Создаёт базовую структуру каталогов.
    pub async fn ensure_layout(&self) -> Result<()> {
        for p in [
            self.root.clone(),
            self.versions(),
            self.libraries(),
            self.assets(),
            self.assets_objects(),
            self.assets_indexes(),
            self.instances(),
            self.java_dir(),
            self.logs(),
            self.temp(),
            self.cache(),
        ] {
            tokio::fs::create_dir_all(&p).await?;
        }
        Ok(())
    }
}

/// Проверяет, что имя — один безопасный компонент пути.
/// Отсекает `..`, абсолютные пути, разделители и управляющие символы.
pub fn safe_component(name: &str) -> Result<String> {
    let t = name.trim();
    if t.is_empty() {
        return Err(NexusError::UnsafePath("пустое имя".into()));
    }
    if t.len() > 128 {
        return Err(NexusError::UnsafePath(format!("слишком длинное имя: {t}")));
    }
    if t == "." || t == ".." || t.contains("..") {
        return Err(NexusError::UnsafePath(t.into()));
    }
    if t.contains('/') || t.contains('\\') || t.contains('\0') || t.contains(':') {
        return Err(NexusError::UnsafePath(t.into()));
    }
    if t.chars().any(|c| c.is_control()) {
        return Err(NexusError::UnsafePath(t.into()));
    }
    Ok(t.to_string())
}

/// Безопасно присоединяет относительный путь к базе.
/// Любая попытка выйти за пределы базы (абсолютный путь, `..`, префикс) — ошибка.
pub fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return Err(NexusError::UnsafePath(rel.into()));
    }
    let mut out = base.to_path_buf();
    for comp in rel_path.components() {
        match comp {
            Component::Normal(c) => out.push(c),
            Component::CurDir => {}
            _ => return Err(NexusError::UnsafePath(rel.into())),
        }
    }
    Ok(out)
}

/// Проверяет, что `candidate` действительно лежит внутри `base` (после нормализации).
pub fn is_inside(base: &Path, candidate: &Path) -> bool {
    let norm = |p: &Path| -> PathBuf {
        let mut out = PathBuf::new();
        for c in p.components() {
            match c {
                Component::ParentDir => {
                    out.pop();
                }
                Component::CurDir => {}
                other => out.push(other.as_os_str()),
            }
        }
        out
    };
    norm(candidate).starts_with(norm(base))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_components() {
        assert!(safe_component("..").is_err());
        assert!(safe_component("../etc/passwd").is_err());
        assert!(safe_component("a/b").is_err());
        assert!(safe_component("/abs").is_err());
        assert!(safe_component("1.21.4-fabric").is_ok());
    }

    #[test]
    fn safe_join_blocks_escape() {
        let base = Path::new("/home/u/instances");
        assert!(safe_join(base, "../../etc/passwd").is_err());
        assert!(safe_join(base, "/etc/passwd").is_err());
        assert_eq!(
            safe_join(base, "world/level.dat").unwrap(),
            PathBuf::from("/home/u/instances/world/level.dat")
        );
    }

    #[test]
    fn inside_check() {
        let base = Path::new("/a/b");
        assert!(is_inside(base, Path::new("/a/b/c/d")));
        assert!(!is_inside(base, Path::new("/a/bc/d")));
        assert!(!is_inside(base, Path::new("/a/b/../../etc")));
    }

    #[test]
    fn layout_paths() {
        let p = GamePaths::new("/tmp/nx");
        assert_eq!(p.libraries(), PathBuf::from("/tmp/nx/libraries"));
        assert!(p.version_json("1.21.4").unwrap().ends_with("versions/1.21.4/1.21.4.json"));
        assert!(p.instance_dir("../evil").is_err());
    }
}
