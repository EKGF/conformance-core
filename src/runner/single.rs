//! Checks that run one at a time, in an order that is not known before.

use {
    super::{
        RunnerError,
        attempt::Asker,
        judgement::Judgement,
        run::Runner,
        selection::{Selected, Selection},
    },
    crate::{index::CheckId, product::Product},
    std::{collections::HashMap, sync::Arc},
};

/// The checks of one selection, ready to be asked by name.
pub(crate) struct SingleChecks<P> {
    asker:     Asker<P>,
    selection: Arc<Selection>,
    places:    HashMap<CheckId, Selected>,
}

impl<P: Product> Runner<P> {
    /// Gets ready to run the checks of the first selection one at a time.
    /// Call it inside the runtime.
    pub(crate) fn into_single_checks(
        mut self,
    ) -> Result<SingleChecks<P>, RunnerError> {
        self.validate()?;
        let selection = self.selections.swap_remove(0);
        let selected = selection.selected().into_iter();
        let places = selected.map(|at| (selection.get(at).1.id.clone(), at));
        Ok(SingleChecks {
            places:    places.collect(),
            asker:     Asker::new(Arc::new(self.product), self.settings),
            selection: Arc::new(selection),
        })
    }
}

impl<P: Product> SingleChecks<P> {
    /// Runs a check. None when it is not selected. It blocks its thread.
    pub(crate) fn ask(&self, check: &CheckId) -> Option<Judgement> {
        let at = *self.places.get(check)?;
        Some(Judgement::of(&self.asker, &self.selection, at))
    }

    /// The product.
    pub(crate) fn product(&self) -> &P { &self.asker.product }
}
