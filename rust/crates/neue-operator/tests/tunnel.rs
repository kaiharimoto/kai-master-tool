//! `TunnelHolderTest`, by name: one `cloudflared` for the Lounge's door and the operator's.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use neue_operator::tunnel::{CONNECTED, Process, TunnelHolder, Wants};

#[derive(Default)]
struct Ran {
    starts: Vec<String>,
    generations: Vec<u64>,
    stops: usize,
    token: Option<String>,
}

#[derive(Clone)]
struct Fake(Arc<Mutex<Ran>>);

impl Process for Fake {
    fn start(&mut self, token: &str, generation: u64) -> Result<(), String> {
        let mut ran = self.0.lock().expect("it");
        ran.starts.push(token.to_string());
        ran.generations.push(generation);
        Ok(())
    }
    fn stop(&mut self) {
        self.0.lock().expect("it").stops += 1;
    }
    fn token(&self) -> Option<String> {
        self.0.lock().expect("it").token.clone()
    }
}

fn tunnel(token: Option<&str>) -> (TunnelHolder<Fake>, Arc<Mutex<Ran>>) {
    let ran = Arc::new(Mutex::new(Ran { token: token.map(str::to_string), ..Ran::default() }));
    (TunnelHolder::new(Fake(Arc::clone(&ran))), ran)
}

fn last(ran: &Arc<Mutex<Ran>>) -> u64 {
    *ran.lock().expect("it").generations.last().expect("one ran")
}

#[test]
fn one_process_while_either_door_wants_it() {
    let (mut t, ran) = tunnel(Some("t"));
    assert_eq!(t.want(Wants::Lounge), Ok(Vec::new()));
    let line = format!("INF {CONNECTED} connIndex=0");
    assert_eq!(t.heard(last(&ran), &line), [Wants::Lounge]);
    assert_eq!(t.want(Wants::Operator), Ok(vec![line]), "a late door hears it is connected");
    assert_eq!(ran.lock().expect("it").starts.len(), 1, "the second door joins the running process");
    t.release(Wants::Lounge);
    assert_eq!(ran.lock().expect("it").stops, 0, "closing the Lounge does not cut Claude off");
    assert!(t.is_running());
    t.release(Wants::Operator);
    assert_eq!(ran.lock().expect("it").stops, 1);
    assert!(!t.is_running());
    // Nothing of it is said to a door that wants the next.
    assert_eq!(t.want(Wants::Operator), Ok(Vec::new()));
}

#[test]
fn turning_the_operator_off_leaves_friends_in() {
    let (mut t, ran) = tunnel(Some("t"));
    t.want(Wants::Operator).expect("up");
    t.want(Wants::Lounge).expect("up");
    t.release(Wants::Operator);
    assert_eq!(ran.lock().expect("it").stops, 0);
    assert_eq!(t.wanting(), [Wants::Lounge]);
}

#[test]
fn an_ended_process_starts_again_for_the_next_door_and_an_old_end_is_not_heard() {
    let (mut t, ran) = tunnel(Some("t"));
    t.want(Wants::Lounge).expect("up");
    let first = last(&ran);
    assert_eq!(t.over(first), [Wants::Lounge]);
    assert!(!t.is_running());
    t.want(Wants::Operator).expect("up");
    assert_eq!(ran.lock().expect("it").starts.len(), 2);
    assert!(t.over(first).is_empty() && t.heard(first, "a line").is_empty());
    assert!(t.is_running(), "the old process's end, heard late, is not the new one's");
}

#[test]
fn start_again_starts_one_new_process_for_both_doors_with_the_new_token() {
    let (mut t, ran) = tunnel(Some("t"));
    t.want(Wants::Operator).expect("up");
    t.want(Wants::Lounge).expect("up");
    ran.lock().expect("it").token = Some("new".to_string());
    t.restart().expect("up");
    let ran = ran.lock().expect("it");
    assert_eq!((ran.starts.as_slice(), ran.stops), (["t".to_string(), "new".to_string()].as_slice(), 1));
    assert_eq!(t.wanting(), [Wants::Operator, Wants::Lounge]);
}

#[test]
fn no_token_says_so() {
    let (mut t, ran) = tunnel(None);
    assert!(t.want(Wants::Operator).is_err_and(|why| why.contains("No tunnel token")));
    assert!(ran.lock().expect("it").starts.is_empty() && !t.is_running());
}

#[test]
fn a_connection_that_dropped_is_not_said_to_a_door_that_joins() {
    let (mut t, ran) = tunnel(Some("t"));
    t.want(Wants::Lounge).expect("up");
    let said = Rc::new(RefCell::new(Vec::new()));
    for (n, line) in
        ["INF Registered tunnel connection connIndex=0", "INF Registered tunnel connection connIndex=2 a=b"]
            .iter()
            .enumerate()
    {
        assert_eq!(t.heard(last(&ran), line).len(), 1, "{n}");
        said.borrow_mut().push((*line).to_string());
    }
    t.heard(last(&ran), "WRN Unregistered tunnel connection connIndex=0");
    assert_eq!(t.want(Wants::Operator), Ok(vec![said.borrow()[1].clone()]));
}
