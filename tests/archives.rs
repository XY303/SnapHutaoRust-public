//! Exercise the same service methods as the native archive screen against isolated SQLite files.
use snap_hutao_lib::backend::{
    core::{CoreContext, paths::AppPaths},
    features::Services,
};
use std::path::Path;
fn profile(dir: &Path, seed: Option<&Path>) -> Services {
    let paths = AppPaths::resolve(Some(dir.to_owned())).unwrap();
    if let Some(seed) = seed {
        assert!(!paths.database_file.exists());
        std::fs::copy(seed, &paths.database_file).unwrap();
    }
    let (tx, _) = async_channel::unbounded();
    Services::new(CoreContext::new(paths, tx).unwrap())
}
async fn verify_roundtrip(root: &Path, api: &Services) {
    let before = api.gacha_log.list_archives().await.unwrap();
    assert!(!before.is_empty());
    let uids = before.iter().map(|a| a.uid.clone()).collect::<Vec<_>>();
    let file = root.join("export.json");
    let name = file.display().to_string();
    api.gacha_log
        .export_uigf(uids.clone(), name.clone())
        .await
        .unwrap();
    let data = std::fs::read(&file).unwrap();
    assert!(
        api.gacha_log
            .export_uigf(vec![], name.clone())
            .await
            .is_err()
    );
    assert_eq!(std::fs::read(&file).unwrap(), data);
    let target = profile(&root.join("restored"), None);
    for _ in 0..2 {
        target.gacha_log.import_uigf(name.clone()).await.unwrap();
    }
    assert_eq!(
        target.gacha_log.list_archives().await.unwrap().len(),
        uids.len()
    );
    let mut count = 0;
    for uid in uids {
        let old = api.gacha_log.list_items(uid.clone(), None).await.unwrap();
        let restored = target
            .gacha_log
            .list_items(uid.clone(), None)
            .await
            .unwrap();
        assert_eq!(old.len(), restored.len());
        for (x, y) in old.iter().zip(&restored) {
            assert!(
                x.id == y.id
                    && x.time == y.time
                    && x.name == y.name
                    && x.item_type == y.item_type
                    && x.item_id == y.item_id
                    && x.rank == y.rank
                    && x.gacha_type == y.gacha_type
                    && x.query_type == y.query_type
                    && x.pity == y.pity
            );
        }
        let stats = target.gacha_log.get_statistics(uid).await.unwrap();
        assert_eq!(stats.total_count as usize, old.len());
        count += old.len();
    }
    println!("Verified {} archives and {count} entries", before.len());
}
#[tokio::test]
async fn import_export_is_idempotent_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let api = profile(&root.join("source"), None);
    let seed = root.join("uigf3.json");
    let doc = serde_json::json!({"info":{"uid":"100000001","version":"v3.0"},"list":[
        {"id":"90000000000000001","name":"测试角色","gacha_type":"301","item_id":"101","item_type":"角色","rank_type":"5","time":"2026-12-01 00:00:00"},
        {"id":"90000000000000002","name":"测试武器","gacha_type":"302","item_id":"201","item_type":"武器","rank_type":"4","time":"2026-12-01 00:01:00"}
    ]});
    std::fs::write(&seed, serde_json::to_vec(&doc).unwrap()).unwrap();
    api.gacha_log
        .import_uigf(seed.display().to_string())
        .await
        .unwrap();
    verify_roundtrip(root, &api).await;
}
#[tokio::test]
#[ignore = "requires a standalone SQLite backup containing only gacha data"]
async fn verify_gacha_backup() {
    let file = std::env::var_os("HUTAO_GACHA_BACKUP").expect("HUTAO_GACHA_BACKUP");
    let dir = tempfile::tempdir().unwrap();
    let api = profile(&dir.path().join("snapshot"), Some(Path::new(&file)));
    verify_roundtrip(dir.path(), &api).await;
}
