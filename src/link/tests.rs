use super::*;

fn tmpdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("terminal-pet-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn msgs_round_trip() {
    for m in [
        Msg::Hello {
            away: true,
            accept: false,
        },
        Msg::Req,
        Msg::Ack,
        Msg::Nak,
        Msg::Arrive(7),
        Msg::ArriveCat(11),
        Msg::Color(3),
        Msg::Recall,
        Msg::Home,
        Msg::Bye,
        Msg::Fish,
        Msg::Ink,
        Msg::Mouse,
        Msg::Bark,
        Msg::ArriveDog(5),
        Msg::ArriveCapybara(11),
        Msg::Splash,
    ] {
        assert_eq!(Msg::decode(&m.encode(42)), Some((42, m)));
    }
    assert!(
        matches!(Msg::decode("5 BUB 0.250"), Some((5, Msg::Bubbles(x))) if (x - 0.25).abs() < 1e-3)
    );
    assert_eq!(Msg::decode("garbage"), None);
    assert_eq!(Msg::decode("3 BRK").map(|m| m.1), Some(Msg::Bark));
    assert_eq!(
        Msg::decode("3 ARRD 5").map(|m| m.1),
        Some(Msg::ArriveDog(5))
    );
    assert_eq!(Msg::decode("3 SPL").map(|m| m.1), Some(Msg::Splash));
    assert_eq!(
        Msg::decode("3 ARRY 4").map(|m| m.1),
        Some(Msg::ArriveCapybara(4))
    );
    // the cat keeps its tag
    assert_eq!(
        Msg::decode("3 ARRC 4").map(|m| m.1),
        Some(Msg::ArriveCat(4))
    );
    assert_eq!(Msg::decode("3 ZZZ 1"), None);
    assert_eq!(Msg::decode("1 ARR x"), None);
}

#[test]
fn two_links_talk_and_dead_socket_is_pruned() {
    let d = tmpdir("talk");
    let a = Link::open_in(&d, 1001).unwrap();
    let b = Link::open_in(&d, 1002).unwrap();
    assert_eq!(fs::metadata(&d).unwrap().mode() & 0o777, 0o700);
    a.broadcast(&Msg::Req);
    assert_eq!(b.recv(), vec![(1001, Msg::Req)]);
    b.send(1001, &Msg::Ack);
    assert_eq!(a.recv(), vec![(1002, Msg::Ack)]);
    // Simulate kill -9: socket closed, file left behind.
    let stale = d.join("1003.sock");
    drop(UnixDatagram::bind(&stale).unwrap());
    assert!(stale.exists());
    a.broadcast(&Msg::Bye);
    assert!(!stale.exists(), "stale file should be removed");
    drop(a);
    drop(b);
    assert!(!d.join("1001.sock").exists() && !d.join("1002.sock").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn open_refuses_loose_dir() {
    let d = tmpdir("loose");
    fs::create_dir_all(&d).unwrap();
    fs::set_permissions(&d, fs::Permissions::from_mode(0o777)).unwrap();
    assert!(Link::open_in(&d, 2001).is_none());
    let _ = fs::remove_dir_all(&d);
}
