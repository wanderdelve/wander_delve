use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wanderdelve_game::sources::Sources;

use egui_kittest::kittest::Queryable;

use crate::screens::get_worlds::GetWorlds;
use crate::screens::start::Start;
use crate::testing::{self, click, fresh, wait_until_shows};
use crate::{App, Shared};

/// A web server of the files in a folder.
pub(crate) struct Site {
    pub(crate) address: String,
    /// The path and range of each thing asked for, such as "/ember/0.1.zip bytes=10-".
    asked: Arc<Mutex<Vec<String>>>,
    /// The most of a zip it sends at once before it hangs up, if it does.
    cuts_at: Arc<Mutex<Option<usize>>>,
}

pub(crate) fn serve(folder: PathBuf) -> Site {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let site = Site {
        address: format!("http://{}/index.json", listener.local_addr().unwrap()),
        asked: Arc::default(),
        cuts_at: Arc::default(),
    };
    let (asked, cuts_at) = (site.asked.clone(), site.cuts_at.clone());
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let mut conn = conn.unwrap();
            let lines: Vec<String> = BufReader::new(conn.try_clone().unwrap())
                .lines()
                .map_while(Result::ok)
                .take_while(|l| !l.is_empty())
                .collect();
            let Some(path) = lines.first().and_then(|l| l.split(' ').nth(1)) else {
                continue;
            };
            let range = lines
                .iter()
                .find_map(|l| l.to_lowercase().strip_prefix("range: ").map(str::to_owned));
            asked.lock().unwrap().push(
                format!("{path} {}", range.clone().unwrap_or_default())
                    .trim()
                    .to_owned(),
            );
            let Ok(all) = std::fs::read(folder.join(path.trim_start_matches('/'))) else {
                let _ = conn
                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            };
            let from: usize = range
                .and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok())
                .unwrap_or(0);
            let rest = &all[from..];
            let code = if from > 0 { "206 Partial Content" } else { "200 OK" };
            let head = format!(
                "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                rest.len()
            );
            let most = cuts_at
                .lock()
                .unwrap()
                .filter(|_| path.ends_with(".zip"))
                .map_or(rest.len(), |n| n.min(rest.len()));
            let _ = conn.write_all(&[head.as_bytes(), &rest[..most]].concat());
        }
    });
    site
}

/// The World "ember", published in a folder under `dir` and served.
fn published(dir: &Path) -> Site {
    let releases = dir.join("releases");
    testing::release_of(dir, "ember", true)
        .write_to(&releases)
        .unwrap();
    testing::release_of(dir, "stray", false)
        .write_to(&releases)
        .unwrap();
    let out = dir.join("site");
    wanderdelve_game::index::publish(&releases, &out).unwrap();
    serve(out)
}

fn zips_asked(site: &Site) -> Vec<String> {
    let asked = site.asked.lock().unwrap();
    asked.iter().filter(|a| a.contains(".zip")).cloned().collect()
}

#[test]
fn with_nothing_to_play_the_start_screen_gets_a_world_to_play() {
    let dir = tempfile::tempdir().unwrap();
    let site = published(dir.path());
    let (data, mut shared) = fresh();
    shared.published = Sources::at(&site.address, &["ember", "stray"]);
    let mut harness = testing::harness(App::new(Start::default(), shared));
    click(&mut harness, "Get a World");
    wait_until_shows(&mut harness, "Get ember (1 of 1 packages");
    harness.get_by_label_contains("Get ember").click();
    wait_until_shows(&mut harness, "ember is ready.");
    assert!(harness.query_by_label("You have it.").is_some());
    assert!(data.path().join("games/ember/game.toml").is_file());
    assert!(!data.path().join("downloads").exists(), "nothing's left over");
    assert_eq!(zips_asked(&site), ["/ember/0.1.zip"], "only what it needs");

    click(&mut harness, "Play");
    testing::wait_for(&mut harness, "ember");
    assert_eq!(harness.state().titles(), ["WanderDelve", "Get a World", "Play"]);
}

#[test]
fn a_download_cut_off_goes_on_from_where_it_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let site = published(dir.path());
    *site.cuts_at.lock().unwrap() = Some(100);
    let (data, mut shared) = fresh();
    shared.published = Sources::at(&site.address, &["ember", "stray"]);
    let mut harness = testing::harness(App::new(GetWorlds::default(), shared));
    wait_until_shows(&mut harness, "Get ember");
    harness.get_by_label_contains("Get ember").click();
    wait_until_shows(&mut harness, "ember is ready.");
    let asked = zips_asked(&site);
    assert_eq!(asked[..2], ["/ember/0.1.zip", "/ember/0.1.zip bytes=100-"]);
    assert!(data.path().join("games/ember/game.toml").is_file());
}

#[test]
fn a_download_that_fails_keeps_what_came_for_the_next_time() {
    let dir = tempfile::tempdir().unwrap();
    let site = published(dir.path());
    let (data, mut shared) = fresh();
    shared.published = Sources::at(&site.address, &["ember", "stray"]);
    // Some of it's here from a time before, and now nothing comes.
    let index = crate::get_worlds::index(&Sources::at(&site.address, &["ember", "stray"])).unwrap();
    let zip = std::fs::read(dir.path().join("site/ember/0.1.zip")).unwrap();
    let part = data
        .path()
        .join(format!("downloads/{}.part", index.worlds()[0].hash));
    std::fs::create_dir_all(part.parent().unwrap()).unwrap();
    std::fs::write(&part, &zip[..50]).unwrap();
    *site.cuts_at.lock().unwrap() = Some(0);
    let mut harness = testing::harness(App::new(GetWorlds::default(), shared));
    wait_until_shows(&mut harness, "Get ember");
    harness.get_by_label_contains("Get ember").click();
    wait_until_shows(&mut harness, "ember wasn't all downloaded");
    assert_eq!(std::fs::metadata(&part).unwrap().len(), 50);

    *site.cuts_at.lock().unwrap() = None;
    harness.get_by_label_contains("Get ember").click();
    wait_until_shows(&mut harness, "ember is ready.");
    assert!(
        zips_asked(&site).iter().all(|a| a.ends_with("bytes=50-")),
        "what was here isn't asked for again"
    );
}

#[test]
fn what_isnt_the_release_published_isnt_installed() {
    let dir = tempfile::tempdir().unwrap();
    let site = published(dir.path());
    let zip = dir.path().join("site/ember/0.1.zip");
    let mut bytes = std::fs::read(&zip).unwrap();
    bytes[40] ^= 1;
    std::fs::remove_file(&zip).unwrap();
    std::fs::write(&zip, bytes).unwrap();
    let (data, mut shared) = fresh();
    shared.published = Sources::at(&site.address, &["ember", "stray"]);
    let mut harness = testing::harness(App::new(GetWorlds::default(), shared));
    wait_until_shows(&mut harness, "Get ember");
    harness.get_by_label_contains("Get ember").click();
    wait_until_shows(&mut harness, "ember wasn't all downloaded");
    assert_eq!(
        std::fs::read_dir(data.path().join("packages")).unwrap().count(),
        0
    );
}

#[test]
fn with_no_answer_it_says_so_and_tries_again() {
    let (_data, mut shared): (_, Shared) = fresh();
    shared.published = Sources::at("http://127.0.0.1:1/index.json", &["ember"]);
    let mut harness = testing::harness(App::new(GetWorlds::default(), shared));
    wait_until_shows(&mut harness, "Couldn't find what Worlds there are.");
    assert!(harness.query_by_label("Try again").is_some());
}
