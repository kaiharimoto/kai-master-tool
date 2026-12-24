//! An installer fetched (`update/download.rs`), which is Rust's own: Kotlin's updaters check no installer and go on with none.

use neue_core::update::download::{self, Fault, Next, Seen, Wanted};
use neue_core::update::release_track::ReleaseAsset;

/// The SHA-256 of `abc`, from its own standard.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn asset(name: &str, size: i64, digest: Option<&str>) -> ReleaseAsset {
    ReleaseAsset {
        name: name.to_string(),
        url: "https://example.org/a".to_string(),
        size_bytes: size,
        digest: digest.map(str::to_string),
    }
}

fn abc() -> Wanted {
    Wanted::of(&asset("a.msi", 3, Some(&format!("sha256:{}", ABC.to_uppercase())))).expect("an installer")
}

#[test]
fn only_an_installer_that_can_be_checked_is_fetched() {
    assert_eq!(abc().sha256, ABC);
    let whole = format!("sha256:{ABC}");
    for name in ["", "../a.msi", "a/b.msi", "a\\b.msi", ".part", "a b.msi", "a:b"] {
        assert_eq!(Wanted::of(&asset(name, 3, Some(&whole))), Err(Fault::Odd), "{name}");
    }
    let most = i64::try_from(download::MOST).expect("a size");
    assert!(Wanted::of(&asset("a.msi", most, Some(&whole))).is_ok());
    for size in [0, -1, most + 1, i64::MAX] {
        assert_eq!(Wanted::of(&asset("a.msi", size, Some(&whole))), Err(Fault::Odd), "{size}");
    }
    for digest in [None, Some(""), Some(ABC), Some("md5:00"), Some("sha256:12"), Some(&whole[..70])] {
        assert_eq!(Wanted::of(&asset("a.msi", 3, digest)), Err(Fault::NoDigest), "{digest:?}");
    }
}

#[test]
fn one_that_was_cut_off_is_gone_on_with() {
    let wanted = abc();
    assert_eq!(
        [0, 1, 2, 3, 4].map(|here| download::next(&wanted, here)),
        [Next::Fetch(0), Next::Fetch(1), Next::Fetch(2), Next::Look, Next::Fetch(0)]
    );
    assert_eq!(download::begins(2, 206, Some("bytes 2-2/3")), Some(2));
    assert_eq!(download::begins(2, 200, None), Some(0), "the whole of it all the same");
    for (status, range) in [(206, Some("bytes 1-2/3")), (206, None), (206, Some("x")), (302, None), (416, None)] {
        assert_eq!(download::begins(2, status, range), None, "{status} {range:?}");
    }
}

#[test]
fn what_came_is_the_published_bytes_or_is_not_used() {
    let seen = |parts: &[&[u8]]| {
        let mut seen = Seen::default();
        for part in parts {
            seen.take(part);
        }
        assert_eq!(seen.length(), parts.iter().map(|part| part.len() as u64).sum::<u64>());
        seen.is(&abc())
    };
    assert_eq!(seen(&[b"abc"]), Ok(()));
    assert_eq!(seen(&[b"a", b"", b"bc"]), Ok(()));
    assert_eq!(seen(&[b"ab"]), Err(Fault::Short(2, 3)));
    assert_eq!(seen(&[b"abd"]), Err(Fault::Other));
    assert_eq!(seen(&[b"abcd"]), Err(Fault::Other));
    assert_eq!(seen(&[]), Err(Fault::Short(0, 3)));
}
