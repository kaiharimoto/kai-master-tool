//! `OperatorOperate.lab`: Claude's one door into the harness lab, in a file of its own so that the lab is named nowhere else
//! here (`LabLawTest`). What it may do, and never does, is the lab's own to say (`lab::desk`).

use neue_core::json::Object;
use neue_pages::lab::desk;

use super::Operated;
use crate::center::Center;

impl Center {
    pub(super) fn lab(&self, input: &Object) -> Operated {
        let input = input.clone();
        self.in_window(move |host| desk::run(&mut host.app, &input))
    }
}
