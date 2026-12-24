//! A package's release: one zip the client and server install and read in place.
//!
//! It holds the package's manifest (`package.json`) with what it holds added, its records and
//! every asset's metadata in `records.sqlite` (release_db.rs), and the rest of its files at their
//! paths in the source: each Land's ground, placements and caves, and each asset's file. The same
//! source always makes the same bytes: files in order of path, each with the same date and
//! permissions, deflated alike. Its hash is the zip's SHA-256, and it's named for it.

use std::io::{Cursor, Write};
use std::path::Path;

use sha2::{Digest, Sha256};
use zip::write::{SimpleFileOptions, ZipWriter};
use zip::{CompressionMethod, DateTime};

use crate::Error;
use crate::assets::{Assets, DIR, list};
use crate::dungeon::{DUNGEONS, Dungeon};
use crate::files::Folder;
use crate::land::Land;
use crate::manifest::{Holds, MANIFEST, Manifest};
use crate::records::{Records, is_word};
use crate::release_db::{self, Contents};

/// A World's picture, kept in its release as it is.
pub const COVER: &str = "cover.png";

/// The terms a package is under, and the credits its sources ask for, kept in its release as
/// they are, so they go wherever it does.
pub const NOTICES: [&str; 2] = ["license.md", "attributions.md"];

/// A package's release.
pub struct Release {
    pub manifest: Manifest,
    /// The zip.
    pub bytes: Vec<u8>,
    /// The zip's SHA-256, in hex.
    pub hash: String,
}

/// The name a release is installed by: `<slug>-<version>-<hash8>.zip`.
pub fn file_name(slug: &str, version: crate::manifest::Version, hash: &str) -> String {
    format!("{slug}-{version}-{}.zip", hash.get(..8).unwrap_or(hash))
}

impl Release {
    /// The name it's installed by: `<slug>-<version>-<hash8>.zip`.
    pub fn file_name(&self) -> String {
        file_name(&self.manifest.slug, self.manifest.version, &self.hash)
    }

    /// Writes it into folder `dir`, making the folder, under its file name: where it went.
    pub fn write_to(&self, dir: &Path) -> Result<std::path::PathBuf, Error> {
        std::fs::create_dir_all(dir).map_err(|e| Error::Io(dir.display().to_string(), e))?;
        let path = dir.join(self.file_name());
        std::fs::write(&path, &self.bytes).map_err(|e| Error::Io(path.display().to_string(), e))?;
        Ok(path)
    }
}

/// The release of the package in source folder `path`.
pub fn build(path: &Path) -> Result<Release, Error> {
    let folder = Folder::open(path)?;
    if folder.is_release() {
        return Err(Error::Invalid(
            path.display().to_string(),
            "is a release already".into(),
        ));
    }
    let manifest = Manifest::read(&folder)?;
    let mut contents = Contents {
        records: Records::read(&folder, "records")?,
        ..Contents::default()
    };
    // Each file kept as it is, by its path in the zip.
    let mut files: Vec<String> = Vec::new();
    for kept in std::iter::once(COVER).chain(NOTICES) {
        if folder.read(kept)?.is_some() {
            files.push(kept.to_string());
        }
    }
    for key in folder.folders("lands")? {
        if !is_word(&key) {
            return Err(Error::Name(format!("lands/{key}")));
        }
        let land = Land::read_records(&folder, &key)?;
        contents.lands.insert(key.clone(), (land.settings, land.records));
        let dir = format!("lands/{key}");
        for file in folder.walk(&dir)? {
            if file != "land.json" && !file.starts_with("records/") {
                files.push(format!("{dir}/{file}"));
            }
        }
    }
    for id in folder.folders(DUNGEONS)? {
        let dungeon = Dungeon::read_records(&folder, &id)?;
        contents
            .dungeons
            .insert(id.clone(), (dungeon.settings, dungeon.records));
        let dir = format!("{DUNGEONS}/{id}");
        for file in folder.walk(&dir)? {
            if file != "dungeon.json" && !file.starts_with("records/") {
                files.push(format!("{dir}/{file}"));
            }
        }
    }
    for kind in folder.folders(DIR)? {
        for asset in list(&folder, &kind)? {
            files.push(asset.path);
            if let Some(written) = asset.written {
                contents
                    .asset_written
                    .insert((kind.clone(), asset.id.clone()), written);
            }
            contents.assets.insert((kind.clone(), asset.id), asset.meta);
        }
    }
    let asset_kinds = folder.folders(DIR)?;
    let mut kept = Vec::new();
    for file in files {
        let bytes = folder.read(&file)?.expect("a file just listed is there");
        kept.push((file, bytes));
    }
    assemble(manifest, &contents, asset_kinds, kept)
}

/// The release of a manifest, its records file's contents, the kinds of its assets and every
/// other file it keeps, by path. Its manifest says what it holds, read from those.
pub fn assemble(
    mut manifest: Manifest,
    contents: &Contents,
    asset_kinds: Vec<String>,
    files: Vec<(String, Vec<u8>)>,
) -> Result<Release, Error> {
    manifest.holds = Some(Holds {
        records: contents.records.kinds().map(str::to_string).collect(),
        lands: contents.lands.keys().cloned().collect(),
        dungeons: contents.dungeons.keys().cloned().collect(),
        assets: asset_kinds,
    });
    manifest.check()?;
    manifest.format = crate::FORMAT;
    let mut zipped: Vec<(String, Vec<u8>)> = vec![
        (
            MANIFEST.to_string(),
            crate::pretty(&serde_json::to_value(&manifest).expect("a manifest is JSON")),
        ),
        (release_db::NAME.to_string(), release_db::write(contents)?),
    ];
    zipped.extend(files);
    zipped.sort_by(|a, b| a.0.cmp(&b.0));
    let bytes = zip_of(&zipped).map_err(|e| Error::Invalid(manifest.slug.clone(), e.to_string()))?;
    let hash = hash_of_bytes(&bytes);
    Ok(Release {
        manifest,
        bytes,
        hash,
    })
}

/// Unpacks the release zip at `path` into source folder `out`, which mustn't hold anything yet:
/// its manifest without what it holds, its records, Lands' settings and records and assets'
/// metadata out of its records file, each with its stamp, and every other file as it is.
/// Building the folder gives the same release, byte for byte. Gives the package's manifest.
pub fn unpack(path: &Path, out: &Path) -> Result<Manifest, Error> {
    let zip = Folder::open(path)?;
    if !zip.is_release() {
        return Err(Error::Invalid(
            path.display().to_string(),
            "isn't a release zip".into(),
        ));
    }
    let mut manifest = Manifest::read(&zip)?;
    let records = Records::read(&zip, "records")?;
    let assets = Assets::read(&zip)?;
    let mut lands = Vec::new();
    for key in zip.folders("lands")? {
        lands.push(Land::read_records(&zip, &key)?);
    }
    let mut dungeons = Vec::new();
    for id in zip.folders(DUNGEONS)? {
        dungeons.push(Dungeon::read_records(&zip, &id)?);
    }
    let shown = out.display().to_string();
    if std::fs::read_dir(out).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(Error::Invalid(shown, "isn't empty".into()));
    }
    let folder = Folder::create(out)?;
    for file in zip.walk("")? {
        if file != MANIFEST && file != release_db::NAME {
            let bytes = zip.read(&file)?.expect("a file just listed is there");
            folder.write(&file, &bytes)?;
        }
    }
    manifest.holds = None;
    manifest.write(&folder)?;
    records.write(&folder, "records")?;
    assets.write(&folder)?;
    for land in lands {
        let dir = format!("lands/{}", land.key);
        folder.write(
            &format!("{dir}/land.json"),
            &crate::pretty(&serde_json::Value::Object(land.settings)),
        )?;
        land.records.write(&folder, &format!("{dir}/records"))?;
    }
    for mut dungeon in dungeons {
        dungeon.write(&folder)?;
    }
    Ok(manifest)
}

/// The SHA-256 of `bytes`, in hex, as a release's hash is.
pub fn hash_of_bytes(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The SHA-256 of the file at `path`, in hex, as a release's hash is.
pub fn hash_of(path: &Path) -> Result<String, Error> {
    let shown = path.display().to_string();
    let mut file = std::fs::File::open(path).map_err(|e| Error::Io(shown.clone(), e))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = std::io::Read::read(&mut file, &mut buf).map_err(|e| Error::Io(shown.clone(), e))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// `files` zipped, in their order, each alike but for its name and bytes.
/// A zip of `files`, in their order, made as a release's always is.
pub fn zip_of(files: &[(String, Vec<u8>)]) -> zip::result::ZipResult<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(6))
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644)
        .large_file(false);
    for (name, bytes) in files {
        zip.start_file(name.as_str(), options)?;
        zip.write_all(bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, json};

    use super::build;
    use crate::assets::Asset;
    use crate::dungeon::Dungeon;
    use crate::files::Folder;
    use crate::land::{Chunk, Land};
    use crate::manifest::{Holds, Manifest};
    use crate::package::Package;
    use crate::{Error, release_db};

    /// A small World package's source in `dir`.
    fn source(dir: &std::path::Path) -> Package {
        let mut p = Package::new(Manifest::new("small", "Small"));
        let record = json!({"id": "a", "title": "Lore"}).as_object().unwrap().clone();
        p.records.insert("lore", "a", record.clone()).unwrap();
        let mut land = Land::new("main").unwrap();
        land.settings = json!({"name": "Main"}).as_object().unwrap().clone();
        land.records.insert("quests", "q1", record).unwrap();
        land.ground.insert(0, 0, Chunk::flat(4));
        land.placements
            .add(crate::placements::Placement::new("tree", 10.0, 10.0))
            .unwrap();
        p.lands.insert("main".to_string(), land);
        let mut cellar = Dungeon::new("cellar").unwrap();
        cellar.settings = json!({"name": "Cellar"}).as_object().unwrap().clone();
        let spawn = json!({"id": "s1"}).as_object().unwrap().clone();
        cellar.records.insert("spawns", "s1", spawn).unwrap();
        cellar
            .placements
            .add(crate::placements::Placement::new("crate", 10.0, 10.0))
            .unwrap();
        p.dungeons.insert("cellar".to_string(), cellar);
        p.assets
            .insert(
                "scores",
                "vale/a",
                Asset::new(Map::new(), "a.mid", b"midi".to_vec()),
            )
            .unwrap();
        p.write(dir).unwrap();
        p
    }

    #[test]
    fn a_release_holds_the_package_and_is_the_same_every_time() {
        let dir = tempfile::tempdir().unwrap();
        let package = source(dir.path());
        std::fs::write(dir.path().join(super::COVER), b"a picture").unwrap();
        std::fs::write(dir.path().join("license.md"), b"CC0").unwrap();
        std::fs::write(dir.path().join("attributions.md"), b"thanks").unwrap();
        std::fs::write(dir.path().join("README.md"), b"notes").unwrap();
        let release = build(dir.path()).unwrap();
        let again = build(dir.path()).unwrap();
        assert_eq!((&release.bytes, &release.hash), (&again.bytes, &again.hash));
        assert_eq!(release.hash.len(), 64);
        let written = release.write_to(&dir.path().join("out")).unwrap();
        assert_eq!(super::hash_of(&written).unwrap(), release.hash);
        assert_eq!(
            release.file_name(),
            format!("small-0.1-{}.zip", &release.hash[..8])
        );

        let path = dir.path().join(release.file_name());
        std::fs::write(&path, &release.bytes).unwrap();
        let zip = Folder::open(&path).unwrap();
        let mut walked = zip.walk("").unwrap();
        walked.retain(|f| !f.starts_with("lands/main/ground/"));
        assert_eq!(
            walked,
            [
                "assets/scores/vale/a.mid",
                "attributions.md",
                "cover.png",
                "dungeons/cellar/placements/0_0.jsonl",
                "lands/main/placements/0_0.jsonl",
                "license.md",
                "package.json",
                "records.sqlite",
            ]
        );
        assert!(!zip.files("lands/main/ground").unwrap().is_empty());
        assert_eq!(zip.read("assets/scores/vale/a.mid").unwrap().unwrap(), b"midi");
        assert_eq!(zip.read("license.md").unwrap().unwrap(), b"CC0");
        let manifest = Manifest::read(&zip).unwrap();
        assert_eq!(
            manifest.holds,
            Some(Holds {
                records: vec!["lore".into()],
                lands: vec!["main".into()],
                dungeons: vec!["cellar".into()],
                assets: vec!["scores".into()],
            })
        );
        let contents = release_db::read(&zip.read("records.sqlite").unwrap().unwrap())
            .unwrap()
            .contents();
        assert_eq!(contents.records, package.records);
        let (settings, records) = &contents.lands["main"];
        assert_eq!(
            (settings, records),
            (&package.lands["main"].settings, &package.lands["main"].records)
        );
        assert_eq!(
            contents.assets[&("scores".to_string(), "vale/a".to_string())],
            json!({"file": "a.mid"}).as_object().unwrap().clone()
        );
        // Each record's and asset's stamp comes along from the source, beside it.
        let on_disk = crate::records::Records::read(&Folder::open(dir.path()).unwrap(), "records").unwrap();
        assert!(on_disk.written("lore", "a").is_some());
        assert_eq!(
            contents.records.written("lore", "a"),
            on_disk.written("lore", "a")
        );
        assert!(records.written("quests", "q1").is_some());
        let key = ("scores".to_string(), "vale/a".to_string());
        assert!(contents.asset_written[&key]["build"].is_string());
        let read_back = crate::records::Records::read(&zip, "records").unwrap();
        assert_eq!(read_back.written("lore", "a"), on_disk.written("lore", "a"));

        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        for i in 0..archive.len() {
            let entry = archive.by_index_raw(i).unwrap();
            assert_eq!(
                entry.last_modified(),
                Some(zip::DateTime::default()),
                "no build's own time"
            );
        }
        assert!(matches!(build(&path), Err(Error::Invalid(_, why)) if why.contains("a release already")));
    }

    #[test]
    fn a_release_unpacks_into_a_source_that_builds_it_again() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("small");
        source(&src);
        std::fs::write(src.join(super::COVER), b"a picture").unwrap();
        std::fs::write(src.join("license.md"), b"CC0").unwrap();
        std::fs::write(src.join("README.md"), b"notes").unwrap();
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/package");
        for (name, src) in [("small", src.as_path()), ("fixture", &fixture)] {
            let release = build(src).unwrap();
            let path = release.write_to(&dir.path().join("out")).unwrap();
            let back = dir.path().join(format!("{name}-back"));
            let manifest = super::unpack(&path, &back).unwrap();
            assert_eq!(manifest.holds, None, "{name}");
            let again = build(&back).unwrap();
            assert_eq!(again.hash, release.hash, "{name}");
            assert_eq!(again.bytes, release.bytes, "{name}");
            assert!(!back.join(release_db::NAME).exists(), "{name}");
        }
        // The fixture comes back as it's kept, file for file.
        let (kept, back) = (
            Folder::open(&fixture).unwrap(),
            Folder::open(&dir.path().join("fixture-back")).unwrap(),
        );
        let files = kept.walk("").unwrap();
        assert_eq!(back.walk("").unwrap(), files);
        for file in files {
            assert_eq!(back.read(&file).unwrap(), kept.read(&file).unwrap(), "{file}");
        }
        // The small package's source, but for the files a release doesn't keep.
        assert!(!dir.path().join("small-back/README.md").exists());
        let small = Folder::open(&dir.path().join("small-back")).unwrap();
        assert_eq!(small.read(super::COVER).unwrap().unwrap(), b"a picture");
    }

    #[test]
    fn unpacking_takes_a_release_into_an_empty_folder() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("small");
        source(&src);
        let path = build(&src).unwrap().write_to(dir.path()).unwrap();
        let out = dir.path().join("back");
        assert!(
            matches!(super::unpack(&src, &out), Err(Error::Invalid(_, why)) if why.contains("isn't a release"))
        );
        assert!(!out.exists());
        std::fs::create_dir(&out).unwrap();
        std::fs::write(out.join("notes.md"), b"mine").unwrap();
        assert!(matches!(super::unpack(&path, &out), Err(Error::Invalid(_, why)) if why == "isn't empty"));
        std::fs::remove_file(out.join("notes.md")).unwrap();
        super::unpack(&path, &out).unwrap();
        assert!(out.join("package.json").exists());
    }

    #[test]
    fn a_release_keeps_its_records_as_text_its_source_would_give_shared_between_readers() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("small");
        source(&src);
        let path = build(&src).unwrap().write_to(dir.path()).unwrap();
        let (src, zip) = (Folder::open(&src).unwrap(), Folder::open(&path).unwrap());
        for dir in [
            "records",
            "lands/main/records",
            "lands/none/records",
            "dungeons/cellar/records",
        ] {
            let texts = crate::records::Texts::read(&zip, dir).unwrap();
            assert_eq!(*texts, *crate::records::Texts::read(&src, dir).unwrap(), "{dir}");
            assert!(
                std::sync::Arc::ptr_eq(&texts, &crate::records::Texts::read(&zip, dir).unwrap())
                    || texts.kinds().next().is_none()
            );
        }
        let texts = crate::records::Texts::read(&zip, "records").unwrap();
        let records = crate::records::Records::read(&src, "records").unwrap();
        assert_eq!(
            texts.kinds().collect::<Vec<_>>(),
            records.kinds().collect::<Vec<_>>()
        );
        assert_eq!(texts.get("lore", "a").as_ref(), records.get("lore", "a"));
        assert_eq!(texts.get("lore", "none"), None);
        assert_eq!(
            texts.of("lore").collect::<Vec<_>>(),
            records
                .of("lore")
                .map(|(id, r)| (id, r.clone()))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            crate::land::Land::settings(&zip, "main").unwrap(),
            crate::land::Land::settings(&src, "main").unwrap()
        );
    }

    #[test]
    fn a_release_reads_as_its_source_does() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("small");
        let package = source(&src);
        let release = build(&src).unwrap();
        let installed = dir.path().join("installed");
        std::fs::create_dir(&installed).unwrap();
        let path = release.write_to(&installed).unwrap();
        assert_eq!(path, installed.join(release.file_name()));

        let back = Package::read(&path).unwrap();
        assert_eq!(back.records, package.records);
        assert_eq!(back.assets, package.assets);
        let land = &back.lands["main"];
        assert_eq!(
            (&land.settings, &land.records),
            (&package.lands["main"].settings, &package.lands["main"].records)
        );
        assert_eq!(land.ground.chunk(0, 0), Some(&Chunk::flat(4)));
        assert_eq!(land.placements.len(), 1);
        let (cellar, own) = (&back.dungeons["cellar"], &package.dungeons["cellar"]);
        assert_eq!((&cellar.settings, &cellar.records), (&own.settings, &own.records));
        assert_eq!(cellar.placements.len(), 1);
        assert_eq!(
            crate::assets::list_top(&Folder::open(&path).unwrap(), "scores")
                .unwrap()
                .len(),
            0
        );

        let set = crate::PackageSet::in_folder(&installed).unwrap();
        assert_eq!(
            set.members().iter().map(|m| m.slug()).collect::<Vec<_>>(),
            ["small"]
        );
        assert!(crate::files::is_package(&path) && crate::files::is_package(&src));
        assert!(!crate::files::is_package(&installed));
        // A newer release beside it: the set takes the newest of each package.
        let mut newer = package.clone();
        newer.manifest.version = "0.2".parse().unwrap();
        let newer_src = dir.path().join("newer");
        newer.write(&newer_src).unwrap();
        let newer_path = build(&newer_src).unwrap().write_to(&installed).unwrap();
        let set = crate::PackageSet::in_folder(&installed).unwrap();
        assert_eq!(set.members().len(), 1);
        assert_eq!(set.members()[0].folder.root(), newer_path.canonicalize().unwrap());
    }
}
