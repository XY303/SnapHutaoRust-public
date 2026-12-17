use super::super::tests::{asset, chunk, chunk_server};
use super::*;

fn request(root: &Path, kind: Kind) -> Request {
    Request {
        directory: root.into(),
        kind,
        channel: GameChannel::Official,
        languages: vec!["zh-cn".into()],
    }
}

#[test]
fn install_rejects_occupied_paths_and_update_keeps_installed_audio() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let mut req = request(root, Kind::Install);
    assert_eq!(req.validate().unwrap(), None);
    fs::write(root.join("user.txt"), "keep").unwrap();
    assert!(req.validate().is_err());
    fs::write(root.join(CHINA.exe), "old").unwrap();
    fs::write(
        root.join("config.ini"),
        "[General]
game_version=1.0.0
",
    )
    .unwrap();
    fs::write(root.join(AUDIO[2].1), "").unwrap();
    let mut req = request(root, Kind::Update);
    assert_eq!(req.validate().unwrap().as_deref(), Some("1.0.0"));
    assert_eq!(req.languages, ["ja-jp", "zh-cn"]);
    req.channel = GameChannel::Bilibili;
    assert!(req.validate().is_err());
    req.languages = vec!["../".into()];
    assert!(req.validate().is_err());
}

#[cfg(windows)]
#[tokio::test]
async fn install_then_predownload_and_apply_verified_delta() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let (base, base_raw) = chunk("base", b"base", 0);
    let (delta, delta_raw) = chunk("diff", b"patch", 4);
    let (download, requests) = chunk_server(HashMap::from([
        ("/base.zst".into(), base_raw),
        ("/diff.zst".into(), delta_raw),
    ]))
    .await;
    let build = |tag: &str, assets| Build {
        chunks: download.clone(),
        tag: tag.into(),
        assets,
    };
    let client = Client::new(&Default::default()).unwrap();
    let files = ConversionFiles::open(root).unwrap();
    let first = (
        build("", vec![]),
        build("1.0.0", vec![asset(CHINA.exe, b"base", vec![base.clone()])]),
    );
    let resources = || api::ChannelResources {
        sdk: None,
        deprecated: vec![],
    };
    let plan = plan_files(root, Kind::Install, &CHINA, &first)
        .await
        .unwrap()
        .0;
    assert!(plan.download_bytes > 0 && plan.install_bytes == 4);
    apply_conversion(
        &client,
        &files,
        root,
        &CHINA,
        GameChannel::Official,
        "",
        resources(),
        Some(&first),
        &|_| {},
        || request(root, Kind::Install).validate().map(|_| ()),
    )
    .await
    .unwrap();
    let config = fs::read_to_string(root.join("config.ini")).unwrap();
    assert_eq!(read_channel_ini(&config)["game_version"], "1.0.0");
    let upgrade = (
        first.1,
        build(
            "2.0.0",
            vec![asset(CHINA.exe, b"basepatch", vec![base, delta])],
        ),
    );
    let check = || plan_files(root, Kind::Predownload, &CHINA, &upgrade);
    let (plan, missing) = check().await.unwrap();
    assert!(!plan.finished);
    assert_eq!(missing.len(), 1);
    let cached = chunk_path(&missing[0].cache, missing[0].chunk).unwrap();
    predownload(&client, &download, missing, plan.download_bytes, &|_| {})
        .await
        .unwrap();
    assert!(check().await.unwrap().0.finished);
    assert_eq!(fs::read(root.join(CHINA.exe)).unwrap(), b"base");
    assert_eq!(fs::read_to_string(root.join("config.ini")).unwrap(), config);
    fs::write(&cached, b"wrong").unwrap();
    let (retry, missing) = check().await.unwrap();
    assert!(!retry.finished);
    predownload(&client, &download, missing, retry.download_bytes, &|_| {})
        .await
        .unwrap();
    assert_eq!(
        plan_files(root, Kind::Update, &CHINA, &upgrade)
            .await
            .unwrap()
            .0
            .download_bytes,
        0
    );
    apply_conversion(
        &client,
        &files,
        root,
        &CHINA,
        GameChannel::Official,
        &config,
        resources(),
        Some(&upgrade),
        &|_| {},
        || Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(fs::read(root.join(CHINA.exe)).unwrap(), b"basepatch");
    assert_eq!(
        request(root, Kind::Update).validate().unwrap().as_deref(),
        Some("2.0.0")
    );
    assert_eq!(
        *requests.lock().unwrap(),
        ["/base.zst", "/diff.zst", "/diff.zst"]
    );
    drop(files);
    assert!(!root.join(STAGE).exists());
    assert!(!root.join(".snap-hutao-conversion").exists());
}

#[tokio::test]
#[ignore = "requires live HoyoPlay endpoints and an active predownload"]
async fn live_predownload_manifests() {
    let cache = tempfile::tempdir().unwrap();
    let client = Client::new(&Default::default()).unwrap();
    for region in [&CHINA, &OVERSEA] {
        let build =
            api::package_build(&client, region, None, cache.path(), true, &["zh-cn".into()])
                .await
                .unwrap();
        eprintln!(
            "{} predownload {}: {} assets",
            region.exe,
            build.tag,
            build.assets.len()
        );
        let index = index_assets(region, &build).unwrap();
        assert!(index.contains_key(&(false, region.exe.to_ascii_lowercase())));
        for (_, asset) in index.values() {
            ordered_chunks(asset).unwrap();
        }
    }
}

#[tokio::test]
async fn cancel_releases_lock_and_preserves_verified_chunks_for_resume() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let (chunk, raw) = chunk("partial", b"valid", 0);
    let (download, requests) = chunk_server(HashMap::from([("/partial.zst".into(), raw)])).await;
    let client = Client::new(&Default::default()).unwrap();
    let cancel = tokio::sync::Notify::new();
    let cache = root.join(STAGE).join("partial.chunks");
    let result = cancellable(&cancel, async {
        let _lock = ConversionFiles::open(root)?;
        fs::create_dir_all(&cache)?;
        cached_chunk(&client, &download, &chunk, &cache).await?;
        cancel.notify_waiters();
        std::future::pending::<AppResult<()>>().await
    })
    .await;
    assert!(result.unwrap_err().to_string().contains("已取消"));
    let _lock = ConversionFiles::open(root).unwrap();
    let data = cancellable(&cancel, cached_chunk(&client, &download, &chunk, &cache))
        .await
        .unwrap();
    assert_eq!(data, b"valid");
    assert_eq!(*requests.lock().unwrap(), ["/partial.zst"]);
}
