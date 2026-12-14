use crate::{CellSpace, Parameters};
use rand::Rng;

/// The trait required for a model
///
/// This must be [Sync] as the model can be accessed by
/// different threads at the same time in the parallel working.
pub trait GrowthModel<CS: CellSpace>: Sync + Sized + std::fmt::Debug {
    /// Create the cell model from the parameters
    fn create_from_parameters(parameters: &Parameters) -> Result<Self, ()>;

    /// Update the state of a cell given the iteration, current Rng state, and neighborhood
    fn update_state<R: Rng>(&self, iteration: usize, rng: &mut R, nbrhood: &CS::Nbrhood) -> CS;
}
