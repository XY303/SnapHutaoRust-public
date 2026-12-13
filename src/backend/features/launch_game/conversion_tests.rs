use super::*;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn hash(bytes: &[u8]) -> String {
    hex::encode(Md5::digest(bytes))
}

fn asset(name: &str, data: &[u8], chunks: Vec<Chunk>) -> Asset {
    Asset {
        name: name.to_owned(),
        size: data.len() as u64,
        md5: hash(data),
        chunks,
        asset_type: 0,
    }
}

fn chunk(name: &str, data: &[u8], offset: u64) -> (Chunk, Vec<u8>) {
    let compressed = zstd::stream::encode_all(data, 0).unwrap();
    (
        Chunk {
            name: name.to_owned(),
            md5: hash(data),
            offset,
            size: data.len() as u64,
            compressed_size: compressed.len() as u64,
        },
        compressed,
    )
}

async fn chunk_server(payloads: HashMap<String, Vec<u8>>) -> (Download, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = requests.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            let request = String::from_utf8(request).unwrap();
            let path = request.split_whitespace().nth(1).unwrap();
            seen.lock().unwrap().push(path.to_owned());
            let (status, body) = payloads
                .get(path)
                .map_or(("404 Not Found", &[][..]), |data| {
                    ("200 OK", data.as_slice())
                });
            socket
                .write_all(
                    format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
            socket.write_all(body).await.unwrap();
        }
    });
    let download = serde_json::from_value(serde_json::json!({
        "url_prefix": format!("http://{addr}"), "url_suffix": ".zst"
    }))
    .unwrap();
    (download, requests)
}

#[tokio::test]
async fn diff_reuses_verified_local_chunks_and_writes_by_target_offset() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("original.bin"), b"sameold!").unwrap();
    let (old, _) = chunk("old", b"same", 0);
    let (local, compressed_same) = chunk("same", b"same", 3);
    let (remote, compressed_new) = chunk("new", b"new", 0);
    let (download, requests) = chunk_server(HashMap::from([
        ("/new.zst".to_owned(), compressed_new),
        ("/same.zst".to_owned(), compressed_same),
    ]))
    .await;
    let old = asset("original.bin", b"sameold!", vec![old]);
    let new = asset("new.bin", b"newsame", vec![local, remote]);
    let write = ResourceWrite {
        asset: &new,
        destination: "new.bin".into(),
        source: Some(("original.bin".into(), &old)),
    };
    let client = Client::builder().no_proxy().build().unwrap();
    let mut output = tempfile::tempfile().unwrap();
    assemble_file(
        &client,
        &download,
        root.path(),
        &write,
        &root.path().join("chunks"),
        &mut output,
        |_| {},
    )
    .await
    .unwrap();
    assert_eq!(*requests.lock().unwrap(), ["/new.zst"]);

    fs::write(root.path().join("original.bin"), b"BAD!old!").unwrap();
    let mut output = tempfile::tempfile().unwrap();
    assemble_file(
        &client,
        &download,
        root.path(),
        &write,
        &root.path().join("chunks"),
        &mut output,
        |_| {},
    )
    .await
    .unwrap();
    assert!(requests.lock().unwrap().iter().any(|r| r == "/same.zst"));
    output.rewind().unwrap();
    let mut data = Vec::new();
    output.read_to_end(&mut data).unwrap();
    assert_eq!(data, b"newsame");
}

#[test]
fn config_changes_only_target_values_and_preserves_other_sections() {
    let content = "\u{feff}[General]\r\nchannel=14\r\nsub_channel=0\r\nkeep=yes\r\ngame_version=1.0.0\r\n[Other]\r\ncps=keep\r\n";
    let ini = channel_ini(content, GameChannel::Oversea, Some("2.0.0"));
    let values = read_channel_ini(&ini);
    assert_eq!(values["channel"], "1");
    assert_eq!(values["cps"], "hoyoverse");
    assert_eq!(values["game_version"], "2.0.0");
    assert_eq!(values["keep"], "yes");
    assert!(ini.starts_with('\u{feff}'));
    assert!(ini.ends_with("[Other]\r\ncps=keep\r\n"));
    assert_eq!(channel_ini(&ini, GameChannel::Oversea, None), ini);
}

#[test]
fn plan_distinguishes_root_files_and_region_data_without_losing_parent_paths() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join(CHINA.data)).unwrap();
    fs::write(root.path().join(CHINA.data).join("same.bin"), b"same").unwrap();
    let empty_download = || serde_json::from_str(r#"{"url_prefix":""}"#).unwrap();
    let from = Build {
        tag: "same".into(),
        chunks: empty_download(),
        assets: vec![
            asset("YuanShen.exe", b"cn", vec![]),
            asset("YuanShen_Data/same.bin", b"same", vec![]),
            asset("Other/same.bin", b"other", vec![]),
            asset("YuanShen_Data/old.bin", b"old", vec![]),
        ],
    };
    let to = Build {
        tag: "same".into(),
        chunks: empty_download(),
        assets: vec![
            asset("GenshinImpact.exe", b"os", vec![]),
            asset("GenshinImpact_Data/same.bin", b"same", vec![]),
        ],
    };
    let plan = resource_plan(root.path(), &CHINA, &OVERSEA, &from, &to).unwrap();
    let removed: BTreeSet<_> = plan.removed.into_iter().map(|p| path_key(&p)).collect();
    assert_eq!(
        removed,
        BTreeSet::from([
            "yuanshen.exe".to_owned(),
            "other/same.bin".to_owned(),
            "genshinimpact_data/old.bin".to_owned(),
        ])
    );
    assert_eq!(plan.writes.len(), 1);
    assert_eq!(plan.writes[0].destination, Path::new(OVERSEA.exe));
}

#[tokio::test]
#[ignore = "requires live HoyoPlay endpoints"]
async fn live_hoyoplay_metadata_chunk_and_bilibili_sdk() {
    let cache = tempfile::tempdir().unwrap();
    let sdk_dir = tempfile::tempdir().unwrap();
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .unwrap();
    let (cn, overseas, official, bili, global) = tokio::try_join!(
        api::game_build(&client, &CHINA, None, cache.path()),
        api::game_build(&client, &OVERSEA, None, cache.path()),
        api::channel_resources(&client, GameChannel::Official),
        api::channel_resources(&client, GameChannel::Bilibili),
        api::channel_resources(&client, GameChannel::Oversea),
    )
    .unwrap();
    for (region, build, channel) in [(&CHINA, cn, official), (&OVERSEA, overseas, global)] {
        let indexed = index_assets(region, &build).unwrap();
        assert!(indexed.contains_key(&(false, region.exe.to_ascii_lowercase())));
        assert!(!channel.deprecated.is_empty());
        let file_keys: BTreeSet<_> = indexed.values().map(|(p, _)| path_key(p)).collect();
        eprintln!(
            "{} game files: {}; declared deprecated paths also present in game manifest: {:?}",
            region.exe,
            indexed.len(),
            channel
                .deprecated
                .iter()
                .map(|name| path_key(Path::new(name)))
                .filter(|p| file_keys.contains(p))
                .collect::<Vec<_>>()
        );
        for (_, asset) in indexed.values() {
            ordered_chunks(asset).unwrap();
        }
        let small = build
            .assets
            .iter()
            .flat_map(|asset| &asset.chunks)
            .find(|chunk| chunk.size > 0 && chunk.size <= 8192)
            .unwrap();
        download_chunk(&client, &build.chunks, small).await.unwrap();
    }
    let files = stage_sdk(
        &client,
        &bili.sdk.unwrap(),
        &cache.path().join("sdk"),
        sdk_dir.path(),
        |_| {},
    )
    .await
    .unwrap();
    assert!(
        files
            .iter()
            .any(|file| path_key(file) == "yuanshen_data/plugins/pcgamesdk.dll")
    );
}

#[tokio::test]
async fn cross_region_round_trip_installs_only_needed_chunks_without_backups() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    fs::create_dir(root.join(CHINA.data)).unwrap();
    fs::create_dir(root.join(OVERSEA.data)).unwrap();
    fs::write(root.join(OVERSEA.data).join("stale.bin"), b"stale target").unwrap();
    fs::write(root.join(CHINA.exe), b"cn-exe").unwrap();
    fs::write(root.join(CHINA.data).join("shared.bin"), b"shared").unwrap();
    fs::write(root.join(CHINA.data).join("diff.bin"), b"same-cn").unwrap();
    fs::write(root.join("retired.sys"), b"deprecated").unwrap();
    let ini = "[General]\nchannel=1\nsub_channel=1\ncps=mihoyo\ngame_version=1.0.0\n";
    fs::write(root.join("config.ini"), ini).unwrap();

    let (exe, exe_body) = chunk("global-exe", b"global-exe", 0);
    let (patch, patch_body) = chunk("global-suffix", b"-global", 4);
    let (local, _) = chunk("local-only", b"same", 0);
    let (cn_exe, cn_exe_body) = chunk("cn-exe", b"cn-exe", 0);
    let (cn_patch, cn_patch_body) = chunk("cn-suffix", b"-cn", 4);
    let (target_download, requests) = chunk_server(HashMap::from([
        ("/global-exe.zst".to_owned(), exe_body),
        ("/global-suffix.zst".to_owned(), patch_body),
    ]))
    .await;
    let (source_download, source_requests) = chunk_server(HashMap::from([
        ("/cn-exe.zst".to_owned(), cn_exe_body),
        ("/cn-suffix.zst".to_owned(), cn_patch_body),
    ]))
    .await;
    let source = Build {
        tag: "1.0.0".into(),
        chunks: source_download,
        assets: vec![
            asset(CHINA.exe, b"cn-exe", vec![cn_exe]),
            asset("YuanShen_Data/shared.bin", b"shared", vec![]),
            asset(
                "YuanShen_Data/diff.bin",
                b"same-cn",
                vec![local.clone(), cn_patch],
            ),
        ],
    };
    let target = Build {
        tag: "2.0.0".into(),
        chunks: target_download,
        assets: vec![
            asset(OVERSEA.exe, b"global-exe", vec![exe]),
            asset("GenshinImpact_Data/shared.bin", b"shared", vec![]),
            asset(
                "GenshinImpact_Data/diff.bin",
                b"same-global",
                vec![patch, local],
            ),
        ],
    };
    let builds = (source, target);
    let client = Client::builder().no_proxy().build().unwrap();
    let files = ConversionFiles::open(root).unwrap();
    let resources = || api::ChannelResources {
        sdk: None,
        deprecated: vec!["retired.sys".into()],
    };
    let stopped = || Ok(());
    let events = Mutex::new(Vec::new());
    apply_conversion(
        &client,
        &files,
        &CHINA,
        GameChannel::Oversea,
        ini,
        resources(),
        Some(&builds),
        &|event| events.lock().unwrap().push(event),
        stopped,
    )
    .await
    .unwrap();
    let events = events.into_inner().unwrap();
    let started_before_first_completion: BTreeSet<_> = events
        .iter()
        .filter(|event| event.phase == "resources")
        .take_while(|event| event.completed == 0)
        .flat_map(|event| &event.items)
        .filter(|item| matches!(item.status, Running))
        .map(|item| &item.id)
        .collect();
    assert_eq!(started_before_first_completion.len(), 2);

    let rows: Vec<_> = events
        .iter()
        .filter(|event| event.phase == "resources")
        .flat_map(|event| &event.items)
        .filter(|item| item.id == "prepareFile:GenshinImpact_Data/diff.bin")
        .collect();
    assert_eq!(
        serde_json::to_value(rows[0]).unwrap(),
        serde_json::json!({
            "id": "prepareFile:GenshinImpact_Data/diff.bin",
            "operation": "prepareFile",
            "path": "GenshinImpact_Data/diff.bin",
            "status": "pending",
            "progress": { "completed": 0, "total": 11, "unit": "bytes" }
        })
    );
    assert!(matches!(rows[1].status, Running));
    assert!(rows[1].progress.is_none());
    assert!(rows.iter().any(|row| {
        matches!(row.status, Running)
            && row
                .progress
                .is_some_and(|p| p.completed == 11 && p.total == 11)
    }));
    assert!(matches!(rows.last().unwrap().status, Completed));
    let last = events.last().unwrap();
    assert_eq!(last.phase, "install");
    assert_eq!(last.completed, last.total);
    assert_eq!(last.items[0].id, "verifyInstallation");
    assert!(matches!(last.items[0].status, Completed));
    assert!(!root.join(CHINA.exe).exists());
    assert!(!root.join(CHINA.data).exists());
    assert!(!root.join("retired.sys").exists());
    assert!(!root.join(OVERSEA.data).join("stale.bin").exists());
    assert!(!files.work.join("backups").exists());
    assert_eq!(fs::read(root.join(OVERSEA.exe)).unwrap(), b"global-exe");
    assert_eq!(
        fs::read(root.join(OVERSEA.data).join("shared.bin")).unwrap(),
        b"shared"
    );
    assert_eq!(
        fs::read(root.join(OVERSEA.data).join("diff.bin")).unwrap(),
        b"same-global"
    );
    let config = fs::read_to_string(root.join("config.ini")).unwrap();
    assert_eq!(read_channel_ini(&config)["game_version"], "2.0.0");
    let mut seen = requests.lock().unwrap().clone();
    seen.sort();
    assert_eq!(seen, ["/global-exe.zst", "/global-suffix.zst"]);

    let reversed = (builds.1, builds.0);
    apply_conversion(
        &client,
        &files,
        &OVERSEA,
        GameChannel::Official,
        &config,
        resources(),
        Some(&reversed),
        &|_| {},
        stopped,
    )
    .await
    .unwrap();
    assert_eq!(fs::read(root.join(CHINA.exe)).unwrap(), b"cn-exe");
    assert_eq!(
        fs::read(root.join(CHINA.data).join("diff.bin")).unwrap(),
        b"same-cn"
    );
    let mut seen = source_requests.lock().unwrap().clone();
    seen.sort();
    assert_eq!(seen, ["/cn-exe.zst", "/cn-suffix.zst"]);
    assert!(!files.work.join("backups").exists());
    assert!(fs::read_dir(&files.work).unwrap().all(|entry| {
        !entry.unwrap().file_name().to_string_lossy().starts_with("preparing-")
    }));
}

#[tokio::test]
async fn channel_only_installs_bilibili_sdk_and_switches_back_without_main_manifest() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    fs::create_dir(root.join(CHINA.data)).unwrap();
    fs::write(root.join(CHINA.exe), b"cn-exe").unwrap();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "YuanShen_Data/Plugins/PCGameSDK.dll",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(b"bilibili sdk").unwrap();
    let sdk_bytes = zip.finish().unwrap().into_inner();
    let size = sdk_bytes.len().to_string();
    let md5 = hash(&sdk_bytes);
    let (download, requests) =
        chunk_server(HashMap::from([("/sdk.zst".to_owned(), sdk_bytes)])).await;
    let sdk = SdkPackage {
        version: "5.0.0".into(),
        version_file: "sdk_pkg_version".into(),
        url: download.url("sdk").unwrap(),
        size,
        md5,
    };
    let ini = "[General]\nchannel=1\nsub_channel=1\ncps=mihoyo\ngame_version=1.0.0\n";
    fs::write(root.join("config.ini"), ini).unwrap();
    let client = Client::builder().no_proxy().build().unwrap();
    let files = ConversionFiles::open(root).unwrap();
    let installed = GameInstallation {
        path: root.join(CHINA.exe).display().to_string(),
        version: Some("1.0.0".into()),
        channel: GameChannel::Official,
        is_oversea: false,
    };
    assert!(
        !convert(
            &client,
            root,
            &files,
            &installed,
            GameChannel::Official,
            &|_| {},
            || Ok(())
        )
        .await
        .unwrap()
    );

    apply_conversion(
        &client,
        &files,
        &CHINA,
        GameChannel::Bilibili,
        ini,
        api::ChannelResources {
            sdk: Some(sdk),
            deprecated: Vec::new(),
        },
        None,
        &|_| {},
        || Ok(()),
    )
    .await
    .unwrap();
    let sdk_path = root.join("YuanShen_Data/Plugins/PCGameSDK.dll");
    assert_eq!(fs::read(&sdk_path).unwrap(), b"bilibili sdk");
    assert_eq!(*requests.lock().unwrap(), ["/sdk.zst"]);
    let config = fs::read_to_string(root.join("config.ini")).unwrap();
    assert_eq!(read_channel_ini(&config)["cps"], "bilibili");
    assert_eq!(read_channel_ini(&config)["game_version"], "1.0.0");

    apply_conversion(
        &client,
        &files,
        &CHINA,
        GameChannel::Official,
        &config,
        api::ChannelResources {
            sdk: None,
            deprecated: Vec::new(),
        },
        None,
        &|_| {},
        || Ok(()),
    )
    .await
    .unwrap();
    assert!(!sdk_path.exists());
    assert_eq!(fs::read(root.join(CHINA.exe)).unwrap(), b"cn-exe");
    assert_eq!(
        read_channel_ini(&fs::read_to_string(root.join("config.ini")).unwrap())["cps"],
        "mihoyo"
    );
}

#[tokio::test]
async fn invalid_sdk_download_preserves_existing_channel_and_files() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let sdk_path = Path::new("YuanShen_Data/Plugins/PCGameSDK.dll");
    fs::create_dir_all(root.join(sdk_path.parent().unwrap())).unwrap();
    fs::write(root.join(sdk_path), b"previous sdk").unwrap();
    fs::write(root.join(CHINA.exe), b"cn-exe").unwrap();
    fs::write(root.join("obsolete.dll"), b"old").unwrap();
    let ini = "[General]\nchannel=1\nsub_channel=1\ncps=mihoyo\n";
    fs::write(root.join("config.ini"), ini).unwrap();

    let (download, _) =
        chunk_server(HashMap::from([("/sdk.zst".to_owned(), b"broken".to_vec())])).await;
    let sdk = SdkPackage {
        version: "5.0.0".into(),
        version_file: "sdk_pkg_version".into(),
        url: download.url("sdk").unwrap(),
        size: "6".into(),
        md5: hash(b"actual"),
    };
    let client = Client::builder().no_proxy().build().unwrap();
    let files = ConversionFiles::open(root).unwrap();
    let error = apply_conversion(
        &client,
        &files,
        &CHINA,
        GameChannel::Bilibili,
        ini,
        api::ChannelResources {
            sdk: Some(sdk),
            deprecated: vec!["obsolete.dll".into()],
        },
        None,
        &|_| {},
        || Ok(()),
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("MD5"));
    assert_eq!(fs::read(root.join(sdk_path)).unwrap(), b"previous sdk");
    assert_eq!(fs::read(root.join("obsolete.dll")).unwrap(), b"old");
    assert_eq!(fs::read_to_string(root.join("config.ini")).unwrap(), ini);
    assert!(!ConversionFiles::pending(root).unwrap());
}

#[test]
fn cached_restore_skips_corrupt_same_size_backup_and_preserves_valid_copy() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let stale = PathBuf::from("first");
    let valid = PathBuf::from("second");
    let relative = Path::new("global-metadata.dat");
    for (directory, bytes) in [(&stale, b"bad"), (&valid, b"new")] {
        fs::create_dir(root.join(directory)).unwrap();
        fs::write(root.join(directory).join(relative), bytes).unwrap();
    }
    let stage = root.join("staged");
    let target = asset("global-metadata.dat", b"new", vec![]);
    assert!(
        prepare_cached_file(
            root,
            &[stale, valid.clone()],
            relative,
            &stage,
            root,
            &target
        )
        .unwrap()
    );
    assert_eq!(fs::read(&stage).unwrap(), b"new");
    assert_eq!(fs::read(root.join(valid).join(relative)).unwrap(), b"new");
}

#[tokio::test]
async fn sdk_cache_reuses_same_package_and_downloads_on_checksum_change_or_corruption() {
    fn archive(marker: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("sdk_pkg_version", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(marker).unwrap();
        zip.start_file(
            "YuanShen_Data/Plugins/PCGameSDK.dll",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(b"sdk").unwrap();
        zip.finish().unwrap().into_inner()
    }

    let old = archive(b"old marker");
    let latest = archive(b"new marker");
    let (download, requests) = chunk_server(HashMap::from([
        ("/old.zst".to_owned(), old.clone()),
        ("/latest.zst".to_owned(), latest.clone()),
    ]))
    .await;
    let package = |name: &str, data: &[u8]| SdkPackage {
        version: "same-version".into(),
        version_file: "sdk_pkg_version".into(),
        url: download.url(name).unwrap(),
        md5: hash(data),
        size: data.len().to_string(),
    };
    let old = package("old", &old);
    let latest = package("latest", &latest);
    let cache = tempfile::tempdir().unwrap();
    let install = tempfile::tempdir().unwrap();
    let client = Client::builder().no_proxy().build().unwrap();

    stage_sdk(&client, &old, cache.path(), install.path(), |_| {})
        .await
        .unwrap();
    stage_sdk(&client, &old, cache.path(), install.path(), |_| {})
        .await
        .unwrap();
    assert_eq!(*requests.lock().unwrap(), ["/old.zst"]);
    assert!(
        installed_sdk_matches(
            install.path(),
            &old,
            verified_sdk_cache(cache.path(), &old).unwrap().unwrap()
        )
        .unwrap()
    );

    stage_sdk(&client, &latest, cache.path(), install.path(), |_| {})
        .await
        .unwrap();
    assert_eq!(*requests.lock().unwrap(), ["/old.zst", "/latest.zst"]);
    assert!(
        !installed_sdk_matches(
            install.path(),
            &old,
            verified_sdk_cache(cache.path(), &old).unwrap().unwrap()
        )
        .unwrap()
    );
    assert!(
        installed_sdk_matches(
            install.path(),
            &latest,
            verified_sdk_cache(cache.path(), &latest).unwrap().unwrap()
        )
        .unwrap()
    );
    let (entry, size) = sdk_cache_entry(cache.path(), &latest).unwrap();
    fs::write(entry, vec![0; size as usize]).unwrap();
    stage_sdk(&client, &latest, cache.path(), install.path(), |_| {})
        .await
        .unwrap();
    assert_eq!(
        *requests.lock().unwrap(),
        ["/old.zst", "/latest.zst", "/latest.zst"]
    );

    fs::remove_file(install.path().join("YuanShen_Data/Plugins/PCGameSDK.dll")).unwrap();
    assert!(
        !installed_sdk_matches(
            install.path(),
            &latest,
            verified_sdk_cache(cache.path(), &latest).unwrap().unwrap()
        )
        .unwrap()
    );
}
