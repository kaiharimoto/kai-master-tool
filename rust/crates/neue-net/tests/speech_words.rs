//! A speech model that did not come, said to the person who asked (B1016).

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_net::{NetError, speech};

#[test]
fn a_model_that_did_not_come_is_said_in_words() {
    let url = VoiceModel::ALL[0].url();
    let said = speech::said(&NetError::Failed("Network is unreachable".into()), &url);
    let whole = "Could not connect to huggingface.co: the network did not answer. Check the connection and try again.";
    assert_eq!(said, whole);
}
