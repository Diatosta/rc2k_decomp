//! Leaving the editor: with edits not saved yet, the way out asks first.

/// What a request to close the editor leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnRequest {
    /// Nothing is lost: close now.
    Close,
    /// Edits are unsaved: ask what to do with them.
    Ask,
}

/// What asking to close does, by whether the edits differ from the last save.
pub fn on_request(unsaved: bool) -> OnRequest {
    if unsaved {
        OnRequest::Ask
    } else {
        OnRequest::Close
    }
}

/// The answer to the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Save, then close (if the save worked).
    Save,
    /// Close, the edits are given up.
    DontSave,
    /// Stay in the editor (Escape).
    Cancel,
}

/// What an answer does: whether to save, and whether to close once that is done.
pub fn follow(answer: Answer) -> (bool, bool) {
    match answer {
        Answer::Save => (true, true),
        Answer::DontSave => (false, true),
        Answer::Cancel => (false, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_edits_are_asked_about_before_closing() {
        assert_eq!(on_request(true), OnRequest::Ask);
        assert_eq!(on_request(false), OnRequest::Close);
    }

    #[test]
    fn each_answer_saves_and_closes_as_it_says() {
        assert_eq!(follow(Answer::Save), (true, true));
        assert_eq!(follow(Answer::DontSave), (false, true));
        assert_eq!(follow(Answer::Cancel), (false, false));
    }
}
