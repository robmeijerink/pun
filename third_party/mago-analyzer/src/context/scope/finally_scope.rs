use foldhash::HashSet;
use mago_span::Span;
use mago_word::Word;
use mago_word::WordSet;

use crate::context::block::VariableScope;

#[derive(Clone, Debug)]
pub(crate) struct FinallyExit {
    pub span: Span,
    pub target: Option<usize>,
    pub scope: VariableScope,
}

#[derive(Clone, Debug)]
pub struct FinallyScope {
    pub(crate) break_depth: usize,
    pub(crate) exits: Vec<FinallyExit>,
    /// Constructor returns this `finally` runs before, with the properties initialized and the `$this` methods
    /// called at each.
    pub constructor_returns: Vec<(Span, WordSet, HashSet<Word>)>,
}

impl FinallyScope {
    pub fn new() -> Self {
        Self { break_depth: 0, exits: Vec::new(), constructor_returns: Vec::new() }
    }

    /// A break inside this try is not an exit through its finally block.
    pub(crate) fn remember(&mut self, span: Span, target: Option<usize>, scope: VariableScope) {
        if !scope.state.impossible && target.is_none_or(|target| target < self.break_depth) {
            self.exits.push(FinallyExit { span, target, scope });
        }
    }
}

impl Default for FinallyScope {
    fn default() -> Self {
        Self::new()
    }
}
