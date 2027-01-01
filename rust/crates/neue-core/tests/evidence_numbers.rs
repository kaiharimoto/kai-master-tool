//! Where a number and its proof are read otherwise than Kotlin reads them (B1534): of a calculation only what it worked out. What Kotlin reads
//! is held by the lane `ai-evidence`.

use neue_core::ai::calc::calc;
use neue_core::ai::evidence::evidence::{self, Source, Verdict};
use neue_core::ai::evidence::numbers::answer;

fn refused(entry: &str, sources: &[Source]) -> bool {
    match evidence::judge(entry, sources, "print", 1, &[], &|_| false) {
        Verdict::Refused(_) => true,
        Verdict::Proved(_) => false,
        Verdict::Words => panic!("{entry} claims no number"),
    }
}

fn sum(content: &str) -> Source {
    Source::new("calculate", "{}", content)
}

/// `calculate` of a number by itself says it back: no proof of it, however it is dressed.
#[test]
fn a_number_said_back_proves_nothing() {
    for bare in ["62", "0.62", "62%", "(62)", "-(-0.62)", "round(0.62, 2)", "max(0.62)", "min(0.7, 0.62)"] {
        let value = calc::eval(bare).expect("it reads");
        let content = format!("{bare} = {}", calc::format(value));
        assert!(!calc::works(bare), "{bare}");
        assert!(refused("It is there in 62 % of hands.", &[sum(&content)]), "{content}");
    }
    for works in ["31/50", "1 - 0.38", "0.31*2", "2^-1", "C(40,5)", "sqrt(0.4)", "round(31/50, 2)", "max(0.1, 31/50)"] {
        assert!(calc::works(works), "{works}");
    }
    assert!(!calc::works("62 +") && !calc::works(""), "what does not read works nothing out");
}

/// The numbers somebody put into a sum are theirs: its answer is the app's.
#[test]
fn of_a_sum_its_answer_alone_is_proved() {
    let odds = sum("atleast(40,12,5,1) = 0.850639 (85.0639%)");
    assert!(!refused("You open one in 85.1% of hands.", std::slice::from_ref(&odds)));
    for of_the_sum in ["40% of hands", "12% of hands", "5% of hands"] {
        assert!(refused(of_the_sum, std::slice::from_ref(&odds)), "{of_the_sum}");
    }
    assert_eq!(answer("calculate", "31/50 = 0.62 (62%)"), " 0.62 (62%)");
    assert_eq!(answer("hand_odds", "at = 62"), "at = 62", "another tool's words are its own");
    let book = evidence::for_book(&[sum("62 = 62"), odds], &[], &|_| false);
    assert_eq!(book.calculated, ["", " 0.850639 (85.0639%)"], "the guide's book is held to the same");
}
