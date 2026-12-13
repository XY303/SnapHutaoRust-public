use super::*;

#[test]
fn failed_commit_restores_executable_config_and_directory() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    fs::create_dir(root.join("YuanShen_Data")).unwrap();
    fs::write(root.join("YuanShen_Data/data.bin"), b"original data").unwrap();
    fs::write(root.join("YuanShen.exe"), b"original exe").unwrap();
    fs::write(root.join("config.ini"), b"original config").unwrap();
    let files = ConversionFiles::open(root).unwrap();
    fs::write(files.work.join("new.exe"), b"new exe").unwrap();
    let result = files.commit(|transaction| {
        transaction.move_path(Path::new("YuanShen_Data"), Path::new("GenshinImpact_Data"))?;
        transaction.backup(
            Path::new("YuanShen.exe"),
            Path::new(".snap-hutao-conversion/backup"),
        )?;
        transaction.move_path(
            Path::new(".snap-hutao-conversion/new.exe"),
            Path::new("GenshinImpact.exe"),
        )?;
        transaction.backup(
            Path::new("config.ini"),
            Path::new(".snap-hutao-conversion/backup"),
        )?;
        transaction.move_path(Path::new("missing.ini"), Path::new("config.ini"))
    });
    assert!(result.is_err());
    assert!(!ConversionFiles::pending(root).unwrap());
    assert!(!root.join("GenshinImpact.exe").exists());
    assert!(!root.join("GenshinImpact_Data").exists());
    assert_eq!(
        fs::read(root.join("YuanShen.exe")).unwrap(),
        b"original exe"
    );
    assert_eq!(
        fs::read(root.join("config.ini")).unwrap(),
        b"original config"
    );
    assert_eq!(
        fs::read(root.join("YuanShen_Data/data.bin")).unwrap(),
        b"original data"
    );
    assert_eq!(fs::read(files.work.join("new.exe")).unwrap(), b"new exe");
}

#[test]
fn restart_recovers_moves_even_with_a_torn_final_record() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    fs::write(root.join("config.ini"), b"old").unwrap();
    {
        let files = ConversionFiles::open(root).unwrap();
        let mut journal = File::create(&files.journal).unwrap();
        let mut transaction = Transaction {
            root,
            journal: &mut journal,
        };
        transaction
            .backup(
                Path::new("config.ini"),
                Path::new(".snap-hutao-conversion/backup"),
            )
            .unwrap();
        journal.write_all(b"{").unwrap();
        journal.sync_all().unwrap();
        assert!(ConversionFiles::open(root).is_err());
    }
    let _files = ConversionFiles::open(root).unwrap();
    assert_eq!(fs::read(root.join("config.ini")).unwrap(), b"old");
    assert!(!ConversionFiles::pending(root).unwrap());
}

#[test]
fn rejects_unsafe_windows_and_archive_paths() {
    for name in [
        "../test",
        "/test",
        "sub\\..\\test",
        "D:abc",
        "fork:abc",
        "con.dll",
        "COM¹.txt",
        "sub/folder. /test",
        ".snap-hutao-conversion/lock",
    ] {
        assert!(game_path(name).is_err(), "{name}");
    }
    assert!(game_path("YuanShen_Data/Plugins/PCGameSDK.dll").is_ok());
}
