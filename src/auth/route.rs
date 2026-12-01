//! Pick a credential from the team keys a command mentions. The cache holds only
//! workspace url keys and team keys, never credentials.
use super::{Credential, load_config, resolve};
use crate::{
    api::ApiClient,
    error::{AppError, Result},
    service::Service,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Default, Serialize, Deserialize)]
struct TeamCache {
    /// Workspace url key that LINEAR_API_KEY belonged to when last checked.
    env: Option<String>,
    #[serde(default)]
    workspaces: BTreeMap<String, BTreeSet<String>>,
}

fn cache_path() -> Option<PathBuf> {
    let root = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(root.join("lnr/teams.json"))
}

fn load() -> TeamCache {
    cache_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(cache: &TeamCache) {
    let Some(path) = cache_path() else { return };
    let Some(dir) = path.parent() else { return };
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        std::io::Write::write_all(&mut file, &serde_json::to_vec(cache)?)?;
        file.persist(&path)?;
        Ok(())
    };
    let _ = write();
}

/// Record a workspace's team keys; `env` marks it as the LINEAR_API_KEY workspace.
pub fn remember(url_key: &str, keys: Option<Vec<String>>, env: bool) {
    let mut cache = load();
    if env {
        cache.env = Some(url_key.into());
    }
    if let Some(keys) = keys {
        let known = cache.workspaces.entry(url_key.into()).or_default();
        known.extend(keys.into_iter().map(|k| k.to_ascii_uppercase()));
    }
    save(&cache);
}

/// Url key of the workspace a command's credential belongs to, when known locally.
pub fn workspace_of(selected: Option<&str>) -> Option<String> {
    match selected {
        Some(ws) => Some(ws.into()),
        None if std::env::var_os("LINEAR_API_KEY").is_some() => load().env,
        None => load_config().ok()?.effective_default().map(str::to_owned),
    }
}

async fn probe(credential: Credential) -> Option<(String, BTreeSet<String>)> {
    let service = Service::new(ApiClient::new(credential).ok()?);
    let (url_key, teams) = service.all_teams().await.ok()?;
    let keys = teams
        .iter()
        .filter_map(|t| t["key"].as_str())
        .map(str::to_ascii_uppercase)
        .collect();
    Some((url_key?, keys))
}

/// Choose the stored workspace that owns the given team keys. `None` keeps the
/// default credential: LINEAR_API_KEY when set, else the configured default.
pub async fn workspace_for(prefixes: &[String]) -> Result<Option<String>> {
    let env_key = std::env::var("LINEAR_API_KEY").ok();
    let config = load_config()?;
    if prefixes.is_empty() || config.workspaces.len() + usize::from(env_key.is_some()) < 2 {
        return Ok(None);
    }
    let mut cache = load();
    let candidates = |cache: &TeamCache| -> Vec<String> {
        let mut all = config.workspaces.clone();
        if env_key.is_some()
            && let Some(env) = &cache.env
            && !all.contains(env)
        {
            all.push(env.clone());
        }
        all
    };
    let owners = |cache: &TeamCache, prefix: &str| -> Vec<String> {
        candidates(cache)
            .into_iter()
            .filter(|ws| cache.workspaces.get(ws).is_some_and(|k| k.contains(prefix)))
            .collect()
    };
    let complete = (env_key.is_none() || cache.env.is_some())
        && candidates(&cache)
            .iter()
            .all(|ws| cache.workspaces.contains_key(ws))
        && prefixes.iter().all(|p| !owners(&cache, p).is_empty());
    if !complete {
        if let Some(key) = &env_key
            && let Ok(credential) = Credential::new(key.clone())
            && let Some((url_key, keys)) = probe(credential).await
        {
            cache.env = Some(url_key.clone());
            cache.workspaces.insert(url_key, keys);
        }
        for ws in &config.workspaces {
            if let Ok(credential) = resolve(Some(ws)).await
                && let Some((_, keys)) = probe(credential).await
            {
                cache.workspaces.insert(ws.clone(), keys);
            }
        }
        save(&cache);
    }
    let mut chosen = BTreeSet::new();
    for prefix in prefixes {
        let owners = owners(&cache, prefix);
        if owners.len() > 1 {
            return Err(AppError::input(format!(
                "Team {prefix} exists in workspaces {}; choose one with --workspace SLUG",
                owners.join(", ")
            )));
        }
        chosen.extend(owners);
    }
    if chosen.len() > 1 {
        return Err(AppError::input(format!(
            "Team keys {} span workspaces {}; choose one with --workspace SLUG",
            prefixes.join(", "),
            chosen.into_iter().collect::<Vec<_>>().join(", ")
        )));
    }
    Ok(chosen
        .pop_first()
        .filter(|ws| env_key.is_none() || cache.env.as_ref() != Some(ws)))
}
