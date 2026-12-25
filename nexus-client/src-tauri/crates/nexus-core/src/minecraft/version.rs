//! Разбор `version.json`: правила ОС, библиотеки, аргументы, наследование (`inheritsFrom`).

use crate::error::{NexusError, Result};
use crate::minecraft::manifest::{AssetIndexRef, Downloads, JavaVersion, Logging};
use crate::paths::GamePaths;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type", default)]
    pub version_type: String,
    #[serde(default)]
    pub inherits_from: Option<String>,
    #[serde(default)]
    pub main_class: String,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub downloads: Downloads,
    #[serde(default)]
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub logging: Option<Logging>,
    #[serde(default)]
    pub release_time: Option<String>,
    #[serde(default)]
    pub time: Option<String>,
    #[serde(default)]
    pub compliance_level: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub extract: Option<Extract>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<crate::minecraft::manifest::Artifact>,
    #[serde(default)]
    pub classifiers: HashMap<String, crate::minecraft::manifest::Artifact>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<ArgumentEntry>,
    #[serde(default)]
    pub jvm: Vec<ArgumentEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgumentEntry {
    Simple(String),
    Conditional { rules: Vec<Rule>, value: ArgValue },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

impl ArgValue {
    pub fn iter(&self) -> Vec<String> {
        match self {
            Self::One(s) => {
                // Mojang иногда кладёт целую строку аргументов в один элемент.
                s.split(' ').map(|x| x.to_string()).collect()
            }
            Self::Many(v) => v.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    #[serde(default)]
    pub action: RuleAction,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            action: RuleAction::Allow,
            os: None,
            features: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    #[default]
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

/// Окружение запуска — то, с чем сравниваются правила.
#[derive(Debug, Clone)]
pub struct LaunchEnv {
    pub os_name: String,
    pub os_version: String,
    pub arch: String,
    pub features: HashMap<String, bool>,
}

impl LaunchEnv {
    pub fn macos() -> Self {
        let arch = match std::env::consts::ARCH {
            "aarch64" => "arm64",
            "x86_64" => "x86_64",
            other => other,
        };
        Self {
            os_name: "osx".to_string(),
            os_version: os_version_string(),
            arch: arch.to_string(),
            features: HashMap::new(),
        }
    }

    pub fn with_features(mut self, features: HashMap<String, bool>) -> Self {
        self.features = features;
        self
    }

    pub fn feature(&mut self, key: &str, value: bool) -> &mut Self {
        self.features.insert(key.to_string(), value);
        self
    }

    fn arch_bits(&self) -> &'static str {
        match self.arch.as_str() {
            "x86" | "i386" | "i686" => "32",
            _ => "64",
        }
    }
}

fn os_version_string() -> String {
    // На macOS `sw_vers -productVersion` даёт 14.4.1; на других ОС это не критично,
    // правила по версии ОС в манифестах Minecraft практически не используются.
    std::process::Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "10.15".to_string())
}

/// Правила разрешают запуск с данным окружением?
pub fn rules_allow(rules: &[Rule], env: &LaunchEnv) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule, env) {
            allowed = rule.action == RuleAction::Allow;
        }
    }
    allowed
}

fn rule_matches(rule: &Rule, env: &LaunchEnv) -> bool {
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name {
            if name != &env.os_name {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            let ok = match arch.as_str() {
                "x86" => env.arch == "x86" || env.arch == "i386" || env.arch == "i686",
                "arm64" => env.arch == "arm64" || env.arch == "aarch64",
                other => other == env.arch,
            };
            if !ok {
                return false;
            }
        }
        if let Some(version) = &os.version {
            if !os_version_matches(version, &env.os_version) {
                return false;
            }
        }
    }
    if let Some(features) = &rule.features {
        for (k, v) in features {
            let actual = env.features.get(k).copied().unwrap_or(false);
            if actual != *v {
                return false;
            }
        }
    }
    true
}

/// Поддержка простых regex-подобных выражений Mojang (например `^10\.`).
fn os_version_matches(pattern: &str, actual: &str) -> bool {
    let p = pattern.trim();
    if let Some(rest) = p.strip_prefix('^') {
        let rest = rest.trim_end_matches('$');
        let rest = rest.replace("\\.", ".").replace('\\', "");
        return actual.starts_with(&rest);
    }
    p == actual
}

/// Разобранное maven-имя: `group:artifact:version[:classifier][@ext]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MavenName {
    pub group: String,
    pub artifact: String,
    pub version: String,
    pub classifier: Option<String>,
    pub extension: String,
}

impl MavenName {
    pub fn parse(name: &str) -> Result<Self> {
        let (body, extension) = match name.split_once('@') {
            Some((b, e)) => (b, e.to_string()),
            None => (name, "jar".to_string()),
        };
        let parts: Vec<&str> = body.split(':').collect();
        if parts.len() < 3 {
            return Err(NexusError::msg(format!("некорректное имя библиотеки: {name}")));
        }
        if parts[..3]
            .iter()
            .any(|p| p.is_empty() || p.contains("..") || p.contains('/') || p.contains('\\'))
        {
            return Err(NexusError::UnsafePath(name.to_string()));
        }
        Ok(Self {
            group: parts[0].to_string(),
            artifact: parts[1].to_string(),
            version: parts[2].to_string(),
            classifier: parts.get(3).map(|s| s.to_string()),
            extension,
        })
    }

    /// Относительный путь внутри `libraries/`.
    pub fn to_path(&self) -> PathBuf {
        let mut file = format!("{}-{}", self.artifact, self.version);
        if let Some(c) = &self.classifier {
            file.push('-');
            file.push_str(c);
        }
        file.push('.');
        file.push_str(&self.extension);
        let group_path = self.group.replace('.', "/");
        PathBuf::from(group_path)
            .join(&self.artifact)
            .join(&self.version)
            .join(file)
    }

    /// Ключ группы+артефакта — для дедупликации при наследовании.
    pub fn key(&self) -> String {
        format!("{}:{}", self.group, self.artifact)
    }
}

/// Библиотека, разрешённая под текущую ОС.
#[derive(Debug, Clone, Serialize)]
pub struct ResolvedLibrary {
    pub name: String,
    /// Абсолютный путь на диске.
    pub path: PathBuf,
    /// Относительный путь внутри libraries/.
    pub relative: PathBuf,
    pub url: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    /// true для нативных библиотек (распаковываются в natives/).
    pub is_native: bool,
    pub exclude: Vec<String>,
}

impl VersionJson {
    pub fn parse(text: &str) -> Result<Self> {
        Ok(serde_json::from_str(text)?)
    }

    pub fn from_value(v: &serde_json::Value) -> Result<Self> {
        Ok(serde_json::from_value(v.clone())?)
    }

    /// Требуемая мажорная версия Java.
    pub fn required_java(&self) -> u32 {
        self.java_version.as_ref().map(|j| j.major_version).unwrap_or(8)
    }

    /// Идентификатор индекса ассетов.
    pub fn asset_index_id(&self) -> String {
        self.asset_index
            .as_ref()
            .map(|a| a.id.clone())
            .or_else(|| self.assets.clone())
            .unwrap_or_else(|| "legacy".to_string())
    }

    /// Все библиотеки, разрешённые под данное окружение.
    pub fn resolve_libraries(&self, paths: &GamePaths, env: &LaunchEnv) -> Result<Vec<ResolvedLibrary>> {
        let mut out: Vec<ResolvedLibrary> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        for lib in &self.libraries {
            if !rules_allow(&lib.rules, env) {
                continue;
            }
            let maven = MavenName::parse(&lib.name)?;

            // Нативная библиотека для текущей ОС?
            let native_classifier = lib.natives.as_ref().and_then(|n| {
                n.get(&env.os_name).map(|tpl| {
                    tpl.replace("${arch}", env.arch_bits())
                        .replace("${arch64}", env.arch_bits())
                })
            });

            if let Some(classifier) = native_classifier {
                let artifact = lib
                    .downloads
                    .as_ref()
                    .and_then(|d| d.classifiers.get(&classifier))
                    .cloned();
                let mut nm = maven.clone();
                nm.classifier = Some(classifier.clone());
                if let Some(a) = artifact {
                    if a.url.is_empty() {
                        continue;
                    }
                    let rel = nm.to_path();
                    if !seen.insert(format!("native:{}", rel.display())) {
                        continue;
                    }
                    out.push(ResolvedLibrary {
                        name: lib.name.clone(),
                        path: paths.libraries().join(&rel),
                        relative: rel,
                        url: Some(a.url),
                        sha1: a.sha1,
                        size: a.size,
                        is_native: true,
                        exclude: lib.extract.clone().map(|e| e.exclude).unwrap_or_default(),
                    });
                }
                // Современные версии описывают нативы отдельными библиотеками,
                // поэтому отсутствие classifier — не ошибка.
                continue;
            }

            let artifact = lib.downloads.as_ref().and_then(|d| d.artifact.clone());
            let rel = maven.to_path();
            if !seen.insert(format!("lib:{}", rel.display())) {
                continue;
            }

            match artifact {
                Some(a) if !a.url.is_empty() => out.push(ResolvedLibrary {
                    name: lib.name.clone(),
                    path: paths.libraries().join(&rel),
                    relative: rel,
                    url: Some(a.url),
                    sha1: a.sha1,
                    size: a.size,
                    is_native: false,
                    exclude: vec![],
                }),
                _ => {
                    // Forge/NeoForge-подобные библиотеки: url задан в `url` + maven-имя.
                    if let Some(base) = &lib.url {
                        let rel = lib
                            .downloads
                            .as_ref()
                            .and_then(|d| d.artifact.as_ref())
                            .and_then(|x| x.path.clone())
                            .map(PathBuf::from)
                            .unwrap_or(rel);
                        let url = format!("{}/{}", base.trim_end_matches('/'), rel.display());
                        out.push(ResolvedLibrary {
                            name: lib.name.clone(),
                            path: paths.libraries().join(&rel),
                            relative: rel,
                            url: Some(url),
                            sha1: None,
                            size: None,
                            is_native: false,
                            exclude: vec![],
                        })
                    }
                }
            }
        }
        Ok(out)
    }

    /// Собирает classpath из библиотек и клиентского jar.
    pub fn classpath(&self, paths: &GamePaths, libs: &[ResolvedLibrary]) -> Result<String> {
        let mut entries: Vec<String> = libs
            .iter()
            .filter(|l| !l.is_native)
            .filter(|l| l.path.exists())
            .map(|l| l.path.display().to_string())
            .collect();
        let jar = paths.version_jar(&self.id)?;
        if jar.exists() {
            entries.push(jar.display().to_string());
        }
        if entries.is_empty() {
            return Err(NexusError::msg(
                "classpath пуст — сначала установите версию",
            ));
        }
        Ok(entries.join(":"))
    }
}

/// Слияние дочерней версии с родительской (`inheritsFrom`), как в официальном лаунчере:
/// дочерние библиотеки идут первыми и перекрывают одноимённые родительские.
pub fn merge_inherited(child: &VersionJson, parent: &VersionJson) -> VersionJson {
    let mut libs: Vec<Library> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for lib in child.libraries.iter().chain(parent.libraries.iter()) {
        let key = MavenName::parse(&lib.name)
            .map(|m| m.key())
            .unwrap_or_else(|_| lib.name.clone());
        if seen.insert(key) {
            libs.push(lib.clone());
        }
    }

    let arguments = match (&child.arguments, &parent.arguments) {
        (Some(c), Some(p)) => {
            let mut jvm = p.jvm.clone();
            jvm.extend(c.jvm.clone());
            let mut game = p.game.clone();
            game.extend(c.game.clone());
            Some(Arguments { game, jvm })
        }
        (Some(c), None) => Some(c.clone()),
        (None, Some(p)) => Some(p.clone()),
        (None, None) => None,
    };

    VersionJson {
        id: child.id.clone(),
        version_type: if child.version_type.is_empty() {
            parent.version_type.clone()
        } else {
            child.version_type.clone()
        },
        inherits_from: None,
        main_class: if child.main_class.is_empty() {
            parent.main_class.clone()
        } else {
            child.main_class.clone()
        },
        assets: child.assets.clone().or_else(|| parent.assets.clone()),
        asset_index: child.asset_index.clone().or_else(|| parent.asset_index.clone()),
        downloads: if child.downloads.client.is_some() {
            child.downloads.clone()
        } else {
            parent.downloads.clone()
        },
        java_version: child.java_version.clone().or_else(|| parent.java_version.clone()),
        libraries: libs,
        arguments,
        minecraft_arguments: child
            .minecraft_arguments
            .clone()
            .or_else(|| parent.minecraft_arguments.clone()),
        logging: child.logging.clone().or_else(|| parent.logging.clone()),
        release_time: child.release_time.clone().or_else(|| parent.release_time.clone()),
        time: child.time.clone().or_else(|| parent.time.clone()),
        compliance_level: child.compliance_level.or(parent.compliance_level),
    }
}

/// Подставляет `${переменные}` в аргумент.
pub fn substitute(arg: &str, vars: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(arg.len());
    let bytes: Vec<char> = arg.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '$' && i + 1 < bytes.len() && bytes[i + 1] == '{' {
            if let Some(end) = bytes[i + 2..].iter().position(|c| *c == '}') {
                let key: String = bytes[i + 2..i + 2 + end].iter().collect();
                if let Some(v) = vars.get(&key) {
                    out.push_str(v);
                }
                i = i + 2 + end + 1;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// Разворачивает список аргументов версии в плоский вектор с подстановками.
pub fn expand_arguments(
    entries: &[ArgumentEntry],
    env: &LaunchEnv,
    vars: &HashMap<String, String>,
) -> Vec<String> {
    let mut out = Vec::new();
    for entry in entries {
        match entry {
            ArgumentEntry::Simple(s) => out.push(substitute(s, vars)),
            ArgumentEntry::Conditional { rules, value } => {
                if rules_allow(rules, env) {
                    for v in value.iter() {
                        out.push(substitute(&v, vars));
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> LaunchEnv {
        LaunchEnv {
            os_name: "osx".into(),
            os_version: "14.4".into(),
            arch: "arm64".into(),
            features: HashMap::new(),
        }
    }

    #[test]
    fn maven_paths() {
        let m = MavenName::parse("org.lwjgl:lwjgl:3.3.3").unwrap();
        assert_eq!(
            m.to_path(),
            PathBuf::from("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar")
        );
        let m2 = MavenName::parse("org.lwjgl:lwjgl:3.3.3:natives-macos-arm64").unwrap();
        assert_eq!(
            m2.to_path(),
            PathBuf::from("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-macos-arm64.jar")
        );
        let m3 = MavenName::parse("net.minecraftforge:forge:1.20.1-47.2.0:universal@zip").unwrap();
        assert_eq!(m3.extension, "zip");
        assert!(MavenName::parse("../../etc/passwd").is_err());
    }

    #[test]
    fn rules_os_filtering() {
        let only_windows = vec![Rule {
            action: RuleAction::Allow,
            os: Some(OsRule {
                name: Some("windows".into()),
                ..Default::default()
            }),
            features: None,
        }];
        assert!(!rules_allow(&only_windows, &env()));
        assert!(rules_allow(&[], &env()));
    }

    #[test]
    fn features_filtering() {
        let mut features = HashMap::new();
        features.insert("has_custom_resolution".to_string(), true);
        let rule = vec![Rule {
            action: RuleAction::Allow,
            os: None,
            features: Some(features),
        }];
        assert!(!rules_allow(&rule, &env()));
        let mut e = env();
        e.feature("has_custom_resolution", true);
        assert!(rules_allow(&rule, &e));
    }

    #[test]
    fn substitutes_variables() {
        let mut vars = HashMap::new();
        vars.insert("auth_player_name".to_string(), "Steve".to_string());
        vars.insert("version_name".to_string(), "1.21.4".to_string());
        assert_eq!(
            substitute("--username ${auth_player_name} --version ${version_name}", &vars),
            "--username Steve --version 1.21.4"
        );
        // Незаполненная переменная не ломает строку
        assert_eq!(substitute("${unknown}", &vars), "");
    }

    #[test]
    fn expands_conditional_args() {
        let entries = vec![
            ArgumentEntry::Simple("--demo".into()),
            ArgumentEntry::Conditional {
                rules: vec![Rule {
                    action: RuleAction::Allow,
                    os: Some(OsRule {
                        name: Some("windows".into()),
                        ..Default::default()
                    }),
                    features: None,
                }],
                value: ArgValue::One("--win-only".into()),
            },
        ];
        let out = expand_arguments(&entries, &env(), &HashMap::new());
        assert_eq!(out, vec!["--demo".to_string()]);
    }

    #[test]
    fn inherits_merges_libraries_and_arguments() {
        let parent: VersionJson = serde_json::from_str(
            r#"{"id":"1.20.1","mainClass":"net.minecraft.client.main.Main",
                "libraries":[{"name":"com.a:b:1.0"},{"name":"com.c:d:2.0"}],
                "arguments":{"jvm":["-Dparent"],"game":["--parent"]},
                "assetIndex":{"id":"5"}}"#,
        )
        .unwrap();
        let child: VersionJson = serde_json::from_str(
            r#"{"id":"fabric-loader-0.15-1.20.1","inheritsFrom":"1.20.1",
                "mainClass":"net.fabricmc.loader.impl.launch.knot.KnotClient",
                "libraries":[{"name":"com.a:b:1.1"},{"name":"net.fabricmc:fabric-loader:0.15"}],
                "arguments":{"jvm":["-Dchild"],"game":["--child"]}}"#,
        )
        .unwrap();
        let merged = merge_inherited(&child, &parent);
        assert_eq!(merged.id, "fabric-loader-0.15-1.20.1");
        assert!(merged.main_class.contains("KnotClient"));
        // child перекрывает com.a:b, остаются com.c:d и fabric-loader
        let names: Vec<&str> = merged.libraries.iter().map(|l| l.name.as_str()).collect();
        assert!(names.contains(&"com.a:b:1.1"));
        assert!(!names.contains(&"com.a:b:1.0"));
        assert!(names.contains(&"com.c:d:2.0"));
        assert_eq!(merged.asset_index.unwrap().id, "5");
        let jvm = merged.arguments.unwrap().jvm;
        assert_eq!(jvm.len(), 2);
    }

    #[test]
    fn resolves_native_libraries_for_macos() {
        let v: VersionJson = serde_json::from_str(
            r#"{"id":"x","libraries":[
              {"name":"org.lwjgl:lwjgl:2.9.4",
               "natives":{"osx":"natives-macos"},
               "downloads":{"classifiers":{"natives-macos":{"url":"https://x/a.jar","sha1":"aa"}}}},
              {"name":"org.lwjgl:lwjgl:2.9.4",
               "rules":[{"action":"allow","os":{"name":"windows"}}]}
            ]}"#,
        )
        .unwrap();
        let paths = GamePaths::new("/tmp/nx");
        let libs = v.resolve_libraries(&paths, &env()).unwrap();
        assert_eq!(libs.len(), 1);
        assert!(libs[0].is_native);
        assert!(libs[0].path.ends_with("lwjgl-2.9.4-natives-macos.jar"));
    }
}
