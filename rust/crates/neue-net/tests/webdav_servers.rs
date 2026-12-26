//! The sync's `WebDAV` store against real servers, which `tools/rewrite/webdav-servers.sh` begins and names in `NEUE_WEBDAV`:
//!
//! `tools/rewrite/webdav-servers.sh cargo test --manifest-path rust/Cargo.toml -p neue-net --test webdav_servers -- --ignored`

use neue_core::sync::sync::{BLOBS, DEVICES, SyncStore as _};
use neue_core::sync::web_dav_store::WebDavStore;
use neue_net::places::Carrier;

#[test]
#[ignore = "it needs the servers of tools/rewrite/webdav-servers.sh"]
fn every_real_server_keeps_lists_and_gives_back() {
    let servers = std::env::var("NEUE_WEBDAV").expect("tools/rewrite/webdav-servers.sh says where they are");
    let mut tried = 0;
    for one in servers.split_whitespace() {
        let (server, address) = one.split_once('=').expect("a name and an address");
        let carrier = Carrier::web_dav(address).expect(server);
        // A store of its own for each sync, as the app makes one.
        let store = || WebDavStore::new(&carrier, address, "rowan", "made up", "WebDAV");
        assert!(store().list(DEVICES).expect(server).is_empty(), "{server}: before anything is there");
        store().test().expect(server);
        store().test().expect("and again, once the folders are there");
        assert!(store().list(DEVICES).expect(server).is_empty(), "{server}: a folder with nothing in it");

        // The app names its files by devices and sums: no name of its own has a sign that a list writes in another way (&, <).
        let files = [
            (DEVICES, "desk.json", &b"{}"[..]),
            (DEVICES, "a b \u{e9}.json", b"fox"),
            (BLOBS, "ab12", &[0, 255, 7, 13, 10]),
        ];
        let writes = store();
        for (folder, name, bytes) in files {
            writes.write(&format!("{folder}/{name}"), b"longer than what comes after it").expect(server);
            writes.write(&format!("{folder}/{name}"), bytes).expect(server);
        }
        let reads = store();
        for folder in [DEVICES, BLOBS] {
            let mut listed = reads.list(folder).expect(server);
            listed.sort();
            let mut there: Vec<_> = files.iter().filter(|(of, ..)| *of == folder).collect();
            there.sort_by_key(|(_, name, _)| *name);
            assert_eq!(listed, there.iter().map(|(_, name, _)| *name).collect::<Vec<_>>(), "{server}: {folder}");
            let lengths = reads.lengths(folder).expect(server);
            for (_, name, bytes) in there {
                assert_eq!(
                    lengths.get(*name).copied(),
                    i64::try_from(bytes.len()).ok(),
                    "{server}: how long {name} is"
                );
                assert_eq!(
                    reads.read(&format!("{folder}/{name}")).expect(server).as_deref(),
                    Some(*bytes),
                    "{server}: {name}"
                );
            }
        }
        reads.delete(&format!("{DEVICES}/desk.json")).expect(server);
        reads.delete(&format!("{DEVICES}/desk.json")).expect("what is gone is gone");
        assert_eq!(reads.read(&format!("{DEVICES}/desk.json")).expect(server), None, "{server}: what is gone");
        assert_eq!(store().list(DEVICES).expect(server).len(), 1, "{server}: the other stays");
        tried += 1;
    }
    assert!(tried > 0, "NEUE_WEBDAV names no server");
}
